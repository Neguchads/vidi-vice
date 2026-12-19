// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

#![allow(dead_code)]

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicUsize, Ordering};

pub const WAYPOINT_ACTION: usize = 514;
pub const UNDO_TELEPORT_ACTION: usize = 515;
pub const AUTODRIVE_WAYPOINT_ACTION: usize = 516;
pub const WAYPOINT_PAD_ACTION: usize = 519;
pub const UNDO_TELEPORT_PAD_ACTION: usize = 520;
pub const AUTODRIVE_WAYPOINT_PAD_ACTION: usize = 521;
pub const VEHICLE_JUMP_PAD_ACTION: usize = 522;

static WAYPOINT_KEY: AtomicU16 = AtomicU16::new(0);
static UNDO_TELEPORT_KEY: AtomicU16 = AtomicU16::new(0);
static AUTODRIVE_WAYPOINT_KEY: AtomicU16 = AtomicU16::new(0);
static CAPTURE_ACTION: AtomicUsize = AtomicUsize::new(0);
static CAPTURE_HELD_KEY: AtomicU16 = AtomicU16::new(0);
static WAYPOINT_HELD: AtomicBool = AtomicBool::new(false);
static UNDO_TELEPORT_HELD: AtomicBool = AtomicBool::new(false);
static AUTODRIVE_WAYPOINT_HELD: AtomicBool = AtomicBool::new(false);
static VEHICLE_JUMP_HELD: AtomicBool = AtomicBool::new(false);
static WAYPOINT_PAD: AtomicU32 = AtomicU32::new(0);
static UNDO_TELEPORT_PAD: AtomicU32 = AtomicU32::new(0);
static AUTODRIVE_WAYPOINT_PAD: AtomicU32 = AtomicU32::new(0);
static VEHICLE_JUMP_PAD: AtomicU32 = AtomicU32::new(0);
static WAYPOINT_PAD_HELD: AtomicBool = AtomicBool::new(false);
static UNDO_TELEPORT_PAD_HELD: AtomicBool = AtomicBool::new(false);
static AUTODRIVE_WAYPOINT_PAD_HELD: AtomicBool = AtomicBool::new(false);
static VEHICLE_JUMP_PAD_HELD: AtomicBool = AtomicBool::new(false);
const MAX_ROW_BINDINGS: usize = 64;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RowBinding {
    pub action: usize,
    pub key: u16,
    pub modifiers: u8,
    pub pad: u32,
    pub when: u8,
    pub keep_from_game: bool,
}
const MOD_CTRL: u8 = 1;
const MOD_ALT: u8 = 2;
const MOD_SHIFT: u8 = 4;
const MOD_MASK: u8 = MOD_CTRL | MOD_ALT | MOD_SHIFT;
static ROW_BINDINGS: OnceLock<std::sync::Mutex<Vec<RowBinding>>> = OnceLock::new();
static ROW_BINDING_IN_VEHICLE: AtomicBool = AtomicBool::new(false);
static ROW_BLOCKED_KEYS: OnceLock<std::sync::Mutex<std::collections::HashSet<u16>>> =
    OnceLock::new();
static ROW_PAD_CAPTURE_ACTION: AtomicUsize = AtomicUsize::new(0);
static ROW_PAD_CAPTURE_FIRST: AtomicU32 = AtomicU32::new(0);
static ROW_PAD_CAPTURE_PREVIOUS: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowPadCaptureEvent {
    WaitingForSecond(u32),
    Captured(u32),
    Cancelled,
    Conflict,
}
static ROW_HELD: OnceLock<std::sync::Mutex<std::collections::HashMap<usize, bool>>> =
    OnceLock::new();
static ROW_PAD_HELD: OnceLock<std::sync::Mutex<std::collections::HashMap<usize, bool>>> =
    OnceLock::new();
fn row_bindings() -> &'static std::sync::Mutex<Vec<RowBinding>> {
    ROW_BINDINGS.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn row_held() -> &'static std::sync::Mutex<std::collections::HashMap<usize, bool>> {
    ROW_HELD.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
fn row_pad_held() -> &'static std::sync::Mutex<std::collections::HashMap<usize, bool>> {
    ROW_PAD_HELD.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

pub(crate) fn action_key(action: usize) -> Option<u16> {
    match action {
        WAYPOINT_ACTION => WAYPOINT_KEY.load(Ordering::Relaxed),
        UNDO_TELEPORT_ACTION => UNDO_TELEPORT_KEY.load(Ordering::Relaxed),
        AUTODRIVE_WAYPOINT_ACTION => AUTODRIVE_WAYPOINT_KEY.load(Ordering::Relaxed),
        crate::menu::VEHICLE_JUMP_ACTION => crate::car::vehicle_jump_key_value(),
        _ => {
            return row_bindings()
                .lock()
                .unwrap()
                .iter()
                .find(|binding| binding.action == action)
                .map(|binding| binding.key);
        }
    }
    .into()
}

pub(crate) fn row_binding_settings() -> String {
    row_bindings()
        .lock()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(index, binding)| {
            format!(
                "row_keybind.{index}={:x},{:x},{:x},{:x},{},{}\n",
                binding.action,
                binding.key,
                binding.modifiers,
                binding.pad,
                binding.when,
                u8::from(binding.keep_from_game)
            )
        })
        .collect()
}

pub(crate) fn load_row_bindings(values: impl Iterator<Item = String>) {
    cancel_row_pad_capture();
    let mut bindings = row_bindings().lock().unwrap();
    bindings.clear();
    row_held().lock().unwrap().clear();
    row_pad_held().lock().unwrap().clear();
    for value in values.take(MAX_ROW_BINDINGS) {
        let fields: Vec<_> = value.split(',').collect();
        if fields.len() < 2 {
            continue;
        }
        let (Some(action), Some(key)) = (
            usize::from_str_radix(fields[0], 16).ok(),
            u16::from_str_radix(fields[1], 16).ok(),
        ) else {
            continue;
        };
        let parse_context = |value: Option<&&str>| {
            value
                .and_then(|v| v.parse::<u8>().ok())
                .filter(|v| *v <= 2)
                .unwrap_or(0)
        };
        let (modifiers, pad, when, keep_from_game) = match fields.len() {
            5.. => (
                u8::from_str_radix(fields[2], 16).unwrap_or(0) & MOD_MASK,
                u32::from_str_radix(fields[3], 16).unwrap_or(0),
                parse_context(fields.get(4)),
                fields.get(5).is_none_or(|value| *value != "0"),
            ),
            4 => (
                0,
                u32::from_str_radix(fields[2], 16).unwrap_or(0),
                parse_context(fields.get(3)),
                true,
            ),
            3 => (0, 0, parse_context(fields.get(2)), true),
            _ => (0, 0, 0, true),
        };
        if !crate::menu::row_binding_supported(action)
            || key != 0 && (!capture_key_supported(key) || fixed_key_conflict(key))
            || key == 0 && pad == 0
            || bindings
                .iter()
                .any(|b| b.action == action || key != 0 && b.key == key && b.modifiers == modifiers)
        {
            continue;
        }
        let pad = if pad == 0
            || row_pad_combo_supported_in(action, pad, &bindings)
                && !bindings
                    .iter()
                    .any(|binding| binding.action != action && binding.pad == pad)
        {
            pad
        } else {
            0
        };
        if key == 0 && pad == 0 {
            continue;
        }
        bindings.push(RowBinding {
            action,
            key,
            modifiers,
            pad,
            when,
            keep_from_game,
        });
    }
}

