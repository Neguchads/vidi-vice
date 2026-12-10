// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
//! Prone with firing, as a VISE plugin. The lie-down, the two checks and the crouch hold are the lab 10 code.
#![allow(dead_code)]

mod build;
mod dualsense;
mod foreign;
mod garage;
mod hotkey;
mod lang;
mod locate;
mod log;
mod mem;
mod menu;
mod natives;
mod pad;
mod padmenu;
mod prone;
mod prone_lab;
mod prone_probe;
mod scriptthread;
mod settings;
mod toggles;
mod vmhook;

use std::path::{Path, PathBuf};
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleExW};
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

static STOP: AtomicBool = AtomicBool::new(false);
static STARTED: Once = Once::new();

pub(crate) fn guard<R: Default>(what: &'static str, f: impl FnOnce() -> R) -> R {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|e| {
        static SEEN: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
        let mut seen = SEEN.lock().unwrap_or_else(|p| p.into_inner());
        if !seen.contains(&what) {
            seen.push(what);
            let msg = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| (*s).to_string())).unwrap_or_default();
            log!("error: {what} panicked (caught, the game keeps running): {msg}");
        }
        R::default()
    })
}

pub(crate) fn pressed(vk: u16) -> bool {
    game_focused() && unsafe { GetAsyncKeyState(i32::from(vk)) as u16 & 0x8000 != 0 }
}

pub(crate) fn game_focused() -> bool {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
    pid == unsafe { GetCurrentProcessId() }
}

pub(crate) fn nap(d: Duration) -> bool {
    let end = std::time::Instant::now() + d;
    while std::time::Instant::now() < end {
        if STOP.load(Ordering::Relaxed) {
            return false;
        }
        let left = end.saturating_duration_since(std::time::Instant::now());
        std::thread::sleep(left.min(Duration::from_millis(20)));
    }
    !STOP.load(Ordering::Relaxed)
}

fn start_once(dir: PathBuf) {
    STARTED.call_once(|| {
        std::thread::spawn(move || run(dir));
    });
}

fn run(dir: PathBuf) {
    log::init(dir.join("prone-firing.log"));
    log!("prone-firing {} started", env!("CARGO_PKG_VERSION"));
    let ini = dir.join("prone-firing.ini");
    if !ini.exists() {
        match std::fs::write(&ini, settings::DEFAULT_TEXT) {
            Ok(()) => log!("wrote a settings file with the starting values"),
            Err(e) => log!("could not write the settings file ({e}); using the starting values"),
        }
    }
    let cfg = settings::load(&ini);
    log!(
        "settings: enabled={} key={:02x} pad={} ({}) weapons={} straight={} hold_fire={} way_up={}",
        u8::from(cfg.enabled),
        cfg.key,
        cfg.pad,
        prone::pad_label(cfg.pad),
        u8::from(cfg.weapons),
        u8::from(cfg.straight),
        u8::from(cfg.hold_fire),
        cfg.way_up
    );
    if !cfg.enabled {
        log!("turned off in the settings file; nothing will be changed");
        return;
    }
    settings::apply(&cfg);
    if prone::wants_dualsense() {
        dualsense::start(prone::wants_dualsense);
    }
    let game = loop {
        if let Some(g) = locate::find_game() {
            break g;
        }
        if !nap(Duration::from_secs(1)) {
            return;
        }
    };
    log!("game build {} found", game.build.name);
    scriptthread::install(&game);
    prone::describe_sites();
    prone::start();
    while nap(Duration::from_millis(15)) {
        guard("prone hotkey", prone::poll);
        let extra = if prone::wants_dualsense() { dualsense::buttons() } else { 0 };
        let buttons = hotkey::pad_buttons() | extra;
        guard("prone buttons", || prone::pad(buttons));
    }
}

fn module_dir(module: *mut core::ffi::c_void) -> PathBuf {
    let mut buf = [0u16; 1024];
    let n = unsafe { GetModuleFileNameW(module.cast(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    let path = PathBuf::from(String::from_utf16_lossy(&buf[..n]));
    path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf()
}

/// Kept loaded for the life of the process so a hook never points at freed code.
fn pin(module: *mut core::ffi::c_void) {
    let mut out = std::ptr::null_mut();
    unsafe { GetModuleHandleExW(0x1 | 0x4, module.cast(), &mut out) };
}

#[unsafe(no_mangle)]
extern "system" fn DllMain(module: *mut core::ffi::c_void, reason: u32, _: *mut core::ffi::c_void) -> i32 {
    if reason == DLL_PROCESS_ATTACH {
        pin(module);
        start_once(module_dir(module));
    }
    1
}

/// What hello.asi writes into the info block: 0x38 bytes, version words 1 and 1, then three pointer-and-length strings.
#[repr(C)]
struct View {
    data: *const u8,
    len: usize,
}

#[repr(C)]
struct PluginInfo {
    size: u32,
    major: u16,
    minor: u16,
    name: View,
    version: View,
    author: View,
}

const NAME: &[u8] = b"prone-firing";
const PLUGIN_VERSION: &[u8] = b"0.1.0";
const AUTHOR: &[u8] = b"Zyder";
const LOADED: &[u8] = b"prone-firing loaded";

type HostLog = unsafe extern "system" fn(u64, i32, *const View);

/// VISE 0.3.2 calls this. The layout is what hello.asi checks and fills, read from that file:
/// the host block is at least 0x58 bytes, word 1 at +4 and word 1 or higher at +6;
/// +8 is the value passed to the log, and +0x10 is the log function (level 2, then a pointer-and-length string).
/// A per-frame callback is not registered. hello.asi's callback is the host's own timer, and the header that
/// would call a game command from it is not in the bundle, so the game commands are called the lab 10 way.
#[unsafe(no_mangle)]
extern "system" fn vise_plugin_init(host: *const u8, info: *mut PluginInfo) -> i32 {
    if host.is_null() || info.is_null() {
        return 1;
    }
    let size = unsafe { (host as *const u32).read_unaligned() };
    let major = unsafe { (host.add(4) as *const u16).read_unaligned() };
    let minor = unsafe { (host.add(6) as *const u16).read_unaligned() };
    if size < 0x58 || major != 1 || minor < 1 {
        return 2;
    }
    unsafe {
        info.write(PluginInfo {
            size: 0x38,
            major: 1,
            minor: 1,
            name: View { data: NAME.as_ptr(), len: NAME.len() },
            version: View { data: PLUGIN_VERSION.as_ptr(), len: PLUGIN_VERSION.len() },
            author: View { data: AUTHOR.as_ptr(), len: AUTHOR.len() },
        });
    }
    let log_at = unsafe { (host.add(0x10) as *const u64).read_unaligned() };
    if log_at != 0 {
        let ctx = unsafe { (host.add(8) as *const u64).read_unaligned() };
        let log: HostLog = unsafe { std::mem::transmute(log_at) };
        let view = View { data: LOADED.as_ptr(), len: LOADED.len() };
        unsafe { log(ctx, 2, &view) };
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_info_block_is_the_size_hello_writes() {
        assert_eq!(size_of::<PluginInfo>(), 0x38);
        assert_eq!(size_of::<View>(), 16);
    }
}
