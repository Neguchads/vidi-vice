// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::game::{player_ped, world_position};
use crate::lang::tr;
use crate::locate::Game;
use crate::log;
use crate::mem::read;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub(crate) static KEY_OPEN: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0x77);
pub(crate) static KEY_ACT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0x75);

fn key_name(vk: u16) -> String {
    format!("F{}", vk.saturating_sub(0x6f))
}

fn request_unload() -> String {
    let Some(p) = crate::log::beside("unload.request") else {
        return "no folder to write the request".into();
    };
    if std::fs::write(&p, b"").is_err() {
        return "could not write the request".into();
    }
    log!("menu: unload requested");
    if crate::nap(std::time::Duration::from_secs(4)) {
        let _ = std::fs::remove_file(&p);
        return "this loader cannot unload: restart the game once with this build's loader".into();
    }
    "unloading".into()
}

fn next_key(key: &std::sync::atomic::AtomicU16, other: &std::sync::atomic::AtomicU16) -> u16 {
    let mut k = key.load(Ordering::Relaxed);
    loop {
        k = if (0x70..0x7b).contains(&k) {
            k + 1
        } else {
            0x70
        };
        if k != other.load(Ordering::Relaxed)
            && k != crate::car::vehicle_jump_key_value()
            && !(crate::hotkey::WAYPOINT_ACTION..=crate::hotkey::AUTODRIVE_WAYPOINT_ACTION)
                .any(|action| crate::hotkey::action_key(action) == Some(k))
        {
            key.store(k, Ordering::Relaxed);
            return k;
        }
    }
}
const NUM: [u16; 6] = [0x68, 0x62, 0x64, 0x66, 0x65, 0];
const ARROWS: [&[u16]; 6] = [&[0x26], &[0x28], &[0x25], &[0x27], &[0x0d], &[0x08]];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Key {
    Move(usize),
    Tab,
    Esc,
    Bksp,
    Char(char),
    TextRepeat(TextRepeat, u8),
    CaretLeft,
    CaretRight,
    CaretHome,
    CaretEnd,
    CopyText,
    PasteText,
    CutText,
    Jump(i32),
    Favorite,
    RenameFavorite,
    RemoveFavorite,
    CaptureHotkey(usize, u16, u8),
    ClearHotkey(usize),
    CancelHotkey(usize),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum TextRepeat {
    Character(char),
    Backspace,
    Left,
    Right,
}

const KEY_QUEUE_LIMIT: usize = 128;

fn repeatable_text_key(key: Key) -> Option<TextRepeat> {
    match key {
        Key::Char(ch) => Some(TextRepeat::Character(ch)),
        Key::Bksp => Some(TextRepeat::Backspace),
        Key::CaretLeft => Some(TextRepeat::Left),
        Key::CaretRight => Some(TextRepeat::Right),
        _ => None,
    }
}

fn repeated_text_key(key: TextRepeat) -> Key {
    match key {
        TextRepeat::Character(ch) => Key::Char(ch),
        TextRepeat::Backspace => Key::Bksp,
        TextRepeat::Left => Key::CaretLeft,
        TextRepeat::Right => Key::CaretRight,
    }
}

fn enqueue_key(queue: &mut std::collections::VecDeque<Key>, key: Key) -> bool {
    let Some(text_key) = repeatable_text_key(key) else {
        if queue.len() >= KEY_QUEUE_LIMIT {
            return false;
        }
        queue.push_back(key);
        return true;
    };

    if let Some(last) = queue.back_mut() {
        match *last {
            Key::Char(ch) if text_key == TextRepeat::Character(ch) => {
                *last = Key::TextRepeat(text_key, 2);
                return true;
            }
            Key::Bksp if text_key == TextRepeat::Backspace => {
                *last = Key::TextRepeat(text_key, 2);
                return true;
            }
            Key::CaretLeft if text_key == TextRepeat::Left => {
                *last = Key::TextRepeat(text_key, 2);
                return true;
            }
            Key::CaretRight if text_key == TextRepeat::Right => {
                *last = Key::TextRepeat(text_key, 2);
                return true;
            }
            Key::TextRepeat(previous, count) if previous == text_key && count < u8::MAX => {
                *last = Key::TextRepeat(previous, count + 1);
                return true;
            }
            _ => {}
        }
    }
    if queue.len() >= KEY_QUEUE_LIMIT {
        return false;
    }
    queue.push_back(key);
    true
}

static KEYS: Mutex<std::collections::VecDeque<Key>> = Mutex::new(std::collections::VecDeque::new());
static SUPPRESS_TEXT_KEY_UP: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];
static SUPPRESS_FREECAM_FOV_KEY_UP: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];
static OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static TYPING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static SEARCH_ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static FAVORITE_HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static FAVORITE_CAPTURED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static FAVORITES_ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FavoriteKeyEvent {
    Trigger,
    Consume,
    Pass,
}

fn favorite_key_event(
    down: bool,
    control: bool,
    held: &std::sync::atomic::AtomicBool,
    captured: &std::sync::atomic::AtomicBool,
) -> FavoriteKeyEvent {
    if down {
        if captured.load(Ordering::Relaxed) {
            return FavoriteKeyEvent::Consume;
        }
        if !held.swap(true, Ordering::Relaxed) && control {
            captured.store(true, Ordering::Relaxed);
            FavoriteKeyEvent::Trigger
        } else {
            FavoriteKeyEvent::Pass
        }
    } else {
        held.store(false, Ordering::Relaxed);
        if captured.swap(false, Ordering::Relaxed) {
            FavoriteKeyEvent::Consume
        } else {
            FavoriteKeyEvent::Pass
        }
    }
}

#[derive(Clone, Debug)]
enum Favorite {
    Action(usize),
    Section(usize),
    Slot(usize),
    Catalog(Kind, u64),
    Variant {
        model_hash: u64,
        set: String,
        item: u32,
        preset: bool,
        label: String,
    },
    CatalogGroup {
        kind: Kind,
        path: Vec<String>,
    },
    VariantGroup {
        model_hash: u64,
        group: String,
    },
}

impl PartialEq for Favorite {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Action(a), Self::Action(b))
            | (Self::Section(a), Self::Section(b))
            | (Self::Slot(a), Self::Slot(b)) => a == b,
            (Self::Catalog(ak, ah), Self::Catalog(bk, bh)) => ak == bk && ah == bh,
            (
                Self::Variant {
                    model_hash: am,
                    set: as_,
                    item: ai,
                    preset: ap,
                    ..
                },
                Self::Variant {
                    model_hash: bm,
                    set: bs,
                    item: bi,
                    preset: bp,
                    ..
                },
            ) => (am, as_, ai, ap) == (bm, bs, bi, bp),
            (
                Self::CatalogGroup { kind: ak, path: ap },
                Self::CatalogGroup { kind: bk, path: bp },
            ) => ak == bk && ap == bp,
            (
                Self::VariantGroup {
                    model_hash: am,
                    group: ag,
                },
                Self::VariantGroup {
                    model_hash: bm,
                    group: bg,
                },
            ) => am == bm && ag == bg,
            _ => false,
        }
    }
}

impl Eq for Favorite {}

const FAVORITES_SECTION: usize = 50;
const FIRST_FAVORITE_ROW: usize = 4;
const MAX_MENU_FAVORITES: usize = 50;
const MAX_THING_FAVORITES: usize = 200;
static FAVORITES: Mutex<Vec<Favorite>> = Mutex::new(Vec::new());
static FAVORITE_NAMES: Mutex<Vec<(Favorite, String)>> = Mutex::new(Vec::new());
const MAX_SEARCH_HISTORY: usize = 8;
static SEARCH_HISTORY: Mutex<Vec<String>> = Mutex::new(Vec::new());
const SEARCH_INDEX_MAX_AGE: std::time::Duration = std::time::Duration::from_secs(30);
static SEARCH_INDEXED_AT: Mutex<Option<std::time::Instant>> = Mutex::new(None);

fn search_index_stale(indexed_at: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    indexed_at.is_none_or(|indexed| now.saturating_duration_since(indexed) > SEARCH_INDEX_MAX_AGE)
}

fn slot_action_changes_search_catalog(is_saved: bool, overwrite: bool) -> bool {
    !is_saved || overwrite
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FavoriteCommand {
    AddFavorite,
    RemoveAll,
    AllSwitchesOn,
    AllSwitchesOff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FavoriteSwitch {
    Shared(usize),
    Action,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FavoriteLimit {
    Menu,
    Things,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FavoriteBucket {
    Menu,
    Catalog(Kind),
    VehicleVariant,
    SavedPosition,
}

fn favorite_bucket(favorite: &Favorite) -> FavoriteBucket {
    match favorite {
        Favorite::Catalog(kind, _) => FavoriteBucket::Catalog(*kind),
        Favorite::Variant { .. } | Favorite::VariantGroup { .. } => FavoriteBucket::VehicleVariant,
        Favorite::Slot(_) => FavoriteBucket::SavedPosition,
        _ => FavoriteBucket::Menu,
    }
}

fn favorite_limit(favorite: &Favorite) -> usize {
    if favorite_bucket(favorite) == FavoriteBucket::Menu {
        MAX_MENU_FAVORITES
    } else {
        MAX_THING_FAVORITES
    }
}

fn can_add_favorite(favorites: &[Favorite], favorite: &Favorite) -> bool {
    let bucket = favorite_bucket(favorite);
    favorites
        .iter()
        .filter(|item| favorite_bucket(item) == bucket)
        .count()
        < favorite_limit(favorite)
}

fn favorite_switch_kind(action: usize) -> Option<FavoriteSwitch> {
    if let Some(index) = action.checked_sub(TOGGLE)
        && index < crate::toggles::NAMES.len()
        && !matches!(index, 5 | 6 | 8 | 43 | 45 | 46)
    {
        return Some(FavoriteSwitch::Shared(index));
    }
    match action {
        25..=28 | 60 | 61 | 70 | 72 | 220 | 232 | POPUPS_ROW | 303 | 454 | 455 | 456 => {
            Some(FavoriteSwitch::Action)
        }
        221 => {
            #[cfg(feature = "experiments")]
            {
                Some(FavoriteSwitch::Action)
            }
            #[cfg(not(feature = "experiments"))]
            {
                None
            }
        }
        246 | 247 | 256 | 257 | 260 | 273 | 276 | 279 | 282 => Some(FavoriteSwitch::Action),
        _ => None,
    }
}

fn favorite_switch_actions(favorites: &[Favorite]) -> Vec<usize> {
    favorites
        .iter()
        .filter_map(|favorite| match favorite {
            Favorite::Action(action)
                if valid_favorite(favorite) && favorite_switch_kind(*action).is_some() =>
            {
                Some(*action)
            }
            _ => None,
        })
        .collect()
}

fn favorite_switch_state(action: usize) -> Option<bool> {
    if let Some(FavoriteSwitch::Shared(index)) = favorite_switch_kind(action) {
        return Some(crate::toggles::is_on(index));
    }
    match action {
        25 => Some(crate::wanted::NEVER.load(Ordering::Relaxed)),
        26 => Some(crate::player::GOD.load(Ordering::Relaxed)),
        27 => Some(crate::player::AMMO.load(Ordering::Relaxed)),
        28 => Some(crate::player::STAMINA.load(Ordering::Relaxed)),
        60 => Some(crate::outfit::active()),
        61 => Some(crate::outfit::guards_bare()),
        70 => Some(crate::car::HAZARDS.load(Ordering::Relaxed)),
        72 => Some(crate::car::AUTOPILOT.load(Ordering::Relaxed)),
        220 => Some(crate::prone::is_on()),
        #[cfg(feature = "experiments")]
        221 => Some(crate::prone::weapons()),
        232 => Some(crate::prone::hold_fire()),
        POPUPS_ROW => Some(popups()),
        303 => Some(crate::character_editor::is_comparing()),
        454 => Some(crate::spawn::SPAWN_INSIDE.load(Ordering::Relaxed)),
        455 => Some(crate::spawn::REMOVE_TRACKER_ON_SPAWN.load(Ordering::Relaxed)),
        456 => Some(crate::spawn::REPLACE_PREVIOUS.load(Ordering::Relaxed)),
        246 | 247 | 256 | 257 | 260 | 273 | 276 | 279 | 282 => crate::gaps::switch_state(action),
        _ => None,
    }
}

fn favorite_switch_context_allows(action: usize, on: bool, current: bool, inside: bool) -> bool {
    !(action == TOGGLE + crate::toggles::JETPACK && on && !current && inside)
}

fn favorite_switch_available(g: &Game, action: usize, on: bool) -> bool {
    if favorite_switch_kind(action).is_none() || action_section(action).is_none() {
        return false;
    }
    let here = *HERE.lock().unwrap();
    if !applies(action, &here) {
        return false;
    }
    let current = favorite_switch_state(action).unwrap_or(false);
    if !favorite_switch_context_allows(action, on, current, here.inside) {
        return false;
    }
    match action {
        70 | 72 | 260 | 282 if !here.inside => return false,
        25..=28 | 60 | 246 | 247 | 256 | 257 | 273 | 276 | 220 | 232 => return me(g).is_some(),
        #[cfg(feature = "experiments")]
        221 => return me(g).is_some(),
        _ => {}
    }
    true
}

fn apply_switch_change(current: bool, on: bool, change: impl FnOnce() -> bool) -> bool {
    current == on || change()
}

fn set_favorite_switch(g: &Game, action: usize, on: bool) -> bool {
    let Some(current) = favorite_switch_state(action) else {
        return false;
    };
    if current == on {
        return true;
    }
    match favorite_switch_kind(action) {
        Some(FavoriteSwitch::Shared(index)) => {
            apply_switch_change(current, on, || crate::toggles::toggle(index) == on)
        }
        Some(FavoriteSwitch::Action) => apply_switch_change(current, on, || {
            let _ = run_action(g, action);
            favorite_switch_state(action) == Some(on)
        }),
        None => false,
    }
}

fn apply_favorite_switches(g: &Game, favorites: &[Favorite], on: bool) -> String {
    let actions = favorite_switch_actions(favorites);
    if actions.is_empty() {
        return tr("No favorited switches").into();
    }
    let mut applied = 0;
    let mut skipped = 0;
    for action in actions {
        if !favorite_switch_available(g, action, on) || !set_favorite_switch(g, action, on) {
            skipped += 1;
        } else {
            applied += 1;
        }
    }
    let action = if on {
        "Favorite switches set on"
    } else {
        "Favorite switches set off"
    };
    format!(
        "{} {applied} · {} {skipped}",
        tr(action),
        tr("Switches skipped")
    )
}

fn favorite_of(m: &Menu, row: &Row) -> Option<Favorite> {
    match row {
        Row::FavoriteEntry(favorite) => Some(favorite.clone()),
        Row::Slot(k) if crate::positions::is_saved(*k) => Some(Favorite::Slot(*k)),
        Row::Catalog(kind, hash) => Some(Favorite::Catalog(*kind, *hash)),
        Row::CatalogGroup(kind, path) => Some(Favorite::CatalogGroup {
            kind: *kind,
            path: path.clone(),
        }),
        Row::Leaf(i) => m.at.and_then(|kind| {
            m.cats[kind as usize]
                .get(*i)
                .map(|entry| Favorite::Catalog(kind, entry.hash))
        }),
        Row::Var(k) => {
            let (model_index, variants) = m.var.as_ref()?;
            let model_hash = m.cats[Kind::Vehicle as usize].get(*model_index)?.hash;
            if *k == 0 {
                Some(Favorite::Variant {
                    model_hash,
                    set: String::new(),
                    item: 0,
                    preset: false,
                    label: "Default (traffic look)".into(),
                })
            } else {
                let (set, item, preset) = variants.get(k - 1)?.clone();
                Some(Favorite::Variant {
                    model_hash,
                    label: set
                        .trim_start_matches("decal: ")
                        .trim_start_matches("paint: ")
                        .replace('_', " "),
                    set,
                    item,
                    preset,
                })
            }
        }
        Row::Group(name, _) => {
            let kind = m.at?;
            let mut path = m.path.clone();
            path.push(name.clone());
            Some(Favorite::CatalogGroup { kind, path })
        }
        Row::VarGroup(group, _) => {
            let (model_index, _) = m.var.as_ref()?;
            let model_hash = m.cats[Kind::Vehicle as usize].get(*model_index)?.hash;
            Some(Favorite::VariantGroup {
                model_hash,
                group: (*group).into(),
            })
        }
        Row::Action(i) if *i < SUB => Some(Favorite::Action(*i)),
        Row::Section(i) if *i >= TOP && *i != FAVORITES_SECTION => Some(Favorite::Section(*i)),
        Row::Section(i) if *i < TOP => Some(Favorite::Section(*i)),
        _ => None,
    }
}

fn favorite_row(favorite: &Favorite) -> Option<Row> {
    match favorite {
        Favorite::Action(i) => Some(Row::Action(*i)),
        Favorite::Section(i) => Some(Row::Section(*i)),
        Favorite::Slot(i) => Some(Row::Slot(*i)),
        Favorite::Catalog(kind, hash) => Some(Row::Catalog(*kind, *hash)),
        Favorite::CatalogGroup { kind, path } => Some(Row::CatalogGroup(*kind, path.clone())),
        Favorite::Variant { .. } | Favorite::VariantGroup { .. } => None,
    }
}

fn action_section(action: usize) -> Option<usize> {
    SECTIONS
        .iter()
        .position(|section| section.2.contains(&action))
}

const PAGE_BINDING_BASE: usize = 10_000;

fn page_binding_action(section: usize) -> usize {
    PAGE_BINDING_BASE + section
}

fn page_binding_section(action: usize) -> Option<usize> {
    action
        .checked_sub(PAGE_BINDING_BASE)
        .filter(|section| *section < SECTIONS.len())
}

pub(crate) fn row_binding_supported(action: usize) -> bool {
    page_binding_section(action).is_some()
        || ((action < ADD_ROW_BINDING_ACTION
            || matches!(
                action,
                CLEAN_RECORDING_ACTION
                    | HOLIDAY_SNOW_ACTION
                    | THEME_CYCLE_ACTION
                    | THEME_RELOAD_ACTION
            ))
            && !matches!(
                action,
                crate::hotkey::WAYPOINT_ACTION
                    | crate::hotkey::UNDO_TELEPORT_ACTION
                    | crate::hotkey::AUTODRIVE_WAYPOINT_ACTION
                    | VEHICLE_JUMP_ACTION
            )
            && !matches!(
                action,
                crate::hotkey::WAYPOINT_PAD_ACTION..=crate::hotkey::VEHICLE_JUMP_PAD_ACTION
            )
            && action_section(action).is_some())
}

fn valid_favorite(favorite: &Favorite) -> bool {
    match favorite {
        Favorite::Action(i) => *i < SUB && SECTIONS.iter().any(|section| section.2.contains(i)),
        Favorite::Section(i) => {
            *i < SECTIONS.len() && *i != FAVORITES_SECTION && (*i < TOP || parent(*i).is_some())
        }
        Favorite::Slot(i) => *i < crate::positions::COUNT,
        Favorite::Catalog(_, hash) => *hash != 0,
        Favorite::Variant {
            model_hash,
            set,
            item,
            label,
            ..
        } => {
            *model_hash != 0
                && !label.is_empty()
                && label.len() <= 128
                && set.len() <= 128
                && ((*item == 0 && set.is_empty()) || (*item != 0 && !set.is_empty()))
        }
        Favorite::CatalogGroup { path, .. } => {
            !path.is_empty()
                && path.len() <= 16
                && path
                    .iter()
                    .all(|part| !part.is_empty() && part.len() <= 128)
        }
        Favorite::VariantGroup { model_hash, group } => {
            *model_hash != 0 && VAR_GROUPS.contains(&group.as_str())
        }
    }
}

fn parse_favorites(text: &str) -> Vec<Favorite> {
    let mut favorites = Vec::new();
    for token in text.split(',') {
        let favorite = match token.as_bytes().first().copied() {
            Some(b'a') => token[1..].parse::<usize>().ok().map(Favorite::Action),
            Some(b's') => decode_section_favorite(&token[1..]),
            Some(b'q') => token[1..].parse::<usize>().ok().map(Favorite::Slot),
            Some(b'c') => decode_catalog_favorite(&token[1..]),
            Some(b'v') => decode_variant_favorite(&token[1..]),
            Some(b'g') => decode_catalog_group_favorite(&token[1..]),
            Some(b'u') => decode_variant_group_favorite(&token[1..]),
            _ => None,
        };
        if let Some(favorite) = favorite.filter(valid_favorite)
            && !favorites.contains(&favorite)
            && can_add_favorite(&favorites, &favorite)
        {
            favorites.push(favorite);
        }
    }
    favorites
}

fn decode_catalog_favorite(value: &str) -> Option<Favorite> {
    let (kind, hash) = value.split_at_checked(1)?;
    if hash.len() != 16 {
        return None;
    }
    let kind = match kind {
        "p" => Kind::Prop,
        "b" => Kind::Building,
        "v" => Kind::Vehicle,
        "n" => Kind::Person,
        "a" => Kind::Anim,
        _ => return None,
    };
    let hash = u64::from_str_radix(hash, 16).ok()?;
    Some(Favorite::Catalog(kind, hash))
}

fn kind_tag(kind: Kind) -> &'static str {
    match kind {
        Kind::Prop => "p",
        Kind::Building => "b",
        Kind::Vehicle => "v",
        Kind::Person => "n",
        Kind::Anim => "a",
    }
}

fn parse_kind(tag: &str) -> Option<Kind> {
    match tag {
        "p" => Some(Kind::Prop),
        "b" => Some(Kind::Building),
        "v" => Some(Kind::Vehicle),
        "n" => Some(Kind::Person),
        "a" => Some(Kind::Anim),
        _ => None,
    }
}

fn decode_catalog_group_favorite(value: &str) -> Option<Favorite> {
    let mut parts = value.split(':');
    let kind = parse_kind(parts.next()?)?;
    let path: Vec<String> = parts.map(decode_hex).collect::<Option<_>>()?;
    Some(Favorite::CatalogGroup { kind, path })
}

fn decode_variant_group_favorite(value: &str) -> Option<Favorite> {
    let (model, group) = value.split_once(':')?;
    if model.len() != 16 {
        return None;
    }
    Some(Favorite::VariantGroup {
        model_hash: u64::from_str_radix(model, 16).ok()?,
        group: decode_hex(group)?,
    })
}

fn encode_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn decode_hex(value: &str) -> Option<String> {
    if value.len() > 256 || !value.len().is_multiple_of(2) {
        return None;
    }
    String::from_utf8(
        value
            .as_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
            .collect::<Option<_>>()?,
    )
    .ok()
}

fn decode_variant_favorite(value: &str) -> Option<Favorite> {
    let mut fields = value.splitn(5, ':');
    let model = fields.next()?;
    let item_text = fields.next()?;
    if model.len() != 16 || item_text.len() != 8 {
        return None;
    }
    let model_hash = u64::from_str_radix(model, 16).ok()?;
    let item = u32::from_str_radix(item_text, 16).ok()?;
    let preset = match fields.next()? {
        "0" => false,
        "1" => true,
        _ => return None,
    };
    let set = decode_hex(fields.next()?)?;
    let label = decode_hex(fields.next()?)?;
    Some(Favorite::Variant {
        model_hash,
        set,
        item,
        preset,
        label,
    })
}

fn decode_section_favorite(hex: &str) -> Option<Favorite> {
    if hex.is_empty() || hex.len() > 128 || !hex.len().is_multiple_of(2) {
        return None;
    }
    let bytes: Vec<u8> = hex
        .as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect::<Option<_>>()?;
    let name = String::from_utf8(bytes).ok()?;
    SECTIONS
        .iter()
        .position(|section| section.0 == name)
        .map(Favorite::Section)
}

fn encode_favorites(favorites: &[Favorite]) -> String {
    favorites
        .iter()
        .map(|favorite| match favorite {
            Favorite::Action(i) => format!("a{i}"),
            Favorite::Section(i) => {
                let hex = SECTIONS[*i]
                    .0
                    .as_bytes()
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>();
                format!("s{hex}")
            }
            Favorite::Slot(i) => format!("q{i}"),
            Favorite::Catalog(kind, hash) => format!(
                "c{}{hash:016x}",
                match kind {
                    Kind::Prop => "p",
                    Kind::Building => "b",
                    Kind::Vehicle => "v",
                    Kind::Person => "n",
                    Kind::Anim => "a",
                }
            ),
            Favorite::Variant {
                model_hash,
                set,
                item,
                preset,
                label,
            } => format!(
                "v{model_hash:016x}:{item:08x}:{}:{}:{}",
                u8::from(*preset),
                encode_hex(set.as_bytes()),
                encode_hex(label.as_bytes())
            ),
            Favorite::CatalogGroup { kind, path } => format!(
                "g{}:{}",
                kind_tag(*kind),
                path.iter()
                    .map(|part| encode_hex(part.as_bytes()))
                    .collect::<Vec<_>>()
                    .join(":")
            ),
            Favorite::VariantGroup { model_hash, group } => {
                format!("u{model_hash:016x}:{}", encode_hex(group.as_bytes()))
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn encode_favorite_names(names: &[(Favorite, String)]) -> String {
    names
        .iter()
        .filter(|(favorite, name)| {
            valid_favorite(favorite) && !name.trim().is_empty() && name.len() <= 128
        })
        .map(|(favorite, name)| {
            format!(
                "{}={}",
                encode_favorites(std::slice::from_ref(favorite)),
                encode_hex(name.trim().as_bytes())
            )
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_favorite_names(text: &str, favorites: &[Favorite]) -> Vec<(Favorite, String)> {
    let mut names = Vec::new();
    for token in text.split(',') {
        let Some((identity, encoded_name)) = token.split_once('=') else {
            continue;
        };
        let Some(favorite) = parse_favorites(identity)
            .into_iter()
            .next()
            .filter(|favorite| favorites.contains(favorite))
        else {
            continue;
        };
        let Some(name) = decode_hex(encoded_name).map(|name| name.trim().to_string()) else {
            continue;
        };
        if !name.is_empty()
            && name.len() <= 128
            && !names.iter().any(|(existing, _)| existing == &favorite)
        {
            names.push((favorite, name));
        }
    }
    names
}

fn normalized_search_query(query: &str) -> Option<String> {
    let query = query.trim();
    (!query.is_empty() && query.len() <= 160 && !query.chars().any(char::is_control))
        .then(|| query.to_string())
}

fn remember_search_in(history: &mut Vec<String>, query: &str) -> bool {
    let Some(query) = normalized_search_query(query) else {
        return false;
    };
    let before = history.clone();
    history.retain(|recent| !recent.eq_ignore_ascii_case(&query));
    history.insert(0, query);
    history.truncate(MAX_SEARCH_HISTORY);
    *history != before
}

fn encode_search_history(history: &[String]) -> String {
    history
        .iter()
        .filter_map(|query| normalized_search_query(query))
        .take(MAX_SEARCH_HISTORY)
        .map(|query| encode_hex(query.as_bytes()))
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_search_history(encoded: &str) -> Vec<String> {
    let mut history = Vec::new();
    for token in encoded.split(',').take(MAX_SEARCH_HISTORY * 4) {
        let Some(query) = decode_hex(token) else {
            continue;
        };
        let Some(query) = normalized_search_query(&query) else {
            continue;
        };
        if !history
            .iter()
            .any(|recent: &String| recent.eq_ignore_ascii_case(&query))
        {
            history.push(query);
            if history.len() == MAX_SEARCH_HISTORY {
                break;
            }
        }
    }
    history
}

fn remember_search(query: &str) {
    let changed = remember_search_in(&mut SEARCH_HISTORY.lock().unwrap(), query);
    if changed {
        crate::settings::save();
    }
}

pub(crate) fn search_history_settings() -> String {
    format!(
        "search_history={}\n",
        encode_search_history(&SEARCH_HISTORY.lock().unwrap())
    )
}

pub(crate) fn load_search_history(value: Option<&str>) {
    *SEARCH_HISTORY.lock().unwrap() = parse_search_history(value.unwrap_or_default());
}

fn favorite_name(favorite: &Favorite) -> Option<String> {
    FAVORITE_NAMES
        .lock()
        .unwrap()
        .iter()
        .find(|(row, _)| row == favorite)
        .map(|(_, name)| name.clone())
}

fn set_favorite_name(favorite: Favorite, name: &str) {
    let mut names = FAVORITE_NAMES.lock().unwrap();
    names.retain(|(row, _)| row != &favorite);
    let name = name.trim();
    if !name.is_empty() && name.len() <= 128 {
        names.push((favorite, name.to_string()));
    }
}

fn toggle_favorite_in(
    favorites: &mut Vec<Favorite>,
    favorite: Favorite,
) -> Result<bool, FavoriteLimit> {
    if let Some(i) = favorites.iter().position(|f| f == &favorite) {
        favorites.remove(i);
        Ok(false)
    } else if can_add_favorite(favorites, &favorite) {
        favorites.push(favorite);
        Ok(true)
    } else {
        Err(if favorite_bucket(&favorite) == FavoriteBucket::Menu {
            FavoriteLimit::Menu
        } else {
            FavoriteLimit::Things
        })
    }
}

fn toggle_favorite(m: &mut Menu, row: &Row) {
    let Some(favorite) = favorite_of(m, row).filter(valid_favorite) else {
        m.status = tr("This row cannot be added to Favorites").into();
        return;
    };
    let changed = toggle_favorite_in(&mut FAVORITES.lock().unwrap(), favorite);
    m.status = match changed {
        Ok(true) => tr("Added to Favorites").into(),
        Ok(false) => {
            if let Some(favorite) = favorite_of(m, row) {
                FAVORITE_NAMES
                    .lock()
                    .unwrap()
                    .retain(|(existing, _)| existing != &favorite);
            }
            tr("Removed from Favorites").into()
        }
        Err(FavoriteLimit::Menu) => tr("Favorites limit reached (50)").into(),
        Err(FavoriteLimit::Things) => tr("Catalog favorite limit reached (200)").into(),
    };
    if m.section == Some(FAVORITES_SECTION) {
        rebuild(m);
        if let Some(sel) = m.sel.last_mut() {
            *sel = (*sel).min(m.rows.len().saturating_sub(1));
        }
    }
}

fn confirm_favorite_command(m: &mut Menu, command: FavoriteCommand, text: &'static str) -> bool {
    let confirmed = m.favorite_confirm.is_some_and(|(previous, at)| {
        previous == command && at.elapsed() <= std::time::Duration::from_secs(3)
    });
    if confirmed {
        m.favorite_confirm = None;
        true
    } else {
        m.favorite_confirm = Some((command, std::time::Instant::now()));
        m.status = tr(text).into();
        false
    }
}

fn remove_selected_favorite(m: &mut Menu) {
    let level = m.sel.len().saturating_sub(1);
    let Some(Row::FavoriteEntry(favorite)) = m.rows.get(m.sel[level]).cloned() else {
        m.status = tr("Select a favorite row first").into();
        return;
    };
    FAVORITES.lock().unwrap().retain(|row| row != &favorite);
    FAVORITE_NAMES
        .lock()
        .unwrap()
        .retain(|(row, _)| row != &favorite);
    m.status = tr("Removed from Favorites").into();
    rebuild(m);
    m.sel[level] = m.sel[level].min(m.rows.len().saturating_sub(1));
}

fn move_selected_favorite(m: &mut Menu, direction: isize) {
    let level = m.sel.len().saturating_sub(1);
    let Some(Row::FavoriteEntry(favorite)) = m.rows.get(m.sel[level]).cloned() else {
        return;
    };
    let mut favorites = FAVORITES.lock().unwrap();
    let Some(index) = favorites.iter().position(|row| row == &favorite) else {
        return;
    };
    let target =
        (index as isize + direction).clamp(0, favorites.len().saturating_sub(1) as isize) as usize;
    if target != index {
        favorites.swap(index, target);
        m.sel[level] = FIRST_FAVORITE_ROW + target;
        m.status = tr("Favorite moved").into();
    }
}

fn favorite_command(
    g: &Game,
    m: &mut Menu,
    command: FavoriteCommand,
) -> Option<Box<dyn FnOnce() -> String + Send>> {
    match command {
        FavoriteCommand::AddFavorite => {
            start_favorite_picker(m);
            None
        }
        FavoriteCommand::RemoveAll => {
            if confirm_favorite_command(
                m,
                command,
                "Press again within 3 seconds to remove all favorites",
            ) {
                FAVORITES.lock().unwrap().clear();
                FAVORITE_NAMES.lock().unwrap().clear();
                m.status = tr("All favorites removed").into();
                rebuild(m);
                if let Some(selected) = m.sel.last_mut() {
                    *selected = (*selected).min(m.rows.len().saturating_sub(1));
                }
            }
            None
        }
        FavoriteCommand::AllSwitchesOn | FavoriteCommand::AllSwitchesOff => {
            let on = command == FavoriteCommand::AllSwitchesOn;
            let message = if on {
                "Press again within 3 seconds to turn all favorited switches on"
            } else {
                "Press again within 3 seconds to turn all favorited switches off"
            };
            if confirm_favorite_command(m, command, message) {
                let favorites = FAVORITES.lock().unwrap().clone();
                let g = *g;
                Some(Box::new(move || {
                    apply_favorite_switches(&g, &favorites, on)
                }))
            } else {
                None
            }
        }
    }
}

pub(crate) fn favorites_settings() -> String {
    format!(
        "favorites={}\nfavorite_names={}\n",
        encode_favorites(&FAVORITES.lock().unwrap()),
        encode_favorite_names(&FAVORITE_NAMES.lock().unwrap())
    )
}

pub(crate) fn load_favorites(value: Option<&str>) {
    *FAVORITES.lock().unwrap() = parse_favorites(value.unwrap_or_default());
    FAVORITE_NAMES.lock().unwrap().clear();
}

pub(crate) fn load_favorite_names(value: Option<&str>) {
    let favorites = FAVORITES.lock().unwrap().clone();
    let names = parse_favorite_names(value.unwrap_or_default(), &favorites);
    *FAVORITE_NAMES.lock().unwrap() = names;
}

pub(crate) fn is_open() -> bool {
    OPEN.load(Ordering::Relaxed)
}

pub(crate) fn open_key() -> u16 {
    KEY_OPEN.load(Ordering::Relaxed)
}

/// One menu action at a time, off the worker loop: a slow game task can no
/// longer freeze the menu, the overlay or the controller gate.
static JOB_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static JOB_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static JOB_START: Mutex<Option<std::time::Instant>> = Mutex::new(None);
const JOB_LIMIT: std::time::Duration = std::time::Duration::from_secs(40);

fn start_job(job: Box<dyn FnOnce() -> String + Send>) {
    let stale = JOB_START
        .lock()
        .unwrap()
        .is_some_and(|t| t.elapsed() > JOB_LIMIT);
    if JOB_BUSY.load(Ordering::Relaxed) && !stale {
        log!("menu: an action is still running; keeping it");
        return;
    }
    let id = JOB_ID.fetch_add(1, Ordering::SeqCst) + 1;
    JOB_BUSY.store(true, Ordering::Relaxed);
    *JOB_START.lock().unwrap() = Some(std::time::Instant::now());
    MENU.lock().unwrap().status = "working...".into();
    std::thread::spawn(move || {
        let s = job();
        log!("menu: {s}");
        if JOB_ID.load(Ordering::SeqCst) == id {
            MENU.lock().unwrap().status = s;
            JOB_BUSY.store(false, Ordering::Relaxed);
        }
    });
}

/// Close the menu, drop every queued key and cancel the action in flight.
/// Bound to holding the menu key (keyboard) or B (controller) while the menu
/// is open, so a stuck action never traps the player in the menu.
pub fn reset() {
    JOB_ID.fetch_add(1, Ordering::SeqCst);
    PARTS_SCAN_ID.fetch_add(1, Ordering::SeqCst);
    JOB_BUSY.store(false, Ordering::Relaxed);
    crate::scriptspawn::cancel();
    crate::hotkey::reset_capture();
    crate::padmenu::unlock();
    KEYS.lock().unwrap().clear();
    let mut m = MENU.lock().unwrap();
    let cats = std::mem::take(&mut m.cats);
    *m = Menu {
        open: false,
        at: None,
        path: Vec::new(),
        sel: vec![0],
        rows: Vec::new(),
        cats,
        slots: false,
        status: String::new(),
        keys: [false; 6],
        var: None,
        var_group: None,
        cars: None,
        section: None,
        pick: None,
        index: Vec::new(),
        search: None,
        favorite_confirm: None,
        saved: false,
        wardrobe: None,
        parts: None,
        available_parts: None,
        available_slot: None,
        global_parts: None,
        show_global_parts: false,
    };
    OPEN.store(false, Ordering::Relaxed);
    TYPING.store(false, Ordering::Relaxed);
    SEARCH_ACTIVE.store(false, Ordering::Relaxed);
    FAVORITES_ACTIVE.store(false, Ordering::Relaxed);
    log!("menu: reset by the emergency key");
}

fn nav(vk: u16) -> Option<usize> {
    (0..6)
        .find(|&k| (NUM[k] == vk && vk != 0) || ARROWS[k].contains(&vk))
        .map(|k| k + 1)
}

fn key_of(vk: u16, typing: bool) -> Option<Key> {
    key_of_with_search(
        vk,
        typing,
        SEARCH_ACTIVE.load(Ordering::Relaxed),
        crate::pressed(0x11),
    )
}

fn key_of_with_search(vk: u16, typing: bool, search_active: bool, control: bool) -> Option<Key> {
    if vk == 0x1b && (typing || search_active) {
        return Some(Key::Esc);
    }
    if typing {
        if control {
            match vk {
                0x43 => return Some(Key::CopyText),
                0x56 => return Some(Key::PasteText),
                0x58 => return Some(Key::CutText),
                _ => {}
            }
        }
        match vk {
            0x08 => return Some(Key::Bksp),
            0x25 => return Some(Key::CaretLeft),
            0x27 => return Some(Key::CaretRight),
            0x24 => return Some(Key::CaretHome),
            0x23 => return Some(Key::CaretEnd),
            0x20 => return Some(Key::Char(' ')),
            0x30..=0x39 | 0x41..=0x5a => {
                return Some(Key::Char((vk as u8).to_ascii_lowercase() as char));
            }
            _ => {}
        }
    }
    match vk {
        0x09 => Some(Key::Tab),
        0x21 => Some(Key::Jump(-10)),
        0x22 => Some(Key::Jump(10)),
        0x24 => Some(Key::Jump(i32::MIN)),
        0x23 => Some(Key::Jump(i32::MAX)),
        0xbd if !typing => Some(Key::Move(6)),
        _ => nav(vk).map(Key::Move),
    }
}

fn freecam_fov_key(vk: u16) -> Option<bool> {
    match vk {
        0x5a => Some(false), // Z narrows
        0x58 => Some(true),  // X widens
        _ => None,
    }
}

fn should_capture_freecam_fov(menu_open: bool, freecam_on: bool, alt: bool, control: bool) -> bool {
    !menu_open && freecam_on && !alt && !control
}

fn consume_suppressed_key_up(vk: u16, flags: &[AtomicBool; 256]) -> bool {
    flags
        .get(vk as usize)
        .is_some_and(|held| held.swap(false, Ordering::AcqRel))
}

unsafe extern "system" fn keyboard(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match std::panic::catch_unwind(|| unsafe { keyboard_inner(code, wp, lp) }) {
        Ok(result) => result,
        Err(payload) => {
            crate::bg_log::record_panic("keyboard hook", payload.as_ref(), None);
            unsafe { CallNextHookEx(std::ptr::null_mut(), code, wp, lp) }
        }
    }
}

unsafe fn keyboard_inner(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && crate::game_focused() {
        let k = unsafe { &*(lp as *const KBDLLHOOKSTRUCT) };
        let (vk, down, typing) = (
            k.vkCode as u16,
            wp == WM_KEYDOWN as usize || wp == WM_SYSKEYDOWN as usize,
            TYPING.load(Ordering::Relaxed),
        );
        let alt = k.flags & LLKHF_ALTDOWN != 0;
        crate::stuckkey::event(vk, down);
        let suppress_key_up = SUPPRESS_TEXT_KEY_UP.get(vk as usize);
        let suppress_fov_key_up = SUPPRESS_FREECAM_FOV_KEY_UP.get(vk as usize);
        if !down && consume_suppressed_key_up(vk, &SUPPRESS_TEXT_KEY_UP) {
            return 1;
        }
        if !down && consume_suppressed_key_up(vk, &SUPPRESS_FREECAM_FOV_KEY_UP) {
            return 1;
        }
        if crate::stuckkey::is_stale(vk) {
            return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wp, lp) };
        }
        let capture = crate::hotkey::capture_target();
        if crate::hotkey::capture_key_held(vk) {
            if !down {
                crate::hotkey::note_capture_key_up(vk);
            }
            return 1;
        }
        if capture != 0 {
            if down {
                if vk == 0x1b {
                    if let Ok(mut q) = KEYS.try_lock()
                        && q.len() < KEY_QUEUE_LIMIT
                    {
                        q.push_back(Key::CancelHotkey(capture));
                    }
                } else if vk == 0x08 {
                    crate::hotkey::note_capture_key_down(vk);
                    if let Ok(mut q) = KEYS.try_lock()
                        && q.len() < KEY_QUEUE_LIMIT
                    {
                        q.push_back(Key::ClearHotkey(capture));
                    }
                } else if crate::hotkey::capture_key_supported(vk) {
                    crate::hotkey::note_capture_key_down(vk);
                    if let Ok(mut q) = KEYS.try_lock()
                        && q.len() < KEY_QUEUE_LIMIT
                    {
                        q.push_back(Key::CaptureHotkey(
                            capture,
                            vk,
                            crate::hotkey::modifier_mask(),
                        ));
                    }
                }
            }
            return 1;
        }
        if down
            && let Some(forward) = freecam_fov_key(vk)
            && should_capture_freecam_fov(
                OPEN.load(Ordering::Relaxed),
                crate::toggles::freecam_on(),
                alt,
                crate::pressed(0x11),
            )
        {
            if let Some(held) = suppress_fov_key_up {
                held.store(true, Ordering::Release);
            }
            crate::toggles::adjust_cam_fov(forward);
            return 1;
        }
        if vk == 0x46
            && FAVORITE_CAPTURED.load(Ordering::Relaxed)
            && favorite_key_event(
                down,
                crate::pressed(0x11),
                &FAVORITE_HELD,
                &FAVORITE_CAPTURED,
            ) != FavoriteKeyEvent::Pass
        {
            return 1;
        }
        if OPEN.load(Ordering::Relaxed) && crate::input::keyboard_nav() {
            if vk == 0x46 {
                match favorite_key_event(
                    down,
                    crate::pressed(0x11),
                    &FAVORITE_HELD,
                    &FAVORITE_CAPTURED,
                ) {
                    FavoriteKeyEvent::Trigger => {
                        if let Ok(mut q) = KEYS.try_lock()
                            && q.len() < KEY_QUEUE_LIMIT
                        {
                            q.push_back(Key::Favorite);
                        }
                        return 1;
                    }
                    FavoriteKeyEvent::Consume => return 1,
                    FavoriteKeyEvent::Pass => {}
                }
            }
            if FAVORITES_ACTIVE.load(Ordering::Relaxed) && !typing && matches!(vk, 0x52 | 0x2e) {
                if down
                    && let Ok(mut q) = KEYS.try_lock()
                    && q.len() < KEY_QUEUE_LIMIT
                {
                    q.push_back(if vk == 0x52 {
                        Key::RenameFavorite
                    } else {
                        Key::RemoveFavorite
                    });
                }
                return 1;
            }
            if let Some(m) = key_of(vk, typing).filter(|_| !alt) {
                if down {
                    let mut q = KEYS
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    enqueue_key(&mut q, m);
                }
                if down && typing {
                    if let Some(held) = suppress_key_up {
                        held.store(true, Ordering::Release);
                    }
                }
                if down || matches!(m, Key::Move(_)) {
                    return 1;
                }
            } else if typing
                && down
                && !alt
                && !(0x70..=0x87).contains(&vk)
                && !matches!(vk, 0x5b | 0x5c)
            {
                if let Some(held) = suppress_key_up {
                    held.store(true, Ordering::Release);
                }
                return 1;
            }
        }
        if !OPEN.load(Ordering::Relaxed)
            && crate::hotkey::row_binding_should_suppress_key(
                vk,
                crate::hotkey::modifier_mask(),
                down,
            )
        {
            return 1;
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wp, lp) }
}
const ROWS: usize = 16;
const CLASS: &str = "worldsmith_menu";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    Prop,
    Building,
    Vehicle,
    Person,
    Anim,
}

struct Entry {
    name: String,
    hash: u64,
    size: f32,
    path: Vec<String>,
}

#[derive(Clone)]
enum Row {
    Group(String, usize),
    Leaf(usize),
    Action(usize),
    Var(usize),
    VarGroup(&'static str, usize),
    Car(usize),
    Section(usize),
    FavoriteEntry(Favorite),
    FavoriteCommand(FavoriteCommand),
    Catalog(Kind, u64),
    CatalogGroup(Kind, Vec<String>),
    Pick(usize, usize),
    Search,
    Slot(usize),
    Saved(usize),
    WardrobeItem(usize),
    Part(usize),
    AvailableSlot(u32),
    AvailablePart(usize),
    GlobalPart(usize),
    KeyBinding(usize),
    KeyBindingGameInput(usize),
    KeyBindingPad(usize),
    WeatherType(usize),
    VehicleBuild(usize),
}

const CURRENT_VEHICLE_PARTS_SECTION: usize = 52;
const VEHICLE_PAINT_SECTION: usize = 53;
const REFRESH_VEHICLE_PARTS_ACTION: usize = 490;
const BROWSE_VEHICLE_PARTS_ACTION: usize = 491;
const BACK_TO_INSTALLED_PARTS_ACTION: usize = 492;
const BACK_TO_PART_SLOTS_ACTION: usize = 493;
const BROWSE_ALL_GAME_PARTS_ACTION: usize = 494;
const BACK_TO_KIT_PARTS_ACTION: usize = 495;
const FIX_VEHICLE_TYRES_ACTION: usize = 496;
const ENGINE_POWER_ACTION: usize = 497;
const TOP_SPEED_BOOST_ACTION: usize = 498;
const NITROUS_PART_ACTION: usize = 499;
const BRAKE_POWER_ACTION: usize = 500;
const GRIP_ACTION: usize = 501;
pub(crate) const VEHICLE_JUMP_ACTION: usize = 502;
const VEHICLE_JUMP_HEIGHT_ACTION: usize = 503;
const VEHICLE_JUMP_KEY_ACTION: usize = 504;
const SUPER_JUMP_ACTION: usize = 505;
const SUPER_JUMP_HEIGHT_ACTION: usize = 506;
const SUPER_JUMP_FORWARD_ACTION: usize = 507;
const CLEAR_IDENTIFICATION_ACTION: usize = 509;
const CLEAR_HEAT_ACTION: usize = 510;
const CLOTHING_ICON_ACTION: usize = 511;
const APPEARANCE_ICON_ACTION: usize = 512;
const VEHICLE_ICON_ACTION: usize = 513;
const ADD_ROW_BINDING_ACTION: usize = 523;
const CLEAR_ROW_BINDINGS_ACTION: usize = 524;
const WEATHER_FIX_ACTION: usize = 525;
const WEATHER_SEASON_ACTION: usize = 526;
const WEATHER_LET_GO_ACTION: usize = 527;
const WEATHER_TIMED_ACTION: usize = 528;
const WEATHER_LET_GO_NOW_ACTION: usize = 529;
const WEATHER_STATUS_ACTION: usize = 530;
const WEATHER_SEASON_NOW_ACTION: usize = 531;
const WEATHER_STORY_SEASON_ACTION: usize = 532;
const WEATHER_LOCK_ACTION: usize = 533;
const WEATHER_SESSION_ACTION: usize = 534;
const FREECAM_FOV_ACTION: usize = 535;
const CLEAN_RECORDING_ACTION: usize = 536;
const HOLIDAY_SNOW_ACTION: usize = 537;
const THEME_CYCLE_ACTION: usize = 538;
const THEME_RELOAD_ACTION: usize = 539;
const APPEARANCE_SECTION: usize = 64;
const PANEL_OPACITY_ACTION: usize = 544;
const MENU_FONT_ACTION: usize = 545;
const VEHICLE_BUILDS_SECTION: usize = 65;
const SAVE_VEHICLE_BUILD_ACTION: usize = 540;
const EXPAND_VEHICLE_BUILDS_ACTION: usize = 541;
const FULL_UPGRADE_RUNTIME_ACTION: usize = 542;
const KEEP_WEATHER_ACTION: usize = 543;
const WEATHER_FIX_SECTION: usize = 63;
const ROW_BINDINGS_SECTION: usize = 54;
static PICK_ROW_BINDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static CLEAN_RECORDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub(crate) static PANEL_OPACITY: AtomicUsize = AtomicUsize::new(85);
pub(crate) static MENU_FONT: AtomicUsize = AtomicUsize::new(0);

const MENU_FONT_LABELS: [&str; 4] = ["GTA VI (Art Deco)", "Chalet 1960", "Arial", "Segoe UI"];

fn menu_font_face() -> &'static str {
    match MENU_FONT
        .load(Ordering::Relaxed)
        .min(MENU_FONT_LABELS.len() - 1)
    {
        0 => "GTAArtDeco",
        1 => "Chalet London Nineteen Sixty",
        2 => "Arial",
        _ => "Segoe UI",
    }
}

fn menu_font_label() -> &'static str {
    tr(MENU_FONT_LABELS[MENU_FONT
        .load(Ordering::Relaxed)
        .min(MENU_FONT_LABELS.len() - 1)])
}

fn panel_opacity_alpha(percent: usize) -> u8 {
    ((percent.clamp(65, 100) * 255 + 50) / 100) as u8
}

fn step_panel_opacity(forward: bool) -> String {
    let old = PANEL_OPACITY.load(Ordering::Relaxed).clamp(65, 100);
    let next = if forward {
        old.saturating_add(5).min(100)
    } else {
        old.saturating_sub(5).max(65)
    };
    PANEL_OPACITY.store(next, Ordering::Relaxed);
    crate::settings::save();
    format!("{}: {next}%", tr("Panel Opacity"))
}

fn step_menu_font(forward: bool) -> String {
    let count = MENU_FONT_LABELS.len();
    let old = MENU_FONT.load(Ordering::Relaxed).min(count - 1);
    let next = if forward {
        (old + 1) % count
    } else {
        (old + count - 1) % count
    };
    MENU_FONT.store(next, Ordering::Relaxed);
    crate::settings::save();
    format!("{}: {}", tr("Menu Font"), menu_font_label())
}

#[derive(Clone)]
struct LocalTheme {
    source_id: String,
    definition: crate::theme::ThemeDefinition,
    dependencies: Vec<String>,
}

static LOCAL_THEMES: Mutex<Vec<LocalTheme>> = Mutex::new(Vec::new());

#[derive(Clone, Debug, PartialEq, Eq)]
struct ThemeFileSignature {
    len: u64,
    modified: Option<std::time::SystemTime>,
    content_hash: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ThemeFileObservation {
    Missing,
    Present(ThemeFileSignature),
}

#[derive(Default)]
struct ThemeAutoReload {
    next_poll: Option<std::time::Instant>,
    active_id: Option<String>,
    applied: Option<ThemeFileObservation>,
    candidate: Option<(ThemeFileObservation, std::time::Instant)>,
}

impl ThemeAutoReload {
    const POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(200);
    const STABLE_FOR: std::time::Duration = std::time::Duration::from_millis(200);

    fn due(&mut self, now: std::time::Instant) -> bool {
        if self.next_poll.is_some_and(|next| now < next) {
            return false;
        }
        self.next_poll = Some(now + Self::POLL_INTERVAL);
        true
    }

    fn reset(&mut self) {
        self.active_id = None;
        self.applied = None;
        self.candidate = None;
    }

    fn observe(
        &mut self,
        id: &str,
        observation: ThemeFileObservation,
        now: std::time::Instant,
    ) -> bool {
        if self.active_id.as_deref() != Some(id) {
            self.active_id = Some(id.to_string());
            self.applied = Some(observation);
            self.candidate = None;
            return false;
        }
        if self.applied.as_ref() == Some(&observation) {
            self.candidate = None;
            return false;
        }
        if let Some((candidate, since)) = &self.candidate
            && candidate == &observation
        {
            if now.saturating_duration_since(*since) >= Self::STABLE_FOR {
                self.applied = Some(observation);
                self.candidate = None;
                return true;
            }
            return false;
        }
        self.candidate = Some((observation, now));
        false
    }
}

static THEME_AUTO_RELOAD: Mutex<ThemeAutoReload> = Mutex::new(ThemeAutoReload {
    next_poll: None,
    active_id: None,
    applied: None,
    candidate: None,
});

fn observe_theme_file_in(directory: &Path, id: &str) -> Result<ThemeFileObservation, ()> {
    const MAX_THEME_BYTES: u64 = 16 * 1024;
    if theme_source_id(&format!("{id}.ini")).as_deref() != Some(id) {
        return Err(());
    }
    let base = std::fs::canonicalize(&directory).map_err(|_| ())?;
    let path = base.join(format!("{id}.ini"));
    let canonical = match std::fs::canonicalize(&path) {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(ThemeFileObservation::Missing);
        }
        Err(_) => return Err(()),
    };
    if canonical.parent() != Some(base.as_path()) {
        return Err(());
    }
    let before = std::fs::metadata(&canonical).map_err(|_| ())?;
    if !before.is_file() {
        return Err(());
    }
    let mut bytes = Vec::with_capacity(before.len().min(MAX_THEME_BYTES) as usize);
    std::fs::File::open(&canonical)
        .map_err(|_| ())?
        .take(MAX_THEME_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ())?;
    let after = std::fs::metadata(&canonical).map_err(|_| ())?;
    let modified = after.modified().ok();
    if before.len() != after.len()
        || before.modified().ok() != modified
        || bytes.len() as u64 != after.len().min(MAX_THEME_BYTES + 1)
    {
        return Err(());
    }
    let content_hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3)
    });
    Ok(ThemeFileObservation::Present(ThemeFileSignature {
        len: after.len(),
        modified,
        content_hash,
    }))
}

fn observe_theme_files_in(
    directory: &Path,
    id: &str,
    dependencies: &[String],
) -> Result<ThemeFileObservation, ()> {
    let selected = observe_theme_file_in(directory, id)?;
    if selected == ThemeFileObservation::Missing {
        return Ok(ThemeFileObservation::Missing);
    }
    let mut files = vec![(id.to_string(), selected)];
    for dependency in dependencies.iter().take(4) {
        if dependency == id || files.iter().any(|(name, _)| name == dependency) {
            continue;
        }
        files.push((
            dependency.clone(),
            observe_theme_file_in(directory, dependency)?,
        ));
    }
    let mut len = 0u64;
    let mut content_hash = 0xcbf2_9ce4_8422_2325u64;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            content_hash = (content_hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
        }
    };
    for (name, observation) in files {
        feed(name.as_bytes());
        match observation {
            ThemeFileObservation::Missing => feed(&[0]),
            ThemeFileObservation::Present(signature) => {
                feed(&[1]);
                feed(&signature.len.to_le_bytes());
                feed(&signature.content_hash.to_le_bytes());
                if let Some(modified) = signature.modified
                    && let Ok(time) = modified.duration_since(std::time::UNIX_EPOCH)
                {
                    feed(&time.as_nanos().to_le_bytes());
                }
                len = len.saturating_add(signature.len);
            }
        }
    }
    Ok(ThemeFileObservation::Present(ThemeFileSignature {
        len,
        modified: None,
        content_hash,
    }))
}

fn observe_selected_theme_file(
    id: &str,
    dependencies: &[String],
) -> Result<ThemeFileObservation, ()> {
    let directory = crate::log::beside("themes").ok_or(())?;
    observe_theme_files_in(&directory, id, dependencies)
}

fn watch_selected_theme_file() {
    let now = std::time::Instant::now();
    let active = crate::theme::active_id();
    let Some(id) = active.strip_prefix("custom:") else {
        THEME_AUTO_RELOAD.lock().unwrap().reset();
        return;
    };
    if !THEME_AUTO_RELOAD.lock().unwrap().due(now) {
        return;
    }
    let dependencies = LOCAL_THEMES
        .lock()
        .unwrap()
        .iter()
        .find(|theme| theme.source_id == id)
        .map(|theme| theme.dependencies.clone())
        .unwrap_or_default();
    let Ok(observation) = observe_selected_theme_file(id, &dependencies) else {
        return;
    };
    if !THEME_AUTO_RELOAD
        .lock()
        .unwrap()
        .observe(id, observation.clone(), now)
    {
        return;
    }
    if crate::theme::active_id() != active {
        return;
    }
    match observation {
        ThemeFileObservation::Missing => {
            reload_themes();
            load_theme_selection(Some(&active));
            crate::settings::save();
        }
        ThemeFileObservation::Present(_) => {
            let previous = LOCAL_THEMES.lock().unwrap().clone();
            reload_themes();
            let catalog = LOCAL_THEMES.lock().unwrap().clone();
            let updated = catalog.iter().find(|theme| theme.source_id == id).cloned();
            let dependencies_resolved = updated.as_ref().is_some_and(|theme| {
                theme.dependencies.iter().all(|dependency| {
                    catalog
                        .iter()
                        .any(|candidate| candidate.source_id.eq_ignore_ascii_case(dependency))
                })
            });
            if let Some(theme) = updated.filter(|_| dependencies_resolved) {
                crate::theme::select_custom(theme.definition, &theme.source_id);
                log!("theme: automatically reloaded {id}");
            } else {
                *LOCAL_THEMES.lock().unwrap() = previous;
                log!("theme: kept active theme {id}; edited file is not valid yet");
            }
        }
    }
}

#[cfg(test)]
mod theme_auto_reload_tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn signature(content_hash: u64) -> ThemeFileObservation {
        ThemeFileObservation::Present(ThemeFileSignature {
            len: 32,
            modified: None,
            content_hash,
        })
    }

    #[test]
    fn selected_theme_changes_reload_only_after_staying_stable() {
        let start = std::time::Instant::now();
        let mut watcher = ThemeAutoReload::default();
        assert!(!watcher.observe("night", signature(1), start));
        assert!(!watcher.observe("night", signature(2), start));
        assert!(!watcher.observe(
            "night",
            signature(2),
            start + std::time::Duration::from_millis(199)
        ));
        assert!(watcher.observe(
            "night",
            signature(2),
            start + std::time::Duration::from_millis(200)
        ));
        assert!(!watcher.observe(
            "night",
            signature(2),
            start + std::time::Duration::from_millis(400)
        ));
    }

    #[test]
    fn incomplete_write_then_final_save_retries_without_losing_selection() {
        let start = std::time::Instant::now();
        let mut watcher = ThemeAutoReload::default();
        assert!(!watcher.observe("night", signature(1), start));
        assert!(!watcher.observe("night", signature(2), start));
        assert!(watcher.observe(
            "night",
            signature(2),
            start + std::time::Duration::from_millis(200)
        ));
        // The caller may reject the invalid contents while retaining the active palette.
        // A subsequent completed save has a new signature and gets its own stability window.
        assert!(!watcher.observe(
            "night",
            signature(3),
            start + std::time::Duration::from_millis(400)
        ));
        assert!(watcher.observe(
            "night",
            signature(3),
            start + std::time::Duration::from_millis(600)
        ));
    }

    #[test]
    fn missing_selected_theme_is_debounced_and_theme_switch_resets_baseline() {
        let start = std::time::Instant::now();
        let mut watcher = ThemeAutoReload::default();
        assert!(!watcher.observe("night", signature(1), start));
        assert!(!watcher.observe(
            "night",
            ThemeFileObservation::Missing,
            start + std::time::Duration::from_millis(200)
        ));
        assert!(watcher.observe(
            "night",
            ThemeFileObservation::Missing,
            start + std::time::Duration::from_millis(400)
        ));
        assert!(!watcher.observe(
            "day",
            signature(4),
            start + std::time::Duration::from_millis(600)
        ));
    }

    #[test]
    fn file_polling_is_limited_to_five_checks_per_second() {
        let start = std::time::Instant::now();
        let mut watcher = ThemeAutoReload::default();
        assert!(watcher.due(start));
        assert!(!watcher.due(start + std::time::Duration::from_millis(199)));
        assert!(watcher.due(start + std::time::Duration::from_millis(200)));
    }

    fn temp_theme_directory() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "ws-theme-watch-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn selected_file_hash_detects_same_size_edits_and_missing_file() {
        let directory = temp_theme_directory();
        let path = directory.join("night.ini");
        fs::write(&path, "name=Night\naccent=#112233\n").unwrap();
        let first = observe_theme_file_in(&directory, "night").unwrap();
        fs::write(&path, "name=Night\naccent=#445566\n").unwrap();
        let edited = observe_theme_file_in(&directory, "night").unwrap();
        assert_ne!(first, edited);
        fs::remove_file(path).unwrap();
        assert_eq!(
            observe_theme_file_in(&directory, "night").unwrap(),
            ThemeFileObservation::Missing
        );
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn imported_theme_changes_and_missing_dependency_change_observation() {
        let directory = temp_theme_directory();
        fs::write(directory.join("night.ini"), "name=Night\nimport=base\n").unwrap();
        fs::write(directory.join("base.ini"), "name=Base\naccent=#112233\n").unwrap();
        let first = observe_theme_files_in(&directory, "night", &["base".to_string()]).unwrap();
        fs::write(directory.join("base.ini"), "name=Base\naccent=#445566\n").unwrap();
        let edited = observe_theme_files_in(&directory, "night", &["base".to_string()]).unwrap();
        assert_ne!(first, edited);
        fs::remove_file(directory.join("base.ini")).unwrap();
        let missing = observe_theme_files_in(&directory, "night", &["base".to_string()]).unwrap();
        assert_ne!(edited, missing);
        assert!(matches!(missing, ThemeFileObservation::Present(_)));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn file_observation_rejects_traversal_and_bounds_large_reads() {
        let directory = temp_theme_directory();
        assert!(observe_theme_file_in(&directory, "..\\outside").is_err());
        fs::write(directory.join("night.ini"), vec![b'x'; 20 * 1024]).unwrap();
        let observation = observe_theme_file_in(&directory, "night").unwrap();
        assert!(matches!(
            observation,
            ThemeFileObservation::Present(ThemeFileSignature { len: 20_480, .. })
        ));
        fs::remove_dir_all(directory).unwrap();
    }
}

const MAX_THEME_DIRECTORY_ENTRIES: usize = 512;

fn bounded_theme_candidates(paths: impl Iterator<Item = PathBuf>) -> Vec<PathBuf> {
    const MAX_CANDIDATES: usize = 128;
    let mut candidates: Vec<PathBuf> = paths
        .take(MAX_THEME_DIRECTORY_ENTRIES)
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("ini"))
        })
        .take(MAX_CANDIDATES)
        .collect();
    candidates.sort();
    candidates
}

fn resolve_local_themes(raw_sources: &[(String, String, String)]) -> Vec<LocalTheme> {
    let sources: Vec<_> = raw_sources
        .iter()
        .map(
            |(source_id, filename, contents)| crate::theme::ThemeSource {
                source_id,
                filename,
                contents,
            },
        )
        .collect();
    let mut found = Vec::new();
    for (source_id, filename, input) in raw_sources {
        match crate::theme::resolve_ini_with_dependencies(input, source_id, filename, &sources) {
            Ok((definition, mut dependencies)) => {
                dependencies.retain(|dependency| {
                    theme_source_id(&format!("{dependency}.ini")).as_deref()
                        == Some(dependency.as_str())
                });
                for key in &definition.ignored_keys {
                    log!("theme: ignored unsupported key {key} in {filename}");
                }
                found.push(LocalTheme {
                    source_id: source_id.clone(),
                    definition,
                    dependencies,
                });
            }
            Err(error) => log!("theme: ignored {} ({error:?})", filename),
        }
    }
    found
}

fn theme_source_id(file_name: &str) -> Option<String> {
    if file_name.contains('/') || file_name.contains('\\') {
        return None;
    }
    let stem = Path::new(file_name).file_stem()?.to_str()?;
    let id: String = stem
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .take(48)
        .collect();
    (!id.is_empty() && id == stem).then_some(id)
}

pub(crate) fn reload_themes() -> usize {
    const MAX_THEMES: usize = 32;
    const MAX_THEME_BYTES: u64 = 16 * 1024;
    let Some(directory) = crate::log::beside("themes") else {
        *LOCAL_THEMES.lock().unwrap() = Vec::new();
        return 0;
    };
    if let Err(error) = std::fs::create_dir_all(&directory) {
        log!("theme: could not create {}: {error}", directory.display());
        *LOCAL_THEMES.lock().unwrap() = Vec::new();
        return 0;
    }
    let Ok(base) = std::fs::canonicalize(&directory) else {
        *LOCAL_THEMES.lock().unwrap() = Vec::new();
        return 0;
    };
    let paths = bounded_theme_candidates(
        std::fs::read_dir(&base)
            .ok()
            .into_iter()
            .flatten()
            .take(MAX_THEME_DIRECTORY_ENTRIES)
            .filter_map(Result::ok)
            .map(|entry| entry.path()),
    );
    let mut raw_sources: Vec<(String, String, String)> = Vec::new();
    for path in paths.into_iter().take(MAX_THEMES) {
        let Ok(canonical) = std::fs::canonicalize(&path) else {
            continue;
        };
        if canonical.parent() != Some(base.as_path()) {
            log!("theme: ignored path outside the local themes directory");
            continue;
        }
        let Ok(metadata) = std::fs::metadata(&canonical) else {
            continue;
        };
        if !metadata.is_file() || metadata.len() > MAX_THEME_BYTES {
            continue;
        }
        let Some(file_name) = canonical.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Some(source_id) = theme_source_id(file_name) else {
            continue;
        };
        if raw_sources
            .iter()
            .any(|(existing, _, _)| existing.eq_ignore_ascii_case(&source_id))
        {
            continue;
        }
        let Ok(file) = std::fs::File::open(&canonical) else {
            continue;
        };
        let mut bytes = Vec::with_capacity(metadata.len() as usize);
        if file
            .take(MAX_THEME_BYTES + 1)
            .read_to_end(&mut bytes)
            .is_err()
            || bytes.len() as u64 > MAX_THEME_BYTES
        {
            continue;
        }
        let Ok(input) = String::from_utf8(bytes) else {
            continue;
        };
        raw_sources.push((source_id, file_name.to_string(), input));
    }
    let found = resolve_local_themes(&raw_sources);
    let count = found.len();
    *LOCAL_THEMES.lock().unwrap() = found;
    count
}

pub(crate) fn load_theme_selection(saved: Option<&str>) {
    reload_themes();
    let Some(saved) = saved else {
        crate::theme::select_builtin(0);
        return;
    };
    if let Some(index) = saved
        .strip_prefix("builtin:")
        .and_then(|index| index.parse::<usize>().ok())
        .filter(|&index| index < crate::theme::built_in_count())
    {
        crate::theme::select_builtin(index);
        return;
    }
    let candidate = saved.strip_prefix("custom:").unwrap_or("");
    if let Some(theme) = LOCAL_THEMES
        .lock()
        .unwrap()
        .iter()
        .find(|theme| theme.source_id == candidate)
        .cloned()
    {
        crate::theme::select_custom(theme.definition, &theme.source_id);
    } else {
        crate::theme::select_builtin(0);
    }
}

fn theme_label() -> String {
    let active = crate::theme::active_id();
    if let Some(index) = active
        .strip_prefix("builtin:")
        .and_then(|index| index.parse::<usize>().ok())
    {
        return tr(crate::theme::built_in_name(index)).to_string();
    }
    let id = active.strip_prefix("custom:").unwrap_or("");
    LOCAL_THEMES
        .lock()
        .unwrap()
        .iter()
        .find(|theme| theme.source_id == id)
        .map_or_else(
            || tr("Vice Violet").to_string(),
            |theme| theme.definition.name.clone(),
        )
}

fn theme_index_and_count() -> (usize, usize) {
    let themes = LOCAL_THEMES.lock().unwrap();
    let builtin_count = crate::theme::built_in_count();
    let active = crate::theme::active_id();
    let current = active
        .strip_prefix("builtin:")
        .and_then(|index| index.parse::<usize>().ok())
        .filter(|&index| index < builtin_count)
        .or_else(|| {
            active
                .strip_prefix("custom:")
                .and_then(|id| themes.iter().position(|theme| theme.source_id == id))
                .map(|index| builtin_count + index)
        })
        .unwrap_or(0);
    (current, builtin_count + themes.len())
}

fn theme_rgb(color: u32) -> u32 {
    color >> 8
}

fn theme_gdi_color(color: u32) -> u32 {
    let rgb = theme_rgb(color);
    ((rgb & 0xff) << 16) | (rgb & 0xff00) | ((rgb >> 16) & 0xff)
}

fn theme_primary_colors(palette: crate::theme::ThemePalette) -> (u32, u32, u32, u32, u32, u32) {
    (
        theme_rgb(palette.accent),
        theme_rgb(palette.accent2),
        theme_rgb(palette.banner_top),
        theme_rgb(palette.banner_bottom),
        theme_rgb(palette.panel),
        theme_rgb(palette.text),
    )
}

fn cycle_theme(forward: bool) -> String {
    let themes = LOCAL_THEMES.lock().unwrap().clone();
    let builtin_count = crate::theme::built_in_count();
    let total = builtin_count + themes.len();
    if total == 0 {
        crate::theme::reset();
        return theme_label();
    }
    let active = crate::theme::active_id();
    let current = active
        .strip_prefix("builtin:")
        .and_then(|index| index.parse::<usize>().ok())
        .filter(|&index| index < builtin_count)
        .or_else(|| {
            active
                .strip_prefix("custom:")
                .and_then(|id| themes.iter().position(|theme| theme.source_id == id))
                .map(|index| builtin_count + index)
        })
        .unwrap_or(0);
    let next = if forward {
        (current + 1) % total
    } else {
        (current + total - 1) % total
    };
    if next < builtin_count {
        crate::theme::select_builtin(next);
    } else if let Some(theme) = themes.get(next - builtin_count) {
        crate::theme::select_custom(theme.definition.clone(), &theme.source_id);
    }
    crate::settings::save();
    theme_label()
}

pub(crate) fn clean_recording() -> bool {
    CLEAN_RECORDING.load(Ordering::Relaxed)
}

fn toggle_clean_recording() -> bool {
    CLEAN_RECORDING.fetch_xor(true, Ordering::Relaxed) ^ true
}

fn clean_recording_hotkey_rising_edge(down: bool, was_down: bool) -> bool {
    down && !was_down
}
#[cfg(feature = "experiments")]
const SUPER_JUMP_EXPLOSIVE_ACTION: usize = 508;
#[cfg(feature = "experiments")]
const MOVEMENT_ACTIONS: &[usize] = &[
    TOGGLE + 32,
    258,
    259,
    SUPER_JUMP_ACTION,
    SUPER_JUMP_HEIGHT_ACTION,
    SUPER_JUMP_FORWARD_ACTION,
    SUPER_JUMP_EXPLOSIVE_ACTION,
    TOGGLE + 38,
    TOGGLE + 1,
    SUB + 26,
    TOGGLE + 23,
    TOGGLE + 39,
    43,
];
#[cfg(not(feature = "experiments"))]
const MOVEMENT_ACTIONS: &[usize] = &[
    TOGGLE + 32,
    258,
    259,
    SUPER_JUMP_ACTION,
    SUPER_JUMP_HEIGHT_ACTION,
    SUPER_JUMP_FORWARD_ACTION,
    TOGGLE + 38,
    TOGGLE + 1,
    SUB + 26,
    TOGGLE + 23,
    TOGGLE + 39,
    43,
];
#[cfg(not(feature = "experiments"))]
const SUPER_JUMP_ACTIONS: &[usize] = &[
    SUPER_JUMP_ACTION,
    SUPER_JUMP_HEIGHT_ACTION,
    SUPER_JUMP_FORWARD_ACTION,
];
#[cfg(feature = "experiments")]
const SUPER_JUMP_ACTIONS: &[usize] = &[
    SUPER_JUMP_ACTION,
    SUPER_JUMP_HEIGHT_ACTION,
    SUPER_JUMP_FORWARD_ACTION,
    SUPER_JUMP_EXPLOSIVE_ACTION,
];
const SECONDARY_PAINT_RED_ACTION: usize = 460;
const PRIMARY_PAINT_PRESET_ACTION: usize = 463;
const APPLY_PAINT_ACTION: usize = 464;
const SECONDARY_PAINT_FROM_PRIMARY_ACTION: usize = 465;
const RESTORE_ORIGINAL_PAINT_ACTION: usize = 466;
const LIVE_PAINT_ACTION: usize = 467;
static PARTS_SCAN_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

const SYNONYMS: [(&str, &[&str]); 29] = [
    ("defaults", &["reset"]),
    ("criminal", &["jason:", "lucia:"]),
    ("profile", &["jason:", "lucia:"]),
    ("police", &["wanted", "suspect"]),
    ("cop", &["wanted", "suspect", "police"]),
    ("cops", &["wanted", "suspect", "police"]),
    ("stars", &["wanted", "suspect"]),
    ("car", &["vehicle"]),
    ("cars", &["vehicle"]),
    ("tp", &["teleport", "waypoint", "objective"]),
    (
        "teleport",
        &["waypoint", "objective", "forward", "position"],
    ),
    ("money", &["cash", "bank"]),
    ("health", &["heal", "god"]),
    ("invincible", &["god", "proof"]),
    ("noclip", &["fly"]),
    ("jiggle", &["physics"]),
    ("upgrades", &["tuning", "max out"]),
    ("tune", &["tuning", "max out"]),
    ("skin", &["outfit", "person"]),
    ("color", &["colour", "vignette"]),
    ("colour", &["vignette"]),
    ("editor", &["character editor", "body", "face"]),
    ("face", &["face sculpt", "head", "eyes", "jaw"]),
    ("sculpt", &["face sculpt"]),
    ("height", &["body size"]),
    ("preset", &["character presets", "save", "load"]),
    ("autodrive", &["autopilot"]),
    ("getaway", &["autopilot", "evade police"]),
    ("evade", &["autopilot", "evade police"]),
];

fn rank(
    label: &str,
    section: &str,
    description_en: &str,
    description_local: &str,
    query: &str,
) -> Option<u8> {
    let hit = |hay: &str, w: &str| {
        hay.contains(w)
            || SYNONYMS
                .iter()
                .any(|(k, alts)| *k == w && alts.iter().any(|a| hay.contains(a)))
    };
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        None
    } else if words.iter().all(|w| hit(label, w)) {
        Some(0)
    } else if words.iter().all(|w| hit(label, w) || hit(section, w)) {
        Some(1)
    } else if words.iter().all(|w| {
        hit(label, w)
            || hit(section, w)
            || (w.chars().count() >= 3 && (hit(description_en, w) || hit(description_local, w)))
    }) {
        Some(2)
    } else {
        None
    }
}

fn search_hits<'a>(
    index: impl Iterator<Item = (&'a str, &'a str, &'static str, &'static str)>,
    query: &str,
) -> Vec<usize> {
    search_hits_indexed(
        index
            .enumerate()
            .map(|(i, (label, section, description_en, description_local))| {
                (i, label, section, description_en, description_local)
            }),
        query,
    )
}

fn search_hits_indexed<'a>(
    index: impl Iterator<Item = (usize, &'a str, &'a str, &'static str, &'static str)>,
    query: &str,
) -> Vec<usize> {
    let q = query.to_lowercase();
    let mut descriptions = std::collections::HashMap::new();
    let mut v = Vec::new();
    for (i, label, section, description_en, description_local) in index {
        let descriptions = descriptions
            .entry((description_en, description_local))
            .or_insert_with(|| {
                (
                    description_en.to_lowercase(),
                    description_local.to_lowercase(),
                )
            });
        if let Some(r) = rank(label, section, &descriptions.0, &descriptions.1, &q) {
            v.push((r, i));
        }
    }
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

fn dynamic_search_row(row: &Row) -> bool {
    matches!(row, Row::Catalog(..) | Row::CatalogGroup(..) | Row::Slot(_))
}

fn search_hits_for_scope(index: &[Found], query: &str, scope: SearchScope) -> Vec<usize> {
    let query_is_short = query.chars().count() < 2;
    search_hits_indexed(
        index
            .iter()
            .enumerate()
            .filter(|(_, found)| {
                scope.includes(&found.row)
                    && !(scope == SearchScope::Everything
                        && query_is_short
                        && dynamic_search_row(&found.row))
            })
            .map(|(i, found)| {
                (
                    i,
                    found.hay.as_str(),
                    found.sec.as_str(),
                    found.desc_en,
                    found.desc_local,
                )
            }),
        query,
    )
}

struct Found {
    section: Option<usize>,
    row: Row,
    hay: String,
    desc_en: &'static str,
    desc_local: &'static str,
    sec: String,
}

#[derive(Clone)]
enum SearchPurpose {
    All,
    AddFavorite,
    Rename(Favorite),
    RenameVehicleBuild(usize),
}

struct Search {
    text: String,
    cursor: usize,
    hits: Vec<usize>,
    recent: Vec<String>,
    sel: usize,
    purpose: SearchPurpose,
    scope: SearchScope,
    typing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SearchScope {
    Everything,
    MenuOptions,
    Catalog(Kind),
    SavedPositions,
}

const SEARCH_SCOPES: [SearchScope; 8] = [
    SearchScope::Everything,
    SearchScope::MenuOptions,
    SearchScope::Catalog(Kind::Prop),
    SearchScope::Catalog(Kind::Building),
    SearchScope::Catalog(Kind::Vehicle),
    SearchScope::Catalog(Kind::Person),
    SearchScope::Catalog(Kind::Anim),
    SearchScope::SavedPositions,
];
static SEARCH_SCOPE: Mutex<SearchScope> = Mutex::new(SearchScope::Everything);

impl SearchScope {
    fn label(self) -> &'static str {
        match self {
            Self::Everything => "Everything",
            Self::MenuOptions => "Menu Options",
            Self::Catalog(Kind::Prop) => "Props",
            Self::Catalog(Kind::Building) => "Buildings",
            Self::Catalog(Kind::Vehicle) => "Vehicles",
            Self::Catalog(Kind::Person) => "People",
            Self::Catalog(Kind::Anim) => "Animations",
            Self::SavedPositions => "Saved positions",
        }
    }

    fn next(self) -> Self {
        let index = SEARCH_SCOPES
            .iter()
            .position(|scope| *scope == self)
            .unwrap_or(0);
        SEARCH_SCOPES[(index + 1) % SEARCH_SCOPES.len()]
    }

    fn includes(self, row: &Row) -> bool {
        match self {
            Self::Everything => true,
            Self::MenuOptions => {
                !matches!(row, Row::Catalog(..) | Row::CatalogGroup(..) | Row::Slot(_))
            }
            Self::Catalog(kind) => {
                matches!(row, Row::Catalog(found, _) | Row::CatalogGroup(found, _) if *found == kind)
            }
            Self::SavedPositions => matches!(row, Row::Slot(_)),
        }
    }
}

fn section_name(s: Option<usize>) -> &'static str {
    s.map_or(tr("Main menu"), |k| tr(SECTIONS[k].0))
}

fn catalog_section(kind: Kind) -> Option<usize> {
    action_section(match kind {
        Kind::Prop => 0,
        Kind::Building => 1,
        Kind::Vehicle => 2,
        Kind::Person => 45,
        Kind::Anim => 430,
    })
}

fn catalog_help_en(kind: Kind) -> &'static str {
    match kind {
        Kind::Prop => "Runtime prop catalog entry. Select to spawn this object.",
        Kind::Building => "Runtime building catalog entry. Select to spawn this building.",
        Kind::Vehicle => "Runtime vehicle catalog entry. Select to spawn this vehicle.",
        Kind::Person => {
            "Runtime character catalog entry. Select to choose this person for the spawner."
        }
        Kind::Anim => "Scenario animation catalog entry. Select to play it on the selected target.",
    }
}

fn build_index(m: &Menu) -> Vec<Found> {
    let mk = |section: Option<usize>, row: Row| {
        let words = || {
            (
                row_view(row_label(m, &row)).0.to_lowercase(),
                section_name(section).to_lowercase(),
            )
        };
        let (mut hay, mut sec) = words();
        match &row {
            Row::Catalog(kind, hash) => {
                if let Some(entry) = m.cats[*kind as usize]
                    .iter()
                    .find(|entry| entry.hash == *hash)
                {
                    hay.push(' ');
                    hay.push_str(&entry.path.join(" ").to_lowercase());
                }
            }
            Row::CatalogGroup(_, path) => {
                hay.push(' ');
                hay.push_str(&path.join(" ").to_lowercase());
            }
            _ => {}
        }
        let (desc_en, desc_local) = match &row {
            Row::Catalog(kind, _) | Row::CatalogGroup(kind, _) => {
                let english = catalog_help_en(*kind);
                (english, tr(english))
            }
            _ => (help_en(m, &row), help(m, &row)),
        };
        if crate::lang::active() {
            let (h, s) = crate::lang::english(words);
            hay = format!("{hay} {h}");
            sec = format!("{sec} {s}");
        }
        Found {
            section,
            row,
            hay,
            desc_en,
            desc_local,
            sec,
        }
    };
    let mut v: Vec<Found> = (0..TOP).map(|k| mk(None, Row::Section(k))).collect();
    let in_sub = |i: usize| SECTIONS[TOP..].iter().any(|x| x.2.contains(&i));
    let mut seen = std::collections::HashSet::new();
    for (k, (_, _, rows)) in SECTIONS.iter().enumerate() {
        v.extend(
            rows.iter()
                .filter(|&&i| (k >= TOP || !in_sub(i)) && seen.insert(i))
                .map(|&i| mk(Some(k), item_row(i))),
        );
    }
    for kind in [
        Kind::Prop,
        Kind::Building,
        Kind::Vehicle,
        Kind::Person,
        Kind::Anim,
    ] {
        if let Some(section) = catalog_section(kind) {
            let mut seen_groups = std::collections::HashSet::new();
            for entry in &m.cats[kind as usize] {
                for depth in 1..entry.path.len() {
                    let path = entry.path[..depth].to_vec();
                    if seen_groups.insert(path.clone()) {
                        v.push(mk(Some(section), Row::CatalogGroup(kind, path)));
                    }
                }
            }
            v.extend(
                m.cats[kind as usize]
                    .iter()
                    .map(|entry| mk(Some(section), Row::Catalog(kind, entry.hash))),
            );
        }
    }
    if let Some(section) = action_section(7) {
        v.extend(
            (0..crate::positions::COUNT)
                .filter(|&slot| crate::positions::is_saved(slot))
                .map(|slot| mk(Some(section), Row::Slot(slot))),
        );
    }
    v
}

fn ensure_search_index(m: &mut Menu) {
    let now = std::time::Instant::now();
    let indexed_at = *SEARCH_INDEXED_AT.lock().unwrap();
    if m.index.is_empty() || search_index_stale(indexed_at, now) {
        m.index = build_index(m);
        *SEARCH_INDEXED_AT.lock().unwrap() = Some(now);
    }
}

fn jump(sel: usize, n: usize, d: i32) -> usize {
    (sel as i64 + d as i64).clamp(0, n.saturating_sub(1) as i64) as usize
}

const TOGGLE: usize = 100;
const BULLETPROOF_TYRES_ACTION: usize = TOGGLE + crate::toggles::BULLETPROOF_TYRES;

pub(crate) const SUB: usize = 900;
const TOP: usize = 12;
const PROGRESS_ROWS: [usize; 11] = [200, 201, 202, 203, 204, 206, 207, 208, 205, 209, 210];
/// Prone on / off, weapons while prone, the controller button, the dive test. Not toggles: prone is never restored
/// from the settings.
#[cfg(feature = "experiments")]
const PRONE_ROWS: [usize; 7] = [220, 221, 222, 230, 231, 232, 223];
#[cfg(not(feature = "experiments"))]
const PRONE_ROWS: [usize; 6] = [220, 221, 222, 230, 231, 232];
/// The scene test's rows. In the prone section until they have a place of their own, and not among the prone rows:
/// the lines of a test are not translated. Absent from the public build.
#[cfg(feature = "experiments")]
const SCENE_ROWS: [usize; 4] = [224, 225, 226, 227];
#[cfg(not(feature = "experiments"))]
const SCENE_ROWS: [usize; 0] = [];
#[cfg(feature = "experiments")]
const PRONE_SECTION: [usize; 11] = [220, 221, 222, 230, 231, 232, 223, 224, 225, 226, 227];
#[cfg(not(feature = "experiments"))]
const PRONE_SECTION: [usize; 6] = [220, 221, 222, 230, 231, 232];
/// Pop-up messages on / off, in the Menu section. Past every possible toggle row, like the prone rows.
const POPUPS_ROW: usize = 228;

#[cfg(feature = "skills")]
const CHARACTER_ABOUT: &str =
    "Switch character, play as someone else, your clothes, body, skills and gym";
#[cfg(not(feature = "skills"))]
const CHARACTER_ABOUT: &str = "Switch character, play as someone else, your clothes, body";
#[cfg(feature = "skills")]
const CHARACTER_ROWS: &[usize] = &[76, 77, SUB + 18, SUB + 19, SUB + 20, SUB + 27, SUB + 25];
#[cfg(not(feature = "skills"))]
const CHARACTER_ROWS: &[usize] = &[76, 77, SUB + 18, SUB + 19, SUB + 20, SUB + 27];
#[cfg(feature = "skills")]
const SKILLS_TITLE: &str = "Skills & gym";
#[cfg(not(feature = "skills"))]
const SKILLS_TITLE: &str = "";
#[cfg(feature = "skills")]
const SKILLS_ABOUT: &str =
    "Skill ranks and gym levels of Jason or Lucia (changes the save; backed up first)";
#[cfg(not(feature = "skills"))]
const SKILLS_ABOUT: &str = "";
#[cfg(feature = "skills")]
const SKILLS_ROWS: &[usize] = &PROGRESS_ROWS;
#[cfg(not(feature = "skills"))]
const SKILLS_ROWS: &[usize] = &[];

pub(crate) const SECTIONS: [(&str, &str, &[usize]); 66] = [
    (
        "Player",
        "Invincibility, damage proofs, stamina, focus, healing, and player controls",
        &[
            26,
            SUB + 12,
            28,
            29,
            51,
            TOGGLE + crate::toggles::NO_VEHICLE_EJECTION,
            TOGGLE + 3,
            TOGGLE + 48,
            TOGGLE + 45,
            TOGGLE + 16,
            SUB + 42,
            SUB + 43,
        ],
    ),
    (
        "Weapons",
        "Give all weapons, infinite ammo, no reload, bullets, weapons anywhere",
        &[49, 27, TOGGLE, SUB + 13, TOGGLE + 24, 283, 284],
    ),
    (
        "Vehicles",
        "My vehicles, tuning, looks, controls; spawn, bring, lock, remove",
        &[SUB + 51, SUB + 14, SUB + 15, SUB + 16, SUB + 17],
    ),
    ("Character & body", CHARACTER_ABOUT, CHARACTER_ROWS),
    (
        "People",
        "Spawn people and enemies, copy someone, saved people, animations, bodyguards, nearby",
        &[SUB + 40, 88, 89, SUB + 37, 54],
    ),
    (
        "World",
        "Map and ESP, weather and time, traffic and people, riot, and world spawns",
        &[
            SUB + 44,
            SUB + 45,
            SUB + 21,
            SUB + 22,
            TOGGLE + 40,
            TOGGLE + 41,
        ],
    ),
    (
        "Police",
        "Wanted level, heat, suspect stars",
        &[
            23,
            CLEAR_HEAT_ACTION,
            CLEAR_IDENTIFICATION_ACTION,
            CLOTHING_ICON_ACTION,
            APPEARANCE_ICON_ACTION,
            VEHICLE_ICON_ACTION,
            24,
            87,
            25,
            TOGGLE + 9,
            TOGGLE + 17,
            52,
            TOGGLE + 26,
            256,
            257,
        ],
    ),
    (
        "Teleport",
        "Waypoint, mission objective, nuke, forward, up, 10 saved positions",
        &[
            9,
            crate::hotkey::WAYPOINT_ACTION,
            crate::hotkey::WAYPOINT_PAD_ACTION,
            53,
            7,
            8,
            SUB + 39,
            5,
            6,
            261,
            crate::hotkey::UNDO_TELEPORT_ACTION,
            crate::hotkey::UNDO_TELEPORT_PAD_ACTION,
            74,
        ],
    ),
    (
        "Money & Jason & Lucia",
        "Money; relationship status; Jason's and Lucia's criminal profile",
        &[SUB + 23, 50, 65, 79],
    ),
    (
        "Story",
        "Skip checkpoint, auto-skip on fail, skip cutscenes",
        &[62, TOGGLE + 28, TOGGLE + 27],
    ),
    (
        "Camera & GUI",
        "First person, free camera, hide HUD, see-through me, no black bars, vignette off or a colour",
        &[
            TOGGLE + 29,
            TOGGLE + 35,
            FREECAM_FOV_ACTION,
            CLEAN_RECORDING_ACTION,
            HOLIDAY_SNOW_ACTION,
            TOGGLE + 36,
            TOGGLE + 33,
            TOGGLE + 42,
            TOGGLE + 43,
        ],
    ),
    (
        "Menu",
        "Menu position, language, favorites, keys, reset everything, unload worldsmith",
        &[
            42,
            240,
            POPUPS_ROW,
            98,
            SUB + 50,
            SUB + 24,
            SUB + ROW_BINDINGS_SECTION,
            SUB + APPEARANCE_SECTION,
            80,
            91,
            229,
        ],
    ),
    (
        "Damage proofs",
        "Bullets, fire, blasts, staggers, falls",
        &[
            TOGGLE + 19,
            TOGGLE + 20,
            TOGGLE + 4,
            TOGGLE + 18,
            TOGGLE + 2,
        ],
    ),
    (
        "Bullets",
        "Fire bullets, explosive bullets",
        &[TOGGLE + 37, TOGGLE + 10],
    ),
    (
        "My vehicles",
        "Your own cars: bring, claim, call, copy, remove, tracker, autopilot",
        &[
            71,
            22,
            34,
            20,
            21,
            32,
            SUB + 41,
            SUB + VEHICLE_BUILDS_SECTION,
        ],
    ),
    (
        "Vehicle tuning",
        "Repair, flip, max out, boost, refuel, fuel, invincible, auto-repair, nitrous",
        &[
            30,
            36,
            33,
            FULL_UPGRADE_RUNTIME_ACTION,
            37,
            38,
            TOGGLE + 21,
            TOGGLE + 11,
            TOGGLE + 12,
            TOGGLE + 7,
            SUB + 52,
            ENGINE_POWER_ACTION,
            TOP_SPEED_BOOST_ACTION,
            BRAKE_POWER_ACTION,
            GRIP_ACTION,
            VEHICLE_JUMP_ACTION,
            VEHICLE_JUMP_HEIGHT_ACTION,
            VEHICLE_JUMP_KEY_ACTION,
            crate::hotkey::VEHICLE_JUMP_PAD_ACTION,
            NITROUS_PART_ACTION,
        ],
    ),
    (
        "Vehicle looks",
        "Clean or filthy, random looks, paint, finish, unique looks, variants, dirt colour, live RGB paint",
        &[TOGGLE + 13, 39, 19, 14, 15, 18, 16, 17, 12, SUB + 53],
    ),
    (
        "Controls",
        "Engine, lights, doors, hazard lights, police siren, speedometer, dash, side jump, no key",
        &[67, 68, 69, 70, 434, TOGGLE + 31, 260, 435, 436, 281, 282],
    ),
    (
        "Playable characters",
        "Play as Vicki, Mandy, or back to yourself",
        &[81, 82, 78],
    ),
    (
        "Clothes",
        "Take off / put back; outfit next, remove piece, put piece back",
        &[60, 90, 57, 58, 59],
    ),
    (
        "Body",
        "Chest and butt jiggle, muscle, weight, body type, apply",
        &[83, 84, 95, 94, 96, 97],
    ),
    (
        "Traffic",
        "Remove people, remove traffic, aggressive, kill near, clear area",
        &[TOGGLE + 5, TOGGLE + 6, TOGGLE + 34, 73, 75],
    ),
    ("Spawn", "Props and buildings", &[0, 1]),
    (
        "Money",
        "Cash, bank, wallet & bank status, no wallet limit, empty the bank",
        &[85, 13, TOGGLE + 30, 35, 86],
    ),
    ("Keys", "Rebind the menu keys", &[92, 93, 99]),
    (SKILLS_TITLE, SKILLS_ABOUT, SKILLS_ROWS),
    (
        "Prone",
        "Lie down and crawl, weapons while prone, the controller button, the way down",
        &PRONE_SECTION,
    ),
    (
        "Character editor",
        "Body size, arm length, body and face sliders, compare, and editor tools",
        &[
            300,
            346,
            301,
            302,
            303,
            SUB + 28,
            SUB + 29,
            SUB + 30,
            SUB + 31,
            SUB + 32,
            SUB + 33,
            SUB + 34,
            SUB + 35,
            SUB + 36,
            SUB + 46,
        ],
    ),
    (
        "Body: Chest",
        "Chest and breast shape sliders",
        &[310, 311, 312, 313, 314, 315, 316, 317],
    ),
    (
        "Body: Belly & waist",
        "Belly and waist shape sliders",
        &[318, 319, 320, 321, 322],
    ),
    (
        "Body: Hips & butt",
        "Hips and butt shape sliders",
        &[323, 324, 325, 326, 327, 328, 329],
    ),
    (
        "Body: Legs",
        "Thighs and calves shape sliders",
        &[330, 331, 332, 333],
    ),
    (
        "Body: Arms & shoulders",
        "Shoulders, biceps, triceps and forearms sliders",
        &[334, 335, 336, 337, 338, 339, 340, 341],
    ),
    ("Body: Back", "Back fat and muscle sliders", &[342, 343]),
    (
        "Body: Neck & head",
        "Neck fat and muscle sliders",
        &[344, 345],
    ),
    (
        "Face sculpt",
        "Head and jaw, cheeks and eyes, ears and neck",
        &[SUB + 47, SUB + 48, SUB + 49],
    ),
    (
        "Character presets",
        "Save or load up to 5 character editor presets",
        &[400, 410, 401, 411, 402, 412, 403, 413, 404, 414],
    ),
    (
        "Animations",
        "Scenario animations: dance, sit, lean, smoke, phone, workout; played on you or the nearest person",
        &[430, 431, 432, 433, 241, 242, 243, 244],
    ),
    (
        "Player status",
        "Health, armour, move rate and accuracy of your character",
        &[252, 253, 254, 255],
    ),
    (
        "Coordinates",
        "Read where you stand, set X, Y and Z, then go there",
        &[262, 263, 264, 265],
    ),
    (
        "Ped spawner",
        "Select a ped, then spawn it as a person, enemy or bodyguard; manage squad options",
        &[64, 45, 46, 44, 63, 47, 66, 285, 48, 61],
    ),
    (
        "Autodrive",
        "Choose a destination, style, speed and driver, then start or stop autodrive",
        &[
            420,
            421,
            422,
            423,
            72,
            crate::hotkey::AUTODRIVE_WAYPOINT_ACTION,
            crate::hotkey::AUTODRIVE_WAYPOINT_PAD_ACTION,
        ],
    ),
    (
        "Movement",
        "Run, jump, fly, resist movement effects, and recover controls",
        MOVEMENT_ACTIONS,
    ),
    (
        "Player effects",
        "Heal, restore vitals, armor, and player status",
        &[SUB + 38],
    ),
    (
        "Map & ESP",
        "Reveal the map, inspect nearby entities, and adjust ESP",
        &[55, 56, 266],
    ),
    (
        "Weather & time",
        "Set weather, time, rain, wind, and game speed",
        &[
            41,
            KEEP_WEATHER_ACTION,
            SUB + 55,
            31,
            267,
            268,
            269,
            270,
            TOGGLE + 47,
            TOGGLE + 22,
            TOGGLE + 15,
            TOGGLE + 14,
            SUB + WEATHER_FIX_SECTION,
        ],
    ),
    (
        "Editor tools",
        "Compare, copy and manage character-editor values",
        &[304, 305, 306, 307, 308, 309],
    ),
    (
        "Head, jaw & chin",
        "Shape the head, jaw, and chin",
        &[360, 361, 362, 363, 364, 365, 366, 367, 368, 369],
    ),
    (
        "Cheeks & eyes",
        "Shape cheeks and eyes",
        &[370, 371, 372, 373, 374, 375, 376, 377, 378, 379],
    ),
    (
        "Ears & neck",
        "Shape ears and neck",
        &[380, 381, 382, 383, 384, 385, 386, 387, 388, 389],
    ),
    (
        "Favorites",
        "Pinned menu, catalog, vehicle and position entries",
        &[],
    ),
    (
        "Vehicle spawn preferences",
        "Vehicle spawn, storage and removal actions",
        &[2, 10, 3, 40, 4, 11],
    ),
    (
        "Current vehicle parts",
        "Inspect and manage the current vehicle's installed parts",
        &[
            REFRESH_VEHICLE_PARTS_ACTION,
            BROWSE_VEHICLE_PARTS_ACTION,
            BACK_TO_INSTALLED_PARTS_ACTION,
            BACK_TO_PART_SLOTS_ACTION,
            BROWSE_ALL_GAME_PARTS_ACTION,
            BACK_TO_KIT_PARTS_ACTION,
            FIX_VEHICLE_TYRES_ACTION,
        ],
    ),
    (
        "Vehicle paint",
        "Primary and secondary RGB paint, presets and restore",
        &[
            437,
            438,
            439,
            460,
            461,
            462,
            PRIMARY_PAINT_PRESET_ACTION,
            LIVE_PAINT_ACTION,
            APPLY_PAINT_ACTION,
            SECONDARY_PAINT_FROM_PRIMARY_ACTION,
            RESTORE_ORIGINAL_PAINT_ACTION,
        ],
    ),
    (
        "Key Bindings",
        "Bind keyboard keys to menu actions and invoke them while the menu is closed",
        &[ADD_ROW_BINDING_ACTION, CLEAR_ROW_BINDINGS_ACTION],
    ),
    (
        "Weather Types",
        "Browse every weather type the game exposes",
        &[
            SUB + 56,
            SUB + 57,
            SUB + 58,
            SUB + 59,
            SUB + 60,
            SUB + 61,
            SUB + 62,
        ],
    ),
    ("Main List", "Current generation weather types", &[]),
    ("Classic", "Classic weather types retained by the game", &[]),
    ("Winter", "Winter season weather types", &[]),
    ("Spring", "Spring season weather types", &[]),
    ("Summer", "Summer season weather types", &[]),
    ("Autumn", "Autumn season weather types", &[]),
    ("Mission", "Mission-specific weather types", &[]),
    (
        "Fix Game Weather",
        "Repair stuck weather and follow or choose a season",
        &[
            WEATHER_FIX_ACTION,
            WEATHER_SEASON_ACTION,
            WEATHER_LET_GO_ACTION,
            WEATHER_TIMED_ACTION,
            WEATHER_LET_GO_NOW_ACTION,
            WEATHER_STATUS_ACTION,
            WEATHER_SEASON_NOW_ACTION,
            WEATHER_STORY_SEASON_ACTION,
            WEATHER_LOCK_ACTION,
            WEATHER_SESSION_ACTION,
        ],
    ),
    (
        "Appearance",
        "Themes, menu font and background opacity",
        &[
            THEME_CYCLE_ACTION,
            PANEL_OPACITY_ACTION,
            MENU_FONT_ACTION,
            THEME_RELOAD_ACTION,
        ],
    ),
    (
        "Saved vehicle builds",
        "Capture and apply known runtime-listed vehicle slot setups",
        &[SAVE_VEHICLE_BUILD_ACTION, EXPAND_VEHICLE_BUILDS_ACTION],
    ),
];
fn parent(k: usize) -> Option<usize> {
    SECTIONS.iter().position(|x| x.2.contains(&(SUB + k)))
}

fn chain(k: usize) -> Vec<usize> {
    let mut v = vec![k];
    while let Some(p) = parent(v[0]) {
        v.insert(0, p);
    }
    v
}

fn item_row(i: usize) -> Row {
    if i >= SUB {
        Row::Section(i - SUB)
    } else {
        Row::Action(i)
    }
}

const VAR_GROUPS: [&str; 4] = [
    "Designed looks",
    "Logos & decals",
    "Paint liveries",
    "Props & extras",
];

fn var_group(v: &(String, u32, bool)) -> &'static str {
    if v.2 {
        VAR_GROUPS[0]
    } else if v.0.starts_with("decal: ") {
        VAR_GROUPS[1]
    } else if v.0.starts_with("paint: ") {
        VAR_GROUPS[2]
    } else {
        VAR_GROUPS[3]
    }
}

const ROOT: [&str; 100] = [
    "Props",
    "Buildings",
    "Spawn a vehicle",
    "Bring nearest vehicle",
    "Remove last spawn",
    "50 m forward",
    "20 m up",
    "Saved positions",
    "Go to last saved position",
    "To map waypoint",
    "Get in last spawned vehicle",
    "Remove spawned vehicles",
    "Dirt colour",
    "Give cash (fill wallet)",
    "Paint (next colour)",
    "Paint finish (next)",
    "Respawn as next variant",
    "Respawn with next upgrade",
    "Unique look (next)",
    "Randomize looks",
    "Copy an owned car to a free garage",
    "Remove an owned car",
    "Make this vehicle mine",
    "Clear wanted level and heat",
    "Wanted level +1",
    "Never wanted",
    "Invincible (god mode)",
    "Infinite ammo",
    "Infinite stamina",
    "Heal",
    "Fix vehicle",
    "Time of day",
    "Remove tracker",
    "Max out upgrades",
    "Call a vehicle from a garage",
    "Fill the bank",
    "Flip upright",
    "Boost forward",
    "Refuel",
    "Make vehicle filthy",
    "Lock",
    "Weather",
    "Menu position",
    "Fly speed",
    "Spawn person",
    "Person",
    "Count",
    "Spawn bodyguards",
    "Dismiss bodyguards",
    "Give weapons",
    "Relationship status",
    "Armor",
    "Suspect stars",
    "To mission objective",
    "Nearby people",
    "ESP",
    "ESP range",
    "Outfit: next",
    "Clothes: remove next piece",
    "Clothes: put back",
    "Take off all clothes",
    "Bodyguards: no clothes",
    "Skip checkpoint",
    "Spawn enemies",
    "Quick pick",
    "Jason",
    "Guards",
    "Engine on / off",
    "Lights",
    "Doors open / shut",
    "Hazard lights",
    "Bring my vehicle to me",
    "Autopilot to waypoint",
    "Kill everyone near",
    "Nuke the waypoint",
    "Clear area",
    "Switch Jason / Lucia",
    "Play as nearest person",
    "Back to yourself",
    "Lucia",
    "Reset everything",
    "Play as Vicki",
    "Play as Mandy",
    "Chest physics",
    "Butt physics",
    "Wallet & bank",
    "Empty the bank",
    "Max wanted level",
    "Spawn a copy of the nearest person",
    "Saved people",
    "Put your clothes back on",
    "Unload worldsmith",
    "Open the menu",
    "Act on a prompt",
    "Weight",
    "Muscle",
    "Body type",
    "Apply body shape",
    "Language",
    "First person on controller",
];

const QUICK_PICKS: [(&str, u64); 11] = [
    ("Mandy", 0x9546_0bfd_b390_7738),
    ("Vicki", 0x6307_3d1e_e4a0_783a),
    ("Cal", 0x78b2_6fde_4636_0cd8),
    ("Brian", 0xb691_2a80_ed6c_91a8),
    ("Dre'Quan", 0x7bec_e054_2858_499b),
    ("Stefanie", 0x8b25_fb11_bca9_0835),
    ("Armored SWAT", 0xe309_3586_4a8f_db5a),
    ("Bodyguard", 0x4c52_6f3b_ba2d_8444),
    ("Legendary bear", 0x0a96_439a_0064_36d6),
    ("Black panther", 0xc6e7_e492_66b1_ee9f),
    ("Two-headed gator", 0x16ce_7804_4eed_2b21),
];
static QUICK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub(crate) static CORNER: AtomicUsize = AtomicUsize::new(0);
const CORNERS: [&str; 4] = ["top left", "top right", "bottom left", "bottom right"];

struct Menu {
    open: bool,
    at: Option<Kind>,
    path: Vec<String>,
    sel: Vec<usize>,
    rows: Vec<Row>,
    cats: [Vec<Entry>; 5],
    slots: bool,
    status: String,
    keys: [bool; 6],
    var: Option<(usize, Vec<(String, u32, bool)>)>,
    var_group: Option<&'static str>,
    cars: Option<(usize, Vec<(u64, String)>)>,
    section: Option<usize>,
    pick: Option<usize>,
    index: Vec<Found>,
    search: Option<Search>,
    favorite_confirm: Option<(FavoriteCommand, std::time::Instant)>,
    saved: bool,
    wardrobe: Option<Vec<crate::outfit::RuntimeWardrobeEntry>>,
    parts: Option<Vec<crate::spawn::InstalledPart>>,
    available_parts: Option<(u64, Vec<crate::spawn::InstalledPart>)>,
    available_slot: Option<u32>,
    global_parts: Option<(u32, Vec<crate::spawn::InstalledPart>)>,
    show_global_parts: bool,
}

static MENU: Mutex<Menu> = Mutex::new(Menu {
    open: false,
    at: None,
    path: Vec::new(),
    sel: Vec::new(),
    rows: Vec::new(),
    cats: [Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()],
    slots: false,
    status: String::new(),
    keys: [false; 6],
    var: None,
    var_group: None,
    cars: None,
    section: None,
    pick: None,
    index: Vec::new(),
    search: None,
    favorite_confirm: None,
    wardrobe: None,
    parts: None,
    available_parts: None,
    available_slot: None,
    global_parts: None,
    show_global_parts: false,
    saved: false,
});
static HWND_: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn is_overlay(h: HWND) -> bool {
    h as usize == HWND_.load(Ordering::Relaxed)
}
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

const VEHICLE_CLASSES: [(u8, &str); 26] = [
    (0, "Compacts"),
    (1, "Sedans"),
    (3, "Coupes"),
    (6, "Sports"),
    (5, "Sports classics"),
    (7, "Super"),
    (4, "Muscle cars"),
    (2, "SUVs"),
    (29, "Pickups"),
    (12, "Vans"),
    (9, "Off-road"),
    (8, "Motorcycles"),
    (13, "Cycles"),
    (14, "Boats"),
    (15, "Helicopters"),
    (16, "Planes"),
    (18, "Emergency"),
    (19, "Military"),
    (27, "Armored"),
    (26, "Weaponized"),
    (17, "Service"),
    (20, "Commercial"),
    (10, "Industrial"),
    (28, "Industrial"),
    (11, "Utility"),
    (21, "Trains"),
];

fn class_rank(group: &str) -> usize {
    VEHICLE_CLASSES
        .iter()
        .position(|c| c.1 == group)
        .unwrap_or(if group == "Other" {
            VEHICLE_CLASSES.len()
        } else {
            usize::MAX
        })
}

/// `12.5x4` as one number (the longer side), the size column of the lists.
fn field_size(tok: &str) -> Option<f32> {
    let mut p = tok.split('x');
    let (a, b) = (p.next()?, p.next()?);
    if p.next().is_some() {
        return None;
    }
    let (a, b) = (a.parse::<f32>().ok()?, b.parse::<f32>().ok()?);
    Some(a.max(b))
}

fn load(file: &str, kind: Kind, keep: impl Fn(&str, f32) -> bool) -> Vec<Entry> {
    let text = crate::props::data_text(file).unwrap_or_default();
    if text.is_empty() {
        log!("menu: {file} not found beside the log; this list stays empty");
    }
    let g = crate::locate::find_game();
    let mut v: Vec<Entry> = text
        .lines()
        .filter_map(|l| {
            let (h, n) = (l.split_whitespace().next()?, l);
            let mut rest: Vec<&str> = n.split_whitespace().skip(1).collect();
            let listed = rest.last().and_then(|t| field_size(t)).map(|s| {
                rest.pop();
                s
            });
            let n = rest.join(" ");
            if n.is_empty() {
                return None;
            }
            let hash = u64::from_str_radix(h, 16).ok()?;
            let size = listed
                .filter(|&s| s > 0.0)
                .or_else(|| {
                    let g = g.as_ref()?;
                    let model = crate::spawn::model_by_hash(g, hash)?;
                    crate::spawn::model_size(g, model)
                })
                .unwrap_or(0.0);
            if !keep(&n, size) {
                return None;
            }
            let path: Vec<String> = match kind {
                Kind::Vehicle if n.contains('|') => n
                    .split('|')
                    .filter(|p| !p.is_empty())
                    .map(str::to_string)
                    .collect(),
                Kind::Vehicle => {
                    let c = g.as_ref().and_then(|g| {
                        crate::spawn::model_by_hash(g, hash)
                            .and_then(|m| crate::spawn::vehicle_class(g, m))
                    });
                    let group = VEHICLE_CLASSES
                        .iter()
                        .find(|v| Some(v.0) == c)
                        .map_or("Other", |v| v.1);
                    vec![group.to_string(), n.to_string()]
                }
                _ => n.split('_').map(str::to_string).collect(),
            };
            let name = if kind == Kind::Vehicle {
                path.last()?.clone()
            } else {
                n.to_string()
            };
            Some(Entry {
                name,
                hash,
                size,
                path,
            })
        })
        .collect();
    if kind == Kind::Vehicle {
        v.sort_by(|a, b| (class_rank(&a.path[0]), &a.path).cmp(&(class_rank(&b.path[0]), &b.path)));
    } else {
        v.sort_by(|a, b| a.name.cmp(&b.name));
    }
    v.dedup_by(|a, b| a.hash == b.hash);
    v
}

fn load_all(m: &mut Menu) {
    let no_parts = |n: &str| {
        !["_lod", "slod", "proxy", "_shad", "decal", "gi_"]
            .iter()
            .any(|k| n.contains(k))
    };
    m.cats[0] = load("names.txt", Kind::Prop, |n, s| no_parts(n) && s > 0.05);
    m.cats[1] = load("names2.txt", Kind::Building, |n, s| no_parts(n) && s > 0.5);
    m.cats[2] = load("vehicles.txt", Kind::Vehicle, |_, _| true);
    m.cats[3] = people();
    m.cats[4] = animations();
    m.index.clear();
    log!(
        "menu: {} props, {} buildings, {} vehicles, {} people, {} animations",
        m.cats[0].len(),
        m.cats[1].len(),
        m.cats[2].len(),
        m.cats[3].len(),
        m.cats[4].len()
    );
}

/// The scenario animation list, grouped by its own group column so the menu's
/// group / leaf rows show "Dance", "Sit", ... and each animation under it.
fn animations() -> Vec<Entry> {
    crate::anim::entries()
        .into_iter()
        .map(|a| Entry {
            name: a.name.clone(),
            hash: a.hash,
            size: 0.0,
            path: vec![a.group, a.name],
        })
        .collect()
}

fn people() -> Vec<Entry> {
    const GROUPS: [(&str, &str); 6] = [
        ("cs_", "Story characters"),
        ("s_", "Service"),
        ("a_", "Ambient"),
        ("g_", "Gangs"),
        ("cr", "Animals"),
        ("", "Other"),
    ];
    let mut v: Vec<(usize, Entry)> = crate::people::models()
        .iter()
        .map(|(k, n)| {
            let (gi, rest, name) = if n == "?" {
                (GROUPS.len(), format!("{k:016x}"), format!("{k:016x}"))
            } else {
                let gi = GROUPS
                    .iter()
                    .position(|g| n.starts_with(g.0))
                    .unwrap_or(GROUPS.len() - 1);
                (gi, n[GROUPS[gi].0.len()..].to_string(), n.clone())
            };
            let group = GROUPS.get(gi).map_or("Unnamed", |g| g.1);
            let letter = rest
                .split('_')
                .find(|t| t.len() > 1)
                .and_then(|t| t.chars().next())
                .unwrap_or('?')
                .to_ascii_uppercase()
                .to_string();
            (
                gi,
                Entry {
                    path: vec![group.into(), letter, name.clone()],
                    name,
                    hash: *k,
                    size: 0.0,
                },
            )
        })
        .collect();
    v.sort_by(|a, b| (a.0, &a.1.path).cmp(&(b.0, &b.1.path)));
    v.into_iter().map(|x| x.1).collect()
}

fn refresh_current_vehicle_parts(g: &Game, m: &mut Menu) {
    let Some(vehicle) = crate::spawn::current_player_vehicle(g) else {
        m.parts = Some(Vec::new());
        m.status = tr("Get in a vehicle first").into();
        return;
    };
    match crate::spawn::installed_checked(g, vehicle) {
        Some(parts) => {
            m.status = if parts.is_empty() {
                tr("No installed parts found").into()
            } else {
                format!("{}: {}", tr("Installed parts"), parts.len())
            };
            m.parts = Some(parts);
        }
        None => {
            m.parts = Some(Vec::new());
            m.status = tr("Could not read vehicle parts; try refresh").into();
        }
    }
}

fn read_available_vehicle_parts(
    g: &Game,
) -> Result<(u64, Vec<crate::spawn::InstalledPart>), &'static str> {
    let Some(vehicle) = crate::spawn::current_player_vehicle(g) else {
        return Err("Get in a vehicle first");
    };
    let Some(model_hash) = crate::spawn::vehicle_model_hash(vehicle) else {
        return Err("Could not identify the current vehicle model");
    };
    crate::spawn::runtime_vehicle_parts(g, vehicle)
        .map(|parts| (model_hash, parts))
        .ok_or("Could not read runtime vehicle parts")
}

fn installed_part_label(
    part: crate::spawn::InstalledPart,
    slot_label: &str,
    unknown_slot: &str,
    part_label: &str,
) -> String {
    match part.slot_hash {
        Some(slot) => format!(
            "{slot_label} 0x{slot:08X} · {part_label} 0x{:08X}",
            part.item_hash
        ),
        None => format!("{unknown_slot} · {part_label} 0x{:08X}", part.item_hash),
    }
}

const MONEY: usize = 23;
static MONEY_DIRTY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn rebuild(m: &mut Menu) {
    ensure_search_index(m);
    if m.section == Some(ROW_BINDINGS_SECTION) {
        let bindings = crate::hotkey::row_bindings_snapshot();
        m.rows = vec![
            Row::Action(ADD_ROW_BINDING_ACTION),
            Row::Action(CLEAR_ROW_BINDINGS_ACTION),
        ];
        m.rows.extend((0..bindings.len()).flat_map(|index| {
            [
                Row::KeyBinding(index),
                Row::KeyBindingPad(index),
                Row::KeyBindingGameInput(index),
            ]
        }));
        return;
    }
    if let Some(group) = m
        .section
        .and_then(|section| section.checked_sub(56))
        .filter(|group| *group < 7)
    {
        m.rows = crate::toggles::weather_rows_for_group(group as u8)
            .into_iter()
            .map(Row::WeatherType)
            .collect();
        return;
    }
    if let Some(entries) = &m.wardrobe {
        m.rows = (0..entries.len()).map(Row::WardrobeItem).collect();
        return;
    }
    if m.section == Some(MONEY) {
        MONEY_DIRTY.store(true, Ordering::Relaxed);
    }
    if m.section == Some(CURRENT_VEHICLE_PARTS_SECTION) {
        if let Some((_, parts)) = &m.available_parts {
            if let Some(slot) = m.available_slot {
                if m.show_global_parts
                    && m.global_parts
                        .as_ref()
                        .is_some_and(|(global_slot, _)| *global_slot == slot)
                {
                    let global_parts = &m.global_parts.as_ref().expect("checked above").1;
                    m.rows = [
                        Row::Action(BROWSE_ALL_GAME_PARTS_ACTION),
                        Row::Action(BACK_TO_KIT_PARTS_ACTION),
                        Row::Action(BACK_TO_PART_SLOTS_ACTION),
                        Row::Action(BACK_TO_INSTALLED_PARTS_ACTION),
                    ]
                    .into_iter()
                    .chain((0..global_parts.len()).map(Row::GlobalPart))
                    .collect();
                } else {
                    m.rows = [
                        Row::Action(BROWSE_ALL_GAME_PARTS_ACTION),
                        Row::Action(BACK_TO_PART_SLOTS_ACTION),
                        Row::Action(BACK_TO_INSTALLED_PARTS_ACTION),
                    ]
                    .into_iter()
                    .chain(parts.iter().enumerate().filter_map(|(index, part)| {
                        (part.slot_hash == Some(slot)).then_some(Row::AvailablePart(index))
                    }))
                    .collect();
                }
            } else {
                let slots: std::collections::BTreeSet<u32> =
                    parts.iter().filter_map(|part| part.slot_hash).collect();
                m.rows = [
                    Row::Action(BROWSE_VEHICLE_PARTS_ACTION),
                    Row::Action(BACK_TO_INSTALLED_PARTS_ACTION),
                ]
                .into_iter()
                .chain(slots.into_iter().map(Row::AvailableSlot))
                .collect();
            }
            return;
        }
        m.rows = std::iter::once(Row::Action(REFRESH_VEHICLE_PARTS_ACTION))
            .chain(std::iter::once(Row::Action(BROWSE_VEHICLE_PARTS_ACTION)))
            .chain(
                m.parts
                    .as_ref()
                    .into_iter()
                    .flatten()
                    .enumerate()
                    .map(|(index, _)| Row::Part(index)),
            )
            .collect();
        return;
    }
    if m.section == Some(VEHICLE_BUILDS_SECTION) {
        let library = crate::vehicle_build_store::snapshot();
        m.rows = [
            Row::Action(SAVE_VEHICLE_BUILD_ACTION),
            Row::Action(EXPAND_VEHICLE_BUILDS_ACTION),
        ]
        .into_iter()
        .chain((0..library.builds.len()).map(Row::VehicleBuild))
        .collect();
        return;
    }
    if m.section == Some(FAVORITES_SECTION) {
        m.rows = [
            Row::FavoriteCommand(FavoriteCommand::AddFavorite),
            Row::FavoriteCommand(FavoriteCommand::AllSwitchesOn),
            Row::FavoriteCommand(FavoriteCommand::AllSwitchesOff),
            Row::FavoriteCommand(FavoriteCommand::RemoveAll),
        ]
        .into_iter()
        .chain(
            FAVORITES
                .lock()
                .unwrap()
                .iter()
                .filter(|f| valid_favorite(f))
                .cloned()
                .map(Row::FavoriteEntry),
        )
        .collect();
        return;
    }
    if let Some(w) = m.pick {
        m.rows = (0..5).map(|k| Row::Pick(w, k)).collect();
        return;
    }
    if m.slots {
        m.rows = (0..crate::positions::COUNT).map(Row::Slot).collect();
        return;
    }
    if m.saved {
        m.rows = (0..crate::people::SAVED_COUNT).map(Row::Saved).collect();
        return;
    }
    if let Some((_, l)) = &m.cars {
        m.rows = (0..l.len()).map(Row::Car).collect();
        return;
    }
    if let Some((_, l)) = &m.var {
        m.rows = match m.var_group {
            Some(g) => (1..=l.len())
                .filter(|&k| var_group(&l[k - 1]) == g)
                .map(Row::Var)
                .collect(),
            None => std::iter::once(Row::Var(0))
                .chain(
                    VAR_GROUPS
                        .iter()
                        .map(|&g| Row::VarGroup(g, l.iter().filter(|v| var_group(v) == g).count()))
                        .filter(|r| matches!(r, Row::VarGroup(_, n) if *n > 0)),
                )
                .collect(),
        };
        return;
    }
    let Some(kind) = m.at else {
        m.rows = match m.section {
            Some(k) => {
                let h = *HERE.lock().unwrap();
                SECTIONS[k]
                    .2
                    .iter()
                    .filter(|&&i| applies(i, &h))
                    .map(|&i| item_row(i))
                    .collect()
            }
            None => std::iter::once(Row::Search)
                .chain((0..TOP).map(Row::Section))
                .chain(TRACKED.load(Ordering::Relaxed).then_some(Row::Action(32)))
                .collect(),
        };
        return;
    };
    let entries = &m.cats[kind as usize];
    let d = m.path.len();
    let mut groups: Vec<(String, usize, usize)> = Vec::new();
    let mut leaves = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        if e.path.len() <= d || e.path[..d] != m.path[..] {
            continue;
        }
        if e.path.len() == d + 1 {
            leaves.push(i);
            continue;
        }
        match groups.last_mut() {
            Some(g) if g.0 == e.path[d] => {
                g.1 += 1;
                g.2 = i;
            }
            _ => groups.push((e.path[d].clone(), 1, i)),
        }
    }
    m.rows = groups
        .into_iter()
        .map(|(t, n, i)| {
            if n == 1 {
                Row::Leaf(i)
            } else {
                Row::Group(t, n)
            }
        })
        .chain(leaves.into_iter().map(Row::Leaf))
        .collect();
}

fn row_label(m: &Menu, r: &Row) -> String {
    let mut label = row_label_unmarked(m, r);
    if let Some((key, version)) = newtag_for_row(r)
        && crate::newtags::is_unseen(key, version)
    {
        label.push_str(&format!("  NEW · {version}"));
    } else if let Row::Section(section) = r
        && section_has_new_inside(*section)
    {
        label.push_str("  ·");
    }
    let marked = !matches!(r, Row::FavoriteEntry(_))
        && favorite_of(m, r).is_some_and(|favorite| FAVORITES.lock().unwrap().contains(&favorite));
    if marked {
        format!("◆ {label}")
    } else {
        label
    }
}

fn row_label_unmarked(m: &Menu, r: &Row) -> String {
    match r {
        Row::Group(t, n) => {
            let t: &str = match VEHICLE_CLASSES
                .iter()
                .map(|c| c.1)
                .chain(["Other"])
                .find(|&c| c == t)
            {
                Some(c) => tr(c),
                None => t,
            };
            format!("{t}  \u{25b8}  ({n})")
        }
        Row::Leaf(i) => {
            m.at.and_then(|k| m.cats[k as usize].get(*i))
                .map_or(String::new(), |e| {
                    if m.at == Some(Kind::Vehicle) && crate::spawn::has_unique_variants(e.hash) {
                        format!("{}  +", e.name)
                    } else {
                        e.name.clone()
                    }
                })
        }
        Row::Var(0) => tr("Default (traffic look)").into(),
        Row::Var(k) => m
            .var
            .as_ref()
            .and_then(|v| v.1.get(k - 1))
            .map_or(String::new(), |v| {
                v.0.trim_start_matches("decal: ")
                    .trim_start_matches("paint: ")
                    .replace('_', " ")
            }),
        Row::VarGroup(g, n) => format!("{}  \u{25b8}  ({n})", tr(g)),
        Row::Section(k) => format!("{}  \u{25b8}", tr(SECTIONS[*k].0)),
        Row::WeatherType(index) => {
            let weather = crate::toggles::WEATHER_TYPES.get(*index);
            let label = weather.map_or_else(String::new, |weather| weather.label.to_string());
            if crate::toggles::WEATHER.load(Ordering::Relaxed) as usize == index + 1 {
                format!("✓ {label}")
            } else {
                label
            }
        }
        Row::FavoriteEntry(favorite) if favorite_name(favorite).is_some() => {
            favorite_name(favorite).unwrap_or_default()
        }
        Row::FavoriteEntry(Favorite::Variant {
            model_hash, label, ..
        }) => {
            let model = m.cats[Kind::Vehicle as usize]
                .iter()
                .find(|entry| entry.hash == *model_hash)
                .map(|entry| entry.name.as_str())
                .unwrap_or(tr("Unavailable catalog entry"));
            format!("{model} · {label}")
        }
        Row::FavoriteEntry(Favorite::CatalogGroup { kind, path }) => format!(
            "{}: {}",
            section_name(catalog_section(*kind)),
            path.join(" / ")
        ),
        Row::FavoriteEntry(Favorite::VariantGroup { model_hash, group }) => {
            let model = m.cats[Kind::Vehicle as usize]
                .iter()
                .find(|entry| entry.hash == *model_hash)
                .map(|entry| entry.name.as_str())
                .unwrap_or(tr("Unavailable catalog entry"));
            let group_label = VAR_GROUPS
                .iter()
                .copied()
                .find(|candidate| candidate == group)
                .map(tr)
                .unwrap_or(group);
            format!("{model} · {group_label}")
        }
        Row::FavoriteEntry(favorite) => favorite_name(favorite).unwrap_or_else(|| {
            favorite_row(favorite).map_or_else(String::new, |row| row_label_unmarked(m, &row))
        }),
        Row::FavoriteCommand(FavoriteCommand::AddFavorite) => tr("Add Favorite...").into(),
        Row::FavoriteCommand(FavoriteCommand::AllSwitchesOn) => tr("All Switches On").into(),
        Row::FavoriteCommand(FavoriteCommand::AllSwitchesOff) => tr("All Switches Off").into(),
        Row::FavoriteCommand(FavoriteCommand::RemoveAll) => tr("Remove All Favorites").into(),
        Row::CatalogGroup(kind, path) => {
            let n = m.cats[*kind as usize]
                .iter()
                .filter(|entry| {
                    entry.path.len() > path.len() && entry.path[..path.len()] == path[..]
                })
                .count();
            format!(
                "{}  \u{25b8}  ({n})",
                path.last().map_or("", |name| {
                    match VEHICLE_CLASSES
                        .iter()
                        .map(|v| v.1)
                        .chain(["Other"])
                        .find(|&group| group == name)
                    {
                        Some(group) => tr(group),
                        None => name,
                    }
                })
            )
        }
        Row::Catalog(kind, hash) => m.cats[*kind as usize]
            .iter()
            .find(|entry| entry.hash == *hash)
            .map_or_else(
                || format!("{} · 0x{hash:016X}", tr("Unavailable catalog entry")),
                |entry| {
                    if *kind == Kind::Vehicle && crate::spawn::has_unique_variants(entry.hash) {
                        format!("{}  +", entry.name)
                    } else {
                        entry.name.clone()
                    }
                },
            ),
        Row::Search => tr("Search").into(),
        Row::Slot(k) => crate::positions::label(*k),
        Row::Saved(k) => crate::people::saved_label(*k),
        Row::WardrobeItem(k) => {
            m.wardrobe
                .as_ref()
                .and_then(|items| items.get(*k))
                .map_or(String::new(), |entry| {
                    format!(
                        "{} 0x{:08X} · {} 0x{:08X} · {} {}",
                        tr("Clothing / tattoo item"),
                        entry.item_hash,
                        tr("Slot / tattoo zone"),
                        entry.slot_or_tag_hash,
                        entry.variant_count,
                        tr("variants")
                    )
                })
        }
        Row::Part(k) => m
            .parts
            .as_ref()
            .and_then(|parts| parts.get(*k))
            .map_or(String::new(), |part| {
                installed_part_label(*part, tr("Slot"), tr("Unknown slot"), tr("Part"))
            }),
        Row::AvailableSlot(slot) => format!("{} 0x{slot:08X}", tr("Slot")),
        Row::AvailablePart(k) => m
            .available_parts
            .as_ref()
            .and_then(|(_, parts)| parts.get(*k))
            .map_or(String::new(), |part| {
                installed_part_label(*part, tr("Slot"), tr("Unknown slot"), tr("Part"))
            }),
        Row::GlobalPart(k) => m
            .global_parts
            .as_ref()
            .and_then(|(_, parts)| parts.get(*k))
            .map_or(String::new(), |part| {
                installed_part_label(*part, tr("Slot"), tr("Unknown slot"), tr("Part"))
            }),
        Row::Car(k) => m
            .cars
            .as_ref()
            .and_then(|c| c.1.get(*k))
            .map_or(String::new(), |c| c.1.clone()),
        Row::VehicleBuild(k) => crate::vehicle_build_store::snapshot()
            .builds
            .get(*k)
            .map_or_else(
                || format!("{} {}", tr("Build"), k + 1),
                |build| {
                    let completeness = if build.complete {
                        String::new()
                    } else {
                        format!(" · {}", tr("Partial"))
                    };
                    format!("{}{} · {:016X}", build.name, completeness, build.model_hash)
                },
            ),
        Row::Pick(w, k) => {
            let h = *HERE.lock().unwrap();
            let (name, active) = match (*w, k.checked_sub(1)) {
                (_, None) => (
                    tr("Natural (game decides)"),
                    if *w == 0 {
                        crate::character::BOND.load(Ordering::Relaxed)
                    } else {
                        crate::character::TEMPER[*w - 1].load(Ordering::Relaxed)
                    } == 0,
                ),
                (0, Some(s)) => (
                    if s == 1 && h.partners {
                        "Partners in Crime"
                    } else {
                        crate::character::STATES[s]
                    },
                    crate::character::BOND.load(Ordering::Relaxed) == *k,
                ),
                (_, Some(t)) => (
                    crate::character::TEMPERS[t],
                    crate::character::TEMPER[*w - 1].load(Ordering::Relaxed) == *k,
                ),
            };
            if active {
                format!("{name}: on")
            } else {
                name.into()
            }
        }
        Row::Action(i) => match *i {
            KEEP_WEATHER_ACTION => format!(
                "{}: {}",
                tr("Keep This Weather"),
                if crate::keep_weather::enabled() {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            SAVE_VEHICLE_BUILD_ACTION => tr("Save current vehicle slots").into(),
            EXPAND_VEHICLE_BUILDS_ACTION => {
                let capacity = crate::vehicle_build_store::snapshot().capacity;
                format!("{} ({capacity}/200)", tr("Expand vehicle build slots"))
            }
            WEATHER_FIX_ACTION => format!(
                "{}: {}",
                tr("Fix Game Weather"),
                if crate::weatherfix::enabled() {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            WEATHER_SEASON_ACTION => {
                format!("{}: {}", tr("Season"), tr(crate::weatherfix::season_name()))
            }
            WEATHER_LET_GO_ACTION => format!(
                "{}: {}",
                tr("Let Go of Stuck Weather"),
                if crate::weatherfix::let_go_enabled() {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            WEATHER_TIMED_ACTION => format!(
                "{}: {}",
                tr("Timed Weather Ends Properly"),
                if crate::weatherfix::timed_fix_enabled() {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            WEATHER_LET_GO_NOW_ACTION => tr("Let Go of Stuck Weather Now").into(),
            WEATHER_STATUS_ACTION => {
                format!("{}: {}", tr("Status"), crate::weatherfix::status_text())
            }
            WEATHER_SEASON_NOW_ACTION => format!(
                "{}: {}",
                tr("Season Now"),
                crate::weatherfix::season_now_text()
            ),
            WEATHER_STORY_SEASON_ACTION => format!(
                "{}: {}",
                tr("Story Season"),
                crate::weatherfix::story_season_text()
            ),
            WEATHER_LOCK_ACTION => format!(
                "{}: {}",
                tr("Weather Lock"),
                crate::weatherfix::weather_lock_text()
            ),
            WEATHER_SESSION_ACTION => format!(
                "{}: {}",
                tr("Fixed This Session"),
                crate::weatherfix::session_summary()
            ),
            ADD_ROW_BINDING_ACTION => tr("Add a row binding").into(),
            CLEAR_ROW_BINDINGS_ACTION => tr("Clear all row bindings").into(),
            0..=2 => format!("{}  \u{25b8}  ({})", tr(ROOT[*i]), m.cats[*i].len()),
            7 | 20 | 21 | 34 | 89 => format!("{}  \u{25b8}", tr(ROOT[*i])),
            50 => format!("{}: {}  \u{25b8}", tr(ROOT[50]), HERE.lock().unwrap().bond),
            65 | 79 => format!(
                "{}: {}  \u{25b8}",
                tr(ROOT[*i]),
                HERE.lock().unwrap().tempers[usize::from(*i == 79)]
            ),
            25 => format!(
                "{}: {}",
                tr(ROOT[25]),
                if crate::wanted::NEVER.load(std::sync::atomic::Ordering::Relaxed) {
                    "on"
                } else {
                    "off"
                }
            ),
            26..=28 => {
                let f = [
                    &crate::player::GOD,
                    &crate::player::AMMO,
                    &crate::player::STAMINA,
                ][*i - 26];
                format!(
                    "{}: {}",
                    tr(ROOT[*i]),
                    if f.load(std::sync::atomic::Ordering::Relaxed) {
                        "on"
                    } else {
                        "off"
                    }
                )
            }
            t @ (105 | 106) => crate::toggles::level_label(t - 105),
            143 => crate::toggles::vignette_label(),
            145 => crate::toggles::focus_slow_label(),
            #[cfg(feature = "skills")]
            200 => tr("Read current levels").into(),
            #[cfg(feature = "skills")]
            205 => tr("Apply skill ranks (changes the save)").into(),
            #[cfg(feature = "skills")]
            209 => tr("Apply gym levels (changes the save)").into(),
            #[cfg(feature = "skills")]
            210 => tr("Max everything (changes the save)").into(),
            #[cfg(feature = "skills")]
            k @ 201..=204 => crate::progress::label(k - 201),
            #[cfg(feature = "skills")]
            k @ 206..=208 => crate::progress::label(k - 202),
            220 => format!(
                "{}: {}",
                tr("Prone"),
                if crate::prone::is_on() { "on" } else { "off" }
            ),
            221 => format!(
                "{}: {}",
                tr("Weapons while prone (experimental)"),
                if crate::prone::weapons() { "on" } else { "off" }
            ),
            222 => format!(
                "{}: {}",
                tr("Prone on controller"),
                crate::prone::pad_label(crate::prone::pad_choice())
            ),
            230 => format!("{}: {}", tr("Prone: way down"), crate::prone::way_label()),
            231 => format!("{}: {}", tr("Prone: way up"), crate::prone::up_label()),
            232 => format!(
                "{}: {}",
                tr("Hold fire while moving"),
                if crate::prone::hold_fire() {
                    "on"
                } else {
                    "off"
                }
            ),
            #[cfg(feature = "experiments")]
            223 => format!(
                "{}: {}",
                tr("Dive (test)"),
                crate::dive::landing_label(crate::dive::landing_choice())
            ),
            #[cfg(feature = "experiments")]
            224 => crate::scene::label(),
            #[cfg(feature = "experiments")]
            225 => crate::scene::join_label(),
            #[cfg(feature = "experiments")]
            226 => crate::scene::role_label(),
            #[cfg(feature = "experiments")]
            227 => crate::scene::stop_label(),
            229 => {
                "Modified edition (9 Dec 2026): prone by Zyder. WorldSmith by worldsmithh.".into()
            }
            300 => format!(
                "{}: {}",
                tr("Body size"),
                crate::character_editor::size_label()
            ),
            346 => format!(
                "{}: {}",
                tr("Arm length"),
                crate::character_editor::arm_length_label()
            ),
            301 => format!(
                "{}: {}",
                tr("Overall body fat"),
                crate::character_editor::macro_fat_label()
            ),
            302 => format!(
                "{}: {}",
                tr("Overall muscle"),
                crate::character_editor::macro_muscle_label()
            ),
            303 => format!(
                "{}: {}",
                tr("Compare: before / after"),
                if crate::character_editor::is_comparing() {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            304 => tr("Randomize body").into(),
            305 => tr("Randomize face").into(),
            306 => tr("Reset body sliders").into(),
            307 => tr("Reset face sculpt").into(),
            308 => tr("Reset all character edits").into(),
            309 => "Credits: Chiev VI, Modmee, KLVS & Z-ROX, SixNG".into(),
            k @ 310..=345 => {
                let idx = k - 310;
                let name = crate::character_editor::BODY_SLIDERS
                    .get(idx)
                    .map_or("Body", |s| tr(s.label));
                format!("{name}: {}", crate::character_editor::body_label(idx))
            }
            k @ 360..=389 => {
                let idx = k - 360;
                let name = crate::character_editor::FACE_SLIDERS
                    .get(idx)
                    .map_or("Face", |s| tr(s.label));
                format!("{name}: {}", crate::character_editor::face_label(idx))
            }
            k @ 400..=404 => format!("{} {}", tr("Save preset"), k - 399),
            k @ 410..=414 => {
                let slot = k - 410;
                if crate::character_editor::slot_has_data(slot) {
                    format!("{} {}", tr("Load preset"), slot + 1)
                } else {
                    format!("{} {} ({})", tr("Load preset"), slot + 1, tr("empty"))
                }
            }
            420 => crate::car::ap_mode_label(),
            421 => crate::car::ap_style_label(),
            422 => crate::car::ap_speed_label(),
            423 => crate::car::ap_driver_label(),
            434 => tr("Police siren").into(),
            435 => tr("Dash forward").into(),
            436 => tr("Side jump").into(),
            454 => format!(
                "{}: {}",
                tr("Spawn inside"),
                if crate::spawn::SPAWN_INSIDE.load(Ordering::Relaxed) {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            455 => format!(
                "{}: {}",
                tr("Remove trackers on spawn"),
                if crate::spawn::REMOVE_TRACKER_ON_SPAWN.load(Ordering::Relaxed) {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            456 => format!(
                "{}: {}",
                tr("Replace previous spawned vehicles"),
                if crate::spawn::REPLACE_PREVIOUS.load(Ordering::Relaxed) {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            457 => format!(
                "{}: {}",
                tr("Decrease spawn limit"),
                crate::spawn::spawn_limit()
            ),
            458 => format!(
                "{}: {}",
                tr("Increase spawn limit"),
                crate::spawn::spawn_limit()
            ),
            459 => tr("Delete last spawned vehicle").into(),
            REFRESH_VEHICLE_PARTS_ACTION => tr("Refresh current vehicle parts").into(),
            BROWSE_VEHICLE_PARTS_ACTION if m.available_parts.is_some() => {
                tr("Refresh available parts").into()
            }
            BROWSE_VEHICLE_PARTS_ACTION => tr("Browse parts for this vehicle").into(),
            BACK_TO_INSTALLED_PARTS_ACTION => tr("Back to installed parts").into(),
            BACK_TO_PART_SLOTS_ACTION => tr("Back to part slots").into(),
            BROWSE_ALL_GAME_PARTS_ACTION if m.show_global_parts => {
                tr("Refresh all game parts").into()
            }
            BROWSE_ALL_GAME_PARTS_ACTION => tr("Browse all game parts in this slot").into(),
            BACK_TO_KIT_PARTS_ACTION => tr("Back to vehicle kit parts").into(),
            FIX_VEHICLE_TYRES_ACTION => tr("Fix vehicle tyres").into(),
            NITROUS_PART_ACTION => tr("Nitrous").into(),
            ENGINE_POWER_ACTION => format!(
                "{}: {}",
                tr("Engine power"),
                crate::car::engine_power_label()
            ),
            TOP_SPEED_BOOST_ACTION => format!(
                "{}: +{}%",
                tr("Top speed boost"),
                crate::car::top_speed_percent()
            ),
            BRAKE_POWER_ACTION => {
                format!("{}: {}", tr("Brake Power"), crate::car::brake_power_label())
            }
            GRIP_ACTION => format!("{}: {}", tr("Grip"), crate::car::grip_label()),
            VEHICLE_JUMP_ACTION => tr("Vehicle Jump").into(),
            VEHICLE_JUMP_HEIGHT_ACTION => format!(
                "{}: {}",
                tr("Vehicle Jump Height"),
                crate::car::vehicle_jump_height_label()
            ),
            VEHICLE_JUMP_KEY_ACTION => format!(
                "{}: {}",
                tr("Vehicle Jump Key"),
                crate::hotkey::action_key_label(VEHICLE_JUMP_ACTION)
            ),
            crate::hotkey::WAYPOINT_ACTION => format!(
                "{}: {}",
                tr("Teleport to Waypoint Key"),
                crate::hotkey::action_key_label(crate::hotkey::WAYPOINT_ACTION)
            ),
            crate::hotkey::UNDO_TELEPORT_ACTION => format!(
                "{}: {}",
                tr("Undo Last Teleport Key"),
                crate::hotkey::action_key_label(crate::hotkey::UNDO_TELEPORT_ACTION)
            ),
            crate::hotkey::AUTODRIVE_WAYPOINT_ACTION => format!(
                "{}: {}",
                tr("Auto Drive to Waypoint Key"),
                crate::hotkey::action_key_label(crate::hotkey::AUTODRIVE_WAYPOINT_ACTION)
            ),
            crate::hotkey::WAYPOINT_PAD_ACTION => format!(
                "{}: {}",
                tr("Teleport to Waypoint Pad Combo"),
                crate::hotkey::action_pad_label(crate::hotkey::WAYPOINT_ACTION)
            ),
            crate::hotkey::UNDO_TELEPORT_PAD_ACTION => format!(
                "{}: {}",
                tr("Undo Last Teleport Pad Combo"),
                crate::hotkey::action_pad_label(crate::hotkey::UNDO_TELEPORT_ACTION)
            ),
            crate::hotkey::AUTODRIVE_WAYPOINT_PAD_ACTION => format!(
                "{}: {}",
                tr("Auto Drive to Waypoint Pad Combo"),
                crate::hotkey::action_pad_label(crate::hotkey::AUTODRIVE_WAYPOINT_ACTION)
            ),
            crate::hotkey::VEHICLE_JUMP_PAD_ACTION => format!(
                "{}: {}",
                tr("Vehicle Jump Pad Combo"),
                crate::hotkey::action_pad_label(VEHICLE_JUMP_ACTION)
            ),
            CLEAR_HEAT_ACTION => tr("Clear Heat").into(),
            CLEAR_IDENTIFICATION_ACTION => tr("Clear Identification").into(),
            CLOTHING_ICON_ACTION => format!(
                "{}: {}",
                tr("Clothing Icon"),
                if crate::heat::icon_enabled(0) {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            APPEARANCE_ICON_ACTION => format!(
                "{}: {}",
                tr("Appearance Icon"),
                if crate::heat::icon_enabled(1) {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            VEHICLE_ICON_ACTION => format!(
                "{}: {}",
                tr("Vehicle Icon"),
                if crate::heat::icon_enabled(2) {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            crate::newtags::NEW_TAGS_ACTION => crate::newtags::toggle_label(),
            crate::newtags::MARK_ALL_ACTION => tr("Mark All as Seen").into(),
            SUPER_JUMP_ACTION => format!(
                "{}: {}",
                tr("Super Jump"),
                if crate::superjump::enabled() {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            SUPER_JUMP_HEIGHT_ACTION => format!(
                "{}: {}",
                tr("Jump Height"),
                crate::superjump::height_label()
            ),
            SUPER_JUMP_FORWARD_ACTION => format!(
                "{}: {}",
                tr("Jump Forward (45°)"),
                if crate::superjump::forward() {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            #[cfg(feature = "experiments")]
            SUPER_JUMP_EXPLOSIVE_ACTION => format!(
                "{}: {}",
                tr("Explosive Landing"),
                if crate::superjump::explosive_landing() {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            442 => tr("Copy outfit from nearby ped").into(),
            443 => tr("Restore original outfit").into(),
            440 => tr("Refresh runtime clothing and tattoo catalog").into(),
            441 => format!(
                "{}  ▸  ({})",
                tr("Browse runtime clothing and tattoo catalog"),
                crate::outfit::runtime_wardrobe_snapshot().len()
            ),
            k @ 437..=439 => format!(
                "{}: {}",
                tr(PAINT_RGB_LABELS[k - 437]),
                PAINT_RGB[k - 437].load(Ordering::Relaxed)
            ),
            k @ 460..=462 => format!(
                "{}: {}",
                tr(PAINT_RGB_LABELS[k - 457]),
                PAINT_RGB[k - 457].load(Ordering::Relaxed)
            ),
            PRIMARY_PAINT_PRESET_ACTION => format!(
                "{}: {}",
                tr("Primary paint preset"),
                tr(PAINT_PRESETS[PAINT_PRESET
                    .load(Ordering::Relaxed)
                    .saturating_sub(1)
                    .min(PAINT_PRESETS.len() - 1)]
                .0)
            ),
            APPLY_PAINT_ACTION => tr("Apply paint").into(),
            SECONDARY_PAINT_FROM_PRIMARY_ACTION => tr("Secondary same as primary").into(),
            RESTORE_ORIGINAL_PAINT_ACTION => tr("Restore original paint").into(),
            FULL_UPGRADE_RUNTIME_ACTION => tr("Full Upgrade (runtime-ranked)").into(),
            LIVE_PAINT_ACTION => format!(
                "{}: {}",
                tr("Live Paint"),
                if LIVE_PAINT.load(Ordering::Relaxed) {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            430 => format!(
                "{}  \u{25b8}  ({})",
                tr("Animations"),
                m.cats[Kind::Anim as usize].len()
            ),
            431 => tr("Stop animation").into(),
            432 => format!("{}: {}", tr("Play on"), crate::anim::target_label()),
            433 => format!(
                "{}: {}",
                tr("Replay last animation"),
                crate::anim::last_label()
            ),
            POPUPS_ROW => format!(
                "{}: {}",
                tr("Pop-up messages"),
                if popups() { "on" } else { "off" }
            ),
            240 => format!("{}: {}", tr("Menu input"), crate::input::label()),
            k @ 241..=crate::gaps::LAST => crate::gaps::label(k),
            FREECAM_FOV_ACTION => {
                format!("{}: {}°", tr("Free camera FOV"), crate::toggles::cam_fov())
            }
            CLEAN_RECORDING_ACTION => format!(
                "{}: {}",
                tr("Clean Recording"),
                if clean_recording() {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            HOLIDAY_SNOW_ACTION => format!(
                "{}: {}",
                tr("Banner snow"),
                if crate::holiday::animated() {
                    tr("on")
                } else {
                    tr("off")
                }
            ),
            THEME_CYCLE_ACTION => format!("{}: {}", tr("Theme"), theme_label()),
            PANEL_OPACITY_ACTION => format!(
                "{}: {}%",
                tr("Panel Opacity"),
                PANEL_OPACITY.load(Ordering::Relaxed).clamp(65, 100)
            ),
            MENU_FONT_ACTION => format!("{}: {}", tr("Menu Font"), menu_font_label()),
            THEME_RELOAD_ACTION => tr("Reload Themes").into(),
            k @ TOGGLE.. => format!(
                "{}: {}",
                tr(crate::toggles::NAMES[k - TOGGLE]),
                if crate::toggles::is_on(k - TOGGLE) {
                    "on"
                } else {
                    "off"
                }
            ),
            40 => if HERE.lock().unwrap().locked {
                tr("Unlock car")
            } else {
                tr("Lock car")
            }
            .into(),
            41 => format!(
                "{}: {}",
                tr(ROOT[41]),
                tr(crate::toggles::weather_label(
                    crate::toggles::WEATHER.load(Ordering::Relaxed) as usize
                        % crate::toggles::WEATHER_COUNT,
                ))
            ),
            43 => crate::toggles::fly_label(),
            31 => format!(
                "{}: {}",
                tr(ROOT[31]),
                tr(TIMES
                    .get(TIME.load(Ordering::Relaxed).wrapping_sub(1))
                    .map_or("game", |t| t.1))
            ),
            12 => format!(
                "{}: {}",
                tr(ROOT[12]),
                tr(DIRTS
                    .get(DIRT.load(Ordering::Relaxed).wrapping_sub(1))
                    .map_or("game", |d| d.0))
            ),
            90 => tr("Put your clothes back on").into(),
            83 => crate::jiggle::label(0),
            84 => crate::jiggle::label(1),
            94..=96 => crate::body::label(*i - 94),
            92 => format!(
                "{}: {}",
                tr(ROOT[92]),
                key_name(KEY_OPEN.load(Ordering::Relaxed))
            ),
            93 => format!(
                "{}: {}",
                tr(ROOT[93]),
                key_name(KEY_ACT.load(Ordering::Relaxed))
            ),
            99 => format!(
                "{}: {}",
                tr(ROOT[99]),
                crate::hotkey::pad_label(crate::hotkey::pad_choice())
            ),
            85 => match crate::wallet::BALANCES.lock().unwrap().as_str() {
                "" => format!("{}: {}", tr(ROOT[85]), tr("reading...")),
                b => format!("{}: {b}", tr(ROOT[85])),
            },
            68 => crate::car::lights_label(),
            72 => format!(
                "{}: {}",
                tr(ROOT[72]),
                if crate::car::AUTOPILOT.load(Ordering::Relaxed) {
                    "on"
                } else {
                    "off"
                }
            ),
            70 => format!(
                "{}: {}",
                tr(ROOT[70]),
                if crate::car::HAZARDS.load(Ordering::Relaxed) {
                    "on"
                } else {
                    "off"
                }
            ),
            52 => match HERE.lock().unwrap().crime {
                0 => format!("{}: {}", tr(ROOT[52]), tr("none")),
                n => format!("{}: {n} / 6", tr(ROOT[52])),
            },
            64 => format!(
                "{}: {}",
                tr(ROOT[64]),
                QUICK_PICKS
                    .get(QUICK.load(Ordering::Relaxed).wrapping_sub(1))
                    .map_or(tr("none"), |q| q.0)
            ),
            45 => format!(
                "{}: {}  \u{25b8}  ({})",
                tr(ROOT[45]),
                crate::people::model_name(),
                m.cats[3].len()
            ),
            46 => crate::people::count_label(),
            54 => crate::people::near_label(),
            47 => format!("{}: {}", tr(ROOT[47]), crate::people::squad_choice_label()),
            66 => crate::people::guard_count_label(),
            55 => crate::esp::label(),
            60 => format!(
                "{}: {}",
                tr(ROOT[60]),
                if crate::outfit::active() { "on" } else { "off" }
            ),
            61 => format!(
                "{}: {}",
                tr(ROOT[61]),
                if crate::outfit::guards_bare() {
                    "on"
                } else {
                    "off"
                }
            ),
            56 => crate::esp::range_label(),
            42 => format!(
                "{}: {}",
                tr("Menu"),
                tr(CORNERS[CORNER.load(Ordering::Relaxed) % 4])
            ),
            98 => format!("{}: {}", tr(ROOT[98]), crate::lang::name()),
            9 if !HERE.lock().unwrap().waypoint => format!("{} {}", tr(ROOT[9]), tr("(none set)")),
            32 if TRACKED.load(Ordering::Relaxed) => format!(
                "{}  \u{25cf}  {}",
                tr(ROOT[32]),
                tr("advanced tracker in this car")
            ),
            _ => tr(ROOT[*i]).to_string(),
        },
        Row::KeyBinding(index) => crate::hotkey::row_bindings_snapshot()
            .get(*index)
            .map_or_else(String::new, |binding| {
                let context = match binding.when {
                    1 => tr("On Foot"),
                    2 => tr("In a Vehicle"),
                    _ => tr("Always"),
                };
                format!(
                    "{}  ·  {}: {}  ·  {}: {}  ·  {}",
                    row_label_unmarked(
                        m,
                        &page_binding_section(binding.action)
                            .map_or(Row::Action(binding.action), Row::Section)
                    ),
                    tr("Keyboard"),
                    if binding.key == 0 {
                        tr("Off").to_string()
                    } else {
                        crate::hotkey::row_binding_keyboard_label(binding.action)
                            .unwrap_or_else(|| crate::hotkey::key_label(binding.key))
                    },
                    tr("Controller"),
                    crate::hotkey::pad_combo_label(binding.pad),
                    context
                )
            }),
        Row::KeyBindingPad(index) => crate::hotkey::row_bindings_snapshot()
            .get(*index)
            .map_or_else(String::new, |binding| {
                format!(
                    "{}: {}",
                    tr("Controller combo"),
                    crate::hotkey::pad_combo_label(binding.pad)
                )
            }),
        Row::KeyBindingGameInput(index) => crate::hotkey::row_bindings_snapshot()
            .get(*index)
            .map_or_else(String::new, |binding| {
                format!(
                    "{}: {}",
                    tr("Keep From Game"),
                    tr(if binding.keep_from_game {
                        "Allowed"
                    } else {
                        "Blocked"
                    })
                )
            }),
    }
}

fn owned_cars(g: &Game) -> Vec<(u64, String)> {
    let Ok(ped) = crate::game::player_ped(g) else {
        return Vec::new();
    };
    let all = crate::garage::items(g, ped);
    let text = |f: &str| crate::props::data_text(f).unwrap_or_default();
    let models: std::collections::HashMap<u32, String> = text("vehicle-names.txt")
        .lines()
        .map(|n| {
            (
                crate::garage::joaat(&format!("vehiclespec_{n}_base_spec_item")),
                n.to_string(),
            )
        })
        .collect();
    let places: std::collections::HashMap<u32, String> = text("property-names.tsv")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t'))
        .filter_map(|(h, n)| Some((u32::from_str_radix(h, 16).ok()?, n.to_string())))
        .collect();
    let garages = crate::garage::garages(&all);
    crate::garage::cars(&all)
        .into_iter()
        .map(|c| {
            let model = models
                .get(&c.hash)
                .cloned()
                .unwrap_or_else(|| format!("{:08x}", c.hash));
            let place = garages.iter().find(|gr| gr.item == c.parent).map_or(
                "active car".to_string(),
                |gr| {
                    places
                        .get(&gr.property)
                        .cloned()
                        .unwrap_or_else(|| format!("garage {:08x}", gr.property))
                },
            );
            (c.ptr, format!("{model}  @ {place}"))
        })
        .collect()
}

fn me(g: &Game) -> Option<(u64, [f32; 3], [f32; 2])> {
    let ped = player_ped(g).ok()?;
    let (p, rot) = (world_position(ped)?, read::<[[f32; 4]; 3]>(ped + 0x40)?);
    Some((ped, p, [rot[1][0], rot[1][1]]))
}

fn append_spawn_policy(g: &Game, veh: u64, mut message: String) -> String {
    let (removed, blocked) = crate::spawn::enforce_spawn_policy(g, veh);
    if removed > 0 {
        message.push_str(&format!("; removed {removed} previous spawn(s)"));
    }
    if blocked > 0 {
        message.push_str(&format!(
            "; kept {blocked} earlier spawn(s) because occupied, owned, or unverifiable"
        ));
    }
    message
}

pub(crate) fn spawn_unique(
    g: &Game,
    name: &str,
    hash: u64,
    size: f32,
    set: &str,
    item: u32,
    preset: bool,
) -> String {
    let outcome = spawn_entry_outcome(g, Kind::Vehicle, name, hash, size);
    let mut message = outcome.message;
    let Some(v) = outcome.vehicle else {
        return message;
    };
    if preset {
        let n = crate::spawn::apply_vehicle_preset(g, v, item);
        let tracker_ok = crate::spawn::remove_tracker_after_spawn(g, v);
        if n == 0 {
            return format!("{message} ({set} not applied; previous spawn kept)");
        }
        message.push_str(&format!(", {set}"));
        if !tracker_ok {
            message.push_str("; tracker removal could not be confirmed");
        }
        return append_spawn_policy(g, v, message);
    }
    if crate::spawn::install_item(g, v, item) {
        if !crate::spawn::remove_tracker_after_spawn(g, v) {
            message.push_str("; tracker removal could not be confirmed");
        }
        message.push_str(&format!(", {set}"));
        append_spawn_policy(g, v, message)
    } else {
        format!("{message} ({set} not installed; previous spawn kept)")
    }
}

pub(crate) fn spawn_entry(g: &Game, kind: Kind, name: &str, hash: u64, size: f32) -> String {
    let outcome = spawn_entry_outcome(g, kind, name, hash, size);
    match outcome.vehicle {
        Some(veh) => append_spawn_policy(g, veh, outcome.message),
        None => outcome.message,
    }
}

struct SpawnOutcome {
    message: String,
    vehicle: Option<u64>,
}

fn spawn_entry_outcome(g: &Game, kind: Kind, name: &str, hash: u64, size: f32) -> SpawnOutcome {
    spawn_entry_outcome_with_preset(g, kind, name, hash, size, None)
}

fn spawn_entry_outcome_with_preset(
    g: &Game,
    kind: Kind,
    name: &str,
    hash: u64,
    size: f32,
    preset_hash: Option<u32>,
) -> SpawnOutcome {
    let failed = |message: String| SpawnOutcome {
        message,
        vehicle: None,
    };
    let Some((ped, p, f)) = me(g) else {
        return failed("no player".into());
    };
    let Some(model) = crate::spawn::model_by_hash(g, hash) else {
        return failed(format!("{name}: not in this build"));
    };
    let replacing_player_spawn = kind == Kind::Vehicle
        && crate::spawn::REPLACE_PREVIOUS.load(Ordering::Relaxed)
        && crate::spawn::player_is_in_spawned_vehicle(g);
    let ahead = match kind {
        Kind::Prop => 1.5 + size / 2.0,
        Kind::Building => 6.0 + size / 2.0,
        Kind::Vehicle | Kind::Person => 2.5 + size / 2.0,
        Kind::Anim => 0.0,
    };
    let mut centre = [p[0] + f[0] * ahead, p[1] + f[1] * ahead];
    if kind == Kind::Vehicle {
        let radius = crate::spawn::model_info(g, model)
            .and_then(|mi| crate::mem::read::<f32>(mi + 0x2c))
            .filter(|radius| radius.is_finite() && *radius > 0.0)
            .unwrap_or((size / 2.0).max(0.5));
        let side = [-f[1], f[0]];
        let base_ahead = 2.5 + radius;
        let offsets = [
            (0.0, 0.0),
            (3.5, 0.0),
            (0.0, 5.0),
            (0.0, -5.0),
            (7.0, 4.0),
            (7.0, -4.0),
            (10.0, 0.0),
            (14.0, 0.0),
        ];
        let candidates: Vec<[f32; 3]> = offsets
            .into_iter()
            .map(|(forward, lateral)| {
                [
                    p[0] + f[0] * (base_ahead + forward) + side[0] * lateral,
                    p[1] + f[1] * (base_ahead + forward) + side[1] * lateral,
                    p[2],
                ]
            })
            .collect();
        let Some(position) = crate::spawn::clear_vehicle_spawn_position(g, &candidates, radius)
        else {
            return failed(format!("{name}: no clear space nearby for a safe spawn"));
        };
        centre = [position[0], position[1]];
        let bottom = crate::spawn::model_info(g, model)
            .and_then(|mi| crate::mem::read::<f32>(mi + 0x38))
            .unwrap_or(-0.5);
        let at = [centre[0], centre[1], p[2] - 1.0 - bottom + 0.05];
        let dir = [-f[1], f[0]];
        if let Some(v) =
            crate::spawn::spawn_vehicle_real_with_preset(g, model, at, dir, preset_hash)
        {
            crate::nap(std::time::Duration::from_millis(1500));
            if !crate::spawn::vehicle_to_world(g, v, at, dir) {
                if preset_hash.is_some() {
                    crate::spawn::delete_one(g, v);
                }
                return failed(format!(
                    "{name}: created, but activation in the world failed"
                ));
            }
            if let Some(preset) = preset_hash
                && !crate::spawn::remember_vehicle_preset(g, v, preset)
            {
                crate::spawn::delete_one(g, v);
                return failed(format!("{name}: preset identity could not be verified"));
            }
            let tracker_ok = crate::spawn::remove_tracker_after_spawn(g, v);
            let seated = (crate::spawn::SPAWN_INSIDE.load(Ordering::Relaxed)
                || replacing_player_spawn)
                && crate::spawn::is_live_vehicle(g, v)
                && crate::spawn::seat_driver(g, ped, v);
            let mut message = format!(
                "spawned {name} (drivable{})",
                if seated { ", player seated" } else { "" }
            );
            if !tracker_ok {
                message.push_str("; tracker removal could not be confirmed");
            }
            return SpawnOutcome {
                message,
                vehicle: Some(v),
            };
        }
    }
    if preset_hash.is_some() {
        return failed(format!("{name}: the requested preset spawn failed"));
    }
    let dir = if kind == Kind::Vehicle {
        [-f[1], f[0]]
    } else {
        [-f[0], -f[1]]
    };
    match crate::spawn::spawn_centered(g, model, centre, p[2] - 1.0, dir) {
        Some(o) => {
            crate::props::remember(o);
            if kind == Kind::Vehicle {
                SpawnOutcome {
                    message: format!("spawned {name} (static: the real spawn failed)"),
                    vehicle: None,
                }
            } else {
                SpawnOutcome {
                    message: format!("spawned {name}"),
                    vehicle: None,
                }
            }
        }
        None => failed(format!("{name}: spawn failed (see log)")),
    }
}

fn bring_nearest_vehicle(g: &Game, ped: u64, p: [f32; 3], f: [f32; 2]) -> String {
    let ptr = |a: u64| {
        read::<u64>(a)
            .filter(|&v| crate::mem::ptr_ok(v))
            .unwrap_or(0)
    };
    let pool = ptr(g.base + g.build.offsets.entity_pools + 2 * 8);
    let (storage, elem, n, flags, occ) = (
        ptr(pool),
        u64::from(read::<u32>(pool + 8).unwrap_or(0)),
        read::<u32>(pool + 0xc).unwrap_or(0),
        ptr(pool + 0x28),
        read::<u32>(pool + 0x30).unwrap_or(0),
    );
    let mut best: Option<(f32, u64)> = None;
    for i in 0..u64::from(n) {
        if read::<u32>(flags + i * 4).unwrap_or(0) & occ != occ {
            continue;
        }
        let v = storage + i * elem;
        let Some(q) = world_position(v) else { continue };
        let d = (q[0] - p[0]).hypot(q[1] - p[1]);
        if (3.0..400.0).contains(&d) && best.is_none_or(|b| d < b.0) {
            best = Some((d, v))
        }
    }
    let Some((d, v)) = best else {
        return "no vehicle within 400 m".into();
    };
    let name = read::<u64>(ptr(v + 0x20) + 0x60).unwrap_or(0);
    let to = [p[0] + f[0] * 4.0, p[1] + f[1] * 4.0, p[2] + 0.3];
    let ok = crate::spawn::teleport(g, v, to);
    let _ = ped;
    log!("menu: brought vehicle {v:#x} (model {name:016x}) from {d:.0} m: {ok}");
    if ok {
        format!("brought a vehicle from {d:.0} m (F to enter)")
    } else {
        "teleport failed".into()
    }
}

fn toggle_nitrous_part(g: &Game) -> String {
    const BOOST_SLOT: u32 = 0xCF23_7743;
    const BASIC_NITROUS: u32 = 0x587B_20F4;
    let Some(vehicle) = crate::spawn::current_player_vehicle(g) else {
        return tr("Get in a vehicle first").into();
    };
    match crate::spawn::current_vehicle_mod_slot_state(g, vehicle, BOOST_SLOT) {
        Some(crate::spawn::RuntimeModSlotState::Empty) => {
            let Some(model_hash) = crate::spawn::vehicle_model_hash(vehicle) else {
                return tr("Could not change nitrous").into();
            };
            let part = crate::spawn::InstalledPart {
                item_hash: BASIC_NITROUS,
                slot_hash: Some(BOOST_SLOT),
            };
            let result = if crate::spawn::runtime_vehicle_slot_contains(
                g,
                vehicle,
                BOOST_SLOT,
                BASIC_NITROUS,
            ) == Some(true)
            {
                crate::spawn::fit_runtime_part(g, vehicle, model_hash, part)
            } else {
                crate::spawn::fit_runtime_catalog_part(g, vehicle, model_hash, part)
            };
            match result {
                crate::spawn::RuntimePartFitOutcome::Installed => tr("Nitrous fitted").into(),
                crate::spawn::RuntimePartFitOutcome::AlreadyInstalled => {
                    tr("Nitrous already fitted").into()
                }
                _ => tr("Could not change nitrous").into(),
            }
        }
        Some(crate::spawn::RuntimeModSlotState::Item(item)) => {
            if !crate::spawn::remove_part(g, vehicle, item) {
                return tr("Could not change nitrous").into();
            }
            std::thread::sleep(std::time::Duration::from_millis(400));
            match crate::spawn::current_vehicle_mod_slot_state(g, vehicle, BOOST_SLOT) {
                Some(crate::spawn::RuntimeModSlotState::Empty) => tr("Nitrous removed").into(),
                Some(crate::spawn::RuntimeModSlotState::Item(_))
                | Some(crate::spawn::RuntimeModSlotState::Unknown)
                | None => tr("Could not change nitrous").into(),
            }
        }
        Some(crate::spawn::RuntimeModSlotState::Unknown) | None => {
            tr("Could not change nitrous").into()
        }
    }
}

fn capture_vehicle_build(g: &Game) -> Option<crate::vehicle_builds::VehicleBuild> {
    let vehicle = crate::spawn::current_player_vehicle(g)?;
    let model_hash = crate::spawn::vehicle_model_hash(vehicle)?;
    let identity = crate::spawn::vehicle_handle_identity(g, vehicle)?;
    let slots = crate::spawn::runtime_vehicle_slot_hashes(g, vehicle)?;
    if slots.is_empty() || slots.len() > crate::vehicle_builds::MAX_SLOTS_PER_BUILD {
        return None;
    }
    let states = crate::spawn::current_vehicle_mod_slot_states(g, vehicle, &slots)?;
    if !crate::spawn::vehicle_target_matches(g, vehicle, model_hash, identity, true) {
        return None;
    }
    let slots = states
        .into_iter()
        .map(|(slot_hash, state)| {
            let item_hash = match state {
                crate::spawn::RuntimeModSlotState::Empty => None,
                crate::spawn::RuntimeModSlotState::Item(item) => Some(item),
                crate::spawn::RuntimeModSlotState::Unknown => return None,
            };
            Some(crate::vehicle_builds::SlotState {
                slot_hash,
                item_hash,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let (kit_hash, installed_parts) = crate::spawn::runtime_vehicle_build_parts(g, vehicle)?;
    if !crate::spawn::vehicle_target_matches(g, vehicle, model_hash, identity, true) {
        return None;
    }
    let loose_parts = installed_parts
        .iter()
        .filter(|part| {
            part.slot_hash
                .is_none_or(|slot| !slots.iter().any(|state| state.slot_hash == slot))
        })
        .map(|part| part.item_hash)
        .collect::<Vec<_>>();
    let dirt_bits = crate::player::vehicle_dirt_level(g, vehicle).map(f32::to_bits);
    Some(crate::vehicle_builds::VehicleBuild {
        name: String::new(),
        model_hash,
        kit_hash,
        preset_hash: crate::spawn::known_vehicle_preset(g, vehicle, model_hash, identity),
        dirt_bits,
        slots,
        loose_parts,
        // Preset identity is retained only for variants explicitly created through Vidi's
        // preset-aware spawn path; arbitrary vehicles do not expose a confirmed preset getter.
        complete: kit_hash.is_some()
            && crate::spawn::known_vehicle_preset(g, vehicle, model_hash, identity).is_some()
            && dirt_bits.is_some(),
    })
}

fn apply_vehicle_build(g: &Game, build: &crate::vehicle_builds::VehicleBuild) -> String {
    let Some(vehicle) = crate::spawn::current_player_vehicle(g) else {
        return tr("Get in a vehicle first").into();
    };
    apply_vehicle_build_to_vehicle(g, vehicle, build, true)
}

fn apply_vehicle_build_to_vehicle(
    g: &Game,
    vehicle: u64,
    build: &crate::vehicle_builds::VehicleBuild,
    require_current: bool,
) -> String {
    let Some(model_hash) = crate::spawn::vehicle_model_hash(vehicle) else {
        return tr("Could not read vehicle model").into();
    };
    let Some(vehicle_identity) = crate::spawn::vehicle_handle_identity(g, vehicle) else {
        return tr("Could not identify current vehicle").into();
    };
    if model_hash != build.model_hash {
        return tr("Saved build model does not match current vehicle").into();
    }
    let Some((current_kit_hash, current_parts)) =
        crate::spawn::runtime_vehicle_build_parts(g, vehicle)
    else {
        return tr("Could not read vehicle kit and installed parts").into();
    };
    if build.kit_hash.is_some() && build.kit_hash != current_kit_hash {
        return tr("Saved build kit does not match current vehicle").into();
    }
    let Some(slots) = crate::spawn::runtime_vehicle_slot_hashes(g, vehicle) else {
        return tr("Could not read runtime vehicle slots").into();
    };
    let saved_slots: Vec<u32> = build.slots.iter().map(|slot| slot.slot_hash).collect();
    if slots != saved_slots {
        return tr("Vehicle slot list changed; build was not applied").into();
    }
    let before = if require_current {
        crate::spawn::current_vehicle_mod_slot_states(g, vehicle, &slots)
    } else {
        crate::spawn::live_vehicle_mod_slot_states(g, vehicle, &slots)
    };
    let Some(before) = before else {
        return tr("Could not read current vehicle slots").into();
    };
    if before
        .iter()
        .any(|(_, state)| *state == crate::spawn::RuntimeModSlotState::Unknown)
    {
        return tr("Vehicle has unknown slot state; no changes made").into();
    }
    let original_loose_parts = current_parts
        .iter()
        .filter(|part| part.slot_hash.is_none_or(|slot| !slots.contains(&slot)))
        .map(|part| part.item_hash)
        .collect::<Vec<_>>();
    // Older v1 records had no kit identity or loose-part list. An empty legacy list means
    // unknown, so preserve the target's existing un-slotted items for those records.
    let has_loose_part_snapshot = build.kit_hash.is_some() || !build.loose_parts.is_empty();
    let saved_dirt = match build.dirt_bits {
        Some(bits) => match crate::player::vehicle_dirt_from_bits(bits) {
            Some(value) => Some(value),
            None => return tr("Saved vehicle dirt value is invalid").into(),
        },
        None => None,
    };
    let original_dirt = if saved_dirt.is_some() {
        match crate::player::vehicle_dirt_level(g, vehicle) {
            Some(value) => Some(value),
            None => return tr("Could not read vehicle dirt").into(),
        }
    } else {
        None
    };
    for saved in &build.slots {
        if let Some(item_hash) = saved.item_hash {
            if crate::spawn::runtime_vehicle_slot_contains(g, vehicle, saved.slot_hash, item_hash)
                != Some(true)
            {
                return format!(
                    "{} 0x{:08X} {}",
                    tr("Saved part unavailable for slot"),
                    saved.slot_hash,
                    tr("No changes made")
                );
            }
        }
    }
    for saved in &build.slots {
        if !crate::spawn::vehicle_target_matches(
            g,
            vehicle,
            model_hash,
            vehicle_identity,
            require_current,
        ) {
            return tr("Current vehicle changed; stopped applying build").into();
        }
        let current = if require_current {
            crate::spawn::current_vehicle_mod_slot_state(g, vehicle, saved.slot_hash)
        } else {
            crate::spawn::live_vehicle_mod_slot_state(g, vehicle, saved.slot_hash)
        };
        let wanted = saved.item_hash.map_or(
            crate::spawn::RuntimeModSlotState::Empty,
            crate::spawn::RuntimeModSlotState::Item,
        );
        if current == Some(wanted) {
            continue;
        }
        let changed = match saved.item_hash {
            None => crate::spawn::clear_slot(g, vehicle, saved.slot_hash) > 0,
            Some(item_hash) => {
                let part = crate::spawn::InstalledPart {
                    item_hash,
                    slot_hash: Some(saved.slot_hash),
                };
                let outcome = if require_current {
                    crate::spawn::fit_runtime_part(g, vehicle, model_hash, part)
                } else {
                    crate::spawn::fit_runtime_part_for_live_vehicle(g, vehicle, model_hash, part)
                };
                matches!(
                    outcome,
                    crate::spawn::RuntimePartFitOutcome::Installed
                        | crate::spawn::RuntimePartFitOutcome::AlreadyInstalled
                )
            }
        };
        let verified = changed
            && (if require_current {
                crate::spawn::current_vehicle_mod_slot_state(g, vehicle, saved.slot_hash)
            } else {
                crate::spawn::live_vehicle_mod_slot_state(g, vehicle, saved.slot_hash)
            }) == Some(wanted);
        if !verified {
            // Restore each slot touched before the first failure. This is best-effort because the
            // game can change vehicle state while an asynchronous mod application is pending.
            let previous: std::collections::HashMap<u32, Option<u32>> = before
                .iter()
                .map(|(slot, state)| {
                    let item = match state {
                        crate::spawn::RuntimeModSlotState::Empty => None,
                        crate::spawn::RuntimeModSlotState::Item(item) => Some(*item),
                        crate::spawn::RuntimeModSlotState::Unknown => None,
                    };
                    (*slot, item)
                })
                .collect();
            if !crate::spawn::vehicle_target_matches(
                g,
                vehicle,
                model_hash,
                vehicle_identity,
                require_current,
            ) {
                return tr("Vehicle changed; rollback skipped").into();
            }
            if has_loose_part_snapshot {
                let _ = crate::spawn::restore_runtime_loose_vehicle_parts(
                    g,
                    vehicle,
                    model_hash,
                    vehicle_identity,
                    require_current,
                    &slots,
                    current_kit_hash,
                    &original_loose_parts,
                );
            }
            for restore in build
                .slots
                .iter()
                .take_while(|slot| slot.slot_hash != saved.slot_hash)
                .chain(std::iter::once(saved))
            {
                match previous.get(&restore.slot_hash).copied().flatten() {
                    Some(item_hash) => {
                        let part = crate::spawn::InstalledPart {
                            item_hash,
                            slot_hash: Some(restore.slot_hash),
                        };
                        if require_current {
                            let _ = crate::spawn::fit_runtime_part(g, vehicle, model_hash, part);
                        } else {
                            let _ = crate::spawn::fit_runtime_part_for_live_vehicle(
                                g, vehicle, model_hash, part,
                            );
                        }
                    }
                    None => {
                        let _ = crate::spawn::clear_slot(g, vehicle, restore.slot_hash);
                    }
                }
            }
            if let Some(dirt) = original_dirt {
                let _ = crate::player::set_vehicle_dirt_level(g, vehicle, dirt);
            }
            return format!(
                "{} · {}",
                tr("Build apply failed"),
                tr("Rollback attempted")
            );
        }
    }
    if has_loose_part_snapshot
        && !crate::spawn::restore_runtime_loose_vehicle_parts(
            g,
            vehicle,
            model_hash,
            vehicle_identity,
            require_current,
            &slots,
            current_kit_hash,
            &build.loose_parts,
        )
    {
        if crate::spawn::vehicle_target_matches(
            g,
            vehicle,
            model_hash,
            vehicle_identity,
            require_current,
        ) {
            for (slot_hash, state) in &before {
                match state {
                    crate::spawn::RuntimeModSlotState::Item(item_hash) => {
                        let part = crate::spawn::InstalledPart {
                            item_hash: *item_hash,
                            slot_hash: Some(*slot_hash),
                        };
                        if require_current {
                            let _ = crate::spawn::fit_runtime_part(g, vehicle, model_hash, part);
                        } else {
                            let _ = crate::spawn::fit_runtime_part_for_live_vehicle(
                                g, vehicle, model_hash, part,
                            );
                        }
                    }
                    crate::spawn::RuntimeModSlotState::Empty => {
                        let _ = crate::spawn::clear_slot(g, vehicle, *slot_hash);
                    }
                    crate::spawn::RuntimeModSlotState::Unknown => {}
                }
            }
        }
        return format!(
            "{} · {}",
            tr("Build apply failed"),
            tr("Rollback attempted")
        );
    }
    if let Some(dirt) = saved_dirt {
        if !crate::spawn::vehicle_target_matches(
            g,
            vehicle,
            model_hash,
            vehicle_identity,
            require_current,
        ) {
            return tr("Current vehicle changed; stopped applying build").into();
        }
        if !crate::player::set_vehicle_dirt_level(g, vehicle, dirt) {
            if crate::spawn::vehicle_target_matches(
                g,
                vehicle,
                model_hash,
                vehicle_identity,
                require_current,
            ) {
                for (slot_hash, state) in &before {
                    match state {
                        crate::spawn::RuntimeModSlotState::Item(item_hash) => {
                            let part = crate::spawn::InstalledPart {
                                item_hash: *item_hash,
                                slot_hash: Some(*slot_hash),
                            };
                            if require_current {
                                let _ =
                                    crate::spawn::fit_runtime_part(g, vehicle, model_hash, part);
                            } else {
                                let _ = crate::spawn::fit_runtime_part_for_live_vehicle(
                                    g, vehicle, model_hash, part,
                                );
                            }
                        }
                        crate::spawn::RuntimeModSlotState::Empty => {
                            let _ = crate::spawn::clear_slot(g, vehicle, *slot_hash);
                        }
                        crate::spawn::RuntimeModSlotState::Unknown => {}
                    }
                }
                if has_loose_part_snapshot {
                    let _ = crate::spawn::restore_runtime_loose_vehicle_parts(
                        g,
                        vehicle,
                        model_hash,
                        vehicle_identity,
                        require_current,
                        &slots,
                        current_kit_hash,
                        &original_loose_parts,
                    );
                }
                if let Some(original) = original_dirt {
                    let _ = crate::player::set_vehicle_dirt_level(g, vehicle, original);
                }
            }
            return format!(
                "{} · {}",
                tr("Build apply failed"),
                tr("Rollback attempted")
            );
        }
    }
    let preset_status = build.preset_hash.map_or_else(
        || tr("Preset identity is not available").to_owned(),
        |preset| format!("preset 0x{preset:08X}"),
    );
    format!(
        "{} · {} · {}",
        tr("Applied saved vehicle build"),
        build.name,
        preset_status
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VehicleBuildActivation {
    ApplyCurrent,
    SpawnSaved,
}

fn vehicle_build_activation(right: bool) -> VehicleBuildActivation {
    if right {
        VehicleBuildActivation::SpawnSaved
    } else {
        VehicleBuildActivation::ApplyCurrent
    }
}

fn spawn_saved_vehicle_build(g: &Game, build: &crate::vehicle_builds::VehicleBuild) -> String {
    let Some(model) = crate::spawn::model_by_hash(g, build.model_hash) else {
        return tr("Saved build model unavailable in this game build").into();
    };
    let size = crate::spawn::model_size(g, model).unwrap_or(1.0);
    let outcome = spawn_entry_outcome_with_preset(
        g,
        Kind::Vehicle,
        &build.name,
        build.model_hash,
        size,
        build.preset_hash,
    );
    let Some(vehicle) = outcome.vehicle else {
        return outcome.message;
    };

    let result = apply_vehicle_build_to_vehicle(g, vehicle, build, false);
    append_spawn_policy(g, vehicle, format!("{} · {result}", outcome.message))
}

fn full_upgrade_from_runtime(g: &Game) -> String {
    let Some(vehicle) = crate::spawn::current_player_vehicle(g) else {
        return tr("Get in a vehicle first").into();
    };
    let Some(model_hash) = crate::spawn::vehicle_model_hash(vehicle) else {
        return tr("Could not read vehicle model").into();
    };
    let Some(slots) = crate::spawn::runtime_vehicle_slot_hashes(g, vehicle) else {
        return tr("Runtime vehicle slots unavailable").into();
    };
    let Some(parts) = crate::spawn::runtime_vehicle_parts(g, vehicle) else {
        return tr("Runtime vehicle parts unavailable").into();
    };
    let plan = crate::spawn::unambiguous_performance_upgrade_plan(&slots, &parts);
    if plan.is_empty() {
        return tr("No unambiguous runtime performance upgrades found").into();
    }
    let plan_slots: Vec<u32> = plan.iter().filter_map(|part| part.slot_hash).collect();
    let Some(before) = crate::spawn::current_vehicle_mod_slot_states(g, vehicle, &plan_slots)
    else {
        return tr("Could not preflight vehicle performance slots").into();
    };
    if before
        .iter()
        .any(|(_, state)| *state == crate::spawn::RuntimeModSlotState::Unknown)
    {
        return tr("Vehicle performance slot state is unknown").into();
    }
    let Some(vehicle_identity) = crate::spawn::vehicle_handle_identity(g, vehicle) else {
        return tr("Could not identify current vehicle").into();
    };

    let mut already = 0usize;
    let mut installed = 0usize;
    for (index, part) in plan.iter().copied().enumerate() {
        let Some(slot_hash) = part.slot_hash else {
            continue;
        };
        if before.iter().any(|(slot, state)| {
            *slot == slot_hash && *state == crate::spawn::RuntimeModSlotState::Item(part.item_hash)
        }) {
            already += 1;
            continue;
        }
        let vehicle_still_matches = || {
            crate::spawn::current_player_vehicle(g) == Some(vehicle)
                && crate::spawn::vehicle_model_hash(vehicle) == Some(model_hash)
                && crate::spawn::vehicle_handle_identity(g, vehicle) == Some(vehicle_identity)
        };
        let rollback = || {
            if !vehicle_still_matches() {
                return false;
            }
            let mut restored = true;
            for touched in plan.iter().take(index + 1) {
                let Some(touched_slot) = touched.slot_hash else {
                    continue;
                };
                let old = before
                    .iter()
                    .find(|(known_slot, _)| *known_slot == touched_slot)
                    .map(|(_, state)| *state);
                let did_restore = match old {
                    Some(crate::spawn::RuntimeModSlotState::Empty) => {
                        crate::spawn::clear_slot(g, vehicle, touched_slot) > 0
                            || crate::spawn::current_vehicle_mod_slot_state(
                                g,
                                vehicle,
                                touched_slot,
                            ) == Some(crate::spawn::RuntimeModSlotState::Empty)
                    }
                    Some(crate::spawn::RuntimeModSlotState::Item(old_item)) => {
                        let old_part = crate::spawn::InstalledPart {
                            item_hash: old_item,
                            slot_hash: Some(touched_slot),
                        };
                        matches!(
                            crate::spawn::fit_runtime_part(g, vehicle, model_hash, old_part),
                            crate::spawn::RuntimePartFitOutcome::Installed
                                | crate::spawn::RuntimePartFitOutcome::AlreadyInstalled
                        )
                    }
                    Some(crate::spawn::RuntimeModSlotState::Unknown) | None => false,
                };
                restored &= did_restore
                    && crate::spawn::current_vehicle_mod_slot_state(g, vehicle, touched_slot)
                        == old;
            }
            restored
        };
        if !vehicle_still_matches() {
            return format!(
                "{}: {installed} applied, {already} already set; rollback skipped because the current vehicle changed",
                tr("Full Upgrade stopped")
            );
        }
        match crate::spawn::fit_runtime_part(g, vehicle, model_hash, part) {
            crate::spawn::RuntimePartFitOutcome::Installed
            | crate::spawn::RuntimePartFitOutcome::AlreadyInstalled => {}
            outcome => {
                let restored = rollback();
                return format!(
                    "{}: {installed} applied, {already} already set ({outcome:?}); {}",
                    tr("Full Upgrade stopped"),
                    if restored {
                        tr("Rollback verified")
                    } else {
                        tr("Full Upgrade rollback incomplete")
                    },
                );
            }
        }
        if crate::spawn::current_vehicle_mod_slot_state(g, vehicle, slot_hash)
            != Some(crate::spawn::RuntimeModSlotState::Item(part.item_hash))
        {
            let restored = rollback();
            return format!(
                "{}: {installed} applied, {already} already set; {}",
                tr("Full Upgrade readback failed"),
                if restored {
                    tr("Rollback verified")
                } else {
                    tr("Full Upgrade rollback incomplete")
                }
            );
        }
        installed += 1;
    }
    format!(
        "{}: {installed} applied, {already} already set; ambiguous stages skipped",
        tr("Runtime Full Upgrade")
    )
}

pub(crate) fn run_action(g: &Game, i: usize) -> String {
    let _ = crate::newtags::mark_action_seen(i);
    if i == KEEP_WEATHER_ACTION {
        let enabled = crate::keep_weather::toggle();
        crate::settings::save();
        return format!(
            "{}: {}",
            tr("Keep This Weather"),
            if enabled { tr("on") } else { tr("off") }
        );
    }
    if i == CLEAN_RECORDING_ACTION {
        return format!(
            "{}: {}",
            tr("Clean Recording"),
            if toggle_clean_recording() {
                tr("on")
            } else {
                tr("off")
            }
        );
    }
    if i == HOLIDAY_SNOW_ACTION {
        return format!(
            "{}: {}",
            tr("Banner snow"),
            if crate::holiday::toggle_animation() {
                tr("on")
            } else {
                tr("off")
            }
        );
    }
    if i == THEME_CYCLE_ACTION {
        return format!("{}: {}", tr("Theme"), cycle_theme(true));
    }
    if i == THEME_RELOAD_ACTION {
        let active = crate::theme::active_id();
        let count = reload_themes();
        load_theme_selection(Some(&active));
        crate::settings::save();
        return format!("{} ({count})", tr("Themes reloaded"));
    }
    if i == SAVE_VEHICLE_BUILD_ACTION {
        let Some(build) = capture_vehicle_build(g) else {
            return tr("Could not capture vehicle slots").into();
        };
        let mut number = crate::vehicle_build_store::snapshot().builds.len() + 1;
        let mut build = build;
        loop {
            build.name = format!("Vehicle Build {number}");
            match crate::vehicle_build_store::save(build.clone()) {
                Ok(index) => {
                    return format!(
                        "{}: {} · {}",
                        tr("Saved partial vehicle build"),
                        build.name,
                        index + 1
                    );
                }
                Err(error) if error.contains("DuplicateName") => number += 1,
                Err(error) => return format!("{}: {error}", tr("Save failed")),
            }
        }
    }
    if i == EXPAND_VEHICLE_BUILDS_ACTION {
        return crate::vehicle_build_store::expand().map_or_else(
            |error| format!("{}: {error}", tr("Could not expand build slots")),
            |capacity| format!("{}: {capacity}", tr("Vehicle build capacity")),
        );
    }
    if i == FULL_UPGRADE_RUNTIME_ACTION {
        return full_upgrade_from_runtime(g);
    }
    if i == FREECAM_FOV_ACTION {
        return crate::toggles::step_cam_fov(true);
    }
    if i == WEATHER_FIX_ACTION {
        return format!(
            "{}: {}",
            tr("Fix Game Weather"),
            if crate::weatherfix::toggle() {
                tr("on")
            } else {
                tr("off")
            }
        );
    }
    if i == WEATHER_SEASON_ACTION {
        return crate::weatherfix::step_season_pick(true);
    }
    if i == WEATHER_LET_GO_ACTION {
        return format!(
            "{}: {}",
            tr("Let Go of Stuck Weather"),
            if crate::weatherfix::toggle_let_go() {
                tr("on")
            } else {
                tr("off")
            }
        );
    }
    if i == WEATHER_TIMED_ACTION {
        return format!(
            "{}: {}",
            tr("Timed Weather Ends Properly"),
            if crate::weatherfix::toggle_timed_fix() {
                tr("on")
            } else {
                tr("off")
            }
        );
    }
    if i == WEATHER_LET_GO_NOW_ACTION {
        return crate::weatherfix::let_go_now(g);
    }
    if i == crate::newtags::NEW_TAGS_ACTION {
        return format!(
            "{}: {}",
            tr("NEW Tags"),
            if crate::newtags::toggle() {
                tr("on")
            } else {
                tr("off")
            }
        );
    }
    if i == crate::newtags::MARK_ALL_ACTION {
        let count = crate::newtags::mark_all_seen();
        return format!("{} ({count})", tr("All NEW tags marked as seen"));
    }
    if i == CLEAR_HEAT_ACTION {
        return crate::heat::clear_heat(g);
    }
    if i == CLEAR_IDENTIFICATION_ACTION {
        return crate::heat::clear_identification(g);
    }
    if i == CLOTHING_ICON_ACTION {
        return crate::heat::toggle_icon(g, 0);
    }
    if i == APPEARANCE_ICON_ACTION {
        return crate::heat::toggle_icon(g, 1);
    }
    if i == VEHICLE_ICON_ACTION {
        return crate::heat::toggle_icon(g, 2);
    }
    if i == ENGINE_POWER_ACTION {
        return crate::car::step_engine_power(true);
    }
    if i == TOP_SPEED_BOOST_ACTION {
        return crate::car::step_top_speed(true);
    }
    if i == BRAKE_POWER_ACTION {
        return crate::car::step_brake_power(true);
    }
    if i == GRIP_ACTION {
        return crate::car::step_grip(true);
    }
    if i == VEHICLE_JUMP_ACTION {
        return crate::car::vehicle_jump();
    }
    if i == VEHICLE_JUMP_HEIGHT_ACTION {
        return crate::car::step_vehicle_jump_height(true);
    }
    if i == SUPER_JUMP_ACTION {
        return format!(
            "{} {}",
            tr("Super Jump"),
            if crate::superjump::toggle() {
                tr("on")
            } else {
                tr("off")
            }
        );
    }
    if i == SUPER_JUMP_HEIGHT_ACTION {
        return crate::superjump::step_height(true);
    }
    if i == SUPER_JUMP_FORWARD_ACTION {
        return format!(
            "{}: {}",
            tr("Jump Forward (45°)"),
            if crate::superjump::toggle_forward() {
                tr("on")
            } else {
                tr("off")
            }
        );
    }
    #[cfg(feature = "experiments")]
    if i == SUPER_JUMP_EXPLOSIVE_ACTION {
        return format!(
            "{}: {}",
            tr("Explosive Landing"),
            if crate::superjump::toggle_explosive_landing() {
                tr("on")
            } else {
                tr("off")
            }
        );
    }
    if i == VEHICLE_JUMP_KEY_ACTION {
        return if crate::hotkey::begin_capture(VEHICLE_JUMP_ACTION) {
            tr("Press a key to bind. Esc cancels. Backspace clears.").into()
        } else {
            String::new()
        };
    }
    if (crate::hotkey::WAYPOINT_PAD_ACTION..=crate::hotkey::VEHICLE_JUMP_PAD_ACTION).contains(&i) {
        let action = match i {
            crate::hotkey::WAYPOINT_PAD_ACTION => crate::hotkey::WAYPOINT_ACTION,
            crate::hotkey::UNDO_TELEPORT_PAD_ACTION => crate::hotkey::UNDO_TELEPORT_ACTION,
            crate::hotkey::AUTODRIVE_WAYPOINT_PAD_ACTION => {
                crate::hotkey::AUTODRIVE_WAYPOINT_ACTION
            }
            _ => VEHICLE_JUMP_ACTION,
        };
        return crate::hotkey::step_action_pad(action, true);
    }
    if (crate::hotkey::WAYPOINT_ACTION..=crate::hotkey::AUTODRIVE_WAYPOINT_ACTION).contains(&i) {
        return if crate::hotkey::begin_capture(i) {
            tr("Press a key to bind. Esc cancels. Backspace clears.").into()
        } else {
            String::new()
        };
    }
    if i == FIX_VEHICLE_TYRES_ACTION {
        return match crate::spawn::current_player_vehicle(g) {
            Some(v) => match crate::player::fix_tyres(g, v) {
                crate::player::FixTyresOutcome::Fixed => {
                    "vehicle tyres fixed (native calls completed)".into()
                }
                crate::player::FixTyresOutcome::NativeUnavailable { tyre } => {
                    format!("tyre fix native unavailable at index {tyre}")
                }
                crate::player::FixTyresOutcome::ScriptThreadUnavailable => {
                    "could not run tyre repair on the game script thread".into()
                }
            },
            None => "get in a vehicle first".into(),
        };
    }
    if i == NITROUS_PART_ACTION {
        return toggle_nitrous_part(g);
    }
    if i == 229 {
        return "Modified edition (9 Dec 2026): prone by Zyder. WorldSmith by worldsmithh.".into();
    }
    if i == 240 {
        return crate::input::step(true);
    }
    if (241..=crate::gaps::LAST).contains(&i) {
        return crate::gaps::dispatch(g, i);
    }
    if i == 98 {
        return crate::lang::step(true);
    }
    match i {
        300 => return crate::character_editor::step_size(true),
        346 => return crate::character_editor::step_arm_length(true),
        301 => return crate::character_editor::step_macro_fat(true),
        302 => return crate::character_editor::step_macro_muscle(true),
        303 => return crate::character_editor::toggle_compare(),
        304 => return crate::character_editor::randomize_body(),
        305 => return crate::character_editor::randomize_face(),
        306 => return crate::character_editor::reset_body(),
        307 => return crate::character_editor::reset_face(),
        308 => return crate::character_editor::reset_all(),
        309 => return "Credits: Chiev VI, Modmee, KLVS & Z-ROX, SixNG".into(),
        k @ 310..=345 => return crate::character_editor::step_body(k - 310, true),
        k @ 360..=389 => return crate::character_editor::step_face(k - 360, true),
        k @ 400..=404 => return crate::character_editor::save_slot(k - 400),
        k @ 410..=414 => return crate::character_editor::load_slot(k - 410),
        420 => return crate::car::step_ap_mode(true),
        421 => return crate::car::step_ap_style(true),
        422 => return crate::car::step_ap_speed(true),
        423 => return crate::car::step_ap_driver(true),
        434 => return crate::car::siren(g),
        435 => return crate::car::dash(),
        436 => return crate::car::side_jump(),
        440 => return crate::outfit::refresh_runtime_wardrobe(g),
        442 => return crate::outfit::copy_nearby_outfit(g),
        443 => return crate::outfit::restore_copied_outfit(g),
        454 => {
            let on = !crate::spawn::SPAWN_INSIDE.fetch_xor(true, Ordering::Relaxed);
            crate::settings::save();
            return format!(
                "{} {}",
                tr("Spawn inside"),
                if on { tr("on") } else { tr("off") }
            );
        }
        455 => {
            let on = !crate::spawn::REMOVE_TRACKER_ON_SPAWN.fetch_xor(true, Ordering::Relaxed);
            crate::settings::save();
            return format!(
                "{} {}",
                tr("Remove trackers on spawn"),
                if on { tr("on") } else { tr("off") }
            );
        }
        456 => {
            let on = !crate::spawn::REPLACE_PREVIOUS.fetch_xor(true, Ordering::Relaxed);
            crate::settings::save();
            return format!(
                "{} {}",
                tr("Replace previous spawned vehicles"),
                if on { tr("on") } else { tr("off") }
            );
        }
        457 | 458 => {
            let value = crate::spawn::step_spawn_limit(i == 458);
            crate::settings::save();
            return format!("{}: {value}", tr("Spawn limit"));
        }
        k @ 437..=439 => return paint_rgb_channel(g, k - 437, true),
        k @ 460..=462 => return paint_rgb_channel(g, k - 457, true),
        PRIMARY_PAINT_PRESET_ACTION => return step_paint_preset(g, true),
        APPLY_PAINT_ACTION => return apply_vehicle_paint(g, true, true),
        SECONDARY_PAINT_FROM_PRIMARY_ACTION => {
            for channel in 0..3 {
                PAINT_RGB[channel + 3].store(
                    PAINT_RGB[channel].load(Ordering::Relaxed),
                    Ordering::Relaxed,
                );
            }
            return apply_vehicle_paint(g, false, true);
        }
        RESTORE_ORIGINAL_PAINT_ACTION => return restore_original_vehicle_paint(g),
        LIVE_PAINT_ACTION => return toggle_live_paint(),
        431 => {
            let g = *g;
            return crate::anim::stop(&g);
        }
        432 => return crate::anim::cycle_target(),
        433 => {
            let g = *g;
            return crate::anim::replay(&g);
        }
        _ => {}
    }
    let Some((ped, p, f)) = me(g) else {
        return "no player".into();
    };
    match i {
        t @ (105 | 106) => crate::toggles::cycle_level(t - 105),
        143 => crate::toggles::step_vignette(true),
        145 => crate::toggles::step_focus_slow(true),
        #[cfg(feature = "skills")]
        200 => crate::progress::read_current(g),
        #[cfg(feature = "skills")]
        205 => crate::progress::apply_ranks(),
        #[cfg(feature = "skills")]
        209 => crate::progress::apply_gym(g),
        #[cfg(feature = "skills")]
        210 => crate::progress::max_all(g),
        #[cfg(feature = "skills")]
        k @ 201..=204 => crate::progress::step(k - 201, true),
        #[cfg(feature = "skills")]
        k @ 206..=208 => crate::progress::step(k - 202, true),
        220 => format!(
            "{} {}",
            tr("Prone"),
            if crate::prone::toggle() {
                tr("on")
            } else {
                tr("off")
            }
        ),
        221 => format!(
            "{} {}",
            tr("Weapons while prone (experimental)"),
            if crate::prone::toggle_weapons() {
                tr("on")
            } else {
                tr("off")
            }
        ),
        222 => format!(
            "{}: {}",
            tr("Prone on controller"),
            crate::prone::step_pad(true)
        ),
        230 => format!(
            "{}: {}",
            tr("Prone: way down"),
            crate::prone::step_way(true)
        ),
        231 => format!("{}: {}", tr("Prone: way up"), crate::prone::step_up(true)),
        232 => format!(
            "{}: {}",
            tr("Hold fire while moving"),
            if crate::prone::toggle_hold_fire() {
                "on"
            } else {
                "off"
            }
        ),
        #[cfg(feature = "experiments")]
        223 => crate::dive::try_it(g),
        #[cfg(feature = "experiments")]
        224 => crate::scene::play(g),
        #[cfg(feature = "experiments")]
        225 => crate::scene::step_join(true),
        #[cfg(feature = "experiments")]
        226 => crate::scene::step_role(true),
        #[cfg(feature = "experiments")]
        227 => crate::scene::stop(),
        POPUPS_ROW => format!(
            "{} {}",
            tr("Pop-up messages"),
            if !NO_POPUPS.fetch_xor(true, Ordering::Relaxed) {
                tr("off")
            } else {
                tr("on")
            }
        ),
        t if t == TOGGLE + crate::toggles::JETPACK
            && !crate::toggles::is_on(crate::toggles::JETPACK)
            && crate::toggles::in_vehicle() =>
        {
            "get out of the car first".into()
        }
        459 => return crate::spawn::delete_last_spawned_vehicle(g),
        k if k == TOGGLE + 35 => format!(
            "{} ({}°): {}",
            tr(ROOT[35]),
            crate::toggles::cam_fov(),
            if crate::toggles::is_on(35) {
                "on"
            } else {
                "off"
            }
        ),
        k @ TOGGLE.. => format!(
            "{} {}",
            tr(crate::toggles::NAMES[k - TOGGLE]),
            if crate::toggles::toggle(k - TOGGLE) {
                tr("on")
            } else {
                tr("off")
            }
        ),
        40 => match crate::spawn::nearest_vehicle(g, 3.0) {
            Some(v) => {
                let base = g.base;
                let r = crate::scriptthread::call(move || {
                    use crate::scriptthread::native;
                    let h = crate::scriptthread::handle_of(base, v);
                    let locked = native(0xB0DB_962C_3798_02EB, &h).is_some_and(|r| r[0] as u32 > 1);
                    native(
                        0xF8A2_AA26_6908_7595,
                        &[h[0], h[1], if locked { 1 } else { 2 }],
                    );
                    native(0xB0DB_962C_3798_02EB, &h).map(|r| r[0] as u32)
                })
                .flatten();
                match r {
                    Some(s) => {
                        HERE.lock().unwrap().locked = s > 1;
                        if s > 1 {
                            format!("car locked ({s})")
                        } else {
                            format!("car unlocked ({s})")
                        }
                    }
                    None => "could not lock".into(),
                }
            }
            None => "get in or next to a car first".into(),
        },
        41 => crate::toggles::next_weather(),
        43 => crate::toggles::cycle_fly(),
        83 => crate::jiggle::cycle(g, 0),
        84 => crate::jiggle::cycle(g, 1),
        94..=96 => crate::body::step(i - 94, true),
        97 => crate::body::apply(g),
        85 => {
            crate::wallet::refresh(g);
            crate::wallet::BALANCES.lock().unwrap().clone()
        }
        86 => {
            static ARMED: Mutex<Option<std::time::Instant>> = Mutex::new(None);
            if !ARMED
                .lock()
                .unwrap()
                .take()
                .is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(3))
            {
                *ARMED.lock().unwrap() = Some(std::time::Instant::now());
                return "Press again to empty the bank (the money is gone for good)".into();
            }
            crate::wallet::empty_bank(g)
        }
        87 => crate::wanted::max_out(g, ped),
        88 => crate::people::copy_nearest(g),
        91 => {
            static ARMED: Mutex<Option<std::time::Instant>> = Mutex::new(None);
            if !ARMED
                .lock()
                .unwrap()
                .take()
                .is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(3))
            {
                *ARMED.lock().unwrap() = Some(std::time::Instant::now());
                return "Press again to unload worldsmith (back after a game restart)".into();
            }
            request_unload()
        }
        92 => format!("open the menu: {}", key_name(next_key(&KEY_OPEN, &KEY_ACT))),
        93 => format!(
            "act on a prompt: {}",
            key_name(next_key(&KEY_ACT, &KEY_OPEN))
        ),
        99 => format!("{}: {}", tr(ROOT[99]), crate::hotkey::step_pad(true)),
        89 => (0..crate::people::SAVED_COUNT)
            .map(crate::people::saved_label)
            .collect::<Vec<_>>()
            .join(" | "),
        67 => crate::car::engine(),
        68 => crate::car::lights(),
        69 => crate::car::doors(),
        70 => crate::car::hazards(),
        71 => crate::car::bring_mine(g),
        72 => crate::car::autopilot(g),
        73 => crate::world::kill_near(g),
        74 => crate::world::nuke(g),
        75 => crate::world::clear_area(g),
        76 => crate::swap::switch_lead(),
        77 => crate::swap::play_nearest(g),
        78 => crate::swap::back_to_me(),
        81 => crate::swap::play_as(g, QUICK_PICKS[1].1, "Vicki"),
        82 => crate::swap::play_as(g, QUICK_PICKS[0].1, "Mandy"),
        44 => crate::people::spawn(g),
        63 => crate::people::spawn_enemies(g),
        57 => crate::outfit::next_outfit(g),
        58 => crate::outfit::remove_piece(g),
        59 => crate::outfit::put_back(g),
        60 => crate::outfit::toggle(g),
        61 => crate::outfit::toggle_guards(g),
        46 => crate::people::cycle_count(),
        47 => crate::people::bodyguards(g),
        66 => crate::people::cycle_guard_count(),
        48 => crate::people::dismiss(g),
        49 => crate::people::give_weapons(g),
        51 => crate::character::armour(g),
        52 => crate::wanted::next_crime_tier(),
        53 => match crate::spawn::route_end(&crate::spawn::MISSION_GPS_SLOTS) {
            Some([x, y, _]) => teleport_xy(g, ped, x, y, "the mission objective"),
            None => "no mission route on the GPS".into(),
        },
        54 => crate::people::act_on_nearby(g),
        55 => crate::esp::cycle(),
        56 => crate::esp::cycle_range(),
        62 => crate::mission::skip(),
        42 => {
            let c = (CORNER.load(Ordering::Relaxed) + 1) % 4;
            CORNER.store(c, Ordering::Relaxed);
            format!("{}: {}", tr("Menu"), tr(CORNERS[c]))
        }
        3 => bring_nearest_vehicle(g, ped, p, f),
        23 => crate::wanted::clear_all(),
        24 => {
            let n = crate::wanted::level(g, ped).unwrap_or(0) + 1;
            if !crate::wanted::set_level(g, ped, n) {
                return "could not set the wanted level".into();
            }
            crate::nap(std::time::Duration::from_millis(500));
            match crate::wanted::level(g, ped).unwrap_or(0) {
                0 => "wanted level stays 0 (never wanted or police ignore me is on)".into(),
                now => format!("wanted level {now}"),
            }
        }
        25 => {
            let on = !crate::wanted::NEVER.load(std::sync::atomic::Ordering::Relaxed);
            crate::wanted::set_never(g, ped, on);
            format!("never wanted {}", if on { "on" } else { "off" })
        }
        26..=28 => {
            let f = [
                &crate::player::GOD,
                &crate::player::AMMO,
                &crate::player::STAMINA,
            ][i - 26];
            let on = !f.fetch_xor(true, std::sync::atomic::Ordering::Relaxed);
            match i {
                26 => crate::player::set_god(g, ped, on),
                27 => crate::player::set_ammo(g, ped, on),
                _ => crate::player::set_stamina(g, ped, on),
            }
            format!("{} {}", ROOT[i], if on { "on" } else { "off" })
        }
        29 => {
            let outcome = crate::player::heal(g, ped);
            if outcome.health_restored {
                format!("healed; {} vital(s) restored", outcome.vitals_restored)
            } else {
                "could not heal".into()
            }
        }
        30 => match crate::spawn::nearest_vehicle(g, 3.0) {
            Some(v) if crate::player::fix_car(g, v) => "car repaired".into(),
            _ => "get in or next to a car first".into(),
        },
        31 => time_of_day(g, true),
        32 => match crate::spawn::nearest_vehicle(g, 3.0) {
            Some(v) => match crate::spawn::clear_slot(g, v, crate::spawn::TRACKER_SLOT) {
                0 => "this car has no tracker".into(),
                _ => "tracker removed".into(),
            },
            None => "get in or next to a car first".into(),
        },
        22 => match crate::spawn::nearest_vehicle(g, 3.0) {
            Some(veh) => crate::garage::make_active(g, ped, veh)
                .unwrap_or_else(|e| format!("not made yours: {e}")),
            None => "get in a car first".into(),
        },
        4 => {
            crate::props::remove_last();
            "removed last spawn".into()
        }
        5 | 6 => {
            let (e, car) = carried(g, ped);
            let p = if car {
                crate::game::world_position(e).unwrap_or(p)
            } else {
                p
            };
            let to = if i == 5 {
                [p[0] + f[0] * 50.0, p[1] + f[1] * 50.0, p[2]]
            } else {
                [p[0], p[1], p[2] + 20.0]
            };
            if !crate::spawn::teleport(g, e, to) {
                return "teleport failed".into();
            }
            if car && i == 5 {
                crate::scriptthread::entity_cmd(
                    g.base,
                    e,
                    crate::scriptthread::SET_VEHICLE_ON_GROUND_PROPERLY,
                    &[0, 0, 0],
                );
            }
            format!("{}{}", ROOT[i], if car { ", with your car" } else { "" })
        }
        80 => {
            static ARMED: Mutex<Option<std::time::Instant>> = Mutex::new(None);
            let armed = ARMED
                .lock()
                .unwrap()
                .take()
                .is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(3));
            if !armed {
                *ARMED.lock().unwrap() = Some(std::time::Instant::now());
                return "Press again to reset everything".into();
            }
            crate::settings::reset_all(g)
        }
        7 => (0..crate::positions::COUNT)
            .map(crate::positions::label)
            .collect::<Vec<_>>()
            .join(" | "),
        9 => teleport_waypoint(g, ped),
        10 => match crate::spawn::LAST_VEHICLE.load(std::sync::atomic::Ordering::Relaxed) {
            0 => "no vehicle spawned yet".into(),
            v if crate::spawn::seat_driver(g, ped, v) => "in the driver's seat".into(),
            _ => "could not seat the player".into(),
        },
        11 => {
            let (removed, preserved) = crate::spawn::delete_spawned_vehicles(g);
            format!(
                "removed {removed} spawned vehicles; preserved {preserved} occupied, owned, or unverifiable vehicles"
            )
        }
        12 => dirt_colour(g, true),
        13 => {
            let n = crate::wallet::fill_amount();
            if crate::spawn::give_cash(g, ped, n) {
                format!("wallet: +${n}")
            } else {
                "the wallet is already full".into()
            }
        }
        64 => quick_pick(true),
        90 if !crate::outfit::active() => "you are dressed".into(),
        90 => crate::outfit::toggle(g),
        36..=39 => {
            if !crate::toggles::in_vehicle() {
                return "get in a car first".into();
            }
            let before = if i == 38 {
                crate::toggles::fuel()
            } else {
                None
            };
            crate::toggles::once(
                [
                    crate::toggles::FLIP,
                    crate::toggles::BOOST,
                    crate::toggles::REFUEL,
                    crate::toggles::FILTHY,
                ][i - 36],
            );
            if let Some(before) = before {
                crate::nap(std::time::Duration::from_millis(300));
                return crate::toggles::fuel().map_or("tank full".into(), |f| {
                    format!("tank {} -> {f}", before.split(" /").next().unwrap_or(""))
                });
            }
            ["flipped", "boost!", "tank full", "as filthy as it gets"][i - 36].into()
        }
        35 => match crate::spawn::fill_bank(g, ped) {
            Ok((a, b)) if b > a => format!("bank ${a} -> ${b}"),
            Ok((a, _)) => format!("the bank is full (${a})"),
            Err(e) => e,
        },
        14 => {
            let Some(v) = crate::spawn::current_player_vehicle(g) else {
                return tr("Get in a vehicle first").into();
            };
            let Some(model_hash) = crate::spawn::vehicle_model_hash(v) else {
                return tr("Could not change vehicle paint").into();
            };
            if let Err(message) = remember_original_vehicle_paint(g, v, model_hash) {
                return tr(message).into();
            }
            crate::spawn::set_paint(g, v, None)
                .map_or("could not paint".into(), |h| format!("paint {h:#x}"))
        }
        15 => {
            let v = crate::spawn::nearest_vehicle(g, 3.0).unwrap_or_else(|| {
                crate::spawn::LAST_VEHICLE.load(std::sync::atomic::Ordering::Relaxed)
            });
            if v == 0 {
                return "no vehicle".into();
            }
            crate::spawn::set_finish(g, v, None).map_or("could not change finish".into(), |h| {
                format!("finish {h:#x}")
            })
        }
        16 => {
            static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let v = crate::spawn::LAST_VEHICLE.load(std::sync::atomic::Ordering::Relaxed);
            if !crate::spawn::is_live_vehicle(g, v) {
                return "no vehicle spawned yet".into();
            }
            let Some(hash) = crate::spawn::vehicle_model_hash(v) else {
                return "no vehicle spawned yet".into();
            };
            let presets = crate::spawn::presets_of(g, hash);
            if presets.is_empty() {
                return "this model has no variation presets".into();
            }
            let i = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % presets.len();
            let outcome = spawn_entry_outcome_with_preset(
                g,
                Kind::Vehicle,
                "variant",
                hash,
                5.0,
                Some(presets[i]),
            );
            let Some(new) = outcome.vehicle else {
                return format!(
                    "variant {}/{} ({:#x}): {}",
                    i + 1,
                    presets.len(),
                    presets[i],
                    outcome.message
                );
            };
            let message = append_spawn_policy(g, new, outcome.message);
            format!(
                "variant {}/{} ({:#x}): {message}",
                i + 1,
                presets.len(),
                presets[i]
            )
        }
        17 => {
            static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let v = crate::spawn::LAST_VEHICLE.load(std::sync::atomic::Ordering::Relaxed);
            if !crate::spawn::is_live_vehicle(g, v) {
                return "no vehicle spawned yet".into();
            }
            let Some(hash) = crate::spawn::vehicle_model_hash(v) else {
                return "no vehicle spawned yet".into();
            };
            let parts = crate::spawn::parts_of(g, hash);
            if parts.is_empty() {
                return "this model has no part presets".into();
            }
            let i = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % parts.len();
            let whole = crate::spawn::LAST_PRESET.load(std::sync::atomic::Ordering::Relaxed);
            crate::spawn::PRESET.store(whole, std::sync::atomic::Ordering::Relaxed);
            crate::spawn::HOLDER_SET
                .lock()
                .unwrap()
                .push((2, 0xffff_ffff_0000_0000 | u64::from(parts[i])));
            let outcome = spawn_entry_outcome(g, Kind::Vehicle, "upgrade", hash, 5.0);
            let Some(new) = outcome.vehicle else {
                crate::spawn::PRESET.store(0, Ordering::Relaxed);
                crate::spawn::HOLDER_SET.lock().unwrap().clear();
                return format!(
                    "upgrade {}/{} ({:#x}): {}",
                    i + 1,
                    parts.len(),
                    parts[i],
                    outcome.message
                );
            };
            let message = append_spawn_policy(g, new, outcome.message);
            format!(
                "upgrade {}/{} ({:#x}): {message}",
                i + 1,
                parts.len(),
                parts[i]
            )
        }
        18 => {
            static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let v = crate::spawn::LAST_VEHICLE.load(std::sync::atomic::Ordering::Relaxed);
            if !crate::spawn::is_live_vehicle(g, v) {
                return "no vehicle spawned yet".into();
            }
            let Some(hash) = crate::spawn::vehicle_model_hash(v) else {
                return "no vehicle spawned yet".into();
            };
            let list = crate::spawn::unique_variants(g, hash);
            if list.is_empty() {
                return "no unique variants listed for this model".into();
            }
            let i = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % list.len();
            let (name, item, preset) = &list[i];
            let outcome = if *preset {
                spawn_entry_outcome_with_preset(g, Kind::Vehicle, "variant", hash, 5.0, Some(*item))
            } else {
                spawn_entry_outcome(g, Kind::Vehicle, "variant", hash, 5.0)
            };
            let Some(new) = outcome.vehicle else {
                return format!("{name}: {}", outcome.message);
            };
            let applied = *preset || crate::spawn::install_item(g, new, *item);
            if !applied {
                return format!("{name}: could not install; previous spawn kept");
            }
            let tracker_ok = crate::spawn::remove_tracker_after_spawn(g, new);
            let mut message = outcome.message;
            if !tracker_ok {
                message.push_str("; tracker removal could not be confirmed");
            }
            let message = append_spawn_policy(g, new, message);
            format!("{name} ({}/{}): {message}", i + 1, list.len())
        }
        19 | 33 => match crate::spawn::nearest_vehicle(g, 6.0) {
            Some(v) => crate::spawn::randomize(g, v, i == 33),
            None => "no vehicle within 6 m".into(),
        },
        _ => String::new(),
    }
}

pub(crate) fn run_bound_action(g: &Game, action: usize) -> String {
    if let Some(section) = page_binding_section(action) {
        let mut m = MENU.lock().unwrap();
        let row = Row::Section(section);
        go_to(&mut m, parent(section), row.clone());
        m.open = true;
        OPEN.store(true, Ordering::Relaxed);
        let _ = activate(g, &mut m, row, false);
        rebuild(&mut m);
        m.status = tr(SECTIONS[section].0).into();
        return m.status.clone();
    }
    let (job, status) = {
        let mut m = MENU.lock().unwrap();
        let Some(section) = action_section(action) else {
            return tr("This row cannot be bound").into();
        };
        go_to(&mut m, Some(section), Row::Action(action));
        let job = activate(g, &mut m, Row::Action(action), false);
        if job.is_none() || crate::hotkey::capture_target() != 0 {
            m.open = true;
            OPEN.store(true, Ordering::Relaxed);
        }
        rebuild(&mut m);
        (job, m.status.clone())
    };
    job.map_or(status, |job| job())
}

fn step1(v: usize, n: usize, fwd: bool) -> usize {
    if fwd {
        v % n + 1
    } else if v <= 1 {
        n
    } else {
        v - 1
    }
}

fn step_rgb_channel(value: usize, forward: bool) -> usize {
    step1(value.min(255) + 1, 256, forward) - 1
}

const TIMES: [(i32, &str); 4] = [
    (7, "morning"),
    (12, "noon"),
    (19, "evening"),
    (0, "midnight"),
];
static TIME: AtomicUsize = AtomicUsize::new(0);

fn time_of_day(g: &Game, fwd: bool) -> String {
    let k = step1(TIME.load(Ordering::Relaxed), TIMES.len(), fwd);
    TIME.store(k, Ordering::Relaxed);
    let (h, name) = TIMES[k - 1];
    crate::player::set_time(g, h);
    format!("time: {name} ({h}:00)")
}

const DIRTS: [(&str, [f32; 3]); 6] = [
    ("red", [0.8, 0.02, 0.02]),
    ("blue", [0.02, 0.1, 0.8]),
    ("green", [0.05, 0.6, 0.08]),
    ("gold", [0.8, 0.55, 0.1]),
    ("white", [0.9, 0.9, 0.9]),
    ("black", [0.02, 0.02, 0.02]),
];
static DIRT: AtomicUsize = AtomicUsize::new(0);
static PAINT_RGB: [AtomicUsize; 6] = [
    AtomicUsize::new(200),
    AtomicUsize::new(20),
    AtomicUsize::new(20),
    AtomicUsize::new(12),
    AtomicUsize::new(12),
    AtomicUsize::new(14),
];
const PAINT_RGB_LABELS: [&str; 6] = [
    "Primary red",
    "Primary green",
    "Primary blue",
    "Secondary red",
    "Secondary green",
    "Secondary blue",
];
const PAINT_PRESETS: [(&str, [u8; 3]); 13] = [
    ("Crimson Red", [200, 20, 20]),
    ("Blaze Orange", [245, 100, 15]),
    ("Race Yellow", [245, 205, 25]),
    ("Lime Green", [110, 225, 40]),
    ("Racing Green", [15, 95, 40]),
    ("Electric Cyan", [25, 205, 235]),
    ("Ultra Blue", [20, 75, 225]),
    ("Royal Purple", [125, 35, 200]),
    ("Hot Pink", [245, 55, 155]),
    ("Pure White", [240, 240, 240]),
    ("Metallic Silver", [165, 170, 178]),
    ("Graphite", [48, 52, 58]),
    ("Midnight Black", [12, 12, 14]),
];
static PAINT_PRESET: AtomicUsize = AtomicUsize::new(0);
static LIVE_PAINT: AtomicBool = AtomicBool::new(true);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OriginalVehiclePaint {
    vehicle: u64,
    handle: [u64; 2],
    model_hash: u64,
    items: [u32; 4],
}

static ORIGINAL_VEHICLE_PAINT: Mutex<Option<OriginalVehiclePaint>> = Mutex::new(None);

fn paint_items_from_states(
    states: [Option<crate::spawn::RuntimeModSlotState>; 4],
) -> Option<[u32; 4]> {
    let mut items = [0; 4];
    for (index, state) in states.into_iter().enumerate() {
        items[index] = match state? {
            crate::spawn::RuntimeModSlotState::Empty => 0,
            crate::spawn::RuntimeModSlotState::Item(item_hash) => item_hash,
            crate::spawn::RuntimeModSlotState::Unknown => return None,
        };
    }
    Some(items)
}

fn read_current_vehicle_paint_slots(g: &Game, vehicle: u64) -> Option<[u32; 4]> {
    paint_items_from_states(
        crate::spawn::PAINT_SLOTS
            .map(|slot| crate::spawn::current_vehicle_mod_slot_state(g, vehicle, slot)),
    )
}

fn dirt_colour(g: &Game, fwd: bool) -> String {
    let v = crate::spawn::LAST_VEHICLE.load(Ordering::Relaxed);
    if v == 0 {
        return "no vehicle spawned yet".into();
    }
    let k = step1(DIRT.load(Ordering::Relaxed), DIRTS.len(), fwd);
    DIRT.store(k, Ordering::Relaxed);
    let (name, rgb) = DIRTS[k - 1];
    if crate::spawn::set_dirt_colour(g, v, rgb) {
        format!("dirt colour {name}")
    } else {
        "could not recolour".into()
    }
}

fn paint_candidate(g: &Game, secondary: bool, rgb: [u8; 3]) -> Result<(u32, u32), &'static str> {
    let slots: &[u32] = if secondary {
        &[
            crate::spawn::PAINT_SECONDARY_SLOT,
            crate::spawn::PAINT_SECONDARY_ALT_SLOT,
        ]
    } else {
        &[crate::spawn::PAINT_PRIMARY_SLOT]
    };
    let mut catalog_read = false;
    for &slot_hash in slots {
        let Some(colors) = crate::spawn::runtime_paint_colours_for_slot(g, slot_hash) else {
            continue;
        };
        catalog_read = true;
        if let Some((item_hash, _)) = crate::spawn::nearest_paint_item(&colors, rgb) {
            return Ok((slot_hash, item_hash));
        }
    }
    Err(if catalog_read {
        "No runtime paint found for this slot"
    } else {
        "Paint catalog unavailable"
    })
}

fn remember_original_vehicle_paint(
    g: &Game,
    vehicle: u64,
    model_hash: u64,
) -> Result<(), &'static str> {
    let handle = crate::spawn::vehicle_handle_identity(g, vehicle)
        .ok_or("Could not read original paint slots")?;
    let mut saved = ORIGINAL_VEHICLE_PAINT
        .lock()
        .map_err(|_| "Could not read original paint slots")?;
    if saved.is_some_and(|paint| {
        paint.vehicle == vehicle && paint.handle == handle && paint.model_hash == model_hash
    }) {
        return Ok(());
    }
    let items = read_current_vehicle_paint_slots(g, vehicle)
        .ok_or("Could not read original paint slots")?;
    if crate::spawn::vehicle_model_hash(vehicle) != Some(model_hash)
        || crate::spawn::vehicle_handle_identity(g, vehicle) != Some(handle)
    {
        return Err("Could not read original paint slots");
    }
    *saved = Some(OriginalVehiclePaint {
        vehicle,
        handle,
        model_hash,
        items,
    });
    Ok(())
}

fn fit_paint_item(g: &Game, vehicle: u64, model_hash: u64, slot_hash: u32, item_hash: u32) -> bool {
    let part = crate::spawn::InstalledPart {
        item_hash,
        slot_hash: Some(slot_hash),
    };
    match crate::spawn::fit_runtime_part(g, vehicle, model_hash, part) {
        crate::spawn::RuntimePartFitOutcome::Installed
        | crate::spawn::RuntimePartFitOutcome::AlreadyInstalled => true,
        crate::spawn::RuntimePartFitOutcome::NotCompatible => matches!(
            crate::spawn::fit_runtime_catalog_part(g, vehicle, model_hash, part),
            crate::spawn::RuntimePartFitOutcome::Installed
                | crate::spawn::RuntimePartFitOutcome::AlreadyInstalled,
        ),
        _ => false,
    }
}

fn apply_vehicle_paint(g: &Game, primary: bool, secondary: bool) -> String {
    let Some(vehicle) = crate::spawn::current_player_vehicle(g) else {
        return tr("Get in a vehicle first").into();
    };
    let Some(model_hash) = crate::spawn::vehicle_model_hash(vehicle) else {
        return tr("Could not change vehicle paint").into();
    };
    let rgb = |offset: usize| {
        std::array::from_fn(|channel| {
            u8::try_from(PAINT_RGB[offset + channel].load(Ordering::Relaxed).min(255))
                .unwrap_or(u8::MAX)
        })
    };
    let mut plans = Vec::new();
    if primary {
        match paint_candidate(g, false, rgb(0)) {
            Ok((slot, item)) => plans.push((slot, item)),
            Err(message) => return tr(message).into(),
        }
    }
    if secondary {
        match paint_candidate(g, true, rgb(3)) {
            Ok((slot, item)) => plans.push((slot, item)),
            Err(message) => return tr(message).into(),
        }
    }
    if plans.is_empty() {
        return String::new();
    }
    if remember_original_vehicle_paint(g, vehicle, model_hash).is_err() {
        return tr("Could not read original paint slots").into();
    }
    for (index, (slot, item)) in plans.iter().copied().enumerate() {
        if !fit_paint_item(g, vehicle, model_hash, slot, item) {
            return tr(if index > 0 {
                "Primary paint applied; secondary paint failed"
            } else {
                "Could not change vehicle paint"
            })
            .into();
        }
    }
    tr(match (primary, secondary) {
        (true, true) => "Primary and secondary paint applied",
        (true, false) => "Primary paint applied",
        (false, true) => "Secondary paint applied",
        (false, false) => "Could not change vehicle paint",
    })
    .into()
}

fn restore_original_vehicle_paint(g: &Game) -> String {
    let Some(vehicle) = crate::spawn::current_player_vehicle(g) else {
        return tr("Get in a vehicle first").into();
    };
    let Some(model_hash) = crate::spawn::vehicle_model_hash(vehicle) else {
        return tr("Could not change vehicle paint").into();
    };
    let Some(saved) = ORIGINAL_VEHICLE_PAINT.lock().ok().and_then(|paint| *paint) else {
        return tr("Original paint not captured for this vehicle").into();
    };
    if saved.vehicle != vehicle
        || saved.model_hash != model_hash
        || crate::spawn::vehicle_handle_identity(g, vehicle) != Some(saved.handle)
    {
        return tr("Get in the same vehicle to restore paint").into();
    }
    let Some(current) = read_current_vehicle_paint_slots(g, vehicle) else {
        return tr("Could not read original paint slots").into();
    };
    for (index, slot_hash) in crate::spawn::PAINT_SLOTS.iter().copied().enumerate() {
        if crate::spawn::vehicle_handle_identity(g, vehicle) != Some(saved.handle) {
            return tr("Could not fully restore original paint").into();
        }
        let original = saved.items[index];
        if original != 0
            && !crate::spawn::runtime_game_parts_for_slot(g, slot_hash)
                .is_some_and(|items| items.iter().any(|part| part.item_hash == original))
        {
            return tr("Original paint item is unavailable").into();
        }
    }
    for (index, slot_hash) in crate::spawn::PAINT_SLOTS.iter().copied().enumerate() {
        let original = saved.items[index];
        if current[index] == original {
            continue;
        }
        if original == 0 {
            if current[index] == 0 || !crate::spawn::remove_part(g, vehicle, current[index]) {
                return tr("Could not fully restore original paint").into();
            }
        } else if !fit_paint_item(g, vehicle, model_hash, slot_hash, original) {
            return tr("Could not fully restore original paint").into();
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(400));
    let Some(actual_items) = read_current_vehicle_paint_slots(g, vehicle) else {
        return tr("Could not fully restore original paint").into();
    };
    for (index, actual) in actual_items.into_iter().enumerate() {
        if actual != saved.items[index] {
            return tr("Could not fully restore original paint").into();
        }
    }
    tr("Original paint restored").into()
}

fn step_paint_preset(g: &Game, forward: bool) -> String {
    let index = step1(
        PAINT_PRESET.load(Ordering::Relaxed),
        PAINT_PRESETS.len(),
        forward,
    );
    PAINT_PRESET.store(index, Ordering::Relaxed);
    let (name, rgb) = PAINT_PRESETS[index - 1];
    for (channel, value) in rgb.into_iter().enumerate() {
        PAINT_RGB[channel].store(usize::from(value), Ordering::Relaxed);
    }
    if LIVE_PAINT.load(Ordering::Relaxed) {
        return apply_vehicle_paint(g, true, false);
    }
    format!("{}: {}", tr("Primary paint preset"), tr(name))
}

fn toggle_live_paint() -> String {
    let live = !LIVE_PAINT.fetch_xor(true, Ordering::Relaxed);
    format!(
        "{}: {}",
        tr("Live Paint"),
        if live { tr("on") } else { tr("off") }
    )
}

fn paint_rgb_channel(g: &Game, channel: usize, forward: bool) -> String {
    let (Some(value), Some(label)) = (PAINT_RGB.get(channel), PAINT_RGB_LABELS.get(channel)) else {
        return String::new();
    };
    let next = step_rgb_channel(value.load(Ordering::Relaxed), forward);
    value.store(next, Ordering::Relaxed);
    if LIVE_PAINT.load(Ordering::Relaxed) {
        apply_vehicle_paint(g, channel < 3, channel >= 3)
    } else {
        format!("{}: {next}", tr(label))
    }
}

fn quick_pick(fwd: bool) -> String {
    let k = step1(QUICK.load(Ordering::Relaxed), QUICK_PICKS.len(), fwd);
    QUICK.store(k, Ordering::Relaxed);
    let (name, key) = QUICK_PICKS[k - 1];
    crate::people::choose(key, name)
}

fn slider(i: usize) -> Option<(Option<usize>, usize)> {
    use crate::{esp, jiggle, people, toggles};
    let at = |v: usize, n: usize| Some((Some(v % n), n));
    let at1 = |v: usize, n: usize| Some((v.checked_sub(1), n));
    match i {
        FREECAM_FOV_ACTION => Some((Some(crate::toggles::cam_fov() - 10), 111)),
        THEME_CYCLE_ACTION => {
            let (index, count) = theme_index_and_count();
            Some((Some(index), count))
        }
        PANEL_OPACITY_ACTION => Some((
            Some((PANEL_OPACITY.load(Ordering::Relaxed).clamp(65, 100) - 65) / 5),
            8,
        )),
        MENU_FONT_ACTION => Some((
            Some(
                MENU_FONT
                    .load(Ordering::Relaxed)
                    .min(MENU_FONT_LABELS.len() - 1),
            ),
            MENU_FONT_LABELS.len(),
        )),
        43 => at(
            toggles::FLY_SPEED.load(Ordering::Relaxed) as usize,
            toggles::FLY.len(),
        ),
        t @ (105 | 106) => at(
            toggles::LEVEL[t - 105].load(Ordering::Relaxed) as usize,
            toggles::LEVELS.len(),
        ),
        143 => at(
            toggles::VIGNETTE.load(Ordering::Relaxed) as usize,
            toggles::VIGNETTES.len(),
        ),
        145 => at(
            toggles::FOCUS_SLOW.load(Ordering::Relaxed) as usize,
            toggles::FOCUS_SLOWS.len(),
        ),
        #[cfg(feature = "skills")]
        k @ 201..=204 => Some(crate::progress::slider(k - 201)),
        #[cfg(feature = "skills")]
        k @ 206..=208 => Some(crate::progress::slider(k - 202)),
        222 => at(crate::prone::pad_choice(), crate::prone::PADS.len()),
        230 => at(crate::prone::way_index(), crate::prone::WAY_COUNT),
        231 => at(crate::prone::up_index(), crate::prone::UP_COUNT),
        #[cfg(feature = "experiments")]
        223 => at(crate::dive::landing_choice(), 4),
        #[cfg(feature = "experiments")]
        224 => at(crate::scene::choice(), crate::scene::count()),
        #[cfg(feature = "experiments")]
        225 => at(crate::scene::join(), crate::scene::JOINS.len()),
        #[cfg(feature = "experiments")]
        226 => at(crate::scene::role(), crate::scene::ROLES.len()),
        41 => at(
            toggles::WEATHER.load(Ordering::Relaxed) as usize,
            toggles::WEATHER_COUNT,
        ),
        WEATHER_SEASON_ACTION => at(crate::weatherfix::season_pick(), 9),
        55 => at(esp::MODE.load(Ordering::Relaxed), esp::MODES.len()),
        56 => at(esp::RANGE.load(Ordering::Relaxed), 4),
        46 => at(people::COUNT.load(Ordering::Relaxed), people::COUNTS.len()),
        66 => at(
            people::GUARD_COUNT.load(Ordering::Relaxed),
            people::GUARD_SIZES.len(),
        ),
        83 | 84 => at(
            jiggle::LEVEL[i - 83].load(Ordering::Relaxed),
            jiggle::LEVELS[i - 83],
        ),
        94..=96 => Some(crate::body::slider(i - 94)),
        42 => at(CORNER.load(Ordering::Relaxed), CORNERS.len()),
        98 => Some((Some(crate::lang::slider().0), crate::lang::slider().1)),
        99 => at(
            crate::hotkey::pad_choice(),
            crate::hotkey::PAD_CHOICES.len(),
        ),
        52 => at(HERE.lock().unwrap().crime, 7),
        31 => at1(TIME.load(Ordering::Relaxed), TIMES.len()),
        12 => at1(DIRT.load(Ordering::Relaxed), DIRTS.len()),
        k @ 437..=439 => at(PAINT_RGB[k - 437].load(Ordering::Relaxed), 256),
        k @ 460..=462 => at(PAINT_RGB[k - 457].load(Ordering::Relaxed), 256),
        ENGINE_POWER_ACTION => at(
            crate::car::engine_power_index(),
            crate::car::ENGINE_POWER_LEVELS.len(),
        ),
        TOP_SPEED_BOOST_ACTION => at(crate::car::top_speed_percent(), 101),
        BRAKE_POWER_ACTION => at(
            crate::car::brake_power_index(),
            crate::car::BRAKE_POWER_LABELS.len(),
        ),
        GRIP_ACTION => at(crate::car::grip_index(), crate::car::GRIP_LEVELS.len()),
        VEHICLE_JUMP_HEIGHT_ACTION => at(
            crate::car::vehicle_jump_height_index(),
            crate::car::VEHICLE_JUMP_HEIGHTS.len(),
        ),
        crate::hotkey::WAYPOINT_PAD_ACTION => at(
            crate::hotkey::action_pad_choice(crate::hotkey::WAYPOINT_ACTION),
            crate::hotkey::PAD_CHOICES.len(),
        ),
        crate::hotkey::UNDO_TELEPORT_PAD_ACTION => at(
            crate::hotkey::action_pad_choice(crate::hotkey::UNDO_TELEPORT_ACTION),
            crate::hotkey::PAD_CHOICES.len(),
        ),
        crate::hotkey::AUTODRIVE_WAYPOINT_PAD_ACTION => at(
            crate::hotkey::action_pad_choice(crate::hotkey::AUTODRIVE_WAYPOINT_ACTION),
            crate::hotkey::PAD_CHOICES.len(),
        ),
        crate::hotkey::VEHICLE_JUMP_PAD_ACTION => at(
            crate::hotkey::action_pad_choice(VEHICLE_JUMP_ACTION),
            crate::hotkey::PAD_CHOICES.len(),
        ),
        SUPER_JUMP_HEIGHT_ACTION => at(crate::superjump::height_index(), 49),
        64 => at1(QUICK.load(Ordering::Relaxed), QUICK_PICKS.len()),
        300 => Some(crate::character_editor::size_slider()),
        346 => Some(crate::character_editor::arm_length_slider()),
        301 => Some(crate::character_editor::macro_fat_slider()),
        302 => Some(crate::character_editor::macro_muscle_slider()),
        k @ 310..=345 => Some(crate::character_editor::body_slider(k - 310)),
        k @ 360..=389 => Some(crate::character_editor::face_slider(k - 360)),
        420 => Some((
            Some(crate::car::ap_mode_index()),
            crate::car::AP_MODES.len(),
        )),
        421 => Some((
            Some(crate::car::ap_style_index()),
            crate::car::AP_STYLES.len(),
        )),
        422 => Some((
            Some(crate::car::ap_speed_index()),
            crate::car::AP_SPEEDS.len(),
        )),
        423 => Some((
            Some(crate::car::ap_driver_index()),
            crate::car::AP_DRIVERS.len(),
        )),
        240 => Some((Some(crate::input::choice()), crate::input::CHOICES.len())),
        k @ 241..=crate::gaps::LAST => crate::gaps::slider(k),
        _ => None,
    }
}

fn slide_back(g: &Game, i: usize) -> String {
    use crate::{esp, jiggle, people, toggles};
    match i {
        FREECAM_FOV_ACTION => crate::toggles::step_cam_fov(false),
        THEME_CYCLE_ACTION => cycle_theme(false),
        PANEL_OPACITY_ACTION => step_panel_opacity(false),
        MENU_FONT_ACTION => step_menu_font(false),
        43 => toggles::prev_fly(),
        t @ (105 | 106) => toggles::prev_level(t - 105),
        143 => toggles::step_vignette(false),
        145 => toggles::step_focus_slow(false),
        #[cfg(feature = "skills")]
        k @ 201..=204 => crate::progress::step(k - 201, false),
        #[cfg(feature = "skills")]
        k @ 206..=208 => crate::progress::step(k - 202, false),
        222 => format!(
            "{}: {}",
            tr("Prone on controller"),
            crate::prone::step_pad(false)
        ),
        230 => format!(
            "{}: {}",
            tr("Prone: way down"),
            crate::prone::step_way(false)
        ),
        231 => format!("{}: {}", tr("Prone: way up"), crate::prone::step_up(false)),
        232 => format!(
            "{}: {}",
            tr("Hold fire while moving"),
            if crate::prone::toggle_hold_fire() {
                "on"
            } else {
                "off"
            }
        ),
        #[cfg(feature = "experiments")]
        223 => crate::dive::step_landing(false),
        #[cfg(feature = "experiments")]
        224 => crate::scene::step(false),
        #[cfg(feature = "experiments")]
        225 => crate::scene::step_join(false),
        #[cfg(feature = "experiments")]
        226 => crate::scene::step_role(false),
        41 => toggles::prev_weather(),
        WEATHER_SEASON_ACTION => crate::weatherfix::step_season_pick(false),
        55 => esp::prev(),
        56 => esp::prev_range(),
        46 => people::prev_count(),
        66 => people::prev_guard_count(),
        83 | 84 => jiggle::prev(g, i - 83),
        94..=96 => crate::body::step(i - 94, false),
        42 => {
            let c = (CORNER.load(Ordering::Relaxed) + CORNERS.len() - 1) % CORNERS.len();
            CORNER.store(c, Ordering::Relaxed);
            format!("{}: {}", tr("Menu"), tr(CORNERS[c]))
        }
        98 => crate::lang::step(false),
        99 => format!("{}: {}", tr(ROOT[99]), crate::hotkey::step_pad(false)),
        52 => crate::wanted::prev_crime_tier(),
        31 => time_of_day(g, false),
        12 => dirt_colour(g, false),
        k @ 437..=439 => paint_rgb_channel(g, k - 437, false),
        k @ 460..=462 => paint_rgb_channel(g, k - 457, false),
        PRIMARY_PAINT_PRESET_ACTION => step_paint_preset(g, false),
        64 => quick_pick(false),
        300 => crate::character_editor::step_size(false),
        346 => crate::character_editor::step_arm_length(false),
        301 => crate::character_editor::step_macro_fat(false),
        302 => crate::character_editor::step_macro_muscle(false),
        k @ 310..=345 => crate::character_editor::step_body(k - 310, false),
        k @ 360..=389 => crate::character_editor::step_face(k - 360, false),
        420 => crate::car::step_ap_mode(false),
        421 => crate::car::step_ap_style(false),
        422 => crate::car::step_ap_speed(false),
        423 => crate::car::step_ap_driver(false),
        ENGINE_POWER_ACTION => crate::car::step_engine_power(false),
        TOP_SPEED_BOOST_ACTION => crate::car::step_top_speed(false),
        BRAKE_POWER_ACTION => crate::car::step_brake_power(false),
        GRIP_ACTION => crate::car::step_grip(false),
        VEHICLE_JUMP_HEIGHT_ACTION => crate::car::step_vehicle_jump_height(false),
        crate::hotkey::WAYPOINT_PAD_ACTION => {
            crate::hotkey::step_action_pad(crate::hotkey::WAYPOINT_ACTION, false)
        }
        crate::hotkey::UNDO_TELEPORT_PAD_ACTION => {
            crate::hotkey::step_action_pad(crate::hotkey::UNDO_TELEPORT_ACTION, false)
        }
        crate::hotkey::AUTODRIVE_WAYPOINT_PAD_ACTION => {
            crate::hotkey::step_action_pad(crate::hotkey::AUTODRIVE_WAYPOINT_ACTION, false)
        }
        crate::hotkey::VEHICLE_JUMP_PAD_ACTION => {
            crate::hotkey::step_action_pad(VEHICLE_JUMP_ACTION, false)
        }
        SUPER_JUMP_HEIGHT_ACTION => crate::superjump::step_height(false),
        240 => format!("{}: {}", tr("Menu input"), crate::input::step(false)),
        k @ 241..=crate::gaps::LAST => crate::gaps::slide(g, k, false),
        _ => String::new(),
    }
}

pub(crate) fn teleport_waypoint(g: &Game, ped: u64) -> String {
    let Some([x, y]) = crate::spawn::waypoint(g) else {
        return "no waypoint set on the map".into();
    };
    teleport_xy(g, ped, x, y, "the waypoint")
}

fn teleport_xy(g: &Game, ped: u64, x: f32, y: f32, what: &str) -> String {
    let z = crate::spawn::ground_z(g, x, y, 1000.0).unwrap_or(100.0);
    crate::gaps::remember(g);
    let (e, car) = carried(g, ped);
    if !crate::spawn::teleport(g, e, [x, y, z + 2.0]) {
        return "teleport failed".into();
    }
    let hold = |on: u64| crate::scriptthread::entity_cmd(g.base, e, 0x294E_68AB_8261_0485, &[on]);
    hold(1);
    crate::nap(std::time::Duration::from_millis(2000));
    if let Some(z2) = crate::spawn::ground_z(g, x, y, z + 50.0) {
        crate::spawn::teleport(g, e, [x, y, z2 + 1.2]);
    }
    hold(0);
    if car {
        crate::scriptthread::entity_cmd(
            g.base,
            e,
            crate::scriptthread::SET_VEHICLE_ON_GROUND_PROPERLY,
            &[0, 0, 0],
        );
    }
    log!("menu: teleport to {what} {x:.0}, {y:.0} (ground {z:.1}, car {car})");
    if car {
        format!("at {what} {x:.0}, {y:.0}, with your car")
    } else {
        format!("at {what} {x:.0}, {y:.0}")
    }
}

pub(crate) fn carried(g: &Game, ped: u64) -> (u64, bool) {
    match crate::toggles::in_vehicle()
        .then(|| crate::spawn::nearest_vehicle(g, 3.0))
        .flatten()
    {
        Some(v) => (v, true),
        None => (ped, false),
    }
}

static TRACKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Clone, Copy, Default, PartialEq)]
struct Here {
    car: bool,
    damaged: bool,
    flipped: bool,
    wanted: bool,
    hurt: bool,
    locked: bool,
    inside: bool,
    bond: &'static str,
    partners: bool,
    tempers: [&'static str; 2],
    crime: usize,
    waypoint: bool,
    route: bool,
}
static HERE: Mutex<Here> = Mutex::new(Here {
    car: false,
    damaged: false,
    flipped: false,
    wanted: false,
    hurt: false,
    locked: false,
    inside: false,
    bond: "",
    partners: false,
    tempers: ["", ""],
    crime: 0,
    waypoint: false,
    route: false,
});

fn sense(g: &Game) -> Here {
    let near = crate::spawn::nearest_vehicle(g, 3.0);
    TRACKED.store(
        near.is_some_and(|v| crate::spawn::has_item(g, v, crate::spawn::ADVANCED_TRACKER)),
        Ordering::Relaxed,
    );
    let base = g.base;
    crate::scriptthread::call(move || {
        use crate::scriptthread::{PLAYER_PED_ID, native};
        let lo = |r: Option<[u64; 4]>| r.map_or(0.0, |r| f32::from_bits(r[0] as u32));
        let Some(r) = native(PLAYER_PED_ID, &[]) else {
            return Here::default();
        };
        let p = [r[0], r[1]];
        let inside = native(0xE5D1_5782_9F6B_52FE, &[p[0], p[1], 0])
            .map(|r| [r[0], r[1]])
            .filter(|v| v[0] != 0);
        let car = inside.or(near.map(|v| crate::scriptthread::handle_of(base, v)));
        let int = |r: Option<[u64; 4]>| r.map_or(0, |r| r[0] as u32 as i32);
        let health = int(native(0x158C_3F08_7DC9_7878, &p));
        let max = int(native(0x17CD_B10C_B8FF_5BE9, &p));
        Here {
            car: car.is_some(),
            damaged: car.is_some_and(|v| {
                [
                    0xBC4D_DF7E_6F24_0053,
                    0x81CC_3E91_BDEE_C47A,
                    0x92AF_6741_E1A5_64CA,
                ]
                .iter()
                .any(|&id| {
                    native(id, &v)
                        .is_some_and(|r| crate::player::vehicle_health_is_damaged(lo(Some(r))))
                })
            }),
            flipped: car.is_some_and(|v| lo(native(0xAE9F_3C41_A9C6_7419, &v)) < 0.5),
            wanted: int(native(0xF674_0262_543A_CD06, &p)) > 0 || crate::wanted::heat_left(p),
            hurt: max > 0 && health < max,
            locked: car.is_some_and(|v| {
                native(0xB0DB_962C_3798_02EB, &v).is_some_and(|r| r[0] as u32 > 1)
            }),
            inside: inside.is_some(),
            bond: crate::character::bond_label(),
            partners: crate::character::partners(),
            tempers: [
                crate::character::temper_label(0),
                crate::character::temper_label(1),
            ],
            crime: crate::wanted::crime_tier(p),
            waypoint: native(crate::scriptthread::IS_WAYPOINT_ACTIVE, &[])
                .is_some_and(|r| r[0] & 0xff != 0),
            route: crate::spawn::MISSION_GPS_SLOTS
                .iter()
                .any(|&s| native(0xA622_71C0_366E_CBA9, &[s]).is_some_and(|r| r[0] & 0xff != 0)),
        }
    })
    .unwrap_or_default()
}

fn applies(i: usize, h: &Here) -> bool {
    match i {
        32 => TRACKED.load(Ordering::Relaxed),
        30 => h.car && h.damaged,
        FIX_VEHICLE_TYRES_ACTION => h.inside,
        NITROUS_PART_ACTION => h.inside,
        BRAKE_POWER_ACTION | GRIP_ACTION => h.inside,
        FULL_UPGRADE_RUNTIME_ACTION => h.inside,
        437..=439 | SECONDARY_PAINT_RED_ACTION..=462 | PRIMARY_PAINT_PRESET_ACTION => {
            !LIVE_PAINT.load(Ordering::Relaxed) || h.inside
        }
        APPLY_PAINT_ACTION
        | SECONDARY_PAINT_FROM_PRIMARY_ACTION
        | RESTORE_ORIGINAL_PAINT_ACTION => h.inside,
        ENGINE_POWER_ACTION => h.inside,
        TOP_SPEED_BOOST_ACTION => h.inside,
        36 => h.car && h.flipped,
        37 | 38 | 39 | 40 | 12 | 14..=19 | 33 | 121 => h.car,
        67..=70 | 72 => h.inside,
        23 => h.wanted,
        29 => h.hurt,
        9 => true,
        53 => h.route,
        74 => h.waypoint,
        78 => crate::swap::is_borrowed(),
        90 => crate::outfit::active(),
        48 => crate::people::has_guards(),
        _ => true,
    }
}

fn refresh_here(g: &Game) {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    if !MENU.lock().unwrap().open {
        return;
    }
    {
        let mut last = LAST.lock().unwrap();
        if last.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(1)) {
            return;
        }
        *last = Some(std::time::Instant::now());
    }
    let h = sense(g);
    let changed = std::mem::replace(&mut *HERE.lock().unwrap(), h) != h;
    let mut m = MENU.lock().unwrap();
    if changed
        && m.at.is_none()
        && m.var.is_none()
        && m.cars.is_none()
        && m.pick.is_none()
        && !m.slots
        && !m.saved
    {
        let level = m.sel.len() - 1;
        let was = m.rows.get(m.sel[level]).cloned();
        rebuild(&mut m);
        let at = was.and_then(|w| {
            m.rows.iter().position(|r| {
                std::mem::discriminant(r) == std::mem::discriminant(&w) && row_key(r) == row_key(&w)
            })
        });
        m.sel[level] = at.unwrap_or(m.sel[level].min(m.rows.len().saturating_sub(1)));
    }
}

static PROMPT: Mutex<Option<(&'static str, Option<usize>, usize, std::time::Instant)>> =
    Mutex::new(None);
static TOAST_CLOSED: Mutex<Option<(String, std::time::Instant)>> = Mutex::new(None);
/// Pop-up messages off: nothing is shown while the menu is closed, neither what a hotkey did nor a prompt, and a
/// prompt that is not shown offers nothing to the act key either. `popups=0` in the settings.
pub(crate) static NO_POPUPS: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub(crate) fn popups() -> bool {
    !NO_POPUPS.load(Ordering::Relaxed)
}

/// A line shown for three seconds while the menu is closed, for what a hotkey did.
pub(crate) fn toast(s: String) {
    *TOAST_CLOSED.lock().unwrap() = Some((s, std::time::Instant::now()));
}

/// The same line on the menu's status row too, for what happens later than the key press that asked for it. From
/// the game's script thread, so it never waits for the menu: a menu that is busy keeps its line.
pub(crate) fn tell(s: String) {
    if let Ok(mut m) = MENU.try_lock() {
        m.status = s.clone();
    }
    toast(s);
}

const PROMPT_FOR: std::time::Duration = std::time::Duration::from_secs(6);

fn watch(g: &Game) {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    if MENU.lock().unwrap().open {
        return;
    }
    {
        let mut last = LAST.lock().unwrap();
        if last.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(2)) {
            return;
        }
        *last = Some(std::time::Instant::now());
    }
    let tracked_before = TRACKED.load(Ordering::Relaxed);
    let h = sense(g);
    let before = std::mem::replace(&mut *HERE.lock().unwrap(), h);
    let tracked = TRACKED.load(Ordering::Relaxed);
    let new = if tracked && !tracked_before {
        Some(("Advanced tracker in this car", None, 32))
    } else if h.car && h.flipped && !before.flipped {
        Some(("Car on its side", Some(15), 36))
    } else if h.wanted && !before.wanted {
        Some(("Wanted: clear stars and heat", Some(6), 23))
    } else if h.locked && !h.inside && !before.locked {
        Some(("Locked car", Some(2), 40))
    } else {
        None
    };
    if let Some((text, section, action)) = new {
        *PROMPT.lock().unwrap() = Some((text, section, action, std::time::Instant::now()));
    }
}

fn closed_banner() -> Option<(String, bool)> {
    if let Some((t, ..)) = prompt() {
        return Some((t.to_string(), true));
    }
    let mut r = TOAST_CLOSED.lock().unwrap();
    if !popups()
        || r.as_ref()
            .is_some_and(|(_, t)| t.elapsed() > std::time::Duration::from_secs(3))
    {
        *r = None;
    }
    r.as_ref().map(|(s, _)| (s.clone(), false))
}

fn prompt() -> Option<(&'static str, Option<usize>, usize)> {
    let mut p = PROMPT.lock().unwrap();
    if !popups() || p.is_some_and(|(.., t)| t.elapsed() > PROMPT_FOR) {
        *p = None;
    }
    p.map(|(text, s, a, _)| (text, s, a))
}

fn row_key(r: &Row) -> usize {
    match r {
        Row::Action(i) | Row::Section(i) => *i,
        Row::VehicleBuild(index) => 0x1_0000 + index,
        _ => usize::MAX,
    }
}

fn newtag_for_row(row: &Row) -> Option<(u32, &'static str)> {
    match row {
        Row::Action(action) => crate::newtags::key_for_action(*action),
        Row::Section(section) if *section == FAVORITES_SECTION => Some(
            crate::newtags::key_for_page(crate::newtags::FAVORITES_PAGE_KEY, "0.13.0"),
        ),
        Row::Search => Some(crate::newtags::key_for_search()),
        _ => None,
    }
}

fn section_has_new_inside(section: usize) -> bool {
    fn visit(section: usize, visited: &mut std::collections::HashSet<usize>) -> bool {
        if section >= SECTIONS.len() || !visited.insert(section) {
            return false;
        }
        if section == FAVORITES_SECTION
            && crate::newtags::is_unseen(crate::newtags::SEARCH_ROW_KEY, "0.13.0")
        {
            return true;
        }
        if newtag_for_row(&Row::Section(section))
            .is_some_and(|(key, version)| crate::newtags::is_unseen(key, version))
        {
            return true;
        }
        for &row in SECTIONS[section].2 {
            if row >= SUB {
                if visit(row - SUB, visited) {
                    return true;
                }
            } else if crate::newtags::key_for_action(row)
                .is_some_and(|(key, version)| crate::newtags::is_unseen(key, version))
            {
                return true;
            }
        }
        false
    }
    visit(section, &mut std::collections::HashSet::new())
}

pub fn tick(g: &Game) {
    if crate::newtags::take_dirty() {
        crate::settings::save();
    }
    let menu_open = is_open();
    watch_selected_theme_file();
    {
        static F7_HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let down = crate::pressed(0x76);
        let was_down = F7_HELD.swap(down, Ordering::Relaxed);
        if clean_recording_hotkey_rising_edge(down, was_down) {
            toggle_clean_recording();
        }
    }
    if let Some(key) = crate::stuckkey::tick(menu_open) {
        tell(format!(
            "{} ({key}). {}",
            tr("This input reads as held, so the menu leaves it alone"),
            tr("Press and release it once to clear the warning")
        ));
    }
    let capturing = crate::hotkey::capture_target() != 0;
    let in_vehicle = crate::hotkey::row_bindings_need_vehicle_context()
        && crate::spawn::current_player_vehicle(g).is_some();
    let pad_capture = crate::hotkey::poll_row_pad_capture(menu_open);
    let keyboard_action = crate::hotkey::poll_action_key(menu_open, capturing, in_vehicle);
    let controller_action = crate::hotkey::poll_action_pad(menu_open, in_vehicle);
    if let Some(event) = pad_capture {
        let status = match event {
            crate::hotkey::RowPadCaptureEvent::WaitingForSecond(first) => format!(
                "{}: {}",
                tr("Hold the first button and press its partner"),
                crate::hotkey::pad_combo_label(first)
            ),
            crate::hotkey::RowPadCaptureEvent::Captured(combo) => {
                crate::settings::save();
                format!(
                    "{}: {}",
                    tr("Controller combo"),
                    crate::hotkey::pad_combo_label(combo)
                )
            }
            crate::hotkey::RowPadCaptureEvent::Cancelled => {
                tr("Controller capture cancelled").into()
            }
            crate::hotkey::RowPadCaptureEvent::Conflict => {
                tr("This controller combo is already in use").into()
            }
        };
        let mut m = MENU.lock().unwrap();
        m.status = status;
        rebuild(&mut m);
    }
    if let Some(action) = keyboard_action.or(controller_action) {
        let g = *g;
        start_job(Box::new(move || {
            let status = match action {
                crate::hotkey::WAYPOINT_ACTION => run_action(&g, 9),
                crate::hotkey::UNDO_TELEPORT_ACTION => run_action(&g, 261),
                crate::hotkey::AUTODRIVE_WAYPOINT_ACTION => crate::car::autopilot_waypoint(&g),
                VEHICLE_JUMP_ACTION => run_action(&g, VEHICLE_JUMP_ACTION),
                _ => run_bound_action(&g, action),
            };
            *TOAST_CLOSED.lock().unwrap() = Some((status.clone(), std::time::Instant::now()));
            status
        }));
    }
    let now = [
        crate::pressed(KEY_OPEN.load(Ordering::Relaxed)),
        false,
        false,
        false,
        false,
        false,
    ];
    let press = KEYS.lock().unwrap().pop_front();
    if press == Some(Key::Esc) && PICK_ROW_BINDING.swap(false, Ordering::Relaxed) {
        let mut m = MENU.lock().unwrap();
        m.status = tr("Row binding cancelled").into();
        return;
    }
    let mut job: Option<Box<dyn FnOnce() -> String + Send>> = None;
    crate::outfit::note_player(g);
    refresh_here(g);
    watch(g);
    if let Some(event) = press {
        let capture_result = match event {
            Key::CaptureHotkey(action, vk, modifiers) => Some(
                crate::hotkey::assign_action_key_with_modifiers(action, vk, modifiers).map(|()| {
                    format!(
                        "{}: {}",
                        tr("Hotkey set"),
                        crate::hotkey::row_binding_keyboard_label(action)
                            .unwrap_or_else(|| crate::hotkey::key_label(vk))
                    )
                }),
            ),
            Key::ClearHotkey(action) => Some(if crate::hotkey::clear_capture_key(action) {
                Ok(tr("Hotkey cleared").to_string())
            } else {
                Err("This key cannot be bound")
            }),
            Key::CancelHotkey(action) => {
                crate::hotkey::finish_capture(action);
                Some(Ok(tr("Key capture cancelled").to_string()))
            }
            _ => None,
        };
        if let Some(result) = capture_result {
            let (status, save) = match result {
                Ok(status) => (status, true),
                Err(error) => (tr(error).to_string(), false),
            };
            {
                let mut m = MENU.lock().unwrap();
                m.status = status;
                rebuild(&mut m);
            }
            if save {
                crate::settings::save();
            }
            return;
        }
    }
    {
        static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let down = crate::pressed(KEY_ACT.load(Ordering::Relaxed));
        if down && !HELD.swap(true, Ordering::Relaxed) {
            if let Some((_, _, action)) = prompt() {
                *PROMPT.lock().unwrap() = None;
                let g = *g;
                job = Some(Box::new(move || {
                    let s = run_action(&g, action);
                    *TOAST_CLOSED.lock().unwrap() = Some((s.clone(), std::time::Instant::now()));
                    s
                }));
            }
        } else if !down {
            HELD.store(false, Ordering::Relaxed);
        }
    }
    {
        let mut m = MENU.lock().unwrap();
        let mut edge: Vec<bool> = (0..6).map(|k| now[k] && !m.keys[k]).collect();
        let back_key = press == Some(Key::Move(6));
        if let Some(Key::Move(k)) = press
            && k < 6
        {
            edge[k] = true;
        }
        m.keys = now;
        if edge[0] {
            m.open = !m.open;
            OPEN.store(m.open, Ordering::Relaxed);
            if !m.open {
                crate::hotkey::reset_capture();
                PICK_ROW_BINDING.store(false, Ordering::Relaxed);
            }
            if m.open {
                let favorite_already_down = crate::pressed(0x46);
                FAVORITE_HELD.store(favorite_already_down, Ordering::Relaxed);
                if !favorite_already_down {
                    FAVORITE_CAPTURED.store(false, Ordering::Relaxed);
                }
            }
            end_search(&mut m);
            KEYS.lock().unwrap().clear();
            if m.open && m.cats[0].is_empty() {
                load_all(&mut m);
            }
            if m.rows.is_empty() {
                m.sel = vec![0];
                rebuild(&mut m);
            }
            if m.open
                && let Some((_, section, action)) = prompt()
            {
                *PROMPT.lock().unwrap() = None;
                go_to(&mut m, section, Row::Action(action));
            }
        }
        if !m.open {
            FAVORITES_ACTIVE.store(false, Ordering::Relaxed);
            return;
        }
        if m.search.is_some() {
            job = search_key(g, &mut m, press);
        } else {
            let n = m.rows.len().max(1);
            let level = m.sel.len() - 1;
            let reorder =
                m.section == Some(FAVORITES_SECTION) && m.at.is_none() && crate::pressed(0x10);
            if edge[1] {
                if reorder {
                    move_selected_favorite(&mut m, -1)
                } else {
                    m.sel[level] = (m.sel[level] + n - 1) % n
                }
            }
            if edge[2] {
                if reorder {
                    move_selected_favorite(&mut m, 1)
                } else {
                    m.sel[level] = (m.sel[level] + 1) % n
                }
            }
            if let Some(Key::Jump(d)) = press {
                m.sel[level] = jump(m.sel[level], n, d)
            }
            if press == Some(Key::RenameFavorite)
                && m.section == Some(FAVORITES_SECTION)
                && m.at.is_none()
                && let Some(Row::FavoriteEntry(favorite)) = m.rows.get(m.sel[level]).cloned()
            {
                start_favorite_rename(&mut m, favorite);
            }
            if press == Some(Key::RenameFavorite)
                && m.section == Some(VEHICLE_BUILDS_SECTION)
                && let Some(Row::VehicleBuild(index)) = m.rows.get(m.sel[level]).cloned()
            {
                start_vehicle_build_rename(&mut m, index);
            }
            if press == Some(Key::RemoveFavorite)
                && m.section == Some(FAVORITES_SECTION)
                && m.at.is_none()
            {
                remove_selected_favorite(&mut m);
            }
            if press == Some(Key::RemoveFavorite)
                && m.section == Some(VEHICLE_BUILDS_SECTION)
                && let Some(Row::VehicleBuild(index)) = m.rows.get(m.sel[level]).cloned()
            {
                m.status = crate::vehicle_build_store::delete(index).map_or_else(
                    |error| format!("{}: {error}", tr("Delete failed")),
                    |_| tr("Build deleted").into(),
                );
                rebuild(&mut m);
            }
            if press == Some(Key::Favorite)
                && let Some(row) = m.rows.get(m.sel[level]).cloned()
            {
                toggle_favorite(&mut m, &row);
            }
            if press == Some(Key::Tab) {
                start_search(&mut m)
            }
            let on_slider = match m.rows.get(m.sel[level]) {
                Some(&Row::Action(i)) if m.at.is_none() && slider(i).is_some() => Some(i),
                _ => None,
            };
            let on_row_binding = match m.rows.get(m.sel[level]) {
                Some(Row::KeyBinding(index)) => crate::hotkey::row_bindings_snapshot()
                    .get(*index)
                    .map(|binding| binding.action),
                _ => None,
            };
            if edge[3]
                && let Some(action) = on_row_binding
            {
                if let Some(combo) = crate::hotkey::cycle_row_binding_pad(action, true) {
                    crate::settings::save();
                    m.status = format!("{}: {combo}", tr("Controller combo"));
                    rebuild(&mut m);
                }
            } else if edge[2 + 1]
                && let Some(i) = on_slider
            {
                if i == 98 {
                    m.index.clear();
                }
                let g = *g;
                job = Some(Box::new(move || slide_back(&g, i)));
            } else if (edge[2 + 1] || back_key) && level > 0 {
                m.sel.pop();
                if m.pick.take().is_some()
                    || m.cars.take().is_some()
                    || std::mem::take(&mut m.slots)
                    || std::mem::take(&mut m.saved)
                    || m.wardrobe.take().is_some()
                    || m.var_group.take().is_some()
                {
                } else if m.var.take().is_none() && m.path.pop().is_none() && m.at.take().is_none()
                {
                    m.section = m.section.and_then(parent);
                }
                rebuild(&mut m);
            }
            if (edge[4] || edge[5])
                && let Some(r) = m.rows.get(m.sel[level]).cloned()
            {
                job = activate(g, &mut m, r, edge[4]);
            }
        }
        let selected = m.rows.get(*m.sel.last().unwrap_or(&0)).cloned();
        let selected_tag = selected.as_ref().and_then(newtag_for_row);
        crate::newtags::tick_selected(selected_tag);
        FAVORITES_ACTIVE.store(
            m.open && m.section == Some(FAVORITES_SECTION) && m.at.is_none(),
            Ordering::Relaxed,
        );
    }
    if let Some(job) = job {
        start_job(job);
    }
    if MONEY_DIRTY.swap(false, Ordering::Relaxed) {
        crate::wallet::refresh(g);
    }
}

fn start_search(m: &mut Menu) {
    ensure_search_index(m);
    let scope = *SEARCH_SCOPE.lock().unwrap();
    m.search = Some(Search {
        text: String::new(),
        cursor: 0,
        hits: Vec::new(),
        recent: SEARCH_HISTORY.lock().unwrap().clone(),
        sel: 0,
        purpose: SearchPurpose::All,
        scope,
        typing: true,
    });
    TYPING.store(true, Ordering::Relaxed);
    SEARCH_ACTIVE.store(true, Ordering::Relaxed);
}

fn start_favorite_picker(m: &mut Menu) {
    ensure_search_index(m);
    m.search = Some(Search {
        text: String::new(),
        cursor: 0,
        hits: Vec::new(),
        recent: Vec::new(),
        sel: 0,
        purpose: SearchPurpose::AddFavorite,
        scope: SearchScope::Everything,
        typing: true,
    });
    TYPING.store(true, Ordering::Relaxed);
    SEARCH_ACTIVE.store(true, Ordering::Relaxed);
}

fn start_favorite_rename(m: &mut Menu, favorite: Favorite) {
    let text = favorite_name(&favorite)
        .unwrap_or_else(|| row_label_unmarked(m, &Row::FavoriteEntry(favorite.clone())));
    m.search = Some(Search {
        cursor: text.len(),
        text,
        hits: Vec::new(),
        recent: Vec::new(),
        sel: 0,
        purpose: SearchPurpose::Rename(favorite),
        scope: SearchScope::Everything,
        typing: true,
    });
    TYPING.store(true, Ordering::Relaxed);
    SEARCH_ACTIVE.store(true, Ordering::Relaxed);
}

fn start_vehicle_build_rename(m: &mut Menu, index: usize) {
    let Some(name) = crate::vehicle_build_store::snapshot()
        .builds
        .get(index)
        .map(|build| build.name.clone())
    else {
        return;
    };
    m.search = Some(Search {
        cursor: name.len(),
        text: name,
        hits: Vec::new(),
        recent: Vec::new(),
        sel: 0,
        purpose: SearchPurpose::RenameVehicleBuild(index),
        scope: SearchScope::Everything,
        typing: true,
    });
    TYPING.store(true, Ordering::Relaxed);
    SEARCH_ACTIVE.store(true, Ordering::Relaxed);
}

fn end_search(m: &mut Menu) {
    m.search = None;
    TYPING.store(false, Ordering::Relaxed);
    SEARCH_ACTIVE.store(false, Ordering::Relaxed);
}

fn stop_search_typing(m: &mut Menu) {
    if let Some(search) = m.search.as_mut() {
        search.typing = false;
    }
    TYPING.store(false, Ordering::Relaxed);
}

fn set_search(m: &mut Menu, text: String) {
    let (purpose, scope, typing) = m.search.as_ref().map_or(
        (SearchPurpose::All, SearchScope::Everything, true),
        |search| (search.purpose.clone(), search.scope, search.typing),
    );
    let hits = if matches!(
        &purpose,
        SearchPurpose::Rename(_) | SearchPurpose::RenameVehicleBuild(_)
    ) {
        Vec::new()
    } else {
        search_hits_for_scope(&m.index, &text, scope)
    };
    let recent = if matches!(&purpose, SearchPurpose::All) && text.trim().is_empty() {
        SEARCH_HISTORY.lock().unwrap().clone()
    } else {
        Vec::new()
    };
    m.search = Some(Search {
        cursor: text.len(),
        text,
        hits,
        recent,
        sel: 0,
        purpose,
        scope,
        typing,
    });
}

fn previous_char_boundary(text: &str, cursor: usize) -> usize {
    let cursor = cursor.min(text.len());
    text.char_indices()
        .map(|(index, _)| index)
        .take_while(|index| *index < cursor)
        .last()
        .unwrap_or(0)
}

fn next_char_boundary(text: &str, cursor: usize) -> usize {
    let cursor = cursor.min(text.len());
    text.char_indices()
        .map(|(index, ch)| index + ch.len_utf8())
        .find(|index| *index > cursor)
        .unwrap_or(text.len())
}

fn insert_search_char(m: &mut Menu, ch: char, max_bytes: usize) {
    let Some(search) = m.search.as_ref() else {
        return;
    };
    let Some((text, cursor)) = insert_at_cursor(&search.text, search.cursor, ch, max_bytes) else {
        return;
    };
    set_search(m, text);
    if let Some(search) = m.search.as_mut() {
        search.cursor = cursor + ch.len_utf8();
    }
}

fn backspace_search(m: &mut Menu) {
    let Some(search) = m.search.as_ref() else {
        return;
    };
    let Some((text, previous)) = remove_before_cursor(&search.text, search.cursor) else {
        return;
    };
    set_search(m, text);
    if let Some(search) = m.search.as_mut() {
        search.cursor = previous;
    }
}

fn insert_at_cursor(
    text: &str,
    cursor: usize,
    ch: char,
    max_bytes: usize,
) -> Option<(String, usize)> {
    if text.len() + ch.len_utf8() > max_bytes {
        return None;
    }
    let mut cursor = cursor.min(text.len());
    while !text.is_char_boundary(cursor) {
        cursor -= 1;
    }
    let mut updated = text.to_string();
    updated.insert(cursor, ch);
    Some((updated, cursor + ch.len_utf8()))
}

fn remove_before_cursor(text: &str, cursor: usize) -> Option<(String, usize)> {
    let mut cursor = cursor.min(text.len());
    while !text.is_char_boundary(cursor) {
        cursor -= 1;
    }
    if cursor == 0 {
        return None;
    }
    let previous = previous_char_boundary(text, cursor);
    let mut updated = text.to_string();
    updated.replace_range(previous..cursor, "");
    Some((updated, previous))
}

fn search_edit_cursor(m: &mut Menu, key: Key) -> bool {
    let Some(search) = m.search.as_mut().filter(|search| search.typing) else {
        return false;
    };
    match key {
        Key::CaretLeft => search.cursor = previous_char_boundary(&search.text, search.cursor),
        Key::CaretRight => search.cursor = next_char_boundary(&search.text, search.cursor),
        Key::CaretHome => search.cursor = 0,
        Key::CaretEnd => search.cursor = search.text.len(),
        _ => return false,
    }
    true
}

fn search_display_text(search: &Search) -> String {
    if !search.typing {
        return search.text.clone();
    }
    let cursor = search.cursor.min(search.text.len());
    format!("{}|{}", &search.text[..cursor], &search.text[cursor..])
}

fn paste_clipboard_search_text(m: &mut Menu, max_bytes: usize) {
    let Some(text) = clipboard_read_text() else {
        return;
    };
    let Some(search) = m.search.as_ref() else {
        return;
    };
    if let Some((updated, cursor)) =
        paste_text_at_cursor(&search.text, search.cursor, &text, max_bytes)
    {
        set_search(m, updated);
        if let Some(search) = m.search.as_mut() {
            search.cursor = cursor;
        }
    }
}

fn paste_text_at_cursor(
    original: &str,
    cursor: usize,
    pasted: &str,
    max_bytes: usize,
) -> Option<(String, usize)> {
    let mut updated = original.to_string();
    let mut cursor = cursor.min(updated.len());
    while !updated.is_char_boundary(cursor) {
        cursor -= 1;
    }
    let mut inserted = false;
    for ch in pasted.chars().filter(|ch| !ch.is_control()) {
        if updated.len() + ch.len_utf8() > max_bytes {
            break;
        }
        updated.insert(cursor, ch);
        cursor += ch.len_utf8();
        inserted = true;
    }
    inserted.then_some((updated, cursor))
}

fn clipboard_read_text() -> Option<String> {
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, OpenClipboard,
    };
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let handle = GetClipboardData(13);
        let result = if handle.is_null() {
            None
        } else {
            let size = GlobalSize(handle).min(8192) / 2;
            let data = GlobalLock(handle) as *const u16;
            if data.is_null() || size == 0 {
                None
            } else {
                let units = std::slice::from_raw_parts(data, size);
                let end = units.iter().position(|unit| *unit == 0).unwrap_or(size);
                Some(String::from_utf16_lossy(&units[..end]))
            }
        };
        if !handle.is_null() {
            GlobalUnlock(handle);
        }
        CloseClipboard();
        result
    }
}

fn clipboard_write_text(text: &str) -> bool {
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock};
    let mut utf16: Vec<u16> = text.encode_utf16().collect();
    utf16.push(0);
    unsafe {
        let memory = GlobalAlloc(0x0002, utf16.len() * std::mem::size_of::<u16>());
        if memory.is_null() {
            return false;
        }
        let target = GlobalLock(memory) as *mut u16;
        if target.is_null() {
            GlobalFree(memory);
            return false;
        }
        std::ptr::copy_nonoverlapping(utf16.as_ptr(), target, utf16.len());
        GlobalUnlock(memory);
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            GlobalFree(memory);
            return false;
        }
        let ok = EmptyClipboard() != 0 && !SetClipboardData(13, memory).is_null();
        CloseClipboard();
        if !ok {
            GlobalFree(memory);
        }
        ok
    }
}

fn set_search_scope(m: &mut Menu) {
    let Some(search) = m.search.as_ref() else {
        return;
    };
    let (text, cursor, purpose, scope, typing) = (
        search.text.clone(),
        search.cursor,
        search.purpose.clone(),
        search.scope.next(),
        search.typing,
    );
    *SEARCH_SCOPE.lock().unwrap() = scope;
    let hits = if matches!(
        &purpose,
        SearchPurpose::Rename(_) | SearchPurpose::RenameVehicleBuild(_)
    ) {
        Vec::new()
    } else {
        search_hits_for_scope(&m.index, &text, scope)
    };
    let recent = if matches!(&purpose, SearchPurpose::All) && text.trim().is_empty() {
        SEARCH_HISTORY.lock().unwrap().clone()
    } else {
        Vec::new()
    };
    m.search = Some(Search {
        text,
        cursor,
        hits,
        recent,
        sel: 0,
        purpose,
        scope,
        typing,
    });
}

fn search_result_opens_menu(row: &Row) -> bool {
    matches!(
        row,
        Row::Section(_)
            | Row::Action(
                0..=2
                    | 7
                    | 20
                    | 21
                    | 34
                    | 45
                    | 50
                    | 65
                    | 79
                    | 89
                    | 430
                    | 441
                    | BROWSE_VEHICLE_PARTS_ACTION
            )
    )
}

fn go_to(m: &mut Menu, section: Option<usize>, row: Row) {
    (m.at, m.var, m.var_group, m.cars, m.pick, m.slots, m.saved) =
        (None, None, None, None, None, false, false);
    PARTS_SCAN_ID.fetch_add(1, Ordering::SeqCst);
    m.available_parts = None;
    m.available_slot = None;
    m.show_global_parts = false;
    m.path.clear();
    m.section = None;
    rebuild(m);
    m.sel = vec![0];
    let select = |m: &mut Menu, row: &Row| {
        let level = m.sel.len() - 1;
        if let Some(i) = m.rows.iter().position(|r| {
            std::mem::discriminant(r) == std::mem::discriminant(row) && row_key(r) == row_key(row)
        }) {
            m.sel[level] = i;
        }
    };
    for k in section.map(chain).unwrap_or_default() {
        select(m, &Row::Section(k));
        m.section = Some(k);
        rebuild(m);
        m.sel.push(0);
    }
    select(m, &row);
}

fn go_to_catalog(m: &mut Menu, kind: Kind, hash: u64) -> Option<usize> {
    let entries = &m.cats[kind as usize];
    let index = entries.iter().position(|entry| entry.hash == hash)?;
    let path = entries[index].path[..entries[index].path.len().saturating_sub(1)].to_vec();
    enter_catalog_path(m, kind, path);
    if let Some(selected) = m
        .rows
        .iter()
        .position(|row| matches!(row, Row::Leaf(i) if *i == index))
    {
        m.sel[0] = selected;
    }
    Some(index)
}

fn enter_catalog_path(m: &mut Menu, kind: Kind, path: Vec<String>) {
    m.at = Some(kind);
    m.path = path;
    m.section = None;
    m.var = None;
    m.var_group = None;
    m.cars = None;
    m.pick = None;
    m.slots = false;
    m.saved = false;
    m.wardrobe = None;
    m.sel = vec![0];
    rebuild(m);
}

fn enter_catalog_group(m: &mut Menu, kind: Kind, path: Vec<String>) -> bool {
    let exists = m.cats[kind as usize]
        .iter()
        .any(|entry| entry.path.len() > path.len() && entry.path[..path.len()] == path[..]);
    if !exists {
        m.status = tr("Unavailable catalog entry").into();
        return false;
    }
    enter_catalog_path(m, kind, path);
    true
}

fn enter_variant_group(g: &Game, m: &mut Menu, model_hash: u64, group: &str) -> bool {
    let Some(model_index) = m.cats[Kind::Vehicle as usize]
        .iter()
        .position(|entry| entry.hash == model_hash)
    else {
        m.status = format!("{} · 0x{model_hash:016X}", tr("Unavailable catalog entry"));
        return false;
    };
    let Some(group) = VAR_GROUPS
        .iter()
        .copied()
        .find(|candidate| *candidate == group)
    else {
        m.status = tr("Unavailable catalog entry").into();
        return false;
    };
    let variants = crate::spawn::unique_variants(g, model_hash);
    if !variants.iter().any(|variant| var_group(variant) == group) {
        m.status = tr("Unavailable catalog entry").into();
        return false;
    }
    m.at = Some(Kind::Vehicle);
    m.path.clear();
    m.section = None;
    m.var = Some((model_index, variants));
    m.var_group = Some(group);
    m.cars = None;
    m.pick = None;
    m.slots = false;
    m.saved = false;
    m.wardrobe = None;
    m.sel = vec![0];
    rebuild(m);
    true
}

fn activate_variant_favorite(
    g: &Game,
    m: &mut Menu,
    model_hash: u64,
    set: String,
    item: u32,
    preset: bool,
) -> Option<Box<dyn FnOnce() -> String + Send>> {
    let Some(entry) = m.cats[Kind::Vehicle as usize]
        .iter()
        .find(|entry| entry.hash == model_hash)
    else {
        m.status = format!("{} · 0x{model_hash:016X}", tr("Unavailable catalog entry"));
        return None;
    };
    let (name, size) = (entry.name.clone(), entry.size);
    let g = *g;
    if item == 0 {
        return Some(Box::new(move || {
            spawn_entry(&g, Kind::Vehicle, &name, model_hash, size)
        }));
    }
    let available = crate::spawn::unique_variants(&g, model_hash)
        .into_iter()
        .find(|variant| variant.0 == set && variant.1 == item && variant.2 == preset);
    let Some((set, item, preset)) = available else {
        m.status = format!("{} · {name}", tr("Unavailable catalog entry"));
        return None;
    };
    Some(Box::new(move || {
        spawn_unique(&g, &name, model_hash, size, &set, item, preset)
    }))
}

fn search_key(
    g: &Game,
    m: &mut Menu,
    press: Option<Key>,
) -> Option<Box<dyn FnOnce() -> String + Send>> {
    let purpose = m.search.as_ref().map(|search| search.purpose.clone())?;
    match press {
        Some(Key::TextRepeat(key, count)) => {
            for _ in 0..count {
                search_key(g, m, Some(repeated_text_key(key)));
                if m.search.as_ref().is_none_or(|search| !search.typing) {
                    break;
                }
            }
            return None;
        }
        Some(Key::CopyText) => {
            if let Some(search) = m.search.as_ref() {
                clipboard_write_text(&search.text);
            }
            return None;
        }
        Some(Key::PasteText) => {
            let max_bytes = if matches!(
                &purpose,
                SearchPurpose::Rename(_) | SearchPurpose::RenameVehicleBuild(_)
            ) {
                128
            } else {
                40
            };
            paste_clipboard_search_text(m, max_bytes);
            return None;
        }
        Some(Key::CutText) => {
            if let Some(search) = m.search.as_ref()
                && clipboard_write_text(&search.text)
            {
                set_search(m, String::new());
                if let Some(search) = m.search.as_mut() {
                    search.cursor = 0;
                }
            }
            return None;
        }
        _ => {}
    }
    if let SearchPurpose::RenameVehicleBuild(index) = &purpose {
        let index = *index;
        match press? {
            Key::Char(c) => insert_search_char(m, c, crate::vehicle_builds::MAX_NAME_BYTES),
            Key::Bksp => backspace_search(m),
            key @ (Key::CaretLeft | Key::CaretRight | Key::CaretHome | Key::CaretEnd) => {
                search_edit_cursor(m, key);
            }
            Key::Esc => end_search(m),
            Key::Move(5) => {
                let name = m
                    .search
                    .as_ref()
                    .map_or(String::new(), |search| search.text.clone());
                m.status = crate::vehicle_build_store::rename(index, &name).map_or_else(
                    |error| format!("{}: {error}", tr("Rename failed")),
                    |_| tr("Build renamed").into(),
                );
                end_search(m);
                rebuild(m);
            }
            _ => {}
        }
        return None;
    }
    if let SearchPurpose::Rename(favorite) = &purpose {
        let favorite = favorite.clone();
        match press? {
            Key::Char(c) => insert_search_char(m, c, 128),
            Key::Bksp => backspace_search(m),
            key @ (Key::CaretLeft | Key::CaretRight | Key::CaretHome | Key::CaretEnd) => {
                search_edit_cursor(m, key);
            }
            Key::Esc => end_search(m),
            Key::Move(5) => {
                let name = m
                    .search
                    .as_ref()
                    .map_or(String::new(), |search| search.text.clone());
                set_favorite_name(favorite, &name);
                m.status = tr("Favorite renamed").into();
                end_search(m);
                rebuild(m);
            }
            _ => {}
        }
        return None;
    }
    if matches!(purpose, SearchPurpose::AddFavorite) && press == Some(Key::Move(5)) {
        let row = m
            .search
            .as_ref()
            .and_then(|search| search.hits.get(search.sel))
            .and_then(|&i| m.index.get(i))
            .map(|found| found.row.clone());
        if let Some(row) = row {
            toggle_favorite(m, &row);
        }
        end_search(m);
        return None;
    }
    if press == Some(Key::Favorite) {
        let row = m
            .search
            .as_ref()
            .and_then(|s| {
                s.sel
                    .checked_sub(s.recent.len())
                    .and_then(|selected| s.hits.get(selected))
            })
            .and_then(|&i| m.index.get(i))
            .map(|f| f.row.clone());
        if let Some(row) = row {
            toggle_favorite(m, &row);
        }
        return None;
    }
    if press == Some(Key::Esc) {
        let search = m.search.as_ref()?;
        if matches!(&search.purpose, SearchPurpose::All) && search.typing {
            remember_search(&search.text);
            stop_search_typing(m);
        } else {
            end_search(m);
        }
        return None;
    }
    if press == Some(Key::Bksp)
        && m.search.as_ref().is_some_and(|search| {
            search.text.is_empty()
                && !matches!(
                    &search.purpose,
                    SearchPurpose::Rename(_) | SearchPurpose::RenameVehicleBuild(_)
                )
        })
    {
        if m.search
            .as_ref()
            .is_some_and(|search| matches!(&search.purpose, SearchPurpose::All) && search.typing)
        {
            stop_search_typing(m);
        } else {
            end_search(m);
        }
        return None;
    }
    if press == Some(Key::Move(6)) {
        end_search(m);
        return None;
    }
    if let Some(key @ (Key::CaretLeft | Key::CaretRight | Key::CaretHome | Key::CaretEnd)) = press {
        search_edit_cursor(m, key);
        return None;
    }
    let s = m.search.as_mut()?;
    let n = (s.hits.len() + s.recent.len()).max(1);
    match press? {
        Key::Char(c) if s.typing && s.text.len() < 40 => {
            insert_search_char(m, c, 40);
        }
        Key::Bksp => backspace_search(m),
        Key::Move(1) => s.sel = (s.sel + n - 1) % n,
        Key::Move(2) => s.sel = (s.sel + 1) % n,
        Key::Jump(d) => s.sel = jump(s.sel, n, d),
        Key::Tab if matches!(&s.purpose, SearchPurpose::All) => set_search_scope(m),
        Key::Move(k @ (4 | 5)) => {
            if s.sel < s.recent.len() {
                let query = s.recent[s.sel].clone();
                set_search(m, query);
                return None;
            }
            let query = s.text.clone();
            let selected = s.sel - s.recent.len();
            let found_index = *s.hits.get(selected)?;
            if matches!(&s.purpose, SearchPurpose::All) {
                remember_search(&query);
            }
            let f = m.index.get(found_index)?;
            let (section, row) = (f.section, f.row.clone());
            if !search_result_opens_menu(&row) {
                return activate(g, m, row, k == 4);
            }
            end_search(m);
            go_to(m, section, row.clone());
            return activate(g, m, row, k == 4);
        }
        _ => {}
    }
    None
}

fn activate(
    g: &Game,
    m: &mut Menu,
    row: Row,
    right: bool,
) -> Option<Box<dyn FnOnce() -> String + Send>> {
    if PICK_ROW_BINDING.load(Ordering::Relaxed) {
        let action = match &row {
            Row::Action(action) => Some(*action),
            Row::Section(section) => Some(page_binding_action(*section)),
            _ => None,
        };
        if let Some(action) = action {
            if !row_binding_supported(action) {
                PICK_ROW_BINDING.store(false, Ordering::Relaxed);
                m.status = tr("This row already has a dedicated hotkey setting").into();
                return None;
            }
            PICK_ROW_BINDING.store(false, Ordering::Relaxed);
            let started = crate::hotkey::begin_capture(action);
            m.status = if started {
                tr("Press a key to bind this row. Esc cancels.").into()
            } else {
                tr("This row cannot be bound").into()
            };
            rebuild(m);
            return None;
        }
    }
    let mut job: Option<Box<dyn FnOnce() -> String + Send>> = None;
    match row {
        Row::KeyBinding(index) => {
            if let Some(binding) = crate::hotkey::row_bindings_snapshot().get(index).copied() {
                if right {
                    let _ = crate::hotkey::cycle_row_binding_context(binding.action);
                    crate::settings::save();
                    rebuild(m);
                } else if crate::hotkey::begin_capture(binding.action) {
                    m.status =
                        tr("Press a key to change this binding. Esc cancels, Backspace clears.")
                            .into();
                    rebuild(m);
                }
            }
        }
        Row::KeyBindingGameInput(index) => {
            if let Some(binding) = crate::hotkey::row_bindings_snapshot().get(index).copied()
                && let Some(keep) = crate::hotkey::toggle_row_binding_keep_from_game(binding.action)
            {
                crate::settings::save();
                m.status = format!(
                    "{}: {}",
                    tr("Keep From Game"),
                    tr(if keep { "Allowed" } else { "Blocked" })
                );
                rebuild(m);
            }
        }
        Row::KeyBindingPad(index) => {
            if let Some(binding) = crate::hotkey::row_bindings_snapshot().get(index).copied()
                && crate::hotkey::begin_row_pad_capture(binding.action)
            {
                m.status =
                    tr("Hold one controller button, then press another. B alone cancels.").into();
            }
        }
        Row::Action(ADD_ROW_BINDING_ACTION) => {
            PICK_ROW_BINDING.store(true, Ordering::Relaxed);
            m.status =
                tr("Go to an action or page link and press Enter, then press the key to bind")
                    .into();
        }
        Row::Action(CLEAR_ROW_BINDINGS_ACTION) => {
            crate::hotkey::clear_row_bindings();
            crate::settings::save();
            m.status = tr("All row bindings cleared").into();
            rebuild(m);
        }
        Row::FavoriteEntry(favorite) => match favorite {
            Favorite::Action(i) => {
                let section = action_section(i)?;
                go_to(m, Some(section), Row::Action(i));
                return activate(g, m, Row::Action(i), right);
            }
            Favorite::Section(k) => {
                if let Some((key, version)) = newtag_for_row(&Row::Section(k)) {
                    crate::newtags::mark_seen(key, version);
                }
                go_to(m, parent(k), Row::Section(k));
            }
            Favorite::Slot(k) => return activate(g, m, Row::Slot(k), right),
            Favorite::Catalog(kind, hash) => {
                return activate(g, m, Row::Catalog(kind, hash), right);
            }
            Favorite::Variant {
                model_hash,
                set,
                item,
                preset,
                ..
            } => return activate_variant_favorite(g, m, model_hash, set, item, preset),
            Favorite::CatalogGroup { kind, path } => {
                enter_catalog_group(m, kind, path);
            }
            Favorite::VariantGroup { model_hash, group } => {
                enter_variant_group(g, m, model_hash, &group);
            }
        },
        Row::FavoriteCommand(command) => job = favorite_command(g, m, command),
        Row::Search => {
            if let Some((key, version)) = newtag_for_row(&Row::Search) {
                crate::newtags::mark_seen(key, version);
            }
            start_search(m)
        }
        Row::Action(i) if i < 3 || i == 45 => {
            let i = if i == 45 { 3 } else { i };
            if i == 2 {
                crate::spawn::appearance(g);
            }
            m.at = Some([Kind::Prop, Kind::Building, Kind::Vehicle, Kind::Person][i]);
            m.path.clear();
            m.sel.push(0);
            rebuild(m);
        }
        Row::Action(441) => {
            let entries = crate::outfit::runtime_wardrobe_snapshot();
            if entries.is_empty() {
                m.status = tr("Refresh the runtime clothing and tattoo catalog first").into();
            } else {
                m.wardrobe = Some(entries);
                m.sel.push(0);
                rebuild(m);
            }
        }
        Row::Action(REFRESH_VEHICLE_PARTS_ACTION) => {
            refresh_current_vehicle_parts(g, m);
            rebuild(m);
        }
        Row::Action(BROWSE_VEHICLE_PARTS_ACTION) => {
            m.available_slot = None;
            m.show_global_parts = false;
            let scan_id = PARTS_SCAN_ID.fetch_add(1, Ordering::SeqCst) + 1;
            let g = *g;
            job = Some(Box::new(move || match read_available_vehicle_parts(&g) {
                Ok((model_hash, parts)) => {
                    let status = if parts.is_empty() {
                        tr("No compatible runtime parts found").into()
                    } else {
                        format!(
                            "{}: {} · 0x{model_hash:016X}",
                            tr("Available parts"),
                            parts.len()
                        )
                    };
                    let mut menu = MENU.lock().unwrap();
                    if PARTS_SCAN_ID.load(Ordering::SeqCst) != scan_id
                        || menu.section != Some(CURRENT_VEHICLE_PARTS_SECTION)
                    {
                        return String::new();
                    }
                    menu.available_parts = Some((model_hash, parts));
                    menu.available_slot = None;
                    if let Some(selected) = menu.sel.last_mut() {
                        *selected = 0;
                    }
                    rebuild(&mut menu);
                    status
                }
                Err(message) => {
                    let mut menu = MENU.lock().unwrap();
                    if PARTS_SCAN_ID.load(Ordering::SeqCst) != scan_id
                        || menu.section != Some(CURRENT_VEHICLE_PARTS_SECTION)
                    {
                        return String::new();
                    }
                    menu.available_parts = None;
                    menu.available_slot = None;
                    if let Some(selected) = menu.sel.last_mut() {
                        *selected = 0;
                    }
                    rebuild(&mut menu);
                    tr(message).into()
                }
            }));
        }
        Row::Action(BACK_TO_INSTALLED_PARTS_ACTION) => {
            PARTS_SCAN_ID.fetch_add(1, Ordering::SeqCst);
            m.available_parts = None;
            m.available_slot = None;
            m.show_global_parts = false;
            if let Some(selected) = m.sel.last_mut() {
                *selected = 0;
            }
            refresh_current_vehicle_parts(g, m);
            rebuild(m);
        }
        Row::Action(BACK_TO_PART_SLOTS_ACTION) => {
            PARTS_SCAN_ID.fetch_add(1, Ordering::SeqCst);
            m.available_slot = None;
            m.show_global_parts = false;
            if let Some(selected) = m.sel.last_mut() {
                *selected = 0;
            }
            rebuild(m);
        }
        Row::Action(BROWSE_ALL_GAME_PARTS_ACTION) => {
            let Some(slot_hash) = m.available_slot else {
                m.status = tr("Select a slot first").into();
                return None;
            };
            let scan_id = PARTS_SCAN_ID.fetch_add(1, Ordering::SeqCst) + 1;
            let g = *g;
            m.status = tr("Scanning the runtime game-part catalog").into();
            job = Some(Box::new(
                move || match crate::spawn::runtime_game_parts_for_slot(&g, slot_hash) {
                    Some(parts) => {
                        let status = if parts.is_empty() {
                            tr("No compatible runtime parts found").into()
                        } else {
                            format!(
                                "{}: {} · {} 0x{slot_hash:08X}",
                                tr("Available parts"),
                                parts.len(),
                                tr("Slot")
                            )
                        };
                        let mut menu = MENU.lock().unwrap();
                        if PARTS_SCAN_ID.load(Ordering::SeqCst) != scan_id
                            || menu.section != Some(CURRENT_VEHICLE_PARTS_SECTION)
                            || menu.available_slot != Some(slot_hash)
                        {
                            return String::new();
                        }
                        menu.global_parts = Some((slot_hash, parts));
                        menu.show_global_parts = true;
                        if let Some(selected) = menu.sel.last_mut() {
                            *selected = 0;
                        }
                        rebuild(&mut menu);
                        status
                    }
                    None => {
                        let mut menu = MENU.lock().unwrap();
                        if PARTS_SCAN_ID.load(Ordering::SeqCst) != scan_id
                            || menu.section != Some(CURRENT_VEHICLE_PARTS_SECTION)
                            || menu.available_slot != Some(slot_hash)
                        {
                            return String::new();
                        }
                        menu.show_global_parts = false;
                        rebuild(&mut menu);
                        tr("Could not read all game parts from runtime").into()
                    }
                },
            ));
        }
        Row::Action(BACK_TO_KIT_PARTS_ACTION) => {
            PARTS_SCAN_ID.fetch_add(1, Ordering::SeqCst);
            m.show_global_parts = false;
            if let Some(selected) = m.sel.last_mut() {
                *selected = 0;
            }
            rebuild(m);
        }
        Row::Action(430) => {
            if m.cats[Kind::Anim as usize].is_empty() {
                m.status = tr("Animations").to_string() + ": animations.tsv not found";
            }
            m.at = Some(Kind::Anim);
            m.path.clear();
            m.sel.push(0);
            rebuild(m);
        }
        Row::Section(k) => {
            if let Some((key, version)) = newtag_for_row(&Row::Section(k)) {
                crate::newtags::mark_seen(key, version);
            }
            PARTS_SCAN_ID.fetch_add(1, Ordering::SeqCst);
            m.section = Some(k);
            m.sel.push(0);
            crate::gaps::section_entered(g, k);
            if k == CURRENT_VEHICLE_PARTS_SECTION {
                m.available_parts = None;
                m.available_slot = None;
                m.show_global_parts = false;
                refresh_current_vehicle_parts(g, m);
            } else {
                m.available_parts = None;
                m.available_slot = None;
                m.show_global_parts = false;
            }
            rebuild(m);
        }
        Row::WeatherType(index) => {
            m.status = crate::toggles::set_weather(index + 1);
        }
        Row::Part(_) => {
            m.status = tr("Read-only: displayed item and slot hashes; nothing was changed.").into();
        }
        Row::AvailableSlot(slot) => {
            if right {
                m.status = tr("Enter a slot to see its runtime-listed parts").into();
                return None;
            }
            m.available_slot = Some(slot);
            m.show_global_parts = false;
            if let Some(selected) = m.sel.last_mut() {
                *selected = 0;
            }
            rebuild(m);
        }
        Row::AvailablePart(k) => {
            if right {
                m.status = tr("Press Enter to fit this runtime part").into();
                return None;
            }
            let Some((model_hash, parts)) = m.available_parts.as_ref() else {
                m.status = tr("Refresh available parts first").into();
                return None;
            };
            let (model_hash, Some(part)) = (*model_hash, parts.get(k).copied()) else {
                return None;
            };
            let g = *g;
            job = Some(Box::new(move || {
                let Some(vehicle) = crate::spawn::current_player_vehicle(&g) else {
                    return tr("Get in a vehicle first").into();
                };
                match crate::spawn::fit_runtime_part(&g, vehicle, model_hash, part) {
                    crate::spawn::RuntimePartFitOutcome::Installed => format!(
                        "{} 0x{:08X} · {} 0x{:08X}",
                        tr("Installed part"),
                        part.item_hash,
                        tr("Slot"),
                        part.slot_hash.unwrap_or_default()
                    ),
                    crate::spawn::RuntimePartFitOutcome::AlreadyInstalled => {
                        tr("Selected part is already installed").into()
                    }
                    crate::spawn::RuntimePartFitOutcome::VehicleChanged => {
                        tr("Vehicle changed; refresh available parts").into()
                    }
                    crate::spawn::RuntimePartFitOutcome::NotCompatible => {
                        tr("Selected part is not in this model's runtime catalog").into()
                    }
                    crate::spawn::RuntimePartFitOutcome::ReadFailed => {
                        tr("Could not read the current installed parts").into()
                    }
                    crate::spawn::RuntimePartFitOutcome::Unverified => {
                        tr("Part install could not be verified").into()
                    }
                }
            }));
        }
        Row::GlobalPart(k) => {
            if right {
                m.status = tr("Press Enter to fit this runtime part").into();
                return None;
            }
            let Some((model_hash, _)) = m.available_parts.as_ref() else {
                m.status = tr("Browse parts for this vehicle").into();
                return None;
            };
            let Some((slot_hash, parts)) = m.global_parts.as_ref() else {
                m.status = tr("Browse all game parts in this slot").into();
                return None;
            };
            let (model_hash, slot_hash, Some(part)) =
                (*model_hash, *slot_hash, parts.get(k).copied())
            else {
                return None;
            };
            if m.available_slot != Some(slot_hash) {
                m.status = tr("Select a slot first").into();
                return None;
            }
            let g = *g;
            job = Some(Box::new(move || {
                let Some(vehicle) = crate::spawn::current_player_vehicle(&g) else {
                    return tr("Get in a vehicle first").into();
                };
                match crate::spawn::fit_runtime_catalog_part(&g, vehicle, model_hash, part) {
                    crate::spawn::RuntimePartFitOutcome::Installed => format!(
                        "{} 0x{:08X} · {} 0x{:08X}",
                        tr("Installed part"),
                        part.item_hash,
                        tr("Slot"),
                        slot_hash
                    ),
                    crate::spawn::RuntimePartFitOutcome::AlreadyInstalled => {
                        tr("Selected part is already installed").into()
                    }
                    crate::spawn::RuntimePartFitOutcome::VehicleChanged => {
                        tr("Vehicle changed; refresh available parts").into()
                    }
                    crate::spawn::RuntimePartFitOutcome::NotCompatible => {
                        tr("Selected part is not in this slot's runtime catalog").into()
                    }
                    crate::spawn::RuntimePartFitOutcome::ReadFailed => {
                        tr("Could not read the current installed parts").into()
                    }
                    crate::spawn::RuntimePartFitOutcome::Unverified => {
                        tr("Part install could not be verified").into()
                    }
                }
            }));
        }
        Row::Catalog(kind, hash) => {
            end_search(m);
            let Some(i) = go_to_catalog(m, kind, hash) else {
                m.status = format!("{} · 0x{hash:016X}", tr("Unavailable catalog entry"));
                return None;
            };
            return activate(g, m, Row::Leaf(i), right);
        }
        Row::CatalogGroup(kind, path) => {
            end_search(m);
            enter_catalog_group(m, kind, path);
        }
        Row::Group(t, _) => {
            m.path.push(t);
            m.sel.push(0);
            rebuild(m);
        }
        Row::Leaf(i) => {
            let kind = m.at.unwrap_or(Kind::Prop);
            let e = &m.cats[kind as usize][i];
            let (name, hash, size) = (e.name.clone(), e.hash, e.size);
            if kind == Kind::Person {
                m.status = crate::people::choose(hash, &name);
                return None;
            }
            if kind == Kind::Anim {
                let g = *g;
                job = Some(Box::new(move || crate::anim::play(&g, hash, &name)));
                return job;
            }
            let variants = if kind == Kind::Vehicle {
                crate::spawn::unique_variants(g, hash)
            } else {
                vec![]
            };
            if variants.is_empty() {
                let g = *g;
                job = Some(Box::new(move || spawn_entry(&g, kind, &name, hash, size)));
            } else {
                m.var = Some((i, variants));
                m.sel.push(0);
                rebuild(m);
            }
        }
        Row::VarGroup(g, _) => {
            m.var_group = Some(g);
            m.sel.push(0);
            rebuild(m);
        }
        Row::Var(k) => {
            if let Some((i, l)) = m.var.clone() {
                let e = &m.cats[Kind::Vehicle as usize][i];
                let (name, hash, size) = (e.name.clone(), e.hash, e.size);
                let item = k.checked_sub(1).and_then(|j| l.get(j).cloned());
                let g = *g;
                job = Some(Box::new(move || match item {
                    None => spawn_entry(&g, Kind::Vehicle, &name, hash, size),
                    Some((set, item, preset)) => {
                        spawn_unique(&g, &name, hash, size, &set, item, preset)
                    }
                }));
            }
        }
        Row::Action(i @ (20 | 21 | 34)) => {
            m.cars = Some((i, owned_cars(g)));
            m.sel.push(0);
            rebuild(m);
        }
        Row::Action(i @ (50 | 65 | 79)) => {
            m.pick = Some(match i {
                50 => 0,
                65 => 1,
                _ => 2,
            });
            m.sel.push(0);
            rebuild(m);
        }
        Row::Action(7) => {
            m.slots = true;
            m.sel.push(0);
            rebuild(m);
        }
        Row::Action(8) => {
            let g = *g;
            job = Some(Box::new(move || crate::positions::go_last(&g)));
        }
        Row::Slot(k) => {
            if slot_action_changes_search_catalog(crate::positions::is_saved(k), right) {
                if m.search.is_some() {
                    end_search(m);
                }
                m.index.clear();
            }
            let g = *g;
            job = Some(Box::new(move || crate::positions::activate(&g, k, right)));
        }
        Row::Action(89) => {
            m.saved = true;
            m.sel.push(0);
            rebuild(m);
        }
        Row::Saved(k) => {
            let g = *g;
            job = Some(Box::new(move || {
                crate::people::saved_activate(&g, k, right)
            }));
        }
        Row::WardrobeItem(k) => {
            if let Some(entry) = m.wardrobe.as_ref().and_then(|items| items.get(k)).copied() {
                m.status = format!(
                    "{} 0x{:08X} · {} 0x{:08X} · {} 0x{:08X}",
                    tr("Selected clothing / tattoo item"),
                    entry.item_hash,
                    tr("Slot / tattoo zone"),
                    entry.slot_or_tag_hash,
                    tr("Default variant"),
                    entry.variant_hash,
                );
            }
        }
        Row::Pick(w, k) => {
            job = Some(Box::new(move || {
                if w == 0 {
                    crate::character::pick_bond(k)
                } else {
                    crate::character::pick_temper_for(w - 1, k)
                }
            }))
        }
        Row::Car(k) => {
            if let Some((what, l)) = m.cars.take()
                && let Some((root, label)) = l.get(k).cloned()
            {
                let g = *g;
                job = Some(Box::new(move || {
                    let Ok(ped) = crate::game::player_ped(&g) else {
                        return "no player".into();
                    };
                    match what {
                        21 => match crate::garage::remove_car(&g, ped, root) {
                            Ok(n) => format!("removed {label} ({n} items)"),
                            Err(e) => format!("remove failed: {e}"),
                        },
                        34 => crate::garage::call_car(&g, ped, root)
                            .unwrap_or_else(|e| format!("call failed: {e}")),
                        _ => match crate::garage::copy_car(&g, ped, root) {
                            Ok(s) => format!("{label}: {s}"),
                            Err(e) => format!("copy failed: {e}"),
                        },
                    }
                }));
                m.sel.pop();
                rebuild(m);
            }
        }
        Row::VehicleBuild(index) => {
            let Some(build) = crate::vehicle_build_store::snapshot()
                .builds
                .get(index)
                .cloned()
            else {
                m.status = tr("Saved build not found").into();
                return None;
            };
            let g = *g;
            job = Some(Box::new(move || match vehicle_build_activation(right) {
                VehicleBuildActivation::ApplyCurrent => apply_vehicle_build(&g, &build),
                VehicleBuildActivation::SpawnSaved => spawn_saved_vehicle_build(&g, &build),
            }));
        }
        Row::Action(PANEL_OPACITY_ACTION) if right => {
            job = Some(Box::new(|| step_panel_opacity(true)));
        }
        Row::Action(MENU_FONT_ACTION) if right => {
            job = Some(Box::new(|| step_menu_font(true)));
        }
        Row::Action(54) if right => job = Some(Box::new(crate::people::cycle_near)),
        Row::Action(i)
            if FLY_KEYS.iter().any(|f| f.0 == i) && !crate::toggles::is_on(i - TOGGLE) =>
        {
            let g = *g;
            job = Some(Box::new(move || {
                let s = run_action(&g, i);
                if crate::toggles::is_on(i - TOGGLE) {
                    close_with(FLY_KEYS.iter().find(|f| f.0 == i).map_or("", |f| f.1));
                }
                s
            }));
        }
        Row::Action(47) if right => job = Some(Box::new(crate::people::cycle_squad)),
        #[cfg(feature = "experiments")]
        Row::Action(223) if right => job = Some(Box::new(|| crate::dive::step_landing(true))),
        #[cfg(feature = "experiments")]
        Row::Action(224) if right => job = Some(Box::new(|| crate::scene::step(true))),
        Row::Action(98) => {
            end_search(m);
            m.index.clear();
            let g = *g;
            job = Some(Box::new(move || run_action(&g, 98)));
        }
        Row::Action(i) => {
            let g = *g;
            job = Some(Box::new(move || run_action(&g, i)));
        }
    }
    job
}

const FLY_KEYS: [(usize, &str); 3] = [
    (
        TOGGLE + 35,
        "Free camera, also F2 (F2 again: it stays, you move): WASD / left stick move, Space/Ctrl or A/X up/down, Shift or L3 faster, mouse / right stick look",
    ),
    (
        TOGGLE + 39,
        "Fly: WASD / left stick along the camera, Space or A up, Ctrl or X down, Shift or L3 faster",
    ),
    (
        TOGGLE + 23,
        "Noclip, also F1: WASD / left stick move, Space/Ctrl or A/X up/down, Shift or L3 faster",
    ),
];

pub(crate) fn pad_back() {
    let root = {
        let m = MENU.lock().unwrap();
        m.at.is_none()
            && m.section.is_none()
            && m.pick.is_none()
            && !m.slots
            && !m.saved
            && m.cars.is_none()
            && m.var.is_none()
            && m.wardrobe.is_none()
            && m.search.is_none()
    };
    remote(if root { "close" } else { "back" });
}

fn close_with(hint: &'static str) {
    let mut m = MENU.lock().unwrap();
    m.open = false;
    OPEN.store(false, Ordering::Relaxed);
    crate::hotkey::reset_capture();
    FAVORITES_ACTIVE.store(false, Ordering::Relaxed);
    end_search(&mut m);
    KEYS.lock().unwrap().clear();
    *TOAST_CLOSED.lock().unwrap() = Some((tr(hint).to_string(), std::time::Instant::now()));
}

fn help(m: &Menu, r: &Row) -> &'static str {
    tr(help_en(m, r))
}

fn help_en(m: &Menu, r: &Row) -> &'static str {
    match r {
        Row::Section(k) => SECTIONS[*k].1,
        Row::WeatherType(_) => "Press Enter to set this weather. The game option returns control to the normal weather cycle.",
        Row::FavoriteCommand(FavoriteCommand::AddFavorite) => "Search all menu rows; Enter adds the selected result, and Right opens it.",
        Row::FavoriteCommand(FavoriteCommand::AllSwitchesOn) => "Press twice within three seconds to set every favorited switch on; non-switch rows are ignored.",
        Row::FavoriteCommand(FavoriteCommand::AllSwitchesOff) => "Press twice within three seconds to set every favorited switch off; non-switch rows are ignored.",
        Row::FavoriteCommand(FavoriteCommand::RemoveAll) => "Press twice within three seconds to remove every saved favorite and its custom name.",
        Row::FavoriteEntry(Favorite::Variant { .. } | Favorite::VariantGroup { .. }) => catalog_help_en(Kind::Vehicle),
        Row::FavoriteEntry(favorite) => favorite_row(favorite).map_or("", |row| help_en(m, &row)),
        Row::Catalog(kind, _) | Row::CatalogGroup(kind, _) => catalog_help_en(*kind),
        Row::KeyBinding(_) => "Enter captures a keyboard key. Hold Ctrl, Alt or Shift while pressing it to bind a modifier combo. Left cycles the controller combo; Right cycles Always, On Foot and In a Vehicle. Choose Off to clear that input. Backspace during key capture clears the keyboard key.",
        Row::KeyBindingGameInput(_) => "Press Enter to choose whether this bound key also reaches the game. The setting applies only in the binding's selected context.",
        Row::KeyBindingPad(_) => "Press Enter, hold a controller button and press a second button to bind the pair. Press B alone to cancel. The buttons still reach the game while you capture.",
        Row::VehicleBuild(_) => "Enter applies the saved slots to the current vehicle with the same model and slot list. Right spawns the saved vehicle and restores its recorded slots and dirt after world activation. Use the configured rename key or Delete to manage the saved build. Snapshots remain partial.",
        Row::Action(i) => match *i {
            KEEP_WEATHER_ACTION => "Reapplies the selected Vidi weather every 500 ms if a mission or script changes it. Selecting Game turns this off and returns weather control to the game.",
            SAVE_VEHICLE_BUILD_ACTION => "Captures the current vehicle's runtime-listed slots, including known empty slots, and its dirt level. Kit identity and loose extra parts are not stored.",
            EXPAND_VEHICLE_BUILDS_ACTION => "Adds ten library slots, up to a limit of 200.",
            WEATHER_FIX_ACTION => "Repairs weather locks and schedule holds on build 1.0.2.1. Runs only in free roam, leaves the Vidi weather picker alone, and waits before releasing stuck weather.",
            CLEAN_RECORDING_ACTION => "Hides all Vidi overlays, prompts, notifications, gauges, ESP and enemy blips. Press F7 to toggle it while the game is focused. The game's own HUD and blips remain visible.",
            HOLIDAY_SNOW_ACTION => "Turns the procedural two-layer banner snow on or off (off by default). The setting is saved; off freezes the snow and leaves the holiday lights steady on.",
            THEME_CYCLE_ACTION => "Selects the next built-in theme or valid local .ini theme. Left/Right cycles the active theme and the selected theme is saved.",
            PANEL_OPACITY_ACTION => "Left / Right: set the dark menu background opacity from 65% to 100%; lower opacity shows more of the game.",
            MENU_FONT_ACTION => "Left / Right: choose the GTA VI Art Deco default, Chalet 1960, Arial or Segoe UI; the selection is saved.",
            THEME_RELOAD_ACTION => "Rescans up to 32 small .ini files. Imports and chained variables resolve only from these enumerated local themes. Arbitrary paths, media and executable content are ignored.",
            WEATHER_SEASON_ACTION => "Follow the story forward, or pin one of the eight season phases. Seasonal changes are applied only in free roam and only when no script or Vidi weather setting owns the weather.",
            WEATHER_LET_GO_ACTION => "When enabled, releases weather locks after missions, loading, or a stuck-weather timeout. Runs only in free roam and only when another game system or Vidi does not own the weather.",
            WEATHER_TIMED_ACTION => "Restores the game's timed-weather schedule behavior while the fix is enabled. Vidi restores the original bytes when this option is disabled or the mod shuts down.",
            WEATHER_LET_GO_NOW_ACTION => "Immediately attempts to release a detected stuck weather lock. It skips missions, activities, scripted changes, loading, and weather controlled by Vidi; for a timed change it clears the game's stay-after flag so the cycle can resume.",
            WEATHER_STATUS_ACTION => "Shows whether the repair is active, waiting for a game-owned weather change, or unavailable on this build.",
            WEATHER_SEASON_NOW_ACTION => "Shows the active season phase read from the game's weather tables.",
            WEATHER_STORY_SEASON_ACTION => "Shows the current story progression season target.",
            WEATHER_LOCK_ACTION => "Shows which system currently owns or holds the weather.",
            WEATHER_SESSION_ACTION => "Counts weather season changes, released locks, and cleared stale schedule holds during this session.",
            ADD_ROW_BINDING_ACTION => "Choose an action row from any menu page, press Enter, then press a supported keyboard key. Bindings run while the menu is closed.",
            CLEAR_ROW_BINDINGS_ACTION => "Remove all configurable row bindings.",
            REFRESH_VEHICLE_PARTS_ACTION => "Refresh the current vehicle's installed parts from runtime. This is read-only.",
            FIX_VEHICLE_TYRES_ACTION => "Fixes tyre indices 0 through 7 on the vehicle you are driving. A completed native call is not visual confirmation that each tyre was repaired.",
            BULLETPROOF_TYRES_ACTION => "Prevents tyres from bursting on the vehicle you are driving. Vehicle invincibility and this toggle share the same game flag, so either one keeps bursting disabled.",
            NITROUS_PART_ACTION => "Fits basic nitrous in the current vehicle or removes the part in its Boost slot; checks the runtime slot before and after the change.",
            ENGINE_POWER_ACTION => "Left / Right: set engine power from x1 to x50. It applies while you are driving; x1 restores the normal multiplier.",
            TOP_SPEED_BOOST_ACTION => "Left / Right: add 0–100% top speed to the vehicle you are driving. Applied when you enter a vehicle and when you change this value.",
            BRAKE_POWER_ACTION => "Left / Right: stock, 2x, 3x, 5x, 10x or Instant braking for the road vehicle you drive.",
            GRIP_ACTION => "Left / Right: set downforce from 1.0x to 5.0x for a grounded road vehicle you drive. It skips menu, noclip, air, water, overturned vehicles, and low speed.",
            VEHICLE_JUMP_ACTION => "Press Enter to launch the road vehicle you are driving. It preserves horizontal speed, uses the selected height, and recharges for one second.",
            VEHICLE_JUMP_HEIGHT_ACTION => "Left / Right: choose a vehicle jump height from 1.0 to 10.0 metres in 0.5 metre steps.",
            VEHICLE_JUMP_KEY_ACTION => "Press Enter to bind or rebind Vehicle Jump. It is off by default. Letters except W/A/S/D, digits, punctuation and F1–F12 are supported. Reserved or duplicate keys are rejected. Esc cancels; Backspace clears. It runs with the menu closed.",
            crate::hotkey::WAYPOINT_ACTION => "Press Enter to capture a key for Teleport to Waypoint. The binding is unset by default. Letters except W/A/S/D, digits, punctuation and F1–F12 are supported. Menu keys, First Person and Vehicle Jump keys cannot be reused. Esc cancels and Backspace clears.",
            crate::hotkey::WAYPOINT_PAD_ACTION | crate::hotkey::UNDO_TELEPORT_PAD_ACTION | crate::hotkey::AUTODRIVE_WAYPOINT_PAD_ACTION | crate::hotkey::VEHICLE_JUMP_PAD_ACTION => "Choose a controller combo for this action. Combos are edge-triggered while the menu is closed. Choices already used by First Person, Prone, the menu toggle or another action are skipped.",
            crate::hotkey::UNDO_TELEPORT_ACTION => "Press Enter to capture a key for Undo Last Teleport. The binding is unset by default. Letters except W/A/S/D, digits, punctuation and F1–F12 are supported. Menu keys, First Person and Vehicle Jump keys cannot be reused. Esc cancels and Backspace clears.",
            crate::hotkey::AUTODRIVE_WAYPOINT_ACTION => "Press Enter to capture a key for Auto Drive to Waypoint. The binding is unset by default. Letters except W/A/S/D, digits, punctuation and F1–F12 are supported. Menu keys, First Person and Vehicle Jump keys cannot be reused. Esc cancels and Backspace clears.",
            SUPER_JUMP_ACTION => "Controls continuous jump height and protects against damage and ragdoll through one second after landing. It ends if you teleport, enter a vehicle, die, swim, climb or use noclip.",
            CLEAR_IDENTIFICATION_ACTION => "On game build 1.0.2.1, scans active police heat records and clears only stored clothing, appearance and vehicle identity fields. The weapon indicator and wanted level are left unchanged. This has not been verified in a live game session yet.",
            CLEAR_HEAT_ACTION => "On game build 1.0.2.1, scans validated active police heat records and clears their heat tier. Wanted level is left unchanged. This has not been verified in a live game session yet.",
            CLOTHING_ICON_ACTION => "Off: the police forget your clothes and the clothing icon disappears. On: restores only values still zero. Applies to this heat and build 1.0.2.1 only.",
            APPEARANCE_ICON_ACTION => "Off: the police forget your hair, face, hat and glasses and the appearance icon disappears. On: restores only values still zero. Applies to this heat and build 1.0.2.1 only.",
            VEHICLE_ICON_ACTION => "Off: the police forget the vehicle they saw and the vehicle icon disappears. On: restores only values still zero. Applies to this heat and build 1.0.2.1 only.",
            crate::newtags::NEW_TAGS_ACTION => "Shows NEW tags for the mapped Kerosene 0.13.0 and 0.13.1 features until you have seen them. A tag is seen after the row stays selected for 0.6 seconds or you use it. Opening a newly tagged page marks that page seen. A dot on a page means new content is further inside.",
            crate::newtags::MARK_ALL_ACTION => "Marks every mapped NEW tag in the current Kerosene 0.13 series as seen and saves that state.",
            SUPER_JUMP_HEIGHT_ACTION => "Left / Right: choose a target height from 2 to 50 metres. The game limits the actual peak above about 20 metres.",
            SUPER_JUMP_FORWARD_ACTION => "Adds forward speed so the jump leaves at about 45 degrees in your direction of movement, or facing if stationary.",
            #[cfg(feature = "experiments")]
            SUPER_JUMP_EXPLOSIVE_ACTION => "Explodes once at your feet after a landing from at least 1.5 metres. At 8 metres or more, smaller blasts form a ring. You remain protected while nearby entities can be damaged.",
            BROWSE_VEHICLE_PARTS_ACTION if m.available_parts.is_some() => "Refreshes compatible parts from the live runtime catalog for the current vehicle model.",
            BROWSE_VEHICLE_PARTS_ACTION => "Lists the slots and parts accepted by the current vehicle's live mod kit. Names are not available, so hashes are shown.",
            BACK_TO_INSTALLED_PARTS_ACTION => "Returns to the read-only list of parts currently installed on this vehicle.",
            BACK_TO_PART_SLOTS_ACTION => "Returns to the runtime-discovered slots for this vehicle model.",
            BROWSE_ALL_GAME_PARTS_ACTION => "Classifies the live item registry for this slot using the game's item-to-slot native; names are not available.",
            BACK_TO_KIT_PARTS_ACTION => "Returns to parts listed by the current vehicle's mod kit.",
            454 => "Spawn a real vehicle and put the player in its driver seat. Off leaves the player where they are, unless replacing the spawned vehicle they are using.",
            455 => "Remove the advanced tracker slot from newly spawned real vehicles; on by default. A static fallback is left alone.",
            456 => "Keep only the newest vehicle spawned by this menu when on. Occupied, owned, or unverifiable earlier vehicles are preserved.",
            457 => "Lower the spawned vehicle limit by one, down to 2. The limit is used when Replace Previous is off.",
            458 => "Raise the spawned vehicle limit by one, up to 50. The limit is used when Replace Previous is off.",
            459 => "Delete the last vehicle created by this spawner. Occupied, owned, or unverifiable vehicles are preserved.",
            k @ 240..=crate::gaps::LAST => crate::gaps::help(k),
            143 => "Left / Right: the game's own, off, or a black, red, pink, cyan or orange edge (saved)",
            145 => "Left / Right: how far time slows while Focus is active (saved); it can only slow more than the game does",
            200 => {
                #[cfg(feature = "skills")]
                { "Loads the character's skill ranks and gym levels into the rows below" }
                #[cfg(not(feature = "skills"))]
                { "" }
            }
            201..=204 => {
                #[cfg(feature = "skills")]
                { "Left / Right: 0 to 100; Apply skill ranks writes it" }
                #[cfg(not(feature = "skills"))]
                { "" }
            }
            205 => {
                #[cfg(feature = "skills")]
                { "Writes the four skill ranks for the character you play (saves are backed up first)" }
                #[cfg(not(feature = "skills"))]
                { "" }
            }
            206..=208 => {
                #[cfg(feature = "skills")]
                { "Left / Right: 1 to 5; Apply gym levels writes it" }
                #[cfg(not(feature = "skills"))]
                { "" }
            }
            209 => {
                #[cfg(feature = "skills")]
                { "Writes the gym levels for the character you play (saves are backed up first)" }
                #[cfg(not(feature = "skills"))]
                { "" }
            }
            210 => {
                #[cfg(feature = "skills")]
                { "Every skill rank to 100 and every gym level to 5, then writes them (saves are backed up first)" }
                #[cfg(not(feature = "skills"))]
                { "" }
            }
            220 => "The game's own prone stance: lie down, crawl with the stick, get up again; also F3 or the controller button below",
            221 => "Experimental: the game stands you up when you hold a gun lying down; this stops that while prone, so aiming and firing can be tried (saved)",
            222 => "Left / Right: the buttons that flip prone on the controller (saved); each still does its own thing in the game",
            230 => "Left / Right: how standing becomes prone (saved). Straight is the default. Crouch first is the released way.",
            231 => "Left / Right: how getting up is asked for (saved). Move first presses the stick forward when you are still, then stands. As it is now does not.",
            232 => "On by default. While you are lying down or getting up, the game does not see aim or fire. They come back as soon as the move has settled, so a trigger you are still holding fires then.",
            223 => {
                #[cfg(feature = "experiments")]
                { "Test: Enter dives straight ahead with the game's get-out-of-the-way move; Left / Right: how it ends (he gets up, or stays down in prone, in one of three ways); what the game does goes to the log" }
                #[cfg(not(feature = "experiments"))]
                { "" }
            }
            224 => {
                #[cfg(feature = "experiments")]
                { "Test: Enter plays this scene on you and the people standing within 6 m; Left / Right: another scene. Stand next to someone first. What happens goes to scene-record.txt" }
                #[cfg(not(feature = "experiments"))]
                { "" }
            }
            225 => {
                #[cfg(feature = "experiments")]
                { "Test: how your character is put into the scene. Try 'role only' first; if only the other person moves, try the next" }
                #[cfg(not(feature = "experiments"))]
                { "" }
            }
            226 => {
                #[cfg(feature = "experiments")]
                { "Test: which of the scene's people you are" }
                #[cfg(not(feature = "experiments"))]
                { "" }
            }
            227 => {
                #[cfg(feature = "experiments")]
                { "Test: Enter ends the scene that is running (it also ends by itself a few seconds after its length)" }
                #[cfg(not(feature = "experiments"))]
                { "" }
            }
            229 => "Modified edition (9 Dec 2026): prone by Zyder. WorldSmith by worldsmithh.",
            300 => "Left / Right: body height scale (adult floor 0.94 to 1.25, or game default; saved)",
            301 => "Left / Right: moves all 12 body fat sliders together (saved)",
            302 => "Left / Right: moves all 14 muscle sliders together (saved)",
            303 => "Temporarily show original appearance without losing your edits",
            304 => "Randomize body sliders within safe bounds",
            305 => "Randomize face sculpt bones within adult bounds",
            306 => "Reset body size and all 36 body sliders to game defaults",
            307 => "Reset all 30 face sculpt bone sliders to game defaults",
            308 => "Reset body size, body sliders and face sculpt to game defaults",
            309 => "Character Editor ported from Chiev VI and Modmee (KLVS & Z-ROX, SixNG / OpenVI)",
            310..=345 => "Left / Right: adjust body slider (-0.5 to +1.5; saved)",
            360..=389 => "Left / Right: sculpt face bone within adult bounds (saved)",
            400..=404 => "Save current character editor sliders to this preset slot",
            410..=414 => "Load character editor sliders from this preset slot",
            420 => "Choose the goal: map waypoint, last saved position, evade nearby police, or wander. The current target is retained until the goal changes.",
            421 => "Normal follows traffic rules; Fast skips lights; Aggressive keeps the fast style, avoids deliberate oncoming traffic, and lowers driver aggression from the old profile.",
            422 => "Left / Right: 72 to 324 km/h, or use the vehicle’s estimated maximum with no added speed cap.",
            423 => "Solo gives the task to you; Ghost adds an invisible driver; Partner puts the partner at the wheel and you in the front passenger seat.",
            434 => "Adds a police siren, lights and sound; press the horn to use it",
            435 => "Strong forward burst with a slight upward lift",
            436 => "Sets forward, sideways and upward velocity relative to the vehicle's facing",
            442 => "Copies clothes from the last spawned ped (10 m) or closest ped (3 m); same model only. Restore original outfit undoes it.",
            443 => "Restores the outfit saved before copying; it only applies to the same character model.",
            440 => "Scans the active character's loaded runtime wardrobe and tattoo catalogs; it does not use static item lists",
            441 => "Browse clothing and tattoo items loaded by the game. Enter selects an item and shows its hashes; applying it is not available yet",
            437..=439 | 460..=462 => "Left / Right: set this primary or secondary RGB channel from 0 to 255; Live Paint applies the nearest runtime paint for that slot",
            PRIMARY_PAINT_PRESET_ACTION => "Cycles the 13 named paint presets and applies the selected color to the primary slot when Live Paint is on",
            APPLY_PAINT_ACTION => "Applies the closest runtime paint item to both primary and secondary colors",
            SECONDARY_PAINT_FROM_PRIMARY_ACTION => "Copies the primary RGB color to secondary and applies it to the secondary slot",
            RESTORE_ORIGINAL_PAINT_ACTION => "Restores the four original paint slots captured before the first paint change on this vehicle",
            FULL_UPGRADE_RUNTIME_ACTION => "Applies only performance slots with exactly one part in the live vehicle kit. Slots with multiple parts are skipped because runtime data does not expose a verified stage ranking. Each fit is checked by reading the slot back.",
            LIVE_PAINT_ACTION => "When on, RGB and preset changes apply immediately; when off, change colors and use Apply paint",
            430 => "Pick a scenario animation by group: dance, sit, lean, smoke, phone, workout... It plays on whoever Play on points at",
            431 => "Ends the scenario animation that is playing",
            432 => "Who plays the animations you pick: you, or the nearest person",
            433 => "Plays the last animation again on the same target",
            POPUPS_ROW => "The lines that pop up while the menu is closed, for what a key did or what a key can do here: off hides every one of them (saved)",
            27 => "Spare ammo never runs out; you still reload",
            t @ TOGGLE.. => ["The clip never runs dry", "Never fall over", "Falls do not hurt", "Focus meter always full", "Explosions do not hurt you", "People walking around: Left / Right", "Moving cars: Left / Right; parked cars stay", "Nitrous never runs out", "Retired", "The police leave you alone", "Bullets explode", "The car you drive takes no damage", "Repairs your driven vehicle every second only when its engine, body, tank or tyres are damaged", "Keeps the car you drive spotless", "Everything moves in slow motion", "The clock stops", "Health comes back quickly", "Nobody reacts to you", "Hits, bumps and blasts do not knock you over", "Bullets do not hurt you", "Fire does not hurt you", "The tank of the car you drive stays full", "Clear sky, held", "Fly through anything: WASD or left stick, Space or A up, Ctrl or X down, Shift or L3 faster", "Weapons out where the game holsters them", "Retired: Reputation > Relationship status", "Keeps the suspect stars you have now", "Holds skip while a cutscene plays", "Presses Skip on the mission failed screen (offered from the third fail)", "First-person camera, on foot and in cars", "Cash on hand has no $20,000 cap", "Your speed in km/h and mph while you drive (menu closed)", "Sprint up to half again as fast", "You turn half see-through", "Drivers around you drive fast and hard", "Fly the camera: mouse or right stick turns, WASD or left stick, Space or A up, Ctrl or X down, Shift or L3 faster", "No HUD on screen", "Bullets set people on fire (the game's own cheat)", "Your punches and kicks send people flying", "Real flight: WASD or left stick along the camera, Space or A up, Ctrl or X down, Shift or L3 faster; no key hovers", "People within 40 m arm up and fight each other; off calms them", "Story characters around you can be killed (missions may break); off protects them again", "", "", "Every ammo type refilled to the maximum every second", "", "", "Red blips on the minimap and map for people fighting you, within 200 m; gone when they die or calm down", "Driving focus never runs out: its timer is held while you use it", "Tyres cannot burst on the vehicle you are driving; vehicle invincibility also keeps them protected", "Prevents ejection from motorcycles and bicycles as rider or passenger; restores the game's default when you get off"].get(t - TOGGLE).copied().unwrap_or(""),
            2 => "Pick any vehicle by name",
            8 => "Teleports you to the position saved last; Saved positions has 10 slots, Right on a slot saves there, Enter goes there",
            10 => "Sit in the vehicle you spawned last",
            3 => "Brings the closest car to you",
            22 => "The car you sit in becomes your active car",
            34 => "Delivers one of your garage cars to you",
            20 => "Duplicates an owned car into a free garage spot",
            21 => "Deletes an owned car for good",
            32 if TRACKED.load(Ordering::Relaxed) => "This car has an advanced tracker: remove it",
            32 => "Removes a tracker from the car you are in",
            19 => "A random look for the car you are in",
            33 => "Every part slot filled (a random part in each), new paint",
            90 => "Puts back the clothes Take off all clothes took off",
            12 => "Dirt colour of the last spawned vehicle: Left / Right",
            26 => "Nothing can hurt you",
            7 => "10 slots: Enter saves an empty one or takes you to a saved one; Right saves over it",
            5 => "50 m the way you face",
            6 => "Straight up 20 m",
            9 => "Jump to the waypoint you set on the map (your car comes along)",
            53 => "Jump to the end of the mission's GPS route",
            62 => "Skips the current mission stage, as the game's own skip",
            54 => "Right: next action; Enter applies it to everyone within 30 m. Delete needs a second Enter press within 3 s.",
            55 => "Left / Right: people, vehicles, loot (guns, ammo, cash, drugs) or all: police blue, hostile red, dead grey",
            56 => "How far ESP looks: Left / Right",
            30 => "Repairs the car you are in or next to",
            36 => "Puts the car back on its wheels",
            37 => "A big push forward",
            38 => "Fills the tank",
            39 => "Every dirt layer maxed: dirt, mud, inside, wet",
            40 => "Locks or unlocks the car you are in or next to",
            41 => "Left / Right: weather; Game hands it back",
            42 => "Where the menu sits on screen: Left / Right",
            80 => "Every toggle off, picks to defaults, Natural reputation, guards gone; saved positions and cars stay",
            43 => "Noclip and fly speed: Left / Right",
            83 => "Chest soft-body motion of adult bodies (everyone): Left / Right",
            84 => "Butt soft-body motion of adult bodies (everyone); above Game also more side to side: Left / Right",
            67 => "Starts or stops the engine of the car you are in",
            68 => "Headlights: game, always on, always off",
            69 => "Opens every door, hood and trunk, or shuts them",
            70 => "Both indicators blinking",
            71 => "Your active car, parked in front of you",
            73 => "Everyone within 50 m dies; not you, your bodyguards or story characters",
            74 => "Explosions at the map waypoint (at least 150 m away)",
            75 => "Removes cars and people around you (not yours); again for more",
            76 => "Play the other lead; not in missions, cutscenes or a car",
            77 => "Take over the closest person (10 m); save only as yourself",
            78 => "Back into your own character",
            81 | 82 => "Become her, dressed, beside you; Back to yourself returns and removes her",
            72 => "The car you are in drives you to the map waypoint; again to take over",
            44 => "Spawns Count of the chosen person around you",
            63 => "Count of the chosen person, armed, attack you from ~50 m (law models won't: a local is used)",
            64 => "Left / Right: who spawns and bodyguards are (chosen at once)",
            45 => "Select the ped model used by Spawn person, Spawn enemies and Spawn bodyguards",
            46 => "How many normal peds or enemies to spawn: Left / Right",
            66 => "How many bodyguards the Bodyguards row brings: Left / Right",
            47 => "Enter: spawn armed guards using the selected ped; Right: switch to the Mandy & Vicki squad (count on the next row)",
            57 => "Next outfit: the last spawned person (10 m), else whoever is within 3 m",
            58 => "One piece off: the last spawned (10 m), else whoever is within 3 m",
            59 => "Puts back what came off (same person rule)",
            60 => "All your clothes off, or all back on",
            61 => "All clothes off the bodyguards (also new ones), or back on",
            48 => "Sends the bodyguards away",
            49 => "A full set of guns, ammo full",
            50 => "Jason & Lucia: pick a status, held until Natural",
            65 => "Jason's Criminal Profile (whoever you play): pick one, held until Natural",
            79 => "Lucia's Criminal Profile (whoever you play): pick one, held until Natural",
            51 => "Puts a vest on if you have none and fills it",
            52 => "How the law knows you (suspect stars): Left / Right",
            31 => "Morning, noon, evening, midnight: Left / Right",
            29 => "Restores health to maximum and fills each of the six per-ped vitals whose maximum is above zero. Armor is filled when the character wears a vest.",
            13 => "Tops your wallet up to $20,000, or adds $1,000,000 with No wallet limit on",
            35 => "Tops the bank account up to the game's $400,000 limit",
            85 => "Cash on hand of the two character slots, then the shared bank (Enter reads again)",
            86 => "Removes every dollar in the bank account; press twice",
            87 => "As many stars as the game allows right now",
            88 => "The closest person (10 m) again, same model and outfit, 3 m in front of you",
            91 => "Stops worldsmith and unloads it from the game; press twice",
            92 => "Enter: the next F-key for opening and closing the menu (saved)",
            94 => "Body fat level of the character you play: Left / Right, then Apply",
            95 => "Muscle level of the character you play: Left / Right, then Apply",
            96 => "The game's 17 body types (each sets its weight and muscle): Left / Right, then Apply",
            97 => "Dresses the body now, as waking up does (in a mission: once it lets go)",
            93 => "Enter: the next F-key for doing what a prompt offers (saved)",
            99 => "Left / Right: buttons held together flip first person (saved); each still does its own thing in the game",
            98 => "Menu language: Left / Right (saved). Translations are made by players: see the project page",
            89 => "20 slots: Enter spawns a saved person (empty: saves the closest); Right saves over it",
            _ => "",
        },
        Row::Search => "Enter, or Tab on any page: type to find any row",
        Row::Part(_) => "Read-only: displayed item and slot hashes; nothing was changed.",
        Row::AvailableSlot(_) => "Enter: list runtime-discovered parts for this slot. Names are not available, so hashes are shown.",
        Row::AvailablePart(_) => "Enter attempts to fit this runtime-listed part on the current vehicle. The installed item is checked afterward.",
        Row::GlobalPart(_) => "Enter removes the current item and uses the game's add routine without a kit check. A part may not appear or may fit incorrectly; the result is checked afterward.",
        Row::Slot(_) => "Enter: go there (empty: save here); Right: save here over it (your car comes along)",
        Row::Saved(_) => "Enter: spawn this person 3 m ahead (empty: save the closest); Right: save the closest over it",
        Row::WardrobeItem(_) => "Loaded from the runtime catalog. Enter selects it and shows its identifiers; the item is not applied",
        Row::Pick(_, 0) => "The game decides again: what it had is put back",
        Row::Pick(..) => "Forced now and put back whenever it drifts (saved)",
        _ if m.at.is_some() => "",
        _ => "",
    }
}

enum Tail {
    None,
    Toggle(bool),
    More(Option<usize>),
    Field(bool),
    Slider(String, Option<usize>, usize),
}

fn row_view(l: String) -> (String, Tail) {
    if let Some(t) = l.strip_suffix(": on") {
        return (t.into(), Tail::Toggle(true));
    }
    if let Some(t) = l.strip_suffix(": off") {
        return (t.into(), Tail::Toggle(false));
    }
    if let Some((t, rest)) = l.split_once("  \u{25b8}") {
        let n = rest
            .trim()
            .trim_start_matches('(')
            .trim_end_matches(')')
            .parse()
            .ok();
        return (t.into(), Tail::More(n));
    }
    (l, Tail::None)
}

static TOAST: Mutex<Option<(String, std::time::Instant)>> = Mutex::new(None);

static BANNER_BIN: &[u8] = include_bytes!("banner.bin");
static BANNER: std::sync::OnceLock<Vec<(usize, usize, Vec<u32>)>> = std::sync::OnceLock::new();
static BANNER_AT: Mutex<Option<(usize, usize, Vec<u32>)>> = Mutex::new(None);

fn banner_levels() -> &'static [(usize, usize, Vec<u32>)] {
    BANNER.get_or_init(|| unsafe {
        use windows_sys::Win32::Storage::Compression::*;
        let mut d = std::ptr::null_mut();
        if CreateDecompressor(COMPRESS_ALGORITHM_LZMS, std::ptr::null(), &mut d) == 0 {
            return Vec::new();
        }
        let mut n = 0usize;
        Decompress(
            d,
            BANNER_BIN.as_ptr().cast(),
            BANNER_BIN.len(),
            std::ptr::null_mut(),
            0,
            &mut n,
        );
        let mut raw = vec![0u8; n];
        let ok = Decompress(
            d,
            BANNER_BIN.as_ptr().cast(),
            BANNER_BIN.len(),
            raw.as_mut_ptr().cast(),
            n,
            &mut n,
        ) != 0;
        CloseDecompressor(d);
        let u16_at = |i: usize| {
            raw.get(i..i + 2)
                .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize)
        };
        let count = if ok { u16_at(0) } else { 0 };
        let mut at = 2 + count * 4;
        let mut v = Vec::new();
        for k in 0..count {
            let (w, h) = (u16_at(2 + k * 4), u16_at(4 + k * 4));
            let Some(b) = raw.get(at..at + w * h * 4) else {
                break;
            };
            v.push((
                w,
                h,
                b.chunks_exact(4)
                    .map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]]))
                    .collect(),
            ));
            at += w * h * 4;
        }
        log!(
            "menu: banner levels {:?}",
            v.iter().map(|l| (l.0, l.1)).collect::<Vec<_>>()
        );
        v
    })
}

fn banner_height(w: i32) -> Option<i32> {
    banner_levels()
        .first()
        .map(|(bw, bh, _)| ((w as usize * bh + bw / 2) / bw) as i32)
}

fn resample(src: &[u32], sw: usize, sh: usize, w: usize, h: usize) -> Vec<u32> {
    if (sw, sh) == (w, h) {
        return src.to_vec();
    }
    let axis = |n_in: usize, n_out: usize| -> Vec<(usize, Vec<f32>)> {
        let scale = n_in as f32 / n_out as f32;
        let r = scale.max(1.0);
        (0..n_out)
            .map(|o| {
                let c = (o as f32 + 0.5) * scale - 0.5;
                let lo = (c - r).ceil().max(0.0) as usize;
                let hi = ((c + r).floor().max(0.0) as usize).min(n_in - 1);
                let mut wt: Vec<f32> = (lo..=hi)
                    .map(|i| (1.0 - (i as f32 - c).abs() / r).max(0.0))
                    .collect();
                let sum = wt.iter().sum::<f32>().max(1e-6);
                wt.iter_mut().for_each(|x| *x /= sum);
                (lo, wt)
            })
            .collect()
    };
    let ch = |p: u32| [0, 8, 16, 24].map(|sh| ((p >> sh) & 0xff) as f32);
    let mut tmp = vec![[0f32; 4]; w * sh];
    let ax = axis(sw, w);
    for y in 0..sh {
        for (x, (lo, wt)) in ax.iter().enumerate() {
            let acc = &mut tmp[y * w + x];
            for (j, f) in wt.iter().enumerate() {
                let c = ch(src[y * sw + lo + j]);
                (0..4).for_each(|k| acc[k] += c[k] * f);
            }
        }
    }
    let mut out = vec![0u32; w * h];
    for (y, (lo, wt)) in axis(sh, h).iter().enumerate() {
        for x in 0..w {
            let mut acc = [0f32; 4];
            for (j, f) in wt.iter().enumerate() {
                (0..4).for_each(|k| acc[k] += tmp[(lo + j) * w + x][k] * f);
            }
            out[y * w + x] = (0..4).fold(0, |p, k| {
                p | ((acc[k].round().clamp(0.0, 255.0) as u32) << (k * 8))
            });
        }
    }
    out
}

fn draw_banner(px: &mut [u32], w: i32, under: u32) -> bool {
    let Some(h) = banner_height(w) else {
        return false;
    };
    let (w, h) = (w as usize, h as usize);
    let mut at = BANNER_AT.lock().unwrap();
    if at.as_ref().is_none_or(|a| (a.0, a.1) != (w, h)) {
        let levels = banner_levels();
        let (sw, sh, src) = levels.iter().rev().find(|l| l.0 >= w).unwrap_or(&levels[0]);
        *at = Some((w, h, resample(src, *sw, *sh, w, h)));
    }
    let Some((_, _, b)) = at.as_ref() else {
        return false;
    };
    for (d, &p) in px.iter_mut().zip(b) {
        let a = p >> 24;
        let c = |sh: u32| {
            (((p >> sh) & 0xff) + ((under >> sh) & 0xff) * (255 - a) / 255).min(255) << sh
        };
        *d = c(16) | c(8) | c(0);
    }
    true
}

const CYAN: u32 = 0x40eeff;
const MAGENTA: u32 = 0xff20d9;
const HOT_PINK: u32 = 0xff2c76;
const ORANGE: u32 = 0xff7406;
const BAR: u32 = 0x150a1f;
const ROW: u32 = 0x0c0612;
const PANEL: u32 = 0x1a0f26;
const DIM: u32 = 0xa898bc;

fn hint_line_count(text: &str, columns: usize) -> usize {
    let columns = columns.max(1);
    let mut lines = 1usize;
    let mut used = 0usize;
    for ch in text.chars() {
        if ch == '\n' {
            lines += 1;
            used = 0;
            continue;
        }
        let wide = matches!(ch as u32,
            0x1100..=0x11ff | 0x2e80..=0xa4cf | 0xac00..=0xd7af |
            0xf900..=0xfaff | 0xfe30..=0xfe6f | 0xff00..=0xff60 | 0xffe0..=0xffe6
        );
        let width = if wide { 2 } else { 1 };
        if used + width > columns {
            lines += 1;
            used = 0;
        }
        used += width;
    }
    lines.saturating_sub(usize::from(text.is_empty()))
}

fn render(client_h: i32) -> Option<(i32, i32, Vec<u32>)> {
    unsafe {
        let palette = crate::theme::current();
        let (accent, accent2, banner_top, banner_bottom, panel, text_main) =
            theme_primary_colors(palette);
        let color = theme_rgb;
        let (row, selection) = (panel, color(palette.selection_color));
        let (text_selected, text_dim, text_muted) = (
            color(palette.text_selected),
            color(palette.text_dim),
            color(palette.text_muted),
        );
        let (toggle_on, toggle_off) = (color(palette.toggle_on), color(palette.toggle_off));
        let (title, lines, sel, total, first, win, status, hint, foot_keys) = {
            let m = MENU.lock().unwrap();
            let glow = |r: &Row| matches!(r, Row::Action(32)) && TRACKED.load(Ordering::Relaxed);
            let line = |r: &Row, is_sel: bool| match r {
                Row::Search => (is_sel, String::new(), Tail::Field(false), false),
                &Row::Action(i) if let Some((at, n)) = slider(i) => {
                    let l = row_label(&m, r);
                    let (name, value) = l
                        .rsplit_once(": ")
                        .map_or((l.clone(), String::new()), |(a, b)| {
                            (a.to_string(), b.to_string())
                        });
                    (is_sel, name, Tail::Slider(value, at, n), false)
                }
                _ => {
                    let (l, t) = row_view(row_label(&m, r));
                    (is_sel, l, t, glow(r))
                }
            };
            if let Some(s) = &m.search {
                let renaming = matches!(
                    &s.purpose,
                    SearchPurpose::Rename(_) | SearchPurpose::RenameVehicleBuild(_)
                );
                let choosing_favorite = matches!(&s.purpose, SearchPurpose::AddFavorite);
                let show_scope = matches!(&s.purpose, SearchPurpose::All);
                let result_count = s.hits.len() + s.recent.len();
                let win = ROWS - if show_scope { 2 } else { 1 };
                let mut lines = vec![(false, search_display_text(s), Tail::Field(s.typing), false)];
                if show_scope {
                    lines.push((
                        false,
                        format!(
                            "{}: {} · {}",
                            tr("Look In"),
                            tr(s.scope.label()),
                            tr("Press Tab to change scope")
                        ),
                        Tail::None,
                        false,
                    ));
                }
                let first = if renaming {
                    0
                } else {
                    s.sel
                        .saturating_sub(win / 2)
                        .min(result_count.saturating_sub(win))
                };
                if !renaming {
                    for i in first..result_count.min(first + win) {
                        if let Some(query) = s.recent.get(i) {
                            lines.push((
                                i == s.sel,
                                format!("{}: {query}", tr("Recent")),
                                Tail::None,
                                false,
                            ));
                        } else if let Some(&hit) = s.hits.get(i.saturating_sub(s.recent.len()))
                            && let Some(f) = m.index.get(hit)
                        {
                            let (sel, l, t, g) = line(&f.row, i == s.sel);
                            lines.push((
                                sel,
                                format!("{l}  \u{00b7} {}", section_name(f.section)),
                                t,
                                g,
                            ));
                        }
                    }
                }
                if !renaming && s.hits.is_empty() && !s.text.trim().is_empty() {
                    lines.push((
                        false,
                        tr("Nothing matches. Try wanted, car, teleport").into(),
                        Tail::None,
                        false,
                    ));
                }
                let hint = if renaming {
                    tr("Type a new name; Enter saves, Esc cancels")
                } else if choosing_favorite && s.text.is_empty() {
                    tr("Search for a menu row, then press Enter to add it")
                } else if show_scope && s.sel < s.recent.len() {
                    tr("Press Enter to search again")
                } else if s.sel >= s.recent.len()
                    && let Some(found) = s
                        .hits
                        .get(s.sel - s.recent.len())
                        .and_then(|&h| m.index.get(h))
                {
                    help(&m, &found.row)
                } else {
                    tr("Type a few letters: wanted, god, car, teleport, cash")
                };
                let title = if renaming {
                    tr("Rename Favorite")
                } else if choosing_favorite {
                    tr("Add Favorite...")
                } else {
                    tr("Search")
                };
                (
                    title.to_string(),
                    lines,
                    if renaming { 0 } else { s.sel },
                    if renaming { 1 } else { result_count },
                    first,
                    win,
                    m.status.clone(),
                    hint,
                    0,
                )
            } else {
                let sel = *m.sel.last().unwrap_or(&0);
                let first = sel
                    .saturating_sub(ROWS / 2)
                    .min(m.rows.len().saturating_sub(ROWS));
                let lines: Vec<(bool, String, Tail, bool)> = m
                    .rows
                    .iter()
                    .enumerate()
                    .skip(first)
                    .take(ROWS)
                    .map(|(i, r)| line(r, i == sel))
                    .collect();
                let title = match (m.at, m.section) {
                    _ if m.slots => tr(ROOT[7]).to_string(),
                    _ if m.saved => tr(ROOT[89]).to_string(),
                    _ if m.pick.is_some() => match m.pick.unwrap_or(0) % 3 {
                        0 => tr(ROOT[50]).to_string(),
                        w => format!("{}: {}", tr("Criminal status"), ["Jason", "Lucia"][w - 1]),
                    },
                    (Some(k), _) => std::iter::once(tr(ROOT[k as usize]).to_string())
                        .chain(m.path.iter().cloned())
                        .collect::<Vec<_>>()
                        .join("  /  "),
                    (None, Some(k)) => chain(k)
                        .iter()
                        .map(|&j| tr(SECTIONS[j].0))
                        .collect::<Vec<_>>()
                        .join("  /  "),
                    _ => tr("Main menu").to_string(),
                };
                let hint = m.rows.get(sel).map_or("", |r| help(&m, r));
                let keys = if matches!(m.rows.get(sel), Some(&Row::Action(i)) if m.at.is_none() && slider(i).is_some())
                {
                    2
                } else {
                    1
                };
                (
                    title,
                    lines,
                    sel,
                    m.rows.len(),
                    first,
                    ROWS,
                    m.status.clone(),
                    hint,
                    keys,
                )
            }
        };
        let toast = {
            let mut t = TOAST.lock().unwrap();
            if t.as_ref().is_none_or(|(s, _)| *s != status) {
                *t = Some((status.clone(), std::time::Instant::now()));
            }
            t.as_ref()
                .filter(|(s, at)| {
                    !s.is_empty() && (s == "working..." || at.elapsed().as_secs() < 4)
                })
                .map(|(s, _)| s.clone())
        };

        let k = (client_h as f32 / 1080.0).clamp(0.7, 2.5);
        let s = |v: i32| (v as f32 * k).round() as i32;
        let pw = s(440);
        let (head, bar, rh, foot, gap, toast_h) = (
            banner_height(pw).unwrap_or(s(96)),
            s(36),
            s(38),
            s(34),
            s(10),
            s(46),
        );
        let hint_lines = hint_line_count(hint, 54);
        let hint_h = if hint.is_empty() {
            0
        } else {
            s(12 + hint_lines as i32 * 20)
        };
        let rows_h = rh * (lines.len().max(1) as i32) + hint_h;
        let list_h = rows_h - hint_h;
        let panel_h = head + bar + rows_h + foot;
        let (w, hh) = (pw, panel_h + gap + toast_h);

        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -hh;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }
        let old_bmp = SelectObject(dc, bmp);
        let px = std::slice::from_raw_parts_mut(bits as *mut u32, (w * hh) as usize);
        let mut alpha: Vec<(RECT, u8)> = Vec::new();
        let panel_alpha = panel_opacity_alpha(PANEL_OPACITY.load(Ordering::Relaxed));
        let rect = |l: i32, t: i32, r: i32, b: i32| RECT {
            left: l,
            top: t,
            right: r,
            bottom: b,
        };
        let fill = |px: &mut [u32], r: &RECT, c: u32, c2: u32| {
            let span = (r.right - r.left).max(1) as f32;
            for x in r.left.max(0)..r.right.min(w) {
                let f = (x - r.left) as f32 / span;
                let mix = |sh: u32| {
                    let (a, b) = ((c >> sh) & 0xff, (c2 >> sh) & 0xff);
                    ((a as f32 + (b as f32 - a as f32) * f) as u32) << sh
                };
                let col = mix(16) | mix(8) | mix(0);
                for y in r.top.max(0)..r.bottom.min(hh) {
                    px[(y * w + x) as usize] = col;
                }
            }
        };

        let rh_ = rect(0, 0, w, head);
        static SNOW_START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        let elapsed = SNOW_START
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_millis() as u64;
        let snow = crate::holiday::animated();
        crate::holiday::draw_behind(px, w as usize, head as usize, elapsed, snow);
        let banner = draw_banner(px, w, banner_top);
        if banner {
            crate::holiday::draw_above(px, w as usize, head as usize, elapsed, snow);
        }
        if !banner {
            fill(px, &rh_, banner_top, banner_bottom);
        }
        alpha.push((rh_, 255));
        let rb = rect(0, head, w, head + bar);
        fill(px, &rb, panel, panel);
        alpha.push((rb, panel_alpha));
        let rr = rect(0, head + bar, w, head + bar + rows_h);
        fill(px, &rr, row, row);
        alpha.push((rr, panel_alpha));
        for (i, (is_sel, _, tail, glow)) in lines.iter().enumerate() {
            let y = head + bar + rh * i as i32;
            let r = rect(0, y, w, y + rh);
            if matches!(tail, Tail::Field(_)) {
            } else if *is_sel {
                fill(px, &r, selection, accent2);
                alpha.push((r, 255));
            } else if *glow {
                fill(px, &r, 0x7a0f3a, 0x7a0f3a);
                alpha.push((r, 255));
            }
            if let Tail::Slider(_, at, n) = tail {
                let right = w - s(20) - if total > win { s(4) } else { 0 };
                let bx = right - s(SLIDER_VALUE) - s(8) - s(SLIDER_BAR);
                let step = s(SLIDER_BAR) as f32 / *n as f32;
                for j in 0..*n {
                    let x0 = bx + (step * j as f32).round() as i32;
                    let x1 = (bx + (step * (j + 1) as f32).round() as i32 - s(2)).max(x0 + 1);
                    let cur = *at == Some(j);
                    let hgt = if cur { s(14) } else { s(6) };
                    let c = match (cur, *is_sel) {
                        (true, true) => 0xffffff,
                        (true, false) => accent,
                        (false, true) => 0x8a2a5e,
                        (false, false) => 0x3a2a4c,
                    };
                    let nr = rect(x0, y + (rh - hgt) / 2, x1, y + (rh + hgt) / 2);
                    fill(px, &nr, c, c);
                    alpha.push((nr, 255));
                }
            }
        }
        if total > win {
            let track = rect(w - s(4), head + bar, w, head + bar + list_h);
            let th = (list_h as usize * win / total).max(s(16) as usize) as i32;
            let ty = head + bar + ((list_h - th) as usize * first / (total - win).max(1)) as i32;
            fill(px, &track, 0x2c2038, 0x2c2038);
            let thumb = rect(w - s(4), ty, w, ty + th);
            fill(px, &thumb, accent, accent);
            alpha.push((track, panel_alpha));
            alpha.push((thumb, 255));
        }
        if hint_h > 0 {
            let rhint = rect(0, head + bar + list_h, w, head + bar + rows_h);
            fill(px, &rhint, panel, panel);
            alpha.push((rhint, panel_alpha));
        }
        let rf = rect(0, head + bar + rows_h, w, panel_h);
        fill(px, &rf, panel, panel);
        alpha.push((rf, panel_alpha));
        let accent_band = rect(0, head + bar + rows_h, w, head + bar + rows_h + s(2));
        fill(px, &accent_band, selection, accent2);
        alpha.push((accent_band, 255));
        if let Some(_) = &toast {
            let rt = rect(0, panel_h + gap, w, hh);
            fill(px, &rt, panel, panel);
            alpha.push((rt, panel_alpha));
            let st = rect(0, panel_h + gap, s(5), hh);
            fill(px, &st, selection, accent2);
            alpha.push((st, 255));
        }

        let bgr = |c: u32| ((c & 0xff) << 16) | (c & 0xff00) | ((c >> 16) & 0xff);
        let font = |size: i32, weight: i32, italic: bool, _face: &'static str| {
            CreateFontW(
                -s(size),
                0,
                0,
                0,
                weight,
                italic as u32,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                0,
                wide(crate::lang::font(menu_font_face())).as_ptr(),
            )
        };
        let f_title = font(40, 900, true, "Segoe UI Black");
        let f_bar = font(15, 700, false, "Segoe UI");
        let f_row = font(19, 600, false, "Segoe UI");
        let f_small = font(13, 700, false, "Segoe UI");
        let f_foot = font(14, 500, false, "Segoe UI");
        let f_arrow = font(28, 600, false, "Segoe UI");
        SetBkMode(dc, TRANSPARENT as i32);
        let text = |s_: &str, mut r: RECT, col: u32, f: HFONT, fmt: u32| {
            let t = wide(s_);
            SelectObject(dc, f);
            SetTextColor(dc, bgr(col));
            DrawTextW(
                dc,
                t.as_ptr(),
                (t.len() - 1) as i32,
                &mut r,
                fmt | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
        };
        let pad = s(20);
        if !banner {
            text(
                "VIDI VICE",
                rect(s(2), s(3), w + s(2), head + s(3)),
                0x6a1040,
                f_title,
                DT_CENTER,
            );
            text(
                "VIDI VICE",
                rect(0, 0, w, head),
                0xffffff,
                f_title,
                DT_CENTER,
            );
            text(
                "MOD MENU",
                rect(0, head - s(22), w, head),
                0xff43cf,
                f_small,
                DT_CENTER,
            );
        }
        text(
            &title.to_uppercase(),
            rect(pad, head, w - pad - s(70), head + bar),
            accent,
            f_bar,
            DT_LEFT,
        );
        text(
            &format!("{} / {}", (sel + 1).min(total), total),
            rect(pad, head, w - pad, head + bar),
            text_dim,
            f_bar,
            DT_RIGHT,
        );
        for (i, (is_sel, l, tail, glow)) in lines.iter().enumerate() {
            let y = head + bar + rh * i as i32;
            let (fg, dim) = if *is_sel {
                (text_selected, text_selected)
            } else if *glow {
                (text_selected, text_dim)
            } else {
                (text_main, text_dim)
            };
            let right = w - pad - if total > win { s(4) } else { 0 };
            let mut label_end = right;
            match tail {
                Tail::Toggle(on) => {
                    let (pw_, ph) = (s(50), s(22));
                    let (l, t) = (right - pw_, y + (rh - ph) / 2);
                    let (c, tc) = if *on {
                        (toggle_on, panel)
                    } else if *is_sel {
                        (toggle_off, text_selected)
                    } else {
                        (toggle_off, text_dim)
                    };
                    let br = CreateSolidBrush(bgr(c));
                    let pen = CreatePen(PS_NULL, 0, 0);
                    let (ob, op) = (SelectObject(dc, br), SelectObject(dc, pen));
                    RoundRect(dc, l, t, l + pw_, t + ph, ph, ph);
                    SelectObject(dc, ob);
                    SelectObject(dc, op);
                    DeleteObject(br);
                    DeleteObject(pen);
                    text(
                        if *on { tr("ON") } else { tr("OFF") },
                        rect(l, t, l + pw_, t + ph),
                        tc,
                        f_small,
                        DT_CENTER,
                    );
                    label_end = l - s(10);
                }
                Tail::More(n) => {
                    text(
                        "\u{203a}",
                        rect(right - s(16), y - s(2), right, y + rh - s(2)),
                        fg,
                        f_arrow,
                        DT_RIGHT,
                    );
                    if let Some(n) = n {
                        text(
                            &n.to_string(),
                            rect(right - s(90), y, right - s(22), y + rh),
                            dim,
                            f_small,
                            DT_RIGHT,
                        );
                    }
                    label_end = right - s(96);
                }
                Tail::Field(typing) => {
                    let active = *typing || *is_sel;
                    let (bl, bt, br_, bb) = (
                        s(10),
                        y + s(4),
                        w - s(10) - if total > win { s(4) } else { 0 },
                        y + rh - s(4),
                    );
                    let brush = CreateSolidBrush(bgr(if active { panel } else { row }));
                    let pen = CreatePen(
                        PS_SOLID,
                        if active { s(2) } else { 1 },
                        bgr(if active { selection } else { accent2 }),
                    );
                    let (ob, op) = (SelectObject(dc, brush), SelectObject(dc, pen));
                    RoundRect(dc, bl, bt, br_, bb, bb - bt, bb - bt);
                    let (cx, cy, rr) = (bl + s(20), y + rh / 2 - s(2), s(6));
                    let ring = CreatePen(
                        PS_SOLID,
                        s(2),
                        bgr(if active { text_selected } else { text_dim }),
                    );
                    SelectObject(dc, ring);
                    SelectObject(dc, GetStockObject(NULL_BRUSH));
                    Ellipse(dc, cx - rr, cy - rr, cx + rr, cy + rr);
                    MoveToEx(dc, cx + rr * 7 / 10, cy + rr * 7 / 10, std::ptr::null_mut());
                    LineTo(dc, cx + rr * 7 / 10 + s(5), cy + rr * 7 / 10 + s(5));
                    SelectObject(dc, ob);
                    SelectObject(dc, op);
                    DeleteObject(brush);
                    DeleteObject(pen);
                    DeleteObject(ring);
                    let tx = bl + s(38);
                    if *typing {
                        text(
                            &format!("{l}|"),
                            rect(tx, y, br_ - s(12), y + rh),
                            text_selected,
                            f_row,
                            DT_LEFT,
                        );
                    } else {
                        text(
                            tr("type to find anything, e.g. wanted"),
                            rect(tx, y, br_ - s(56), y + rh),
                            text_muted,
                            f_foot,
                            DT_LEFT,
                        );
                        text(
                            "Tab",
                            rect(br_ - s(52), y, br_ - s(14), y + rh),
                            if active { accent } else { text_dim },
                            f_small,
                            DT_RIGHT,
                        );
                    }
                    continue;
                }
                Tail::Slider(v, ..) => {
                    let vr = rect(right - s(SLIDER_VALUE), y, right, y + rh);
                    if *is_sel {
                        text(
                            &format!("\u{2039} {v} \u{203a}"),
                            vr,
                            text_selected,
                            f_small,
                            DT_RIGHT,
                        );
                    } else {
                        text(v, vr, accent, f_small, DT_RIGHT);
                    }
                    label_end = right - s(SLIDER_VALUE) - s(16) - s(SLIDER_BAR);
                }
                Tail::None => {}
            }
            text(l, rect(pad, y, label_end, y + rh), fg, f_row, DT_LEFT);
        }
        if hint_h > 0 {
            let t = wide(hint);
            let mut r = rect(
                pad,
                head + bar + list_h + s(4),
                w - pad,
                head + bar + rows_h,
            );
            SelectObject(dc, f_foot);
            SetTextColor(dc, bgr(0xc4b8d4));
            DrawTextW(
                dc,
                t.as_ptr(),
                (t.len() - 1) as i32,
                &mut r,
                DT_LEFT | DT_TOP | DT_WORDBREAK | DT_NOPREFIX,
            );
        }
        let close = key_name(KEY_OPEN.load(Ordering::Relaxed));
        let keys = match foot_keys {
            1 | 2 if crate::padmenu::active() => format!(
                "\u{2191}\u{2193} {}   \u{2190}\u{2192} {}   A {}   B {}   Y {}   RB + Y {}   RB + \u{2190} {}",
                tr("Move"),
                tr("Change"),
                tr("Select"),
                tr("Back"),
                tr("Search"),
                tr("Favorite"),
                tr("Close")
            ),
            2 => format!(
                "\u{2191}\u{2193} {}   \u{2190}\u{2192} {}   Bksp {}   Tab {}   {close} {}",
                tr("Move"),
                tr("Change"),
                tr("Back"),
                tr("Search"),
                tr("Close")
            ),
            1 => format!(
                "\u{2191}\u{2193} {}   \u{2192} {}   \u{2190} {}   Tab {}   {close} {}",
                tr("Move"),
                tr("Select"),
                tr("Back"),
                tr("Search"),
                tr("Close")
            ),
            _ => format!(
                "{}   \u{2191}\u{2193} {}   Enter {}   Esc {}",
                tr("Type to search"),
                tr("Move"),
                tr("Run"),
                tr("Cancel")
            ),
        };
        text(
            &keys,
            rect(0, head + bar + rows_h + s(2), w, panel_h),
            text_dim,
            f_foot,
            DT_CENTER,
        );
        if let Some(t) = &toast {
            text(
                t,
                rect(pad, panel_h + gap, w - pad, hh),
                text_muted,
                f_row,
                DT_LEFT,
            );
        }
        GdiFlush();
        for f in [f_title, f_bar, f_row, f_small, f_foot, f_arrow] {
            DeleteObject(f);
        }

        let mut a_map = vec![0u8; (w * hh) as usize];
        for (r, a) in &alpha {
            for y in r.top.max(0)..r.bottom.min(hh) {
                for x in r.left.max(0)..r.right.min(w) {
                    a_map[(y * w + x) as usize] = *a;
                }
            }
        }
        for (p, &a) in px.iter_mut().zip(&a_map) {
            let m = |sh: u32| (((*p >> sh) & 0xff) * a as u32 / 255) << sh;
            *p = ((a as u32) << 24) | m(16) | m(8) | m(0);
        }

        let out = px.to_vec();
        SelectObject(dc, old_bmp);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        Some((w, hh, out))
    }
}

const SLIDER_VALUE: i32 = 118;
const SLIDER_BAR: i32 = 64;

fn render_prompt(client_h: i32, text: &str, keys: bool) -> Option<(i32, i32, Vec<u32>)> {
    unsafe {
        let palette = crate::theme::current();
        let accent = theme_gdi_color(palette.accent);
        let accent2 = theme_gdi_color(palette.accent2);
        let panel = theme_gdi_color(palette.panel);
        let text_main = theme_gdi_color(palette.text);
        let text_dim = theme_gdi_color(palette.text_dim);
        let text_muted = theme_gdi_color(palette.text_muted);
        let k = (client_h as f32 / 1080.0).clamp(0.7, 2.5);
        let s = |v: i32| (v as f32 * k).round() as i32;
        let (w, h) = (s(if keys { 470 } else { 380 }), s(52));
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }
        let old = SelectObject(dc, bmp);
        let px = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                px[(y * w + x) as usize] = if x < s(5) {
                    let f = y as f32 / h as f32;
                    let mix = |a: u32, b: u32| (a as f32 + (b as f32 - a as f32) * f) as u32;
                    let ch = |sh: u32| mix((accent >> sh) & 0xff, (accent2 >> sh) & 0xff) << sh;
                    ch(16) | ch(8) | ch(0)
                } else {
                    panel
                };
            }
        }
        let badges = [
            (
                RECT {
                    left: w - s(206),
                    top: s(14),
                    right: w - s(170),
                    bottom: h - s(14),
                },
                key_name(KEY_ACT.load(Ordering::Relaxed)),
                tr("do it"),
            ),
            (
                RECT {
                    left: w - s(104),
                    top: s(14),
                    right: w - s(68),
                    bottom: h - s(14),
                },
                key_name(KEY_OPEN.load(Ordering::Relaxed)),
                tr("menu"),
            ),
        ];
        if keys {
            let br = CreateSolidBrush(0x00f4_f4f4);
            let pen = CreatePen(PS_NULL, 0, 0);
            let (ob, op) = (SelectObject(dc, br), SelectObject(dc, pen));
            for (b, ..) in &badges {
                RoundRect(dc, b.left, b.top, b.right, b.bottom, s(8), s(8));
            }
            SelectObject(dc, ob);
            SelectObject(dc, op);
            DeleteObject(br);
            DeleteObject(pen);
        }
        SetBkMode(dc, TRANSPARENT as i32);
        let font = |size: i32, weight: i32| {
            CreateFontW(
                -s(size),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                0,
                wide(crate::lang::font(menu_font_face())).as_ptr(),
            )
        };
        let (fk, ft) = (font(16, 800), font(18, 600));
        let draw_text = |t: &str, mut r: RECT, col: u32, f: HFONT, fmt: u32| {
            let t = wide(t);
            SelectObject(dc, f);
            SetTextColor(dc, col);
            DrawTextW(
                dc,
                t.as_ptr(),
                (t.len() - 1) as i32,
                &mut r,
                fmt | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
        };
        let fs = font(14, 600);
        if keys {
            for (b, key, what) in &badges {
                draw_text(key, *b, text_dim, fk, DT_CENTER);
                draw_text(
                    what,
                    RECT {
                        left: b.right + s(6),
                        top: 0,
                        right: b.right + s(64),
                        bottom: h,
                    },
                    text_muted,
                    fs,
                    DT_LEFT,
                );
            }
        }
        draw_text(
            text,
            RECT {
                left: s(22),
                top: 0,
                right: if keys { w - s(214) } else { w - s(14) },
                bottom: h,
            },
            text_main,
            ft,
            DT_LEFT,
        );
        GdiFlush();
        DeleteObject(fk);
        DeleteObject(ft);
        DeleteObject(fs);
        for y in 0..h {
            for x in 0..w {
                let p = &mut px[(y * w + x) as usize];
                let a: u32 = if x < s(5) { 255 } else { 232 };
                let m = |sh: u32| (((*p >> sh) & 0xff) * a / 255) << sh;
                *p = (a << 24) | m(16) | m(8) | m(0);
            }
        }
        let out = px.to_vec();
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        Some((w, h, out))
    }
}

fn dial_colour(f: f32, first: u32, second: u32, third: u32, fourth: u32) -> u32 {
    let stops = [(0.0, first), (0.4, second), (0.7, third), (1.0, fourth)];
    let k = stops.windows(2).position(|w| f <= w[1].0).unwrap_or(2);
    let ((f0, a), (f1, b)) = (stops[k], stops[k + 1]);
    let t = ((f - f0) / (f1 - f0)).clamp(0.0, 1.0);
    let ch = |sh: u32| {
        (((a >> sh) & 0xff) as f32 + (((b >> sh) & 0xff) as f32 - ((a >> sh) & 0xff) as f32) * t)
            as u32
            & 0xff
    };
    ch(16) << 16 | ch(8) << 8 | ch(0)
}

fn render_gauge(client_h: i32, speed: f32, top: f32) -> Option<(i32, i32, Vec<u32>)> {
    let palette = crate::theme::current();
    let accent = theme_rgb(palette.accent);
    let accent2 = theme_rgb(palette.accent2);
    let selection = theme_rgb(palette.selection_color);
    let background = theme_rgb(palette.banner_bottom);
    let dim_color = theme_rgb(palette.text_dim);
    let muted_color = theme_rgb(palette.text_muted);
    static NEEDLE: Mutex<f32> = Mutex::new(0.0);
    let shown = {
        let mut n = NEEDLE.lock().unwrap();
        *n += (speed.clamp(0.0, top) - *n) * 0.3;
        *n
    };
    let k = (client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(230.0).round() as i32;
    let (cx, cy, r0) = (w as f32 / 2.0, w as f32 / 2.0, w as f32 / 2.0 - 1.0);
    let step = if top <= 260.0 { 20.0 } else { 40.0 };
    let ang = |f: f32| (225.0 - 270.0 * f).to_radians();
    let at = |f: f32, r: f32| (cx + r * ang(f).cos(), cy - r * ang(f).sin());
    let mut cover = vec![0u32; (w * w) as usize];
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -w;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }
        let old = SelectObject(dc, bmp);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0x00ff_ffff);
        let font = |size: f32, weight: i32| {
            CreateFontW(
                -(s(size).round() as i32),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                0,
                0,
                0,
                ANTIALIASED_QUALITY as u32,
                0,
                wide(crate::lang::font(menu_font_face())).as_ptr(),
            )
        };
        let (big, small) = (font(46.0, 800), font(13.0, 600));
        let put = |t: &str, x: f32, y: f32, f: HFONT| {
            let t = wide(t);
            SelectObject(dc, f);
            let mut r = RECT {
                left: (x - s(60.0)) as i32,
                top: (y - s(30.0)) as i32,
                right: (x + s(60.0)) as i32,
                bottom: (y + s(30.0)) as i32,
            };
            DrawTextW(
                dc,
                t.as_ptr(),
                (t.len() - 1) as i32,
                &mut r,
                DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
            );
        };
        let mut v = 0.0;
        while v <= top + 0.1 {
            let (x, y) = at(v / top, r0 * 0.62);
            put(&format!("{v:.0}"), x, y, small);
            v += step * if top >= 320.0 { 2.0 } else { 1.0 };
        }
        put(&format!("{speed:.0}"), cx, cy + r0 * 0.30, big);
        put("km/h", cx, cy + r0 * 0.56, small);
        put(
            &format!("{:.0} mph", speed / 1.609),
            cx,
            cy + r0 * 0.74,
            small,
        );
        GdiFlush();
        let n = cover.len();
        cover.copy_from_slice(std::slice::from_raw_parts(bits as *const u32, n));
        SelectObject(dc, old);
        DeleteObject(big);
        DeleteObject(small);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
    let needle = shown / top;
    let (nx, ny) = at(needle, r0 * 0.80);
    let mut px = vec![0u32; (w * w) as usize];
    for y in 0..w {
        for x in 0..w {
            let (dx, dy) = (x as f32 + 0.5 - cx, cy - (y as f32 + 0.5));
            let r = dx.hypot(dy);
            if r > r0 + 1.0 {
                continue;
            }
            let mut u = 225.0 - dy.atan2(dx).to_degrees();
            if u < 0.0 {
                u += 360.0;
            }
            let f = u / 270.0;
            let on_dial = f <= 1.0;
            let edge = (r0 - r + 0.5).clamp(0.0, 1.0);
            let (mut c, mut a) = (background, 0.82 * edge);
            let mut over = |col: u32, cov: f32| {
                if cov > 0.0 {
                    let mix = |sh: u32| {
                        ((((c >> sh) & 0xff) as f32 * (1.0 - cov)
                            + ((col >> sh) & 0xff) as f32 * cov) as u32)
                            << sh
                    };
                    c = mix(16) | mix(8) | mix(0);
                    a = a + (1.0 - a) * cov;
                }
            };
            let band = |lo: f32, hi: f32| ((r - lo + 0.5).min(hi - r + 0.5)).clamp(0.0, 1.0);
            over(
                if on_dial {
                    dial_colour(f, accent, accent2, selection, accent)
                } else {
                    selection
                },
                band(r0 - s(4.0), r0 - s(1.5)) * edge,
            );
            if on_dial {
                over(
                    if f <= needle {
                        dial_colour(f, accent, accent2, selection, accent)
                    } else {
                        dim_color
                    },
                    band(r0 * 0.83, r0 * 0.88),
                );
                let along = |stp: f32| {
                    let t = f * top / stp;
                    (t - t.round()).abs() * stp / top * 270f32.to_radians() * r
                };
                let tick = |stp: f32, inner: f32, half: f32| {
                    (half + 0.5 - along(stp)).clamp(0.0, 1.0) * band(r0 * inner, r0 * 0.88)
                };
                over(theme_rgb(palette.text), tick(step, 0.74, s(1.4)));
                over(dim_color, tick(step / 2.0, 0.79, s(0.8)));
            }
            let tc = (cover[(y * w + x) as usize] >> 8 & 0xff) as f32 / 255.0;
            over(
                if dx.abs() < r0 * 0.38 && dy < -r0 * 0.05 {
                    0xffffff
                } else {
                    muted_color
                },
                tc,
            );
            let (vx, vy) = (nx - cx, -(ny - cy));
            let len2 = vx * vx + vy * vy;
            let t = ((dx * vx + dy * vy) / len2).clamp(-0.12, 1.0);
            let d = (dx - vx * t).hypot(dy - vy * t);
            over(HOT_PINK, (s(2.2) + 0.5 - d).clamp(0.0, 1.0));
            over(ORANGE, (s(7.0) + 0.5 - r).clamp(0.0, 1.0));
            let a8 = (a.clamp(0.0, 1.0) * 255.0) as u32;
            let pm = |sh: u32| (((c >> sh) & 0xff) * a8 / 255) << sh;
            px[(y * w + x) as usize] = a8 << 24 | pm(16) | pm(8) | pm(0);
        }
    }
    Some((w, w, px))
}

unsafe fn draw(h: HWND, origin: POINT, client_w: i32, client_h: i32) {
    unsafe {
        let open = MENU.lock().unwrap().open;
        let banner = if open { None } else { closed_banner() };
        let gauge = (!open && banner.is_none())
            .then(crate::toggles::gauge)
            .flatten();
        let frame = if open {
            render(client_h)
        } else if let Some((t, keys)) = banner {
            render_prompt(client_h, &t, keys)
        } else {
            gauge.and_then(|(v, top)| render_gauge(client_h, v, top))
        };
        let Some((w, hh, pixels)) = frame else { return };
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -hh;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if !bmp.is_null() && !bits.is_null() {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u32, pixels.len());
            let old = SelectObject(dc, bmp);
            let m = (client_h as f32 / 1080.0 * 48.0) as i32;
            let c = CORNER.load(Ordering::Relaxed) % 4;
            let c = if gauge.is_some() { 3 } else { c };
            let dst = POINT {
                x: if c & 1 == 1 {
                    origin.x + client_w - w - m
                } else {
                    origin.x + m
                },
                y: if c & 2 == 2 {
                    origin.y + client_h - hh - m
                } else {
                    origin.y + m
                },
            };
            let size = SIZE { cx: w, cy: hh };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            UpdateLayeredWindow(h, screen, &dst, &size, dc, &src, 0, &blend, ULW_ALPHA);
            SelectObject(dc, old);
            DeleteObject(bmp);
        }
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
}

pub fn snapshot(name: &str, client_h: i32) -> String {
    let Some((w, h, px)) = render(client_h) else {
        return "render failed".into();
    };
    let mut rgb = Vec::with_capacity(px.len() * 3);
    for p in px {
        let a = p >> 24;
        let c = |sh: u32| (((p >> sh) & 0xff) + 0x50 * (255 - a) / 255) as u8;
        rgb.extend([c(16), c(8), c(0)]);
    }
    let Some(out) = crate::log::beside(&format!("{name}.png")) else {
        return "no log folder".into();
    };
    crate::shot::save(&out, w as usize, h as usize, &rgb);
    out.display().to_string()
}

pub fn search_remote(text: &str) -> String {
    let mut m = MENU.lock().unwrap();
    ensure_search_index(&mut m);
    if m.sel.is_empty() {
        m.sel = vec![0];
    }
    if m.open {
        start_search(&mut m);
    }
    set_search(&mut m, text.to_string());
    let s = m.search.as_ref().unwrap();
    let out: Vec<String> = s
        .hits
        .iter()
        .enumerate()
        .filter_map(|(i, &h)| {
            m.index.get(h).map(|f| {
                format!(
                    "{}{}  \u{00b7} {}",
                    if i == s.sel { "> " } else { "" },
                    row_label(&m, &f.row),
                    section_name(f.section)
                )
            })
        })
        .collect();
    if !m.open {
        m.search = None;
    }
    if out.is_empty() {
        tr("Nothing matches. Try wanted, car, teleport").into()
    } else {
        out.join(" | ")
    }
}

fn remote_key(what: &str) -> Option<Key> {
    Some(match what {
        "up" => Key::Move(1),
        "down" => Key::Move(2),
        "back" => Key::Move(6),
        "left" => Key::Move(3),
        "right" => Key::Move(4),
        "enter" | "run" => Key::Move(5),
        "tab" => Key::Tab,
        "favorite" => Key::Favorite,
        "esc" => Key::Esc,
        "bksp" => Key::Bksp,
        "pgup" => Key::Jump(-10),
        "pgdn" => Key::Jump(10),
        "home" => Key::Jump(i32::MIN),
        "end" => Key::Jump(i32::MAX),
        _ => return None,
    })
}

pub fn remote(what: &str) -> String {
    match what {
        "open" | "close" => {
            let mut m = MENU.lock().unwrap();
            m.open = what == "open";
            OPEN.store(m.open, Ordering::Relaxed);
            if m.open {
                let favorite_already_down = crate::pressed(0x46);
                FAVORITE_HELD.store(favorite_already_down, Ordering::Relaxed);
                if !favorite_already_down {
                    FAVORITE_CAPTURED.store(false, Ordering::Relaxed);
                }
            }
            end_search(&mut m);
            if m.open && m.cats[0].is_empty() {
                load_all(&mut m);
            }
            if m.rows.is_empty() {
                m.sel = vec![0];
                rebuild(&mut m);
            }
            return what.into();
        }
        "prompt" => {
            *PROMPT.lock().unwrap() =
                Some(("Car on its side", Some(15), 36, std::time::Instant::now()));
            return "prompt shown".into();
        }
        "rows" => {
            let m = MENU.lock().unwrap();
            let sel = *m.sel.last().unwrap_or(&0);
            return m
                .rows
                .iter()
                .enumerate()
                .map(|(i, r)| format!("{}{}", if i == sel { "> " } else { "" }, row_label(&m, r)))
                .collect::<Vec<_>>()
                .join(" | ");
        }
        _ => {}
    }
    let Some(key) = remote_key(what) else {
        return "menu open|close|up|down|left|right|back|enter|run|tab|favorite|esc|bksp|pgup|pgdn|home|end|rows|search <text>|shot [name] [height]".into();
    };
    KEYS.lock().unwrap().push_back(key);
    what.into()
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    crate::guard("menu window", || unsafe { wndproc_inner(h, msg, wp, lp) })
}

unsafe fn wndproc_inner(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TIMER => {
                let open = !clean_recording()
                    && (MENU.lock().unwrap().open
                        || closed_banner().is_some()
                        || crate::toggles::gauge().is_some())
                    && crate::game_focused();
                if open && let Some(gw) = crate::shot::game_window() {
                    let mut r: RECT = std::mem::zeroed();
                    GetClientRect(gw, &mut r);
                    let mut o = POINT { x: 0, y: 0 };
                    ClientToScreen(gw, &mut o);
                    SetWindowPos(
                        h,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                    );
                    draw(h, o, r.right, r.bottom);
                    ShowWindow(h, SW_SHOWNOACTIVATE);
                } else {
                    ShowWindow(h, SW_HIDE);
                }
                0
            }
            WM_CLOSE => {
                DestroyWindow(h);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }
}

pub fn install() {
    let t = std::thread::spawn(|| unsafe {
        let inst = GetModuleHandleW(std::ptr::null());
        let class = wide(CLASS);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: inst,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let ex =
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let h = CreateWindowExW(
            ex,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            0,
            0,
            640,
            480,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            inst,
            std::ptr::null(),
        );
        if h.is_null() {
            return log!("menu: overlay window not created");
        }
        SetTimer(h, 1, 50, None);
        HWND_.store(h as usize, Ordering::Relaxed);
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), inst, 0);
        if hook.is_null() {
            log!("menu: keyboard hook not set: menu keys also reach the game");
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
        }
        if !hook.is_null() {
            UnhookWindowsHookEx(hook);
        }
        OPEN.store(false, Ordering::Relaxed);
        TYPING.store(false, Ordering::Relaxed);
        UnregisterClassW(class.as_ptr(), inst);
    });
    *THREAD.lock().unwrap() = Some(t);
    log!(
        "menu: F8 opens the menu (arrows or numpad: up/down move, right/Enter/5 open or run (right/6 also: more on a slider), left/4 back or less on a slider, Backspace or - back, PgUp/PgDn 10 rows, Home/End, Tab search). Ctrl+Shift+F8, or holding B on the controller, resets a menu whose action is stuck"
    );
}

pub fn remove() {
    let h = HWND_.swap(0, Ordering::Relaxed);
    if h != 0 {
        unsafe { PostMessageW(h as HWND, WM_CLOSE, 0, 0) };
    }
    if let Some(t) = THREAD.lock().unwrap().take() {
        let _ = t.join();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_theme_ids_are_leaf_names_with_a_safe_character_set() {
        assert_eq!(
            theme_source_id("night-drive.ini").as_deref(),
            Some("night-drive")
        );
        assert_eq!(theme_source_id("..").as_deref(), None);
        assert_eq!(theme_source_id("../night.ini"), None);
        assert_eq!(theme_source_id("night theme.ini"), None);
    }

    #[test]
    fn local_theme_candidate_scan_is_bounded_and_filters_ini_files() {
        let paths = (0..300).map(|index| {
            PathBuf::from(format!(
                "theme-{index:03}.{}",
                if index % 2 == 0 { "ini" } else { "txt" }
            ))
        });
        let candidates = bounded_theme_candidates(paths);
        assert_eq!(candidates.len(), 128);
        assert!(
            candidates
                .iter()
                .all(|path| path.extension().is_some_and(|ext| ext == "ini"))
        );

        let visited = std::cell::Cell::new(0);
        let no_themes = (0..10_000).map(|index| {
            visited.set(visited.get() + 1);
            PathBuf::from(format!("entry-{index:05}.txt"))
        });
        assert!(bounded_theme_candidates(no_themes).is_empty());
        assert_eq!(visited.get(), 512, "directory-entry inspection is capped");
    }

    #[test]
    fn local_theme_loader_resolves_only_the_enumerated_sources() {
        let sources = vec![
            (
                "base-theme".to_string(),
                "base-theme.ini".to_string(),
                "name=Base\n$primary=#112233\naccent=$primary\n".to_string(),
            ),
            (
                "custom".to_string(),
                "custom.ini".to_string(),
                "import=base-theme.ini\nname=Custom\naccent=#445566\n".to_string(),
            ),
        ];
        let themes = resolve_local_themes(&sources);
        let custom = themes
            .iter()
            .find(|theme| theme.source_id == "custom")
            .unwrap();
        assert_eq!(custom.definition.name, "Custom");
        assert_eq!(custom.definition.palette.accent, 0x445566ff);
        assert!(custom.definition.ignored_keys.is_empty());
    }

    #[test]
    fn theme_primary_colors_use_canonical_palette_tokens_and_rgb_channels() {
        let palette = crate::theme::ThemePalette {
            accent: 0x11223344,
            accent2: 0x22334455,
            banner_top: 0x33445566,
            banner_bottom: 0x44556677,
            panel: 0x55667788,
            row_stripe: 0x66778899,
            selection_color: 0x778899aa,
            text: 0x8899aabb,
            text_selected: 0x99aabbcc,
            text_dim: 0xaabbccdd,
            text_muted: 0xbbccddee,
            toggle_on: 0xccddeeff,
            toggle_off: 0xddeeff00,
        };
        assert_eq!(
            theme_primary_colors(palette),
            (0x112233, 0x223344, 0x334455, 0x445566, 0x556677, 0x8899aa)
        );
        assert_eq!(theme_gdi_color(palette.accent), 0x00332211);
    }

    #[test]
    fn clean_recording_hotkey_toggles_only_on_a_focused_keydown_edge() {
        assert!(clean_recording_hotkey_rising_edge(true, false));
        assert!(!clean_recording_hotkey_rising_edge(true, true));
        assert!(!clean_recording_hotkey_rising_edge(false, true));
        assert!(clean_recording_hotkey_rising_edge(true, false));
    }

    #[test]
    fn menu_help_reserves_space_for_wrapped_and_wide_descriptions() {
        assert_eq!(hint_line_count("Short description.", 54), 1);
        assert_eq!(
            hint_line_count("descrição com acentos: ação, estação, liberação", 54),
            1
        );
        assert!(hint_line_count(&"long help text ".repeat(12), 54) > 1);
        assert_eq!(
            hint_line_count(
                "行界面帮助说明重复文本行界面帮助说明重复文本行界面帮助说明重复文本",
                54
            ),
            2
        );
        assert_eq!(hint_line_count("line one\nline two", 54), 2);
    }

    #[test]
    fn freecam_fov_hotkeys_are_gated_and_map_z_narrow_x_widen() {
        assert_eq!(freecam_fov_key(0x5a), Some(false));
        assert_eq!(freecam_fov_key(0x58), Some(true));
        assert_eq!(freecam_fov_key(0x41), None);
        assert!(should_capture_freecam_fov(false, true, false, false));
        assert!(!should_capture_freecam_fov(true, true, false, false));
        assert!(!should_capture_freecam_fov(false, false, false, false));
        assert!(!should_capture_freecam_fov(false, true, true, false));
        assert!(!should_capture_freecam_fov(false, true, false, true));
    }

    #[test]
    fn queued_os_text_repeats_coalesce_without_losing_repeat_count() {
        let mut queue = std::collections::VecDeque::new();
        assert!(enqueue_key(&mut queue, Key::Char('a')));
        for _ in 1..40 {
            assert!(enqueue_key(&mut queue, Key::Char('a')));
        }
        assert_eq!(queue.len(), 1);
        assert_eq!(
            queue.pop_front(),
            Some(Key::TextRepeat(TextRepeat::Character('a'), 40))
        );

        assert!(enqueue_key(&mut queue, Key::Bksp));
        for _ in 1..8 {
            assert!(enqueue_key(&mut queue, Key::Bksp));
        }
        assert_eq!(
            queue.pop_front(),
            Some(Key::TextRepeat(TextRepeat::Backspace, 8))
        );
        assert_eq!(
            (0..3)
                .map(|_| repeated_text_key(TextRepeat::Left))
                .collect::<Vec<_>>(),
            vec![Key::CaretLeft; 3]
        );
    }

    #[test]
    fn consumed_keyboard_key_up_is_paired_even_after_feature_state_changes() {
        let flags: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];
        flags[0x5a].store(true, Ordering::Release);
        assert!(consume_suppressed_key_up(0x5a, &flags));
        assert!(!consume_suppressed_key_up(0x5a, &flags));
        assert!(!consume_suppressed_key_up(256, &flags));
    }

    #[test]
    fn search_caret_edits_at_unicode_character_boundaries() {
        assert_eq!(
            key_of_with_search(0x25, true, true, false),
            Some(Key::CaretLeft)
        );
        assert_eq!(
            key_of_with_search(0x27, true, true, false),
            Some(Key::CaretRight)
        );
        assert_eq!(
            key_of_with_search(0x25, false, true, false),
            Some(Key::Move(3))
        );
        assert_eq!(
            key_of_with_search(0x43, true, true, true),
            Some(Key::CopyText)
        );
        assert_eq!(
            key_of_with_search(0x56, true, true, true),
            Some(Key::PasteText)
        );
        assert_eq!(
            key_of_with_search(0x58, true, true, true),
            Some(Key::CutText)
        );
        let (inserted, cursor) = insert_at_cursor("café", 3, 'X', 40).unwrap();
        assert_eq!(inserted, "cafXé");
        assert_eq!(cursor, 4);
        let (deleted, cursor) = remove_before_cursor(&inserted, cursor).unwrap();
        assert_eq!(deleted, "café");
        assert_eq!(cursor, 3);
        let (deleted, cursor) = remove_before_cursor(&deleted, deleted.len()).unwrap();
        assert_eq!(deleted, "caf");
        assert_eq!(cursor, 3);
        assert_eq!(previous_char_boundary("café", 5), 3);
        assert_eq!(next_char_boundary("café", 3), 5);
        assert!(insert_at_cursor("1234", 2, '5', 4).is_none());
        let (repeated, cursor) = insert_at_cursor("a", 1, 'a', 40).unwrap();
        let (repeated, _) = insert_at_cursor(&repeated, cursor, 'a', 40).unwrap();
        assert_eq!(repeated, "aaa");
        let (pasted, cursor) = paste_text_at_cursor("café", 3, "雪\n42", 40).unwrap();
        assert_eq!(pasted, "caf雪42é");
        assert_eq!(cursor, 8);
        assert!(paste_text_at_cursor("1234", 2, "5", 4).is_none());
    }

    #[test]
    fn weather_catalog_pages_follow_the_time_weather_page() {
        let weather = SECTIONS
            .iter()
            .position(|section| section.0 == "Weather & time")
            .expect("weather and time page");
        assert_eq!(parent(55), Some(weather));
        let rows = SECTIONS[weather].2;
        let picker = rows.iter().position(|row| *row == 41).unwrap();
        assert_eq!(rows.get(picker + 1), Some(&KEEP_WEATHER_ACTION));
        for group_section in 56..=62 {
            assert_eq!(parent(group_section), Some(55));
            assert!(!crate::toggles::weather_rows_for_group((group_section - 56) as u8).is_empty());
        }
    }

    #[test]
    fn weather_repair_and_season_picker_are_ordered_and_adjustable() {
        let weather = SECTIONS
            .iter()
            .position(|section| section.0 == "Weather & time")
            .expect("weather and time page");
        assert_eq!(parent(WEATHER_FIX_SECTION), Some(weather));
        let rows = SECTIONS[WEATHER_FIX_SECTION].2;
        assert_eq!(
            rows,
            &[
                WEATHER_FIX_ACTION,
                WEATHER_SEASON_ACTION,
                WEATHER_LET_GO_ACTION,
                WEATHER_TIMED_ACTION,
                WEATHER_LET_GO_NOW_ACTION,
                WEATHER_STATUS_ACTION,
                WEATHER_SEASON_NOW_ACTION,
                WEATHER_STORY_SEASON_ACTION,
                WEATHER_LOCK_ACTION,
                WEATHER_SESSION_ACTION,
            ]
        );
        assert_eq!(slider(WEATHER_SEASON_ACTION), Some((Some(0), 9)));
        assert!(
            row_label(&MENU.lock().unwrap(), &Row::Action(WEATHER_LET_GO_ACTION))
                .contains("Weather")
        );
        assert!(
            !help_en(
                &MENU.lock().unwrap(),
                &Row::Action(WEATHER_LET_GO_NOW_ACTION)
            )
            .is_empty()
        );
        assert!(
            help_en(&MENU.lock().unwrap(), &Row::Action(WEATHER_SEASON_ACTION))
                .starts_with("Follow the story")
        );
    }

    #[test]
    fn row_binding_page_supports_actions_and_menu_links() {
        assert_eq!(parent(ROW_BINDINGS_SECTION), Some(11));
        assert!(row_binding_supported(43));
        assert!(!row_binding_supported(crate::hotkey::WAYPOINT_ACTION));
        assert!(!row_binding_supported(crate::hotkey::WAYPOINT_PAD_ACTION));
        assert!(!row_binding_supported(ADD_ROW_BINDING_ACTION));
        assert!(row_binding_supported(page_binding_action(14)));
        assert_eq!(page_binding_section(page_binding_action(14)), Some(14));
        assert_eq!(
            page_binding_section(page_binding_action(SECTIONS.len())),
            None
        );
    }

    #[test]
    fn list_lines_keep_names_with_spaces_and_read_a_size() {
        assert_eq!(field_size("12.5x4"), Some(12.5));
        assert_eq!(field_size("0x0"), Some(0.0));
        assert_eq!(field_size("emerus"), None);
        assert_eq!(field_size("1x2x3"), None);
    }

    #[test]
    fn reset_closes_the_menu_and_drops_queued_keys() {
        OPEN.store(true, Ordering::Relaxed);
        KEYS.lock().unwrap().push_back(Key::Move(2));
        TYPING.store(true, Ordering::Relaxed);
        reset();
        assert!(!is_open());
        assert!(KEYS.lock().unwrap().is_empty());
        assert!(!TYPING.load(Ordering::Relaxed));
    }

    #[test]
    fn banner_unpacks_and_resizes() {
        let l = banner_levels();
        assert_eq!(l.iter().map(|x| x.0).collect::<Vec<_>>(), [718, 538, 404]);
        assert!(
            l.iter()
                .all(|(w, h, p)| p.len() == w * h && p.iter().all(|&c| c >> 24 == 255))
        );
        let flat = vec![0xff40_eeffu32; 20 * 4];
        assert!(
            resample(&flat, 20, 4, 13, 3)
                .iter()
                .chain(&resample(&flat, 20, 4, 31, 6))
                .all(|&c| c == 0xff40_eeff)
        );
        let mut px = vec![0u32; 308 * 70];
        assert!(
            draw_banner(&mut px, 308, BAR)
                && banner_height(308) == Some(69)
                && banner_height(440) == Some(99)
        );
    }

    #[test]
    #[ignore]
    fn menu_pngs() {
        let dir = std::path::PathBuf::from(std::env::var("WS_SHOT_DIR").unwrap_or(".".into()));
        crate::lang::set_code(&std::env::var("WS_SHOT_LANG").unwrap_or_default());
        for (name, section, row) in [
            ("menu-player", 0, Row::Action(26)),
            (
                "menu-appearance",
                APPEARANCE_SECTION,
                Row::Action(THEME_CYCLE_ACTION),
            ),
            ("menu-vehicles", 2, Row::Section(14)),
            ("menu-slider", 0, Row::Action(43)),
            ("menu-world-slider", 5, Row::Action(41)),
        ] {
            go_to(&mut MENU.lock().unwrap(), Some(section), row);
            let (w, h, px) = render(1080).unwrap();
            let rgb: Vec<u8> = px
                .iter()
                .flat_map(|p| {
                    let a = p >> 24;
                    let c = |sh: u32| (((p >> sh) & 0xff) + 0x50 * (255 - a) / 255) as u8;
                    [c(16), c(8), c(0)]
                })
                .collect();
            assert!(crate::shot::save(
                &dir.join(format!("{name}.png")),
                w as usize,
                h as usize,
                &rgb
            ));
        }
    }

    #[test]
    fn sections_nest_and_keep_every_row() {
        let old = [
            26, 29, 51, 28, 103, 116, 132, 133, 129, 135, 136, 123, 43, 83, 84, 76, 77, 78, 138,
            139, 81, 82, 50, 65, 79, 119, 120, 104, 101, 118, 102, 49, 27, 100, 110, 137, 124, 23,
            24, 25, 109, 117, 52, 126, 64, 45, 46, 44, 63, 47, 66, 48, 61, 57, 58, 59, 54, 2, 10,
            3, 40, 67, 68, 69, 70, 131, 4, 11, 71, 72, 22, 34, 20, 21, 32, 30, 36, 37, 38, 121,
            111, 112, 107, 113, 39, 19, 33, 14, 15, 18, 16, 17, 12, 55, 56, 41, 122, 31, 115, 114,
            105, 106, 134, 75, 73, 74, 0, 1, 53, 62, 128, 127, 9, 5, 6, 7, 13, 130, 35, 60,
        ];
        let all: Vec<usize> = SECTIONS.iter().flat_map(|x| x.2.iter().copied()).collect();
        assert!(
            [85, 86, 87, 88, 89, 92, 93, 99, TOGGLE + 40, TOGGLE + 41]
                .iter()
                .all(|i| all.contains(i))
        );
        assert!(
            old.iter().all(|i| all.contains(i)),
            "{:?}",
            old.iter().filter(|i| !all.contains(i)).collect::<Vec<_>>()
        );
        assert!((0..TOP).all(|k| parent(k).is_none()));
        assert!((TOP..SECTIONS.len()).all(|k| {
            // Skills & gym is not linked into the menu unless that feature is on.
            #[cfg(not(feature = "skills"))]
            if k == 25 {
                return true;
            }
            all.iter().filter(|&&i| i == SUB + k).count() == 1 && chain(k)[0] < TOP
        }));
        assert_eq!(chain(15), [2, 15]);
        assert_eq!(SECTIONS[15].0, "Vehicle tuning");
        let camera_section = SECTIONS
            .iter()
            .find(|section| section.0 == "Camera & GUI")
            .expect("camera section");
        assert!(camera_section.2.contains(&FREECAM_FOV_ACTION));
        assert!(camera_section.2.contains(&CLEAN_RECORDING_ACTION));
        assert!(camera_section.2.contains(&HOLIDAY_SNOW_ACTION));
        assert!(SECTIONS[11].2.contains(&(SUB + APPEARANCE_SECTION)));
        assert_eq!(SECTIONS[APPEARANCE_SECTION].0, "Appearance");
        assert_eq!(
            SECTIONS[APPEARANCE_SECTION].2,
            &[
                THEME_CYCLE_ACTION,
                PANEL_OPACITY_ACTION,
                MENU_FONT_ACTION,
                THEME_RELOAD_ACTION
            ]
        );
        assert_eq!(panel_opacity_alpha(65), 166);
        assert_eq!(panel_opacity_alpha(90), 230);
        assert_eq!(panel_opacity_alpha(100), 255);
        assert_eq!(
            slider(PANEL_OPACITY_ACTION).map(|(_, steps)| steps),
            Some(8)
        );
        assert_eq!(
            slider(MENU_FONT_ACTION).map(|(_, steps)| steps),
            Some(MENU_FONT_LABELS.len())
        );
        assert!(row_binding_supported(CLEAN_RECORDING_ACTION));
        assert!(row_binding_supported(HOLIDAY_SNOW_ACTION));
        let (fov_at, fov_steps) = slider(FREECAM_FOV_ACTION).expect("freecam FOV slider");
        assert_eq!(fov_steps, 111, "10° through 120° inclusive");
        assert!(fov_at.is_some_and(|value| value < fov_steps));
        assert_eq!(
            SECTIONS[0].2,
            &[
                26,
                SUB + 12,
                28,
                29,
                51,
                TOGGLE + crate::toggles::NO_VEHICLE_EJECTION,
                TOGGLE + 3,
                TOGGLE + 48,
                TOGGLE + 45,
                TOGGLE + 16,
                SUB + 42,
                SUB + 43
            ]
        );
        assert_eq!(
            parent(37),
            Some(4),
            "animations belong with People because they can target nearby people"
        );
        assert_eq!(
            (SECTIONS[MONEY].0, SECTIONS[24].0, parent(24)),
            ("Money", "Keys", Some(11))
        );
        assert_eq!(
            (SECTIONS[26].0, chain(26), SECTIONS[26].2),
            ("Prone", vec![0, 42, 26], &PRONE_SECTION[..])
        );
        assert!(
            PRONE_SECTION
                .iter()
                .copied()
                .eq(PRONE_ROWS.into_iter().chain(SCENE_ROWS)),
            "the section is the prone rows, then the scene test"
        );
        assert!(
            PRONE_ROWS
                .iter()
                .all(|&i| i >= TOGGLE + 64 && !PROGRESS_ROWS.contains(&i)),
            "prone rows are past every possible toggle row (64 bits) and not skill rows"
        );
        {
            let m = MENU.lock().unwrap();
            assert!(
                PRONE_ROWS
                    .iter()
                    .all(|&i| row_label(&m, &Row::Action(i)).contains(": ")
                        && !help_en(&m, &Row::Action(i)).is_empty())
            );
            assert!(
                SCENE_ROWS
                    .iter()
                    .all(|&i| row_label(&m, &Row::Action(i)).contains(": ")
                        && help_en(&m, &Row::Action(i)).starts_with("Test: "))
            );
        }
        assert_eq!(
            slider(222),
            Some((Some(crate::prone::pad_choice()), crate::prone::PADS.len()))
        );
        assert!(
            POPUPS_ROW >= TOGGLE + 64
                && !PRONE_SECTION.contains(&POPUPS_ROW)
                && !PROGRESS_ROWS.contains(&POPUPS_ROW)
                && all.iter().filter(|&&i| i == POPUPS_ROW).count() == 1
        );
        assert_eq!(all.iter().filter(|&&i| i == 229).count(), 1);
        assert_eq!(
            row_label(&MENU.lock().unwrap(), &Row::Action(229)),
            "Modified edition (9 Dec 2026): prone by Zyder. WorldSmith by worldsmithh."
        );
        assert!(
            help_en(&MENU.lock().unwrap(), &Row::Action(229)).contains("worldsmithh")
                && help_en(&MENU.lock().unwrap(), &Row::Action(229)).contains("Zyder")
        );
        assert_eq!((SECTIONS[2].0, SECTIONS[6].0), ("Vehicles", "Police"));
        assert_eq!(
            SECTIONS[6].2.get(1..6),
            Some(
                &[
                    CLEAR_HEAT_ACTION,
                    CLEAR_IDENTIFICATION_ACTION,
                    CLOTHING_ICON_ACTION,
                    APPEARANCE_ICON_ACTION,
                    VEHICLE_ICON_ACTION
                ][..]
            )
        );
        {
            let m = MENU.lock().unwrap();
            assert_eq!(
                row_label(&m, &Row::Action(CLEAR_IDENTIFICATION_ACTION)),
                tr("Clear Identification")
            );
            assert!(
                help_en(&m, &Row::Action(CLEAR_IDENTIFICATION_ACTION))
                    .contains("clothing, appearance and vehicle identity")
            );
            assert_eq!(
                row_label(&m, &Row::Action(CLEAR_HEAT_ACTION)),
                tr("Clear Heat")
            );
            assert!(
                help_en(&m, &Row::Action(CLEAR_HEAT_ACTION)).contains("clears their heat tier")
            );
            for (action, label) in [
                (CLOTHING_ICON_ACTION, "Clothing Icon"),
                (APPEARANCE_ICON_ACTION, "Appearance Icon"),
                (VEHICLE_ICON_ACTION, "Vehicle Icon"),
            ] {
                assert!(row_label(&m, &Row::Action(action)).starts_with(&format!("{label}: ")));
                assert!(
                    help_en(&m, &Row::Action(action)).contains("restores only values still zero")
                );
            }
        }
        let my_vehicles = SECTIONS
            .iter()
            .find(|section| section.0 == "My vehicles")
            .expect("My vehicles exists");
        let autodrive = SECTIONS
            .iter()
            .find(|section| section.0 == "Autodrive")
            .expect("Autodrive exists");
        assert!(my_vehicles.2.contains(&(SUB + 41)));
        assert!(my_vehicles.2.contains(&(SUB + VEHICLE_BUILDS_SECTION)));
        assert_eq!(SECTIONS[VEHICLE_BUILDS_SECTION].0, "Saved vehicle builds");
        assert_eq!(parent(VEHICLE_BUILDS_SECTION), Some(14));
        assert!(
            SECTIONS[VEHICLE_BUILDS_SECTION]
                .2
                .contains(&SAVE_VEHICLE_BUILD_ACTION)
        );
        assert!(
            SECTIONS[VEHICLE_BUILDS_SECTION]
                .2
                .contains(&EXPAND_VEHICLE_BUILDS_ACTION)
        );
        assert_eq!(
            autodrive.2,
            &[
                420,
                421,
                422,
                423,
                72,
                crate::hotkey::AUTODRIVE_WAYPOINT_ACTION,
                crate::hotkey::AUTODRIVE_WAYPOINT_PAD_ACTION,
            ]
        );
        for (action, label) in [
            (crate::hotkey::WAYPOINT_ACTION, "Teleport to Waypoint Key:"),
            (
                crate::hotkey::UNDO_TELEPORT_ACTION,
                "Undo Last Teleport Key:",
            ),
            (
                crate::hotkey::AUTODRIVE_WAYPOINT_ACTION,
                "Auto Drive to Waypoint Key:",
            ),
        ] {
            assert!(action_section(action).is_some());
            assert!(
                crate::lang::english(|| row_label(&MENU.lock().unwrap(), &Row::Action(action)))
                    .starts_with(label)
            );
            assert!(
                help_en(&MENU.lock().unwrap(), &Row::Action(action)).contains("unset by default")
            );
        }
        assert!(action_section(VEHICLE_JUMP_KEY_ACTION).is_some());
        assert!(
            crate::lang::english(|| row_label(
                &MENU.lock().unwrap(),
                &Row::Action(VEHICLE_JUMP_KEY_ACTION)
            ))
            .starts_with("Vehicle Jump Key:")
        );
        assert!(
            help_en(&MENU.lock().unwrap(), &Row::Action(VEHICLE_JUMP_KEY_ACTION))
                .contains("off by default")
        );
        for (action, label) in [
            (
                crate::hotkey::WAYPOINT_PAD_ACTION,
                "Teleport to Waypoint Pad Combo:",
            ),
            (
                crate::hotkey::UNDO_TELEPORT_PAD_ACTION,
                "Undo Last Teleport Pad Combo:",
            ),
            (
                crate::hotkey::AUTODRIVE_WAYPOINT_PAD_ACTION,
                "Auto Drive to Waypoint Pad Combo:",
            ),
            (
                crate::hotkey::VEHICLE_JUMP_PAD_ACTION,
                "Vehicle Jump Pad Combo:",
            ),
        ] {
            assert!(action_section(action).is_some());
            assert!(
                crate::lang::english(|| row_label(&MENU.lock().unwrap(), &Row::Action(action)))
                    .starts_with(label)
            );
            assert!(
                help_en(&MENU.lock().unwrap(), &Row::Action(action)).contains("controller combo")
            );
        }
        let editor = SECTIONS
            .iter()
            .find(|section| section.0 == "Character editor")
            .expect("Character editor exists");
        assert!(editor.2.contains(&346));
        assert_eq!(
            slider(346),
            Some(crate::character_editor::arm_length_slider())
        );
        assert!(row_label(&MENU.lock().unwrap(), &Row::Action(346)).starts_with("Arm length:"));
        assert!(all.contains(&434));
        assert!(help_en(&MENU.lock().unwrap(), &Row::Action(434)).contains("horn"));
        let controls = SECTIONS
            .iter()
            .find(|section| section.0 == "Controls")
            .expect("Controls section exists");
        assert!(controls.2.contains(&435) && controls.2.contains(&436));
        assert!(
            !controls.2.contains(&258) && !controls.2.contains(&259),
            "player jump controls live in Movement"
        );
        assert!(help_en(&MENU.lock().unwrap(), &Row::Action(435)).contains("forward burst"));
        assert!(help_en(&MENU.lock().unwrap(), &Row::Action(436)).contains("sideways"));
        assert!(
            help_en(&MENU.lock().unwrap(), &Row::Action(54))
                .contains("second Enter press within 3 s")
        );
        let vehicle_looks = SECTIONS
            .iter()
            .find(|section| section.0 == "Vehicle looks")
            .expect("Vehicle looks section exists");
        assert!(vehicle_looks.2.contains(&(SUB + VEHICLE_PAINT_SECTION)));
        assert_eq!(parent(VEHICLE_PAINT_SECTION), Some(16));
        let paint = &SECTIONS[VEHICLE_PAINT_SECTION];
        assert_eq!(paint.0, "Vehicle paint");
        assert_eq!(
            paint.2,
            &[
                437,
                438,
                439,
                460,
                461,
                462,
                PRIMARY_PAINT_PRESET_ACTION,
                LIVE_PAINT_ACTION,
                APPLY_PAINT_ACTION,
                SECONDARY_PAINT_FROM_PRIMARY_ACTION,
                RESTORE_ORIGINAL_PAINT_ACTION
            ]
        );
        assert!((437..=439).chain(460..=462).all(|action| {
            help_en(&MENU.lock().unwrap(), &Row::Action(action)).contains("RGB channel")
        }));
        assert!(
            help_en(
                &MENU.lock().unwrap(),
                &Row::Action(RESTORE_ORIGINAL_PAINT_ACTION)
            )
            .contains("four original paint slots")
        );
        assert!(
            [
                43, 105, 106, 143, 41, 55, 56, 46, 66, 83, 84, 52, 31, 12, 64
            ]
            .iter()
            .all(|i| all.contains(i) || *i == 42)
        );
        assert_eq!(
            (
                step1(0, 4, true),
                step1(0, 4, false),
                step1(4, 4, true),
                step1(1, 4, false),
                step1(3, 4, false)
            ),
            (1, 4, 1, 4, 2)
        );
        assert!(slider(29).is_none() && slider(31) == Some((None, 4)));
        for (name, title) in [
            ("Player movement", "Movement"),
            ("Player effects", "Player effects"),
            ("Map & ESP", "Map & ESP"),
            ("Weather & time", "Weather & time"),
            ("Editor tools", "Editor tools"),
            ("Head, jaw & chin", "Head, jaw & chin"),
            ("Cheeks & eyes", "Cheeks & eyes"),
            ("Ears & neck", "Ears & neck"),
        ] {
            let section = SECTIONS
                .iter()
                .find(|section| section.0 == title)
                .expect("organized submenu exists");
            assert!(
                chain(
                    SECTIONS
                        .iter()
                        .position(|candidate| candidate.0 == title)
                        .unwrap()
                )[0] < TOP,
                "{name} has a main-menu parent"
            );
            assert!(
                section.2.len() <= 16,
                "{name} fits on one visible menu page"
            );
        }
        assert_eq!(
            SECTIONS
                .iter()
                .find(|section| section.0 == "Face sculpt")
                .unwrap()
                .2,
            &[SUB + 47, SUB + 48, SUB + 49]
        );
        assert_eq!(
            SECTIONS
                .iter()
                .find(|section| section.0 == "Movement")
                .unwrap()
                .2,
            MOVEMENT_ACTIONS
        );
    }

    #[test]
    fn rgb_channel_wraps_at_byte_limits() {
        assert_eq!(step_rgb_channel(255, true), 0);
        assert_eq!(step_rgb_channel(0, false), 255);
        assert_eq!(step_rgb_channel(42, true), 43);
        assert_eq!(step_rgb_channel(42, false), 41);
    }

    #[test]
    fn runtime_full_upgrade_is_in_vehicle_tuning_and_requires_being_inside() {
        assert!(SECTIONS[15].2.contains(&FULL_UPGRADE_RUNTIME_ACTION));
        let mut here = Here::default();
        assert!(!applies(FULL_UPGRADE_RUNTIME_ACTION, &here));
        here.inside = true;
        assert!(applies(FULL_UPGRADE_RUNTIME_ACTION, &here));
    }

    #[test]
    fn saved_build_enter_applies_and_right_spawns() {
        assert_eq!(
            vehicle_build_activation(false),
            VehicleBuildActivation::ApplyCurrent
        );
        assert_eq!(
            vehicle_build_activation(true),
            VehicleBuildActivation::SpawnSaved
        );
    }

    #[test]
    fn paint_presets_match_the_thirteen_kerosene_rgb_values() {
        assert_eq!(
            PAINT_PRESETS,
            [
                ("Crimson Red", [200, 20, 20]),
                ("Blaze Orange", [245, 100, 15]),
                ("Race Yellow", [245, 205, 25]),
                ("Lime Green", [110, 225, 40]),
                ("Racing Green", [15, 95, 40]),
                ("Electric Cyan", [25, 205, 235]),
                ("Ultra Blue", [20, 75, 225]),
                ("Royal Purple", [125, 35, 200]),
                ("Hot Pink", [245, 55, 155]),
                ("Pure White", [240, 240, 240]),
                ("Metallic Silver", [165, 170, 178]),
                ("Graphite", [48, 52, 58]),
                ("Midnight Black", [12, 12, 14]),
            ]
        );
    }

    #[test]
    fn original_paint_snapshot_requires_four_known_slot_states() {
        use crate::spawn::RuntimeModSlotState::{Empty, Item, Unknown};
        assert_eq!(
            paint_items_from_states([Some(Empty), Some(Item(0x11)), Some(Empty), Some(Item(0x22))]),
            Some([0, 0x11, 0, 0x22])
        );
        assert_eq!(
            paint_items_from_states([Some(Empty), Some(Unknown), Some(Empty), Some(Empty)]),
            None
        );
        assert_eq!(
            paint_items_from_states([Some(Empty), None, Some(Empty), Some(Empty)]),
            None
        );
    }

    #[test]
    fn bodyguard_spawn_action_is_visible_in_ped_spawner_section() {
        let spawner = SECTIONS
            .iter()
            .find(|section| section.0 == "Ped spawner")
            .expect("Ped spawner section exists");
        assert!(spawner.2.contains(&47));
        assert_eq!(
            crate::lang::english(|| row_label(&MENU.lock().unwrap(), &Row::Action(47))),
            "Spawn bodyguards: soldier"
        );
    }

    #[test]
    fn ped_spawner_groups_selection_and_spawn_destinations() {
        let people = SECTIONS
            .iter()
            .find(|section| section.0 == "People")
            .expect("People section exists");
        assert!(people.2.contains(&(SUB + 40)));
        assert!(
            ![44, 45, 46, 47, 48, 61, 63, 64, 66, 285]
                .iter()
                .any(|action| people.2.contains(action))
        );
        let spawner = SECTIONS
            .iter()
            .find(|section| section.0 == "Ped spawner")
            .expect("Ped spawner section exists");
        assert!(
            [44, 45, 46, 47, 48, 61, 63, 64, 66, 285]
                .iter()
                .all(|action| spawner.2.contains(action))
        );
        assert_eq!(spawner.2[0], 64);
        assert_eq!(spawner.2[1], 45);
        assert_eq!(spawner.2[3], 44);
        assert_eq!(spawner.2[4], 63);
        assert_eq!(spawner.2[5], 47);
        assert!(help_en(&MENU.lock().unwrap(), &Row::Action(44)).contains("chosen person"));
        assert!(help_en(&MENU.lock().unwrap(), &Row::Action(63)).contains("chosen person"));
        assert!(help_en(&MENU.lock().unwrap(), &Row::Action(47)).contains("selected ped"));
    }

    #[test]
    fn go_to_last_saved_position_is_in_the_teleport_section() {
        let tp = SECTIONS
            .iter()
            .find(|section| section.0 == "Teleport")
            .expect("Teleport section exists");
        assert!(tp.2.contains(&7) && tp.2.contains(&8));
        assert_eq!(
            crate::lang::english(|| row_label(&MENU.lock().unwrap(), &Row::Action(8))),
            "Go to last saved position"
        );
    }

    #[test]
    fn menu_sections_keep_related_actions_in_a_clear_order() {
        let rows = |name: &str| {
            SECTIONS
                .iter()
                .find(|section| section.0 == name)
                .expect("section exists")
                .2
        };
        let teleport = rows("Teleport");
        assert_eq!(
            teleport,
            &[
                9,
                crate::hotkey::WAYPOINT_ACTION,
                crate::hotkey::WAYPOINT_PAD_ACTION,
                53,
                7,
                8,
                SUB + 39,
                5,
                6,
                261,
                crate::hotkey::UNDO_TELEPORT_ACTION,
                crate::hotkey::UNDO_TELEPORT_PAD_ACTION,
                74,
            ]
        );
        let mut menu = Menu {
            open: true,
            at: None,
            path: Vec::new(),
            sel: vec![0],
            rows: Vec::new(),
            cats: [Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            slots: false,
            status: String::new(),
            keys: [false; 6],
            var: None,
            var_group: None,
            cars: None,
            section: Some(CURRENT_VEHICLE_PARTS_SECTION),
            pick: None,
            index: Vec::new(),
            search: None,
            favorite_confirm: None,
            saved: false,
            wardrobe: None,
            parts: Some(vec![crate::spawn::InstalledPart {
                item_hash: 0x321,
                slot_hash: Some(0),
            }]),
            available_parts: Some((
                0x55,
                vec![crate::spawn::InstalledPart {
                    item_hash: 0x123,
                    slot_hash: Some(0),
                }],
            )),
            available_slot: None,
            global_parts: None,
            show_global_parts: false,
        };
        menu.available_slot = Some(0);
        rebuild(&mut menu);
        assert!(matches!(
            menu.rows.as_slice(),
            [
                Row::Action(BROWSE_ALL_GAME_PARTS_ACTION),
                Row::Action(BACK_TO_PART_SLOTS_ACTION),
                Row::Action(BACK_TO_INSTALLED_PARTS_ACTION),
                Row::AvailablePart(0)
            ]
        ));
        assert_eq!(row_label(&menu, &Row::AvailableSlot(0)), "Slot 0x00000000");
        assert_eq!(
            row_label(&menu, &Row::AvailablePart(0)),
            "Slot 0x00000000 · Part 0x00000123"
        );
        menu.global_parts = Some((
            0,
            vec![crate::spawn::InstalledPart {
                item_hash: 0x456,
                slot_hash: Some(0),
            }],
        ));
        menu.show_global_parts = true;
        rebuild(&mut menu);
        assert!(matches!(
            menu.rows.as_slice(),
            [
                Row::Action(BROWSE_ALL_GAME_PARTS_ACTION),
                Row::Action(BACK_TO_KIT_PARTS_ACTION),
                Row::Action(BACK_TO_PART_SLOTS_ACTION),
                Row::Action(BACK_TO_INSTALLED_PARTS_ACTION),
                Row::GlobalPart(0)
            ]
        ));
        assert_eq!(
            row_label(&menu, &Row::GlobalPart(0)),
            "Slot 0x00000000 · Part 0x00000456"
        );
        menu.available_parts = None;
        menu.available_slot = None;
        menu.global_parts = None;
        menu.show_global_parts = false;
        rebuild(&mut menu);
        assert!(matches!(
            menu.rows.as_slice(),
            [
                Row::Action(REFRESH_VEHICLE_PARTS_ACTION),
                Row::Action(BROWSE_VEHICLE_PARTS_ACTION),
                Row::Part(0)
            ]
        ));
    }

    fn english_keys() -> std::collections::BTreeSet<String> {
        use crate::{esp, jiggle, people, toggles};
        let mut v: Vec<&str> = Vec::new();
        v.extend(SECTIONS.iter().flat_map(|s| [s.0, s.1]));
        v.extend(
            ROOT.iter()
                .copied()
                .filter(|r| !["Jason", "Lucia"].contains(r)),
        );
        v.extend(toggles::NAMES);
        #[cfg(feature = "skills")]
        v.extend(
            crate::progress::RANK_NAMES
                .iter()
                .chain(&crate::progress::GYM_NAMES),
        );
        // The public build shortens this line. Both configurations keep it in the translation files.
        #[cfg(feature = "skills")]
        v.extend(["Switch character, play as someone else, your clothes, body"]);
        v.extend(
            VEHICLE_CLASSES
                .iter()
                .map(|c| c.1)
                .chain(["Other", "D-pad down"]),
        );
        v.extend(PAINT_RGB_LABELS);
        v.extend(PAINT_PRESETS.iter().map(|preset| preset.0));
        v.extend([
            "No runtime paint found for this slot",
            "Primary paint applied; secondary paint failed",
        ]);
        v.extend(
            VAR_GROUPS
                .iter()
                .chain(&CORNERS)
                .chain(&jiggle::NAMES)
                .chain(&jiggle::PART)
                .chain(&people::NEAR_ACTIONS),
        );
        v.extend(
            TIMES
                .iter()
                .map(|t| t.1)
                .chain(DIRTS.iter().map(|d| d.0))
                .chain(FLY_KEYS.iter().map(|f| f.1)),
        );
        v.extend(
            [
                "Weather Types",
                "Main List",
                "Classic",
                "Winter",
                "Spring",
                "Summer",
                "Autumn",
                "Mission",
            ]
            .into_iter()
            .chain(toggles::VIGNETTES.iter().map(|w| w.0))
            .chain(toggles::FLY.iter().map(|w| w.0))
            .chain(toggles::FOCUS_SLOWS.iter().map(|w| w.0))
            .chain(esp::MODES.iter().map(|m| m.0)),
        );
        v.extend(
            crate::character_editor::BODY_SLIDERS
                .iter()
                .map(|s| s.label),
        );
        v.extend(
            crate::character_editor::FACE_SLIDERS
                .iter()
                .map(|s| s.label),
        );
        v.extend(crate::car::AP_MODES.iter().copied());
        v.extend(crate::car::AP_STYLES.iter().map(|s| s.0));
        v.extend(crate::car::AP_DRIVERS.iter().copied());
        v.extend(crate::gaps::TITLES);
        v.extend(crate::input::CHOICES);
        v.extend(
            ["Squad order"]
                .into_iter()
                .chain(crate::people::SQUAD_ORDERS),
        );
        {
            let m = MENU.lock().unwrap();
            let rows = (0..SECTIONS.len()).map(Row::Section).chain(
                (0..TOGGLE + toggles::NAMES.len())
                    .chain(PROGRESS_ROWS)
                    .chain(PRONE_ROWS)
                    .chain([
                        POPUPS_ROW,
                        454,
                        455,
                        456,
                        457,
                        458,
                        459,
                        CLEAR_IDENTIFICATION_ACTION,
                        CLEAR_HEAT_ACTION,
                        CLOTHING_ICON_ACTION,
                        APPEARANCE_ICON_ACTION,
                        VEHICLE_ICON_ACTION,
                        REFRESH_VEHICLE_PARTS_ACTION,
                        BROWSE_VEHICLE_PARTS_ACTION,
                        BACK_TO_INSTALLED_PARTS_ACTION,
                        BACK_TO_PART_SLOTS_ACTION,
                        BROWSE_ALL_GAME_PARTS_ACTION,
                        BACK_TO_KIT_PARTS_ACTION,
                        NITROUS_PART_ACTION,
                        BRAKE_POWER_ACTION,
                        GRIP_ACTION,
                        VEHICLE_JUMP_ACTION,
                        VEHICLE_JUMP_HEIGHT_ACTION,
                        VEHICLE_JUMP_KEY_ACTION,
                    ])
                    .chain(SUPER_JUMP_ACTIONS.iter().copied())
                    .chain(300..=310)
                    .chain([
                        360, 400, 410, 420, 421, 422, 423, 430, 431, 432, 433, 434, 435, 436,
                    ])
                    .chain(437..=439)
                    .chain(460..=467)
                    .chain(240..=crate::gaps::LAST)
                    .map(Row::Action),
            );
            for r in rows.chain([
                Row::Search,
                Row::Slot(0),
                Row::Saved(0),
                Row::Pick(0, 0),
                Row::Pick(0, 1),
                Row::Part(0),
                Row::AvailableSlot(0),
                Row::AvailablePart(0),
                Row::GlobalPart(0),
            ]) {
                v.push(help_en(&m, &r));
            }
            TRACKED.store(true, Ordering::Relaxed);
            v.push(help_en(&m, &Row::Action(32)));
            TRACKED.store(false, Ordering::Relaxed);
        }
        // The public build does not compile these rows, but the translation files still
        // carry them so the full configuration checks out.
        #[cfg(not(feature = "experiments"))]
        v.extend([
            "Dive (test)",
            "gets up",
            "prone state set and held at landing",
            "prone state set at landing",
            "prone, asked at landing",
            "Test: Enter dives straight ahead with the game's get-out-of-the-way move; Left / Right: how it ends (he gets up, or stays down in prone, in one of three ways); what the game does goes to the log",
        ]);
        #[cfg(not(feature = "skills"))]
        v.extend([
            "Switch character, play as someone else, your clothes, body, skills and gym",
            "Skills & gym",
            "Skill ranks and gym levels of Jason or Lucia (changes the save; backed up first)",
            "Apply gym levels (changes the save)",
            "Apply skill ranks (changes the save)",
            "Every skill rank to 100 and every gym level to 5, then writes them (saves are backed up first)",
            "Gym cardio level",
            "Gym focus level",
            "Gym muscle level",
            "Left / Right: 0 to 100; Apply skill ranks writes it",
            "Left / Right: 1 to 5; Apply gym levels writes it",
            "Loads the character's skill ranks and gym levels into the rows below",
            "Max everything (changes the save)",
            "Max focus rank",
            "Max health rank",
            "Max melee stamina rank",
            "Max stamina rank",
            "Read current levels",
            "Writes the four skill ranks for the character you play (saves are backed up first)",
            "Writes the gym levels for the character you play (saves are backed up first)",
        ]);
        let retired =
            |s: &str| s.is_empty() || s.starts_with("Retired") || s.starts_with("(retired");
        let mut keys: std::collections::BTreeSet<String> = v
            .into_iter()
            .filter(|s| !retired(s))
            .map(String::from)
            .collect();
        for e in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
            let text = std::fs::read_to_string(e.unwrap().path()).unwrap_or_default();
            let src: String = text
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .flat_map(|l| {
                    [
                        l, "
",
                    ]
                })
                .collect();
            for (i, _) in src.match_indices("tr(\"") {
                if src[..i]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_')
                {
                    continue;
                }
                let (mut s, mut it) = (String::new(), src[i + 4..].chars());
                while let Some(c) = it.next() {
                    match c {
                        '"' => break,
                        '\\' => s.extend(it.next()),
                        c => s.push(c),
                    }
                }
                keys.insert(s);
            }
        }
        keys
    }

    fn translations_dir() -> std::path::PathBuf {
        std::env::var_os("WORLDSMITH_TRANSLATIONS")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                let core = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
                [
                    core.join("../translations"),
                    core.join("../../worldsmith-public/translations"),
                ]
                .into_iter()
                .find(|d| d.is_dir())
                .unwrap_or_else(|| core.join("../translations"))
            })
    }

    #[test]
    fn every_language_has_every_string() {
        let keys = english_keys();
        let mut missing = Vec::new();
        for e in std::fs::read_dir(translations_dir())
            .into_iter()
            .flatten()
            .flatten()
        {
            let (path, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
            if !name.ends_with(".toml") || name == "en.toml" {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let have: std::collections::BTreeSet<&str> = text
                .lines()
                .filter(|l| l.starts_with('"') && !l.trim_end().ends_with("= \"\""))
                .filter_map(|l| l[1..].split('"').next())
                .collect();
            let gone: Vec<&str> = keys
                .iter()
                .map(String::as_str)
                .filter(|k| !k.contains('"') && !have.contains(k))
                .collect();
            if !gone.is_empty() {
                missing.push(format!("{name}: {} missing: {gone:?}", gone.len()));
            }
        }
        assert!(
            missing.is_empty(),
            "translate every new string into every language:
{}",
            missing.join(
                "
"
            )
        );
    }

    #[test]
    fn en_toml() {
        let keys = english_keys();
        assert!(
            keys.len() > 300
                && keys.contains("Invincible (god mode)")
                && keys.contains("Language")
                && keys.contains("ON")
        );
        assert!(
            !keys.contains("Jason") && !keys.contains("Psycho") && !keys.contains("Mandy"),
            "game names are not ours to translate"
        );
        let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
        let mut out = String::from(concat!(
            "# worldsmith menu text: the English originals. Written from the mod's code: do not edit by hand.\n",
            "#\n",
            "# To translate: copy this file to <language code>.toml (zh-CN.toml, de.toml, pt-BR.toml, ...),\n",
            "# set `language` to the language's own name, and translate the right-hand side of each line.\n",
            "# Keep the left-hand side exactly as it is. A line left out or empty shows the English.\n",
            "# Names from the game (people, vehicles, places) are not in here: they stay as the game has them.\n",
            "# How to send it: CONTRIBUTING.md.\n",
            "\n",
            "language = \"English\"\n",
            "# A Windows font for scripts Segoe UI lacks, e.g. \"Microsoft YaHei UI\" (Chinese), \"Yu Gothic UI\" (Japanese),\n",
            "# \"Malgun Gothic\" (Korean). Leave it out for Latin, Cyrillic or Greek.\n",
            "# font = \"\"\n",
            "\n",
            "[strings]\n",
        ));
        for k in &keys {
            out += &format!("{} = {}\n", q(k), q(k));
        }
        let dir = translations_dir();
        let path = dir.join("en.toml");
        if std::fs::read_to_string(&path).ok().as_deref() != Some(out.as_str()) {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&path, &out).unwrap();
            println!(
                "{} written ({} strings): commit it",
                path.display(),
                keys.len()
            );
        }
    }
}
