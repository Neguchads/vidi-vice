// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::locate::Game;
use crate::log;
use crate::mem::read;
use crate::scriptthread::{self as st, native};
use std::time::Duration;

const PIN: u64 = 0x0381_A110;
const UNPIN: u64 = 0x0205_D410;
const VEHICLE_TASK: u64 = 0xB160_382E_3F59_FF92;
const CREATE_VEHICLE: u64 = 0xE964_9529_58DE_F7B3;

/// Total time a task may wait for the game before it is abandoned.
const LIMIT: Duration = Duration::from_secs(12);
/// One poll may wait this long for a script thread; a few misses in a row mean
/// no thread is going to run the task at all.
const POLL: Duration = Duration::from_millis(750);
const MISSES: u8 = 4;

static CANCEL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Abandon every task that is waiting: the menu's emergency reset calls this,
/// so a task that no thread will run stops holding the action.
pub fn cancel() {
    CANCEL.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}

fn done_is_miss(misses: &mut u8) -> bool {
    *misses += 1;
    *misses >= MISSES
}

static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

static BASE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn block() -> u64 {
    let t: u64;
    unsafe { std::arch::asm!("mov {}, gs:[0x58]", out(reg) t) };
    let base = BASE.load(std::sync::atomic::Ordering::Relaxed);
    let game = |p: u64| base != 0 && p > base && p < base + 0x1000_0000;
    (0..64u64)
        .filter_map(|i| read::<u64>(t + 8 * i))
        .find(|&b| {
            b != 0
                && read::<u64>(b + 0x1478)
                    .filter(|&c| c != 0)
                    .and_then(read::<u64>)
                    .is_some_and(game)
        })
        .unwrap_or(0)
}

fn program() -> u64 {
    let Some(ctx) = read::<u64>(block() + 0x1478).filter(|&c| c != 0) else {
        return 0;
    };
    let Some(f) = read::<u64>(ctx).and_then(|vt| read::<u64>(vt + 0x20)) else {
        return 0;
    };
    let f: unsafe extern "system" fn(u64) -> u64 = unsafe { std::mem::transmute(f) };
    unsafe { f(ctx) }
}

fn token_for(hash: u64) -> u32 {
    find(hash).map_or(0, |(k, _)| k)
}

fn find(hash: u64) -> Option<(u32, u64)> {
    let prog = program();
    let (tab, count) = (read::<u64>(prog + 0x148)?, read::<u32>(prog + 0x144)?);
    for i in 0..u64::from(count.min(64)) {
        let (Some(m), Some(first), Some(end)) = (
            read::<u64>(tab + i * 24),
            read::<u32>(tab + i * 24 + 16),
            read::<u32>(tab + i * 24 + 20),
        ) else {
            continue;
        };
        let Some(recs) = read::<u64>(m + 0x30) else {
            continue;
        };
        for k in first..end {
            let rec = recs + u64::from(k - first) * 136;
            if read::<u64>(rec + 0x10) == Some(hash) {
                return Some((k, rec));
            }
        }
    }
    None
}

pub fn type_record(ty: u64) -> u64 {
    BASE.store(
        crate::scriptthread::game_base(),
        std::sync::atomic::Ordering::Relaxed,
    );
    find(ty).map_or(0, |(_, r)| r)
}

fn resolve(handle: u32) -> u64 {
    let Some(ctx) = read::<u64>(block() + 0x1470) else {
        return 0;
    };
    let (Some(slots), Some(stride)) = (read::<u64>(ctx + 0x1610), read::<u32>(ctx + 0x161c)) else {
        return 0;
    };
    read::<u64>(slots + u64::from((handle >> 4) & 0xff_ffff) * u64::from(stride)).unwrap_or(0)
        & 0x00ff_ffff_ffff_ffff
}

pub fn vehicle(g: &Game, key: u64, pos: [f32; 3], heading: f32) -> Option<[u64; 2]> {
    create(g, move || key, pos, heading).map(|(h, _)| h)
}

pub fn probe() -> bool {
    BASE.store(
        crate::scriptthread::game_base(),
        std::sync::atomic::Ordering::Relaxed,
    );
    static SEEN: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(Vec::new());
    let prog = program();
    let mut seen = SEEN.lock().unwrap();
    if !seen.contains(&prog) {
        seen.push(prog);
        let count = read::<u32>(prog + 0x144).unwrap_or(0);
        log!(
            "probe: program {prog:#x} type ranges {count} token {}",
            token_for(VEHICLE_TASK)
        );
    }
    false
}

