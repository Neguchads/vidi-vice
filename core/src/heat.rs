// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::locate::Game;
use crate::mem::read_bytes;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE, PAGE_GUARD,
    PAGE_NOACCESS, PAGE_READWRITE, VirtualQuery,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

const GAME_BUILD: &str = "1.0.2.1";
const SCAN_START: u64 = 0x1_0000;
const SCAN_END: u64 = 0x2_0000_0000;
const CHUNK_SIZE: usize = 0x1_0000;
const RECORD_SIZE: usize = 0xD8;
const PAIR_OFFSET: usize = 0xC0;
const TIER_OFFSET: usize = 0xD0;
const TIER_TAG: u32 = 0x6B14_18B5;
const MAX_RECORDS: usize = 32;
const SLICE_BUDGET: Duration = Duration::from_millis(4);
const TIERS: [u32; 6] = [
    0xDCE6_E966,
    0xB846_A9F9,
    0x7989_9614,
    0x622E_EB4E,
    0x5D81_EFFB,
    0x9326_A70C,
];
const IDENTITY_RANGES: [(usize, usize); 3] = [(0x10, 0x30), (0x30, 0x3C), (0x70, 0x78)];
const ICON_RANGES: [(usize, usize); 3] = [(0x30, 0x3C), (0x10, 0x30), (0x70, 0x78)];

#[derive(Clone, Copy)]
enum ScanAction {
    RefreshIcons,
    ClearHeat,
}

struct HeatRecord {
    address: u64,
    saved: [[u32; 8]; 3],
}

struct IconState {
    enabled: [bool; 3],
    records: Vec<HeatRecord>,
}

impl IconState {
    const fn new() -> Self {
        Self {
            enabled: [true; 3],
            records: Vec::new(),
        }
    }
}

static BUSY: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
static WORKER: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
static ICONS: Mutex<IconState> = Mutex::new(IconState::new());
static LAST_CHECK: Mutex<Option<Instant>> = Mutex::new(None);

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

fn valid_record(bytes: &[u8]) -> bool {
    if bytes.len() < RECORD_SIZE {
        return false;
    }
    let (Some(head), Some(head_flag), Some(first_count), Some(second_count), Some(tier), Some(tag)) = (
        read_u32(bytes, 0),
        read_u32(bytes, 4),
        read_u32(bytes, PAIR_OFFSET),
        read_u32(bytes, PAIR_OFFSET + 4),
        read_u32(bytes, TIER_OFFSET),
        read_u32(bytes, TIER_OFFSET + 4),
    ) else {
        return false;
    };
    head != 0
        && head <= 255
        && head_flag == 1
        && first_count <= 255
        && second_count > 0
        && second_count <= first_count
        && tag == TIER_TAG
        && TIERS.contains(&tier)
}

fn candidate_records(base: u64, bytes: &[u8], found: &mut Vec<u64>) {
    for tier_at in (0..bytes.len().saturating_sub(7)).step_by(8) {
        if found.len() >= MAX_RECORDS {
            break;
        }
        if tier_at < TIER_OFFSET {
            continue;
        }
        if read_u32(bytes, tier_at + 4) != Some(TIER_TAG)
            || !read_u32(bytes, tier_at).is_some_and(|tier| TIERS.contains(&tier))
        {
            continue;
        }
        let record_at = tier_at - TIER_OFFSET;
        if record_at & 0xF != 0 {
            continue;
        }
        let Some(end) = record_at.checked_add(RECORD_SIZE) else {
            continue;
        };
        if end <= bytes.len() && valid_record(&bytes[record_at..end]) {
            let address = base + record_at as u64;
            if !found.contains(&address) {
                found.push(address);
            }
        }
    }
}

fn writable_private(region: &MEMORY_BASIC_INFORMATION) -> bool {
    let writable = region.Protect & (PAGE_READWRITE | PAGE_EXECUTE_READWRITE) != 0;
    region.State == MEM_COMMIT
        && region.Type == MEM_PRIVATE
        && writable
        && region.Protect & (PAGE_GUARD | PAGE_NOACCESS) == 0
}

