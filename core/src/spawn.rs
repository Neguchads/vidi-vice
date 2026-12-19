// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::game::{player_ped, world_position};
use crate::locate::Game;
use crate::log;
use crate::mem::{ptr_ok, read};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

const OBJECT_POOL: u64 = 4;
const DESC_INIT: u64 = 0x0068_de80;
const DESC_PREP: u64 = 0x00be_1de0;
const CREATE: u64 = 0x00be_1df0;
const PLACE: u64 = 0x0527_0110;

const SOURCE: u32 = 0x1b;
const AHEAD_M: [f32; 5] = [3.0, 5.0, 7.0, 9.0, 11.0];
const MIN_DONOR_M: f32 = 2.0;
const DONOR_REACH_M: f32 = 120.0;
const DONOR_KIND: u16 = 0xa;
const DONOR_RADIUS: std::ops::Range<f32> = 0.4..3.0;
const GROUND_BELOW_PLAYER_M: f32 = 1.0;

fn radius(ent: u64) -> Option<f32> {
    let mi: u64 = read(ent + 0x20).filter(|&p| ptr_ok(p))?;
    read::<f32>(mi + 0x2c).filter(|r| r.is_finite())
}

pub struct Plan {
    base: u64,
    donor: u64,
    model: u32,
    kind: u16,
    matrices: Vec<[[f32; 4]; 4]>,
}

static PENDING: Mutex<Option<Plan>> = Mutex::new(None);
static LAST: Mutex<Option<(u64, u64)>> = Mutex::new(None);

#[repr(C, align(16))]
struct Desc([u8; 0x100]);

pub fn model_index(ent: u64) -> Option<u32> {
    let mi: u64 = read(ent + 0x20).filter(|&p| ptr_ok(p))?;
    read::<u32>(mi + 0x5c)
        .map(|m| m & 0x3f_ffff)
        .filter(|&m| m != 0x3f_ffff)
}

fn nearest_object(g: &Game, at: [f32; 3], skip_model: u32) -> Option<(u64, u32, f32, f32)> {
    let pool: u64 =
        read(g.base + g.build.offsets.entity_pools + OBJECT_POOL * 8).filter(|&p| ptr_ok(p))?;
    let storage: u64 = read(pool)?;
    let elem = u64::from(read::<u32>(pool + 0x08)?);
    let cap = read::<u32>(pool + 0x0c)?;
    let flags: u64 = read(pool + 0x28)?;
    let occ = read::<u32>(pool + 0x30)?;
    let mut best: Option<(u64, u32, f32, f32)> = None;
    for i in 0..u64::from(cap) {
        if read::<u32>(flags + i * 4).unwrap_or(0) & occ != occ {
            continue;
        }
        let ent = storage + i * elem;
        if read::<u16>(ent + 0xc2) != Some(DONOR_KIND) {
            continue;
        }
        let (Some(p), Some(m), Some(r)) = (world_position(ent), model_index(ent), radius(ent))
        else {
            continue;
        };
        if m == skip_model {
            continue;
        }
        let d = ((p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2) + (p[2] - at[2]).powi(2)).sqrt();
        if DONOR_RADIUS.contains(&r)
            && (MIN_DONOR_M..DONOR_REACH_M).contains(&d)
            && best.is_none_or(|b| d < b.3)
        {
            best = Some((ent, m, r, d));
        }
    }
    best
}

pub fn plan(g: &Game) {
    let ped = match player_ped(g) {
        Ok(p) => p,
        Err(why) => return log!("F11: no player ped: {why}"),
    };
    let (Some(pos), Some(rot)) = (world_position(ped), read::<[[f32; 4]; 3]>(ped + 0x40)) else {
        return log!("F11: player transform unreadable");
    };
    let Some((donor, model, rad, dist)) = nearest_object(g, pos, u32::MAX) else {
        return log!("F11: no plain prop within {DONOR_REACH_M} m");
    };
    let dp = world_position(donor).unwrap_or([f32::NAN; 3]);
    let fwd = rot[1];
    let flat = |r: [f32; 4]| [r[0], r[1], r[2], 0.0];
    let matrices = AHEAD_M
        .iter()
        .map(|a| {
            let at = [
                pos[0] + fwd[0] * a,
                pos[1] + fwd[1] * a,
                pos[2] - GROUND_BELOW_PLAYER_M,
                0.0,
            ];
            [flat(rot[0]), flat(rot[1]), flat(rot[2]), at]
        })
        .collect();
    log!(
        "F11: 5 copies of model {model:#x} (prop {donor:#x}, radius {rad:.1} m, {dist:.0} m away at ({:.1}, {:.1}, {:.1})),          3..11 m ahead of the player at ({:.1}, {:.1}, {:.1})",
        dp[0],
        dp[1],
        dp[2],
        pos[0],
        pos[1],
        pos[2]
    );
    *PENDING.lock().unwrap() = Some(Plan {
        base: g.base,
        donor,
        model,
        kind: DONOR_KIND,
        matrices,
    });
    run_pending();
}

pub fn cancel() {
    PENDING.lock().unwrap().take();
}

pub fn run_pending() {
    let Some(p) = PENDING.try_lock().ok().and_then(|mut g| g.take()) else {
        return;
    };
    for matrix in &p.matrices {
        let obj = unsafe { build(&p, matrix) };
        let tid = unsafe { GetCurrentThreadId() };
        if obj == 0 {
            log!("spawn: create returned null (thread {tid}); model not loaded or budget full");
            continue;
        }
        let w = world_position(obj).unwrap_or([f32::NAN; 3]);
        log!(
            "spawn: object {obj:#x} at ({:.2}, {:.2}, {:.2}) (thread {tid})",
            w[0],
            w[1],
            w[2]
        );
        *LAST.lock().unwrap() = Some((obj, p.donor));
    }
}

unsafe fn build(p: &Plan, matrix: &[[f32; 4]; 4]) -> u64 {
    type Init = unsafe extern "system" fn(*mut u8, u32, u32) -> *mut u8;
    type Prep = unsafe extern "system" fn(*mut u8);
    type Create = unsafe extern "system" fn(*mut u8, u32) -> u64;
    type Place = unsafe extern "system" fn(u64, *const u8, u32, u32, u32);
    let mut d = Desc([0; 0x100]);
    let desc = d.0.as_mut_ptr();
    unsafe {
        let init: Init = std::mem::transmute(p.base + DESC_INIT);
        let prep: Prep = std::mem::transmute(p.base + DESC_PREP);
        let create: Create = std::mem::transmute(p.base + CREATE);
        init(desc, p.model, SOURCE);
        std::ptr::copy_nonoverlapping(matrix.as_ptr().cast::<u8>(), desc, 64);
        desc.add(0x8c).cast::<u16>().write_unaligned(p.kind);
        prep(desc.add(0x40));
        let obj = create(desc, 0);
        if obj != 0 {
            let place: Place = std::mem::transmute(p.base + PLACE);
            let mut m = Desc([0; 0x100]);
            std::ptr::copy_nonoverlapping((obj + 0x40) as *const u8, m.0.as_mut_ptr(), 64);
            place(obj, m.0.as_ptr(), 1, 1, 0);
        }
        obj
    }
}

pub fn compare() {
    let Some((obj, donor)) = *LAST.lock().unwrap() else {
        return;
    };
    let (Some(a), Some(b)) = (
        crate::mem::read_bytes(obj, 0x110),
        crate::mem::read_bytes(donor, 0x110),
    ) else {
        return log!("F6: spawned {obj:#x} or donor {donor:#x} unreadable");
    };
    log!("F6: spawned {obj:#x} vs donor {donor:#x}, differing dwords:");
    for off in (0..0x110).step_by(4) {
        let x = u32::from_le_bytes(a[off..off + 4].try_into().unwrap());
        let y = u32::from_le_bytes(b[off..off + 4].try_into().unwrap());
        if x != y {
            log!("  +{off:#05x}: ours {x:#010x}  donor {y:#010x}");
        }
    }
}

pub fn copy_one(g: &Game, skip_model: u32) -> Option<(u64, u64)> {
    let ped = player_ped(g)
        .map_err(|e| log!("copy_one: no player: {e}"))
        .ok()?;
    let (pos, rot) = (world_position(ped)?, read::<[[f32; 4]; 3]>(ped + 0x40)?);
    let Some((donor, model, _, _)) = nearest_object(g, pos, skip_model) else {
        log!(
            "copy_one: no plain prop within {DONOR_REACH_M} m of ({:.0}, {:.0})",
            pos[0],
            pos[1]
        );
        return None;
    };
    let fwd = rot[1];
    let flat = |r: [f32; 4]| [r[0], r[1], r[2], 0.0];
    let at = [
        pos[0] + fwd[0] * 3.0,
        pos[1] + fwd[1] * 3.0,
        pos[2] - GROUND_BELOW_PLAYER_M,
        0.0,
    ];
    let m = [flat(rot[0]), flat(rot[1]), flat(rot[2]), at];
    let p = Plan {
        base: g.base,
        donor,
        model,
        kind: DONOR_KIND,
        matrices: vec![m],
    };
    let obj = unsafe { build(&p, &m) };
    (obj != 0).then_some((donor, obj))
}

pub fn copy_in_place(g: &Game, donor: u64) -> Option<u64> {
    let model = model_index(donor)?;
    let kind = read::<u16>(donor + 0xc2)?;
    let pos = world_position(donor)?;
    let rot = read::<[[f32; 4]; 3]>(donor + 0x40)?;
    let flat = |r: [f32; 4]| [r[0], r[1], r[2], 0.0];
    let m = [
        flat(rot[0]),
        flat(rot[1]),
        flat(rot[2]),
        [pos[0], pos[1], pos[2], 0.0],
    ];
    let p = Plan {
        base: g.base,
        donor,
        model,
        kind,
        matrices: vec![m],
    };
    let obj = unsafe { build(&p, &m) };
    (obj != 0).then_some(obj)
}

pub fn ours() -> Vec<u64> {
    records()
        .into_iter()
        .filter(|r| !r.released)
        .map(|r| r.obj)
        .collect()
}

pub fn remember(obj: u64) {
    note(&format!(
        "{obj:#x} {:#x} {:#x}",
        read::<u32>(obj + 0xb4).unwrap_or(0),
        model_of(obj).unwrap_or(0)
    ));
}

pub fn copy_offset(g: &Game, donor: u64, d: [f32; 3]) -> Option<u64> {
    copy_offset_kind(g, donor, d, read::<u16>(donor + 0xc2)?)
}

pub fn copy_offset_kind(g: &Game, donor: u64, d: [f32; 3], kind: u16) -> Option<u64> {
    let model = model_index(donor)?;
    let pos = world_position(donor)?;
    let rot = read::<[[f32; 4]; 3]>(donor + 0x40)?;
    let flat = |r: [f32; 4]| [r[0], r[1], r[2], 0.0];
    let m = [
        flat(rot[0]),
        flat(rot[1]),
        flat(rot[2]),
        [pos[0] + d[0], pos[1] + d[1], pos[2] + d[2], 0.0],
    ];
    let p = Plan {
        base: g.base,
        donor,
        model,
        kind,
        matrices: vec![m],
    };
    let obj = unsafe { build(&p, &m) };
    (obj != 0).then(|| {
        remember(obj);
        obj
    })
}

pub fn radius_of(ent: u64) -> f32 {
    radius(ent).unwrap_or(0.0)
}

pub fn bring_ahead(g: &Game, ahead: f32, skip: &[u64]) -> Option<u64> {
    let ped = player_ped(g).ok()?;
    let me = world_position(ped)?;
    let rot = read::<[[f32; 4]; 3]>(ped + 0x40)?;
    let pool: u64 =
        read(g.base + g.build.offsets.entity_pools + OBJECT_POOL * 8).filter(|&p| ptr_ok(p))?;
    let (s, cap, flags, occ) = (
        read::<u64>(pool)?,
        read::<u32>(pool + 0xc)?,
        read::<u64>(pool + 0x28)?,
        read::<u32>(pool + 0x30)?,
    );
    let ours = ours();
    let obj = (0..u64::from(cap))
        .filter(|i| read::<u32>(flags + i * 4).unwrap_or(0) & occ == occ)
        .map(|i| s + i * 0x110)
        .filter(|e| {
            !ours.contains(e) && !skip.contains(e) && read::<u64>(e + 0x38).unwrap_or(0) == 0
        })
        .filter(|&e| (0.5..3.0).contains(&radius_of(e)))
        .find(|&e| {
            world_position(e)
                .is_some_and(|p| (80.0..400.0).contains(&(p[0] - me[0]).hypot(p[1] - me[1])))
        })?;
    #[repr(C, align(16))]
    struct M([[f32; 4]; 4]);
    let mut m = M(read::<[[f32; 4]; 4]>(obj + 0x40)?);
    let fwd = rot[1];
    m.0[3] = pack([
        me[0] + fwd[0] * ahead,
        me[1] + fwd[1] * ahead,
        me[2] - GROUND_BELOW_PLAYER_M,
    ]);
    type PlaceFn = unsafe extern "system" fn(u64, *const u8, u32, u32, u32);
    unsafe {
        let place: PlaceFn = std::mem::transmute(g.base + PLACE);
        place(obj, m.0.as_ptr().cast(), 1, 1, 0);
    }
    let p = world_position(obj)?;
    log!(
        "F11: brought object {obj:#x} (radius {:.1}) to ({:.1}, {:.1}, {:.1})",
        radius_of(obj),
        p[0],
        p[1],
        p[2]
    );
    Some(obj)
}

pub fn pack(world: [f32; 3]) -> [f32; 4] {
    let (cx, cy) = ((world[0] / 32.0).round(), (world[1] / 32.0).round());
    let cell = u32::from(cx as i16 as u16) | (u32::from(cy as i16 as u16) << 16);
    [
        world[0] - cx * 32.0,
        world[1] - cy * 32.0,
        world[2],
        f32::from_bits(cell),
    ]
}

const WORLD_ADD: u64 = 0x0509_c0b0;
const PHYSICS_ADD: u64 = 0x001d_db60;
pub static PHYS_MODE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
const OUTDOORS: u32 = 0xfffc_ffff;

pub fn release(obj: u64) {
    let Some(r) = records().into_iter().rev().find(|r| r.obj == obj) else {
        return;
    };
    if r.released || model_of(obj) != Some(r.model) {
        return;
    }
    unsafe { *((obj + 0xb4) as *mut u32) = r.fresh };
    note(&format!("{obj:#x} released"));
}

pub fn release_all() {
    let n = ours().into_iter().map(release).count();
    if n > 0 {
        log!("spawn: released {n} spawns on unload");
    }
}

struct Record {
    obj: u64,
    fresh: u32,
    model: u32,
    released: bool,
}

fn model_of(obj: u64) -> Option<u32> {
    read::<u64>(obj + 0x20)
        .filter(|&p| ptr_ok(p))
        .and_then(|mi| read::<u32>(mi + 0x5c))
        .map(|v| v & 0x3f_ffff)
}

fn records() -> Vec<Record> {
    let pid = std::process::id().to_string();
    let text = crate::log::beside("spawned.txt")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    let mut out: Vec<Record> = vec![];
    let hex = |w: &str| u64::from_str_radix(w.trim_start_matches("0x"), 16).ok();
    for l in text.lines() {
        let w: Vec<&str> = l.split(' ').collect();
        if w.first() != Some(&pid.as_str()) || w.len() < 3 {
            continue;
        }
        let Some(obj) = hex(w[1]) else { continue };
        if w[2] == "released" {
            if let Some(r) = out.iter_mut().rev().find(|r| r.obj == obj) {
                r.released = true
            }
        } else if w.len() >= 4 {
            out.push(Record {
                obj,
                fresh: hex(w[2]).unwrap_or(0) as u32,
                model: hex(w[3]).unwrap_or(0) as u32,
                released: false,
            });
        }
    }
    out
}

fn note(line: &str) {
    use std::io::Write;
    if let Some(p) = crate::log::beside("spawned.txt")
        && let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)
    {
        let _ = writeln!(f, "{} {line}", std::process::id());
    }
}

fn keep_alive(g: &Game) -> Option<u32> {
    let pool: u64 =
        read(g.base + g.build.offsets.entity_pools + OBJECT_POOL * 8).filter(|&p| ptr_ok(p))?;
    let (s, cap, flags, occ) = (
        read::<u64>(pool)?,
        read::<u32>(pool + 0xc)?,
        read::<u64>(pool + 0x28)?,
        read::<u32>(pool + 0x30)?,
    );
    let ours = ours();
    (0..u64::from(cap))
        .filter(|i| read::<u32>(flags + i * 4).unwrap_or(0) & occ == occ)
        .map(|i| s + i * 0x110)
        .find(|&e| {
            !ours.contains(&e)
                && read::<u16>(e + 0xc0) == Some(0xd)
                && read::<u64>(e + 0x28).unwrap_or(0) != 0
                && read::<u64>(e + 0x80) == Some(0)
        })
        .and_then(|e| read::<u32>(e + 0xb4))
}

pub fn model_info(g: &Game, model: u32) -> Option<u64> {
    let bits: u64 = read(g.base + 0x76d_5cc0)?;
    (read::<u8>(bits + u64::from(model >> 3))? >> (model & 7) & 1 == 1).then_some(())?;
    read::<u64>(read::<u64>(g.base + 0x76d_5c98)? + u64::from(model) * 8).filter(|&p| ptr_ok(p))
}

/// Rough side of a model's bounds, from the same radius the prop spawner uses.
/// The data lists may leave the size out (0): then this is asked at run time.
pub fn model_size(g: &Game, model: u32) -> Option<f32> {
    model_info(g, model)
        .and_then(|mi| read::<f32>(mi + 0x2c))
        .filter(|r| r.is_finite() && *r > 0.0)
        .map(|r| (r * 2.0).clamp(0.05, 40.0))
}

pub fn vehicle_class(g: &Game, model: u32) -> Option<u8> {
    model_info(g, model)
        .and_then(|mi| read::<u8>(mi + 0x3da))
        .map(|c| c & 0x1f)
}

pub fn model_by_hash(g: &Game, hash: u64) -> Option<u32> {
    let lookup: unsafe extern "system" fn(u64, *mut u32, u32) -> u64 =
        unsafe { std::mem::transmute(g.base + 0x000b_f810) };
    let mut out = 0x3f_ffffu32;
    let mi = unsafe { lookup(hash, &mut out, 0) };
    (mi != 0 && out & 0x3f_ffff != 0x3f_ffff).then_some(out & 0x3f_ffff)
}

pub fn special_model(g: &Game, model: u32) -> bool {
    model_info(g, model)
        .and_then(|mi| read::<u32>(mi + 0x18))
        .is_some_and(|v| v & 0x4000 != 0)
}

pub fn spawn_model(g: &Game, model: u32, world: [f32; 3], dir: [f32; 2]) -> Option<u64> {
    let g = *g;
    let hash = model_info(&g, model)
        .and_then(|mi| read::<u64>(mi + 0x60))
        .unwrap_or(0);
    if crashed_before(hash) {
        log!("spawn: model {model:#x} ({hash:#018x}) crashed the game before; not spawned");
        return None;
    }
    if special_model(&g, model) {
        log!(
            "spawn: model {model:#x} has special-class bits (+0x18 = {:#x}, & 0x4000); not spawned",
            model_info(&g, model)
                .and_then(|mi| read::<u32>(mi + 0x18))
                .unwrap_or(0)
        );
        return None;
    }
    if !model_loaded(&g, model) {
        crate::gamethread::call(move || request_model_full(&g, model, 5, 1))?;
        let t = std::time::Instant::now();
        while !model_loaded(&g, model) {
            if t.elapsed() > std::time::Duration::from_secs(5)
                || !crate::nap(std::time::Duration::from_millis(50))
            {
                log!("spawn: model {model:#x} did not load in 5 s");
                return None;
            }
        }
    }
    journal(&format!("try {hash:016x}"));
    let o = crate::gamethread::call(move || spawn_model_now(&g, model, world, dir)).flatten();
    journal(&format!("ok {hash:016x}"));
    o
}