pub fn owns(ty: u64) -> bool {
    BASE.store(
        crate::scriptthread::game_base(),
        std::sync::atomic::Ordering::Relaxed,
    );
    token_for(ty) != 0
}

fn has_vehicle_task() -> bool {
    token_for(VEHICLE_TASK) != 0
}

pub fn vehicle_from_record(g: &Game, key: u32, pos: [f32; 3], heading: f32) -> Option<[u64; 2]> {
    let baked = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let b2 = baked.clone();
    let (h, thread) = create(
        g,
        move || {
            let v = native(0x07F7_0858_2FFB_A237, &[u64::from(key), 0, 0])
                .map_or(0, |r| r[0] & 0xffff_ffff);
            b2.store(v, std::sync::atomic::Ordering::SeqCst);
            v
        },
        pos,
        heading,
    )?;
    let b = baked.load(std::sync::atomic::Ordering::SeqCst);
    st::call_in(
        thread,
        has_vehicle_task,
        Duration::from_secs(5),
        move || native(0x0BD6_7FB8_D773_9376, &[h[0], h[1], u64::from(key), b, 1]),
    );
    log!("scriptspawn: record {key:08x} baked {b:#x} -> car {h:x?}");
    Some(h)
}

fn create(
    g: &Game,
    cell0: impl FnOnce() -> u64 + Send + 'static,
    pos: [f32; 3],
    heading: f32,
) -> Option<([u64; 2], u64)> {
    run_task(
        g,
        has_vehicle_task,
        VEHICLE_TASK,
        CREATE_VEHICLE,
        move |token| {
            let mut c = vec![0u64; 14];
            c[0] = cell0();
            c[3] = 0xffff_ffff_0000_0000;
            c[4] = u64::from(pos[0].to_bits()) | (u64::from(pos[1].to_bits()) << 32);
            c[5] = u64::from(pos[2].to_bits());
            c[6] = u64::from(heading.to_bits());
            c[7] = 0xffff_ffff_0001_0100;
            c[8] = 0x0001_0100_0000_0000;
            c[9] = 1;
            c[10] = 0xbf80_0000_0000_0000;
            c[13] = u64::from(token);
            c
        },
    )
}

fn any_script_thread() -> bool {
    true
}

pub fn run_task(
    g: &Game,
    want: fn() -> bool,
    ty: u64,
    id: u64,
    cells: impl FnOnce(u32) -> Vec<u64> + Send + 'static,
) -> Option<([u64; 2], u64)> {
    let base = g.base;
    BASE.store(base, std::sync::atomic::Ordering::Relaxed);
    let epoch = CANCEL.load(std::sync::atomic::Ordering::SeqCst);
    let started = st::call_in(0, any_script_thread, Duration::from_secs(2), move || {
        if !want() {
            dump_types(ty);
            return Err("no such task type in this script program");
        }
        let token = token_for(ty);
        if token == 0 {
            return Err("no such task type in this script program");
        }
        let c = cells(token);
        let task = native(id, &c).ok_or("command not bound")?[0];
        if read::<u64>(task).is_none() {
            return Err("the create command gave no task");
        }
        let mut holder = [0u64; 4];
        let pin: unsafe extern "system" fn(*mut u64, u64) =
            unsafe { std::mem::transmute(base + PIN) };
        unsafe { pin(holder.as_mut_ptr(), task) };
        if holder[0] as u32 == 0 {
            return Err("could not hold the task");
        }
        Ok(holder)
    });
    let (holder, thread) = match started {
        Some((Ok(h), t)) => (h, t),
        Some((Err(e), _)) => {
            crate::warn!("scriptspawn: {e}");
            return None;
        }
        None => {
            crate::warn!("scriptspawn: no script thread ran the create call");
            return None;
        }
    };
    let t0 = std::time::Instant::now();
    let mut misses = 0;
    while t0.elapsed() < LIMIT {
        if CANCEL.load(std::sync::atomic::Ordering::SeqCst) != epoch {
            crate::warn!("scriptspawn: {id:x} cancelled");
            return None;
        }
        let done = st::call_in(thread, any_script_thread, POLL, move || {
            if !want() {
                return Some(Err("task type is gone"));
            }
            let at = resolve(holder[0] as u32);
            let q = crate::mem::read_bytes(at, 0x40)?;
            LAST.store(
                u64::from(q[0x12]) | (at << 8),
                std::sync::atomic::Ordering::Relaxed,
            );
            if q[0x12] != 5 {
                return None;
            }
            let mut h = holder;
            let unpin: unsafe extern "system" fn(*mut u64) =
                unsafe { std::mem::transmute(base + UNPIN) };
            unsafe { unpin(h.as_mut_ptr()) };
            let err = u64::from_le_bytes(q[0x20..0x28].try_into().unwrap());
            let e = [
                u64::from_le_bytes(q[0x28..0x30].try_into().unwrap()),
                u64::from_le_bytes(q[0x30..0x38].try_into().unwrap()),
            ];
            Some(if err != 0 {
                Err("the game refused the task")
            } else {
                Ok(e)
            })
        })
        .and_then(|(r, _)| r);
        if let Some(result) = done {
            return match result {
                Ok(handle) => Some((handle, thread)),
                Err(reason) => {
                    crate::warn!("scriptspawn: {reason} ({id:x})");
                    None
                }
            };
        }
        match done_is_miss(&mut misses) {
            true => {
                crate::warn!("scriptspawn: no script thread answered for {id:x}; giving up");
                return None;
            }
            false => {}
        }
        if !crate::nap(Duration::from_millis(16)) {
            break;
        }
    }
    let l = LAST.load(std::sync::atomic::Ordering::Relaxed);
    crate::warn!(
        "scriptspawn: {id:x} not done in time (task {:#x} status {})",
        l >> 8,
        l & 0xff
    );
    None
}

