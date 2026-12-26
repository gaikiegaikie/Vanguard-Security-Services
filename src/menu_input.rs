//! Both devices share a single set of logical actions. Never bind a global pad shortcut.
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering::Relaxed};
static STICK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn right_stick(x: i16, y: i16) {
    STICK.store((x as u16 as u32) | ((y as u16 as u32) << 16), Relaxed);
}
pub fn wheel_pad() -> (u16, f32, f32) {
    let a = STICK.load(Relaxed);
    (
        PAD.load(Relaxed),
        a as i16 as f32 / 32768.,
        (a >> 16) as i16 as f32 / 32768.,
    )
}
static PAD: AtomicU16 = AtomicU16::new(0);
static PAD_CONNECTED: AtomicBool = AtomicBool::new(false);
pub fn connected(value: bool) {
    PAD_CONNECTED.store(value, Relaxed)
}
pub fn has_pad() -> bool {
    PAD_CONNECTED.load(Relaxed)
}
static PAD_HINT: AtomicBool = AtomicBool::new(false);
pub fn sample(buttons: u16) {
    PAD.store(buttons, Relaxed)
}
pub fn revive_held() -> bool {
    PAD.load(Relaxed) & 0x8000 != 0
}
pub fn pad_hint() -> bool {
    PAD_HINT.load(Relaxed)
}
const MASKS: [u16; 7] = [0, 1, 2, 4, 8, 0x1000, 0x2000];
#[derive(Default)]
pub struct Input {
    previous: [bool; 7],
    wait_release: bool,
    pad_last: bool,
    previous_pad: u16,
    previous_keyboard: [bool; 7],
}
impl Input {
    pub fn update(&mut self, keyboard: [bool; 7], open: bool, phone: bool) -> [bool; 7] {
        let actions = self.read(keyboard, PAD.load(Relaxed), open, phone);
        PAD_HINT.store(self.pad_last, Relaxed);
        actions
    }
    fn read(&mut self, k: [bool; 7], pad: u16, open: bool, phone: bool) -> [bool; 7] {
        let held: [bool; 7] = std::array::from_fn(|i| k[i] || pad & MASKS[i] != 0);
        let mut edge: [bool; 7] = std::array::from_fn(|i| held[i] && !self.previous[i]);
        if k.iter()
            .zip(self.previous_keyboard)
            .any(|(v, old)| *v && !old)
        {
            self.pad_last = false
        }
        if pad & !self.previous_pad != 0 {
            self.pad_last = true
        }
        self.previous_pad = pad;
        self.previous_keyboard = k;
        self.previous = held;
        if phone || (!open && edge[0]) {
            self.wait_release = true;
            return [edge[0], false, false, false, false, false, false];
        }
        if !open || self.wait_release {
            self.wait_release = open && held[1..].iter().any(|v| *v);
            edge[1..].fill(false);
        }
        edge
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const NONE: [bool; 7] = [false; 7];
    fn key(i: usize) -> [bool; 7] {
        let mut k = NONE;
        k[i] = true;
        k
    }
    #[test]
    fn call_does_not_hire() {
        let mut input = Input::default();
        assert_eq!(input.read(NONE, 0x1000, false, true), NONE);
        assert_eq!(input.read(key(5), 0x1000, true, false), NONE);
        assert_eq!(input.read(NONE, 0, true, false), NONE);
        assert_eq!(input.read(NONE, 0x1000, true, false), key(5));
    }
    #[test]
    fn keyboard_and_pad_share_one_press() {
        let mut input = Input::default();
        for (i, pad) in [(1, 1), (2, 2), (3, 4), (4, 8), (5, 0x1000), (6, 0x2000)] {
            assert_eq!(input.read(key(i), pad, true, false), key(i));
            assert_eq!(input.read(NONE, pad, true, false), NONE);
            input.read(NONE, 0, true, false);
            assert_eq!(input.read(key(i), 0, true, false), key(i));
            input.read(NONE, 0, true, false);
            assert_eq!(input.read(NONE, pad, true, false), key(i));
            input.read(NONE, 0, true, false);
        }
    }
    #[test]
    fn held_confirm_needs_release_before_next_action() {
        for (keyboard, pad) in [(key(5), 0), (NONE, 0x1000), (key(5), 0x1000)] {
            let mut input = Input::default();
            assert_eq!(input.read(keyboard, pad, true, false), key(5));
            for _ in 0..150 {
                assert_eq!(input.read(keyboard, pad, true, false), NONE);
            }
            assert_eq!(input.read(NONE, 0, true, false), NONE);
            assert_eq!(input.read(keyboard, pad, true, false), key(5));
        }
    }
    #[test]
    fn controller_does_not_open_menu_during_gameplay() {
        let mut input = Input::default();
        assert_eq!(input.read(NONE, 0xffff, false, false), NONE);
        assert_eq!(input.read(key(0), 0, false, false), key(0));
        assert_eq!(input.read(NONE, 0, true, false), NONE);
        assert_eq!(input.read(NONE, 0xC030, true, false), NONE);
    }
}