fn journal(line: &str) {
    use std::io::Write;
    if let Some(p) = crate::log::beside("spawn-journal.txt")
        && let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)
    {
        let _ = writeln!(f, "{line}");
        let _ = f.sync_all();
    }
}

static CRASHED: std::sync::Mutex<Option<std::collections::HashSet<u64>>> =
    std::sync::Mutex::new(None);

pub fn forget_crash(hash: u64) {
    journal(&format!("ok {hash:016x}"));
    if let Some(set) = CRASHED.lock().unwrap().as_mut() {
        set.remove(&hash);
    }
}

fn crashed_before(hash: u64) -> bool {
    let mut c = CRASHED.lock().unwrap();
    let set = c.get_or_insert_with(|| {
        let hex = |w: &str| u64::from_str_radix(w, 16).ok();
        let mut set: std::collections::HashSet<u64> = crate::log::beside("crash-models.txt")
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default()
            .lines()
            .filter_map(|l| hex(l.split(' ').next()?))
            .collect();
        let jp = crate::log::beside("spawn-journal.txt");
        let mut open: Option<u64> = None;
        for l in jp
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default()
            .lines()
        {
            match l.split_once(' ') {
                Some(("try", h)) => open = hex(h),
                Some(("ok", _)) => open = None,
                _ => {}
            }
        }
        if let Some(h) = open {
            log!("spawn: model {h:016x} was being spawned when the game died; refused from now on");
            set.insert(h);
            if let Some(p) = crate::log::beside("crash-models.txt") {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(p)
                {
                    let _ = writeln!(f, "{h:016x} journal");
                }
            }
        }
        if let Some(p) = jp {
            let _ = std::fs::remove_file(p);
        }
        set
    });
    set.contains(&hash)
}

pub fn model_loaded(g: &Game, model: u32) -> bool {
    let Some(mi) = model_info(g, model) else {
        return false;
    };
    let (Some(kind), Some(asset)) = (read::<u8>(mi + 0x84), read::<u32>(mi + 0x58)) else {
        return false;
    };
    let store = match kind & 7 {
        1 => 0x0a92_e8a0u64,
        2 => 0x0a92_e7d0,
        3 => 0x0a92_e700,
        _ => return kind & 8 != 0,
    };
    if asset & 0x3f_ffff == 0x3f_ffff {
        return false;
    }
    let slot: unsafe extern "system" fn(u64, u32) -> u64 =
        unsafe { std::mem::transmute(g.base + 0x0003_b530) };
    let e = unsafe { slot(g.base + store, asset) };
    ptr_ok(e) && read::<u64>(e).is_some_and(|p| p != 0)
}

pub fn drawable(g: &Game, model: u32) -> u64 {
    let Some(mi) = model_info(g, model) else {
        return 0;
    };
    let (Some(kind), Some(asset)) = (read::<u8>(mi + 0x84), read::<u32>(mi + 0x58)) else {
        return 0;
    };
    if kind & 7 != 1 || asset & 0x3f_ffff == 0x3f_ffff {
        return 0;
    }
    let slot: unsafe extern "system" fn(u64, u32) -> u64 =
        unsafe { std::mem::transmute(g.base + 0x0003_b530) };
    let e = unsafe { slot(g.base + 0x0a92_e8a0, asset) };
    if ptr_ok(e) {
        read::<u64>(e).unwrap_or(0)
    } else {
        0
    }
}

pub fn request_model(g: &Game, model: u32) -> bool {
    request_model_flags(g, model, 0xa)
}

pub fn request_model_flags(g: &Game, model: u32, flags: u16) -> bool {
    request_model_full(g, model, flags, 0)
}

pub fn request_model_full(g: &Game, model: u32, flags: u16, requester: u32) -> bool {
    let Some(mi) = model_info(g, model) else {
        return false;
    };
    let (Some(kind), Some(asset)) = (read::<u8>(mi + 0x84), read::<u32>(mi + 0x58)) else {
        return false;
    };
    let store = match kind & 7 {
        1 => 0x0a92_e8a0u64,
        2 => 0x0a92_e7d0,
        3 => 0x0a92_e700,
        _ => return false,
    };
    let (Some(base), Some(mgr)) = (
        read::<u32>(g.base + store + 8),
        read::<u64>(g.base + 0x0764_b240),
    ) else {
        return false;
    };
    if asset & 0x3f_ffff == 0x3f_ffff || !ptr_ok(mgr) {
        return false;
    }
    #[repr(C)]
    struct List {
        items: *const u32,
        count: u32,
    }
    let idx = [base + (asset & 0x3f_ffff)];
    let list = List {
        items: idx.as_ptr(),
        count: 1,
    };
    let request: unsafe extern "system" fn(u64, *const List, u16, u32) =
        unsafe { std::mem::transmute(g.base + 0x0000_4ce0) };
    unsafe { request(mgr, &list, flags, requester) };
    static LOGGED: std::sync::Mutex<Option<std::collections::HashSet<u32>>> =
        std::sync::Mutex::new(None);
    if LOGGED
        .lock()
        .is_ok_and(|mut s| s.get_or_insert_with(Default::default).insert(model))
    {
        log!(
            "spawn: requested model {model:#x} (stream index {:#x}, flags {flags:#x})",
            idx[0]
        );
    }
    true
}

pub static TRACE_COMPONENTS: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn component_count(g: &Game, ent: u64) -> (usize, u32) {
    let h = read::<u32>(ent + 0x9c).unwrap_or(0);
    let rec = g.base + 0x0abb_f3b0 + u64::from((h >> 17) & 0x1f) * 0x238;
    let cnt = read::<u32>(rec + 0x14).unwrap_or(0);
    let map = read::<u64>(rec + 0x20).unwrap_or(0);
    (
        (0..cnt)
            .filter(|&c| {
                read::<u16>(map + u64::from((h & 0x1ffff) * cnt + c) * 2)
                    .is_some_and(|w| w != 0xffff)
            })
            .count(),
        cnt,
    )
}

