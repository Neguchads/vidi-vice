// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! The two DualSense buttons no console pad has: the PS button and the mute button. Larp reads the pad itself and
//! leaves both out (its page of buttons, `pad.rs`, has the console pad's alone), and XInput never sees them. So,
//! while a choice of the menu asks for one of them, a thread of the trainer's own reads the pad's reports beside
//! Larp: Windows gives every opener of a HID device its own queue of reports, and the pad is opened shared, to read
//! only. Nothing is ever written to the pad. Without such a choice the pad is not opened at all.

use crate::hotkey::{PAD_MUTE, PAD_PS};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

static BUTTONS: AtomicU32 = AtomicU32::new(0);
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
/// Reports of the pad's understood so far (the test with a real pad counts them).
static READ: AtomicU32 = AtomicU32::new(0);

/// The PS and mute buttons held now (`PAD_PS`, `PAD_MUTE`); 0 while no choice asks for them or no pad is read.
pub fn buttons() -> u32 {
    BUTTONS.load(Ordering::Relaxed)
}

/// Whether a HID device's path is a DualSense's (the Edge too), and if so whether it is connected over Bluetooth.
/// Windows writes the ids as `vid_054c&pid_0ce6` on USB and `vid&0002054c_pid&0ce6` on Bluetooth.
fn pad_in(path: &str) -> Option<bool> {
    let p = path.to_ascii_lowercase();
    let usb = ["vid_054c&pid_0ce6", "vid_054c&pid_0df2"]
        .iter()
        .any(|id| p.contains(id));
    let bluetooth = ["vid&0002054c_pid&0ce6", "vid&0002054c_pid&0df2"]
        .iter()
        .any(|id| p.contains(id));
    (usb || bluetooth).then_some(bluetooth)
}

/// The two buttons in one input report, `None` for a report of another kind. They are in the third button byte:
/// the PS button its bit 0, the mute button its bit 2. The full report is 0x01 on USB (button bytes from 8) and
/// 0x31 on Bluetooth (from 9); Bluetooth's short 0x01 (from 5, before the pad was asked for the full one) has the
/// PS button and a counter where the mute button would be.
fn held(report: &[u8], bluetooth: bool) -> Option<u32> {
    let (third, mute) = match (*report.first()?, bluetooth) {
        (0x01, false) => (10, true),
        (0x31, true) => (11, true),
        (0x01, true) => (7, false),
        _ => return None,
    };
    let b = *report.get(third)?;
    let (ps, muted) = (b & 0x01 != 0, mute && b & 0x04 != 0);
    Some((if ps { PAD_PS } else { 0 }) | (if muted { PAD_MUTE } else { 0 }))
}

fn stopping() -> bool {
    !crate::nap(Duration::ZERO)
}

/// The first DualSense among the HID devices Windows lists: its path (zero-ended) and whether it is on Bluetooth.
fn find() -> Option<(Vec<u16>, bool)> {
    use windows_sys::Win32::UI::Input::{
        GetRawInputDeviceInfoW, GetRawInputDeviceList, RAWINPUTDEVICELIST, RIDI_DEVICENAME,
        RIM_TYPEHID,
    };
    let size = size_of::<RAWINPUTDEVICELIST>() as u32;
    let mut count = 0u32;
    // Safety: asked for the count alone, then for at most as many records as the buffer has.
    unsafe { GetRawInputDeviceList(std::ptr::null_mut(), &mut count, size) };
    let mut list: Vec<RAWINPUTDEVICELIST> =
        (0..count).map(|_| unsafe { std::mem::zeroed() }).collect();
    let got = unsafe { GetRawInputDeviceList(list.as_mut_ptr(), &mut count, size) };
    if got == u32::MAX {
        return None;
    }
    for d in list
        .iter()
        .take(got as usize)
        .filter(|d| d.dwType == RIM_TYPEHID)
    {
        let mut len = 0u32;
        // Safety: the length in characters first, then the name into a buffer of that length and one more.
        unsafe {
            GetRawInputDeviceInfoW(d.hDevice, RIDI_DEVICENAME, std::ptr::null_mut(), &mut len)
        };
        if len == 0 || len > 4096 {
            continue;
        }
        let mut name = vec![0u16; len as usize + 1];
        let wrote = unsafe {
            GetRawInputDeviceInfoW(
                d.hDevice,
                RIDI_DEVICENAME,
                name.as_mut_ptr().cast(),
                &mut len,
            )
        };
        if wrote == u32::MAX || wrote == 0 {
            continue;
        }
        let end = name.iter().position(|&c| c == 0).unwrap_or(name.len() - 1);
        name.truncate(end);
        if let Some(bluetooth) = pad_in(&String::from_utf16_lossy(&name)) {
            name.push(0);
            return Some((name, bluetooth));
        }
    }
    None
}