pub(crate) fn row_bindings_snapshot() -> Vec<RowBinding> {
    row_bindings().lock().unwrap().clone()
}
pub(crate) fn row_bindings_need_vehicle_context() -> bool {
    row_bindings()
        .lock()
        .unwrap()
        .iter()
        .any(|binding| binding.when != 0)
}
pub(crate) fn cycle_row_binding_context(action: usize) -> Option<u8> {
    let mut bindings = row_bindings().lock().unwrap();
    let binding = bindings
        .iter_mut()
        .find(|binding| binding.action == action)?;
    binding.when = (binding.when + 1) % 3;
    Some(binding.when)
}
pub(crate) fn toggle_row_binding_keep_from_game(action: usize) -> Option<bool> {
    let mut bindings = row_bindings().lock().unwrap();
    let binding = bindings
        .iter_mut()
        .find(|binding| binding.action == action)?;
    binding.keep_from_game = !binding.keep_from_game;
    Some(binding.keep_from_game)
}
pub(crate) fn row_binding_should_suppress_key(vk: u16, modifiers: u8, down: bool) -> bool {
    let bindings = row_bindings_snapshot();
    let in_vehicle = ROW_BINDING_IN_VEHICLE.load(Ordering::Relaxed);
    let mut blocked = ROW_BLOCKED_KEYS
        .get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let suppress_down = should_suppress_row_key(vk, modifiers, in_vehicle, &bindings);
    key_event_should_suppress(vk, down, suppress_down, &mut blocked)
}
fn should_suppress_row_key(
    vk: u16,
    modifiers: u8,
    in_vehicle: bool,
    bindings: &[RowBinding],
) -> bool {
    bindings.iter().any(|binding| {
        binding.key == vk
            && !binding.keep_from_game
            && binding_context_matches(binding.when, in_vehicle)
            && row_binding_modifiers_match(binding, modifiers, &bindings)
    })
}
fn key_event_should_suppress(
    vk: u16,
    down: bool,
    suppress_down: bool,
    blocked: &mut std::collections::HashSet<u16>,
) -> bool {
    if !down && blocked.remove(&vk) {
        return true;
    }
    if down && suppress_down {
        blocked.insert(vk);
    }
    down && suppress_down
}
pub(crate) fn cycle_row_binding_pad(action: usize, forward: bool) -> Option<String> {
    let snapshot = row_bindings_snapshot();
    let current = snapshot
        .iter()
        .find(|binding| binding.action == action)?
        .pad;
    let current_index = PAD_CHOICES
        .iter()
        .position(|choice| choice.0 == current)
        .unwrap_or(0);
    let n = PAD_CHOICES.len();
    let mut bindings = row_bindings().lock().unwrap();
    for offset in 1..n {
        let index = if forward {
            (current_index + offset) % n
        } else {
            (current_index + n - (offset % n)) % n
        };
        let mask = PAD_CHOICES[index].0;
        let duplicate = bindings
            .iter()
            .any(|binding| binding.action != action && mask != 0 && binding.pad == mask);
        if !duplicate
            && row_pad_supported(action, mask)
            && let Some(binding) = bindings.iter_mut().find(|binding| binding.action == action)
        {
            binding.pad = mask;
            row_pad_held().lock().unwrap().insert(action, false);
            return Some(pad_label(index));
        }
    }
    None
}
pub(crate) fn clear_row_bindings() {
    cancel_row_pad_capture();
    row_bindings().lock().unwrap().clear();
    row_held().lock().unwrap().clear();
    row_pad_held().lock().unwrap().clear();
}

pub(crate) fn begin_row_pad_capture(action: usize) -> bool {
    if capture_target() != 0
        || !row_bindings()
            .lock()
            .unwrap()
            .iter()
            .any(|binding| binding.action == action)
    {
        return false;
    }
    ROW_PAD_CAPTURE_FIRST.store(0, Ordering::Relaxed);
    ROW_PAD_CAPTURE_PREVIOUS.store(pad_buttons(), Ordering::Relaxed);
    ROW_PAD_CAPTURE_ACTION.store(action, Ordering::Release);
    true
}

pub(crate) fn cancel_row_pad_capture() {
    ROW_PAD_CAPTURE_ACTION.store(0, Ordering::Release);
    ROW_PAD_CAPTURE_FIRST.store(0, Ordering::Relaxed);
}

pub(crate) fn poll_row_pad_capture(menu_open: bool) -> Option<RowPadCaptureEvent> {
    let action = ROW_PAD_CAPTURE_ACTION.load(Ordering::Acquire);
    if action == 0 {
        return None;
    }
    if !menu_open {
        cancel_row_pad_capture();
        return Some(RowPadCaptureEvent::Cancelled);
    }
    let current = pad_buttons();
    let previous = ROW_PAD_CAPTURE_PREVIOUS.swap(current, Ordering::Relaxed);
    let first = ROW_PAD_CAPTURE_FIRST.load(Ordering::Relaxed);
    let (next_first, event) = row_pad_capture_step(first, current, previous);
    ROW_PAD_CAPTURE_FIRST.store(next_first, Ordering::Relaxed);
    match event? {
        RowPadCaptureEvent::Cancelled => {
            cancel_row_pad_capture();
            Some(RowPadCaptureEvent::Cancelled)
        }
        RowPadCaptureEvent::WaitingForSecond(first) => {
            Some(RowPadCaptureEvent::WaitingForSecond(first))
        }
        RowPadCaptureEvent::Captured(combo) => {
            if !assign_row_binding_pad(action, combo) {
                return Some(RowPadCaptureEvent::Conflict);
            }
            cancel_row_pad_capture();
            Some(RowPadCaptureEvent::Captured(combo))
        }
        RowPadCaptureEvent::Conflict => Some(RowPadCaptureEvent::Conflict),
    }
}

fn row_pad_capture_step(
    first: u32,
    current: u32,
    previous: u32,
) -> (u32, Option<RowPadCaptureEvent>) {
    let pressed = current & !previous;
    if first == 0 {
        if current == pressed && pressed.count_ones() == 1 && row_pad_button_supported(pressed) {
            return (pressed, Some(RowPadCaptureEvent::WaitingForSecond(pressed)));
        }
        return (0, None);
    }
    if current & first == 0 {
        return (0, (first == PAD_B).then_some(RowPadCaptureEvent::Cancelled));
    }
    if pressed.count_ones() == 1 && pressed != first && row_pad_button_supported(pressed) {
        return (first, Some(RowPadCaptureEvent::Captured(first | pressed)));
    }
    (first, None)
}

fn assign_row_binding_pad(action: usize, mask: u32) -> bool {
    if !row_pad_combo_supported(action, mask) {
        return false;
    }
    let mut bindings = row_bindings().lock().unwrap();
    let Some(binding) = bindings.iter_mut().find(|binding| binding.action == action) else {
        return false;
    };
    binding.pad = mask;
    row_pad_held().lock().unwrap().insert(action, false);
    true
}

fn row_pad_button_supported(mask: u32) -> bool {
    const BUTTONS: u32 = PAD_DPAD_UP
        | PAD_DPAD_DOWN
        | PAD_DPAD_LEFT
        | PAD_DPAD_RIGHT
        | PAD_START
        | PAD_BACK
        | PAD_L3
        | PAD_R3
        | PAD_LB
        | PAD_RB
        | PAD_A
        | PAD_B
        | PAD_X
        | PAD_Y
        | PAD_LT
        | PAD_RT;
    mask.count_ones() == 1 && mask & BUTTONS == mask
}

fn row_pad_combo_supported(action: usize, mask: u32) -> bool {
    let bindings = row_bindings_snapshot();
    row_pad_combo_supported_in(action, mask, &bindings)
}

fn row_pad_combo_supported_in(action: usize, mask: u32, bindings: &[RowBinding]) -> bool {
    if PAD_CHOICES.iter().any(|choice| choice.0 == mask) {
        return row_pad_supported(action, mask)
            && !bindings
                .iter()
                .any(|binding| binding.action != action && binding.pad == mask && mask != 0);
    }
    let assigned = [
        WAYPOINT_PAD.load(Ordering::Relaxed),
        UNDO_TELEPORT_PAD.load(Ordering::Relaxed),
        AUTODRIVE_WAYPOINT_PAD.load(Ordering::Relaxed),
        VEHICLE_JUMP_PAD.load(Ordering::Relaxed),
    ];
    let prone = crate::prone::PADS[crate::prone::pad_choice()].0;
    mask.count_ones() == 2
        && row_pad_button_supported(mask & mask.wrapping_neg())
        && row_pad_button_supported(mask & !(mask & mask.wrapping_neg()))
        && mask != (PAD_RB | PAD_DPAD_LEFT)
        && mask != PAD_FP.load(Ordering::Relaxed)
        && mask != prone
        && !assigned.into_iter().any(|used| used == mask && used != 0)
        && !bindings
            .iter()
            .any(|binding| binding.action != action && binding.pad == mask && mask != 0)
}