fn spawn_model_now(g: &Game, model: u32, world: [f32; 3], dir: [f32; 2]) -> Option<u64> {
    if !model_loaded(g, model) {
        log!("spawn: model {model:#x} is not loaded; not spawned");
        return None;
    }
    let keep = keep_alive(g)?;
    let fl = dir[0].hypot(dir[1]).max(1e-3);
    let d = [-dir[0] / fl, -dir[1] / fl];
    let rows = [
        [d[1], -d[0], 0.0, 0.0],
        [d[0], d[1], 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [world[0], world[1], world[2], 0.0],
    ];
    let p = Plan {
        base: g.base,
        donor: 0,
        model,
        kind: 0xd,
        matrices: vec![rows],
    };
    let obj = unsafe { build(&p, &rows) };
    if obj == 0 {
        log!("spawn: create of model {model:#x} returned null");
        return None;
    }
    remember(obj);
    let trace = |step: &str| {
        if TRACE_COMPONENTS.load(std::sync::atomic::Ordering::Relaxed) {
            log!(
                "spawn: components after {step}: {:?}",
                component_count(g, obj)
            )
        }
    };
    trace("create");
    #[repr(C, align(16))]
    struct M([[f32; 4]; 4]);
    let m = M([rows[0], rows[1], rows[2], pack(world)]);
    type PlaceFn = unsafe extern "system" fn(u64, *const u8, u32, u32, u32);
    unsafe {
        let place: PlaceFn = std::mem::transmute(g.base + PLACE);
        let add: unsafe extern "system" fn(u64, u32, u32, u32) =
            std::mem::transmute(g.base + WORLD_ADD);
        let phys: unsafe extern "system" fn(u64, u32) = std::mem::transmute(g.base + PHYSICS_ADD);
        place(obj, m.0.as_ptr().cast(), 1, 0, 0);
        if read::<u32>(obj + 0xa4)? & 0xfffe != 0x7ffe {
            log!("spawn: {obj:#x} was already in the world; left alone");
            return None;
        }
        trace("place");
        add(obj, OUTDOORS, 1, 1);
        trace("world add");
        phys(obj, 4);
        trace("physics");
        place(obj, m.0.as_ptr().cast(), 1, 1, 1);
        *((obj + 0xb4) as *mut u32) = keep;
    }
    Some(obj)
}

pub fn spawn_ahead(g: &Game, ahead: f32) -> Option<u64> {
    let ped = player_ped(g).ok()?;
    let me = world_position(ped)?;
    let rot = read::<[[f32; 4]; 3]>(ped + 0x40)?;
    let pool: u64 =
        read(g.base + g.build.offsets.entity_pools + OBJECT_POOL * 8).filter(|&p| ptr_ok(p))?;
    let (s, cap, flags, occ) = (
        read::<u64>(pool)?,
        read::<u32>(pool + 0xc)?,
        read::<u64>(pool + 0x28)?,
        read::<u32>(pool + 0x30)?,
    );
    let ours = ours();
    let dist = |e: u64| world_position(e).map_or(f32::MAX, |p| (p[0] - me[0]).hypot(p[1] - me[1]));
    let donor = (0..u64::from(cap))
        .filter(|i| read::<u32>(flags + i * 4).unwrap_or(0) & occ == occ)
        .map(|i| s + i * 0x110)
        .filter(|&e| {
            !ours.contains(&e)
                && read::<u16>(e + 0xc0) != Some(0xa)
                && read::<u64>(e + 0x38).unwrap_or(0) != 0
                && read::<u64>(e + 0x28).unwrap_or(0) != 0
        })
        .filter(|&e| (0.3..2.5).contains(&radius_of(e)) && dist(e) > 1.0)
        .min_by(|&a, &b| dist(a).total_cmp(&dist(b)))?;
    let model = model_index(donor)?;
    let at = [
        me[0] + rot[1][0] * ahead,
        me[1] + rot[1][1] * ahead,
        me[2] - GROUND_BELOW_PLAYER_M,
    ];
    let obj = spawn_model(g, model, at, [-rot[1][0], -rot[1][1]])?;
    log!(
        "F11: spawned {obj:#x} (model {model:#x} of {donor:#x}, radius {:.1}) at ({:.1}, {:.1}, {:.1})",
        radius_of(donor),
        at[0],
        at[1],
        at[2]
    );
    Some(obj)
}

pub fn teleport(g: &Game, ent: u64, world: [f32; 3]) -> bool {
    let at = crate::scriptthread::v3(world);
    if crate::scriptthread::entity_cmd(
        g.base,
        ent,
        0xF9F5_FD94_F97B_C258,
        &[at[0], at[1], 0, 1, 1, 0, u64::from((-1.0f32).to_bits())],
    )
    .is_some()
    {
        return true;
    }
    let Some(rot) = read::<[[f32; 4]; 3]>(ent + 0x40) else {
        return false;
    };
    let g = *g;
    crate::gamethread::call(move || {
        #[repr(C, align(16))]
        struct M([[f32; 4]; 4]);
        let m = M([rot[0], rot[1], rot[2], pack(world)]);
        type PlaceFn = unsafe extern "system" fn(u64, *const u8, u32, u32, u32);
        let place: PlaceFn = unsafe { std::mem::transmute(g.base + PLACE) };
        unsafe { place(ent, m.0.as_ptr().cast(), 1, 1, 1) };
    })
    .is_some()
}

pub fn spawn_centered(
    g: &Game,
    model: u32,
    centre: [f32; 2],
    bottom: f32,
    dir: [f32; 2],
) -> Option<u64> {
    let mi = model_info(g, model)?;
    let (lo, hi) = (read::<[f32; 3]>(mi + 0x30)?, read::<[f32; 3]>(mi + 0x40)?);
    let n = dir[0].hypot(dir[1]).max(1e-3);
    let d = [-dir[0] / n, -dir[1] / n];
    let (cx, cy) = ((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0);
    let off = [cx * d[1] + cy * d[0], -cx * d[0] + cy * d[1]];
    spawn_model(
        g,
        model,
        [centre[0] - off[0], centre[1] - off[1], bottom - lo[2]],
        dir,
    )
}

pub fn ensure_loaded(g: &Game, model: u32) -> bool {
    if model_loaded(g, model) {
        return true;
    }
    let gg = *g;
    let t = std::time::Instant::now();
    while !model_loaded(g, model) {
        crate::gamethread::call(move || request_model_full(&gg, model, 5, 1));
        if t.elapsed() > std::time::Duration::from_secs(5)
            || !crate::nap(std::time::Duration::from_millis(100))
        {
            return false;
        }
    }
    true
}

pub fn spawn_vehicle(
    g: &Game,
    model: u32,
    world: [f32; 3],
    dir: [f32; 2],
    owner: u32,
) -> Option<u64> {
    if !ensure_loaded(g, model) {
        log!("spawn: vehicle model {model:#x} did not load");
        return None;
    }
    let g = *g;
    let hash = model_info(&g, model)
        .and_then(|mi| read::<u64>(mi + 0x60))
        .unwrap_or(0);
    if crashed_before(hash) {
        return None;
    }
    journal(&format!("try {hash:016x}"));
    let v = crate::gamethread::call(move || unsafe {
        let factory: unsafe extern "system" fn(u32, u32) -> u64 =
            std::mem::transmute(g.base + 0x00f3_e640);
        let veh = factory(model, owner);
        if veh == 0 {
            return 0;
        }
        let set_model: unsafe extern "system" fn(u64, u32) =
            std::mem::transmute(read::<u64>(read::<u64>(veh).unwrap_or(0) + 0x48).unwrap_or(0));
        set_model(veh, model);
        let mgr = read::<u64>(g.base + 0x099a_ad30).unwrap_or(0);
        if ptr_ok(mgr) {
            let register: unsafe extern "system" fn(u64, u64) =
                std::mem::transmute(g.base + 0x00f3_dfb0);
            register(mgr, veh);
        }
        let n = dir[0].hypot(dir[1]).max(1e-3);
        let d = [dir[0] / n, dir[1] / n];
        #[repr(C, align(16))]
        struct M([[f32; 4]; 4]);
        let m = M([
            [d[1], -d[0], 0.0, 0.0],
            [d[0], d[1], 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            pack(world),
        ]);
        type PlaceFn = unsafe extern "system" fn(u64, *const u8, u32, u32, u32);
        let place: PlaceFn = std::mem::transmute(g.base + PLACE);
        let add: unsafe extern "system" fn(u64, u32, u32, u32) =
            std::mem::transmute(g.base + WORLD_ADD);
        let phys: unsafe extern "system" fn(u64, u32) = std::mem::transmute(g.base + PHYSICS_ADD);
        place(veh, m.0.as_ptr().cast(), 1, 0, 0);
        if read::<u32>(veh + 0xa4).unwrap_or(0) & 0xfffe == 0x7ffe {
            add(veh, OUTDOORS, 1, 1);
        }
        let _ = phys;
        place(veh, m.0.as_ptr().cast(), 1, 0, 1);
        veh
    });
    journal(&format!("ok {hash:016x}"));
    v.filter(|&v| v != 0)
}

pub fn spawn_vehicle_desc(
    g: &Game,
    model: u32,
    world: [f32; 3],
    dir: [f32; 2],
    owner: u32,
    kind: u16,
) -> Option<u64> {
    if !ensure_loaded(g, model) {
        return None;
    }
    let g = *g;
    let hash = model_info(&g, model)
        .and_then(|mi| read::<u64>(mi + 0x60))
        .unwrap_or(0);
    journal(&format!("try {hash:016x}"));
    let v = crate::gamethread::call(move || unsafe {
        #[repr(C, align(16))]
        struct Desc([u8; 0x800]);
        let mut desc = Box::new(Desc([0; 0x800]));
        let p = desc.0.as_mut_ptr();
        *(p.add(0x630) as *mut u32) = model;
        *(p.add(0x634) as *mut u32) = owner;
        *(p.add(0x644) as *mut u16) = kind;
        let create: unsafe extern "system" fn(*mut u8) -> u64 =
            std::mem::transmute(g.base + 0x00f3_de40);
        let veh = create(p);
        log!("spawn: vehicle desc create -> {veh:#x}");
        if veh == 0 {
            return 0;
        }
        let n = dir[0].hypot(dir[1]).max(1e-3);
        let d = [dir[0] / n, dir[1] / n];
        #[repr(C, align(16))]
        struct M([[f32; 4]; 4]);
        let m = M([
            [d[1], -d[0], 0.0, 0.0],
            [d[0], d[1], 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            pack(world),
        ]);
        type PlaceFn = unsafe extern "system" fn(u64, *const u8, u32, u32, u32);
        let place: PlaceFn = std::mem::transmute(g.base + PLACE);
        let add: unsafe extern "system" fn(u64, u32, u32, u32) =
            std::mem::transmute(g.base + WORLD_ADD);
        let phys: unsafe extern "system" fn(u64, u32) = std::mem::transmute(g.base + PHYSICS_ADD);
        place(veh, m.0.as_ptr().cast(), 1, 0, 0);
        if read::<u32>(veh + 0xa4).unwrap_or(0) & 0xfffe == 0x7ffe {
            add(veh, OUTDOORS, 1, 1);
        }
        log!(
            "spawn: vehicle in world, +0x28 {:#x} +0x38 {:#x}; physics next",
            read::<u64>(veh + 0x28).unwrap_or(0),
            read::<u64>(veh + 0x38).unwrap_or(0)
        );
        phys(veh, 4);
        place(veh, m.0.as_ptr().cast(), 1, 1, 1);
        veh
    });
    journal(&format!("ok {hash:016x}"));
    v.filter(|&v| v != 0)
}

const ARCHETYPE_STREAM_BASE: u32 = 0x0012_ad14;

pub fn request_archetype(g: &Game, model: u32) -> bool {
    let Some(mi) = model_info(g, model) else {
        return false;
    };
    let Some(id) = read::<u32>(mi + 0x5c) else {
        return false;
    };
    let Some(mgr) = read::<u64>(g.base + 0x0764_b240).filter(|&m| ptr_ok(m)) else {
        return false;
    };
    #[repr(C)]
    struct List {
        items: *const u32,
        count: u32,
    }
    let idx = [ARCHETYPE_STREAM_BASE + (id & 0xffff)];
    let list = List {
        items: idx.as_ptr(),
        count: 1,
    };
    let request: unsafe extern "system" fn(u64, *const List, u16, u32) =
        unsafe { std::mem::transmute(g.base + 0x0000_4ce0) };
    unsafe { request(mgr, &list, 0x23, 1) };
    log!(
        "spawn: requested archetype of model {model:#x} (stream index {:#x})",
        idx[0]
    );
    true
}

pub fn vehicle_model_ready(g: &Game, model: u32) -> bool {
    let Some(mi) = model_info(g, model) else {
        return false;
    };
    read::<u8>(mi + 0x84).is_some_and(|k| k & 8 != 0)
        && read::<u64>(mi + 0xf8)
            .filter(|&p| ptr_ok(p))
            .and_then(read::<u64>)
            .is_some_and(|p| p != 0)
}

pub static VEHICLE_KIND: std::sync::Mutex<(u64, u16)> =
    std::sync::Mutex::new((0x0000_0007_0000_0005, 6));

pub static SKIP_DEFAULT: std::sync::Mutex<Option<usize>> = std::sync::Mutex::new(None);

pub static OLD_PHYS_MODE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(4);
pub static OLD_PARAMS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const VEHICLE_DESC_TAIL: [u32; 52] = [
    0x0b00aeca, 0x0000000a, 0x00000005, 0xfffcffff, 0x00000000, 0x00000009, 0x00000000, 0x00000000,
    0xbf689fcf, 0xbed5bf40, 0x00000000, 0x00000000, 0x3ed53b57, 0xbf681040, 0xbd89707a, 0x00000000,
    0x3ce58286, 0xbd79c775, 0x3f7f6203, 0x00000000, 0xc5076daa, 0xc59df941, 0x413299a2, 0x4083851f,
    0x00000000, 0x00000000, 0x41f7b700, 0x00005756, 0x0001ffff, 0x00000001, 0x41e1620f, 0x00007ffb,
    0xffffffff, 0xffffffff, 0xaa000000, 0xffffffff, 0x13709c00, 0x01000000, 0xa9000000, 0xffffffff,
    0xffffffff, 0x00000000, 0x00000000, 0x00007ffb, 0xc397380e, 0x00000000, 0x00000000, 0x00000000,
    0x00000000, 0x00000000, 0x000a001f, 0x000001ff,
];

pub static DESC_EXTRA: std::sync::Mutex<Vec<(usize, u32)>> = std::sync::Mutex::new(Vec::new());

const VEHICLE_PARAMS_DEFAULTS: &[(usize, u32, usize)] = &[
    (0x730, 0x10, 2),
    (0x691, 1, 1),
    (0x693, 0, 1),
    (0x694, 0, 1),
    (0x696, 1, 1),
    (0x6e0, 6, 1),
    (0x2d8, u32::MAX, 4),
    (0x2dc, 0, 4),
    (0x098, 0, 4),
    (0x09d, 0, 1),
    (0x6c4, 0, 1),
    (0x6c6, 1, 1),
    (0x120, 0, 4),
    (0x0d8, 0, 4),
    (0x0dc, 0, 4),
    (0x6d6, 0, 1),
    (0x6d8, 0, 4),
    (0x6d7, 0, 1),
    (0x695, 1, 1),
    (0x277, 1, 1),
];

pub fn spawn_vehicle_real(g: &Game, model: u32, world: [f32; 3], dir: [f32; 2]) -> Option<u64> {
    spawn_vehicle_real_with_preset(g, model, world, dir, None)
}

pub fn spawn_vehicle_real_with_preset(
    g: &Game,
    model: u32,
    world: [f32; 3],
    dir: [f32; 2],
    preset_override: Option<u32>,
) -> Option<u64> {
    if !ensure_loaded(g, model) {
        return None;
    }
    if !preset_creation_path_available(
        preset_override,
        GEN_VARIATION.load(std::sync::atomic::Ordering::Relaxed),
        OLD_PARAMS.load(std::sync::atomic::Ordering::Relaxed),
    ) {
        log!("spawn: explicit vehicle preset requires the current variation path");
        return None;
    }
    let mi = model_info(g, model)?;
    let id = read::<u32>(mi + 0x5c)?;
    let hash = read::<u64>(mi + 0x60).unwrap_or(0);
    let model_hash = hash;
    let g = *g;
    journal(&format!("try {hash:016x}"));
    crate::gamethread::call(move || request_archetype(&g, model));
    if !vehicle_model_ready(&g, model) {
        let t = std::time::Instant::now();
        while !vehicle_model_ready(&g, model) && t.elapsed() < std::time::Duration::from_secs(20) {
            crate::gamethread::call(move || request_archetype(&g, model));
            if !crate::nap(std::time::Duration::from_millis(500)) {
                break;
            }
        }
        log!(
            "spawn: vehicle model {model:#x} ready after archetype request: {}",
            vehicle_model_ready(&g, model)
        );
        if !vehicle_model_ready(&g, model) {
            journal(&format!("ok {hash:016x}"));
            return None;
        }
    }
    let ready = |mi: u64| {
        read::<u64>(mi + 0xf8)
            .filter(|&p| ptr_ok(p))
            .and_then(read::<u64>)
            .is_some_and(|p| p != 0)
    };
    if !ready(mi) {
        crate::gamethread::call(move || unsafe {
            let setup: unsafe extern "system" fn(u64) =
                std::mem::transmute(read::<u64>(read::<u64>(mi).unwrap_or(0) + 0xd0).unwrap_or(0));
            setup(mi);
        });
        log!("spawn: vehicle model {model:#x} set up: {}", ready(mi));
        if !ready(mi) {
            journal(&format!("ok {hash:016x}"));
            return None;
        }
    }
    #[repr(C, align(32))]
    struct Desc([u8; 0x800]);
    let desc_at = Box::leak(Box::new(Desc([0; 0x800]))).0.as_mut_ptr() as u64;
    let spawn_def = SPAWN_ITEM
        .lock()
        .unwrap()
        .take()
        .and_then(|i| item_defs(&g).get(&i).copied());
    let chosen =
        preset_override.unwrap_or_else(|| PRESET.load(std::sync::atomic::Ordering::Relaxed));
    if preset_override.is_some() && !vehicle_preset_hash_known_for_model(&g, model_hash, chosen) {
        log!("spawn: preset {chosen:#x} is not valid for model {model_hash:#x}");
        return None;
    }
    if preset_override.is_none() && chosen != 0 && !preset_hashes(&g).contains(&chosen) {
        PRESET.store(0, std::sync::atomic::Ordering::Relaxed);
        log!("spawn: preset {chosen:#x} is not in the preset registry; not used");
    }
    let v = crate::gamethread::call(move || unsafe {
        let pp = desc_at as *mut u8;
        let old = OLD_PARAMS.load(std::sync::atomic::Ordering::Relaxed);
        if old {
            std::ptr::copy_nonoverlapping(
                VEHICLE_DESC_TAIL.as_ptr().cast::<u8>(),
                pp.add(0x630),
                0xd0,
            );
            *(pp.add(0x630) as *mut u32) = id;
        } else {
            let ctor: unsafe extern "system" fn(*mut u8) =
                std::mem::transmute(g.base + 0x0528_5ab0);
            ctor(pp);
            let skip = *SKIP_DEFAULT.lock().unwrap();
            for &(off, v, len) in VEHICLE_PARAMS_DEFAULTS.iter().filter(|d| Some(d.0) != skip) {
                std::ptr::copy_nonoverlapping(v.to_le_bytes().as_ptr(), pp.add(off), len);
            }
            *(pp.add(0x630) as *mut u32) = id;
        }
        for &(off, v) in DESC_EXTRA.lock().unwrap().iter() {
            *(pp.add(off) as *mut u32) = v;
        }
        for &(off, v) in DESC_EXTRA.lock().unwrap().iter() {
            *(pp.add(off) as *mut u32) = v;
        }
        let (kind, etype) = if old {
            (0x0000_0005_0000_000a, 9)
        } else {
            *VEHICLE_KIND.lock().unwrap()
        };
        *(pp.add(0x634) as *mut u64) = kind;
        *(pp.add(0x644) as *mut u16) = etype;
        let n = dir[0].hypot(dir[1]).max(1e-3);
        let d = [dir[0] / n, dir[1] / n];
        let rows: [[f32; 4]; 4] = [
            [d[1], -d[0], 0.0, 0.0],
            [d[0], d[1], 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [world[0], world[1], world[2], 0.0],
        ];
        std::ptr::copy_nonoverlapping(rows.as_ptr().cast::<u8>(), pp.add(0x650), 64);
        if old {
            *(pp.add(0x680) as *mut [f32; 4]) = [world[0], world[1], world[2], 4.0];
        } else {
            let counter = (g.base + 0x0a21_b750) as *mut u32;
            *counter = (*counter).wrapping_add(1);
            *(pp.add(0x2d0) as *mut u32) = *counter;
            if GEN_VARIATION.load(std::sync::atomic::Ordering::Relaxed) {
                *(pp.add(0x680) as *mut [f32; 4]) = [world[0], world[1], world[2], 4.0];
                *(pp.add(0x69c) as *mut u32) = 0x5756;
                *pp.add(0x6fd) = 1;
                let generate: unsafe extern "system" fn(*mut u8) =
                    std::mem::transmute(g.base + 0x012b_acb0);
                generate(pp);
                let preset = preset_override
                    .unwrap_or_else(|| PRESET.swap(0, std::sync::atomic::Ordering::Relaxed));
                if preset != 0 {
                    *(pp.add(0xd8) as *mut u32) = preset;
                }
                LAST_PRESET.store(
                    *(pp.add(0xd8) as *const u32),
                    std::sync::atomic::Ordering::Relaxed,
                );
                for (k, v) in HOLDER_SET.lock().unwrap().drain(..) {
                    *(pp.add(0xd8 + 8 * k) as *mut u64) = v;
                }
                let pairs: Vec<String> = (0..9)
                    .map(|k| format!("{:x}", *(pp.add(0xd8 + 8 * k) as *const u64)))
                    .collect();
                log!("spawn: holder {}", pairs.join(" "));
                let build: unsafe extern "system" fn(*mut u8, u32, f32, f32) -> u8 =
                    std::mem::transmute(g.base + 0x0381_93e0);
                let ok = build(pp.add(0xd8), 0x21, 0.0, 0.0);
                log!(
                    "spawn: variation resource {ok} at +0x130 = {:#x}",
                    *(pp.add(0x130) as *const u64)
                );
                let res = *(pp.add(0x130) as *const u64);
                if let Some((from, to)) = RES_ITEM.lock().unwrap().take() {
                    let n = read::<u32>(res + 0xc + 0x30).unwrap_or(0).min(256);
                    let a = read::<u64>(res + 0x10 + 0x30).unwrap_or(0);
                    let mut hit = 0;
                    for i in (1..u64::from(n)).step_by(2) {
                        if read::<u32>(a + 8 * i) == Some(from) {
                            *((a + 8 * i) as *mut u32) = to;
                            hit += 1;
                        }
                    }
                    log!("spawn: resource item {from:#x} -> {to:#x}: {hit}");
                }
                for k in 0..4u64 {
                    let n = read::<u32>(res + 0xc + 0x10 * k).unwrap_or(0).min(48);
                    let a = read::<u64>(res + 0x10 + 0x10 * k).unwrap_or(0);
                    let v: Vec<String> = (0..u64::from(n))
                        .map(|i| format!("{:x}", read::<u64>(a + 8 * i).unwrap_or(0)))
                        .collect();
                    log!("spawn: resource arr{k} n={n}: {}", v.join(" "));
                }
                log!(
                    "spawn: variation generated (+0xd8 {:#x}, +0x120 {:#x})",
                    *(pp.add(0xd8) as *const u32),
                    *(pp.add(0x120) as *const u32)
                );
            } else {
                *pp.add(0x129) = 0;
            }
        }
        let p = pp;
        log!("spawn: params at {:#x}", p as u64);
        let create: unsafe extern "system" fn(*mut u8) -> u64 =
            std::mem::transmute(g.base + 0x00f3_de40);
        let veh = create(p);
        log!("spawn: real-path vehicle create -> {veh:#x}");
        if veh == 0 {
            return 0;
        }
        if let Some(def) = spawn_def {
            let comp_of: unsafe extern "system" fn(u32) -> u64 =
                std::mem::transmute(g.base + 0x04e6_8150);
            let comp = comp_of(read::<u32>(veh + 0x9c).unwrap_or(0));
            if ptr_ok(comp) {
                let install: unsafe extern "system" fn(u64, u64, u32, u32) -> u64 =
                    std::mem::transmute(g.base + 0x03d1_e560);
                install(comp, def, 0, 0);
            }
            log!("spawn: item def {def:#x} installed before setup (component {comp:#x})");
        }
        let mgr = read::<u64>(g.base + 0x099a_ad30).unwrap_or(0);
        let queue: unsafe extern "system" fn(u64, u64, *mut u8, i32) -> u8 =
            std::mem::transmute(g.base + 0x00a7_e7e0);
        let q = queue(mgr, veh, p, -1);
        log!("spawn: queued for setup: {q}");
        veh
    });
    if let Some(veh) = v.filter(|&v| v != 0)
        && WATCH_LIST.swap(false, std::sync::atomic::Ordering::Relaxed)
    {
        let gg = g;
        let comp = crate::gamethread::call(move || unsafe {
            let comp_of: unsafe extern "system" fn(u32) -> u64 =
                std::mem::transmute(gg.base + 0x04e6_8150);
            comp_of(read::<u32>(veh + 0x9c).unwrap_or(0))
        })
        .unwrap_or(0);
        log!("spawn: watching list of comp {comp:#x} (+0x300..+0x310)");
    }
    journal(&format!("ok {hash:016x}"));
    let vehicle = v.filter(|&v| v != 0)?;
    if let Some(preset) = preset_override
        && LAST_PRESET.load(std::sync::atomic::Ordering::Relaxed) != preset
    {
        log!("spawn: requested preset {preset:#x} was not retained by vehicle creation");
        delete_one(&g, vehicle);
        return None;
    }
    Some(vehicle)
}

pub fn vehicle_to_world(g: &Game, veh: u64, _world: [f32; 3], _dir: [f32; 2]) -> bool {
    if OLD_PARAMS.load(std::sync::atomic::Ordering::Relaxed) {
        let g = *g;
        return crate::gamethread::call(move || unsafe {
            let n = _dir[0].hypot(_dir[1]).max(1e-3);
            let d = [_dir[0] / n, _dir[1] / n];
            #[repr(C, align(16))]
            struct M([[f32; 4]; 4]);
            let m = M([
                [d[1], -d[0], 0.0, 0.0],
                [d[0], d[1], 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                pack(_world),
            ]);
            let place: unsafe extern "system" fn(u64, *const u8, u32, u32, u32) =
                std::mem::transmute(g.base + PLACE);
            let add: unsafe extern "system" fn(u64, u32, u32, u32) =
                std::mem::transmute(g.base + WORLD_ADD);
            let phys: unsafe extern "system" fn(u64, u32) =
                std::mem::transmute(g.base + PHYSICS_ADD);
            place(veh, m.0.as_ptr().cast(), 1, 0, 0);
            if read::<u32>(veh + 0xa4).unwrap_or(0) & 0xfffe == 0x7ffe {
                add(veh, OUTDOORS, 1, 1);
            }
            phys(
                veh,
                OLD_PHYS_MODE.load(std::sync::atomic::Ordering::Relaxed),
            );
            place(veh, m.0.as_ptr().cast(), 1, 1, 1);
            LAST_VEHICLE.store(veh, std::sync::atomic::Ordering::Relaxed);
            remember_spawned_vehicle(veh);
        })
        .is_some();
    }
    let g = *g;
    crate::gamethread::call(move || unsafe {
        let loc = read::<u32>(g.base + 0x0ab4_5df0).unwrap_or(OUTDOORS);
        let add: unsafe extern "system" fn(u64, u32, u8, u8) -> u64 =
            std::mem::transmute(g.base + WORLD_ADD);
        add(veh, loc, 0, 0);
        let wake: unsafe extern "system" fn(u64, u64) = std::mem::transmute(g.base + 0x015a_7a10);
        wake(veh, g.base + 0x0ab4_40c8);
        log!(
            "spawn: vehicle {veh:#x} in world {:#x}, woken",
            read::<u32>(veh + 0xa4).unwrap_or(0)
        );
        LAST_VEHICLE.store(veh, std::sync::atomic::Ordering::Relaxed);
        remember_spawned_vehicle(veh);
    })
    .is_some()
}

pub fn waypoint(_g: &Game) -> Option<[f32; 2]> {
    use crate::scriptthread::{GET_WAYPOINT_COORDS, IS_WAYPOINT_ACTIVE, native, to_v3};
    crate::scriptthread::call(|| {
        if native(IS_WAYPOINT_ACTIVE, &[])?[0] & 0xff == 0 {
            return None;
        }
        let v = to_v3(&native(GET_WAYPOINT_COORDS, &[])?);
        (v[0].is_finite() && v[1].is_finite()).then_some([v[0], v[1]])
    })
    .flatten()
}

pub const MISSION_GPS_SLOTS: [u64; 3] = [1, 2, 3];

pub fn route_end(slots: &[u64]) -> Option<[f32; 3]> {
    use crate::scriptthread::native;
    let slots = slots.to_vec();
    crate::scriptthread::call(move || {
        let slot = *slots
            .iter()
            .find(|&&s| native(0xA622_71C0_366E_CBA9, &[s]).is_some_and(|r| r[0] & 0xff != 0))?;
        let (mut dist, mut at, mut dir) = (u64::from((-0.001f32).to_bits()), [0u64; 4], [0u64; 4]);
        native(
            0x249A_764B_1F46_92DB,
            &[
                slot,
                &raw mut dist as u64,
                at.as_mut_ptr() as u64,
                dir.as_mut_ptr() as u64,
                1,
            ],
        )?;
        let v = crate::scriptthread::to_v3(&at);
        (v.iter().all(|c| c.is_finite()) && v != [0.0; 3]).then_some(v)
    })
    .flatten()
}

pub fn ground_z(g: &Game, x: f32, y: f32, from_z: f32) -> Option<f32> {
    let at = crate::scriptthread::v3([x, y, from_z]);
    let probed = crate::scriptthread::call(move || {
        let (mut z, mut n) = (0u64, [0u64; 4]);
        let hit = crate::scriptthread::native(
            0x9CE6_1954_D5D6_3565,
            &[at[0], at[1], &raw mut z as u64, n.as_mut_ptr() as u64],
        )?[0]
            & 0xff
            != 0;
        let z = f32::from_bits(z as u32);
        (hit && z.is_finite()).then_some(z)
    })
    .flatten();
    if probed.is_some() {
        return probed;
    }
    log!("ground ({x:.0}, {y:.0}): no ground from the command, engine probe");
    let g = *g;
    crate::gamethread::call(move || unsafe {
        #[repr(C, align(16))]
        struct F4([f32; 4]);
        let pos = F4([x, y, from_z, 0.0]);
        let (mut z, mut n) = (0.0f32, F4([0.0; 4]));
        let probe: unsafe extern "system" fn(*const F4, *mut f32, *mut F4) -> bool =
            std::mem::transmute(g.base + 0x019a_fe80);
        if probe(&pos, &mut z, &mut n) && z.is_finite() {
            return Some(z);
        }
        let height: unsafe extern "system" fn(f32, f32) -> f32 =
            std::mem::transmute(g.base + 0x04e7_8810);
        let h = height(x, y);
        (h != 0.0 && h.is_finite()).then_some(h)
    })
    .flatten()
}

pub static WATCH_VARIATION: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub static WATCH_LIST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub static GEN_VARIATION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub static PRESET: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn install_items(g: &Game, veh: u64, items: &[u32]) -> usize {
    let map = item_defs(g);
    let defs: Vec<u64> = items.iter().filter_map(|i| map.get(i).copied()).collect();
    let g = *g;
    let n = defs.len();
    crate::gamethread::call(move || unsafe {
        let comp_of: unsafe extern "system" fn(u32) -> u64 =
            std::mem::transmute(g.base + 0x04e6_8150);
        let comp = comp_of(read::<u32>(veh + 0x9c).unwrap_or(0));
        if !ptr_ok(comp) {
            return 0;
        }
        let install: unsafe extern "system" fn(u64, u64, u32, u32) -> u64 =
            std::mem::transmute(g.base + 0x03d1_e560);
        for (k, &d) in defs.iter().enumerate() {
            install(comp, d, u32::from(k + 1 < defs.len()), 0);
        }
        log!("install_items: {} of {} items on {veh:#x}", defs.len(), n);
        defs.len()
    })
    .unwrap_or(0)
}

pub fn install_item(g: &Game, veh: u64, item: u32) -> bool {
    let Some(&def) = item_defs(g).get(&item) else {
        log!("install_item {item:#x}: not in the item registry");
        return false;
    };
    let g = *g;
    crate::gamethread::call(move || unsafe {
        let comp_of: unsafe extern "system" fn(u32) -> u64 =
            std::mem::transmute(g.base + 0x04e6_8150);
        let comp = comp_of(read::<u32>(veh + 0x9c).unwrap_or(0));
        if !ptr_ok(comp) {
            return false;
        }
        let (n, list) = (
            read::<u32>(comp + 0x304).unwrap_or(0),
            read::<u64>(comp + 0x308).unwrap_or(0),
        );
        if (0..u64::from(n.min(512))).any(|i| read::<u64>(list + 8 * i) == Some(def)) {
            log!("install_item {item:#x}: already on {veh:#x}");
            return true;
        }
        let install: unsafe extern "system" fn(u64, u64, u32, u32) -> u64 =
            std::mem::transmute(g.base + 0x03d1_e560);
        install(comp, def, 0, 0);
        log!("install_item {item:#x}: def {def:#x} on {veh:#x}");
        true
    })
    .unwrap_or(false)
}

fn preset_hashes(g: &Game) -> &'static std::collections::HashSet<u32> {
    static SET: std::sync::OnceLock<std::collections::HashSet<u32>> = std::sync::OnceLock::new();
    SET.get_or_init(|| {
        let reg = read::<u64>(g.base + 0x0a92_2f28).unwrap_or(0);
        let (n, offs, pool) = (
            read::<u32>(reg + 0x14).unwrap_or(0),
            read::<u64>(reg + 0x18).unwrap_or(0),
            read::<u64>(g.base + 0x0ab8_3ec0).unwrap_or(0),
        );
        (0..u64::from(n.min(100_000)))
            .filter_map(|i| read::<u32>(offs + 4 * i).filter(|&o| o != 0))
            .filter_map(|o| read::<u32>(pool + u64::from(o) + 0x20))
            .collect()
    })
}

fn item_defs(g: &Game) -> &'static std::collections::HashMap<u32, u64> {
    static MAP: std::sync::OnceLock<std::collections::HashMap<u32, u64>> =
        std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        let reg = read::<u64>(g.base + 0x0ab8_3eb8).unwrap_or(0);
        let (n, offs, pool) = (
            read::<u32>(reg + 0x14).unwrap_or(0),
            read::<u64>(reg + 0x18).unwrap_or(0),
            read::<u64>(g.base + 0x0ab8_3ec0).unwrap_or(0),
        );
        let map: std::collections::HashMap<u32, u64> = (0..u64::from(n.min(200_000)))
            .filter_map(|i| {
                read::<u32>(offs + 4 * i)
                    .filter(|&o| o != 0)
                    .map(|o| pool + u64::from(o))
            })
            .filter_map(|d| Some((read::<u32>(d + 0x20)?, d)))
            .collect();
        log!("item registry: {} items", map.len());
        map
    })
}

pub fn has_unique_variants(model_hash: u64) -> bool {
    static SET: std::sync::OnceLock<std::collections::HashSet<u64>> = std::sync::OnceLock::new();
    SET.get_or_init(|| {
        research_text("unique-variants.tsv")
            .lines()
            .chain(research_text("vehicle-presets.tsv").lines())
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| u64::from_str_radix(l.split('\t').next()?, 16).ok())
            .collect()
    })
    .contains(&model_hash)
        || APPEARANCE
            .get()
            .and_then(|m| m.get(&model_hash))
            .is_some_and(|l| l.iter().any(|&(_, s)| s == LIVERY_SLOT))
}

pub const LIVERY_SLOT: u32 = 0x805d_8f10;

pub const TRACKER_SLOT: u32 = 0x8c57_0222;

pub fn liveries(g: &Game, model_hash: u64) -> Vec<(u32, bool)> {
    let defs = item_defs(g);
    let Some(list) = appearance(g).get(&model_hash) else {
        return vec![];
    };
    let mut out: Vec<(u32, bool)> = Vec::new();
    for &(it, sl) in list {
        if sl != LIVERY_SLOT || out.iter().any(|x| x.0 == it) {
            continue;
        }
        let decal = defs.get(&it).is_some_and(|&d| {
            let (n, l) = (
                read::<u32>(d + 0x2c).unwrap_or(0),
                read::<u64>(d + 0x30).unwrap_or(0),
            );
            (0..u64::from(n.min(64))).any(|j| {
                read::<u64>(l + 8 * j)
                    .and_then(|e| read::<u64>(e + 0x10))
                    .and_then(read::<u64>)
                    == Some(g.base + 0x063e_1150)
            })
        });
        out.push((it, decal));
    }
    out
}

fn research_text(name: &str) -> String {
    crate::props::data_text(name).unwrap_or_default()
}

pub fn unique_variants(g: &Game, model_hash: u64) -> Vec<(String, u32, bool)> {
    let want = format!("{model_hash:016x}");
    let rows = |file: &str, preset: bool| -> Vec<(String, u32, bool)> {
        research_text(file)
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                (c.len() >= 4 && c[0] == want).then(|| {
                    (
                        c[2].to_string(),
                        u32::from_str_radix(c[3], 16).unwrap_or(0),
                        preset,
                    )
                })
            })
            .collect()
    };
    let mut out = rows("vehicle-presets.tsv", true);
    let names: std::collections::HashMap<u32, String> = research_text("liveries.tsv")
        .lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            (c.len() >= 6
                && c[0] == want
                && !c[5].starts_with("decal ")
                && !c[5].starts_with("paint "))
            .then(|| (u32::from_str_radix(c[2], 16).ok(), c[5].to_string()))
            .and_then(|(i, n)| Some((i?, n)))
        })
        .collect();
    let lv = liveries(g, model_hash);
    for decal in [true, false] {
        let mut k = 0;
        for &(it, d) in lv.iter().filter(|x| x.1 == decal) {
            k += 1;
            let kind = if d { "decal" } else { "paint" };
            out.push((
                format!(
                    "{kind}: {}",
                    names
                        .get(&it)
                        .cloned()
                        .unwrap_or_else(|| format!("{kind} {k}"))
                ),
                it,
                false,
            ));
        }
    }
    out.extend(rows("unique-variants.tsv", false));
    out
}

