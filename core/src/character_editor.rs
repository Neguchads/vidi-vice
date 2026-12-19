// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
// Character Editor ported from Chiev VI (Lechefdev/chiev-vi, GPL-3.0-or-later) and Modmee Character Editor (Modmee/modmee-character-editor, GPL-3.0-or-later).
// MetaPed body-control store chain, SetFloatParam and bone-id lookup: credit KLVS and Z-ROX (GPL-3.0-or-later section 7(b)).
// Named body-control hashes and labels: credit SixNG by holdmysocks / OpenVI by TheoBIET (GPL-3.0).

use crate::garage::joaat;
use crate::locate::Game;
use crate::log;
use crate::mem::{ptr_ok, read, read_bytes};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

// Adults-only fixed bounds (never configurable).
pub const SIZE_MIN: f32 = 0.942;
pub const SIZE_MAX: f32 = 1.25;
pub const CTL_MIN: f32 = -0.5;
pub const CTL_MAX: f32 = 1.5;
pub const CTL_STEP: f32 = 0.1;
pub const SIZE_STEP: f32 = 0.02;
const ARM_LENGTH_MAX_CM: f32 = 10.0;
const ARM_LENGTH_STEP_CM: f32 = 0.5;
pub const FS_HEAD_MAX: f32 = 0.10;
pub const FS_EYE_MAX: f32 = 0.12;
pub const PRESET_SLOTS: usize = 5;

/// Forbidden `gcheadscale` control IDs — never exposed in body sliders.
pub const FORBIDDEN_IDS: [u32; 2] = [0x9c97_8205, 0x5ebe_bbe7];

// Build 1.0.2.1 RVAs and prologue checks.
const RVA_ENTITY_FROM_ID: u64 = 0x04D9_FA40;
const EXPECT_ENTITY_FROM_ID: [u8; 16] = [
    0x48, 0x83, 0xec, 0x28, 0xe8, 0x17, 0x00, 0x00, 0x00, 0x48, 0x85, 0xc0, 0x74, 0x09, 0x48, 0x8b,
];

const RVA_SET_FLOAT_PARAM: u64 = 0x04F9_5310;
const EXPECT_SET_FLOAT_PARAM: [u8; 16] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x58,
];

const RVA_TYPE1: u64 = 0x099A_9FE8;
const RVA_TYPE2: u64 = 0x0A95_DF30;
const RVA_TYPE3: u64 = 0x0ABC_3B18;
const DOF_BODY: u32 = 0x2DEE_FADD;

const RVA_SKEL_UPDATE: u64 = 0x04DA_4DB0;
const EXPECT_SKEL_UPDATE: [u8; 16] = [
    0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x8b, 0x81, 0xd4, 0x01, 0x00, 0x00, 0x85, 0xc0, 0x7e, 0x4a,
];

const RVA_SKEL_POSE: u64 = 0x04DA_5740;
const EXPECT_SKEL_POSE: u64 = u64::from_le_bytes([0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54]);

const RVA_BONE_ID_TO_IDX: u64 = 0x0007_46E0;
const EXPECT_BONE_ID_TO_IDX: [u8; 16] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x38,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BodyGroup {
    Chest,
    BellyWaist,
    HipsButt,
    Legs,
    ArmsShoulders,
    Back,
    NeckHead,
}

