// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use std::time::{Duration, Instant};

const STALE_AFTER: Duration = Duration::from_secs(8);
const WARN_AFTER: Duration = Duration::from_secs(3);
const NAV_KEYS: &[u16] = &[
    0x26, 0x68, // Up / Num 8
    0x28, 0x62, // Down / Num 2
    0x25, 0x64, // Left / Num 4
    0x27, 0x66, // Right / Num 6
    0x0d, 0x65, // Enter / Num 5
    0x08, 0x60, // Backspace / Num 0
    0xbd, // -
];

#[derive(Clone, Copy, Default)]
struct KeyState {
    down_at: Option<Instant>,
    stale_at: Option<Instant>,
    warned: bool,
}

struct State {
    keys: [KeyState; 256],
    menu_open: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            keys: [KeyState {
                down_at: None,
                stale_at: None,
                warned: false,
            }; 256],
            menu_open: false,
        }
    }
}

impl State {
    fn event(&mut self, vk: u16, down: bool, now: Instant) {
        let Some(key) = self.keys.get_mut(usize::from(vk)) else {
            return;
        };
        if down {
            key.down_at.get_or_insert(now);
        } else {
            *key = KeyState::default();
        }
    }

    fn is_stale(&self, vk: u16) -> bool {
        self.keys
            .get(usize::from(vk))
            .is_some_and(|key| key.stale_at.is_some())
    }

    fn tick(
        &mut self,
        menu_open: bool,
        mut is_pressed: impl FnMut(u16) -> bool,
        now: Instant,
    ) -> Option<String> {
        if menu_open && !self.menu_open {
            for &vk in NAV_KEYS {
                if self.keys[usize::from(vk)].down_at.is_some() || is_pressed(vk) {
                    let key = &mut self.keys[usize::from(vk)];
                    key.down_at.get_or_insert(now);
                    key.stale_at = Some(now);
                }
            }
        }
        self.menu_open = menu_open;

        for &vk in NAV_KEYS {
            let key = &mut self.keys[usize::from(vk)];
            if menu_open
                && key.stale_at.is_none()
                && key
                    .down_at
                    .is_some_and(|at| now.duration_since(at) >= STALE_AFTER)
            {
                key.stale_at = Some(now);
            }
            if key.stale_at.is_some() && !is_pressed(vk) {
                *key = KeyState::default();
                continue;
            }
            if key
                .stale_at
                .is_some_and(|at| now.duration_since(at) >= WARN_AFTER)
                && !key.warned
            {
                key.warned = true;
                return Some(key_name(vk));
            }
        }
        None
    }
}

static STATE: std::sync::Mutex<State> = std::sync::Mutex::new(State {
    keys: [KeyState {
        down_at: None,
        stale_at: None,
        warned: false,
    }; 256],
    menu_open: false,
});

pub(crate) fn event(vk: u16, down: bool) {
    STATE.lock().unwrap().event(vk, down, Instant::now());
}

pub(crate) fn is_stale(vk: u16) -> bool {
    STATE.lock().unwrap().is_stale(vk)
}

pub(crate) fn tick(menu_open: bool) -> Option<String> {
    STATE
        .lock()
        .unwrap()
        .tick(menu_open, crate::pressed, Instant::now())
}

fn key_name(vk: u16) -> String {
    match vk {
        0x26 => "Up".into(),
        0x28 => "Down".into(),
        0x25 => "Left".into(),
        0x27 => "Right".into(),
        0x0d => "Enter".into(),
        0x08 => "Backspace".into(),
        0xbd => "-".into(),
        0x60..=0x68 => format!("Num {}", vk - 0x60),
        _ => format!("0x{vk:02X}"),
    }
}

const NAV_PAD: &[(u32, &str)] = &[
    (crate::hotkey::PAD_DPAD_UP, "D-pad Up"),
    (crate::hotkey::PAD_DPAD_DOWN, "D-pad Down"),
    (crate::hotkey::PAD_DPAD_LEFT, "D-pad Left"),
    (crate::hotkey::PAD_DPAD_RIGHT, "D-pad Right"),
    (crate::hotkey::PAD_A, "A"),
    (crate::hotkey::PAD_B, "B"),
];

#[derive(Clone, Copy, Default)]
struct PadKeyState {
    down_at: Option<Instant>,
    stale_at: Option<Instant>,
    warned: bool,
}

struct PadState {
    keys: [PadKeyState; 6],
    menu_open: bool,
}