pub(crate) fn pad_combo_label(mask: u32) -> String {
    const LABELS: [(u32, &str); 16] = [
        (PAD_DPAD_UP, "D↑"),
        (PAD_DPAD_DOWN, "D↓"),
        (PAD_DPAD_LEFT, "D←"),
        (PAD_DPAD_RIGHT, "D→"),
        (PAD_START, "Start"),
        (PAD_BACK, "Back"),
        (PAD_L3, "L3"),
        (PAD_R3, "R3"),
        (PAD_LB, "LB"),
        (PAD_RB, "RB"),
        (PAD_A, "A"),
        (PAD_B, "B"),
        (PAD_X, "X"),
        (PAD_Y, "Y"),
        (PAD_LT, "LT"),
        (PAD_RT, "RT"),
    ];
    let labels: Vec<_> = LABELS
        .iter()
        .filter(|(bit, _)| mask & bit != 0)
        .map(|(_, label)| (*label).to_string())
        .collect();
    if labels.is_empty() {
        crate::lang::tr("Off").to_string()
    } else {
        labels.join(" + ")
    }
}

fn fixed_key_conflict(vk: u16) -> bool {
    reserved_action_key(vk)
        || [
            WAYPOINT_KEY.load(Ordering::Relaxed),
            UNDO_TELEPORT_KEY.load(Ordering::Relaxed),
            AUTODRIVE_WAYPOINT_KEY.load(Ordering::Relaxed),
            crate::car::vehicle_jump_key_value(),
        ]
        .contains(&vk)
}

pub(crate) fn action_key_label(action: usize) -> String {
    if capture_target() == action {
        return crate::lang::tr("Press a key").to_string();
    }
    let key = action_key(action).unwrap_or(0);
    if key == 0 {
        crate::lang::tr("Off").to_string()
    } else {
        key_label(key)
    }
}

pub(crate) fn action_settings() -> String {
    format!(
        "hotkey_waypoint={:x}\nhotkey_undo_teleport={:x}\nhotkey_autodrive_waypoint={:x}\nhotkey_pad_waypoint={:x}\nhotkey_pad_undo_teleport={:x}\nhotkey_pad_autodrive_waypoint={:x}\nhotkey_pad_vehicle_jump={:x}\n",
        WAYPOINT_KEY.load(Ordering::Relaxed),
        UNDO_TELEPORT_KEY.load(Ordering::Relaxed),
        AUTODRIVE_WAYPOINT_KEY.load(Ordering::Relaxed),
        WAYPOINT_PAD.load(Ordering::Relaxed),
        UNDO_TELEPORT_PAD.load(Ordering::Relaxed),
        AUTODRIVE_WAYPOINT_PAD.load(Ordering::Relaxed),
        VEHICLE_JUMP_PAD.load(Ordering::Relaxed),
    ) + &row_binding_settings()
}

pub(crate) fn load_action_settings(
    waypoint: Option<&str>,
    undo: Option<&str>,
    autodrive: Option<&str>,
    pad_waypoint: Option<&str>,
    pad_undo: Option<&str>,
    pad_autodrive: Option<&str>,
    pad_vehicle_jump: Option<&str>,
) {
    reset_action_keys();
    for (action, raw) in [
        (WAYPOINT_ACTION, waypoint),
        (UNDO_TELEPORT_ACTION, undo),
        (AUTODRIVE_WAYPOINT_ACTION, autodrive),
    ] {
        let Some(key) = raw.and_then(|value| u16::from_str_radix(value, 16).ok()) else {
            continue;
        };
        let _ = assign_action_key(action, key);
    }
    for (action, raw) in [
        (WAYPOINT_ACTION, pad_waypoint),
        (UNDO_TELEPORT_ACTION, pad_undo),
        (AUTODRIVE_WAYPOINT_ACTION, pad_autodrive),
        (crate::menu::VEHICLE_JUMP_ACTION, pad_vehicle_jump),
    ] {
        let Some(mask) = raw.and_then(|value| u32::from_str_radix(value, 16).ok()) else {
            continue;
        };
        let _ = assign_action_pad(action, mask);
    }
}

pub(crate) fn reset_action_keys() {
    WAYPOINT_KEY.store(0, Ordering::Relaxed);
    UNDO_TELEPORT_KEY.store(0, Ordering::Relaxed);
    AUTODRIVE_WAYPOINT_KEY.store(0, Ordering::Relaxed);
    WAYPOINT_HELD.store(false, Ordering::Relaxed);
    UNDO_TELEPORT_HELD.store(false, Ordering::Relaxed);
    AUTODRIVE_WAYPOINT_HELD.store(false, Ordering::Relaxed);
    VEHICLE_JUMP_HELD.store(false, Ordering::Relaxed);
    WAYPOINT_PAD.store(0, Ordering::Relaxed);
    UNDO_TELEPORT_PAD.store(0, Ordering::Relaxed);
    AUTODRIVE_WAYPOINT_PAD.store(0, Ordering::Relaxed);
    VEHICLE_JUMP_PAD.store(0, Ordering::Relaxed);
    WAYPOINT_PAD_HELD.store(false, Ordering::Relaxed);
    UNDO_TELEPORT_PAD_HELD.store(false, Ordering::Relaxed);
    AUTODRIVE_WAYPOINT_PAD_HELD.store(false, Ordering::Relaxed);
    VEHICLE_JUMP_PAD_HELD.store(false, Ordering::Relaxed);
    clear_row_bindings();
    reset_capture();
}

pub(crate) fn reset_capture() {
    CAPTURE_ACTION.store(0, Ordering::Relaxed);
    CAPTURE_HELD_KEY.store(0, Ordering::Relaxed);
}

pub(crate) fn begin_capture(action: usize) -> bool {
    cancel_row_pad_capture();
    if action == 0 {
        return false;
    }
    CAPTURE_ACTION.store(action, Ordering::Relaxed);
    true
}

pub(crate) fn capture_target() -> usize {
    CAPTURE_ACTION.load(Ordering::Relaxed)
}

pub(crate) fn capture_key_held(vk: u16) -> bool {
    CAPTURE_HELD_KEY.load(Ordering::Relaxed) == vk && vk != 0
}

pub(crate) fn note_capture_key_down(vk: u16) {
    CAPTURE_HELD_KEY.store(vk, Ordering::Relaxed);
}

pub(crate) fn note_capture_key_up(vk: u16) {
    let _ = CAPTURE_HELD_KEY.compare_exchange(vk, 0, Ordering::Relaxed, Ordering::Relaxed);
}

pub(crate) fn finish_capture(action: usize) {
    let _ = CAPTURE_ACTION.compare_exchange(action, 0, Ordering::Relaxed, Ordering::Relaxed);
}

pub(crate) fn clear_capture_key(action: usize) -> bool {
    let Some(key) = action_key_atomic(action) else {
        let mut bindings = row_bindings().lock().unwrap();
        let before = bindings.len();
        if let Some(binding) = bindings.iter_mut().find(|binding| binding.action == action) {
            binding.key = 0;
            binding.modifiers = 0;
            if binding.pad == 0 {
                bindings.retain(|binding| binding.action != action);
            }
            row_held().lock().unwrap().insert(action, false);
            return true;
        }
        row_held().lock().unwrap().remove(&action);
        return bindings.len() != before;
    };
    key.store(0, Ordering::Relaxed);
    finish_capture(action);
    true
}

fn action_key_atomic(action: usize) -> Option<&'static AtomicU16> {
    match action {
        WAYPOINT_ACTION => Some(&WAYPOINT_KEY),
        UNDO_TELEPORT_ACTION => Some(&UNDO_TELEPORT_KEY),
        AUTODRIVE_WAYPOINT_ACTION => Some(&AUTODRIVE_WAYPOINT_KEY),
        crate::menu::VEHICLE_JUMP_ACTION => Some(&crate::car::VEHICLE_JUMP_KEY),
        _ => None,
    }
}

pub(crate) fn capture_key_supported(vk: u16) -> bool {
    (0x30..=0x39).contains(&vk)
        || (0x41..=0x5a).contains(&vk) && !matches!(vk, 0x41 | 0x44 | 0x53 | 0x57)
        || (0x70..=0x7b).contains(&vk)
        || matches!(vk, 0xba..=0xc0 | 0xdb..=0xde)
}

