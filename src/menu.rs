//! What Persistent Bodyguard offers: the guard models, and the pad state its prompts read.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub mod catalog;

/// Allowlist from Kerosene src/models_default.inc, using its util::modelKey.
/// Keep the actual model names here so every ID can be reproduced.
pub const GUARDS: [(&str, u64); 8] = [
    ("Private security", 0x338C29CB996D7D58), // s_m_x_aa_privatesecurityhighend_00
    ("Close protection", 0x4C526F3BBA2D8444), // s_m_x_privatesecuritybodyguard_00
    ("Executive guard", 0x416BE529F9324D33),  // s_m_x_aa_privatesecurityhigh_00
    ("Female security", 0x1DB6838691F188B1),  // s_f_x_aa_privatesecurityhighend_00
    ("Private security M", 0xB6652B39F971B7F6), // s_m_x_di_privatesecurity_00
    ("Private security F", 0x624C16A7FC448480), // s_f_x_di_privatesecurity_00
    ("Security guard M", 0x0F020235CF8C75C3),   // s_m_x_aa_securityguard_00
    ("Security guard F", 0x15F5FCD02A72293B),   // s_f_x_aa_securityguard_00
];

#[derive(Clone, Copy)]
pub struct Tier {
    pub name: &'static str,
    pub primary: &'static str,
    pub weapon: u32,
    pub hp: i32,
    pub armor: i32,
}
pub const TIERS: [Tier; 3] = [
    Tier {
        name: "Standard",
        primary: "K17 pistol",
        weapon: 0x5875B5DC,
        hp: 400,
        armor: 0,
    },
    Tier {
        name: "Tactical",
        primary: "VF5 SMG",
        weapon: 0x9B877501,
        hp: 550,
        armor: 150,
    },
    Tier {
        name: "Elite",
        primary: "Duke 556 rifle",
        weapon: 0x298D4E30,
        hp: 700,
        armor: 300,
    },
];

/// The pad's left stick and triggers, each -1 to 1.
static AXES: [AtomicU32; 3] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)];

pub fn set_axes(axes: [f32; 3]) {
    for (to, v) in AXES.iter().zip(axes) {
        to.store(v.to_bits(), Ordering::Relaxed);
    }
}

/// Whether the pad's left trigger (aim / focus) is held.
static PAD_AIM: AtomicBool = AtomicBool::new(false);

pub fn set_pad_aim(held: bool) {
    PAD_AIM.store(held, Ordering::Relaxed);
}

pub fn pad_aim() -> bool {
    PAD_AIM.load(Ordering::Relaxed)
}