impl BodyGroup {
    pub const ALL: [BodyGroup; 7] = [
        BodyGroup::Chest,
        BodyGroup::BellyWaist,
        BodyGroup::HipsButt,
        BodyGroup::Legs,
        BodyGroup::ArmsShoulders,
        BodyGroup::Back,
        BodyGroup::NeckHead,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            BodyGroup::Chest => "Body: Chest",
            BodyGroup::BellyWaist => "Body: Belly & waist",
            BodyGroup::HipsButt => "Body: Hips & butt",
            BodyGroup::Legs => "Body: Legs",
            BodyGroup::ArmsShoulders => "Body: Arms & shoulders",
            BodyGroup::Back => "Body: Back",
            BodyGroup::NeckHead => "Body: Neck & head",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BodySlider {
    pub key: &'static str,
    pub group: BodyGroup,
    pub label: &'static str,
    pub more_id: u32,
    pub less_id: Option<u32>,
    pub is_fat: bool,
    pub is_muscle: bool,
}

pub const BODY_SLIDERS: [BodySlider; 36] = [
    // Chest (8 sliders, 14 controls)
    BodySlider {
        key: "breast_size",
        group: BodyGroup::Chest,
        label: "Breast size",
        more_id: 0x377b_0101,
        less_id: Some(0x48f9_0678),
        is_fat: false,
        is_muscle: false,
    },
    BodySlider {
        key: "breast_height",
        group: BodyGroup::Chest,
        label: "Breast height",
        more_id: 0xf9bc_636e,
        less_id: Some(0x12b6_dd5f),
        is_fat: false,
        is_muscle: false,
    },
    BodySlider {
        key: "breast_apart",
        group: BodyGroup::Chest,
        label: "Breasts apart",
        more_id: 0xb3e7_142f,
        less_id: Some(0x36c8_00c8),
        is_fat: false,
        is_muscle: false,
    },
    BodySlider {
        key: "chest_height",
        group: BodyGroup::Chest,
        label: "Chest height",
        more_id: 0xa064_c82b,
        less_id: Some(0x9b89_a2b0),
        is_fat: false,
        is_muscle: false,
    },
    BodySlider {
        key: "breast_round",
        group: BodyGroup::Chest,
        label: "Breast roundness",
        more_id: 0x8a7d_0c78,
        less_id: Some(0xb2ef_cb7f),
        is_fat: false,
        is_muscle: false,
    },
    BodySlider {
        key: "cleavage",
        group: BodyGroup::Chest,
        label: "Cleavage",
        more_id: 0xf9dc_7b4c,
        less_id: Some(0xc771_7edf),
        is_fat: false,
        is_muscle: false,
    },
    BodySlider {
        key: "chest_fat",
        group: BodyGroup::Chest,
        label: "Chest fat",
        more_id: 0xfbc1_8785,
        less_id: Some(0x4716_4eb7),
        is_fat: true,
        is_muscle: false,
    },
    BodySlider {
        key: "chest_muscle",
        group: BodyGroup::Chest,
        label: "Chest muscle",
        more_id: 0xf8ca_1901,
        less_id: None,
        is_fat: false,
        is_muscle: true,
    },
    // Belly & waist (5 sliders, 7 controls)
    BodySlider {
        key: "belly_fat",
        group: BodyGroup::BellyWaist,
        label: "Belly fat",
        more_id: 0xefc8_58c0,
        less_id: Some(0x74a5_940e),
        is_fat: true,
        is_muscle: false,
    },
    BodySlider {
        key: "love_handles",
        group: BodyGroup::BellyWaist,
        label: "Love handles",
        more_id: 0xb0c8_1e7f,
        less_id: Some(0x9ffe_c641),
        is_fat: true,
        is_muscle: false,
    },
    BodySlider {
        key: "belly_round",
        group: BodyGroup::BellyWaist,
        label: "Belly roundness",
        more_id: 0xa1ae_de2a,
        less_id: None,
        is_fat: false,
        is_muscle: false,
    },
    BodySlider {
        key: "belly_muscle",
        group: BodyGroup::BellyWaist,
        label: "Belly muscle",
        more_id: 0x860a_629a,
        less_id: None,
        is_fat: false,
        is_muscle: true,
    },
    BodySlider {
        key: "love_muscle",
        group: BodyGroup::BellyWaist,
        label: "Love handles muscle",
        more_id: 0x3f08_8cd7,
        less_id: None,
        is_fat: false,
        is_muscle: true,
    },
    // Hips & butt (7 sliders, 10 controls)
    BodySlider {
        key: "butt_size",
        group: BodyGroup::HipsButt,
        label: "Butt size",
        more_id: 0x5a50_2ae2,
        less_id: None,
        is_fat: false,
        is_muscle: false,
    },
    BodySlider {
        key: "butt_fat",
        group: BodyGroup::HipsButt,
        label: "Butt fat",
        more_id: 0xb65f_7951,
        less_id: Some(0x1d70_bfc2),
        is_fat: true,
        is_muscle: false,
    },
    BodySlider {
        key: "butt_muscle",
        group: BodyGroup::HipsButt,
        label: "Butt muscle",
        more_id: 0x2267_feeb,
        less_id: None,
        is_fat: false,
        is_muscle: true,
    },
    BodySlider {
        key: "hip_width",
        group: BodyGroup::HipsButt,
        label: "Hip width",
        more_id: 0x6c83_d62b,
        less_id: None,
        is_fat: false,
        is_muscle: false,
    },
    BodySlider {
        key: "hip_height",
        group: BodyGroup::HipsButt,
        label: "Hip height",
        more_id: 0xa64a_2b22,
        less_id: Some(0xee16_a69c),
        is_fat: false,
        is_muscle: false,
    },
    BodySlider {
        key: "hips_fat",
        group: BodyGroup::HipsButt,
        label: "Hips fat",
        more_id: 0x0978_bf99,
        less_id: Some(0x596b_89f1),
        is_fat: true,
        is_muscle: false,
    },
    BodySlider {
        key: "hips_muscle",
        group: BodyGroup::HipsButt,
        label: "Hips muscle",
        more_id: 0xfc1a_aed3,
        less_id: None,
        is_fat: false,
        is_muscle: true,
    },
    // Legs (4 sliders, 6 controls)
    BodySlider {
        key: "thighs_fat",
        group: BodyGroup::Legs,
        label: "Thighs fat",
        more_id: 0x525a_6395,
        less_id: Some(0x7636_ca63),
        is_fat: true,
        is_muscle: false,
    },
    BodySlider {
        key: "thighs_muscle",
        group: BodyGroup::Legs,
        label: "Thighs muscle",
        more_id: 0x9e37_dc2e,
        less_id: None,
        is_fat: false,
        is_muscle: true,
    },
    BodySlider {
        key: "calves_fat",
        group: BodyGroup::Legs,
        label: "Calves fat",
        more_id: 0x4c92_b04a,
        less_id: Some(0xb392_5c52),
        is_fat: true,
        is_muscle: false,
    },
    BodySlider {
        key: "calves_muscle",
        group: BodyGroup::Legs,
        label: "Calves muscle",
        more_id: 0x798a_a11f,
        less_id: None,
        is_fat: false,
        is_muscle: true,
    },
    // Arms & shoulders (8 sliders, 11 controls)
    BodySlider {
        key: "shoulders_fat",
        group: BodyGroup::ArmsShoulders,
        label: "Shoulders fat",
        more_id: 0x6d82_64ca,
        less_id: Some(0xfb03_9566),
        is_fat: true,
        is_muscle: false,
    },
    BodySlider {
        key: "shoulders_muscle",
        group: BodyGroup::ArmsShoulders,
        label: "Shoulders muscle",
        more_id: 0xab82_da7b,
        less_id: None,
        is_fat: false,
        is_muscle: true,
    },
    BodySlider {
        key: "upper_arms_fat",
        group: BodyGroup::ArmsShoulders,
        label: "Upper arms fat",
        more_id: 0xc8a4_1369,
        less_id: Some(0x5a70_29e5),
        is_fat: true,
        is_muscle: false,
    },
    BodySlider {
        key: "upper_arms_muscle",
        group: BodyGroup::ArmsShoulders,
        label: "Upper arms muscle",
        more_id: 0x3765_7a6b,
        less_id: None,
        is_fat: false,
        is_muscle: true,
    },
    BodySlider {
        key: "biceps_muscle",
        group: BodyGroup::ArmsShoulders,
        label: "Biceps muscle",
        more_id: 0xc0fd_5915,
        less_id: None,
        is_fat: false,
        is_muscle: true,
    },
    BodySlider {
        key: "triceps_muscle",
        group: BodyGroup::ArmsShoulders,
        label: "Triceps muscle",
        more_id: 0xa981_e727,
        less_id: None,
        is_fat: false,
        is_muscle: true,
    },
    BodySlider {
        key: "forearms_fat",
        group: BodyGroup::ArmsShoulders,
        label: "Forearms fat",
        more_id: 0x7e5f_130b,
        less_id: Some(0x49c5_ac98),
        is_fat: true,
        is_muscle: false,
    },
    BodySlider {
        key: "forearms_muscle",
        group: BodyGroup::ArmsShoulders,
        label: "Forearms muscle",
        more_id: 0x33c4_e1ea,
        less_id: None,
        is_fat: false,
        is_muscle: true,
    },
    // Back (2 sliders, 3 controls)
    BodySlider {
        key: "back_fat",
        group: BodyGroup::Back,
        label: "Back fat",
        more_id: 0x722b_3991,
        less_id: Some(0xe794_22cf),
        is_fat: true,
        is_muscle: false,
    },
    BodySlider {
        key: "back_muscle",
        group: BodyGroup::Back,
        label: "Back muscle",
        more_id: 0x083e_8443,
        less_id: None,
        is_fat: false,
        is_muscle: true,
    },
    // Neck & head (2 sliders, 3 controls)
    BodySlider {
        key: "neck_fat",
        group: BodyGroup::NeckHead,
        label: "Neck fat",
        more_id: 0x3346_33c1,
        less_id: Some(0xefc4_dbff),
        is_fat: true,
        is_muscle: false,
    },
    BodySlider {
        key: "neck_muscle",
        group: BodyGroup::NeckHead,
        label: "Neck muscle",
        more_id: 0x97d1_11cf,
        less_id: None,
        is_fat: false,
        is_muscle: true,
    },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FaceKind {
    ScaleSide,
    ScaleUp,
    ScaleFwd,
    ScaleAll,
    MoveSide,
    MoveUp,
    MoveFwd,
    MoveBack,
}

#[derive(Clone, Copy, Debug)]
pub struct FaceSlider {
    pub key: &'static str,
    pub label: &'static str,
    pub bone_l: &'static str,
    pub bone_r: Option<&'static str>,
    pub kind: FaceKind,
    pub lo: f32,
    pub hi: f32,
    pub rnd: bool,
}

pub const FACE_SLIDERS: [FaceSlider; 30] = [
    FaceSlider {
        key: "head_w",
        label: "Head width",
        bone_l: "bm_head",
        bone_r: None,
        kind: FaceKind::ScaleSide,
        lo: -0.15,
        hi: FS_HEAD_MAX,
        rnd: true,
    },
    FaceSlider {
        key: "head_h",
        label: "Head height",
        bone_l: "bm_head",
        bone_r: None,
        kind: FaceKind::ScaleUp,
        lo: -0.15,
        hi: FS_HEAD_MAX,
        rnd: true,
    },
    FaceSlider {
        key: "head_d",
        label: "Head depth",
        bone_l: "bm_head",
        bone_r: None,
        kind: FaceKind::ScaleFwd,
        lo: -0.15,
        hi: FS_HEAD_MAX,
        rnd: true,
    },
    FaceSlider {
        key: "jaw_s",
        label: "Jaw size",
        bone_l: "fb_jaw",
        bone_r: None,
        kind: FaceKind::ScaleAll,
        lo: -0.12,
        hi: 0.12,
        rnd: true,
    },
    FaceSlider {
        key: "jaw_w",
        label: "Jaw width",
        bone_l: "fb_jaw",
        bone_r: None,
        kind: FaceKind::ScaleSide,
        lo: -0.25,
        hi: 0.25,
        rnd: true,
    },
    FaceSlider {
        key: "jaw_f",
        label: "Jaw forward",
        bone_l: "fb_jaw",
        bone_r: None,
        kind: FaceKind::MoveFwd,
        lo: -0.012,
        hi: 0.012,
        rnd: true,
    },
    FaceSlider {
        key: "jaw_u",
        label: "Jaw height",
        bone_l: "fb_jaw",
        bone_r: None,
        kind: FaceKind::MoveUp,
        lo: -0.012,
        hi: 0.012,
        rnd: true,
    },
    FaceSlider {
        key: "chin_s",
        label: "Chin size",
        bone_l: "bm_chin",
        bone_r: None,
        kind: FaceKind::ScaleAll,
        lo: -0.30,
        hi: 0.30,
        rnd: true,
    },
    FaceSlider {
        key: "chin_w",
        label: "Chin width",
        bone_l: "bm_chin",
        bone_r: None,
        kind: FaceKind::ScaleSide,
        lo: -0.30,
        hi: 0.30,
        rnd: true,
    },
    FaceSlider {
        key: "chin_f",
        label: "Chin forward",
        bone_l: "bm_chin",
        bone_r: None,
        kind: FaceKind::MoveFwd,
        lo: -0.012,
        hi: 0.012,
        rnd: true,
    },
    FaceSlider {
        key: "chin_u",
        label: "Chin height",
        bone_l: "bm_chin",
        bone_r: None,
        kind: FaceKind::MoveUp,
        lo: -0.012,
        hi: 0.012,
        rnd: true,
    },
    FaceSlider {
        key: "cheek_s",
        label: "Cheek fullness",
        bone_l: "bm_l_cheek",
        bone_r: Some("bm_r_cheek"),
        kind: FaceKind::ScaleAll,
        lo: -0.30,
        hi: 0.30,
        rnd: true,
    },
    FaceSlider {
        key: "cheek_o",
        label: "Cheeks out",
        bone_l: "bm_l_cheek",
        bone_r: Some("bm_r_cheek"),
        kind: FaceKind::MoveSide,
        lo: -0.010,
        hi: 0.010,
        rnd: true,
    },
    FaceSlider {
        key: "cheek_u",
        label: "Cheek height",
        bone_l: "bm_l_cheek",
        bone_r: Some("bm_r_cheek"),
        kind: FaceKind::MoveUp,
        lo: -0.010,
        hi: 0.010,
        rnd: true,
    },
    FaceSlider {
        key: "eye_s",
        label: "Eye size",
        bone_l: "fb_l_eyeball",
        bone_r: Some("fb_r_eyeball"),
        kind: FaceKind::ScaleAll,
        lo: -0.12,
        hi: FS_EYE_MAX,
        rnd: true,
    },
    FaceSlider {
        key: "eye_o",
        label: "Eyes apart",
        bone_l: "fb_l_eyeball",
        bone_r: Some("fb_r_eyeball"),
        kind: FaceKind::MoveSide,
        lo: -0.004,
        hi: 0.004,
        rnd: true,
    },
    FaceSlider {
        key: "eye_u",
        label: "Eye height",
        bone_l: "fb_l_eyeball",
        bone_r: Some("fb_r_eyeball"),
        kind: FaceKind::MoveUp,
        lo: -0.004,
        hi: 0.004,
        rnd: true,
    },
    FaceSlider {
        key: "eye_f",
        label: "Eye depth",
        bone_l: "fb_l_eyeball",
        bone_r: Some("fb_r_eyeball"),
        kind: FaceKind::MoveFwd,
        lo: -0.004,
        hi: 0.004,
        rnd: true,
    },
    FaceSlider {
        key: "iris_s",
        label: "Iris size",
        bone_l: "fb_l_iris",
        bone_r: Some("fb_r_iris"),
        kind: FaceKind::ScaleAll,
        lo: -0.25,
        hi: 0.25,
        rnd: false,
    },
    FaceSlider {
        key: "pupil_s",
        label: "Pupil size",
        bone_l: "fb_l_pupil",
        bone_r: Some("fb_r_pupil"),
        kind: FaceKind::ScaleAll,
        lo: -0.50,
        hi: 0.80,
        rnd: false,
    },
    FaceSlider {
        key: "ear_s",
        label: "Ear size",
        bone_l: "earrig_l_canal",
        bone_r: Some("earrig_r_canal"),
        kind: FaceKind::ScaleAll,
        lo: -0.25,
        hi: 0.30,
        rnd: true,
    },
    FaceSlider {
        key: "ear_o",
        label: "Ears out",
        bone_l: "earrig_l_canal",
        bone_r: Some("earrig_r_canal"),
        kind: FaceKind::MoveSide,
        lo: -0.008,
        hi: 0.008,
        rnd: true,
    },
    FaceSlider {
        key: "ear_u",
        label: "Ear height",
        bone_l: "earrig_l_canal",
        bone_r: Some("earrig_r_canal"),
        kind: FaceKind::MoveUp,
        lo: -0.008,
        hi: 0.008,
        rnd: true,
    },
    FaceSlider {
        key: "ear_lobe",
        label: "Earlobe size",
        bone_l: "earrig_l_lobe",
        bone_r: Some("earrig_r_lobe"),
        kind: FaceKind::ScaleAll,
        lo: -0.40,
        hi: 0.60,
        rnd: true,
    },
    FaceSlider {
        key: "ear_top_u",
        label: "Ear tips: height",
        bone_l: "earrig_l_top",
        bone_r: Some("earrig_r_top"),
        kind: FaceKind::MoveUp,
        lo: -0.006,
        hi: 0.008,
        rnd: true,
    },
    FaceSlider {
        key: "ear_top_o",
        label: "Ear tips: out",
        bone_l: "earrig_l_top",
        bone_r: Some("earrig_r_top"),
        kind: FaceKind::MoveSide,
        lo: -0.006,
        hi: 0.008,
        rnd: true,
    },
    FaceSlider {
        key: "teeth_s",
        label: "Teeth size",
        bone_l: "fb_teeth_root_top",
        bone_r: Some("fb_teeth_root_bot"),
        kind: FaceKind::ScaleAll,
        lo: -0.12,
        hi: 0.15,
        rnd: false,
    },
    FaceSlider {
        key: "occ",
        label: "Back of the head",
        bone_l: "bm_occipitalis",
        bone_r: None,
        kind: FaceKind::MoveBack,
        lo: -0.010,
        hi: 0.012,
        rnd: true,
    },
    FaceSlider {
        key: "throat",
        label: "Throat (Adam's apple)",
        bone_l: "bm_throat2",
        bone_r: None,
        kind: FaceKind::MoveFwd,
        lo: -0.008,
        hi: 0.010,
        rnd: true,
    },
    FaceSlider {
        key: "neck_w",
        label: "Neck sides",
        bone_l: "bm_l_mastoid2",
        bone_r: Some("bm_r_mastoid2"),
        kind: FaceKind::MoveSide,
        lo: -0.008,
        hi: 0.010,
        rnd: true,
    },
];

#[derive(Clone, PartialEq, Debug)]
pub struct Profile {
    pub size: f32,
    pub arm_length_cm: f32,
    pub body: [f32; 36],
    pub face: [f32; 30],
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            size: 0.0,
            arm_length_cm: 0.0,
            body: [0.0; 36],
            face: [0.0; 30],
        }
    }
}

impl Profile {
    pub fn clamp(&mut self) {
        self.size = if self.size <= 0.0 || !self.size.is_finite() {
            0.0
        } else {
            self.size.clamp(SIZE_MIN, SIZE_MAX)
        };
        self.arm_length_cm = if self.arm_length_cm.is_finite() {
            self.arm_length_cm.clamp(0.0, ARM_LENGTH_MAX_CM)
        } else {
            0.0
        };
        for v in &mut self.body {
            *v = if v.is_finite() {
                v.clamp(CTL_MIN, CTL_MAX)
            } else {
                0.0
            };
        }
        for (v, ctl) in self.face.iter_mut().zip(FACE_SLIDERS.iter()) {
            *v = if v.is_finite() {
                v.clamp(ctl.lo, ctl.hi)
            } else {
                0.0
            };
        }
    }

