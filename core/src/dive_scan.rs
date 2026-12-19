// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! Looks through the data the game has loaded for what would start a combat dive (a test; reads only, writes and
//! calls nothing). Seen in play: a ped's motion can be asked for its combat dive, and the request then sits there
//! untouched. What turns a request into a running behaviour is not the game's code but its data: small command
//! records ("start / stop behaviour X", "take up the request for X") that the code only carries out. This counts
//! those records by behaviour, and lists every place the dive's name stands in the data, so that the log says
//! whether a dive is wired up at all and what holds it.

use crate::mem::{read, read_bytes};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The two kinds of command record, known by their tables of functions; in each table the second entry is the
/// function that carries the command out. Used only while the tables hold exactly these.
const TABLES: [(u64, u64); 2] = [(0x0647_E690, 0x0363_F200), (0x0647_E710, 0x00A8_2510)];
/// In a command: which way (start 0 / stop 1; the main list 0 / the further lists 1), the behaviour's name, a
/// switch, what goes with the request.
const WAY: usize = 0x10;
const NAME: usize = 0x14;
const SWITCH: usize = 0x18;
const WITH: usize = 0x20;
const COMMAND_SIZE: usize = 0x28;
const COMBAT_DIVE: u32 = 0x4C53_9CD1;

const CHUNK: usize = 4 << 20;
/// No more than this is read, so a game with far more data than expected is not paged in whole.
const MOST: u64 = 24 << 30;
const MOST_LISTED: usize = 40;

static WORKER: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);
static DONE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Debug)]
struct Command {
    at: u64,
    table: usize,
    way: u32,
    name: u32,
    switch: u32,
    with: u64,
}

#[derive(Default)]
struct Found {
    /// (table, way, name) -> how many.
    commands: BTreeMap<(usize, u32, u32), u32>,
    odd: u32,
    dives: Vec<Command>,
    /// Every place the dive's name stands, the commands' own included.
    named: Vec<u64>,
    named_count: u32,
    /// Pointers to the addresses in `wanted`.
    holders: Vec<(u64, u64)>,
}

fn u32_at(b: &[u8], k: usize) -> u32 {
    u32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]])
}

fn u64_at(b: &[u8], k: usize) -> u64 {
    u64::from(u32_at(b, k)) | u64::from(u32_at(b, k + 4)) << 32
}

/// Looks through the bytes that stand at `at`: the first `upto` of them are searched, the rest only completes what
/// begins before `upto`.
fn look(at: u64, b: &[u8], upto: usize, tables: [u64; 2], wanted: &[u64], found: &mut Found) {
    let upto = upto.min(b.len().saturating_sub(3));
    for k in (0..upto).step_by(4) {
        if u32_at(b, k) == COMBAT_DIVE {
            found.named_count += 1;
            if found.named.len() < 400 {
                found.named.push(at + k as u64);
            }
        }
        if k % 8 != 0 || k + 8 > b.len() {
            continue;
        }
        let q = u64_at(b, k);
        if !wanted.is_empty() && wanted.contains(&q) && found.holders.len() < 200 {
            found.holders.push((at + k as u64, q));
        }
        let Some(table) = tables.iter().position(|&t| t == q) else {
            continue;
        };
        if k + COMMAND_SIZE > b.len() {
            continue;
        }
        let c = Command {
            at: at + k as u64,
            table,
            way: u32_at(b, k + WAY),
            name: u32_at(b, k + NAME),
            switch: u32_at(b, k + SWITCH),
            with: u64_at(b, k + WITH),
        };
        if c.way > 1 {
            found.odd += 1;
            continue;
        }
        *found.commands.entry((table, c.way, c.name)).or_default() += 1;
        if c.name == COMBAT_DIVE && found.dives.len() < 100 {
            found.dives.push(c);
        }
    }
}

fn what(table: usize, way: u32) -> &'static str {
    match (table, way) {
        (0, 0) => "start",
        (0, _) => "stop",
        (_, 0) => "take up the request for",
        _ => "take up the request (in the further lists) for",
    }
}