fn reserved_action_key(vk: u16) -> bool {
    vk == crate::menu::KEY_OPEN.load(Ordering::Relaxed)
        || vk == crate::menu::KEY_ACT.load(Ordering::Relaxed)
        || vk == KEY_FP.load(Ordering::Relaxed)
        || vk == 0x76 // F7 is the always-available Clean Recording toggle.
}

fn assignment_error(
    action: usize,
    vk: u16,
    reserved: bool,
    assigned: [u16; 4],
) -> Option<&'static str> {
    if vk == 0 {
        return None;
    }
    if !capture_key_supported(vk) {
        return Some("This key cannot be bound");
    }
    if reserved
        || [
            WAYPOINT_ACTION,
            UNDO_TELEPORT_ACTION,
            AUTODRIVE_WAYPOINT_ACTION,
            crate::menu::VEHICLE_JUMP_ACTION,
        ]
        .into_iter()
        .enumerate()
        .any(|(i, other)| other != action && assigned[i] == vk)
    {
        return Some("This key is already in use");
    }
    None
}

pub(crate) fn assign_action_key(action: usize, vk: u16) -> Result<(), &'static str> {
    assign_action_key_with_modifiers(action, vk, 0)
}

pub(crate) fn assign_action_key_with_modifiers(
    action: usize,
    vk: u16,
    modifiers: u8,
) -> Result<(), &'static str> {
    let Some(key) = action_key_atomic(action) else {
        if !crate::menu::row_binding_supported(action) {
            return Err("This row cannot be bound");
        }
        if !capture_key_supported(vk) {
            return Err("This key cannot be bound");
        }
        let mut bindings = row_bindings().lock().unwrap();
        let modifiers = modifiers & MOD_MASK;
        if fixed_key_conflict(vk)
            || bindings.iter().any(|binding| {
                binding.action != action && binding.key == vk && binding.modifiers == modifiers
            })
        {
            return Err("This key is already in use");
        }
        if let Some(binding) = bindings.iter_mut().find(|binding| binding.action == action) {
            binding.key = vk;
            binding.modifiers = modifiers;
        } else if bindings.len() < MAX_ROW_BINDINGS {
            bindings.push(RowBinding {
                action,
                key: vk,
                modifiers,
                pad: 0,
                when: 0,
                keep_from_game: true,
            });
        } else {
            return Err("The binding limit has been reached");
        }
        finish_capture(action);
        row_held().lock().unwrap().insert(action, false);
        return Ok(());
    };
    let assigned = [
        WAYPOINT_KEY.load(Ordering::Relaxed),
        UNDO_TELEPORT_KEY.load(Ordering::Relaxed),
        AUTODRIVE_WAYPOINT_KEY.load(Ordering::Relaxed),
        crate::car::vehicle_jump_key_value(),
    ];
    if let Some(error) = assignment_error(action, vk, reserved_action_key(vk), assigned) {
        return Err(error);
    }
    key.store(vk, Ordering::Relaxed);
    finish_capture(action);
    Ok(())
}

pub(crate) fn key_label(vk: u16) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5a => char::from_u32(vk as u32).unwrap().to_string(),
        0x70..=0x7b => format!("F{}", vk - 0x6f),
        0xba => ";".into(),
        0xbb => "=".into(),
        0xbc => ",".into(),
        0xbd => "-".into(),
        0xbe => ".".into(),
        0xbf => "/".into(),
        0xc0 => "`".into(),
        0xdb => "[".into(),
        0xdc => "\\".into(),
        0xdd => "]".into(),
        0xde => "'".into(),
        _ => format!("VK 0x{vk:02X}"),
    }
}

pub(crate) fn poll_action_key(menu_open: bool, capturing: bool, in_vehicle: bool) -> Option<usize> {
    ROW_BINDING_IN_VEHICLE.store(in_vehicle, Ordering::Relaxed);
    let down = |key: &AtomicU16| {
        let vk = key.load(Ordering::Relaxed);
        vk != 0 && crate::pressed(vk)
    };
    let fixed = action_key_edges(
        [
            (WAYPOINT_ACTION, down(&WAYPOINT_KEY), &WAYPOINT_HELD),
            (
                UNDO_TELEPORT_ACTION,
                down(&UNDO_TELEPORT_KEY),
                &UNDO_TELEPORT_HELD,
            ),
            (
                AUTODRIVE_WAYPOINT_ACTION,
                down(&AUTODRIVE_WAYPOINT_KEY),
                &AUTODRIVE_WAYPOINT_HELD,
            ),
            (
                crate::menu::VEHICLE_JUMP_ACTION,
                down(&crate::car::VEHICLE_JUMP_KEY),
                &VEHICLE_JUMP_HELD,
            ),
        ],
        menu_open,
        capturing,
    );
    let bindings = row_bindings().lock().unwrap().clone();
    let mut held = row_held().lock().unwrap();
    let modifiers = modifier_mask();
    let mut row_action = None;
    for binding in &bindings {
        let down = binding.key != 0 && crate::pressed(binding.key);
        let was_down = held.insert(binding.action, down).unwrap_or(false);
        let when_matches = binding_context_matches(binding.when, in_vehicle);
        if !menu_open
            && !capturing
            && when_matches
            && row_binding_modifiers_match(binding, modifiers, &bindings)
            && !was_down
            && down
            && row_action.is_none()
        {
            row_action = Some(binding.action);
        }
    }
    fixed.or(row_action)
}

pub(crate) fn modifier_mask() -> u8 {
    let mut modifiers = 0;
    if crate::pressed(0x11) {
        modifiers |= MOD_CTRL;
    }
    if crate::pressed(0x12) {
        modifiers |= MOD_ALT;
    }
    if crate::pressed(0x10) {
        modifiers |= MOD_SHIFT;
    }
    modifiers
}

fn binding_modifiers_match(binding: u8, current: u8) -> bool {
    binding & MOD_MASK == current & MOD_MASK
}

fn row_binding_modifiers_match(binding: &RowBinding, current: u8, bindings: &[RowBinding]) -> bool {
    if binding_modifiers_match(binding.modifiers, current) {
        return true;
    }
    binding.modifiers == 0
        && current & MOD_MASK != 0
        && !bindings.iter().any(|other| {
            other.action != binding.action
                && other.key == binding.key
                && binding_modifiers_match(other.modifiers, current)
        })
}

pub(crate) fn row_binding_keyboard_label(action: usize) -> Option<String> {
    let binding = row_bindings_snapshot()
        .into_iter()
        .find(|binding| binding.action == action)?;
    if binding.key == 0 {
        return Some(crate::lang::tr("Off").to_string());
    }
    let mut label = String::new();
    for (mask, name) in [(MOD_CTRL, "Ctrl"), (MOD_ALT, "Alt"), (MOD_SHIFT, "Shift")] {
        if binding.modifiers & mask != 0 {
            if !label.is_empty() {
                label.push('+');
            }
            label.push_str(name);
        }
    }
    if !label.is_empty() {
        label.push('+');
    }
    label.push_str(&key_label(binding.key));
    Some(label)
}

fn binding_context_matches(when: u8, in_vehicle: bool) -> bool {
    when == 0 || when == 1 && !in_vehicle || when == 2 && in_vehicle
}

fn action_key_edges(
    candidates: [(usize, bool, &AtomicBool); 4],
    menu_open: bool,
    capturing: bool,
) -> Option<usize> {
    let mut triggered = None;
    for (action, down, held) in candidates {
        if key_pressed_edge(down, held) && !menu_open && !capturing && triggered.is_none() {
            triggered = Some(action);
        }
    }
    triggered
}

fn key_pressed_edge(down: bool, held: &AtomicBool) -> bool {
    let was_down = held.swap(down, Ordering::Relaxed);
    down && !was_down
}

fn pad_action_atomic(action: usize) -> Option<&'static AtomicU32> {
    match action {
        WAYPOINT_ACTION => Some(&WAYPOINT_PAD),
        UNDO_TELEPORT_ACTION => Some(&UNDO_TELEPORT_PAD),
        AUTODRIVE_WAYPOINT_ACTION => Some(&AUTODRIVE_WAYPOINT_PAD),
        crate::menu::VEHICLE_JUMP_ACTION => Some(&VEHICLE_JUMP_PAD),
        _ => None,
    }
}