    pub fn has_any_face(&self) -> bool {
        self.face.iter().any(|&v| v.abs() > 1e-6)
    }

    pub fn has_any_body(&self) -> bool {
        self.size > 0.0 || self.arm_length_cm > 1e-4 || self.body.iter().any(|&v| v.abs() > 1e-4)
    }
}

#[derive(Clone, Debug)]
pub struct EditorState {
    pub active: Profile,
    pub slots: [Option<Profile>; PRESET_SLOTS],
    pub comparing: bool,
    pub dirty_apply: bool,
    pub dirty_save: bool,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            active: Profile::default(),
            slots: Default::default(),
            comparing: false,
            dirty_apply: false,
            dirty_save: false,
        }
    }
}

impl EditorState {
    pub fn set_size(&mut self, v: f32) {
        self.active.size = if v <= 0.0 || !v.is_finite() {
            0.0
        } else {
            v.clamp(SIZE_MIN, SIZE_MAX)
        };
        self.dirty_apply = true;
        self.dirty_save = true;
    }

    pub fn set_arm_length(&mut self, v: f32) {
        self.active.arm_length_cm = if v.is_finite() {
            v.clamp(0.0, ARM_LENGTH_MAX_CM)
        } else {
            0.0
        };
        self.dirty_apply = true;
        self.dirty_save = true;
    }

    pub fn set_body(&mut self, idx: usize, v: f32) {
        if let Some(slot) = self.active.body.get_mut(idx) {
            *slot = if v.is_finite() {
                v.clamp(CTL_MIN, CTL_MAX)
            } else {
                0.0
            };
            self.dirty_apply = true;
            self.dirty_save = true;
        }
    }

    pub fn set_face(&mut self, idx: usize, v: f32) {
        if let (Some(slot), Some(ctl)) = (self.active.face.get_mut(idx), FACE_SLIDERS.get(idx)) {
            *slot = if v.is_finite() {
                v.clamp(ctl.lo, ctl.hi)
            } else {
                0.0
            };
            self.dirty_apply = true;
            self.dirty_save = true;
        }
    }

    pub fn macro_fat(&self) -> f32 {
        let mut sum = 0.0f32;
        let mut n = 0usize;
        for (i, s) in BODY_SLIDERS.iter().enumerate() {
            if s.is_fat {
                sum += self.active.body[i];
                n += 1;
            }
        }
        if n == 0 { 0.0 } else { sum / n as f32 }
    }

    pub fn set_macro_fat(&mut self, v: f32) {
        let v = if v.is_finite() {
            v.clamp(CTL_MIN, CTL_MAX)
        } else {
            0.0
        };
        for (i, s) in BODY_SLIDERS.iter().enumerate() {
            if s.is_fat {
                self.active.body[i] = v;
            }
        }
        self.dirty_apply = true;
        self.dirty_save = true;
    }

    pub fn macro_muscle(&self) -> f32 {
        let mut sum = 0.0f32;
        let mut n = 0usize;
        for (i, s) in BODY_SLIDERS.iter().enumerate() {
            if s.is_muscle {
                sum += self.active.body[i];
                n += 1;
            }
        }
        if n == 0 { 0.0 } else { sum / n as f32 }
    }

    pub fn set_macro_muscle(&mut self, v: f32) {
        let v = if v.is_finite() {
            v.clamp(CTL_MIN, CTL_MAX)
        } else {
            0.0
        };
        for (i, s) in BODY_SLIDERS.iter().enumerate() {
            if s.is_muscle {
                self.active.body[i] = v;
            }
        }
        self.dirty_apply = true;
        self.dirty_save = true;
    }

    pub fn toggle_compare(&mut self) -> bool {
        self.comparing = !self.comparing;
        self.dirty_apply = true;
        self.comparing
    }

    pub fn reset_body(&mut self) {
        self.active.size = 0.0;
        self.active.arm_length_cm = 0.0;
        self.active.body = [0.0; 36];
        self.dirty_apply = true;
        self.dirty_save = true;
    }