/// Goes through the game's own data once. False where it was stopped before the end.
fn pass(tables: [u64; 2], wanted: &[u64], found: &mut Found) -> (bool, u64, u32) {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, PAGE_READONLY, PAGE_READWRITE,
        VirtualQuery,
    };
    let (mut at, mut seen, mut regions) = (0x1_0000u64, 0u64, 0u32);
    while at < 0x7fff_0000_0000 && seen < MOST {
        let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        if unsafe {
            VirtualQuery(
                at as *const _,
                &mut m,
                size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        } == 0
        {
            break;
        }
        let (base, size) = (m.BaseAddress as u64, m.RegionSize as u64);
        if m.State == MEM_COMMIT
            && m.Type == MEM_PRIVATE
            && (m.Protect == PAGE_READWRITE || m.Protect == PAGE_READONLY)
        {
            regions += 1;
            let mut off = 0u64;
            while off < size {
                if !crate::nap(Duration::ZERO) {
                    return (false, seen, regions);
                }
                let part = (size - off).min(CHUNK as u64) as usize;
                let more = (size - off - part as u64).min(COMMAND_SIZE as u64) as usize;
                if let Some(b) =
                    read_bytes(base + off, part + more).or_else(|| read_bytes(base + off, part))
                {
                    look(base + off, &b, part, tables, wanted, found);
                    seen += part as u64;
                }
                off += part as u64;
            }
        }
        at = base + size.max(0x1000);
    }
    (true, seen, regions)
}