pub(crate) fn action_pad_label(action: usize) -> String {
    let mask = pad_action_atomic(action).map_or(0, |value| value.load(Ordering::Relaxed));
    if mask == 0 {
        crate::lang::tr("Off").to_string()
    } else {
        PAD_CHOICES
            .iter()
            .position(|choice| choice.0 == mask)
            .map_or_else(|| crate::lang::tr("Off").to_string(), pad_label)
    }
}

pub(crate) fn action_pad_choice(action: usize) -> usize {
    let mask = pad_action_atomic(action).map_or(0, |value| value.load(Ordering::Relaxed));
    PAD_CHOICES
        .iter()
        .position(|choice| choice.0 == mask)
        .unwrap_or(0)
}

fn pad_assignment_error(
    _action: usize,
    mask: u32,
    assigned: [u32; 4],
    first_person: u32,
    prone: u32,
) -> Option<&'static str> {
    if !PAD_CHOICES.iter().any(|choice| choice.0 == mask) {
        return Some("This controller combo is unsupported");
    }
    if mask != 0 && (mask == first_person || mask == prone || mask == (PAD_RB | PAD_DPAD_LEFT)) {
        return Some("This controller combo is already in use");
    }
    if mask != 0
        && assigned
            .into_iter()
            .any(|assigned_mask| assigned_mask == mask)
    {
        return Some("This controller combo is already in use");
    }
    None
}

fn row_pad_supported(action: usize, mask: u32) -> bool {
    if !PAD_CHOICES.iter().any(|choice| choice.0 == mask) {
        return false;
    }
    let assigned = [
        WAYPOINT_PAD.load(Ordering::Relaxed),
        UNDO_TELEPORT_PAD.load(Ordering::Relaxed),
        AUTODRIVE_WAYPOINT_PAD.load(Ordering::Relaxed),
        VEHICLE_JUMP_PAD.load(Ordering::Relaxed),
    ];
    let prone = crate::prone::PADS[crate::prone::pad_choice()].0;
    pad_assignment_error(
        action,
        mask,
        assigned,
        PAD_FP.load(Ordering::Relaxed),
        prone,
    )
    .is_none()
}

pub(crate) fn assign_action_pad(action: usize, mask: u32) -> Result<(), &'static str> {
    let Some(slot) = pad_action_atomic(action) else {
        return Err("unsupported hotkey action");
    };
    let assigned = [
        WAYPOINT_PAD.load(Ordering::Relaxed),
        UNDO_TELEPORT_PAD.load(Ordering::Relaxed),
        AUTODRIVE_WAYPOINT_PAD.load(Ordering::Relaxed),
        VEHICLE_JUMP_PAD.load(Ordering::Relaxed),
    ];
    let prone = crate::prone::PADS[crate::prone::pad_choice()].0;
    if let Some(error) = pad_assignment_error(
        action,
        mask,
        assigned,
        PAD_FP.load(Ordering::Relaxed),
        prone,
    ) {
        return Err(error);
    }
    slot.store(mask, Ordering::Relaxed);
    Ok(())
}

pub(crate) fn step_action_pad(action: usize, forward: bool) -> String {
    let current = action_pad_choice(action);
    let n = PAD_CHOICES.len();
    let assigned = [
        WAYPOINT_PAD.load(Ordering::Relaxed),
        UNDO_TELEPORT_PAD.load(Ordering::Relaxed),
        AUTODRIVE_WAYPOINT_PAD.load(Ordering::Relaxed),
        VEHICLE_JUMP_PAD.load(Ordering::Relaxed),
    ];
    let prone = crate::prone::PADS[crate::prone::pad_choice()].0;
    for offset in 1..n {
        let index = if forward {
            (current + offset) % n
        } else {
            (current + n - (offset % n)) % n
        };
        let mask = PAD_CHOICES[index].0;
        if pad_assignment_error(
            action,
            mask,
            assigned,
            PAD_FP.load(Ordering::Relaxed),
            prone,
        )
        .is_none()
            && assign_action_pad(action, mask).is_ok()
        {
            crate::settings::save();
            return format!(
                "{}: {}",
                crate::lang::tr("Controller combo"),
                pad_label(index)
            );
        }
    }
    crate::lang::tr("No free controller combo").to_string()
}

pub(crate) fn poll_action_pad(menu_open: bool, in_vehicle: bool) -> Option<usize> {
    let pad_available = !crate::padmenu::active();
    let down = |mask: &AtomicU32| {
        let combo = mask.load(Ordering::Relaxed);
        pad_available && combo != 0 && pad_held(combo)
    };
    let fixed = action_pad_edges(
        [
            (WAYPOINT_ACTION, down(&WAYPOINT_PAD), &WAYPOINT_PAD_HELD),
            (
                UNDO_TELEPORT_ACTION,
                down(&UNDO_TELEPORT_PAD),
                &UNDO_TELEPORT_PAD_HELD,
            ),
            (
                AUTODRIVE_WAYPOINT_ACTION,
                down(&AUTODRIVE_WAYPOINT_PAD),
                &AUTODRIVE_WAYPOINT_PAD_HELD,
            ),
            (
                crate::menu::VEHICLE_JUMP_ACTION,
                down(&VEHICLE_JUMP_PAD),
                &VEHICLE_JUMP_PAD_HELD,
            ),
        ],
        menu_open,
        crate::game_focused(),
    );
    let focused = crate::game_focused();
    let bindings = row_bindings_snapshot();
    let mut held = row_pad_held().lock().unwrap();
    let mut row_action = None;
    for binding in bindings {
        let down = pad_available && binding.pad != 0 && pad_held(binding.pad);
        let was_down = held.insert(binding.action, down).unwrap_or(false);
        if !menu_open
            && focused
            && binding_context_matches(binding.when, in_vehicle)
            && !was_down
            && down
            && row_action.is_none()
        {
            row_action = Some(binding.action);
        }
    }
    fixed.or(row_action)
}

fn action_pad_edges(
    candidates: [(usize, bool, &AtomicBool); 4],
    menu_open: bool,
    focused: bool,
) -> Option<usize> {
    let mut triggered = None;
    for (action, down, held) in candidates {
        if key_pressed_edge(down, held) && !menu_open && focused && triggered.is_none() {
            triggered = Some(action);
        }
    }
    triggered
}
pub static KEY_FP: AtomicU16 = AtomicU16::new(0x74);
pub static PAD_FP: AtomicU32 = AtomicU32::new(PAD_DPAD_DOWN);

pub const PAD_CHOICES: [(u32, &str, &str); 7] = [
    (0, "Off", ""),
    (PAD_DPAD_DOWN, "D-pad down", ""),
    (PAD_LB | PAD_DPAD_DOWN, "LB", "D-pad down"),
    (PAD_RB | PAD_DPAD_DOWN, "RB", "D-pad down"),
    (PAD_L3 | PAD_DPAD_DOWN, "L3", "D-pad down"),
    (PAD_R3 | PAD_DPAD_DOWN, "R3", "D-pad down"),
    (PAD_LB | PAD_RB, "LB", "RB"),
];

pub fn pad_choice() -> usize {
    let m = PAD_FP.load(Ordering::Relaxed);
    PAD_CHOICES.iter().position(|c| c.0 == m).unwrap_or(0)
}

pub fn step_pad(fwd: bool) -> String {
    let n = PAD_CHOICES.len();
    let k = (pad_choice() + if fwd { 1 } else { n - 1 }) % n;
    PAD_FP.store(PAD_CHOICES[k].0, Ordering::Relaxed);
    pad_label(k)
}

pub fn pad_label(k: usize) -> String {
    let (_, a, b) = PAD_CHOICES[k];
    if b.is_empty() {
        crate::lang::tr(a).to_string()
    } else {
        format!("{a} + {}", crate::lang::tr(b))
    }
}

pub const PAD_DPAD_UP: u32 = 0x0001;
pub const PAD_DPAD_DOWN: u32 = 0x0002;
pub const PAD_DPAD_LEFT: u32 = 0x0004;
pub const PAD_DPAD_RIGHT: u32 = 0x0008;
pub const PAD_START: u32 = 0x0010;
pub const PAD_BACK: u32 = 0x0020;
pub const PAD_L3: u32 = 0x0040;
pub const PAD_R3: u32 = 0x0080;
pub const PAD_LB: u32 = 0x0100;
pub const PAD_RB: u32 = 0x0200;
pub const PAD_A: u32 = 0x1000;
pub const PAD_B: u32 = 0x2000;
pub const PAD_X: u32 = 0x4000;
pub const PAD_Y: u32 = 0x8000;
pub const PAD_LT: u32 = 0x1_0000;
pub const PAD_RT: u32 = 0x2_0000;
/// The DualSense's own two: no console pad and no XInput pad has them (`dualsense.rs` reads them).
pub const PAD_PS: u32 = 0x10_0000;
pub const PAD_MUTE: u32 = 0x20_0000;