fn preset_objects(g: &Game) -> &'static std::collections::HashMap<u32, u64> {
    static MAP: std::sync::OnceLock<std::collections::HashMap<u32, u64>> =
        std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        let vt = g.base + 0x063e_2c50;
        let mut map = std::collections::HashMap::new();
        scan_model_data(g, |o, q| {
            if q == vt
                && let Some(name) = read::<u32>(o + 0xc)
            {
                map.insert(name, o);
            }
        });
        log!("vehicle presets: {} objects", map.len());
        map
    })
}

pub fn vehicle_preset_hash_known_for_model(g: &Game, model_hash: u64, preset_hash: u32) -> bool {
    preset_in_model_catalog(&presets_all(g, model_hash), preset_hash)
}

fn preset_in_model_catalog(candidates: &[(u32, bool)], preset_hash: u32) -> bool {
    preset_hash != 0
        && candidates
            .iter()
            .any(|(candidate, _)| *candidate == preset_hash)
}

fn preset_creation_path_available(
    preset_override: Option<u32>,
    variation_enabled: bool,
    old_params: bool,
) -> bool {
    preset_override.is_none() || (variation_enabled && !old_params)
}

#[cfg(test)]
mod preset_spawn_tests {
    use super::{preset_creation_path_available, preset_in_model_catalog};

    #[test]
    fn model_catalog_membership_rejects_zero_and_foreign_presets() {
        let candidates = [(0x11, true), (0x22, false)];
        assert!(preset_in_model_catalog(&candidates, 0x11));
        assert!(preset_in_model_catalog(&candidates, 0x22));
        assert!(!preset_in_model_catalog(&candidates, 0x33));
        assert!(!preset_in_model_catalog(&candidates, 0));
    }

    #[test]
    fn explicit_preset_requires_the_current_creation_path() {
        assert!(preset_creation_path_available(None, false, true));
        assert!(preset_creation_path_available(Some(0x11), true, false));
        assert!(!preset_creation_path_available(Some(0x11), false, false));
        assert!(!preset_creation_path_available(Some(0x11), true, true));
    }
}

static SPAWNED_VEHICLE_PRESETS: Mutex<Vec<(u64, u64, [u64; 2], u32)>> = Mutex::new(Vec::new());

pub fn remember_vehicle_preset(g: &Game, vehicle: u64, preset_hash: u32) -> bool {
    let Some(model_hash) = vehicle_model_hash(vehicle) else {
        return false;
    };
    let Some(identity) = vehicle_handle_identity(g, vehicle) else {
        return false;
    };
    if !is_live_vehicle(g, vehicle)
        || !vehicle_preset_hash_known_for_model(g, model_hash, preset_hash)
    {
        return false;
    }
    let mut records = SPAWNED_VEHICLE_PRESETS.lock().unwrap();
    records.retain(|(address, _, _, _)| *address != vehicle);
    if records.len() >= 128 {
        records.remove(0);
    }
    records.push((vehicle, model_hash, identity, preset_hash));
    true
}

pub fn known_vehicle_preset(
    g: &Game,
    vehicle: u64,
    model_hash: u64,
    identity: [u64; 2],
) -> Option<u32> {
    if !vehicle_target_matches(g, vehicle, model_hash, identity, false) {
        return None;
    }
    SPAWNED_VEHICLE_PRESETS
        .lock()
        .unwrap()
        .iter()
        .rev()
        .find_map(|(address, model, handle, preset)| {
            (*address == vehicle && *model == model_hash && *handle == identity).then_some(*preset)
        })
}

fn model_data_ranges(g: &Game) -> Vec<(u64, u64)> {
    use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
    let query = |a: u64| {
        let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        (unsafe {
            VirtualQuery(
                a as *const _,
                &mut mbi,
                size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        } != 0)
            .then_some(mbi)
    };
    let mut bases: Vec<u64> = Vec::new();
    for &d in item_defs(g).values() {
        let (n, l) = (
            read::<u32>(d + 0x2c).unwrap_or(0),
            read::<u64>(d + 0x30).unwrap_or(0),
        );
        for j in 0..u64::from(n.min(4)) {
            let Some(v) = read::<u64>(l + 8 * j)
                .and_then(|e| read::<u64>(e + 0x10))
                .filter(|&v| ptr_ok(v))
            else {
                continue;
            };
            if let Some(m) = query(v) {
                let ab = m.AllocationBase as u64;
                if !bases.contains(&ab) {
                    bases.push(ab);
                }
            }
        }
    }
    let mut out: Vec<(u64, u64)> = bases
        .into_iter()
        .filter_map(|ab| {
            let mut at = ab;
            while let Some(m) = query(at).filter(|m| m.AllocationBase as u64 == ab) {
                at = m.BaseAddress as u64 + (m.RegionSize as u64).max(0x1000);
            }
            (at > ab).then_some((ab, at))
        })
        .collect();
    out.sort_unstable();
    if out.is_empty() {
        out.push((0x1_0000_0000, 0x2_0000_0000));
    }
    let (lo, hi) = (out[0].0, out.iter().map(|r| r.1).max().unwrap_or(out[0].1));
    log!(
        "model data: {} allocations with item values, span {:#x}..{:#x} ({} MB)",
        out.len(),
        lo,
        hi,
        (hi - lo) >> 20
    );
    vec![(lo, hi)]
}

fn scan_model_data(g: &Game, mut f: impl FnMut(u64, u64)) {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery,
    };
    static RANGES: std::sync::OnceLock<Vec<(u64, u64)>> = std::sync::OnceLock::new();
    for &(lo, hi) in RANGES.get_or_init(|| model_data_ranges(g)) {
        let mut at = lo;
        while at < hi {
            let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            if unsafe {
                VirtualQuery(
                    at as *const _,
                    &mut mbi,
                    size_of::<MEMORY_BASIC_INFORMATION>(),
                )
            } == 0
            {
                break;
            }
            let (rb, size) = (mbi.BaseAddress as u64, mbi.RegionSize as u64);
            if mbi.State == MEM_COMMIT && mbi.Protect & (PAGE_NOACCESS | PAGE_GUARD) == 0 {
                let mut off = 0;
                while off < size {
                    let len = (size - off).min(1 << 20) as usize;
                    if let Some(buf) = crate::mem::read_bytes(rb + off, len) {
                        for (k, w) in buf.chunks_exact(8).enumerate() {
                            f(
                                rb + off + 8 * k as u64,
                                u64::from_le_bytes(w.try_into().unwrap_or_default()),
                            );
                        }
                    }
                    off += len as u64;
                }
            }
            at = rb + size.max(0x1000);
        }
    }
}

const NO_RANDOM_SLOTS: [u32; 13] = [
    TRACKER_SLOT,
    0xd418_625e,
    0x57f3_c1f7,
    0x5f82_6643,
    0xa622_a940,
    0x6e24_e5b7,
    0x6bb9_5519,
    0x080c_1e2a,
    0x0000_0000,
    0x93f5_716c,
    0xd450_d996,
    0x975a_c445,
    0x6387_aedf,
];

static APPEARANCE: std::sync::OnceLock<std::collections::HashMap<u64, Vec<(u32, u32)>>> =
    std::sync::OnceLock::new();

static ITEM_SLOT: std::sync::OnceLock<std::collections::HashMap<u32, u32>> =
    std::sync::OnceLock::new();

pub fn item_slots(g: &Game) -> &'static std::collections::HashMap<u32, u32> {
    appearance(g);
    ITEM_SLOT.get_or_init(Default::default)
}

pub fn appearance(g: &Game) -> &'static std::collections::HashMap<u64, Vec<(u32, u32)>> {
    APPEARANCE.get_or_init(|| {
        let (vt_obj, vt_e1, vt_e2) = (
            g.base + 0x063e_3020,
            g.base + 0x063e_2240,
            g.base + 0x063e_21f0,
        );
        let mut objs = Vec::new();
        let mut slot_of = std::collections::HashMap::new();
        scan_model_data(g, |o, q| {
            if q == vt_obj {
                objs.push(o);
            } else if (q == vt_e1 || q == vt_e2)
                && let (Some(it), Some(sl)) = (read::<u32>(o + 8), read::<u32>(o + 0xc))
            {
                slot_of.entry(it).or_insert(sl);
            }
        });
        let mut map = std::collections::HashMap::new();
        for o in objs {
            let (Some(mh), Some(n), Some(p)) = (
                read::<u64>(o + 0x18),
                read::<u32>(o + 0x28),
                read::<u64>(o + 0x30),
            ) else {
                continue;
            };
            if n == 0 || n > 4096 || !ptr_ok(p) {
                continue;
            }
            let list: Vec<(u32, u32)> = (0..u64::from(n))
                .filter_map(|i| read::<u32>(p + 4 * i))
                .map(|it| (it, slot_of.get(&it).copied().unwrap_or(0)))
                .collect();
            map.entry(mh).or_insert(list);
        }
        log!(
            "appearance: {} models, {} catalog entries",
            map.len(),
            slot_of.len()
        );
        let _ = ITEM_SLOT.set(slot_of);
        map
    })
}

pub fn vehicle_model_hash(veh: u64) -> Option<u64> {
    read::<u64>(veh + 0x20)
        .filter(|&mi| ptr_ok(mi))
        .and_then(|mi| read::<u64>(mi + 0x60))
}

pub fn random() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static S: AtomicU64 = AtomicU64::new(0);
    let mut x = S.load(Ordering::Relaxed);
    if x == 0 {
        x = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0x9e37_79b9, |d| d.as_nanos() as u64)
            | 1;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    S.store(x, Ordering::Relaxed);
    x
}

pub fn randomize(g: &Game, veh: u64, full: bool) -> String {
    if !is_live_vehicle(g, veh) {
        return format!("{veh:#x}: not a live vehicle");
    }
    let Some(mh) = vehicle_model_hash(veh) else {
        return "no model".into();
    };
    let Some(list) = appearance(g).get(&mh) else {
        return format!("model {mh:016x}: no appearance data");
    };
    let mut by_slot: std::collections::BTreeMap<u32, Vec<u32>> = std::collections::BTreeMap::new();
    for &(it, sl) in list {
        if !NO_RANDOM_SLOTS.contains(&sl) {
            by_slot.entry(sl).or_default().push(it);
        }
    }
    let mut pick = Vec::new();
    for its in by_slot.values() {
        let r = (random() % (its.len() as u64 + if full { 0 } else { 2 })) as usize;
        if let Some(&it) = its.get(r) {
            pick.push(it);
        } else if its.first().and_then(|i| item_slots(g).get(i)) == Some(&LIVERY_SLOT) {
            clear_slot(g, veh, LIVERY_SLOT);
        }
    }
    let n = install_items(g, veh, &pick);
    crate::nap(std::time::Duration::from_millis(300));
    let colour = random_respray(g, veh, 0x38);
    let finish = random_respray(g, veh, 0x20);
    let dirt = random();
    set_dirt_colour(
        g,
        veh,
        [
            (dirt & 0xff) as f32 / 255.0,
            (dirt >> 8 & 0xff) as f32 / 255.0,
            (dirt >> 16 & 0xff) as f32 / 255.0,
        ],
    );
    log!(
        "randomize {veh:#x} ({mh:016x}): {n} of {} items over {} slots, colour {colour:x?}, finish {finish:x?}: {pick:x?}",
        pick.len(),
        by_slot.len()
    );
    format!(
        "randomized: {n} parts in {} slots, colour {colour:x?}, finish {finish:x?}",
        by_slot.len()
    )
}

fn random_respray(g: &Game, veh: u64, vs: u64) -> Option<u32> {
    let all = palette(g, veh, vs);
    (0..8).find_map(|_| {
        let &c = all.get((random() % all.len().max(1) as u64) as usize)?;
        respray(g, veh, vs, Some(c))
    })
}

pub fn palette(g: &Game, veh: u64, vs: u64) -> Vec<u32> {
    let g = *g;
    crate::gamethread::call(move || unsafe {
        let comp_of: unsafe extern "system" fn(u32) -> u64 =
            std::mem::transmute(g.base + 0x04e6_8150);
        let comp = comp_of(read::<u32>(veh + 0x9c).unwrap_or(0));
        if !ptr_ok(comp) {
            return Vec::new();
        }
        let (n, list) = (
            read::<u32>(comp + 0x304).unwrap_or(0),
            read::<u64>(comp + 0x308).unwrap_or(0),
        );
        let value_of = |d: u64, j: u64| {
            read::<u64>(d + 0x30)
                .and_then(|s| read::<u64>(s + 8 * j))
                .and_then(|it| read::<u64>(it + 0x10))
                .filter(|&v| ptr_ok(v))
        };
        let same = |x: u64, v: u64| {
            read::<u64>(x) == read::<u64>(v) && read::<u32>(x + 0x10) == read::<u32>(v + 0x10)
        };
        for i in 0..u64::from(n.min(512)) {
            let Some(d) = read::<u64>(list + 8 * i).filter(|&d| ptr_ok(d)) else {
                continue;
            };
            for j in 0..u64::from(read::<u32>(d + 0x2c).unwrap_or(0).min(8)) {
                let Some(v) = value_of(d, j) else { continue };
                if !matches!(
                    read::<u32>(v + 0x10),
                    Some(0xa161_30b6 | 0x7ed7_6b9f | 0x4c44_0679)
                ) {
                    continue;
                }
                let mut lo = v;
                while v - lo < vs * 4096 && same(lo - vs, v) {
                    lo -= vs;
                }
                let mut hi = v;
                while hi - v < vs * 4096 && same(hi + vs, v) {
                    hi += vs;
                }
                if hi - lo >= vs * 16 {
                    return (0..=(hi - lo) / vs)
                        .filter_map(|k| read::<u32>(lo + k * vs + 0x14))
                        .collect();
                }
            }
        }
        Vec::new()
    })
    .unwrap_or_default()
}

pub fn apply_vehicle_preset(g: &Game, veh: u64, name: u32) -> usize {
    let Some(&o) = preset_objects(g).get(&name) else {
        log!("vehicle preset {name:#x}: no object");
        return 0;
    };
    let n = read::<u32>(o + 0x24).unwrap_or(0).min(512);
    let list = read::<u64>(o + 0x28).unwrap_or(0);
    let items: Vec<u32> = (0..u64::from(n))
        .filter_map(|k| read::<u32>(list + 4 * k))
        .collect();
    install_items(g, veh, &items)
}

pub fn delete_one(g: &Game, veh: u64) {
    if is_live_vehicle(g, veh) && script_delete(g, veh) {
        return;
    }
    let g = *g;
    crate::gamethread::call(move || unsafe {
        if !is_live_vehicle(&g, veh) {
            log!("delete: {veh:#x} is not a live vehicle, left alone");
            return;
        }
        let del: unsafe extern "system" fn(u64, u32) = std::mem::transmute(g.base + 0x009e_a7e0);
        del(veh, 0);
    });
}

pub fn script_delete(g: &Game, veh: u64) -> bool {
    let base = g.base;
    crate::scriptthread::call(move || {
        let n = crate::scriptthread::native;
        let h = crate::scriptthread::handle_of(base, veh);
        n(0xF7D1_A791_23E6_3D77, &[h[0], h[1], 0, 1]);
        let ped = n(0x6471_F11F_F69D_8A77, &[]).unwrap_or_default();
        let inv = n(0x5C09_919C_EC2D_CB5D, &[ped[0], ped[1]]).map_or(u64::MAX, |r| r[0]);
        let zero = [0u32; 4];
        n(
            0x9B10_D2F1_0DC7_C11E,
            &[inv, h[0], h[1], zero.as_ptr() as u64],
        );
        let mut cell = [h[0], h[1]];
        n(0x73B5_8F07_1DF5_6F62, &[cell.as_mut_ptr() as u64]);
        !n(0xD1F0_E988_2BD4_2914, &[h[0], h[1]]).is_some_and(|r| r[0] & 0xff != 0)
    })
    .unwrap_or(false)
}