    pub fn reset_face(&mut self) {
        self.active.face = [0.0; 30];
        self.dirty_apply = true;
        self.dirty_save = true;
    }

    pub fn reset_all(&mut self) {
        self.active = Profile::default();
        self.comparing = false;
        self.dirty_apply = true;
        self.dirty_save = true;
    }

    pub fn randomize_body(&mut self, mut seed: u64) {
        let mut next = || -> f32 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let frac = ((seed >> 33) as f32) / (u32::MAX as f32 / 2.0);
            frac.clamp(0.0, 1.0)
        };
        for i in 0..self.active.body.len() {
            let v = -0.35 + next() * 0.90;
            self.active.body[i] = ((v * 20.0).round() / 20.0).clamp(CTL_MIN, CTL_MAX);
        }
        let sz = SIZE_MIN + next() * (1.12 - SIZE_MIN);
        self.active.size = ((sz * 100.0).round() / 100.0).clamp(SIZE_MIN, SIZE_MAX);
        self.dirty_apply = true;
        self.dirty_save = true;
    }

    pub fn randomize_face(&mut self, mut seed: u64) {
        let mut next = || -> f32 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let frac = ((seed >> 33) as f32) / (u32::MAX as f32 / 2.0);
            frac.clamp(0.0, 1.0)
        };
        for (i, ctl) in FACE_SLIDERS.iter().enumerate() {
            if ctl.rnd {
                let v = (ctl.lo + next() * (ctl.hi - ctl.lo)) * 0.6;
                self.active.face[i] = v.clamp(ctl.lo, ctl.hi);
            }
        }
        self.dirty_apply = true;
        self.dirty_save = true;
    }

    pub fn save_slot(&mut self, slot: usize) -> bool {
        if slot >= PRESET_SLOTS {
            return false;
        }
        self.slots[slot] = Some(self.active.clone());
        self.dirty_save = true;
        true
    }

    pub fn load_slot(&mut self, slot: usize) -> bool {
        let Some(Some(p)) = self.slots.get(slot) else {
            return false;
        };
        self.active = p.clone();
        self.active.clamp();
        self.comparing = false;
        self.dirty_apply = true;
        self.dirty_save = true;
        true
    }

    pub fn serialize(&self) -> String {
        let mut out = String::from("# Vidi Vice character editor (Modmee / Chiev VI port)\n");
        write_profile(&mut out, "active", &self.active);
        for (i, slot) in self.slots.iter().enumerate() {
            if let Some(p) = slot {
                write_profile(&mut out, &format!("slot{}", i + 1), p);
            }
        }
        out
    }

    pub fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            let Ok(num) = v.parse::<f32>() else { continue };
            if !num.is_finite() {
                continue;
            }
            let (target, key) = if let Some(rest) = k.strip_prefix("active.") {
                (&mut s.active, rest)
            } else if let Some(rest) = k.strip_prefix("slot")
                && let Some((idx_s, key)) = rest.split_once('.')
                && let Ok(idx) = idx_s.parse::<usize>()
                && (1..=PRESET_SLOTS).contains(&idx)
            {
                (s.slots[idx - 1].get_or_insert_with(Profile::default), key)
            } else {
                continue;
            };
            if key == "size" {
                target.size = num;
            } else if key == "arm_length_cm" {
                target.arm_length_cm = num;
            } else if let Some(bi) = BODY_SLIDERS.iter().position(|b| b.key == key) {
                target.body[bi] = num;
            } else if let Some(fi) = FACE_SLIDERS.iter().position(|f| f.key == key) {
                target.face[fi] = num;
            }
        }
        s.active.clamp();
        for p in s.slots.iter_mut().flatten() {
            p.clamp();
        }
        s
    }
}

fn write_profile(out: &mut String, prefix: &str, p: &Profile) {
    if p.size > 0.0 {
        out.push_str(&format!("{prefix}.size={:.4}\n", p.size));
    }
    if p.arm_length_cm > 0.0 {
        out.push_str(&format!("{prefix}.arm_length_cm={:.2}\n", p.arm_length_cm));
    }
    for (i, ctl) in BODY_SLIDERS.iter().enumerate() {
        if p.body[i].abs() > 1e-4 {
            out.push_str(&format!("{prefix}.{}={:.4}\n", ctl.key, p.body[i]));
        }
    }
    for (i, ctl) in FACE_SLIDERS.iter().enumerate() {
        if p.face[i].abs() > 1e-6 {
            out.push_str(&format!("{prefix}.{}={:.6}\n", ctl.key, p.face[i]));
        }
    }
}

/// Maps a paired or single body slider value to `(more_id, more_val)` and optional `(less_id, less_val)`.
pub fn map_body_slider(s: &BodySlider, value: f32) -> ((u32, f32), Option<(u32, f32)>) {
    let v = if value.is_finite() {
        value.clamp(CTL_MIN, CTL_MAX)
    } else {
        0.0
    };
    if let Some(less_id) = s.less_id {
        if v >= 0.0 {
            ((s.more_id, v), Some((less_id, 0.0)))
        } else {
            ((s.more_id, 0.0), Some((less_id, -v)))
        }
    } else {
        ((s.more_id, v), None)
    }
}

/// Computes absolute MetaPed DOF targets relative to the ped's baseline values.
pub fn apply_to_baseline(
    base_m: f32,
    base_l: f32,
    slider: &BodySlider,
    value: f32,
) -> ((u32, f32), Option<(u32, f32)>) {
    let ((m_id, m_off), less) = map_body_slider(slider, value);
    let m_target = (base_m + m_off).clamp(CTL_MIN, CTL_MAX);
    let l_target = less.map(|(l_id, l_off)| (l_id, (base_l + l_off).clamp(CTL_MIN, CTL_MAX)));
    ((m_id, m_target), l_target)
}

static STATE: Mutex<EditorState> = Mutex::new(EditorState {
    active: Profile {
        size: 0.0,
        arm_length_cm: 0.0,
        body: [0.0; 36],
        face: [0.0; 30],
    },
    slots: [None, None, None, None, None],
    comparing: false,
    dirty_apply: false,
    dirty_save: false,
});

struct Runtime {
    last_ped: u64,
    orig_w: Option<(u64, f32)>,
    base_dofs: Option<HashMap<u32, f32>>,
    last_save: Option<std::time::Instant>,
}

static RUNTIME: Mutex<Runtime> = Mutex::new(Runtime {
    last_ped: 0,
    orig_w: None,
    base_dofs: None,
    last_save: None,
});

// ---- Menu helpers -------------------------------------------------------------------------------

pub fn size_label() -> String {
    let sz = STATE.lock().unwrap().active.size;
    if sz <= 0.0 {
        "game".into()
    } else {
        format!("{sz:.2}")
    }
}

pub fn size_slider() -> (Option<usize>, usize) {
    let sz = STATE.lock().unwrap().active.size;
    let steps = ((SIZE_MAX - SIZE_MIN) / SIZE_STEP).round() as usize + 1;
    let pos = if sz <= 0.0 {
        0
    } else {
        (((sz - SIZE_MIN) / SIZE_STEP).round() as usize + 1).min(steps)
    };
    (Some(pos), steps + 1)
}

pub fn step_arm_length(right: bool) -> String {
    let mut st = STATE.lock().unwrap();
    let change = if right {
        ARM_LENGTH_STEP_CM
    } else {
        -ARM_LENGTH_STEP_CM
    };
    let next = (st.active.arm_length_cm + change).clamp(0.0, ARM_LENGTH_MAX_CM);
    st.set_arm_length(next);
    format!("{}: {next:.1} cm", crate::lang::tr("Arm length"))
}

pub fn arm_length_label() -> String {
    format!("{:.1} cm", STATE.lock().unwrap().active.arm_length_cm)
}

pub fn arm_length_slider() -> (Option<usize>, usize) {
    let value = STATE.lock().unwrap().active.arm_length_cm;
    let steps = (ARM_LENGTH_MAX_CM / ARM_LENGTH_STEP_CM).round() as usize;
    (
        Some(
            (value / ARM_LENGTH_STEP_CM)
                .round()
                .clamp(0.0, steps as f32) as usize,
        ),
        steps + 1,
    )
}

pub fn step_size(right: bool) -> String {
    let mut st = STATE.lock().unwrap();
    let cur = st.active.size;
    let next = if right {
        if cur <= 0.0 {
            SIZE_MIN
        } else if cur + SIZE_STEP > SIZE_MAX + 1e-4 {
            0.0
        } else {
            (cur + SIZE_STEP).min(SIZE_MAX)
        }
    } else if cur <= 0.0 {
        SIZE_MAX
    } else if cur - SIZE_STEP < SIZE_MIN - 1e-4 {
        0.0
    } else {
        (cur - SIZE_STEP).max(SIZE_MIN)
    };
    st.set_size(next);
    if next <= 0.0 {
        "Body size: game".into()
    } else {
        format!("Body size: {next:.2}")
    }
}

pub fn reset_size() -> String {
    STATE.lock().unwrap().set_size(0.0);
    "Body size: game".into()
}

pub fn macro_fat_slider() -> (Option<usize>, usize) {
    frac_slider(
        STATE.lock().unwrap().macro_fat(),
        CTL_MIN,
        CTL_MAX,
        CTL_STEP,
    )
}