/// Where a task type keeps a readable name, if it keeps one: the record is a
/// script function, so a pointer that reads as an identifier is a good guess.
fn name_at(rec: u64) -> String {
    for off in [0x18u64, 0x20, 0x28, 0x30] {
        let Some(p) = read::<u64>(rec + off).filter(|&p| crate::mem::ptr_ok(p)) else {
            continue;
        };
        let Some(b) = crate::mem::read_bytes(p, 64) else {
            continue;
        };
        let s: String = b
            .iter()
            .take_while(|&&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b':' | b'-'))
            .map(|&c| c as char)
            .collect();
        if s.len() >= 3 {
            return s;
        }
    }
    String::new()
}

/// Lists the task types the script program registers, once per program. A task
/// type the mod asks for and the game does not have is otherwise invisible in
/// the log, and this list is what tells which one spawns people. The lines go
/// through `warn!`: a plain `log!` line is dropped outside a dev folder, and
/// this dump is only asked for when something already failed.
fn dump_types(ty: u64) {
    static DONE: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);
    let prog = program();
    if prog == 0 {
        return crate::warn!(
            "scriptspawn: no script program is open; the task types cannot be listed"
        );
    }
    let (Some(tab), Some(count)) = (read::<u64>(prog + 0x148), read::<u32>(prog + 0x144)) else {
        return;
    };
    {
        let Ok(mut seen) = DONE.lock() else { return };
        if *seen == Some(prog) {
            return;
        }
        *seen = Some(prog);
    }
    let epoch = CANCEL.load(std::sync::atomic::Ordering::SeqCst);
    let (mut listed, mut total, mut have) = (0u32, 0u32, [false; 3]);
    let wanted = [
        VEHICLE_TASK,
        crate::people::PED_TASK,
        crate::people::INT_TASK,
    ];
    for i in 0..u64::from(count.min(64)) {
        let (Some(m), Some(first), Some(end)) = (
            read::<u64>(tab + i * 24),
            read::<u32>(tab + i * 24 + 16),
            read::<u32>(tab + i * 24 + 20),
        ) else {
            continue;
        };
        let Some(recs) = read::<u64>(m + 0x30) else {
            continue;
        };
        for k in first..first + end.saturating_sub(first).min(4096) {
            if CANCEL.load(std::sync::atomic::Ordering::SeqCst) != epoch {
                return crate::warn!("scriptspawn: task type listing cancelled");
            }
            let rec = recs + u64::from(k - first) * 136;
            let Some(hash) = read::<u64>(rec + 0x10) else {
                continue;
            };
            total += 1;
            for (n, w) in wanted.iter().enumerate() {
                have[n] |= hash == *w;
            }
            if listed < 400 {
                listed += 1;
                crate::warn!("scriptspawn: type {k} {hash:016x} {}", name_at(rec));
            }
        }
    }
    crate::warn!(
        "scriptspawn: {total} task type(s) in {prog:#x}, {listed} listed; vehicle {} person {} inventory {}; asked for {ty:016x}",
        have[0],
        have[1],
        have[2]
    );
}