pub fn presets_of(g: &Game, model_hash: u64) -> Vec<u32> {
    let all = presets_all(g, model_hash);
    let whole: Vec<u32> = all.iter().filter(|p| p.1).map(|p| p.0).collect();
    if whole.is_empty() {
        all.into_iter().map(|p| p.0).collect()
    } else {
        whole
    }
}

pub fn parts_of(g: &Game, model_hash: u64) -> Vec<u32> {
    presets_all(g, model_hash)
        .into_iter()
        .filter(|p| !p.1)
        .map(|p| p.0)
        .collect()
}

fn presets_all(g: &Game, model_hash: u64) -> Vec<(u32, bool)> {
    let Some(reg) = read::<u64>(g.base + 0x0a92_2f28).filter(|&r| ptr_ok(r)) else {
        return vec![];
    };
    let (n, offs, pool) = (
        read::<u32>(reg + 0x14).unwrap_or(0),
        read::<u64>(reg + 0x18).unwrap_or(0),
        read::<u64>(g.base + 0x0ab8_3ec0).unwrap_or(0),
    );
    let all: Vec<(u32, bool)> = (0..u64::from(n.min(100_000)))
        .filter_map(|i| {
            read::<u32>(offs + 4 * i)
                .filter(|&o| o != 0)
                .map(|o| pool + u64::from(o))
        })
        .filter_map(|d| {
            let v = read::<u64>(d + 0x10).filter(|&v| ptr_ok(v))?;
            (read::<u64>(v + 0x18)? == model_hash).then_some(())?;
            let whole = read::<u32>(v + 0x30).unwrap_or(0) > 0
                && read::<u64>(v + 0x38).and_then(read::<u32>) == Some(0xd418_625e);
            Some((read::<u32>(d + 0x20)?, whole))
        })
        .collect();
    all
}

pub static HOLDER_SET: std::sync::Mutex<Vec<(usize, u64)>> = std::sync::Mutex::new(Vec::new());

pub static LAST_PRESET: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub static RES_ITEM: std::sync::Mutex<Option<(u32, u32)>> = std::sync::Mutex::new(None);

pub static SPAWN_ITEM: std::sync::Mutex<Option<u32>> = std::sync::Mutex::new(None);

pub static LAST_VEHICLE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static SPAWNED_VEHICLES: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(Vec::new());
/// Kerosene-compatible defaults; these options affect only vehicles from this spawner.
pub static SPAWN_INSIDE: AtomicBool = AtomicBool::new(true);
pub static REMOVE_TRACKER_ON_SPAWN: AtomicBool = AtomicBool::new(true);
pub static REPLACE_PREVIOUS: AtomicBool = AtomicBool::new(true);
pub static SPAWN_LIMIT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(20);

fn remember_spawned_vehicle(veh: u64) {
    let mut spawned = SPAWNED_VEHICLES.lock().unwrap();
    if !spawned.contains(&veh) {
        spawned.push(veh);
    }
}

pub fn spawn_limit() -> u32 {
    SPAWN_LIMIT.load(Ordering::Relaxed).clamp(2, 50)
}

pub fn step_spawn_limit(increase: bool) -> u32 {
    let current = next_spawn_limit(spawn_limit(), increase);
    SPAWN_LIMIT.store(current, Ordering::Relaxed);
    current
}

fn next_spawn_limit(current: u32, increase: bool) -> u32 {
    let current = current.clamp(2, 50);
    if increase {
        current.saturating_add(1).min(50)
    } else {
        current.saturating_sub(1).max(2)
    }
}

fn current_vehicle_handle() -> Option<[u64; 2]> {
    const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;
    crate::scriptthread::call(|| {
        let ped = crate::scriptthread::native(crate::scriptthread::PLAYER_PED_ID, &[])?;
        crate::scriptthread::native(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0])
            .map(|result| [result[0], result[1]])
            .filter(|handle| handle[0] != 0)
    })
    .flatten()
}

fn current_spawned_vehicle(g: &Game, spawned: &[u64]) -> Option<u64> {
    let handle = current_vehicle_handle()?;
    spawned.iter().copied().rev().find(|&veh| {
        is_live_vehicle(g, veh) && crate::scriptthread::handle_of(g.base, veh) == handle
    })
}

pub fn player_is_in_spawned_vehicle(g: &Game) -> bool {
    let spawned = SPAWNED_VEHICLES.lock().unwrap().clone();
    current_spawned_vehicle(g, &spawned).is_some()
}

pub fn current_player_vehicle(g: &Game) -> Option<u64> {
    let handle = current_vehicle_handle()?;
    let ped = player_ped(g).ok()?;
    let position = world_position(ped)?;
    vehicles_near(g, [position[0], position[1]], 100.0)
        .into_iter()
        .find(|&veh| {
            is_live_vehicle(g, veh) && crate::scriptthread::handle_of(g.base, veh) == handle
        })
}

fn spawn_retirement_order(
    spawned: &[u64],
    current: Option<u64>,
    newest: u64,
    replace: bool,
    limit: usize,
) -> Vec<u64> {
    let mut candidates = Vec::new();
    if replace {
        for &veh in spawned {
            if veh != newest && Some(veh) != current {
                candidates.push(veh);
            }
        }
        return candidates;
    }

    let mut remaining = spawned.len().saturating_sub(limit.max(2));
    for &veh in spawned {
        if remaining == 0 {
            break;
        }
        if veh == newest || Some(veh) == current {
            continue;
        }
        candidates.push(veh);
        remaining -= 1;
    }
    candidates
}

/// Enforces replace-previous / spawn-limit only on vehicles created by this spawner.
/// Occupied, owned, or unverifiable vehicles are kept; a limit can therefore be exceeded safely.
pub fn enforce_spawn_policy(g: &Game, newest: u64) -> (usize, usize) {
    let spawned: Vec<u64> = SPAWNED_VEHICLES
        .lock()
        .unwrap()
        .iter()
        .copied()
        .filter(|&veh| is_live_vehicle(g, veh))
        .collect();
    let current = current_spawned_vehicle(g, &spawned);
    let (replace, limit) = (REPLACE_PREVIOUS.load(Ordering::Relaxed), spawn_limit());
    let order = spawn_retirement_order(&spawned, current, newest, replace, limit as usize);
    let mut removed = 0;
    for veh in order {
        if !is_live_vehicle(g, veh) {
            continue;
        }
        if read::<u64>(veh + 0x80) != Some(0) || vehicle_is_empty(g, veh) != Some(true) {
            continue;
        }
        delete_one(g, veh);
        if !is_live_vehicle(g, veh) {
            removed += 1;
        }
    }
    let live: Vec<u64> = spawned
        .into_iter()
        .filter(|&veh| is_live_vehicle(g, veh))
        .collect();
    let retained_previous = live.iter().filter(|&&veh| veh != newest).count();
    let blocked_previous = if replace {
        retained_previous
    } else {
        retained_previous.saturating_sub(limit.saturating_sub(1) as usize)
    };
    *SPAWNED_VEHICLES.lock().unwrap() = live;
    (removed, blocked_previous)
}

pub fn remove_tracker_after_spawn(g: &Game, veh: u64) -> bool {
    if !REMOVE_TRACKER_ON_SPAWN.load(Ordering::Relaxed) {
        return true;
    }
    if !is_live_vehicle(g, veh) {
        log!("spawn: tracker cleanup skipped for non-live vehicle {veh:#x}");
        return false;
    }
    match has_item_checked(g, veh, ADVANCED_TRACKER) {
        Some(false) => return true,
        Some(true) => {}
        None => {
            log!("spawn: tracker state for {veh:#x} is unknown; leaving it unchanged");
            return false;
        }
    }
    for attempt in 0..8 {
        let removed = clear_slot(g, veh, TRACKER_SLOT);
        match has_item_checked(g, veh, ADVANCED_TRACKER) {
            Some(false) => {
                if removed > 0 {
                    log!(
                        "spawn: removed tracker from new vehicle {veh:#x} on attempt {}",
                        attempt + 1
                    );
                }
                return true;
            }
            Some(true) => {}
            None => {
                log!("spawn: tracker state for {veh:#x} became unknown during cleanup");
                return false;
            }
        }
        if attempt < 7 && !crate::nap(std::time::Duration::from_millis(250)) {
            break;
        }
    }
    let removed = has_item_checked(g, veh, ADVANCED_TRACKER) == Some(false);
    log!("spawn: tracker cleanup for {veh:#x}: {removed}");
    removed
}

pub fn vehicle_is_empty(g: &Game, veh: u64) -> Option<bool> {
    if !is_live_vehicle(g, veh) {
        return None;
    }
    let base = g.base;
    crate::scriptthread::call(move || {
        use crate::scriptthread::native;
        const GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS: u64 = 0xEA19_D1F9_563A_A0E3;
        const IS_VEHICLE_SEAT_FREE: u64 = 0x355B_131B_1FAD_3E4E;
        let h = crate::scriptthread::handle_of(base, veh);
        if h[0] == 0 {
            return None;
        }
        let passengers = native(GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS, &h)?[0].min(32);
        let seat_free =
            |seat: u64| native(IS_VEHICLE_SEAT_FREE, &[h[0], h[1], seat]).map(|r| r[0] & 0xff != 0);
        if !seat_free(u64::MAX)? {
            return Some(false);
        }
        for seat in 0..passengers {
            if !seat_free(seat)? {
                return Some(false);
            }
        }
        Some(true)
    })
    .flatten()
}

fn choose_clear_vehicle_position(
    candidates: &[[f32; 3]],
    new_radius: f32,
    obstacles: &[([f32; 3], f32)],
) -> Option<[f32; 3]> {
    let radius = (if new_radius.is_finite() {
        new_radius
    } else {
        1.0
    })
    .clamp(0.5, 40.0);
    candidates.iter().copied().find(|candidate| {
        candidate.iter().all(|value| value.is_finite())
            && obstacles.iter().all(|(position, other_radius)| {
                let clearance = radius + other_radius.max(0.5) + 0.75;
                (candidate[0] - position[0]).hypot(candidate[1] - position[1]) >= clearance
            })
    })
}

pub fn clear_vehicle_spawn_position(
    g: &Game,
    candidates: &[[f32; 3]],
    new_radius: f32,
) -> Option<[f32; 3]> {
    let first = *candidates.first()?;
    let obstacles: Vec<([f32; 3], f32)> = vehicles_near(g, [first[0], first[1]], 75.0)
        .into_iter()
        .filter_map(|vehicle| Some((world_position(vehicle)?, radius_of(vehicle).max(0.5))))
        .collect();
    choose_clear_vehicle_position(candidates, new_radius, &obstacles)
}

pub fn delete_spawned_vehicles(g: &Game) -> (usize, usize) {
    let cars = std::mem::take(&mut *SPAWNED_VEHICLES.lock().unwrap());
    let (mut removed, mut retained) = (0, Vec::new());
    for veh in cars {
        if !is_live_vehicle(g, veh) {
            continue;
        }
        if read::<u64>(veh + 0x80) != Some(0) || vehicle_is_empty(g, veh) != Some(true) {
            retained.push(veh);
            continue;
        }
        delete_one(g, veh);
        if is_live_vehicle(g, veh) {
            retained.push(veh);
        } else {
            removed += 1;
        }
    }
    let last = LAST_VEHICLE.load(Ordering::Relaxed);
    if !is_live_vehicle(g, last) {
        LAST_VEHICLE.store(retained.last().copied().unwrap_or(0), Ordering::Relaxed);
    }
    let preserved = retained.len();
    *SPAWNED_VEHICLES.lock().unwrap() = retained;
    (removed, preserved)
}

pub fn delete_last_spawned_vehicle(g: &Game) -> String {
    let veh = LAST_VEHICLE.load(Ordering::Relaxed);
    if !is_live_vehicle(g, veh) {
        LAST_VEHICLE.store(0, Ordering::Relaxed);
        return "no spawned vehicle to delete".into();
    }
    if !SPAWNED_VEHICLES.lock().unwrap().contains(&veh) {
        return "last vehicle was not created by this spawner".into();
    }
    if read::<u64>(veh + 0x80) != Some(0) || vehicle_is_empty(g, veh) != Some(true) {
        return "last spawned vehicle is occupied, owned, or unverifiable; left alone".into();
    }
    delete_one(g, veh);
    if is_live_vehicle(g, veh) {
        return "could not delete the last spawned vehicle".into();
    }
    let mut spawned = SPAWNED_VEHICLES.lock().unwrap();
    spawned.retain(|&other| other != veh && is_live_vehicle(g, other));
    LAST_VEHICLE.store(spawned.last().copied().unwrap_or(0), Ordering::Relaxed);
    "last spawned vehicle deleted".into()
}

pub fn seat_driver(g: &Game, ped: u64, veh: u64) -> bool {
    let base = g.base;
    let by_cmd = crate::scriptthread::call(move || {
        let (p, v) = (
            crate::scriptthread::handle_of(base, ped),
            crate::scriptthread::handle_of(base, veh),
        );
        crate::scriptthread::native(
            0x61E3_F9C2_08A4_F29D,
            &[p[0], p[1], v[0], v[1], u64::from(u32::MAX)],
        )
    })
    .flatten();
    let issued = if by_cmd.is_some() {
        true
    } else {
        let g = *g;
        crate::gamethread::call(move || unsafe {
            let comp_of: unsafe extern "system" fn(u64) -> u64 =
                std::mem::transmute(g.base + 0x01b6_1240);
            let seat: unsafe extern "system" fn(u64, u64, u32, u64, f32) =
                std::mem::transmute(g.base + 0x0162_8870);
            let c = comp_of(ped);
            if c != 0 {
                seat(c, veh, 0, 0x10, 0.0);
            }
            c != 0
        })
        .unwrap_or(false)
    };
    if !issued {
        return false;
    }
    for attempt in 0..4 {
        if player_is_in_vehicle(g, veh) {
            return true;
        }
        if attempt < 3 && !crate::nap(std::time::Duration::from_millis(50)) {
            break;
        }
    }
    false
}

pub fn player_is_in_vehicle(g: &Game, veh: u64) -> bool {
    current_vehicle_handle()
        .is_some_and(|handle| crate::scriptthread::handle_of(g.base, veh) == handle)
}

pub fn set_dirt_colour(g: &Game, veh: u64, rgb: [f32; 3]) -> bool {
    let g = *g;
    crate::gamethread::call(move || unsafe {
        let Some(d) = read::<u64>(veh + 0x28).filter(|&d| ptr_ok(d)) else {
            return false;
        };
        let sp: unsafe extern "system" fn(u64) -> u64 = std::mem::transmute(g.base + 0x04f5_6f90);
        let p = sp(d);
        if !ptr_ok(p) {
            return false;
        }
        for off in [0x124u64, 0x134] {
            *((p + off) as *mut [f32; 3]) = rgb;
        }
        true
    })
    .unwrap_or(false)
}

pub fn give_cash(g: &Game, ped: u64, amount: u32) -> bool {
    let g = *g;
    crate::gamethread::call(move || unsafe {
        let inv_of: unsafe extern "system" fn(u32) -> u64 =
            std::mem::transmute(g.base + 0x050a_b0d0);
        let inv = inv_of(read::<u32>(ped + 0x9c).unwrap_or(0));
        let Some(query) = read::<u64>(inv + 0x190 + 8).filter(|&q| ptr_ok(q)) else {
            return false;
        };
        let none = read::<u32>(g.base + 0x0ab3_cd80).unwrap_or(0);
        let mut txn = none;
        let flag = 0u8;
        let add: unsafe extern "system" fn(u64, *mut u32, u32, i64, u32, *const u8) =
            std::mem::transmute(g.base + 0x011f_c930);
        add(
            query,
            &mut txn,
            0x7C40_7083,
            i64::from(amount),
            0xBC94_03C8,
            &flag,
        );
        txn != none
    })
    .unwrap_or(false)
}

pub fn fill_bank(g: &Game, ped: u64) -> Result<(i64, i64), String> {
    use crate::garage::{Item, create_stack, items};
    const CASH: u32 = 0x7C40_7083;
    let all = items(g, ped);
    let hash_of = |p: u64| all.iter().find(|i| i.ptr == p).map_or(0, |i| i.hash);
    let Some(acct) = all
        .iter()
        .find(|i| i.hash == 0x00FC_0216 && hash_of(i.parent) == 0x33D9_3B8C)
        .map(|i| i.ptr)
    else {
        return Err("no bank account".into());
    };
    let balance = |all: &[Item]| {
        all.iter()
            .filter(|i| i.parent == acct && i.hash == CASH)
            .filter_map(|i| read::<i64>(i.ptr + 0x18))
            .sum::<i64>()
    };
    let before = balance(&all);
    create_stack(g, ped, acct, 0x9E5F_7B71, CASH, 1_000_000)?;
    std::thread::sleep(std::time::Duration::from_millis(500));
    Ok((before, balance(&items(g, ped))))
}

// Vehicle mod item slot hashes are resolved at runtime via GET_VEHICLE_MOD_ITEM_SLOT.
// The constants below are the paint slot IDs used by the 1.0.2.1 game build.
pub const PAINT_PRIMARY_SLOT: u32 = 0xFDB5_08CB;
pub const PAINT_SECONDARY_SLOT: u32 = 0x9685_3611;
pub const PAINT_SECONDARY_ALT_SLOT: u32 = 0x32A8_7BF6;
pub const PAINT_THIRD_SLOT: u32 = 0x5A3D_8325;
pub const PAINT_SLOTS: [u32; 4] = [
    PAINT_PRIMARY_SLOT,
    PAINT_SECONDARY_SLOT,
    PAINT_THIRD_SLOT,
    PAINT_SECONDARY_ALT_SLOT,
];

pub fn paint_colours(g: &Game) -> Vec<(u16, u32, [u8; 3])> {
    let (Some(reg), Some(pool)) = (
        read::<u64>(g.base + 0x0a92_2f70).filter(|&r| ptr_ok(r)),
        read::<u64>(g.base + 0x0ab8_3ec0),
    ) else {
        return Vec::new();
    };
    let (Some(n), Some(arr)) = (read::<u32>(reg + 0x14), read::<u64>(reg + 0x18)) else {
        return Vec::new();
    };
    let mut all: Vec<(u16, u32, [u8; 3])> = Vec::new();
    for i in 0..n.min(4096) {
        let Some(o) = read::<u32>(arr + 4 * u64::from(i)) else {
            continue;
        };
        let d = pool + u64::from(o);
        let (Some(h), Some(c)) = (read::<u32>(d + 0x20), read::<[u8; 4]>(d + 0x2c)) else {
            continue;
        };
        if c[3] == 0xff && read::<u16>(d + 0x28) == Some(0xffff) {
            all.push((i as u16, h, [c[0], c[1], c[2]]));
        }
    }
    let mut out: Vec<(u16, u32, [u8; 3])> = Vec::new();
    for x in &all {
        if !out.iter().any(|y| y.2 == x.2) {
            out.push(*x);
        }
    }
    out
}

