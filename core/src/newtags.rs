// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) const NEW_TAGS_ACTION: usize = 517;
pub(crate) const MARK_ALL_ACTION: usize = 518;
pub(crate) const FAVORITES_PAGE_KEY: u32 = 0xF000_0001;
pub(crate) const SEARCH_ROW_KEY: u32 = 0xF000_0002;

const SERIES: &str = "0.13";
const TAGS: &[(u32, &str)] = &[
    (FAVORITES_PAGE_KEY, "0.13.0"),
    (SEARCH_ROW_KEY, "0.13.0"),
    (NEW_TAGS_ACTION as u32, "0.13.1"),
];

static ENABLED: AtomicBool = AtomicBool::new(true);
static SEEN: std::sync::LazyLock<Mutex<HashSet<u32>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashSet::new()));
static DIRTY: AtomicBool = AtomicBool::new(false);
static DWELL: Mutex<Option<(u32, &'static str, std::time::Instant)>> = Mutex::new(None);

pub(crate) fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub(crate) fn toggle() -> bool {
    let enabled = !ENABLED.fetch_xor(true, Ordering::Relaxed);
    DIRTY.store(true, Ordering::Relaxed);
    enabled
}

pub(crate) fn action_version(action: usize) -> Option<&'static str> {
    TAGS.iter()
        .find_map(|(key, version)| (*key == action as u32).then_some(*version))
}

pub(crate) fn is_unseen(key: u32, version: &'static str) -> bool {
    if !enabled() {
        return false;
    }
    let seen = SEEN.lock().unwrap();
    !seen.contains(&seen_id(key, version)) && !seen.contains(&all_seen_id(version))
}

pub(crate) fn mark_seen(key: u32, version: &'static str) -> bool {
    let changed = SEEN.lock().unwrap().insert(seen_id(key, version));
    if changed {
        DIRTY.store(true, Ordering::Relaxed);
    }
    changed
}

pub(crate) fn mark_action_seen(action: usize) -> bool {
    action_version(action).is_some_and(|version| mark_seen(action as u32, version))
}

pub(crate) fn mark_all_seen() -> usize {
    let count = unseen_count();
    let mut seen = SEEN.lock().unwrap();
    seen.insert(all_seen_id("0.13.0"));
    seen.insert(all_seen_id("0.13.1"));
    for (key, version) in TAGS {
        seen.insert(seen_id(*key, version));
    }
    DIRTY.store(true, Ordering::Relaxed);
    *DWELL.lock().unwrap() = None;
    count
}

pub(crate) fn unseen_count() -> usize {
    if !enabled() {
        return 0;
    }
    TAGS.iter()
        .filter(|(key, version)| {
            let seen = SEEN.lock().unwrap();
            !seen.contains(&seen_id(*key, version)) && !seen.contains(&all_seen_id(version))
        })
        .count()
}

pub(crate) fn toggle_label() -> String {
    format!(
        "{}: {}",
        crate::lang::tr("NEW Tags"),
        if enabled() {
            crate::lang::tr("on")
        } else {
            crate::lang::tr("off")
        },
    )
}

