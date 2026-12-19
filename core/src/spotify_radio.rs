// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Keep the attribution in NOTICE.md.
// SPDX-License-Identifier: GPL-3.0-or-later
// VISE ABI declarations below follow the MIT-licensed public VISE SDK; its notice is shipped with Spotify Radio.

//! Feature-specific host for Spotify Radio's VISE adapter.
//!
//! This is deliberately not a general `.asi` loader. It exposes only the VISE
//! 1.1 callbacks used by SpotifyRadioVise.asi and runs its tick from Vidi's
//! elected script-thread hook.

use std::ffi::{c_char, c_void};
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;
use windows_sys::Win32::Foundation::FreeLibrary;
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleFileNameW, GetModuleHandleW, GetProcAddress, LoadLibraryW,
};

const VISE_OK: i32 = 0;
const VISE_ERR_INVALID_ARG: i32 = 1;
const VISE_ERR_ABI_MISMATCH: i32 = 2;
const VISE_ERR_NOT_SUPPORTED: i32 = 3;
const VISE_ERR_ALREADY_REGISTERED: i32 = 4;
const VISE_ERR_NOT_FOUND: i32 = 6;
const VISE_ERR_UNAVAILABLE: i32 = 7;
const VISE_ABI_MAJOR: u16 = 1;
const VISE_ABI_MINOR: u16 = 1;
const MAX_NATIVE_ARGS: usize = 32;
const MAX_NATIVE_RETURNS: usize = 4;

type TickFn = unsafe extern "C" fn(*mut c_void, f64);
type UiFn = unsafe extern "C" fn(*mut c_void);
type PluginInit = unsafe extern "C" fn(*const HostApiV1, *mut PluginInfoV1) -> i32;
type PluginShutdown = unsafe extern "C" fn(*const HostApiV1);