fn scan_records() -> Vec<u64> {
    let mut found = Vec::new();
    let mut cursor = SCAN_START;
    let mut slice = Instant::now();
    while cursor < SCAN_END && found.len() < MAX_RECORDS && !CANCEL.load(Ordering::Relaxed) {
        let mut region = MEMORY_BASIC_INFORMATION::default();
        let queried = unsafe {
            VirtualQuery(
                cursor as *const _,
                &mut region,
                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if queried == 0 {
            cursor = cursor.saturating_add(0x1000);
            continue;
        }
        let region_start = region.BaseAddress as u64;
        let region_end = region_start
            .saturating_add(region.RegionSize as u64)
            .min(SCAN_END);
        if region_end <= cursor {
            cursor = cursor.saturating_add(0x1000);
            continue;
        }
        if writable_private(&region) {
            let mut chunk_at = cursor.max(region_start).saturating_add(7) & !7;
            while chunk_at < region_end
                && found.len() < MAX_RECORDS
                && !CANCEL.load(Ordering::Relaxed)
            {
                let len = (region_end - chunk_at).min((CHUNK_SIZE + RECORD_SIZE) as u64) as usize;
                if len >= RECORD_SIZE
                    && let Some(bytes) = read_bytes(chunk_at, len)
                {
                    candidate_records(chunk_at, &bytes, &mut found);
                }
                chunk_at = chunk_at.saturating_add(CHUNK_SIZE as u64);
                if slice.elapsed() >= SLICE_BUDGET {
                    std::thread::yield_now();
                    std::thread::sleep(Duration::from_millis(1));
                    slice = Instant::now();
                }
            }
        }
        cursor = region_end;
    }
    found
}

fn record_is_live(address: u64) -> bool {
    read_bytes(address, RECORD_SIZE).is_some_and(|record| valid_record(&record))
}

fn write_if_current(
    record_address: u64,
    field_address: u64,
    expected: u32,
    replacement: u32,
) -> bool {
    // Revalidate the record and field before using WriteProcessMemory. Unlike upstream's
    // SEH-wrapped compare/exchange, this guarded OS write is not atomic with the reread.
    if expected == replacement || !record_is_live(record_address) {
        return false;
    }
    if crate::mem::read::<u32>(field_address) != Some(expected) {
        return false;
    }
    let replacement = replacement.to_le_bytes();
    let mut written = 0usize;
    unsafe {
        WriteProcessMemory(
            GetCurrentProcess(),
            field_address as *const _,
            replacement.as_ptr().cast(),
            replacement.len(),
            &mut written,
        ) != 0
            && written == replacement.len()
    }
}

fn plan_icon_field(current: u32, saved: u32, enabled: bool) -> (Option<u32>, u32) {
    if enabled && current == 0 && saved != 0 {
        (Some(saved), 0)
    } else if !enabled && current != 0 {
        (Some(0), current)
    } else {
        (None, saved)
    }
}

fn apply_icon(enabled: bool, record: &mut HeatRecord, icon: usize) -> usize {
    if icon >= ICON_RANGES.len() || !record_is_live(record.address) {
        return 0;
    }
    let (from, to) = ICON_RANGES[icon];
    let mut changed = 0;
    for (index, offset) in (from..to).step_by(4).enumerate() {
        let Some(current) = crate::mem::read::<u32>(record.address + offset as u64) else {
            continue;
        };
        let (planned, next_saved) = plan_icon_field(current, record.saved[icon][index], enabled);
        if let Some(replacement) = planned
            && write_if_current(
                record.address,
                record.address + offset as u64,
                current,
                replacement,
            )
        {
            record.saved[icon][index] = next_saved;
            changed += 1;
        }
    }
    changed
}

fn apply_known_icons(state: &mut IconState) -> usize {
    state
        .records
        .retain(|record| record_is_live(record.address));
    let mut changed = 0;
    for record in &mut state.records {
        for icon in 0..ICON_RANGES.len() {
            changed += apply_icon(state.enabled[icon], record, icon);
        }
    }
    changed
}

fn prune_records(state: &mut IconState) {
    let had_records = !state.records.is_empty();
    state
        .records
        .retain(|record| record_is_live(record.address));
    if had_records && state.records.is_empty() {
        state.enabled = [true; 3];
    }
}

fn scan_and_clear(action: ScanAction) -> (usize, usize) {
    let records = scan_records();
    if CANCEL.load(Ordering::Relaxed) {
        return (records.len(), 0);
    }
    let mut state = ICONS.lock().unwrap();
    match action {
        ScanAction::RefreshIcons => {
            prune_records(&mut state);
            for address in records.iter().copied() {
                if state.records.iter().all(|record| record.address != address) {
                    state.records.push(HeatRecord {
                        address,
                        saved: [[0; 8]; 3],
                    });
                }
            }
            if state.records.is_empty() {
                state.enabled = [true; 3];
            }
            let changed = apply_known_icons(&mut state);
            (records.len(), changed)
        }
        ScanAction::ClearHeat => {
            let mut cleared = 0;
            for address in &records {
                let tier = read_bytes(address + TIER_OFFSET as u64, 4)
                    .and_then(|bytes| read_u32(&bytes, 0))
                    .unwrap_or_default();
                if tier != 0 && write_if_current(*address, address + TIER_OFFSET as u64, tier, 0) {
                    cleared += 1;
                }
            }
            prune_records(&mut state);
            (records.len(), cleared)
        }
    }
}

fn worker_result(action: ScanAction, records: usize, fields: usize, cancelled: bool) -> String {
    if cancelled {
        match action {
            ScanAction::RefreshIcons => "Identification scan stopped".into(),
            ScanAction::ClearHeat => "Heat scan stopped".into(),
        }
    } else if records == 0 {
        match action {
            ScanAction::RefreshIcons => "No active police heat records found".into(),
            ScanAction::ClearHeat => "No active police heat found".into(),
        }
    } else if matches!(action, ScanAction::ClearHeat) {
        format!("Cleared heat in {fields} police record(s)")
    } else {
        format!("Police identity icons updated in {records} record(s), {fields} field(s) changed")
    }
}

fn start_scan(game: &Game, action: ScanAction) -> String {
    if game.build.name != GAME_BUILD {
        return "Requires game build 1.0.2.1".into();
    }
    if BUSY.swap(true, Ordering::AcqRel) {
        return match action {
            ScanAction::RefreshIcons => "Identification scan already running".into(),
            ScanAction::ClearHeat => "Heat scan already running".into(),
        };
    }
    CANCEL.store(false, Ordering::Relaxed);
    let mut worker_slot = WORKER.lock().unwrap();
    if let Some(previous) = worker_slot.take() {
        let _ = previous.join();
    }
    match std::thread::Builder::new()
        .name("worldsmith-heat-scan".into())
        .spawn(move || {
            let result = std::panic::catch_unwind(|| {
                let (records, mut fields) = scan_and_clear(action);
                let mut state = ICONS.lock().unwrap();
                if matches!(action, ScanAction::RefreshIcons) {
                    fields += apply_known_icons(&mut state);
                } else {
                    prune_records(&mut state);
                }
                BUSY.store(false, Ordering::Release);
                worker_result(action, records, fields, CANCEL.load(Ordering::Relaxed))
            });
            let message = result.unwrap_or_else(|_| {
                BUSY.store(false, Ordering::Release);
                "Police heat operation failed safely".into()
            });
            crate::menu::tell(message);
        }) {
        Ok(worker) => {
            *worker_slot = Some(worker);
            "Identification scan started".into()
        }
        Err(_) => {
            BUSY.store(false, Ordering::Release);
            "Could not start identification scan".into()
        }
    }
}

fn refresh_icons(game: &Game) -> String {
    if game.build.name != GAME_BUILD {
        return "Requires game build 1.0.2.1".into();
    }
    let mut state = ICONS.lock().unwrap();
    prune_records(&mut state);
    if BUSY.load(Ordering::Acquire) {
        return "Icon change queued until the heat scan finishes".into();
    }
    if !state.records.is_empty() {
        let changed = apply_known_icons(&mut state);
        return format!(
            "Police identity icons updated in {} record(s), {changed} field(s) changed",
            state.records.len()
        );
    }
    drop(state);
    start_scan(game, ScanAction::RefreshIcons)
}

pub fn clear_identification(game: &Game) -> String {
    if game.build.name != GAME_BUILD {
        return "Requires game build 1.0.2.1".into();
    }
    {
        let mut state = ICONS.lock().unwrap();
        prune_records(&mut state);
        state.enabled = [false; 3];
    }
    refresh_icons(game)
}

pub fn icon_enabled(icon: usize) -> bool {
    ICONS
        .lock()
        .unwrap()
        .enabled
        .get(icon)
        .copied()
        .unwrap_or(true)
}

pub fn icon_label(icon: usize) -> &'static str {
    ["Clothing Icon", "Appearance Icon", "Vehicle Icon"]
        .get(icon)
        .copied()
        .unwrap_or("Identification Icon")
}

pub fn toggle_icon(game: &Game, icon: usize) -> String {
    if game.build.name != GAME_BUILD {
        return "Requires game build 1.0.2.1".into();
    }
    if icon >= ICON_RANGES.len() {
        return "Unknown identification icon".into();
    }
    let enabled = {
        let mut state = ICONS.lock().unwrap();
        prune_records(&mut state);
        state.enabled[icon] = !state.enabled[icon];
        state.enabled[icon]
    };
    let result = refresh_icons(game);
    if result.starts_with("Police identity icons updated") {
        format!(
            "{}: {}",
            icon_label(icon),
            if enabled { "on" } else { "off" }
        )
    } else {
        result
    }
}

pub fn clear_heat(game: &Game) -> String {
    start_scan(game, ScanAction::ClearHeat)
}

pub fn shutdown() {
    CANCEL.store(true, Ordering::Relaxed);
    if let Some(worker) = WORKER.lock().unwrap().take() {
        let _ = worker.join();
    }
    let mut state = ICONS.lock().unwrap();
    state.enabled = [true; 3];
    apply_known_icons(&mut state);
    BUSY.store(false, Ordering::Release);
}

pub fn frame() {
    if BUSY.load(Ordering::Acquire) || ICONS.lock().unwrap().records.is_empty() {
        return;
    }
    let now = Instant::now();
    {
        let mut last = LAST_CHECK.lock().unwrap();
        if last.is_some_and(|previous| now.duration_since(previous) < Duration::from_secs(1)) {
            return;
        }
        *last = Some(now);
    }
    let mut state = ICONS.lock().unwrap();
    prune_records(&mut state);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_record() -> Vec<u8> {
        let mut record = vec![0; RECORD_SIZE];
        record[0..4].copy_from_slice(&1u32.to_le_bytes());
        record[4..8].copy_from_slice(&1u32.to_le_bytes());
        record[PAIR_OFFSET..PAIR_OFFSET + 4].copy_from_slice(&6u32.to_le_bytes());
        record[PAIR_OFFSET + 4..PAIR_OFFSET + 8].copy_from_slice(&1u32.to_le_bytes());
        record[TIER_OFFSET..TIER_OFFSET + 4].copy_from_slice(&TIERS[0].to_le_bytes());
        record[TIER_OFFSET + 4..TIER_OFFSET + 8].copy_from_slice(&TIER_TAG.to_le_bytes());
        for (index, (from, to)) in IDENTITY_RANGES.iter().enumerate() {
            for offset in (*from..*to).step_by(4) {
                record[offset..offset + 4]
                    .copy_from_slice(&(index as u32 + offset as u32 + 1).to_le_bytes());
            }
        }
        record
    }

    #[test]
    fn accepts_only_records_with_matching_layout_counts_tier_and_tag() {
        let mut record = sample_record();
        assert!(valid_record(&record));
        record[TIER_OFFSET + 4] ^= 1;
        assert!(!valid_record(&record));
        record = sample_record();
        record[PAIR_OFFSET + 4..PAIR_OFFSET + 8].copy_from_slice(&7u32.to_le_bytes());
        assert!(!valid_record(&record));
        record = sample_record();
        record[TIER_OFFSET..TIER_OFFSET + 4].copy_from_slice(&0x1234_5678u32.to_le_bytes());
        assert!(!valid_record(&record));
    }

    #[test]
    fn scan_finds_aligned_heat_records_and_ignores_false_tiers() {
        let base = 0x1_0000u64;
        let mut bytes = vec![0; CHUNK_SIZE + RECORD_SIZE];
        let offset = 0x120usize;
        bytes[offset..offset + RECORD_SIZE].copy_from_slice(&sample_record());
        let false_at = offset + 0x200;
        bytes[false_at + TIER_OFFSET..false_at + TIER_OFFSET + 4]
            .copy_from_slice(&TIERS[1].to_le_bytes());
        bytes[false_at + TIER_OFFSET + 4..false_at + TIER_OFFSET + 8]
            .copy_from_slice(&TIER_TAG.to_le_bytes());
        let misaligned = offset + 0x108;
        bytes[misaligned..misaligned + RECORD_SIZE].copy_from_slice(&sample_record());
        let mut found = Vec::new();
        candidate_records(base, &bytes, &mut found);
        assert_eq!(found, [base + offset as u64]);
    }

    #[test]
    fn identity_fields_cover_clothing_appearance_and_vehicle_only() {
        let mut record = sample_record();
        record[0x3C..0x40].copy_from_slice(&0xAA55_AA55u32.to_le_bytes());
        let offsets: Vec<_> = IDENTITY_RANGES
            .iter()
            .flat_map(|(from, to)| (*from..*to).step_by(4))
            .collect();
        assert_eq!(offsets.len(), 13);
        assert!(!offsets.contains(&0x3C));
        assert_eq!(read_u32(&record, 0x3C), Some(0xAA55_AA55));
        assert_eq!(read_u32(&record, TIER_OFFSET), Some(TIERS[0]));
    }

    #[test]
    fn icon_restore_only_writes_values_the_mod_still_has_hidden() {
        assert_eq!(plan_icon_field(0x1234, 0, false), (Some(0), 0x1234));
        assert_eq!(plan_icon_field(0, 0x1234, true), (Some(0x1234), 0));
        assert_eq!(plan_icon_field(0x5678, 0x1234, true), (None, 0x1234));
        assert_eq!(plan_icon_field(0, 0x1234, false), (None, 0x1234));
    }

    #[test]
    fn completion_messages_distinguish_empty_scan_and_cancelled_scan() {
        assert_eq!(
            worker_result(ScanAction::RefreshIcons, 0, 0, false),
            "No active police heat records found"
        );
        assert_eq!(
            worker_result(ScanAction::RefreshIcons, 3, 12, false),
            "Police identity icons updated in 3 record(s), 12 field(s) changed"
        );
        assert_eq!(
            worker_result(ScanAction::RefreshIcons, 2, 0, true),
            "Identification scan stopped"
        );
        assert_eq!(
            worker_result(ScanAction::ClearHeat, 0, 0, false),
            "No active police heat found"
        );
        assert_eq!(
            worker_result(ScanAction::ClearHeat, 3, 2, false),
            "Cleared heat in 2 police record(s)"
        );
    }
}