const TRIGGER_ON: u8 = 60;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Gamepad {
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    thumb_lx: i16,
    thumb_ly: i16,
    thumb_rx: i16,
    thumb_ry: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct State {
    packet: u32,
    gamepad: Gamepad,
}

type GetState = unsafe extern "system" fn(u32, *mut State) -> u32;

fn xinput() -> Option<GetState> {
    static FOUND: OnceLock<Option<GetState>> = OnceLock::new();
    *FOUND.get_or_init(|| {
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        for dll in ["xinput1_4.dll", "xinput1_3.dll", "xinput9_1_0.dll"] {
            let name: Vec<u16> = dll.encode_utf16().chain(std::iter::once(0)).collect();
            let lib = unsafe { LoadLibraryW(name.as_ptr()) };
            if lib.is_null() {
                continue;
            }
            let proc = unsafe { GetProcAddress(lib, c"XInputGetState".as_ptr() as *const u8) };
            if let Some(p) = proc {
                return Some(unsafe { std::mem::transmute::<_, GetState>(p) });
            }
        }
        None
    })
}

fn pad_held(mask: u32) -> bool {
    mask != 0 && pad_buttons() & mask == mask
}

pub fn pad_buttons() -> u32 {
    xinput_buttons() | crate::pad::buttons()
}

pub fn xinput_buttons() -> u32 {
    let Some(get) = xinput() else { return 0 };
    let mut all = 0;
    for slot in 0..4 {
        let mut st = State::default();
        if unsafe { get(slot, &mut st) } != 0 {
            continue;
        }
        let mut down = u32::from(st.gamepad.buttons);
        if st.gamepad.left_trigger > TRIGGER_ON {
            down |= PAD_LT;
        }
        if st.gamepad.right_trigger > TRIGGER_ON {
            down |= PAD_RT;
        }
        all |= down;
    }
    all
}

pub fn down() -> bool {
    let key = KEY_FP.load(Ordering::Relaxed);
    if key != 0 && !crate::menu::is_open() && crate::pressed(key) {
        return true;
    }
    let mask = PAD_FP.load(Ordering::Relaxed);
    !crate::padmenu::active() && pad_held(mask)
}

#[cfg(test)]
mod tests {
    use super::WAYPOINT_ACTION;
    use std::sync::atomic::AtomicBool;
    static ROW_BINDING_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Share stays the game's own camera distance switch, so it is never offered for first person.
    #[test]
    fn pad_choices_are_distinct_and_leave_share_to_the_game() {
        use super::*;
        let masks: Vec<u32> = PAD_CHOICES.iter().map(|c| c.0).collect();
        assert!(
            masks
                .iter()
                .enumerate()
                .all(|(i, m)| !masks[..i].contains(m))
        );
        assert!(masks.iter().all(|m| m & PAD_BACK == 0));
    }

    #[test]
    fn controller_hotkey_choices_reject_reserved_and_duplicate_combos() {
        let down = super::PAD_DPAD_DOWN;
        assert!(super::pad_assignment_error(super::WAYPOINT_ACTION, 0, [0; 4], down, 0).is_none());
        assert_eq!(
            super::pad_assignment_error(super::WAYPOINT_ACTION, down, [0; 4], down, 0),
            Some("This controller combo is already in use")
        );
        assert_eq!(
            super::pad_assignment_error(
                super::WAYPOINT_ACTION,
                super::PAD_LB | super::PAD_RB,
                [0; 4],
                down,
                super::PAD_LB | super::PAD_RB
            ),
            Some("This controller combo is already in use")
        );
        assert_eq!(
            super::pad_assignment_error(
                super::WAYPOINT_ACTION,
                super::PAD_LB | super::PAD_DPAD_DOWN,
                [super::PAD_LB | super::PAD_DPAD_DOWN, 0, 0, 0],
                down,
                0
            ),
            Some("This controller combo is already in use")
        );
        let vehicle_jump_combo = super::PAD_R3 | super::PAD_DPAD_DOWN;
        assert_eq!(
            super::pad_assignment_error(
                crate::menu::VEHICLE_JUMP_ACTION,
                vehicle_jump_combo,
                [0, 0, 0, vehicle_jump_combo],
                down,
                0,
            ),
            Some("This controller combo is already in use")
        );
        assert!(
            super::pad_assignment_error(super::WAYPOINT_ACTION, u32::MAX, [0; 4], down, 0)
                .is_some()
        );
    }

    #[test]
    fn controller_hotkeys_round_trip_through_settings() {
        use super::*;
        let first_person = PAD_FP.swap(PAD_DPAD_DOWN, Ordering::Relaxed);
        reset_action_keys();
        load_action_settings(
            Some("42"),
            Some("31"),
            Some("70"),
            Some("102"),
            Some("202"),
            Some("42"),
            Some("82"),
        );

        assert_eq!(action_key(WAYPOINT_ACTION), Some(0x42));
        assert_eq!(action_key(UNDO_TELEPORT_ACTION), Some(0x31));
        assert_eq!(action_key(AUTODRIVE_WAYPOINT_ACTION), Some(0x70));
        assert_eq!(action_pad_label(WAYPOINT_ACTION), "LB + D-pad down");
        assert_eq!(action_pad_label(UNDO_TELEPORT_ACTION), "RB + D-pad down");
        assert_eq!(
            action_pad_label(AUTODRIVE_WAYPOINT_ACTION),
            "L3 + D-pad down"
        );
        assert_eq!(
            action_pad_label(crate::menu::VEHICLE_JUMP_ACTION),
            "R3 + D-pad down"
        );
        let saved = action_settings();
        assert!(saved.contains("hotkey_pad_waypoint=102\n"));
        assert!(saved.contains("hotkey_pad_undo_teleport=202\n"));
        assert!(saved.contains("hotkey_pad_autodrive_waypoint=42\n"));
        assert!(saved.contains("hotkey_pad_vehicle_jump=82\n"));

        reset_action_keys();
        load_action_settings(
            Some("42"),
            Some("31"),
            Some("70"),
            Some("102"),
            Some("202"),
            Some("42"),
            Some("82"),
        );
        assert_eq!(action_settings(), saved);
        reset_action_keys();
        PAD_FP.store(first_person, Ordering::Relaxed);
    }
    #[test]
    fn action_hotkeys_accept_letters_except_wasd_digits_punctuation_and_function_keys() {
        for key in [0x42, 0x43, 0x5a, 0x30, 0x39, 0xba, 0xbd, 0xde, 0x70, 0x7b] {
            assert!(super::capture_key_supported(key), "VK 0x{key:02X}");
        }
        for key in [0x41, 0x44, 0x53, 0x57] {
            assert!(!super::capture_key_supported(key), "WASD VK 0x{key:02X}");
        }
        for key in [0x08, 0x0d, 0x1b, 0x10, 0x11, 0x12, 0x20, 0x25] {
            assert!(
                !super::capture_key_supported(key),
                "reserved VK 0x{key:02X}"
            );
        }
    }

    #[test]
    fn action_hotkey_key_names_cover_assignable_key_families() {
        assert_eq!(super::key_label(0x42), "B");
        assert_eq!(super::key_label(0x35), "5");
        assert_eq!(super::key_label(0x70), "F1");
        assert_eq!(super::key_label(0xba), ";");
        assert_eq!(super::key_label(0xde), "'");
    }

    #[test]
    fn action_hotkeys_trigger_only_on_a_down_edge() {
        let held = AtomicBool::new(false);
        assert!(super::key_pressed_edge(true, &held));
        assert!(!super::key_pressed_edge(true, &held));
        assert!(!super::key_pressed_edge(false, &held));
        assert!(super::key_pressed_edge(true, &held));
    }

    #[test]
    fn keyboard_hotkeys_update_all_edges_before_dispatching_one_action() {
        let held = [
            AtomicBool::new(false),
            AtomicBool::new(false),
            AtomicBool::new(false),
            AtomicBool::new(false),
        ];
        let edges = || {
            [
                (super::WAYPOINT_ACTION, true, &held[0]),
                (super::UNDO_TELEPORT_ACTION, true, &held[1]),
                (super::AUTODRIVE_WAYPOINT_ACTION, false, &held[2]),
                (crate::menu::VEHICLE_JUMP_ACTION, false, &held[3]),
            ]
        };

        assert_eq!(
            super::action_key_edges(edges(), false, false),
            Some(super::WAYPOINT_ACTION)
        );
        assert_eq!(super::action_key_edges(edges(), false, false), None);
    }

    #[test]
    fn keyboard_hotkeys_held_while_menu_open_do_not_fire_after_close() {
        let held = [
            AtomicBool::new(false),
            AtomicBool::new(false),
            AtomicBool::new(false),
            AtomicBool::new(false),
        ];
        let pressed = [
            (super::WAYPOINT_ACTION, false, &held[0]),
            (super::UNDO_TELEPORT_ACTION, false, &held[1]),
            (super::AUTODRIVE_WAYPOINT_ACTION, false, &held[2]),
            (crate::menu::VEHICLE_JUMP_ACTION, true, &held[3]),
        ];
        assert_eq!(super::action_key_edges(pressed, true, false), None);
        assert_eq!(super::action_key_edges(pressed, false, false), None);
    }

    #[test]
    fn row_bindings_load_persist_and_reject_duplicate_keys() {
        let _lock = ROW_BINDING_TEST_LOCK.lock().unwrap();
        super::clear_row_bindings();
        super::load_row_bindings(["2b,4a,2".to_string(), "29,4a,2".to_string()].into_iter());
        let bindings = super::row_bindings_snapshot();
        assert_eq!(
            bindings,
            vec![super::RowBinding {
                action: 43,
                key: 0x4a,
                modifiers: 0,
                pad: 0,
                when: 2,
                keep_from_game: true,
            }]
        );
        assert_eq!(super::action_key(43), Some(0x4a));
        assert!(super::row_binding_settings().contains("row_keybind.0=2b,4a,0,0,2,1"));
        assert!(super::row_bindings_need_vehicle_context());
        assert_eq!(super::cycle_row_binding_context(43), Some(0));
        assert!(!super::row_bindings_need_vehicle_context());
        super::clear_row_bindings();
        super::load_row_bindings(["2b,4a".to_string()].into_iter());
        assert_eq!(super::row_bindings_snapshot()[0].when, 0);
        super::clear_row_bindings();
    }

    #[test]
    fn row_binding_controller_combo_cycles_and_round_trips() {
        let _lock = ROW_BINDING_TEST_LOCK.lock().unwrap();
        super::clear_row_bindings();
        super::load_row_bindings(["2b,4a,0,0,0".to_string()].into_iter());
        assert!(super::cycle_row_binding_pad(43, true).is_some());
        let pad = super::row_bindings_snapshot()[0].pad;
        assert!(
            super::PAD_CHOICES
                .iter()
                .any(|choice| choice.0 == pad && pad != 0)
        );
        let saved = super::row_binding_settings();
        assert!(saved.contains(&format!("row_keybind.0=2b,4a,0,{pad:x},0,1")));
        super::clear_row_bindings();
        super::load_row_bindings([format!("2b,4a,0,{pad:x},0")].into_iter());
        assert_eq!(super::row_bindings_snapshot()[0].pad, pad);
        assert!(super::clear_capture_key(43));
        let binding = super::row_bindings_snapshot()[0];
        assert_eq!(binding.key, 0);
        assert_eq!(binding.modifiers, 0);
        assert_eq!(binding.pad, pad);
        super::clear_row_bindings();
    }

    #[test]
    fn row_bindings_capture_persist_and_match_keyboard_modifiers() {
        let _lock = ROW_BINDING_TEST_LOCK.lock().unwrap();
        super::clear_row_bindings();
        super::load_row_bindings(["2b,4a,2".to_string()].into_iter());
        assert_eq!(super::row_bindings_snapshot()[0].modifiers, 0);
        super::load_row_bindings(["2b,4a,0,0".to_string()].into_iter());
        assert_eq!(super::row_bindings_snapshot()[0].pad, 0);
        super::load_row_bindings(["2b,4a,0,1".to_string()].into_iter());
        assert_eq!(super::row_bindings_snapshot()[0].when, 1);

        super::load_row_bindings(["2b,4a,0,0,0".to_string()].into_iter());
        assert!(super::assign_action_key_with_modifiers(43, 0x4a, 0b101).is_ok());
        assert_eq!(super::row_bindings_snapshot()[0].modifiers, 0b101);
        assert!(super::row_binding_settings().contains("row_keybind.0=2b,4a,5,0,0,1"));
        assert!(super::row_binding_keyboard_label(43).as_deref() == Some("Ctrl+Shift+J"));
        assert!(super::binding_modifiers_match(0b101, 0b101));
        assert!(!super::binding_modifiers_match(0b101, 0b001));

        assert!(super::assign_action_key_with_modifiers(41, 0x4a, 0b001).is_ok());
        assert_eq!(super::row_bindings_snapshot().len(), 2);
        assert!(super::assign_action_key_with_modifiers(42, 0x4a, 0b101).is_err());
        super::clear_row_bindings();
    }

    #[test]
    fn plain_row_binding_falls_back_while_modifiers_are_held_unless_that_combo_is_bound() {
        let plain = super::RowBinding {
            action: 43,
            key: 0x45,
            modifiers: 0,
            pad: 0,
            when: 0,
            keep_from_game: true,
        };
        assert!(super::row_binding_modifiers_match(&plain, 0b001, &[plain]));
        assert!(super::row_binding_modifiers_match(&plain, 0b100, &[plain]));

        let modified = super::RowBinding {
            action: 44,
            key: 0x45,
            modifiers: 0b001,
            pad: 0,
            when: 0,
            keep_from_game: false,
        };
        assert!(!super::row_binding_modifiers_match(
            &plain,
            0b001,
            &[plain, modified]
        ));
        assert!(super::row_binding_modifiers_match(
            &modified,
            0b001,
            &[plain, modified]
        ));
        assert!(super::row_binding_modifiers_match(
            &plain,
            0b010,
            &[plain, modified]
        ));
    }

    #[test]
    fn row_binding_contexts_match_only_the_configured_player_state() {
        let _lock = ROW_BINDING_TEST_LOCK.lock().unwrap();
        assert!(super::binding_context_matches(0, false));
        assert!(super::binding_context_matches(0, true));
        assert!(super::binding_context_matches(1, false));
        assert!(!super::binding_context_matches(1, true));
        assert!(!super::binding_context_matches(2, false));
        assert!(super::binding_context_matches(2, true));
    }

    #[test]
    fn keep_from_game_defaults_to_allowed_and_suppresses_only_matching_binding_context() {
        let _lock = ROW_BINDING_TEST_LOCK.lock().unwrap();
        super::clear_row_bindings();
        super::load_row_bindings(["2b,4a,0,0,1".to_string()].into_iter());
        let default = super::row_bindings_snapshot()[0];
        assert!(
            default.keep_from_game,
            "legacy settings default to pass-through"
        );
        assert!(!super::should_suppress_row_key(0x4a, 0, false, &[default]));

        assert_eq!(super::toggle_row_binding_keep_from_game(43), Some(false));
        let blocked = super::row_bindings_snapshot()[0];
        assert!(super::should_suppress_row_key(0x4a, 0, false, &[blocked]));
        assert!(!super::should_suppress_row_key(0x4a, 0, true, &[blocked]));
        assert!(!super::should_suppress_row_key(0x4b, 0, false, &[blocked]));

        let saved = super::row_binding_settings();
        assert!(saved.contains("row_keybind.0=2b,4a,0,0,1,0"));
        super::clear_row_bindings();
        super::load_row_bindings(["2b,4a,0,0,1,0".to_string()].into_iter());
        assert!(!super::row_bindings_snapshot()[0].keep_from_game);
        assert_eq!(super::toggle_row_binding_keep_from_game(43), Some(true));
        super::clear_row_bindings();
    }

    #[test]
    fn keep_from_game_obeys_bound_modifier_combo_and_plain_key_fallback() {
        let plain = super::RowBinding {
            action: 43,
            key: 0x45,
            modifiers: 0,
            pad: 0,
            when: 0,
            keep_from_game: true,
        };
        let modified = super::RowBinding {
            action: 44,
            key: 0x45,
            modifiers: 0b001,
            pad: 0,
            when: 0,
            keep_from_game: false,
        };
        assert!(!super::should_suppress_row_key(
            0x45,
            0,
            false,
            &[plain, modified]
        ));
        assert!(super::should_suppress_row_key(
            0x45,
            0b001,
            false,
            &[plain, modified]
        ));
        assert!(!super::should_suppress_row_key(
            0x45,
            0b010,
            false,
            &[plain, modified]
        ));
    }

    #[test]
    fn row_pad_capture_requires_two_ordered_buttons_and_b_alone_cancels() {
        assert_eq!(
            super::row_pad_capture_step(0, super::PAD_LB, 0),
            (
                super::PAD_LB,
                Some(super::RowPadCaptureEvent::WaitingForSecond(super::PAD_LB))
            )
        );
        assert_eq!(
            super::row_pad_capture_step(super::PAD_LB, super::PAD_LB | super::PAD_B, super::PAD_LB),
            (
                super::PAD_LB,
                Some(super::RowPadCaptureEvent::Captured(
                    super::PAD_LB | super::PAD_B
                ))
            )
        );
        assert_eq!(
            super::row_pad_capture_step(super::PAD_B, super::PAD_B | super::PAD_A, super::PAD_B),
            (
                super::PAD_B,
                Some(super::RowPadCaptureEvent::Captured(
                    super::PAD_B | super::PAD_A
                ))
            )
        );
        assert_eq!(
            super::row_pad_capture_step(0, super::PAD_B, 0),
            (
                super::PAD_B,
                Some(super::RowPadCaptureEvent::WaitingForSecond(super::PAD_B))
            )
        );
        assert_eq!(
            super::row_pad_capture_step(super::PAD_B, 0, super::PAD_B),
            (0, Some(super::RowPadCaptureEvent::Cancelled))
        );
        assert_eq!(
            super::row_pad_capture_step(0, super::PAD_A | super::PAD_X, 0),
            (0, None),
            "simultaneous input is ambiguous and must be ignored"
        );
        assert_eq!(
            super::row_pad_capture_step(super::PAD_LB, 0, super::PAD_LB),
            (0, None),
            "releasing the first button resets capture"
        );
    }

    #[test]
    fn arbitrary_row_pad_pairs_load_and_reject_reserved_or_duplicate_masks() {
        let _lock = ROW_BINDING_TEST_LOCK.lock().unwrap();
        super::clear_row_bindings();
        super::load_row_bindings(["2b,0,0,c000,0,1".to_string()].into_iter());
        assert_eq!(
            super::row_bindings_snapshot()[0].pad,
            super::PAD_X | super::PAD_Y
        );
        assert!(super::pad_combo_label(super::PAD_LB | super::PAD_DPAD_LEFT).contains("LB"));
        super::load_row_bindings(
            [
                "2b,0,0,c000,0,1".to_string(),
                "29,0,0,c000,0,1".to_string(),
                "27,0,0,204,0,1".to_string(),
            ]
            .into_iter(),
        );
        assert_eq!(super::row_bindings_snapshot().len(), 1);
        super::clear_row_bindings();
    }

    #[test]
    fn suppressed_key_release_is_also_consumed_after_binding_context_changes() {
        let mut blocked = std::collections::HashSet::new();
        assert!(super::key_event_should_suppress(
            0x45,
            true,
            true,
            &mut blocked
        ));
        assert!(super::key_event_should_suppress(
            0x45,
            false,
            false,
            &mut blocked
        ));
        assert!(blocked.is_empty());
        assert!(!super::key_event_should_suppress(
            0x46,
            false,
            false,
            &mut blocked
        ));
    }

    #[test]
    fn row_binding_limit_loads_sixty_four_entries_and_ignores_the_next() {
        let _lock = ROW_BINDING_TEST_LOCK.lock().unwrap();
        super::clear_row_bindings();
        let actions: Vec<_> = (0..crate::menu::SUB)
            .filter(|action| crate::menu::row_binding_supported(*action))
            .take(65)
            .collect();
        assert_eq!(actions.len(), 65);
        let keys = [0x42u16, 0x43, 0x45, 0x47, 0x48, 0x49, 0x4a, 0x4b];
        let settings = actions
            .iter()
            .enumerate()
            .map(|(index, action)| format!("{action:x},{:x},{:x},0,0", keys[index / 8], index % 8));
        super::load_row_bindings(settings);
        assert_eq!(super::row_bindings_snapshot().len(), 64);
        assert_eq!(
            super::row_bindings_snapshot()
                .last()
                .map(|binding| binding.action),
            actions.get(63).copied()
        );
        super::clear_row_bindings();
    }

    #[test]
    fn controller_hotkeys_update_all_edges_before_dispatching_one_action() {
        let held = [
            AtomicBool::new(false),
            AtomicBool::new(false),
            AtomicBool::new(false),
            AtomicBool::new(false),
        ];
        let edges = || {
            [
                (super::WAYPOINT_ACTION, true, &held[0]),
                (super::UNDO_TELEPORT_ACTION, true, &held[1]),
                (super::AUTODRIVE_WAYPOINT_ACTION, false, &held[2]),
                (crate::menu::VEHICLE_JUMP_ACTION, false, &held[3]),
            ]
        };

        assert_eq!(
            super::action_pad_edges(edges(), false, true),
            Some(super::WAYPOINT_ACTION)
        );
        assert_eq!(super::action_pad_edges(edges(), false, true), None);

        let released = [
            (super::WAYPOINT_ACTION, false, &held[0]),
            (super::UNDO_TELEPORT_ACTION, false, &held[1]),
            (super::AUTODRIVE_WAYPOINT_ACTION, false, &held[2]),
            (crate::menu::VEHICLE_JUMP_ACTION, false, &held[3]),
        ];
        assert_eq!(super::action_pad_edges(released, false, true), None);

        let second_press = [
            (super::WAYPOINT_ACTION, false, &held[0]),
            (super::UNDO_TELEPORT_ACTION, true, &held[1]),
            (super::AUTODRIVE_WAYPOINT_ACTION, false, &held[2]),
            (crate::menu::VEHICLE_JUMP_ACTION, false, &held[3]),
        ];
        assert_eq!(
            super::action_pad_edges(second_press, false, true),
            Some(super::UNDO_TELEPORT_ACTION)
        );
    }

    #[test]
    fn controller_hotkeys_held_while_menu_open_do_not_fire_after_close() {
        let held = [
            AtomicBool::new(false),
            AtomicBool::new(false),
            AtomicBool::new(false),
            AtomicBool::new(false),
        ];
        let pressed = [
            (super::WAYPOINT_ACTION, true, &held[0]),
            (super::UNDO_TELEPORT_ACTION, false, &held[1]),
            (super::AUTODRIVE_WAYPOINT_ACTION, false, &held[2]),
            (crate::menu::VEHICLE_JUMP_ACTION, false, &held[3]),
        ];
        assert_eq!(super::action_pad_edges(pressed, true, true), None);
        assert_eq!(super::action_pad_edges(pressed, false, true), None);
    }

    #[test]
    fn action_hotkeys_reject_reserved_and_duplicate_keys_but_allow_unset() {
        assert_eq!(
            super::assignment_error(WAYPOINT_ACTION, 0, false, [0x42, 0, 0, 0]),
            None
        );
        assert_eq!(
            super::assignment_error(WAYPOINT_ACTION, 0x42, true, [0, 0, 0, 0]),
            Some("This key is already in use")
        );
        assert_eq!(
            super::assignment_error(WAYPOINT_ACTION, 0x42, false, [0, 0x42, 0, 0]),
            Some("This key is already in use")
        );
        assert_eq!(
            super::assignment_error(
                crate::menu::VEHICLE_JUMP_ACTION,
                0x42,
                false,
                [0x42, 0, 0, 0],
            ),
            Some("This key is already in use")
        );
        assert_eq!(
            super::assignment_error(WAYPOINT_ACTION, 0x41, false, [0, 0, 0, 0]),
            Some("This key cannot be bound")
        );
    }
}