/// Runs the task type listing for a caller that does not go through
/// `run_task`, so the diagnosis also runs when the wanted type is missing
/// before any task was started.
pub fn diagnose(ty: u64) {
    BASE.store(
        crate::scriptthread::game_base(),
        std::sync::atomic::Ordering::Relaxed,
    );
    dump_types(ty);
}

pub fn run_tasks(
    g: &Game,
    want: fn() -> bool,
    ty: u64,
    id: u64,
    cells: Vec<Box<dyn FnOnce(u32) -> Vec<u64> + Send>>,
) -> (Vec<Option<[u64; 2]>>, u64) {
    let base = g.base;
    BASE.store(base, std::sync::atomic::Ordering::Relaxed);
    let n = cells.len();
    let epoch = CANCEL.load(std::sync::atomic::Ordering::SeqCst);
    let started = st::call_in(0, any_script_thread, Duration::from_secs(2), move || {
        if !want() {
            dump_types(ty);
            return Err("no such task type in this script program");
        }
        let token = token_for(ty);
        let holders = cells
            .into_iter()
            .map(|c| {
                if token == 0 {
                    return None;
                }
                let task = native(id, &c(token))?[0];
                read::<u64>(task)?;
                let mut holder = [0u64; 4];
                let pin: unsafe extern "system" fn(*mut u64, u64) =
                    unsafe { std::mem::transmute(base + PIN) };
                unsafe { pin(holder.as_mut_ptr(), task) };
                (holder[0] as u32 != 0).then_some(holder)
            })
            .collect::<Vec<_>>();
        Ok(holders)
    });
    let (holders, thread) = match started {
        Some((Ok(holders), thread)) => (holders, thread),
        Some((Err(e), _)) => {
            crate::warn!("scriptspawn: {e}");
            return (vec![None; n], 0);
        }
        None => {
            crate::warn!("scriptspawn: no script thread ran the create calls");
            return (vec![None; n], 0);
        }
    };
    let mut out: Vec<Option<Option<[u64; 2]>>> = holders
        .iter()
        .map(|h| if h.is_some() { None } else { Some(None) })
        .collect();
    let t0 = std::time::Instant::now();
    let mut misses = 0;
    while t0.elapsed() < LIMIT {
        let open: Vec<(usize, [u64; 4])> = holders
            .iter()
            .enumerate()
            .filter(|(i, _)| out[*i].is_none())
            .filter_map(|(i, h)| h.map(|h| (i, h)))
            .collect();
        if open.is_empty() {
            break;
        }
        if CANCEL.load(std::sync::atomic::Ordering::SeqCst) != epoch {
            crate::warn!("scriptspawn: {id:x} cancelled");
            break;
        }
        let done = st::call_in(thread, any_script_thread, POLL, move || {
            if !want() {
                return Err("task type is gone");
            }
            Ok(open
                .into_iter()
                .filter_map(|(i, holder)| {
                    let q = crate::mem::read_bytes(resolve(holder[0] as u32), 0x40)?;
                    if q[0x12] != 5 {
                        return None;
                    }
                    let mut h = holder;
                    let unpin: unsafe extern "system" fn(*mut u64) =
                        unsafe { std::mem::transmute(base + UNPIN) };
                    unsafe { unpin(h.as_mut_ptr()) };
                    let err = u64::from_le_bytes(q[0x20..0x28].try_into().unwrap());
                    let e = [
                        u64::from_le_bytes(q[0x28..0x30].try_into().unwrap()),
                        u64::from_le_bytes(q[0x30..0x38].try_into().unwrap()),
                    ];
                    Some((i, (err == 0).then_some(e)))
                })
                .collect::<Vec<_>>())
        });
        match done {
            Some((Ok(d), _)) => {
                misses = 0;
                for (i, r) in d {
                    out[i] = Some(r);
                }
            }
            Some((Err(e), _)) => {
                crate::warn!("scriptspawn: {e}; {id:x} abandoned");
                break;
            }
            None => {
                if done_is_miss(&mut misses) {
                    crate::warn!("scriptspawn: no script thread answered for {id:x}; giving up");
                    break;
                }
            }
        }
        if !crate::nap(Duration::from_millis(16)) {
            break;
        }
    }
    (out.into_iter().map(Option::flatten).collect(), thread)
}