#[repr(C)]
#[derive(Clone, Copy)]
struct StrView {
    data: *const c_char,
    len: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Handle {
    id: u32,
    generation: u32,
}

#[repr(C)]
struct NativeContextV1 {
    size: u32,
    arg_count: u32,
    return_count: u32,
    flags: u32,
    args: [u64; MAX_NATIVE_ARGS],
    returns: [u64; MAX_NATIVE_RETURNS],
}

#[repr(C)]
struct HostApiV1 {
    size: u32,
    abi_major: u16,
    abi_minor: u16,
    ctx: *mut c_void,
    log: Option<unsafe extern "C" fn(*mut c_void, i32, StrView)>,
    register_tick:
        Option<unsafe extern "C" fn(*mut c_void, Option<TickFn>, *mut c_void, *mut Handle) -> i32>,
    unregister_tick: Option<unsafe extern "C" fn(*mut c_void, Handle) -> i32>,
    query_capability: Option<unsafe extern "C" fn(*mut c_void, StrView, *mut i32) -> i32>,
    register_ui: Option<
        unsafe extern "C" fn(*mut c_void, StrView, Option<UiFn>, *mut c_void, *mut Handle) -> i32,
    >,
    unregister_ui: Option<unsafe extern "C" fn(*mut c_void, Handle) -> i32>,
    invoke_native: Option<unsafe extern "C" fn(*mut c_void, u64, *mut NativeContextV1) -> i32>,
    invoke_interface:
        Option<unsafe extern "C" fn(*mut c_void, u32, u32, *mut NativeContextV1) -> i32>,
    resolve_native_name: Option<unsafe extern "C" fn(*mut c_void, StrView, *mut u64) -> i32>,
}

// The table is immutable after initialization and its opaque context is always null.
unsafe impl Sync for HostApiV1 {}

#[repr(C)]
struct PluginInfoV1 {
    size: u32,
    abi_major: u16,
    abi_minor: u16,
    name: StrView,
    version: StrView,
    author: StrView,
}

#[derive(Clone, Copy)]
struct RegisteredTick {
    callback: TickFn,
    user: usize,
}

struct LoadedPlugin {
    module: usize,
    shutdown: Option<PluginShutdown>,
}

static HOST_API: HostApiV1 = HostApiV1 {
    size: size_of::<HostApiV1>() as u32,
    abi_major: VISE_ABI_MAJOR,
    abi_minor: VISE_ABI_MINOR,
    ctx: std::ptr::null_mut(),
    log: Some(host_log),
    register_tick: Some(host_register_tick),
    unregister_tick: Some(host_unregister_tick),
    query_capability: Some(host_query_capability),
    register_ui: None,
    unregister_ui: None,
    invoke_native: Some(host_invoke_native),
    invoke_interface: None,
    resolve_native_name: Some(host_resolve_native_name),
};

static TICK: Mutex<Option<RegisteredTick>> = Mutex::new(None);
static PLUGIN: Mutex<Option<LoadedPlugin>> = Mutex::new(None);
static ENABLED: AtomicBool = AtomicBool::new(false);
static IN_TICK: AtomicUsize = AtomicUsize::new(0);
static LAST_TICK: Mutex<Option<Instant>> = Mutex::new(None);

const NATIVES: &[(&str, u64)] = &[
    (
        "AUDIO::GET_NUM_UNLOCKED_RADIO_STATIONS",
        0xAF1F_E218_0E9D_F134,
    ),
    (
        "AUDIO::GET_PLAYER_RADIO_STATION_INDEX",
        0x3F95_236C_1750_883B,
    ),
    ("AUDIO::GET_RADIO_STATION_NAME", 0xFB93_5746_4D71_35EA),
    ("AUDIO::IS_RADIO_RETUNING", 0xB5DE_B19A_5EAE_58C6),
    ("PLAYER::PLAYER_PED_ID", 0x6471_F11F_F69D_8A77),
    ("PED::IS_PED_SITTING_IN_ANY_VEHICLE", 0x1246_0107_7D95_5A79),
    ("PED::IS_PED_ON_FOOT", 0x4C80_A64D_FE01_1982),
    ("PED::GET_VEHICLE_PED_IS_USING", 0xE5D1_5782_9F6B_52FE),
    ("ENTITY::DOES_ENTITY_EXIST", 0xD1F0_E988_2BD4_2914),
    ("ENTITY::GET_ENTITY_COORDS", 0x6C66_0BB2_5792_A0F9),
    ("AUDIO::DOES_PLAYER_VEH_HAVE_RADIO", 0x0045_375E_EF69_681D),
    (
        "AUDIO::_IS_ANY_SPEECH_OR_CONVERSATION_PLAYING",
        0x0FE6_A190_5D35_3621,
    ),
    ("CAMERA::IS_CINEMATIC_CAM_RENDERING", 0xCE55_2407_4083_87F8),
];

fn status_view(view: StrView) -> Option<&'static str> {
    if view.data.is_null() || view.len == 0 || view.len > 64 {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(view.data.cast::<u8>(), view.len) };
    let name = std::str::from_utf8(bytes).ok()?;
    // The plugin uses a fixed set of literal capability/native names.
    NATIVES
        .iter()
        .any(|(known, _)| *known == name)
        .then_some("native")
        .or_else(|| (name == "natives").then_some("natives"))
}

unsafe extern "C" fn host_log(_: *mut c_void, level: i32, message: StrView) {
    if message.data.is_null() || message.len == 0 || message.len > 4096 {
        return;
    }
    let bytes = unsafe { std::slice::from_raw_parts(message.data.cast::<u8>(), message.len) };
    let text = String::from_utf8_lossy(bytes);
    crate::log::note(format!("spotify-radio: [{level}] {text}"));
}

unsafe extern "C" fn host_register_tick(
    _: *mut c_void,
    callback: Option<TickFn>,
    user: *mut c_void,
    out: *mut Handle,
) -> i32 {
    let (Some(callback), false) = (callback, out.is_null()) else {
        return VISE_ERR_INVALID_ARG;
    };
    let mut tick = TICK.lock().unwrap_or_else(|e| e.into_inner());
    if tick.is_some() {
        return VISE_ERR_ALREADY_REGISTERED;
    }
    *tick = Some(RegisteredTick {
        callback,
        user: user as usize,
    });
    unsafe {
        out.write(Handle {
            id: 1,
            generation: 1,
        })
    };
    VISE_OK
}