pub(crate) fn tick_selected(tag: Option<(u32, &'static str)>) -> bool {
    let Some((key, version)) = tag.filter(|(key, version)| is_unseen(*key, version)) else {
        *DWELL.lock().unwrap() = None;
        return false;
    };
    let mut dwell = DWELL.lock().unwrap();
    match dwell.as_ref() {
        Some((last_key, last_version, since))
            if *last_key == key
                && *last_version == version
                && since.elapsed() >= std::time::Duration::from_millis(600) =>
        {
            *dwell = None;
            drop(dwell);
            mark_seen(key, version)
        }
        Some((last_key, last_version, _)) if *last_key == key && *last_version == version => false,
        _ => {
            *dwell = Some((key, version, std::time::Instant::now()));
            false
        }
    }
}

pub(crate) fn to_settings() -> String {
    let mut ids: Vec<u32> = SEEN.lock().unwrap().iter().copied().collect();
    ids.sort_unstable();
    format!(
        "new_tags={}\nnew_seen={}:{}\n",
        u8::from(enabled()),
        SERIES,
        ids.iter()
            .map(|id| format!("{id:08x}"))
            .collect::<Vec<_>>()
            .join(",")
    )
}

pub(crate) fn from_settings(enabled: Option<&str>, seen: Option<&str>) {
    ENABLED.store(saved_bool(enabled, true), Ordering::Relaxed);
    let mut entries = HashSet::new();
    if let Some(raw) = seen
        && let Some((series, values)) = raw.split_once(':')
        && series == SERIES
    {
        for value in values.split(',').filter(|value| !value.trim().is_empty()) {
            if let Ok(id) = u32::from_str_radix(value.trim(), 16) {
                entries.insert(id);
            }
        }
    }
    *SEEN.lock().unwrap() = entries;
    DIRTY.store(false, Ordering::Relaxed);
    *DWELL.lock().unwrap() = None;
}

pub(crate) fn reset() {
    ENABLED.store(true, Ordering::Relaxed);
    SEEN.lock().unwrap().clear();
    *DWELL.lock().unwrap() = None;
    DIRTY.store(true, Ordering::Relaxed);
}

pub(crate) fn take_dirty() -> bool {
    DIRTY.swap(false, Ordering::Relaxed)
}

pub(crate) fn key_for_action(action: usize) -> Option<(u32, &'static str)> {
    action_version(action).map(|version| (action as u32, version))
}

pub(crate) fn key_for_page(key: u32, version: &'static str) -> (u32, &'static str) {
    (key, version)
}

pub(crate) fn key_for_search() -> (u32, &'static str) {
    (SEARCH_ROW_KEY, "0.13.0")
}

fn saved_bool(value: Option<&str>, default: bool) -> bool {
    match value {
        Some("0") => false,
        Some("1") => true,
        _ => default,
    }
}

fn version_patch(version: &str) -> u8 {
    version
        .strip_prefix("0.13.")
        .and_then(|patch| patch.parse::<u8>().ok())
        .unwrap_or(0)
}

fn seen_id(key: u32, version: &str) -> u32 {
    stable_id(&format!("{version}|{key:08x}"))
}

fn all_seen_id(version: &str) -> u32 {
    stable_id(&format!("all|{}", version_patch(version)))
}

fn stable_id(text: &str) -> u32 {
    text.bytes().fold(2_166_136_261u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn seen_ids_are_stable_and_patch_scoped() {
        assert_eq!(
            super::seen_id(0xF000_0001, "0.13.0"),
            super::seen_id(0xF000_0001, "0.13.0")
        );
        assert_ne!(
            super::seen_id(0xF000_0001, "0.13.0"),
            super::seen_id(0xF000_0001, "0.13.1")
        );
        assert_eq!(super::version_patch("0.13.1"), 1);
        assert_eq!(super::version_patch("0.13.0"), 0);
    }

    #[test]
    fn seen_state_round_trips_and_mark_all_clears_the_current_series() {
        super::from_settings(Some("1"), None);
        assert!(super::is_unseen(super::FAVORITES_PAGE_KEY, "0.13.0"));
        assert!(super::mark_seen(super::FAVORITES_PAGE_KEY, "0.13.0"));
        assert!(!super::is_unseen(super::FAVORITES_PAGE_KEY, "0.13.0"));
        let saved = super::to_settings();
        let seen = saved
            .lines()
            .find_map(|line| line.strip_prefix("new_seen="))
            .unwrap();
        super::from_settings(Some("1"), Some(seen));
        assert!(!super::is_unseen(super::FAVORITES_PAGE_KEY, "0.13.0"));
        assert!(super::is_unseen(super::SEARCH_ROW_KEY, "0.13.0"));
        assert_eq!(super::mark_all_seen(), 2);
        assert_eq!(super::unseen_count(), 0);
        super::from_settings(Some("1"), None);
    }
    #[test]
    fn malformed_toggle_settings_keep_the_default_enabled_state() {
        assert!(super::saved_bool(None, true));
        assert!(super::saved_bool(Some("bad"), true));
        assert!(!super::saved_bool(Some("0"), true));
        assert!(super::saved_bool(Some("1"), false));
    }
}