/// The words at `at`, with the ones that point into the game's own file shown as such.
fn words(at: u64, n: usize, base: u64, image: u64) -> String {
    (0..n as u64)
        .map(|i| match read::<u64>(at + i * 8) {
            Some(q) if q >= base && q < base + image => format!("game+{:#x}", q - base),
            Some(q) => format!("{q:x}"),
            None => "?".into(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn run(base: u64) {
    let tables = [base + TABLES[0].0, base + TABLES[1].0];
    let known = TABLES
        .iter()
        .all(|t| read::<u64>(base + t.0 + 8) == Some(base + t.1));
    if !known {
        crate::note!("dive scan: not done: the game's code is not the code this was written for");
        return;
    }
    let image = read::<u32>(base + 0x3C)
        .and_then(|pe| read::<u32>(base + u64::from(pe) + 0x50))
        .map_or(0, u64::from);
    let t = Instant::now();
    let mut found = Found::default();
    let (whole, seen, regions) = pass(tables, &[], &mut found);
    if !whole {
        return;
    }
    crate::note!(
        "dive scan: {} MB of the game's data read in {} ms ({regions} regions{}); game at {base:#x}; {} commands seen that start, stop or take up a behaviour ({} more with an unknown way)",
        seen >> 20,
        t.elapsed().as_millis(),
        if seen >= MOST {
            ", stopped at the limit"
        } else {
            ""
        },
        found.commands.values().sum::<u32>(),
        found.odd
    );
    let mut by_count: Vec<_> = found.commands.iter().collect();
    by_count.sort_by(|a, b| b.1.cmp(a.1));
    for &(&(table, way, name), n) in by_count.iter().take(60) {
        crate::note!(
            "dive scan: {n} x {} {}",
            what(table, way),
            crate::dive::name(name)
        );
    }
    for c in &found.dives {
        crate::note!(
            "dive scan: a command to {} the combat dive at {:#x} (switch {}, with {:#x}): {}",
            what(c.table, c.way),
            c.at,
            c.switch,
            c.with,
            words(c.at, 6, base, image)
        );
    }
    let own: Vec<u64> = found.dives.iter().map(|c| c.at + NAME as u64).collect();
    let other: Vec<u64> = found
        .named
        .iter()
        .copied()
        .filter(|a| !own.contains(a))
        .collect();
    crate::note!(
        "dive scan: the dive's name stands in the data {} times, {} of them in those commands",
        found.named_count,
        found.named.len() - other.len()
    );
    for &a in other.iter().take(MOST_LISTED) {
        crate::note!(
            "dive scan: name at {a:#x}; from {:#x}: {}",
            (a & !7) - 0x28,
            words((a & !7) - 0x28, 12, base, image)
        );
    }
    if found.dives.is_empty() {
        crate::note!("dive scan: no command in the loaded data starts or takes up a combat dive");
        return;
    }
    let wanted: Vec<u64> = found.dives.iter().map(|c| c.at).collect();
    let mut again = Found::default();
    if !pass(tables, &wanted, &mut again).0 {
        return;
    }
    crate::note!(
        "dive scan: {} places point at those commands",
        again.holders.len()
    );
    for &(at, to) in again.holders.iter().take(MOST_LISTED) {
        crate::note!(
            "dive scan: {at:#x} points at the command at {to:#x}; from {:#x}: {}",
            at - 0x40,
            words(at - 0x40, 14, base, image)
        );
    }
}

/// Starts the look once per load, on a thread of its own. Nothing starts it at present: it has been run once (14 GB
/// read in 20 s), and found one command that takes up a combat dive and none that starts one. Kept for the next
/// look, since what it finds lies elsewhere each time the game is started.
#[allow(dead_code)]
pub fn start(base: u64) {
    if base == 0 || DONE.load(Ordering::Relaxed) || DONE.swap(true, Ordering::Relaxed) {
        return;
    }
    *WORKER.lock().unwrap() = Some(std::thread::spawn(move || run(base)));
}

pub fn shutdown() {
    if let Some(t) = WORKER.lock().ok().and_then(|mut w| w.take()) {
        let _ = t.join();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(table: u64, way: u32, name: u32) -> Vec<u8> {
        let mut b = vec![0u8; COMMAND_SIZE];
        b[..8].copy_from_slice(&table.to_le_bytes());
        b[WAY..WAY + 4].copy_from_slice(&way.to_le_bytes());
        b[NAME..NAME + 4].copy_from_slice(&name.to_le_bytes());
        b[WITH..WITH + 8].copy_from_slice(&0x1234u64.to_le_bytes());
        b
    }

    #[test]
    fn commands_are_counted_by_what_they_do_and_the_dives_are_kept() {
        let tables = [0x7000_0000_1000, 0x7000_0000_2000];
        let mut b = vec![0u8; 16];
        b.extend(command(tables[0], 0, 0x2E90_C5D5));
        b.extend(command(tables[0], 0, COMBAT_DIVE));
        b.extend(command(tables[1], 0, COMBAT_DIVE));
        b.extend(command(tables[1], 7, COMBAT_DIVE));
        b.extend(COMBAT_DIVE.to_le_bytes());
        b.extend([0u8; 4]);
        let mut found = Found::default();
        look(0x5000, &b, b.len(), tables, &[], &mut found);
        assert_eq!(found.commands.get(&(0, 0, 0x2E90_C5D5)), Some(&1));
        assert_eq!(found.commands.get(&(0, 0, COMBAT_DIVE)), Some(&1));
        assert_eq!(found.commands.get(&(1, 0, COMBAT_DIVE)), Some(&1));
        assert_eq!(
            found.odd, 1,
            "a record with a way the code does not know is not counted as a command"
        );
        assert_eq!(
            found
                .dives
                .iter()
                .map(|c| (c.at, c.table, c.with))
                .collect::<Vec<_>>(),
            [
                (0x5000 + 16 + 0x28, 0, 0x1234),
                (0x5000 + 16 + 0x50, 1, 0x1234)
            ]
        );
        assert_eq!(found.named_count, 4, "three commands and one bare name");
        assert_eq!(found.named.last(), Some(&(0x5000 + 16 + 4 * 0x28)));
    }

    #[test]
    fn what_begins_before_the_end_of_a_part_is_completed_from_the_bytes_after_it_and_not_counted_twice()
     {
        let tables = [0x7000_0000_1000, 0x7000_0000_2000];
        let mut b = vec![0u8; 8];
        b.extend(command(tables[0], 1, COMBAT_DIVE));
        let mut found = Found::default();
        look(0, &b, 16, tables, &[], &mut found);
        assert_eq!(
            found.commands.get(&(0, 1, COMBAT_DIVE)),
            Some(&1),
            "it begins at 8, before the end at 16"
        );
        assert_eq!(
            found.named_count, 0,
            "the name itself lies in the next part"
        );
        look(16, &b[16..], b.len() - 16, tables, &[], &mut found);
        assert_eq!(
            (found.commands.values().sum::<u32>(), found.named_count),
            (1, 1)
        );
        let mut cut = Found::default();
        look(0, &b[..24], 16, tables, &[], &mut cut);
        assert!(
            cut.commands.is_empty(),
            "a command whose end cannot be read is left out"
        );
    }

    #[test]
    fn pointers_at_the_commands_are_found_and_only_those() {
        let mut b = vec![0u8; 8];
        b.extend(0xABCD_0000u64.to_le_bytes());
        b.extend(0xABCD_0008u64.to_le_bytes());
        let mut found = Found::default();
        look(0x100, &b, b.len(), [1, 2], &[0xABCD_0000], &mut found);
        assert_eq!(found.holders, [(0x108, 0xABCD_0000)]);
        assert_eq!(what(0, 0), "start");
        assert_eq!(what(0, 1), "stop");
        assert_eq!(what(1, 0), "take up the request for");
    }

    #[test]
    fn each_table_is_known_by_the_function_that_carries_its_command_out() {
        // The functions found in the game's code: the one that starts or stops (it reads the way at 10h and the
        // name at 14h and passes "with" from 20h), and the one that takes a request up.
        assert_eq!(TABLES[0].1, 0x0363_F200);
        assert_eq!(TABLES[1].1, 0x00A8_2510);
        assert_eq!((WAY, NAME, SWITCH, WITH), (0x10, 0x14, 0x18, 0x20));
        assert_eq!(crate::garage::joaat("combatdive"), COMBAT_DIVE);
    }
}