/// Reads the pad's reports until it is gone, no choice asks for its buttons any more, or the trainer stops.
fn read(path: &[u16], bluetooth: bool, wanted: fn() -> bool) {
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_IO_PENDING, GENERIC_READ, GetLastError, INVALID_HANDLE_VALUE,
        WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        ReadFile,
    };
    use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
    // Safety: a zero-ended path; opened to read only, shared, as Larp opens it.
    let pad = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            std::ptr::null_mut(),
        )
    };
    if pad == INVALID_HANDLE_VALUE {
        static TOLD: AtomicBool = AtomicBool::new(false);
        if !TOLD.swap(true, Ordering::Relaxed) {
            crate::log!(
                "dualsense: the pad could not be opened to read its PS and mute buttons (error {})",
                unsafe { GetLastError() }
            );
        }
        return;
    }
    let event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
    if event.is_null() {
        unsafe { CloseHandle(pad) };
        return;
    }
    crate::log!(
        "dualsense: reading the pad's PS and mute buttons ({})",
        if bluetooth { "Bluetooth" } else { "USB" }
    );
    let mut report = [0u8; 1024];
    // Asked before every read: the pad sends reports all the time, so the wait below seldom runs out.
    while !stopping() && wanted() {
        let mut over: OVERLAPPED = unsafe { std::mem::zeroed() };
        over.hEvent = event;
        let mut n = 0u32;
        // Safety: `report` and `over` live until the read has ended: it is waited for below on every way out.
        if unsafe {
            ReadFile(
                pad,
                report.as_mut_ptr(),
                report.len() as u32,
                &mut n,
                &mut over,
            )
        } == 0
        {
            if unsafe { GetLastError() } != ERROR_IO_PENDING {
                break;
            }
            let done = loop {
                match unsafe { WaitForSingleObject(event, 100) } {
                    WAIT_OBJECT_0 => break true,
                    WAIT_TIMEOUT if !stopping() && wanted() => {}
                    _ => {
                        // Called off, and waited for: the read no longer touches `report` and `over` after this.
                        unsafe {
                            CancelIoEx(pad, &over);
                            GetOverlappedResult(pad, &over, &mut n, 1);
                        }
                        break false;
                    }
                }
            };
            if !done || unsafe { GetOverlappedResult(pad, &over, &mut n, 0) } == 0 {
                break;
            }
        }
        if let Some(b) = held(&report[..(n as usize).min(report.len())], bluetooth) {
            BUTTONS.store(b, Ordering::Relaxed);
            READ.fetch_add(1, Ordering::Relaxed);
        }
    }
    BUTTONS.store(0, Ordering::Relaxed);
    unsafe {
        CloseHandle(event);
        CloseHandle(pad);
    }
}

fn run(wanted: fn() -> bool) {
    while crate::nap(Duration::from_millis(500)) {
        if !wanted() {
            continue;
        }
        match find() {
            Some((path, bluetooth)) => read(&path, bluetooth, wanted),
            // No pad now: looked for again in two seconds.
            None => {
                crate::nap(Duration::from_millis(1500));
            }
        }
    }
}

/// `wanted`: whether a choice of the menu asks for the PS or the mute button right now.
pub fn start(wanted: fn() -> bool) {
    *THREAD.lock().unwrap() = Some(std::thread::spawn(move || run(wanted)));
}