impl Default for PadState {
    fn default() -> Self {
        Self {
            keys: [PadKeyState {
                down_at: None,
                stale_at: None,
                warned: false,
            }; 6],
            menu_open: false,
        }
    }
}

impl PadState {
    fn tick(&mut self, menu_open: bool, held: u32, now: Instant) -> (u32, Option<String>) {
        if !menu_open {
            self.keys = [PadKeyState {
                down_at: None,
                stale_at: None,
                warned: false,
            }; 6];
            self.menu_open = false;
            return (0, None);
        }
        let opening = !self.menu_open;
        self.menu_open = true;
        let mut stale = 0;
        let mut warning = None;
        for (index, (bit, name)) in NAV_PAD.iter().enumerate() {
            let key = &mut self.keys[index];
            if held & bit == 0 {
                *key = PadKeyState::default();
                continue;
            }
            key.down_at.get_or_insert(now);
            if opening {
                key.stale_at = Some(now);
            } else if key.stale_at.is_none()
                && key
                    .down_at
                    .is_some_and(|at| now.duration_since(at) >= STALE_AFTER)
            {
                key.stale_at = Some(now);
            }
            if let Some(at) = key.stale_at {
                stale |= bit;
                if now.duration_since(at) >= WARN_AFTER && !key.warned {
                    key.warned = true;
                    warning.get_or_insert_with(|| (*name).to_string());
                }
            }
        }
        (stale, warning)
    }
}

static PAD_STATE: std::sync::Mutex<PadState> = std::sync::Mutex::new(PadState {
    keys: [PadKeyState {
        down_at: None,
        stale_at: None,
        warned: false,
    }; 6],
    menu_open: false,
});

pub(crate) fn pad_tick(menu_open: bool, held: u32) -> (u32, Option<String>) {
    PAD_STATE
        .lock()
        .unwrap()
        .tick(menu_open, held, Instant::now())
}
#[cfg(test)]
mod tests {
    use super::{Duration, Instant, PadState, State};

    #[test]
    fn pad_navigation_held_at_open_and_for_eight_seconds_is_ignored() {
        let now = Instant::now();
        let mut pad = PadState::default();
        let up = crate::hotkey::PAD_DPAD_UP;
        let (stale, warning) = pad.tick(true, up, now);
        assert_eq!(stale, up);
        assert!(warning.is_none());
        let (stale, warning) = pad.tick(true, up, now + Duration::from_secs(3));
        assert_eq!(stale, up);
        assert_eq!(warning.as_deref(), Some("D-pad Up"));
        let (stale, _) = pad.tick(true, up, now + Duration::from_secs(4));
        assert_eq!(stale, up);
        assert_eq!(pad.tick(true, 0, now + Duration::from_secs(5)).0, 0);
        let down = crate::hotkey::PAD_DPAD_DOWN;
        assert_eq!(pad.tick(true, down, now + Duration::from_secs(6)).0, 0);
        assert_eq!(pad.tick(true, down, now + Duration::from_secs(15)).0, down);
    }
    #[test]
    fn a_navigation_key_held_at_open_is_ignored_until_released() {
        let now = Instant::now();
        let mut state = State::default();
        state.event(0x26, true, now);
        assert!(state.tick(true, |_| true, now).is_none());
        assert!(state.is_stale(0x26));
        state.event(0x26, false, now + Duration::from_secs(1));
        assert!(!state.is_stale(0x26));
        assert!(
            state
                .tick(true, |_| false, now + Duration::from_secs(1))
                .is_none()
        );
    }

    #[test]
    fn a_key_held_for_eight_seconds_is_quarantined_and_warned_once() {
        let now = Instant::now();
        let mut state = State::default();
        state.tick(true, |_| false, now);
        state.event(0x28, true, now + Duration::from_millis(1));
        assert!(
            state
                .tick(true, |_| true, now + Duration::from_secs(7))
                .is_none()
        );
        assert!(
            state
                .tick(true, |_| true, now + Duration::from_secs(9))
                .is_none()
        );
        assert_eq!(
            state.tick(true, |_| true, now + Duration::from_secs(12)),
            Some("Down".into())
        );
        assert!(state.is_stale(0x28));
        assert!(
            state
                .tick(true, |_| true, now + Duration::from_secs(12))
                .is_none()
        );
        state.event(0x28, false, now + Duration::from_secs(14));
        assert!(!state.is_stale(0x28));
    }
}