/// Finds game-registered paint items for one runtime-identified mod slot.
/// The color and item catalog are read from this game build; no extracted paint table is used.
pub fn runtime_paint_colours_for_slot(g: &Game, slot_hash: u32) -> Option<Vec<(u32, [u8; 3])>> {
    let parts = runtime_game_parts_for_slot(g, slot_hash)?;
    let items: std::collections::HashSet<u32> =
        parts.into_iter().map(|part| part.item_hash).collect();
    let (Some(reg), Some(pool)) = (
        read::<u64>(g.base + 0x0a92_2f70).filter(|&r| ptr_ok(r)),
        read::<u64>(g.base + 0x0ab8_3ec0).filter(|&r| ptr_ok(r)),
    ) else {
        return None;
    };
    let (Some(count), Some(array)) = (
        read::<u32>(reg + 0x14),
        read::<u64>(reg + 0x18).filter(|&p| ptr_ok(p)),
    ) else {
        return None;
    };
    if count > 4096 {
        return None;
    }
    let mut colors = Vec::new();
    for index in 0..count {
        let Some(offset) = read::<u32>(array + 4 * u64::from(index)) else {
            continue;
        };
        let definition = pool + u64::from(offset);
        let (Some(item_hash), Some(rgba)) = (
            read::<u32>(definition + 0x20),
            read::<[u8; 4]>(definition + 0x2c),
        ) else {
            continue;
        };
        if !items.contains(&item_hash)
            || rgba[3] != 0xff
            || read::<u16>(definition + 0x28) != Some(0xffff)
        {
            continue;
        }
        if !colors
            .iter()
            .any(|(_, existing)| *existing == [rgba[0], rgba[1], rgba[2]])
        {
            colors.push((item_hash, [rgba[0], rgba[1], rgba[2]]));
        }
    }
    Some(colors)
}

pub fn nearest_paint_colour(
    colors: &[(u16, u32, [u8; 3])],
    target: [u8; 3],
) -> Option<(u16, u32, [u8; 3])> {
    colors.iter().copied().min_by_key(|(_, _, rgb)| {
        (0..3)
            .map(|channel| u32::from(rgb[channel].abs_diff(target[channel])).pow(2))
            .sum::<u32>()
    })
}

pub fn nearest_paint_item(colors: &[(u32, [u8; 3])], target: [u8; 3]) -> Option<(u32, [u8; 3])> {
    colors.iter().copied().min_by_key(|(_, rgb)| {
        (0..3)
            .map(|channel| u32::from(rgb[channel].abs_diff(target[channel])).pow(2))
            .sum::<u32>()
    })
}

fn paint_defs_by_colour(g: &Game, rgba: [u8; 4]) -> Vec<u32> {
    let (Some(reg), Some(pool)) = (
        read::<u64>(g.base + 0x0a92_2f70).filter(|&r| ptr_ok(r)),
        read::<u64>(g.base + 0x0ab8_3ec0),
    ) else {
        return Vec::new();
    };
    let (Some(n), Some(arr)) = (read::<u32>(reg + 0x14), read::<u64>(reg + 0x18)) else {
        return Vec::new();
    };
    (0..n.min(4096))
        .filter_map(|i| read::<u32>(arr + 4 * u64::from(i)).map(|o| pool + u64::from(o)))
        .filter(|&d| read::<[u8; 4]>(d + 0x2c) == Some(rgba))
        .filter_map(|d| read::<u32>(d + 0x20))
        .collect()
}

pub fn remove_part(g: &Game, veh: u64, name: u32) -> bool {
    let g = *g;
    crate::gamethread::call(move || unsafe {
        if !is_live_vehicle(&g, veh) {
            return false;
        }
        let comp_of: unsafe extern "system" fn(u32) -> u64 =
            std::mem::transmute(g.base + 0x04e6_8150);
        let comp = comp_of(read::<u32>(veh + 0x9c).unwrap_or(0));
        if !ptr_ok(comp) {
            return false;
        }
        let (n, list) = (
            read::<u32>(comp + 0x304).unwrap_or(0),
            read::<u64>(comp + 0x308).unwrap_or(0),
        );
        let Some(d) = (0..u64::from(n.min(512)))
            .filter_map(|i| read::<u64>(list + 8 * i).filter(|&d| ptr_ok(d)))
            .find(|&d| {
                (0..u64::from(read::<u32>(d + 0x2c).unwrap_or(0).min(8))).any(|j| {
                    read::<u64>(d + 0x30)
                        .and_then(|s| read::<u64>(s + 8 * j))
                        .and_then(|it| read::<u64>(it + 0x10))
                        .and_then(|v| read::<u32>(v + 0x10))
                        == Some(name)
                })
            })
        else {
            return false;
        };
        let Some(slot) = remove_def(&g, comp, d) else {
            return false;
        };
        rebuild_look(&g, veh, comp);
        log!(
            "remove_part {name:#x}: slot {slot:#x}, list {n} -> {}",
            read::<u32>(comp + 0x304).unwrap_or(0)
        );
        true
    })
    .unwrap_or(false)
}

unsafe fn remove_def(g: &Game, comp: u64, d: u64) -> Option<u32> {
    let key = read::<u64>(d + 0x10).and_then(|k| read::<u32>(k + 0xc))?;
    let slot_of: unsafe extern "system" fn(u32, *mut u32) -> u64 =
        unsafe { std::mem::transmute(g.base + 0x0001_9da0) };
    let mut slot = 0u32;
    unsafe { slot_of(key, &mut slot) };
    let remove: unsafe extern "system" fn(u64, u32) =
        unsafe { std::mem::transmute(g.base + 0x0046_91a0) };
    unsafe { remove(comp, slot) };
    Some(slot)
}