pub fn stop() {
    if let Some(t) = THREAD.lock().unwrap().take() {
        let _ = t.join();
    }
    BUTTONS.store(0, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dualsense_is_known_by_its_path_and_its_two_extra_buttons_by_their_bits() {
        assert_eq!(
            pad_in(
                r"\\?\HID#VID_054C&PID_0CE6&MI_03#8&1a2b3c&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
            ),
            Some(false),
            "USB"
        );
        assert_eq!(
            pad_in(
                r"\\?\hid#vid_054c&pid_0df2&mi_03#8&1a2b3c&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
            ),
            Some(false),
            "the Edge, USB"
        );
        assert_eq!(
            pad_in(
                r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&0ce6#9&2b3c4d&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
            ),
            Some(true),
            "Bluetooth"
        );
        assert_eq!(
            pad_in(
                r"\\?\hid#{0000111e-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&0d58#a&2&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
            ),
            None,
            "Sony headphones"
        );
        assert_eq!(
            pad_in(
                r"\\?\hid#vid_054c&pid_09cc&mi_03#7&1&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
            ),
            None,
            "a DualShock 4 has no mute button"
        );
        assert_eq!(
            pad_in(
                r"\\?\hid#vid_046d&pid_c52b&mi_00#8&2&0&0000#{884b96c3-56ef-11d1-bc8c-00a0c91405dd}"
            ),
            None,
            "a keyboard receiver"
        );

        // USB: report 0x01, the third button byte at 10. Bluetooth: report 0x31, at 11.
        let usb = |third: u8| {
            let mut r = [0u8; 64];
            (r[0], r[10]) = (0x01, third);
            r
        };
        assert_eq!(held(&usb(0x00), false), Some(0));
        assert_eq!(held(&usb(0x04), false), Some(PAD_MUTE));
        assert_eq!(held(&usb(0x01), false), Some(PAD_PS));
        assert_eq!(
            held(&usb(0x07), false),
            Some(PAD_PS | PAD_MUTE),
            "the touchpad click (bit 1) is not ours"
        );
        assert_eq!(
            held(&usb(0xF0), false),
            Some(0),
            "the Edge's paddles and Fn buttons are not ours either"
        );
        let mut bt = [0u8; 78];
        (bt[0], bt[11]) = (0x31, 0x04);
        assert_eq!(held(&bt, true), Some(PAD_MUTE));
        bt[10] = 0xFF;
        bt[11] = 0;
        assert_eq!(
            held(&bt, true),
            Some(0),
            "the byte before is the shoulder buttons'"
        );
        // Bluetooth's short report: the PS button, and a counter where the mute button would be.
        let mut short = [0u8; 10];
        (short[0], short[7]) = (0x01, 0x05);
        assert_eq!(held(&short, true), Some(PAD_PS));
        assert_eq!(held(&[0x31, 0, 0], true), None, "too short");
        assert_eq!(held(&[0x02; 64], false), None, "another report");
        assert_eq!(held(&[], false), None);
        assert_eq!(PAD_PS & PAD_MUTE, 0);
    }

    /// With a real DualSense connected (the game may be running, it reads the pad too):
    /// `cargo test --release -p worldsmith-core --lib -- --ignored --nocapture a_real_pad`. Hold or press the mute
    /// and the PS button while it runs: it reads for eight seconds and says what it saw.
    #[test]
    #[ignore = "needs a DualSense"]
    fn a_real_pad_is_found_and_read() {
        static WANTED: AtomicBool = AtomicBool::new(true);
        let (path, bluetooth) = find().expect("no DualSense among the HID devices");
        println!(
            "found a DualSense on {}",
            if bluetooth { "Bluetooth" } else { "USB" }
        );
        let reader =
            std::thread::spawn(move || read(&path, bluetooth, || WANTED.load(Ordering::Relaxed)));
        let (mut seen, mut last) = (0u32, u32::MAX);
        for _ in 0..800 {
            std::thread::sleep(Duration::from_millis(10));
            let b = buttons();
            seen |= b;
            if b != last {
                println!(
                    "  mute {}  PS {}",
                    if b & PAD_MUTE != 0 { "down" } else { "up" },
                    if b & PAD_PS != 0 { "down" } else { "up" }
                );
                last = b;
            }
        }
        WANTED.store(false, Ordering::Relaxed);
        reader.join().unwrap();
        let reports = READ.load(Ordering::Relaxed);
        println!(
            "{reports} reports understood in 8 s; seen pressed: mute {}, PS {}",
            seen & PAD_MUTE != 0,
            seen & PAD_PS != 0
        );
        assert!(reports > 100, "the pad sends hundreds of reports a second");
        assert_eq!(buttons(), 0, "nothing held once the pad is no longer read");
    }
}