unsafe extern "C" fn host_unregister_tick(_: *mut c_void, handle: Handle) -> i32 {
    if handle.id != 1 || handle.generation != 1 {
        return VISE_ERR_NOT_FOUND;
    }
    let mut tick = TICK.lock().unwrap_or_else(|e| e.into_inner());
    if tick.take().is_some() {
        VISE_OK
    } else {
        VISE_ERR_NOT_FOUND
    }
}

unsafe extern "C" fn host_query_capability(_: *mut c_void, name: StrView, out: *mut i32) -> i32 {
    if out.is_null() {
        return VISE_ERR_INVALID_ARG;
    }
    let supported = status_view(name) == Some("natives")
        && NATIVES
            .iter()
            .all(|(_, hash)| crate::scriptthread::handler(*hash).is_some());
    unsafe { out.write(i32::from(supported)) };
    VISE_OK
}

unsafe extern "C" fn host_invoke_native(
    _: *mut c_void,
    hash: u64,
    context: *mut NativeContextV1,
) -> i32 {
    if context.is_null() {
        return VISE_ERR_INVALID_ARG;
    }
    let call = unsafe { &mut *context };
    if (call.size as usize) < size_of::<NativeContextV1>()
        || call.arg_count as usize > MAX_NATIVE_ARGS
        || call.flags != 0
    {
        return VISE_ERR_INVALID_ARG;
    }
    if !NATIVES.iter().any(|(_, native)| *native == hash) {
        return VISE_ERR_NOT_SUPPORTED;
    }
    let Some(result) = crate::scriptthread::native(hash, &call.args[..call.arg_count as usize])
    else {
        return VISE_ERR_UNAVAILABLE;
    };
    call.returns = result;
    call.return_count = MAX_NATIVE_RETURNS as u32;
    VISE_OK
}

unsafe extern "C" fn host_resolve_native_name(_: *mut c_void, name: StrView, out: *mut u64) -> i32 {
    if out.is_null() {
        return VISE_ERR_INVALID_ARG;
    }
    let Some("native") = status_view(name) else {
        return VISE_ERR_NOT_FOUND;
    };
    let bytes = unsafe { std::slice::from_raw_parts(name.data.cast::<u8>(), name.len) };
    let Ok(name) = std::str::from_utf8(bytes) else {
        return VISE_ERR_NOT_FOUND;
    };
    let Some((_, hash)) = NATIVES.iter().find(|(known, _)| *known == name) else {
        return VISE_ERR_NOT_FOUND;
    };
    if crate::scriptthread::handler(*hash).is_none() {
        return VISE_ERR_NOT_FOUND;
    }
    unsafe { out.write(*hash) };
    VISE_OK
}

fn plugin_folder() -> Option<PathBuf> {
    let name: Vec<u16> = "worldsmith.dll".encode_utf16().chain([0]).collect();
    let module = unsafe { GetModuleHandleW(name.as_ptr()) };
    if module.is_null() {
        return None;
    }
    let mut path = vec![0u16; 32768];
    let len = unsafe { GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) } as usize;
    if len == 0 || len >= path.len() {
        return None;
    }
    PathBuf::from(String::from_utf16_lossy(&path[..len]))
        .parent()
        .map(|mods| mods.join("worldsmith").join("spotify-radio"))
}