pub fn macro_muscle_slider() -> (Option<usize>, usize) {
    frac_slider(
        STATE.lock().unwrap().macro_muscle(),
        CTL_MIN,
        CTL_MAX,
        CTL_STEP,
    )
}

pub fn macro_fat_label() -> String {
    format!("{:+.1}", STATE.lock().unwrap().macro_fat())
}

pub fn macro_muscle_label() -> String {
    format!("{:+.1}", STATE.lock().unwrap().macro_muscle())
}

pub fn step_macro_fat(right: bool) -> String {
    let mut st = STATE.lock().unwrap();
    let next = step_range(st.macro_fat(), CTL_MIN, CTL_MAX, CTL_STEP, right);
    st.set_macro_fat(next);
    format!("Overall body fat: {next:+.1}")
}

pub fn step_macro_muscle(right: bool) -> String {
    let mut st = STATE.lock().unwrap();
    let next = step_range(st.macro_muscle(), CTL_MIN, CTL_MAX, CTL_STEP, right);
    st.set_macro_muscle(next);
    format!("Overall muscle: {next:+.1}")
}

pub fn reset_macro_fat() -> String {
    STATE.lock().unwrap().set_macro_fat(0.0);
    "Overall body fat: 0.0".into()
}

pub fn reset_macro_muscle() -> String {
    STATE.lock().unwrap().set_macro_muscle(0.0);
    "Overall muscle: 0.0".into()
}

pub fn body_label(idx: usize) -> String {
    let v = STATE
        .lock()
        .unwrap()
        .active
        .body
        .get(idx)
        .copied()
        .unwrap_or(0.0);
    format!("{v:+.1}")
}

pub fn body_slider(idx: usize) -> (Option<usize>, usize) {
    let v = STATE
        .lock()
        .unwrap()
        .active
        .body
        .get(idx)
        .copied()
        .unwrap_or(0.0);
    frac_slider(v, CTL_MIN, CTL_MAX, CTL_STEP)
}

pub fn step_body(idx: usize, right: bool) -> String {
    let mut st = STATE.lock().unwrap();
    let cur = st.active.body.get(idx).copied().unwrap_or(0.0);
    let next = step_range(cur, CTL_MIN, CTL_MAX, CTL_STEP, right);
    st.set_body(idx, next);
    let name = BODY_SLIDERS.get(idx).map_or("Body", |s| s.label);
    format!("{name}: {next:+.1}")
}

pub fn reset_body_one(idx: usize) -> String {
    STATE.lock().unwrap().set_body(idx, 0.0);
    let name = BODY_SLIDERS.get(idx).map_or("Body", |s| s.label);
    format!("{name}: 0.0")
}

pub fn face_label(idx: usize) -> String {
    let Some(ctl) = FACE_SLIDERS.get(idx) else {
        return "0".into();
    };
    let v = STATE
        .lock()
        .unwrap()
        .active
        .face
        .get(idx)
        .copied()
        .unwrap_or(0.0);
    let pct = if v >= 0.0 && ctl.hi > 0.0 {
        (v / ctl.hi) * 100.0
    } else if v < 0.0 && ctl.lo < 0.0 {
        -(v / ctl.lo) * 100.0
    } else {
        0.0
    };
    format!("{:+.0}%", pct.round())
}

pub fn face_slider(idx: usize) -> (Option<usize>, usize) {
    let Some(ctl) = FACE_SLIDERS.get(idx) else {
        return (Some(0), 21);
    };
    let v = STATE
        .lock()
        .unwrap()
        .active
        .face
        .get(idx)
        .copied()
        .unwrap_or(0.0);
    let span = (ctl.hi - ctl.lo).max(1e-6);
    let pos = (((v - ctl.lo) / span) * 20.0).round().clamp(0.0, 20.0) as usize;
    (Some(pos), 21)
}

pub fn step_face(idx: usize, right: bool) -> String {
    let Some(ctl) = FACE_SLIDERS.get(idx) else {
        return String::new();
    };
    let mut st = STATE.lock().unwrap();
    let cur = st.active.face.get(idx).copied().unwrap_or(0.0);
    let step = (ctl.hi - ctl.lo) / 20.0;
    let next = (cur + if right { step } else { -step }).clamp(ctl.lo, ctl.hi);
    let next = if next.abs() < step * 0.4 { 0.0 } else { next };
    st.set_face(idx, next);
    format!("{}: {}", ctl.label, face_label_of(ctl, next))
}

pub fn reset_face_one(idx: usize) -> String {
    STATE.lock().unwrap().set_face(idx, 0.0);
    let name = FACE_SLIDERS.get(idx).map_or("Face", |s| s.label);
    format!("{name}: 0%")
}

fn face_label_of(ctl: &FaceSlider, v: f32) -> String {
    let pct = if v >= 0.0 && ctl.hi > 0.0 {
        (v / ctl.hi) * 100.0
    } else if v < 0.0 && ctl.lo < 0.0 {
        -(v / ctl.lo) * 100.0
    } else {
        0.0
    };
    format!("{:+.0}%", pct.round())
}

pub fn is_comparing() -> bool {
    STATE.lock().unwrap().comparing
}

pub fn toggle_compare() -> String {
    let on = STATE.lock().unwrap().toggle_compare();
    if on {
        "Compare: showing original".into()
    } else {
        "Compare: showing edits".into()
    }
}

pub fn randomize_body() -> String {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0x55aa, |d| d.as_nanos() as u64);
    STATE.lock().unwrap().randomize_body(seed);
    "Body randomized".into()
}

pub fn randomize_face() -> String {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0xaa55, |d| d.as_nanos() as u64);
    STATE.lock().unwrap().randomize_face(seed);
    "Face randomized".into()
}

pub fn reset_body() -> String {
    STATE.lock().unwrap().reset_body();
    "Body sliders reset".into()
}

pub fn reset_face() -> String {
    STATE.lock().unwrap().reset_face();
    "Face sculpt reset".into()
}

pub fn reset_all() -> String {
    STATE.lock().unwrap().reset_all();
    "All character edits reset".into()
}

pub fn slot_has_data(slot: usize) -> bool {
    STATE
        .lock()
        .unwrap()
        .slots
        .get(slot)
        .is_some_and(Option::is_some)
}

pub fn save_slot(slot: usize) -> String {
    if STATE.lock().unwrap().save_slot(slot) {
        format!("Saved to preset {}", slot + 1)
    } else {
        "Invalid slot".into()
    }
}

pub fn load_slot(slot: usize) -> String {
    if STATE.lock().unwrap().load_slot(slot) {
        format!("Loaded preset {}", slot + 1)
    } else {
        format!("Preset {} is empty", slot + 1)
    }
}

fn frac_slider(v: f32, lo: f32, hi: f32, step: f32) -> (Option<usize>, usize) {
    let count = ((hi - lo) / step).round() as usize + 1;
    let pos = (((v - lo) / step).round() as usize).min(count - 1);
    (Some(pos), count)
}

fn step_range(cur: f32, lo: f32, hi: f32, step: f32, right: bool) -> f32 {
    let next = (cur + if right { step } else { -step }).clamp(lo, hi);
    let rounded = (next / step).round() * step;
    if rounded.abs() < 1e-4 {
        0.0
    } else {
        rounded.clamp(lo, hi)
    }
}

// ---- Persistence --------------------------------------------------------------------------------

