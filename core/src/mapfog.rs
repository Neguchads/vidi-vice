// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::locate::Game;
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
use windows_sys::Win32::System::Threading::GetCurrentProcess;

const BUILD: &str = "1.0.2.1";
const MANAGER_GLOBAL_RVA: u64 = 0x07BC_7EA8;
const TABLE_OFFSET: u64 = 0x120;
const COUNT_OFFSET: u64 = 0x128;
const LAYER_ENABLED: u64 = 0xD8;
const LAYER_REVEALED_ALL: u64 = 0xDD;
const GATE_A: u64 = 0xF1;
const GATE_B: u64 = 0x110;
const MAX_BUCKETS: u32 = 4096;
const MAX_CHAIN: usize = 64;
const MAX_LAYERS: usize = 32;

const SIGNATURES: [(u64, &[u8]); 4] = [
    (
        0x0171_33C0,
        &[0x48, 0x8B, 0x05, 0xE1, 0x4A, 0x4B, 0x06, 0xC3],
    ),
    (
        0x01B1_5305,
        &[
            0x4D, 0x8B, 0x58, 0x08, 0x45, 0x88, 0x8B, 0xD8, 0x00, 0x00, 0x00,
        ],
    ),
    (
        0x02A6_1840,
        &[
            0xC5, 0xF8, 0x57, 0xC0, 0x85, 0xD2, 0x74, 0x2F, 0x41, 0x89, 0xD0, 0xB8, 0x62, 0x89,
            0x54, 0x36, 0x31, 0xD2, 0x41, 0xF7, 0xF0, 0x48, 0x8B, 0x04, 0xD1, 0x48, 0x85, 0xC0,
            0x74, 0x19, 0x81, 0x38, 0x62, 0x89, 0x54, 0x36, 0x75, 0x1B, 0x48, 0x8B, 0x40, 0x08,
            0x80, 0xB8, 0xDD, 0x00, 0x00, 0x00, 0x00,
        ],
    ),
    (
        0x02A7_7375,
        &[
            0x66, 0xC7, 0x83, 0xDB, 0x00, 0x00, 0x00, 0x00, 0x01, 0xC6, 0x83, 0xDD, 0x00, 0x00,
            0x00, 0x00,
        ],
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Error {
    UnsupportedBuild,
    SignatureMismatch,
    ManagerUnavailable,
    Unreadable,
    TooManyLayers,
    WriteFailed,
}

#[derive(Clone, Copy)]
struct KeptLayer {
    address: u64,
    enabled: u8,
    revealed_all: u8,
}

#[derive(Default)]
struct State {
    image: u64,
    enabled: bool,
    gate_a: u8,
    gate_b: u8,
    layers: Vec<KeptLayer>,
}

impl State {
    fn clear(&mut self) {
        *self = Self::default();
    }
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

fn state() -> &'static Mutex<State> {
    STATE.get_or_init(|| Mutex::new(State::default()))
}

pub(crate) fn enabled() -> bool {
    state().lock().unwrap_or_else(|p| p.into_inner()).enabled
}

fn signatures_match(base: u64, mut read: impl FnMut(u64, usize) -> Option<Vec<u8>>) -> bool {
    SIGNATURES.iter().all(|(rva, expected)| {
        read(base.saturating_add(*rva), expected.len()).as_deref() == Some(*expected)
    })
}

fn supported(game: &Game) -> Result<(), Error> {
    if game.build.name != BUILD {
        return Err(Error::UnsupportedBuild);
    }
    if !signatures_match(game.base, crate::mem::read_bytes) {
        return Err(Error::SignatureMismatch);
    }
    Ok(())
}

fn plausible_ptr(ptr: u64) -> bool {
    (0x1_0000..0x7FFF_FFFF_0000).contains(&ptr) && ptr & 7 == 0
}

fn layers(base: u64) -> Result<(u64, Vec<u64>), Error> {
    let manager_global = base
        .checked_add(MANAGER_GLOBAL_RVA)
        .ok_or(Error::ManagerUnavailable)?;
    let manager = crate::mem::read::<u64>(manager_global).ok_or(Error::Unreadable)?;
    if !plausible_ptr(manager) {
        return Err(Error::ManagerUnavailable);
    }
    let table = crate::mem::read::<u64>(manager + TABLE_OFFSET).ok_or(Error::Unreadable)?;
    let count = crate::mem::read::<u32>(manager + COUNT_OFFSET).ok_or(Error::Unreadable)?;
    if !plausible_ptr(table) || count == 0 {
        return Err(Error::ManagerUnavailable);
    }
    if count > MAX_BUCKETS {
        return Err(Error::TooManyLayers);
    }

    let mut found = Vec::new();
    for bucket in 0..u64::from(count) {
        let mut node = crate::mem::read::<u64>(table + bucket * 8).ok_or(Error::Unreadable)?;
        let mut hops = 0;
        while node != 0 {
            if !plausible_ptr(node) || hops >= MAX_CHAIN {
                return Err(Error::Unreadable);
            }
            let layer = crate::mem::read::<u64>(node + 8).ok_or(Error::Unreadable)?;
            let next = crate::mem::read::<u64>(node + 0x10).ok_or(Error::Unreadable)?;
            if !plausible_ptr(layer) {
                return Err(Error::Unreadable);
            }
            if !found.contains(&layer) {
                if found.len() == MAX_LAYERS {
                    return Err(Error::TooManyLayers);
                }
                found.push(layer);
            }
            node = next;
            hops += 1;
        }
    }
    if found.is_empty() {
        return Err(Error::ManagerUnavailable);
    }
    Ok((manager, found))
}

fn read_byte(address: u64) -> Result<u8, Error> {
    crate::mem::read::<u8>(address).ok_or(Error::Unreadable)
}

fn write_byte(address: u64, value: u8) -> Result<(), Error> {
    let mut written = 0usize;
    let ok = unsafe {
        WriteProcessMemory(
            GetCurrentProcess(),
            address as *const _,
            (&value as *const u8).cast(),
            1,
            &mut written,
        )
    };
    (ok != 0 && written == 1)
        .then_some(())
        .ok_or(Error::WriteFailed)
}

fn snapshot_layers(addresses: &[u64]) -> Result<Vec<KeptLayer>, Error> {
    addresses
        .iter()
        .map(|&address| {
            Ok(KeptLayer {
                address,
                enabled: read_byte(address + LAYER_ENABLED)?,
                revealed_all: read_byte(address + LAYER_REVEALED_ALL)?,
            })
        })
        .collect()
}

fn restore_byte_if_owned(address: u64, original: u8, forced: u8) -> Result<(), Error> {
    let current = read_byte(address)?;
    if restore_plan(current, original, forced).is_some() {
        write_byte(address, original)?;
    }
    Ok(())
}

fn restore_plan(current: u8, original: u8, forced: u8) -> Option<u8> {
    (current == forced && current != original).then_some(original)
}

fn reveal_on(base: u64, state: &mut State) -> Result<(), Error> {
    let (manager, current_layers) = layers(base)?;
    let first = !state.enabled;
    if first {
        state.image = base;
        state.gate_a = read_byte(manager + GATE_A)?;
        state.gate_b = read_byte(manager + GATE_B)?;
        state.layers = snapshot_layers(&current_layers)?;
    } else {
        if state.image != base {
            return Err(Error::UnsupportedBuild);
        }
        for layer in &current_layers {
            if !state.layers.iter().any(|kept| kept.address == *layer) {
                state.layers.extend(snapshot_layers(&[*layer])?);
            }
        }
    }

    let update = (|| {
        for layer in &current_layers {
            write_byte(layer + LAYER_REVEALED_ALL, 1)?;
            write_byte(layer + LAYER_ENABLED, 0)?;
        }
        write_byte(manager + GATE_A, 1)?;
        write_byte(manager + GATE_B, 1)
    })();
    if let Err(error) = update {
        if first {
            for kept in &state.layers {
                let _ =
                    restore_byte_if_owned(kept.address + LAYER_REVEALED_ALL, kept.revealed_all, 1);
                let _ = restore_byte_if_owned(kept.address + LAYER_ENABLED, kept.enabled, 0);
            }
            let _ = restore_byte_if_owned(manager + GATE_A, state.gate_a, 1);
            let _ = restore_byte_if_owned(manager + GATE_B, state.gate_b, 1);
            state.clear();
        }
        return Err(error);
    }
    state.enabled = true;
    Ok(())
}

fn restore(base: u64, state: &mut State) -> Result<(), Error> {
    if !state.enabled {
        return Ok(());
    }
    if state.image != base {
        return Err(Error::UnsupportedBuild);
    }
    let (manager, current_layers) = layers(base)?;
    for address in current_layers {
        if let Some(kept) = state.layers.iter().find(|kept| kept.address == address) {
            restore_byte_if_owned(address + LAYER_REVEALED_ALL, kept.revealed_all, 1)?;
            restore_byte_if_owned(address + LAYER_ENABLED, kept.enabled, 0)?;
        }
    }
    restore_byte_if_owned(manager + GATE_A, state.gate_a, 1)?;
    restore_byte_if_owned(manager + GATE_B, state.gate_b, 1)?;
    state.clear();
    Ok(())
}

pub(crate) fn set(game: &Game, on: bool) -> Result<(), Error> {
    supported(game)?;
    let mut state = state().lock().unwrap_or_else(|p| p.into_inner());
    if on {
        reveal_on(game.base, &mut state)
    } else {
        restore(game.base, &mut state)
    }
}

pub(crate) fn reapply(game: &Game) {
    let mut state = state().lock().unwrap_or_else(|p| p.into_inner());
    if !state.enabled {
        return;
    }
    let result = supported(game).and_then(|()| reveal_on(game.base, &mut state));
    if let Err(error) = result {
        crate::log!("map fog reapply failed: {error:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preflight_requires_every_code_signature_to_match() {
        let base = 0x1_0000_0000;
        assert!(signatures_match(base, |address, len| {
            SIGNATURES
                .iter()
                .find(|(rva, _)| base + *rva == address)
                .map(|(_, bytes)| bytes.to_vec())
                .filter(|bytes| bytes.len() == len)
        }));
        assert!(!signatures_match(base, |address, len| {
            SIGNATURES
                .iter()
                .find(|(rva, _)| base + *rva == address)
                .map(|(_, bytes)| {
                    let mut bytes = bytes.to_vec();
                    if address == base + SIGNATURES[2].0 {
                        bytes[0] ^= 0xFF;
                    }
                    bytes
                })
                .filter(|bytes| bytes.len() == len)
        }));
    }

    #[test]
    fn restoration_only_replaces_bytes_still_matching_the_mod_value() {
        assert_eq!(restore_plan(1, 0, 1), Some(0));
        assert_eq!(restore_plan(0, 0, 1), None);
        assert_eq!(restore_plan(2, 0, 1), None);
        assert_eq!(restore_plan(1, 1, 1), None);
    }

    #[test]
    fn layer_pointers_are_aligned_and_within_user_address_space() {
        assert!(plausible_ptr(0x10000));
        assert!(!plausible_ptr(0));
        assert!(!plausible_ptr(0x10001));
        assert!(!plausible_ptr(0x7FFF_FFFF_0000));
    }
}