unsafe fn rebuild_look(g: &Game, veh: u64, comp: u64) {
    let rebuild: unsafe extern "system" fn(u64, u64, u32, u64) -> u64 =
        unsafe { std::mem::transmute(g.base + 0x0082_c970) };
    unsafe { rebuild(comp + 0x10, veh, 0xb, comp + 0x60) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstalledPart {
    pub item_hash: u32,
    pub slot_hash: Option<u32>,
}

/// Returns only unambiguous performance upgrades from the current vehicle's live kit.
/// A slot is selectable when runtime discovery exposes exactly one accepted part for it.
/// Multiple candidates are skipped because Vidi has no runtime part-name/stage ranking API.
pub fn unambiguous_performance_upgrade_plan(
    slots: &[u32],
    parts: &[InstalledPart],
) -> Vec<InstalledPart> {
    const PERFORMANCE_SLOT_NAMES: [&str; 7] = [
        "modEngine",
        "modBrakes",
        "modTransmission",
        "modSuspension",
        "modTurbo",
        "modIntake",
        "modEngineParts",
    ];
    let performance: std::collections::HashSet<u32> = PERFORMANCE_SLOT_NAMES
        .iter()
        .map(|name| crate::garage::joaat(name))
        .collect();
    let mut result = Vec::new();
    for &slot_hash in slots {
        if !performance.contains(&slot_hash) {
            continue;
        }
        let mut candidates = parts
            .iter()
            .filter(|part| part.slot_hash == Some(slot_hash))
            .map(|part| part.item_hash);
        let Some(item_hash) = candidates.next() else {
            continue;
        };
        if candidates.next().is_none() && item_hash != 0 {
            result.push(InstalledPart {
                item_hash,
                slot_hash: Some(slot_hash),
            });
        }
    }
    result.sort_by_key(|part| part.slot_hash);
    result
}

#[repr(C)]
#[derive(Default)]
struct RuntimeModList {
    capacity: u32,
    count: u32,
    data: u64,
}

const GET_VEHICLE_MOD_SLOTS_RVA: u64 = 0x0381_6DB0;
const GET_VEHICLE_MOD_SLOT_PARTS_RVA: u64 = 0x0381_7190;
const GET_VEHICLE_MOD_COMPONENT_RVA: u64 = 0x04E6_8150;
const FREE_RUNTIME_MOD_LIST_RVA: u64 = 0x04D9_C130;
const MAX_RUNTIME_MOD_SLOTS: u32 = 256;
const MAX_RUNTIME_MOD_PARTS_PER_SLOT: u32 = 4096;
const MAX_RUNTIME_MOD_PARTS: usize = 32_768;
const MAX_INSTALLED_VEHICLE_MODS: u32 = 512;

fn valid_runtime_mod_list(capacity: u32, count: u32, limit: u32) -> bool {
    count <= capacity && count <= limit
}

/// Reads and releases a game-owned list. Must run on the game thread and only with the
/// matching 1.0.2.1 function layout.
unsafe fn take_runtime_mod_list(
    base: u64,
    list: &mut RuntimeModList,
    limit: u32,
) -> Option<Vec<u32>> {
    let shape_ok = valid_runtime_mod_list(list.capacity, list.count, limit);
    let data_ok = list.count == 0 || ptr_ok(list.data);
    let items = (shape_ok && data_ok)
        .then(|| {
            (0..u64::from(list.count))
                .map(|i| read::<u32>(list.data + i * 4))
                .collect::<Option<Vec<_>>>()
        })
        .flatten();
    if ptr_ok(list.data) {
        let free: unsafe extern "system" fn(u64) =
            unsafe { std::mem::transmute(base + FREE_RUNTIME_MOD_LIST_RVA) };
        unsafe { free(list.data) };
        list.data = 0;
    }
    items
}

/// Returns the slots and accepted parts exposed by this live vehicle's actual mod kit.
/// The native list functions are build-specific; fail closed on any other executable.
pub fn runtime_vehicle_parts(g: &Game, vehicle: u64) -> Option<Vec<InstalledPart>> {
    if g.build.name != "1.0.2.1" || !is_live_vehicle(g, vehicle) {
        return None;
    }
    let base = g.base;
    crate::gamethread::call(move || unsafe {
        let ecs = read::<u32>(vehicle + 0x9c).filter(|&ecs| ecs != 0)?;
        let slots_fn: unsafe extern "system" fn(u32, *mut RuntimeModList) =
            std::mem::transmute(base + GET_VEHICLE_MOD_SLOTS_RVA);
        let mut slots = RuntimeModList::default();
        slots_fn(ecs, &mut slots);
        let slots = take_runtime_mod_list(base, &mut slots, MAX_RUNTIME_MOD_SLOTS)?;
        let parts_fn: unsafe extern "system" fn(u32, u32, *mut RuntimeModList) =
            std::mem::transmute(base + GET_VEHICLE_MOD_SLOT_PARTS_RVA);
        let mut parts = Vec::new();
        for slot_hash in slots.into_iter().filter(|&slot| slot != 0) {
            let mut slot_parts = RuntimeModList::default();
            parts_fn(ecs, slot_hash, &mut slot_parts);
            let items =
                take_runtime_mod_list(base, &mut slot_parts, MAX_RUNTIME_MOD_PARTS_PER_SLOT)?;
            if parts.len().saturating_add(items.len()) > MAX_RUNTIME_MOD_PARTS {
                return None;
            }
            parts.extend(
                items
                    .into_iter()
                    .filter(|&item_hash| item_hash != 0)
                    .map(|item_hash| InstalledPart {
                        item_hash,
                        slot_hash: Some(slot_hash),
                    }),
            );
        }
        sort_installed_parts(&mut parts);
        parts.dedup();
        Some(parts)
    })
    .flatten()
}

/// Returns every mod slot reported by the live vehicle's kit, including slots with no fitted
/// item. The returned hashes are runtime data and must not be treated as a static game catalog.
pub fn runtime_vehicle_slot_hashes(g: &Game, vehicle: u64) -> Option<Vec<u32>> {
    if g.build.name != "1.0.2.1" || !is_live_vehicle(g, vehicle) {
        return None;
    }
    let base = g.base;
    crate::gamethread::call(move || unsafe {
        let ecs = read::<u32>(vehicle + 0x9c).filter(|&ecs| ecs != 0)?;
        let slots_fn: unsafe extern "system" fn(u32, *mut RuntimeModList) =
            std::mem::transmute(base + GET_VEHICLE_MOD_SLOTS_RVA);
        let mut slots = RuntimeModList::default();
        slots_fn(ecs, &mut slots);
        let mut hashes = take_runtime_mod_list(base, &mut slots, MAX_RUNTIME_MOD_SLOTS)?;
        hashes.retain(|&slot| slot != 0);
        hashes.sort_unstable();
        hashes.dedup();
        Some(hashes)
    })
    .flatten()
}

/// Reads the fitted mod kit and every installed mod item from the build-verified vehicle
/// component. The result includes items the active slot list does not enumerate.
pub fn runtime_vehicle_build_parts(
    g: &Game,
    vehicle: u64,
) -> Option<(Option<u32>, Vec<InstalledPart>)> {
    if g.build.name != "1.0.2.1" || !is_live_vehicle(g, vehicle) {
        return None;
    }
    let model_hash = vehicle_model_hash(vehicle)?;
    let identity = vehicle_handle_identity(g, vehicle)?;
    let base = g.base;
    let game = Game {
        base: g.base,
        build: g.build,
    };
    let result = crate::gamethread::call(move || unsafe {
        if !is_live_vehicle(&game, vehicle) || vehicle_model_hash(vehicle) != Some(model_hash) {
            return None;
        }
        let ecs = read::<u32>(vehicle + 0x9c).filter(|&ecs| ecs != 0)?;
        let component_of: unsafe extern "system" fn(u32) -> u64 =
            std::mem::transmute(base + GET_VEHICLE_MOD_COMPONENT_RVA);
        let component = component_of(ecs);
        if !ptr_ok(component) {
            return None;
        }
        let kit_hash = read::<u32>(component + 0x2e0).filter(|&hash| hash != 0);
        let count = read::<u32>(component + 0x304)?;
        if count > MAX_INSTALLED_VEHICLE_MODS {
            return None;
        }
        let list = read::<u64>(component + 0x308)?;
        if count != 0 && !ptr_ok(list) {
            return None;
        }
        let mut parts = Vec::with_capacity(count as usize);
        for index in 0..u64::from(count) {
            let item = read::<u64>(list + index * 8).filter(|&item| ptr_ok(item))?;
            if read::<u8>(item + 0x19) != Some(1) {
                return None;
            }
            let item_hash = read::<u32>(item + 0x20).filter(|&hash| hash != 0)?;
            let slot_hash = read::<u64>(item + 0x10)
                .filter(|&meta| ptr_ok(meta))
                .and_then(|meta| read::<u32>(meta + 0x0c))
                .filter(|&hash| hash != 0);
            if parts
                .iter()
                .any(|part: &InstalledPart| part.item_hash == item_hash)
            {
                return None;
            }
            parts.push(InstalledPart {
                item_hash,
                slot_hash,
            });
        }
        Some((kit_hash, parts))
    })
    .flatten()?;
    vehicle_target_matches(g, vehicle, model_hash, identity, false).then_some(result)
}

/// Reconciles fitted items that are outside the active kit's enumerated slot list.
/// It accepts only items captured from an identical model and fitted kit, verifies the
/// resulting component contents, and attempts to restore the previous set on failure.
pub(crate) fn restore_runtime_loose_vehicle_parts(
    g: &Game,
    vehicle: u64,
    model_hash: u64,
    identity: [u64; 2],
    require_current: bool,
    slots: &[u32],
    expected_kit_hash: Option<u32>,
    desired: &[u32],
) -> bool {
    if g.build.name != "1.0.2.1"
        || desired.len() > crate::vehicle_builds::MAX_LOOSE_PARTS_PER_BUILD
        || desired.contains(&0)
        || desired
            .iter()
            .enumerate()
            .any(|(i, item)| desired[..i].contains(item))
        || !vehicle_target_matches(g, vehicle, model_hash, identity, require_current)
    {
        return false;
    }
    let Some((kit_hash, installed)) = runtime_vehicle_build_parts(g, vehicle) else {
        return false;
    };
    if kit_hash != expected_kit_hash {
        return false;
    }
    let loose = |items: &[InstalledPart]| {
        let mut values: Vec<u32> = items
            .iter()
            .filter(|part| part.slot_hash.is_none_or(|slot| !slots.contains(&slot)))
            .map(|part| part.item_hash)
            .collect();
        values.sort_unstable();
        values.dedup();
        values
    };
    let mut wanted = desired.to_vec();
    wanted.sort_unstable();
    let before = loose(&installed);
    if before == wanted {
        return true;
    }
    if !change_runtime_loose_vehicle_parts(
        g,
        vehicle,
        model_hash,
        identity,
        require_current,
        &before,
        &wanted,
    ) {
        std::thread::sleep(std::time::Duration::from_millis(400));
        if vehicle_target_matches(g, vehicle, model_hash, identity, require_current)
            && let Some((kit, parts)) = runtime_vehicle_build_parts(g, vehicle)
            && kit == expected_kit_hash
        {
            let current = loose(&parts);
            let _ = change_runtime_loose_vehicle_parts(
                g,
                vehicle,
                model_hash,
                identity,
                require_current,
                &current,
                &before,
            );
        }
        return false;
    }
    std::thread::sleep(std::time::Duration::from_millis(400));
    let observed = vehicle_target_matches(g, vehicle, model_hash, identity, require_current)
        .then(|| runtime_vehicle_build_parts(g, vehicle))
        .flatten();
    if observed
        .as_ref()
        .is_some_and(|(kit, parts)| *kit == expected_kit_hash && loose(parts) == wanted)
    {
        return true;
    }
    if vehicle_target_matches(g, vehicle, model_hash, identity, require_current)
        && let Some((kit, parts)) = runtime_vehicle_build_parts(g, vehicle)
        && kit == expected_kit_hash
    {
        let current = loose(&parts);
        let _ = change_runtime_loose_vehicle_parts(
            g,
            vehicle,
            model_hash,
            identity,
            require_current,
            &current,
            &before,
        );
    }
    false
}

fn change_runtime_loose_vehicle_parts(
    g: &Game,
    vehicle: u64,
    model_hash: u64,
    identity: [u64; 2],
    require_current: bool,
    from: &[u32],
    to: &[u32],
) -> bool {
    if !vehicle_target_matches(g, vehicle, model_hash, identity, require_current) {
        return false;
    }
    let remove: Vec<u32> = from
        .iter()
        .filter(|item| !to.contains(item))
        .copied()
        .collect();
    let add: Vec<u32> = to
        .iter()
        .filter(|item| !from.contains(item))
        .copied()
        .collect();
    let base = g.base;
    crate::scriptthread::call(move || {
        let handle = script_vehicle_target_handle(base, vehicle, identity, require_current)?;
        for item in remove {
            crate::scriptthread::native(
                REMOVE_VEHICLE_MOD_ITEM,
                &[handle[0], handle[1], u64::from(item)],
            )?;
        }
        for item in add {
            crate::scriptthread::native(
                FIT_VEHICLE_MOD_ITEM,
                &[handle[0], handle[1], u64::from(item), 0],
            )?;
        }
        Some(())
    })
    .flatten()
    .is_some()
}

/// Reads the current player's state for each requested vehicle slot in one script-thread task.
pub fn current_vehicle_mod_slot_states(
    g: &Game,
    vehicle: u64,
    slots: &[u32],
) -> Option<Vec<(u32, RuntimeModSlotState)>> {
    if slots.is_empty()
        || slots.len() > MAX_RUNTIME_MOD_SLOTS as usize
        || slots.contains(&0)
        || !is_live_vehicle(g, vehicle)
        || current_player_vehicle(g) != Some(vehicle)
    {
        return None;
    }
    let base = g.base;
    let slots = slots.to_vec();
    crate::scriptthread::call(move || {
        let handle = script_current_vehicle_handle(base, vehicle)?;
        slots
            .into_iter()
            .map(|slot_hash| {
                let result = crate::scriptthread::native(
                    GET_VEHICLE_MOD_SLOT,
                    &[handle[0], handle[1], u64::from(slot_hash)],
                )?[0] as u32;
                Some((slot_hash, runtime_mod_slot_state(result, slot_hash)?))
            })
            .collect::<Option<Vec<_>>>()
    })
    .flatten()
}

/// Reads mod slots on any live vehicle by its entity handle. Unlike the current-vehicle API,
/// this is intended for a just-spawned vehicle that has not been occupied by the player.
pub(crate) fn live_vehicle_mod_slot_states(
    g: &Game,
    vehicle: u64,
    slots: &[u32],
) -> Option<Vec<(u32, RuntimeModSlotState)>> {
    if g.build.name != "1.0.2.1"
        || slots.is_empty()
        || slots.len() > MAX_RUNTIME_MOD_SLOTS as usize
        || slots.contains(&0)
        || !is_live_vehicle(g, vehicle)
    {
        return None;
    }
    let identity = vehicle_handle_identity(g, vehicle)?;
    let base = g.base;
    let slots = slots.to_vec();
    crate::scriptthread::call(move || {
        let handle = script_vehicle_target_handle(base, vehicle, identity, false)?;
        slots
            .into_iter()
            .map(|slot_hash| {
                let result = crate::scriptthread::native(
                    GET_VEHICLE_MOD_SLOT,
                    &[handle[0], handle[1], u64::from(slot_hash)],
                )?[0] as u32;
                Some((slot_hash, runtime_mod_slot_state(result, slot_hash)?))
            })
            .collect::<Option<Vec<_>>>()
    })
    .flatten()
}

pub(crate) fn live_vehicle_mod_slot_state(
    g: &Game,
    vehicle: u64,
    slot_hash: u32,
) -> Option<RuntimeModSlotState> {
    live_vehicle_mod_slot_states(g, vehicle, &[slot_hash])?
        .first()
        .map(|(_, state)| *state)
}

pub fn runtime_vehicle_slot_contains(
    g: &Game,
    vehicle: u64,
    slot_hash: u32,
    item_hash: u32,
) -> Option<bool> {
    if g.build.name != "1.0.2.1" || slot_hash == 0 || !is_live_vehicle(g, vehicle) {
        return None;
    }
    let base = g.base;
    crate::gamethread::call(move || unsafe {
        let ecs = read::<u32>(vehicle + 0x9c).filter(|&ecs| ecs != 0)?;
        let parts_fn: unsafe extern "system" fn(u32, u32, *mut RuntimeModList) =
            std::mem::transmute(base + GET_VEHICLE_MOD_SLOT_PARTS_RVA);
        let mut slot_parts = RuntimeModList::default();
        parts_fn(ecs, slot_hash, &mut slot_parts);
        take_runtime_mod_list(base, &mut slot_parts, MAX_RUNTIME_MOD_PARTS_PER_SLOT)
            .map(|items| items.contains(&item_hash))
    })
    .flatten()
}

fn group_runtime_game_parts(parts: impl IntoIterator<Item = (u32, u32)>) -> RuntimeGamePartCatalog {
    let mut catalog = std::collections::HashMap::<u32, Vec<u32>>::new();
    for (item_hash, slot_hash) in parts {
        if item_hash != 0 && slot_hash != 0 {
            catalog.entry(slot_hash).or_default().push(item_hash);
        }
    }
    for items in catalog.values_mut() {
        items.sort_unstable();
        items.dedup();
    }
    catalog
}

/// Classifies the live item registry through the game's item-to-slot native, in bounded
/// batches. This replaces Kerosene's extracted all-parts table without copying game data.
fn runtime_game_part_catalog(g: &Game) -> Option<RuntimeGamePartCatalog> {
    if g.build.name != "1.0.2.1"
        || crate::scriptthread::handler(GET_VEHICLE_MOD_ITEM_SLOT).is_none()
    {
        return None;
    }
    let cache = RUNTIME_GAME_PART_CATALOG.get_or_init(|| std::sync::Mutex::new(None));
    let mut cache = cache.lock().ok()?;
    if let Some(catalog) = cache.as_ref() {
        return Some(catalog.clone());
    }
    let mut items: Vec<u32> = item_defs(g).keys().copied().collect();
    if items.len() > MAX_RUNTIME_GAME_PART_ITEMS {
        return None;
    }
    items.sort_unstable();
    let mut classified = Vec::new();
    for batch in items.chunks(RUNTIME_GAME_PART_BATCH) {
        let batch = batch.to_vec();
        let mut parts = crate::scriptthread::call(move || {
            batch
                .into_iter()
                .filter_map(|item_hash| {
                    let slot = crate::scriptthread::native(
                        GET_VEHICLE_MOD_ITEM_SLOT,
                        &[u64::from(item_hash)],
                    )?[0] as u32;
                    (slot != 0).then_some((item_hash, slot))
                })
                .collect::<Vec<_>>()
        })?;
        classified.append(&mut parts);
    }
    let catalog = group_runtime_game_parts(classified);
    *cache = Some(catalog.clone());
    Some(catalog)
}

pub fn runtime_game_parts_for_slot(g: &Game, slot_hash: u32) -> Option<Vec<InstalledPart>> {
    if slot_hash == 0 {
        return None;
    }
    runtime_game_part_catalog(g).map(|catalog| {
        catalog
            .get(&slot_hash)
            .into_iter()
            .flatten()
            .copied()
            .map(|item_hash| InstalledPart {
                item_hash,
                slot_hash: Some(slot_hash),
            })
            .collect()
    })
}

pub fn sort_installed_parts(parts: &mut [InstalledPart]) {
    parts.sort_by_key(|part| {
        (
            part.slot_hash.is_none(),
            part.slot_hash.unwrap_or_default(),
            part.item_hash,
        )
    });
}

pub fn installed(g: &Game, veh: u64) -> Vec<InstalledPart> {
    installed_checked(g, veh).unwrap_or_default()
}

fn parts_from_runtime(
    entries: &[(u32, u32)],
    slots: &std::collections::HashMap<u32, u32>,
) -> Vec<InstalledPart> {
    let mut parts: Vec<InstalledPart> = entries
        .iter()
        .filter_map(|&(item_hash, _)| {
            Some(InstalledPart {
                item_hash,
                slot_hash: Some(*slots.get(&item_hash)?),
            })
        })
        .collect();
    sort_installed_parts(&mut parts);
    parts.dedup();
    parts
}

pub fn runtime_parts_for_model(g: &Game, model_hash: u64) -> Vec<InstalledPart> {
    let slots = item_slots(g);
    appearance(g)
        .get(&model_hash)
        .map_or_else(Vec::new, |entries| parts_from_runtime(entries, slots))
}

pub fn is_runtime_part_for_model(g: &Game, model_hash: u64, part: InstalledPart) -> bool {
    part.slot_hash.is_some() && runtime_parts_for_model(g, model_hash).contains(&part)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimePartFitOutcome {
    Installed,
    AlreadyInstalled,
    VehicleChanged,
    NotCompatible,
    ReadFailed,
    Unverified,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeModSlotState {
    Empty,
    Item(u32),
    Unknown,
}

const GET_VEHICLE_MOD_SLOT: u64 = 0x5F92_5840_40AF_FA8B;
const FIT_VEHICLE_MOD_ITEM: u64 = 0xF8D9_720A_B963_3C40;
const REMOVE_VEHICLE_MOD_ITEM: u64 = 0xBAF4_5734_DD93_7C4E;
const GET_VEHICLE_MOD_ITEM_SLOT: u64 = 0xAC7E_989C_A030_3B7A;
const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;
const MAX_RUNTIME_GAME_PART_ITEMS: usize = 65_536;
const RUNTIME_GAME_PART_BATCH: usize = 1_000;

type RuntimeGamePartCatalog = std::collections::HashMap<u32, Vec<u32>>;

static RUNTIME_GAME_PART_CATALOG: std::sync::OnceLock<
    std::sync::Mutex<Option<RuntimeGamePartCatalog>>,
> = std::sync::OnceLock::new();

fn slot_result_is_item(result: u32, slot_hash: u32, item_hash: u32) -> bool {
    result != slot_hash && result == item_hash
}

fn runtime_mod_slot_state(result: u32, slot_hash: u32) -> Option<RuntimeModSlotState> {
    if slot_hash == 0 {
        return None;
    }
    Some(match result {
        0 => RuntimeModSlotState::Empty,
        value if value == slot_hash => RuntimeModSlotState::Unknown,
        value => RuntimeModSlotState::Item(value),
    })
}

fn script_current_vehicle_handle(base: u64, vehicle: u64) -> Option<[u64; 2]> {
    let handle = crate::scriptthread::handle_of(base, vehicle);
    if handle[0] == 0 {
        return None;
    }
    let ped = crate::scriptthread::native(crate::scriptthread::PLAYER_PED_ID, &[])?;
    let current = crate::scriptthread::native(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0])?;
    ([current[0], current[1]] == handle).then_some(handle)
}

fn script_vehicle_target_handle(
    base: u64,
    vehicle: u64,
    identity: [u64; 2],
    require_current: bool,
) -> Option<[u64; 2]> {
    let handle = crate::scriptthread::handle_of(base, vehicle);
    if handle[0] == 0 || handle != identity {
        return None;
    }
    if require_current {
        let ped = crate::scriptthread::native(crate::scriptthread::PLAYER_PED_ID, &[])?;
        let current = crate::scriptthread::native(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0])?;
        if [current[0], current[1]] != handle {
            return None;
        }
    }
    Some(handle)
}

fn current_vehicle_matches(g: &Game, vehicle: u64, model_hash: u64) -> bool {
    is_live_vehicle(g, vehicle)
        && current_player_vehicle(g) == Some(vehicle)
        && vehicle_model_hash(vehicle) == Some(model_hash)
}

pub(crate) fn vehicle_target_matches(
    g: &Game,
    vehicle: u64,
    model_hash: u64,
    identity: [u64; 2],
    require_current: bool,
) -> bool {
    if !is_live_vehicle(g, vehicle) {
        return false;
    }
    let model_matches = vehicle_model_hash(vehicle) == Some(model_hash);
    let identity_matches = vehicle_handle_identity(g, vehicle) == Some(identity);
    let is_current = require_current && current_player_vehicle(g) == Some(vehicle);
    vehicle_target_is_valid(
        true,
        model_matches,
        identity_matches,
        is_current,
        require_current,
    )
}

fn vehicle_target_is_valid(
    live: bool,
    model_matches: bool,
    identity_matches: bool,
    is_current: bool,
    require_current: bool,
) -> bool {
    live && model_matches && identity_matches && (!require_current || is_current)
}

pub fn vehicle_handle_identity(g: &Game, vehicle: u64) -> Option<[u64; 2]> {
    if !is_live_vehicle(g, vehicle) {
        return None;
    }
    let base = g.base;
    crate::scriptthread::call(move || {
        let handle = crate::scriptthread::handle_of(base, vehicle);
        (handle[0] != 0).then_some(handle)
    })
    .flatten()
}

fn read_vehicle_mod_slot(g: &Game, vehicle: u64, slot_hash: u32) -> Option<u32> {
    let identity = vehicle_handle_identity(g, vehicle)?;
    read_vehicle_mod_slot_for_target(g, vehicle, slot_hash, identity, true)
}

fn read_vehicle_mod_slot_for_target(
    g: &Game,
    vehicle: u64,
    slot_hash: u32,
    identity: [u64; 2],
    require_current: bool,
) -> Option<u32> {
    let base = g.base;
    crate::scriptthread::call(move || {
        script_vehicle_target_handle(base, vehicle, identity, require_current)
            .and_then(|handle| {
                crate::scriptthread::native(
                    GET_VEHICLE_MOD_SLOT,
                    &[handle[0], handle[1], u64::from(slot_hash)],
                )
            })
            .map(|result| result[0] as u32)
    })
    .flatten()
}

/// Reads the driver's current vehicle slot without treating the native's slot-hash sentinel as an item.
pub fn current_vehicle_mod_slot_state(
    g: &Game,
    vehicle: u64,
    slot_hash: u32,
) -> Option<RuntimeModSlotState> {
    if !is_live_vehicle(g, vehicle) || current_player_vehicle(g) != Some(vehicle) {
        return None;
    }
    runtime_mod_slot_state(read_vehicle_mod_slot(g, vehicle, slot_hash)?, slot_hash)
}

/// Replaces one runtime-discovered part in the current vehicle's slot and checks the result.
/// The game fit native is tried first; the game's own item-definition add routine is the fallback
/// for an item the current kit refuses, matching the behavior documented for build 1.0.2.1.
pub fn fit_runtime_part(
    g: &Game,
    vehicle: u64,
    model_hash: u64,
    part: InstalledPart,
) -> RuntimePartFitOutcome {
    fit_runtime_part_for_target(g, vehicle, model_hash, part, true)
}

/// Fits a runtime-discovered item to any verified live vehicle. The current-vehicle API remains
/// driver-only. Callers must still hold the intended model and entity identity.
pub(crate) fn fit_runtime_part_for_live_vehicle(
    g: &Game,
    vehicle: u64,
    model_hash: u64,
    part: InstalledPart,
) -> RuntimePartFitOutcome {
    fit_runtime_part_for_target(g, vehicle, model_hash, part, false)
}

fn fit_runtime_part_for_target(
    g: &Game,
    vehicle: u64,
    model_hash: u64,
    part: InstalledPart,
    require_current: bool,
) -> RuntimePartFitOutcome {
    let Some(slot_hash) = part.slot_hash else {
        return RuntimePartFitOutcome::NotCompatible;
    };
    let Some(identity) = vehicle_handle_identity(g, vehicle) else {
        return RuntimePartFitOutcome::VehicleChanged;
    };
    if !vehicle_target_matches(g, vehicle, model_hash, identity, require_current) {
        return RuntimePartFitOutcome::VehicleChanged;
    }
    if runtime_vehicle_slot_contains(g, vehicle, slot_hash, part.item_hash) != Some(true) {
        return RuntimePartFitOutcome::NotCompatible;
    }
    let Some(installed) = installed_checked(g, vehicle) else {
        return RuntimePartFitOutcome::ReadFailed;
    };
    if installed.contains(&part) {
        return RuntimePartFitOutcome::AlreadyInstalled;
    }

    let old_items: Vec<u32> = installed
        .iter()
        .filter(|installed| {
            installed.slot_hash == Some(slot_hash) && installed.item_hash != part.item_hash
        })
        .map(|installed| installed.item_hash)
        .collect();
    let base = g.base;
    let (item_slot, current_slot_item) = match crate::scriptthread::call(move || {
        let handle = script_vehicle_target_handle(base, vehicle, identity, require_current)?;
        let item_slot = crate::scriptthread::native(
            GET_VEHICLE_MOD_ITEM_SLOT,
            &[u64::from(part.item_hash)],
        )?[0] as u32;
        let current = crate::scriptthread::native(
            GET_VEHICLE_MOD_SLOT,
            &[handle[0], handle[1], u64::from(slot_hash)],
        )?[0] as u32;
        Some((item_slot, current))
    })
    .flatten()
    {
        Some(result) => result,
        None => return RuntimePartFitOutcome::ReadFailed,
    };
    if item_slot != slot_hash {
        return RuntimePartFitOutcome::NotCompatible;
    }
    // A slot hash in the result cell means the read native could not answer; it is not an item.
    if slot_result_is_item(current_slot_item, slot_hash, part.item_hash) {
        return RuntimePartFitOutcome::AlreadyInstalled;
    }
    let mut to_remove = old_items;
    if current_slot_item != 0
        && current_slot_item != slot_hash
        && current_slot_item != part.item_hash
        && !to_remove.contains(&current_slot_item)
    {
        to_remove.push(current_slot_item);
    }
    let base = g.base;
    let removed_and_fit = crate::scriptthread::call(move || {
        let Some(handle) = script_vehicle_target_handle(base, vehicle, identity, require_current)
        else {
            return false;
        };
        for item in to_remove {
            if crate::scriptthread::native(
                REMOVE_VEHICLE_MOD_ITEM,
                &[handle[0], handle[1], u64::from(item)],
            )
            .is_none()
            {
                return false;
            }
        }
        crate::scriptthread::native(
            FIT_VEHICLE_MOD_ITEM,
            &[handle[0], handle[1], u64::from(part.item_hash), 0],
        )
        .is_some()
    })
    .unwrap_or(false);
    if !removed_and_fit {
        return RuntimePartFitOutcome::ReadFailed;
    }

    std::thread::sleep(std::time::Duration::from_millis(400));
    if !vehicle_target_matches(g, vehicle, model_hash, identity, require_current) {
        return RuntimePartFitOutcome::VehicleChanged;
    }
    if read_vehicle_mod_slot_for_target(g, vehicle, slot_hash, identity, require_current)
        .is_some_and(|item| slot_result_is_item(item, slot_hash, part.item_hash))
    {
        return RuntimePartFitOutcome::Installed;
    }

    // Some valid parts aren't accepted by the current kit's fit native. The build's existing
    // item-definition add path has no kit check, so use it only after the fit attempt missed.
    if !vehicle_target_matches(g, vehicle, model_hash, identity, require_current)
        || !install_item(g, vehicle, part.item_hash)
    {
        return RuntimePartFitOutcome::Unverified;
    }
    std::thread::sleep(std::time::Duration::from_millis(400));
    if !vehicle_target_matches(g, vehicle, model_hash, identity, require_current) {
        return RuntimePartFitOutcome::VehicleChanged;
    }
    if read_vehicle_mod_slot_for_target(g, vehicle, slot_hash, identity, require_current)
        .is_some_and(|item| slot_result_is_item(item, slot_hash, part.item_hash))
        || installed_checked(g, vehicle).is_some_and(|items| items.contains(&part))
    {
        RuntimePartFitOutcome::Installed
    } else {
        RuntimePartFitOutcome::Unverified
    }
}

/// Fits a part from the full runtime item catalog. The game's internal add routine skips the
/// vehicle-kit restriction; keep this path explicit because the result may not render correctly.
pub fn fit_runtime_catalog_part(
    g: &Game,
    vehicle: u64,
    model_hash: u64,
    part: InstalledPart,
) -> RuntimePartFitOutcome {
    let Some(slot_hash) = part.slot_hash else {
        return RuntimePartFitOutcome::NotCompatible;
    };
    if !current_vehicle_matches(g, vehicle, model_hash) {
        return RuntimePartFitOutcome::VehicleChanged;
    }
    let Some(parts) = runtime_game_parts_for_slot(g, slot_hash) else {
        return RuntimePartFitOutcome::ReadFailed;
    };
    if !parts.contains(&part) {
        return RuntimePartFitOutcome::NotCompatible;
    }
    let Some(installed) = installed_checked(g, vehicle) else {
        return RuntimePartFitOutcome::ReadFailed;
    };
    if installed
        .iter()
        .any(|item| item.item_hash == part.item_hash)
    {
        return RuntimePartFitOutcome::AlreadyInstalled;
    }
    let old_items: Vec<u32> = installed
        .iter()
        .filter(|item| item.slot_hash == Some(slot_hash))
        .map(|item| item.item_hash)
        .collect();
    let base = g.base;
    let (item_slot, current_slot_item) = match crate::scriptthread::call(move || {
        let handle = script_current_vehicle_handle(base, vehicle)?;
        let item_slot = crate::scriptthread::native(
            GET_VEHICLE_MOD_ITEM_SLOT,
            &[u64::from(part.item_hash)],
        )?[0] as u32;
        let current = crate::scriptthread::native(
            GET_VEHICLE_MOD_SLOT,
            &[handle[0], handle[1], u64::from(slot_hash)],
        )?[0] as u32;
        Some((item_slot, current))
    })
    .flatten()
    {
        Some(result) => result,
        None => return RuntimePartFitOutcome::ReadFailed,
    };
    if item_slot != slot_hash {
        return RuntimePartFitOutcome::NotCompatible;
    }
    if slot_result_is_item(current_slot_item, slot_hash, part.item_hash) {
        return RuntimePartFitOutcome::AlreadyInstalled;
    }
    let mut to_remove = old_items;
    if current_slot_item != 0
        && current_slot_item != slot_hash
        && !to_remove.contains(&current_slot_item)
    {
        to_remove.push(current_slot_item);
    }
    let base = g.base;
    let removed = crate::scriptthread::call(move || {
        let Some(handle) = script_current_vehicle_handle(base, vehicle) else {
            return false;
        };
        for item in to_remove {
            if crate::scriptthread::native(
                REMOVE_VEHICLE_MOD_ITEM,
                &[handle[0], handle[1], u64::from(item)],
            )
            .is_none()
            {
                return false;
            }
        }
        true
    })
    .unwrap_or(false);
    if !removed
        || !current_vehicle_matches(g, vehicle, model_hash)
        || !install_item(g, vehicle, part.item_hash)
    {
        return RuntimePartFitOutcome::Unverified;
    }
    std::thread::sleep(std::time::Duration::from_millis(400));
    if !current_vehicle_matches(g, vehicle, model_hash) {
        return RuntimePartFitOutcome::VehicleChanged;
    }
    if read_vehicle_mod_slot(g, vehicle, slot_hash)
        .is_some_and(|item| slot_result_is_item(item, slot_hash, part.item_hash))
        || installed_checked(g, vehicle)
            .is_some_and(|items| items.iter().any(|item| item.item_hash == part.item_hash))
    {
        RuntimePartFitOutcome::Installed
    } else {
        RuntimePartFitOutcome::Unverified
    }
}

pub fn installed_checked(g: &Game, veh: u64) -> Option<Vec<InstalledPart>> {
    if !is_live_vehicle(g, veh) {
        return None;
    }
    let g2 = *g;
    let items = crate::gamethread::call(move || unsafe {
        let component = read::<u32>(veh + 0x9c)?;
        let comp_of: unsafe extern "system" fn(u32) -> u64 =
            std::mem::transmute(g2.base + 0x04e6_8150);
        let comp = comp_of(component);
        if !ptr_ok(comp) {
            return None;
        }
        let n = read::<u32>(comp + 0x304)?;
        if n > 512 {
            return None;
        }
        let list = read::<u64>(comp + 0x308)?;
        if n > 0 && !ptr_ok(list) {
            return None;
        }
        (0..u64::from(n))
            .map(|i| {
                let definition = read::<u64>(list + 8 * i)?;
                if !ptr_ok(definition) {
                    return None;
                }
                read::<u32>(definition + 0x20)
            })
            .collect::<Option<Vec<_>>>()
    })
    .flatten()?;
    let slots = item_slots(g);
    let mut parts: Vec<InstalledPart> = items
        .into_iter()
        .map(|item_hash| InstalledPart {
            item_hash,
            slot_hash: slots.get(&item_hash).copied(),
        })
        .collect();
    sort_installed_parts(&mut parts);
    Some(parts)
}

pub fn has_item(g: &Game, veh: u64, item: u32) -> bool {
    has_item_checked(g, veh, item).unwrap_or(false)
}

pub fn has_item_checked(g: &Game, veh: u64, item: u32) -> Option<bool> {
    if !is_live_vehicle(g, veh) {
        return None;
    }
    let g = *g;
    crate::gamethread::call(move || has_item_here_checked(&g, veh, item)).flatten()
}

pub fn has_item_here(g: &Game, veh: u64, item: u32) -> bool {
    has_item_here_checked(g, veh, item).unwrap_or(false)
}

pub fn has_item_here_checked(g: &Game, veh: u64, item: u32) -> Option<bool> {
    unsafe {
        let comp_of: unsafe extern "system" fn(u32) -> u64 =
            std::mem::transmute(g.base + 0x04e6_8150);
        let comp = comp_of(read::<u32>(veh + 0x9c)?);
        if !ptr_ok(comp) {
            return None;
        }
        let n = read::<u32>(comp + 0x304)?;
        if n > 512 {
            return None;
        }
        let list = read::<u64>(comp + 0x308)?;
        if n > 0 && !ptr_ok(list) {
            return None;
        }
        for index in 0..u64::from(n) {
            let definition = read::<u64>(list + index * 8)?;
            if !ptr_ok(definition) {
                return None;
            }
            if read::<u32>(definition + 0x20)? == item {
                return Some(true);
            }
        }
        Some(false)
    }
}

pub const ADVANCED_TRACKER: u32 = 0xbcd8_a25f;

pub fn clear_slot(g: &Game, veh: u64, slot: u32) -> usize {
    let slots = item_slots(g);
    let g = *g;
    crate::gamethread::call(move || unsafe {
        let comp_of: unsafe extern "system" fn(u32) -> u64 =
            std::mem::transmute(g.base + 0x04e6_8150);
        let comp = comp_of(read::<u32>(veh + 0x9c).unwrap_or(0));
        if !ptr_ok(comp) {
            return 0;
        }
        let (n, list) = (
            read::<u32>(comp + 0x304).unwrap_or(0),
            read::<u64>(comp + 0x308).unwrap_or(0),
        );
        let hit: Vec<u64> = (0..u64::from(n.min(512)))
            .filter_map(|i| read::<u64>(list + 8 * i).filter(|&d| ptr_ok(d)))
            .filter(|&d| read::<u32>(d + 0x20).and_then(|it| slots.get(&it)) == Some(&slot))
            .collect();
        let k = hit
            .iter()
            .filter(|&&d| remove_def(&g, comp, d).is_some())
            .count();
        if k > 0 {
            rebuild_look(&g, veh, comp);
        }
        log!(
            "clear_slot {slot:#x} on {veh:#x}: {k} removed, list {n} -> {}",
            read::<u32>(comp + 0x304).unwrap_or(0)
        );
        k
    })
    .unwrap_or(0)
}

pub fn set_paint(g: &Game, veh: u64, hash: Option<u32>) -> Option<u32> {
    respray(g, veh, 0x38, hash)
}

pub fn set_finish(g: &Game, veh: u64, hash: Option<u32>) -> Option<u32> {
    respray(g, veh, 0x20, hash)
}

fn respray(g: &Game, veh: u64, vs: u64, hash: Option<u32>) -> Option<u32> {
    let g = *g;
    crate::gamethread::call(move || unsafe {
        let comp_of: unsafe extern "system" fn(u32) -> u64 =
            std::mem::transmute(g.base + 0x04e6_8150);
        let comp = comp_of(read::<u32>(veh + 0x9c).unwrap_or(0));
        if !ptr_ok(comp) {
            return None;
        }
        let (n, list) = (
            read::<u32>(comp + 0x304).unwrap_or(0),
            read::<u64>(comp + 0x308).unwrap_or(0),
        );
        let value_of = |d: u64, j: u64| {
            read::<u64>(d + 0x30)
                .and_then(|s| read::<u64>(s + 8 * j))
                .and_then(|it| read::<u64>(it + 0x10))
                .filter(|&v| ptr_ok(v))
        };
        let table = |v: u64| {
            let same = |x: u64| {
                read::<u64>(x) == read::<u64>(v) && read::<u32>(x + 0x10) == read::<u32>(v + 0x10)
            };
            let mut lo = v;
            while v - lo < vs * 4096 && same(lo - vs) {
                lo -= vs;
            }
            let mut hi = v;
            while hi - v < vs * 4096 && same(hi + vs) {
                hi += vs;
            }
            (lo, hi)
        };
        let entries: Vec<(u64, u64, u64, u64)> = (0..u64::from(n.min(512)))
            .filter_map(|i| {
                let d = read::<u64>(list + 8 * i).filter(|&d| ptr_ok(d))?;
                (0..u64::from(read::<u32>(d + 0x2c)?.min(8))).find_map(|j| {
                    let v = value_of(d, j)?;
                    let slot_ok = matches!(
                        read::<u32>(v + 0x10),
                        Some(0xa161_30b6 | 0x7ed7_6b9f | 0x4c44_0679)
                    );
                    let (lo, hi) = table(v);
                    (slot_ok && hi - lo >= vs * 16).then_some((list + 8 * i, d, v, j))
                })
            })
            .collect();
        let &(_, _, v0, _) = entries.first()?;
        let has = |v: u64, c: u32| {
            let (lo, hi) = table(v);
            (0..=(hi - lo) / vs).any(|k| read::<u32>(lo + k * vs + 0x14) == Some(c))
        };
        let target = match hash {
            Some(h) => h,
            None => {
                let (lo, hi) = table(v0);
                let cur = read::<u32>(v0 + 0x14)?;
                let mut x = v0;
                loop {
                    x = if x >= hi { lo } else { x + vs };
                    let c = read::<u32>(x + 0x14)?;
                    if x == v0 || (c != cur && entries.iter().all(|&(_, _, v, _)| has(v, c))) {
                        break c;
                    }
                }
            }
        };
        let mut done = 0;
        for (at, d, v, j) in entries {
            let (lo, hi) = table(v);
            let Some(t) = (0..=(hi - lo) / vs)
                .map(|k| lo + k * vs)
                .find(|&x| read::<u32>(x + 0x14) == Some(target))
            else {
                continue;
            };
            let nd = (d as i64 + (t as i64 - v as i64) / vs as i64 * 0x80) as u64;
            if value_of(nd, j) == Some(t) {
                *(at as *mut u64) = nd;
                done += 1;
            }
        }
        log!("respray {vs:#x}: {done} entries -> {target:#x}");
        if done == 0 {
            return None;
        }
        let rebuild: unsafe extern "system" fn(u64, u64, u32, u64) -> u64 =
            std::mem::transmute(g.base + 0x0082_c970);
        rebuild(comp + 0x10, veh, 0xb, comp + 0x60);
        Some(target)
    })
    .flatten()
}

pub fn is_live_vehicle(g: &Game, v: u64) -> bool {
    let ptr = |x: u64| read::<u64>(x).filter(|&v| ptr_ok(v)).unwrap_or(0);
    let pool = ptr(g.base + g.build.offsets.entity_pools + 2 * 8);
    let (storage, elem, n, flags, occ) = (
        ptr(pool),
        u64::from(read::<u32>(pool + 8).unwrap_or(0)),
        read::<u32>(pool + 0xc).unwrap_or(0),
        ptr(pool + 0x28),
        read::<u32>(pool + 0x30).unwrap_or(0),
    );
    if elem == 0 || v < storage || (v - storage) % elem != 0 {
        return false;
    }
    let i = (v - storage) / elem;
    i < u64::from(n) && read::<u32>(flags + i * 4).unwrap_or(0) & occ == occ
}

pub fn vehicles_near(g: &Game, at: [f32; 2], r: f32) -> Vec<u64> {
    let ptr = |x: u64| read::<u64>(x).filter(|&v| ptr_ok(v)).unwrap_or(0);
    let pool = ptr(g.base + g.build.offsets.entity_pools + 2 * 8);
    let (storage, elem, n, flags, occ) = (
        ptr(pool),
        u64::from(read::<u32>(pool + 8).unwrap_or(0)),
        read::<u32>(pool + 0xc).unwrap_or(0),
        ptr(pool + 0x28),
        read::<u32>(pool + 0x30).unwrap_or(0),
    );
    (0..u64::from(n))
        .filter(|&i| read::<u32>(flags + i * 4).unwrap_or(0) & occ == occ)
        .map(|i| storage + i * elem)
        .filter(|&v| world_position(v).is_some_and(|q| (q[0] - at[0]).hypot(q[1] - at[1]) < r))
        .collect()
}

pub fn nearest_vehicle(g: &Game, r: f32) -> Option<u64> {
    let p = world_position(player_ped(g).ok()?)?;
    let ptr = |x: u64| read::<u64>(x).filter(|&v| ptr_ok(v)).unwrap_or(0);
    let pool = ptr(g.base + g.build.offsets.entity_pools + 2 * 8);
    let (storage, elem, n, flags, occ) = (
        ptr(pool),
        u64::from(read::<u32>(pool + 8)?),
        read::<u32>(pool + 0xc)?,
        ptr(pool + 0x28),
        read::<u32>(pool + 0x30)?,
    );
    (0..u64::from(n))
        .filter(|&i| read::<u32>(flags + i * 4).unwrap_or(0) & occ == occ)
        .map(|i| storage + i * elem)
        .map(|v| {
            (
                v,
                world_position(v).map_or(f32::MAX, |q| (q[0] - p[0]).hypot(q[1] - p[1])),
            )
        })
        .filter(|x| x.1 < r)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|x| x.0)
}

#[cfg(test)]
mod paint_tests {
    use super::{nearest_paint_colour, nearest_paint_item};

    #[test]
    fn rgb_matcher_selects_the_nearest_runtime_paint() {
        let paints = [
            (0, 10, [255, 0, 0]),
            (1, 20, [0, 255, 0]),
            (2, 30, [0, 0, 255]),
        ];
        assert_eq!(
            nearest_paint_colour(&paints, [4, 240, 10]),
            Some((1, 20, [0, 255, 0]))
        );
        assert_eq!(
            nearest_paint_colour(&paints, [0, 0, 255]),
            Some((2, 30, [0, 0, 255]))
        );
        assert_eq!(nearest_paint_colour(&[], [1, 2, 3]), None);
    }

    #[test]
    fn slot_scoped_rgb_matcher_returns_the_runtime_item_hash() {
        let primary = [(0x11, [255, 0, 0]), (0x12, [0, 255, 0])];
        let secondary = [(0x21, [250, 5, 5]), (0x22, [0, 0, 255])];
        assert_eq!(
            nearest_paint_item(&primary, [0, 240, 0]),
            Some((0x12, [0, 255, 0]))
        );
        assert_eq!(
            nearest_paint_item(&secondary, [255, 0, 0]),
            Some((0x21, [250, 5, 5]))
        );
        assert_eq!(nearest_paint_item(&[], [1, 2, 3]), None);
    }
}

#[cfg(test)]
mod previous_spawn_tests {
    use super::{next_spawn_limit, spawn_retirement_order};

    #[test]
    fn safe_placement_skips_overlapping_candidates_and_refuses_when_all_are_blocked() {
        use super::choose_clear_vehicle_position;
        let obstacles = [([0.0, 0.0, 0.0], 2.0)];
        let candidates = [[2.0, 0.0, 0.0], [8.0, 0.0, 0.0], [12.0, 0.0, 0.0]];
        assert_eq!(
            choose_clear_vehicle_position(&candidates, 2.0, &obstacles),
            Some(candidates[1])
        );
        assert_eq!(
            choose_clear_vehicle_position(&candidates[..1], 2.0, &obstacles),
            None
        );
        assert_eq!(
            choose_clear_vehicle_position(&candidates, 2.0, &[]),
            Some(candidates[0])
        );
    }

    #[test]
    fn replace_and_limit_choose_oldest_safe_retirement_candidates() {
        assert_eq!(
            spawn_retirement_order(&[1, 2, 3], None, 3, true, 20),
            [1, 2]
        );
        assert_eq!(
            spawn_retirement_order(&[1, 2, 3, 4, 5], Some(1), 5, false, 3),
            [2, 3]
        );
        assert_eq!(spawn_retirement_order(&[1, 3], Some(1), 3, false, 2), []);
        assert_eq!(
            spawn_retirement_order(&[1, 2, 3], Some(1), 3, false, 2),
            [2]
        );
    }

    #[test]
    fn spawn_limit_moves_in_steps_and_stays_within_bounds() {
        assert_eq!(next_spawn_limit(20, true), 21);
        assert_eq!(next_spawn_limit(50, true), 50);
        assert_eq!(next_spawn_limit(2, false), 2);
        assert_eq!(next_spawn_limit(1, true), 3);
        assert_eq!(next_spawn_limit(51, false), 49);
    }
}

#[cfg(test)]
mod installed_parts_tests {
    use super::{
        InstalledPart, RuntimeModSlotState, group_runtime_game_parts, parts_from_runtime,
        runtime_mod_slot_state, sort_installed_parts, valid_runtime_mod_list,
    };

    #[test]
    fn mod_slot_readback_keeps_unknown_distinct_from_empty_and_installed_items() {
        assert!(
            !super::slot_result_is_item(0x1234, 0x1234, 0x5678),
            "the native's slot-hash sentinel is unknown, not an item"
        );
        assert!(
            !super::slot_result_is_item(0, 0x1234, 0x5678),
            "zero means the slot is empty"
        );
        assert!(super::slot_result_is_item(0x5678, 0x1234, 0x5678));
        assert!(
            !super::slot_result_is_item(0x1234, 0x1234, 0x1234),
            "an item hash equal to the sentinel cannot be proven by this native"
        );
    }

    #[test]
    fn current_mod_slot_state_distinguishes_empty_unknown_and_item() {
        assert_eq!(
            runtime_mod_slot_state(0, 0x1234),
            Some(RuntimeModSlotState::Empty)
        );
        assert_eq!(
            runtime_mod_slot_state(0x1234, 0x1234),
            Some(RuntimeModSlotState::Unknown)
        );
        assert_eq!(
            runtime_mod_slot_state(0x5678, 0x1234),
            Some(RuntimeModSlotState::Item(0x5678))
        );
        assert_eq!(runtime_mod_slot_state(0x5678, 0), None);
    }

    #[test]
    fn live_vehicle_target_guard_requires_live_model_and_same_identity() {
        assert!(super::vehicle_target_is_valid(
            true, true, true, false, false
        ));
        assert!(!super::vehicle_target_is_valid(
            false, true, true, true, false
        ));
        assert!(!super::vehicle_target_is_valid(
            true, false, true, true, false
        ));
        assert!(!super::vehicle_target_is_valid(
            true, true, false, true, false
        ));
        assert!(!super::vehicle_target_is_valid(
            true, true, true, false, true
        ));
        assert!(super::vehicle_target_is_valid(true, true, true, true, true));
    }

    #[test]
    fn runtime_mod_lists_reject_counts_above_capacity_or_safety_limits() {
        assert!(valid_runtime_mod_list(8, 8, 8));
        assert!(!valid_runtime_mod_list(7, 8, 8));
        assert!(!valid_runtime_mod_list(256, 257, 256));
    }

    #[test]
    fn runtime_game_parts_are_grouped_by_slot_deduplicated_and_ignore_non_mod_items() {
        let catalog =
            group_runtime_game_parts([(7, 0), (9, 0x20), (4, 0x10), (9, 0x20), (0, 0x10)]);
        assert_eq!(catalog.get(&0x10), Some(&vec![4]));
        assert_eq!(catalog.get(&0x20), Some(&vec![9]));
        assert!(!catalog.contains_key(&0));
    }

    #[test]
    fn installed_parts_sort_by_slot_and_keep_unknown_distinct_from_slot_zero() {
        let mut parts = [
            InstalledPart {
                item_hash: 3,
                slot_hash: None,
            },
            InstalledPart {
                item_hash: 8,
                slot_hash: Some(0),
            },
            InstalledPart {
                item_hash: 2,
                slot_hash: Some(0x10),
            },
            InstalledPart {
                item_hash: 7,
                slot_hash: Some(0),
            },
        ];
        sort_installed_parts(&mut parts);
        assert_eq!(
            parts,
            [
                InstalledPart {
                    item_hash: 7,
                    slot_hash: Some(0)
                },
                InstalledPart {
                    item_hash: 8,
                    slot_hash: Some(0)
                },
                InstalledPart {
                    item_hash: 2,
                    slot_hash: Some(0x10)
                },
                InstalledPart {
                    item_hash: 3,
                    slot_hash: None
                },
            ]
        );
        assert_ne!(
            parts[0].slot_hash, parts[3].slot_hash,
            "unknown slot must not be shown as slot zero"
        );
    }

    #[test]
    fn available_runtime_parts_are_model_specific_deduplicated_and_require_a_known_slot() {
        let slots = std::collections::HashMap::from([(7, 0), (9, 0x20)]);
        let source = [(9, 0x20), (7, 0), (9, 0x20), (11, 0)];
        assert_eq!(
            parts_from_runtime(&source, &slots),
            [
                InstalledPart {
                    item_hash: 7,
                    slot_hash: Some(0)
                },
                InstalledPart {
                    item_hash: 9,
                    slot_hash: Some(0x20)
                },
            ]
        );
    }

    #[test]
    fn runtime_full_upgrade_uses_only_singleton_live_performance_slots() {
        let slot = |name| crate::garage::joaat(name);
        let slots = [
            slot("modEngine"),
            slot("modBrakes"),
            slot("modTurbo"),
            slot("modSpoilers"),
        ];
        let parts = [
            InstalledPart {
                item_hash: 0x101,
                slot_hash: Some(slot("modEngine")),
            },
            InstalledPart {
                item_hash: 0x201,
                slot_hash: Some(slot("modBrakes")),
            },
            InstalledPart {
                item_hash: 0x202,
                slot_hash: Some(slot("modBrakes")),
            },
            InstalledPart {
                item_hash: 0x301,
                slot_hash: Some(slot("modTurbo")),
            },
            InstalledPart {
                item_hash: 0x401,
                slot_hash: Some(slot("modSpoilers")),
            },
            InstalledPart {
                item_hash: 0x501,
                slot_hash: None,
            },
        ];

        assert_eq!(
            super::unambiguous_performance_upgrade_plan(&slots, &parts),
            [
                InstalledPart {
                    item_hash: 0x101,
                    slot_hash: Some(slot("modEngine")),
                },
                InstalledPart {
                    item_hash: 0x301,
                    slot_hash: Some(slot("modTurbo")),
                },
            ]
        );
    }
}