pub fn load() {
    let Some(path) = crate::log::beside("character_editor.txt") else {
        return;
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let parsed = EditorState::parse(&text);
    let mut st = STATE.lock().unwrap();
    *st = parsed;
    st.dirty_apply = st.active.has_any_body() || st.active.has_any_face();
    log!("character-editor: loaded {}", path.display());
}

fn save_if_due() {
    let mut st = STATE.lock().unwrap();
    if !st.dirty_save {
        return;
    }
    let mut rt = RUNTIME.lock().unwrap();
    let now = std::time::Instant::now();
    if rt
        .last_save
        .is_some_and(|t| now.duration_since(t) < std::time::Duration::from_secs(1))
    {
        return;
    }
    let Some(path) = crate::log::beside("character_editor.txt") else {
        return;
    };
    let text = st.serialize();
    if std::fs::write(&path, text).is_err() {
        log!("character-editor: could not write {}", path.display());
    }
    st.dirty_save = false;
    rt.last_save = Some(now);
}

// ---- Game engine integration (build 1.0.2.1, byte-checked) --------------------------------------

fn site_ok(base: u64, rva: u64, expect: &[u8]) -> bool {
    read_bytes(base + rva, expect.len()).is_some_and(|b| b == expect)
}

fn slot_of(obj: u64, t: u8) -> Option<u64> {
    for k in 0..6u64 {
        let s: u8 = read(obj + 0x18 + u64::from(t) * 6 + k)?;
        if s != 0x1E {
            let v: u64 = read(obj + 0xA0 + u64::from(s) * 8)?;
            return ptr_ok(v).then_some(v);
        }
    }
    None
}

fn store_of(base: u64, ped: u64) -> Option<u64> {
    if !site_ok(base, RVA_ENTITY_FROM_ID, &EXPECT_ENTITY_FROM_ID) {
        return None;
    }
    let eid: u32 = read(ped + 0x9C)?;
    let from_id: unsafe extern "system" fn(u32) -> u64 =
        unsafe { std::mem::transmute(base + RVA_ENTITY_FROM_ID) };
    let ent = unsafe { from_id(eid) };
    if !ptr_ok(ent) {
        return None;
    }
    let t3: u8 = read(base + RVA_TYPE3)?;
    let t1: u8 = read(base + RVA_TYPE1)?;
    let t2: u8 = read(base + RVA_TYPE2)?;
    let x = slot_of(ent, t3)?;
    let obj: u64 = read(x + 8).filter(|&p| ptr_ok(p))?;
    let a = slot_of(obj, t1)?;
    let c: u64 = read(a + 0x18).filter(|&p| ptr_ok(p))?;
    let i: u8 = read(c + 0xC0 + u64::from(t2))?;
    if i == 0xFF {
        return None;
    }
    read::<u64>(c + 0x10 + u64::from(i) * 8).filter(|&p| ptr_ok(p))
}

fn dofs_of(store: u64) -> Vec<(u32, f32)> {
    let list: u64 = read(store + 0x20).unwrap_or(0);
    let n: u32 = read(store + 0x50).unwrap_or(0);
    let frame: u64 = read(store + 0x68).unwrap_or(0);
    if !ptr_ok(list) || n == 0 || n > 50_000 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for k in 0..u64::from(n) {
        let Some(id) = read::<u32>(list + k * 12) else {
            break;
        };
        let Some(ty) = read::<u32>(list + k * 12 + 4) else {
            break;
        };
        let Some(slot) = read::<u16>(list + k * 12 + 0xA) else {
            break;
        };
        if ty == DOF_BODY && !FORBIDDEN_IDS.contains(&id) {
            let base_val = if ptr_ok(frame) {
                read::<f32>(frame + u64::from(slot) * 4)
                    .filter(|v| v.is_finite())
                    .unwrap_or(0.0)
            } else {
                0.0
            };
            out.push((id, base_val));
        }
    }
    out
}

fn apply_body_dofs(base: u64, ped: u64, profile: &Profile) {
    if !site_ok(base, RVA_SET_FLOAT_PARAM, &EXPECT_SET_FLOAT_PARAM) {
        return;
    }
    let Some(store) = store_of(base, ped) else {
        return;
    };
    let available = dofs_of(store);
    if available.is_empty() {
        return;
    }
    let base_map = {
        let mut rt = RUNTIME.lock().unwrap();
        if rt.base_dofs.is_none() {
            let mut m = HashMap::with_capacity(available.len());
            for &(id, val) in &available {
                m.insert(id, val);
            }
            rt.base_dofs = Some(m);
        }
        rt.base_dofs.clone().unwrap_or_default()
    };
    let set_param: unsafe extern "system" fn(u64, u32, f32) =
        unsafe { std::mem::transmute(base + RVA_SET_FLOAT_PARAM) };
    for (i, slider) in BODY_SLIDERS.iter().enumerate() {
        let base_m = base_map.get(&slider.more_id).copied().unwrap_or(0.0);
        let base_l = slider
            .less_id
            .and_then(|id| base_map.get(&id).copied())
            .unwrap_or(0.0);
        let ((m_id, m_val), less) = apply_to_baseline(base_m, base_l, slider, profile.body[i]);
        if base_map.contains_key(&m_id) {
            unsafe { set_param(store, m_id, m_val) };
        }
        if let Some((l_id, l_val)) = less
            && base_map.contains_key(&l_id)
        {
            unsafe { set_param(store, l_id, l_val) };
        }
    }
}

fn write_f32(at: u64, v: f32) -> bool {
    if !ptr_ok(at) || !v.is_finite() {
        return false;
    }
    unsafe {
        std::ptr::write_volatile(at as *mut f32, v);
    }
    true
}

fn frame_set(ped: u64, want: f32) -> Option<f32> {
    let pm: [f32; 16] = read(ped + 0x40)?;
    let oa: u64 = read(ped + 0x28).unwrap_or(0);
    let ob: u64 = read(ped + 0x38).unwrap_or(0);
    let mats = [
        Some(ped + 0x40),
        ptr_ok(oa).then_some(oa + 0x160),
        ptr_ok(oa).then_some(oa + 0x1E0),
        ptr_ok(ob).then_some(ob + 0x50),
    ];
    let mut orig_w1 = None;
    for (k, mat) in mats.into_iter().enumerate() {
        let Some(addr) = mat else { continue };
        let Some(m) = read::<[f32; 16]>(addr) else {
            continue;
        };
        let (w1, w2) = (m[7], m[11]);
        if !w1.is_finite()
            || !w2.is_finite()
            || w1.abs() > 0.3
            || w2.abs() > 0.3
            || (w1 - w2).abs() > 1e-5
        {
            continue;
        }
        if (m[12] - pm[12]).abs() > 1.0
            || (m[13] - pm[13]).abs() > 1.0
            || (m[14] - pm[14]).abs() > 1.0
        {
            continue;
        }
        if k == 0 {
            orig_w1 = Some(w1);
        }
        if (w1 - want).abs() >= 1e-5 {
            let _ = write_f32(addr + 0x1C, want);
            let _ = write_f32(addr + 0x2C, want);
        }
    }
    orig_w1
}

// ---- Face sculpt skeleton pose detour (lock-free double buffer) ---------------------------------

#[derive(Clone, Copy)]
struct FsEnt {
    slot: i32,
    axial_m: f32,
    t: [f32; 3],
    s: [f32; 3],
    lt: [f32; 3],
    bt: [f32; 3],
    ls: [f32; 3],
    bs: [f32; 3],
    seen: bool,
}

impl Default for FsEnt {
    fn default() -> Self {
        Self {
            slot: -1,
            axial_m: 0.0,
            t: [0.0; 3],
            s: [1.0; 3],
            lt: [0.0; 3],
            bt: [0.0; 3],
            ls: [0.0; 3],
            bs: [1.0; 3],
            seen: false,
        }
    }
}

struct FsSet {
    skel: u64,
    slots: i32,
    n: usize,
    e: [FsEnt; 64],
}

static FS_LIVE: Mutex<Option<FsSet>> = Mutex::new(None);
static POSE_HOOK_AT: AtomicU64 = AtomicU64::new(0);
static POSE_GATEWAY: AtomicU64 = AtomicU64::new(0);
static POSE_IN_FLIGHT: AtomicUsize = AtomicUsize::new(0);
static SKEL_UPDATE_ADDR: AtomicU64 = AtomicU64::new(0);
static POSE_HOOK_FAILED: AtomicBool = AtomicBool::new(false);

fn pose_stub(detour: u64, back: u64) -> Vec<u8> {
    let mut c = vec![0x48, 0xb8];
    c.extend(detour.to_le_bytes());
    c.extend([0xff, 0xe0, 0xcc, 0xcc, 0xcc, 0xcc]);
    c.extend(&EXPECT_SKEL_POSE.to_le_bytes()[..6]);
    c.extend([0xff, 0x25, 0, 0, 0, 0]);
    c.extend(back.to_le_bytes());
    c
}

extern "system" fn pose_detour(skel: u64, a2: u64, a3: u64, a4: u64) -> u64 {
    POSE_IN_FLIGHT.fetch_add(1, Ordering::SeqCst);
    let original: extern "system" fn(u64, u64, u64, u64) -> u64 =
        unsafe { std::mem::transmute(POSE_GATEWAY.load(Ordering::SeqCst) as usize) };
    let r = original(skel, a2, a3, a4);
    crate::guard("face sculpt pose", || apply_face_pose(skel));
    POSE_IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
    r
}

fn axial_arm_translation(base: [f32; 3], extension_m: f32, offset: [f32; 3]) -> [f32; 3] {
    let length = (base[0] * base[0] + base[1] * base[1] + base[2] * base[2]).sqrt();
    let scale = if extension_m > 0.0 && length.is_finite() && length > 1e-4 {
        1.0 + extension_m / length
    } else {
        1.0
    };
    [
        base[0] * scale + offset[0],
        base[1] * scale + offset[1],
        base[2] * scale + offset[2],
    ]
}

fn apply_face_pose(skel: u64) {
    let Ok(mut guard) = FS_LIVE.try_lock() else {
        return;
    };
    let Some(set) = guard.as_mut() else { return };
    if set.skel != skel || !ptr_ok(skel) {
        return;
    }
    let Some(buf) = read::<u64>(skel).filter(|&p| ptr_ok(p)) else {
        return;
    };
    let Some(n) = read::<i32>(skel + 0x1D8) else {
        return;
    };
    if n != set.slots || n <= 0 {
        return;
    }
    for e in &mut set.e[..set.n] {
        if e.slot < 0 || e.slot >= n {
            continue;
        }
        let d = (buf + (e.slot as u64) * 48) as *mut f32;
        unsafe {
            if !e.seen || *d.add(4) != e.lt[0] || *d.add(5) != e.lt[1] || *d.add(6) != e.lt[2] {
                e.bt = [*d.add(4), *d.add(5), *d.add(6)];
            }
            if !e.seen || *d.add(8) != e.ls[0] || *d.add(9) != e.ls[1] || *d.add(10) != e.ls[2] {
                e.bs = [*d.add(8), *d.add(9), *d.add(10)];
            }
            let nt = axial_arm_translation(e.bt, e.axial_m, e.t);
            let ns = [e.bs[0] * e.s[0], e.bs[1] * e.s[1], e.bs[2] * e.s[2]];
            if !(nt[0] + nt[1] + nt[2] + ns[0] + ns[1] + ns[2]).is_finite() {
                continue;
            }
            *d.add(4) = nt[0];
            *d.add(5) = nt[1];
            *d.add(6) = nt[2];
            *d.add(8) = ns[0];
            *d.add(9) = ns[1];
            *d.add(10) = ns[2];
            e.lt = nt;
            e.ls = ns;
            e.seen = true;
        }
    }
    let upd = SKEL_UPDATE_ADDR.load(Ordering::Acquire);
    if upd != 0 {
        let f: unsafe extern "system" fn(u64) = unsafe { std::mem::transmute(upd as usize) };
        unsafe { f(skel) };
    }
}

fn ensure_pose_hook(g: &Game) {
    if POSE_HOOK_AT.load(Ordering::SeqCst) != 0 || POSE_HOOK_FAILED.load(Ordering::Relaxed) {
        return;
    }
    if !site_ok(g.base, RVA_SKEL_UPDATE, &EXPECT_SKEL_UPDATE) {
        POSE_HOOK_FAILED.store(true, Ordering::Relaxed);
        log!("character-editor: skeleton update prologue mismatch; face sculpt disabled");
        return;
    }
    SKEL_UPDATE_ADDR.store(g.base + RVA_SKEL_UPDATE, Ordering::Release);
    let site = g.base + RVA_SKEL_POSE;
    let ok = crate::vmhook::patch_with(
        site,
        EXPECT_SKEL_POSE,
        |t, back| {
            POSE_GATEWAY.store(t + 16, Ordering::SeqCst);
            pose_stub(
                pose_detour as extern "system" fn(u64, u64, u64, u64) -> u64 as usize as u64,
                back,
            )
        },
        1,
    );
    if ok {
        POSE_HOOK_AT.store(site, Ordering::SeqCst);
        log!("character-editor: face sculpt pose hook installed");
    } else {
        POSE_HOOK_FAILED.store(true, Ordering::Relaxed);
        log!("character-editor: face sculpt pose hook failed");
    }
}

fn accumulate_arm_entry(entries: &mut Vec<FsEnt>, slot: i32, extension_m: f32) {
    if let Some(existing) = entries.iter_mut().find(|entry| entry.slot == slot) {
        existing.axial_m = existing.axial_m.max(extension_m);
        return;
    }
    if entries.len() < 64 {
        entries.push(FsEnt {
            slot,
            axial_m: extension_m,
            ..Default::default()
        });
    }
}

fn accumulate_face_entry(
    entries: &mut Vec<FsEnt>,
    slot: i32,
    kind: FaceKind,
    side_idx: usize,
    v: f32,
) {
    let ent = if let Some(existing) = entries.iter_mut().find(|e| e.slot == slot) {
        existing
    } else {
        if entries.len() >= 64 {
            return;
        }
        entries.push(FsEnt {
            slot,
            ..Default::default()
        });
        entries.last_mut().unwrap()
    };
    match kind {
        FaceKind::ScaleSide => ent.s[0] *= (1.0 + v).max(0.2),
        FaceKind::ScaleUp => ent.s[1] *= (1.0 + v).max(0.2),
        FaceKind::ScaleFwd => ent.s[2] *= (1.0 + v).max(0.2),
        FaceKind::ScaleAll => {
            let s = (1.0 + v).max(0.2);
            ent.s[0] *= s;
            ent.s[1] *= s;
            ent.s[2] *= s;
        }
        FaceKind::MoveSide => {
            let sign = if side_idx == 1 { -1.0 } else { 1.0 };
            ent.t[0] += v * sign;
        }
        FaceKind::MoveUp => ent.t[1] += v,
        FaceKind::MoveFwd => ent.t[2] += v,
        FaceKind::MoveBack => ent.t[2] -= v,
    }
}

fn bind_face_sculpt(g: &Game, ped: u64, profile: &Profile) {
    if !profile.has_any_face() && profile.arm_length_cm <= 0.0 {
        *FS_LIVE.lock().unwrap() = None;
        return;
    }
    ensure_pose_hook(g);
    if POSE_HOOK_AT.load(Ordering::SeqCst) == 0 {
        return;
    }
    if !site_ok(g.base, RVA_BONE_ID_TO_IDX, &EXPECT_BONE_ID_TO_IDX) {
        return;
    }
    let Some(vt) = read::<u64>(ped).filter(|&p| ptr_ok(p)) else {
        return;
    };
    let Some(get_skel) = read::<u64>(vt + 0xA8).filter(|&p| ptr_ok(p)) else {
        return;
    };
    let getter: unsafe extern "system" fn(u64) -> u64 =
        unsafe { std::mem::transmute(get_skel as usize) };
    let skel = unsafe { getter(ped) };
    if !ptr_ok(skel) {
        return;
    }
    let Some(buf) = read::<u64>(skel).filter(|&p| ptr_ok(p)) else {
        return;
    };
    let Some(count) = read::<u32>(skel + 0x1D4) else {
        return;
    };
    let Some(slots) = read::<i32>(skel + 0x1D8) else {
        return;
    };
    if slots <= 0 || slots > 2048 || count == 0 || count > 4096 {
        return;
    }
    let slot_tab = buf + (2 * slots as u64 + 1) * 48;
    let bone_idx = |name: &str| -> i32 {
        let mut ix = -1i32;
        let f: unsafe extern "system" fn(u64, u32, *mut i32) -> bool =
            unsafe { std::mem::transmute((g.base + RVA_BONE_ID_TO_IDX) as usize) };
        if unsafe { f(skel, joaat(name), &mut ix) } {
            ix
        } else {
            -1
        }
    };

    let mut entries: Vec<FsEnt> = Vec::with_capacity(64);
    if profile.arm_length_cm > 0.0 {
        let segment_extension_m = profile.arm_length_cm / 300.0;
        for name in [
            "skel_l_upperarm",
            "skel_r_upperarm",
            "skel_l_forearm",
            "skel_r_forearm",
            "skel_l_hand",
            "skel_r_hand",
        ] {
            let bi = bone_idx(name);
            if bi < 0 || bi >= count as i32 {
                continue;
            }
            let Some(slot) = read::<i16>(slot_tab + (bi as u64) * 2) else {
                continue;
            };
            if slot < 0 || i32::from(slot) >= slots {
                continue;
            }
            accumulate_arm_entry(&mut entries, i32::from(slot), segment_extension_m);
        }
    }
    for (i, ctl) in FACE_SLIDERS.iter().enumerate() {
        let v = profile.face[i];
        if v.abs() < 1e-6 {
            continue;
        }
        for (side_idx, bname) in [Some(ctl.bone_l), ctl.bone_r].into_iter().enumerate() {
            let Some(name) = bname else { continue };
            let bi = bone_idx(name);
            if bi < 0 || bi >= count as i32 {
                continue;
            }
            let Some(slot) = read::<i16>(slot_tab + (bi as u64) * 2) else {
                continue;
            };
            if slot < 0 || i32::from(slot) >= slots {
                continue;
            }
            accumulate_face_entry(&mut entries, i32::from(slot), ctl.kind, side_idx, v);
        }
    }

    let n = entries.len().min(64);
    let mut e = [FsEnt::default(); 64];
    e[..n].copy_from_slice(&entries[..n]);
    *FS_LIVE.lock().unwrap() = Some(FsSet { skel, slots, n, e });
}

pub fn tick(g: &Game) {
    save_if_due();
    let Ok(ped) = crate::game::player_ped(g) else {
        return;
    };

    let (profile, dirty) = {
        let mut st = STATE.lock().unwrap();
        let p = if st.comparing {
            Profile::default()
        } else {
            st.active.clone()
        };
        let d = std::mem::take(&mut st.dirty_apply);
        (p, d)
    };

    let ped_changed = {
        let mut rt = RUNTIME.lock().unwrap();
        if rt.last_ped != ped {
            rt.last_ped = ped;
            rt.orig_w = None;
            rt.base_dofs = None;
            true
        } else {
            false
        }
    };

    let need_size = profile.size > 0.0;
    let restore_size = !need_size && (dirty || ped_changed);
    let need_dofs_or_face =
        dirty || (ped_changed && (profile.has_any_body() || profile.has_any_face()));

    if need_size || restore_size || need_dofs_or_face {
        let g = *g;
        let base = g.base;
        let prof = profile.clone();
        crate::gamethread::call(move || {
            if need_size {
                let want = prof.size.clamp(SIZE_MIN, SIZE_MAX) - 1.0;
                if let Some(w1) = frame_set(ped, want) {
                    let mut rt = RUNTIME.lock().unwrap();
                    if rt.orig_w.is_none() {
                        rt.orig_w = Some((ped, w1));
                    }
                }
            } else if restore_size {
                let orig = RUNTIME.lock().unwrap().orig_w.take();
                if let Some((op, w1)) = orig
                    && op == ped
                {
                    let _ = frame_set(ped, w1);
                }
            }
            if need_dofs_or_face {
                apply_body_dofs(base, ped, &prof);
                bind_face_sculpt(&g, ped, &prof);
            }
        });
    }
}

pub fn shutdown() {
    *FS_LIVE.lock().unwrap() = None;
    let site = POSE_HOOK_AT.swap(0, Ordering::SeqCst);
    if site != 0 {
        unsafe { crate::vmhook::store_code(site, EXPECT_SKEL_POSE) };
        std::thread::sleep(std::time::Duration::from_millis(100));
        while POSE_IN_FLIGHT.load(Ordering::SeqCst) != 0 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adult_size_floor_enforced() {
        let mut st = EditorState::default();
        st.set_size(0.5);
        assert_eq!(st.active.size, SIZE_MIN);
        st.set_size(2.0);
        assert_eq!(st.active.size, SIZE_MAX);
        st.set_size(0.0);
        assert_eq!(st.active.size, 0.0);
        st.set_size(f32::NAN);
        assert_eq!(st.active.size, 0.0);
    }

    #[test]
    fn forbidden_head_scale_ids_excluded() {
        for s in &BODY_SLIDERS {
            assert!(!FORBIDDEN_IDS.contains(&s.more_id));
            if let Some(l) = s.less_id {
                assert!(!FORBIDDEN_IDS.contains(&l));
            }
        }
    }

    #[test]
    fn face_sculpt_adult_caps_enforced() {
        let mut st = EditorState::default();
        for (i, ctl) in FACE_SLIDERS.iter().enumerate() {
            if ctl.key.starts_with("head_") {
                assert!(ctl.hi <= FS_HEAD_MAX);
            }
            if ctl.key == "eye_s" {
                assert!(ctl.hi <= FS_EYE_MAX);
            }
            st.set_face(i, 99.0);
            assert_eq!(st.active.face[i], ctl.hi);
            st.set_face(i, -99.0);
            assert_eq!(st.active.face[i], ctl.lo);
        }
    }

    #[test]
    fn paired_slider_maps_positive_to_more_and_negative_to_less() {
        let breast = &BODY_SLIDERS[0];
        assert!(breast.less_id.is_some());
        let (m, l) = map_body_slider(breast, 0.7);
        assert_eq!(m, (breast.more_id, 0.7));
        assert_eq!(l, Some((breast.less_id.unwrap(), 0.0)));

        let (m, l) = map_body_slider(breast, -0.4);
        assert_eq!(m, (breast.more_id, 0.0));
        assert_eq!(l, Some((breast.less_id.unwrap(), 0.4)));
    }

    #[test]
    fn macro_fat_and_muscle_update_all_tagged_sliders() {
        let mut st = EditorState::default();
        let fat_count = BODY_SLIDERS.iter().filter(|s| s.is_fat).count();
        let muscle_count = BODY_SLIDERS.iter().filter(|s| s.is_muscle).count();
        assert_eq!(fat_count, 12);
        assert_eq!(muscle_count, 14);

        st.set_macro_fat(0.6);
        st.set_macro_muscle(0.9);
        assert!((st.macro_fat() - 0.6).abs() < 1e-5);
        assert!((st.macro_muscle() - 0.9).abs() < 1e-5);
        // Untagged slider (breast_size) stays at 0.0.
        assert_eq!(st.active.body[0], 0.0);
    }

    #[test]
    fn presets_serialize_and_parse_roundtrip() {
        let mut st = EditorState::default();
        st.set_size(1.08);
        st.set_arm_length(4.5);
        st.set_body(0, 0.5);
        st.set_body(13, -0.3);
        st.set_face(0, 0.05);
        assert!(st.save_slot(0));
        st.reset_all();
        assert!(!st.active.has_any_body());

        let text = st.serialize() + "\nactive.size=0.20\ncorrupt_line\nslot1.head_w=9.99\n";
        let mut loaded = EditorState::parse(&text);
        assert_eq!(loaded.active.size, SIZE_MIN);
        assert!(loaded.load_slot(0));
        assert!((loaded.active.size - 1.08).abs() < 1e-4);
        assert!((loaded.active.arm_length_cm - 4.5).abs() < 1e-4);
        assert!((loaded.active.body[0] - 0.5).abs() < 1e-4);
        assert!((loaded.active.body[13] + 0.3).abs() < 1e-4);
        assert_eq!(loaded.active.face[0], FS_HEAD_MAX);
    }

    #[test]
    fn compare_mode_and_reset_behaviors() {
        let mut st = EditorState::default();
        st.set_size(1.10);
        st.set_body(2, 0.4);
        st.set_face(3, 0.06);
        assert!(st.toggle_compare());
        assert_eq!(st.active.size, 1.10);
        assert_eq!(st.active.body[2], 0.4);
        assert!(!st.toggle_compare());
        st.reset_body();
        assert!(!st.active.has_any_body());
        assert!(st.active.has_any_face());
        st.reset_face();
        assert!(!st.active.has_any_face());
    }

    #[test]
    fn randomize_stays_within_bounds() {
        let mut st = EditorState::default();
        st.randomize_body(123456789);
        st.randomize_face(987654321);
        assert!(st.active.size >= SIZE_MIN && st.active.size <= SIZE_MAX);
        for &v in &st.active.body {
            assert!((CTL_MIN..=CTL_MAX).contains(&v));
        }
        for (i, ctl) in FACE_SLIDERS.iter().enumerate() {
            assert!(st.active.face[i] >= ctl.lo && st.active.face[i] <= ctl.hi);
            if !ctl.rnd {
                assert_eq!(st.active.face[i], 0.0);
            }
        }
    }

    #[test]
    fn baseline_preserved_when_slider_is_zero_or_reset() {
        let breast = &BODY_SLIDERS[0];
        let ((_, m), less) = apply_to_baseline(0.25, 0.10, breast, 0.0);
        assert!((m - 0.25).abs() < 1e-6);
        assert!((less.unwrap().1 - 0.10).abs() < 1e-6);

        let ((_, m), less) = apply_to_baseline(0.25, 0.10, breast, 0.40);
        assert!((m - 0.65).abs() < 1e-6);
        assert!((less.unwrap().1 - 0.10).abs() < 1e-6);
    }

    #[test]
    fn arm_length_axial_extension_is_finite_reversible_and_zero_safe() {
        assert_eq!(
            axial_arm_translation([0.0, 0.0, 2.0], 0.0, [0.0; 3]),
            [0.0, 0.0, 2.0]
        );
        assert_eq!(
            axial_arm_translation([0.0, 0.0, 0.0], 0.1, [0.0; 3]),
            [0.0; 3]
        );
        assert_eq!(
            axial_arm_translation([0.0, 0.0, 2.0], 0.1, [0.0; 3]),
            [0.0, 0.0, 2.1]
        );
        assert_eq!(
            axial_arm_translation([0.0, 0.0, 2.0], 0.0, [0.0; 3]),
            [0.0, 0.0, 2.0]
        );
        let restored = axial_arm_translation([0.0, 0.0, 2.0], 0.0, [0.0; 3]);
        assert_eq!(restored, [0.0, 0.0, 2.0]);
    }

    #[test]
    fn duplicate_arm_bone_slots_do_not_double_the_extension() {
        let mut entries = Vec::new();
        accumulate_arm_entry(&mut entries, 7, 0.02);
        accumulate_arm_entry(&mut entries, 7, 0.02);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].axial_m, 0.02);
    }

    #[test]
    fn arm_length_state_clamps_resets_and_persists_in_presets() {
        let mut st = EditorState::default();
        st.set_arm_length(99.0);
        assert_eq!(st.active.arm_length_cm, ARM_LENGTH_MAX_CM);
        st.save_slot(0);
        st.set_arm_length(f32::NAN);
        assert_eq!(st.active.arm_length_cm, 0.0);
        st.load_slot(0);
        assert_eq!(st.active.arm_length_cm, ARM_LENGTH_MAX_CM);
        st.reset_body();
        assert_eq!(st.active.arm_length_cm, 0.0);
    }

    #[test]
    fn face_entries_merge_same_bone_slot() {
        let mut entries = Vec::new();
        accumulate_face_entry(&mut entries, 12, FaceKind::ScaleSide, 0, 0.05);
        accumulate_face_entry(&mut entries, 12, FaceKind::ScaleUp, 0, 0.08);
        accumulate_face_entry(&mut entries, 12, FaceKind::ScaleFwd, 0, -0.10);
        assert_eq!(entries.len(), 1);
        assert!((entries[0].s[0] - 1.05).abs() < 1e-6);
        assert!((entries[0].s[1] - 1.08).abs() < 1e-6);
        assert!((entries[0].s[2] - 0.90).abs() < 1e-6);

        accumulate_face_entry(&mut entries, 20, FaceKind::ScaleAll, 0, 0.10);
        accumulate_face_entry(&mut entries, 20, FaceKind::MoveFwd, 0, 0.01);
        assert_eq!(entries.len(), 2);
        assert!((entries[1].s[0] - 1.10).abs() < 1e-6);
        assert!((entries[1].t[2] - 0.01).abs() < 1e-6);
    }
}
