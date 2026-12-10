//! Hooks already placed by other mods in this process. A write that would land on one of them is skipped.

/// (rva, length, who). Lengths for the four Modmee sites are not published; 64 bytes is enough to cover an
/// inline hook and still leaves a wide gap before any site this plugin writes.
pub const FOREIGN: &[(u64, u64, &str)] = &[
    (0x03DE_2550, 19, "VISE script thread"),
    (0x0277_8520, 64, "Modmee"),
    (0x04DA_5740, 64, "Modmee"),
    (0x048A_DB00, 64, "Modmee"),
    (0x048A_B3F0, 64, "Modmee"),
];

pub fn overlaps(rva: u64, len: u64) -> bool {
    let end = rva.saturating_add(len);
    FOREIGN.iter().any(|&(at, n, _)| {
        let stop = at.saturating_add(n);
        rva < stop && at < end
    })
}

/// The three code writes, plus the published address of the command this plugin hooks for its once-a-frame call.
pub const OURS: &[(u64, u64)] = &[
    (0x0077_D0E0, 8),
    (0x00C7_B0E8, 8),
    (0x00A0_0F00, 8),
    (0x0450_4480, 8),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_writes_do_not_overlap_vise_or_modmee() {
        for &(rva, len) in OURS {
            assert!(!overlaps(rva, len), "rva {rva:#x} overlaps a hook that is already in the process");
        }
    }
}