/// Loads the Spotify VISE adapter from `mods/worldsmith/spotify-radio` when installed.
pub fn start() {
    if PLUGIN.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
        return;
    }
    let Some(folder) = plugin_folder() else {
        crate::log::line(
            "spotify-radio: could not locate the Vidi Vice mods folder; adapter not loaded"
                .to_owned(),
        );
        return;
    };
    let path = folder.join("SpotifyRadioVise.asi");
    if !path.is_file() {
        crate::log::line(
            "spotify-radio: adapter not installed; skipping optional integration".to_owned(),
        );
        return;
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let module = unsafe { LoadLibraryW(wide.as_ptr()) };
    if module.is_null() {
        crate::log::note(format!(
            "spotify-radio: could not load adapter (OS error {})",
            std::io::Error::last_os_error()
        ));
        return;
    }
    let Some(entry) = (unsafe { GetProcAddress(module, c"vise_plugin_init".as_ptr().cast()) })
    else {
        crate::log::note("spotify-radio: adapter has no vise_plugin_init export".to_owned());
        unsafe { FreeLibrary(module) };
        return;
    };
    let init: PluginInit = unsafe { std::mem::transmute(entry) };
    let shutdown = unsafe { GetProcAddress(module, c"vise_plugin_shutdown".as_ptr().cast()) }
        .map(|p| unsafe { std::mem::transmute::<_, PluginShutdown>(p) });
    let mut info = PluginInfoV1 {
        size: size_of::<PluginInfoV1>() as u32,
        abi_major: VISE_ABI_MAJOR,
        abi_minor: VISE_ABI_MINOR,
        name: StrView {
            data: std::ptr::null(),
            len: 0,
        },
        version: StrView {
            data: std::ptr::null(),
            len: 0,
        },
        author: StrView {
            data: std::ptr::null(),
            len: 0,
        },
    };
    let result = unsafe { init(&HOST_API, &mut info) };
    if result != VISE_OK {
        TICK.lock().unwrap_or_else(|e| e.into_inner()).take();
        crate::log::note(format!(
            "spotify-radio: adapter initialization failed with VISE status {result}"
        ));
        unsafe { FreeLibrary(module) };
        return;
    }
    *PLUGIN.lock().unwrap_or_else(|e| e.into_inner()) = Some(LoadedPlugin {
        module: module as usize,
        shutdown,
    });
    *LAST_TICK.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    ENABLED.store(true, Ordering::Release);
    crate::log::note("spotify-radio: VISE adapter initialized by Vidi Vice host".to_owned());
}

/// Runs from the elected Vidi script thread, so plugin native calls use the same safe context.
pub fn tick() {
    if !ENABLED.load(Ordering::Acquire) {
        return;
    }
    IN_TICK.fetch_add(1, Ordering::AcqRel);
    if !ENABLED.load(Ordering::Acquire) {
        IN_TICK.fetch_sub(1, Ordering::Release);
        return;
    }
    let registration = *TICK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(registration) = registration {
        let now = Instant::now();
        let dt = {
            let mut last = LAST_TICK.lock().unwrap_or_else(|e| e.into_inner());
            let dt = last.map_or(0.0, |prev| now.duration_since(prev).as_secs_f64());
            *last = Some(now);
            dt
        };
        unsafe { (registration.callback)(registration.user as *mut c_void, dt) };
    }
    IN_TICK.fetch_sub(1, Ordering::Release);
}

/// Stops the plugin while the Vidi script-thread hook is still available, then unloads its module.
pub fn stop() {
    ENABLED.store(false, Ordering::Release);
    while IN_TICK.load(Ordering::Acquire) != 0 {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let loaded = PLUGIN.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(loaded) = loaded {
        if let Some(shutdown) = loaded.shutdown {
            unsafe { shutdown(&HOST_API) };
        }
        TICK.lock().unwrap_or_else(|e| e.into_inner()).take();
        unsafe { FreeLibrary(loaded.module as _) };
        crate::log::note("spotify-radio: adapter stopped".to_owned());
    }
    *LAST_TICK.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(bytes: &[u8]) -> StrView {
        StrView {
            data: bytes.as_ptr().cast(),
            len: bytes.len(),
        }
    }

    #[test]
    fn accepts_only_known_native_names_and_native_capability() {
        assert_eq!(status_view(view(b"natives")), Some("natives"));
        assert_eq!(
            status_view(view(b"AUDIO::GET_PLAYER_RADIO_STATION_INDEX")),
            Some("native")
        );
        assert_eq!(status_view(view(b"AUDIO::UNKNOWN_NATIVE")), None);
        assert_eq!(status_view(view(b"filesystem")), None);
    }

    #[test]
    fn rejects_invalid_or_oversized_string_views() {
        assert_eq!(
            status_view(StrView {
                data: std::ptr::null(),
                len: 1,
            }),
            None
        );
        assert_eq!(status_view(view(b"")), None);
        assert_eq!(status_view(view(&[b'x'; 65])), None);
        assert_eq!(status_view(view(&[0xff])), None);
    }
}
