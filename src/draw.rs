//! Persistent Bodyguard on ViceHook's overlay: the load banner, the menu card, optional NPC prompts
//! you aim at, and short notices. Pictures come from `PersistentBodyguards\ui` beside the plugin (sized for a
//! 1013-tall game window); ViceHook takes fractions of the window.

use std::collections::HashMap;
use std::ffi::CString;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetClientRect, GetWindowThreadProcessId, IsWindowVisible,
};

use crate::vh::Hook;


const TEXT: u32 = 0xF2F2_F6FF;

/// A letter's width for its height, about, in Segoe UI semibold (for cutting long text).
const LETTER: f32 = 0.56;

/// The art, and the game window's size (looked at again every second).
pub struct Art {
    window: (f32, f32),
    looked: Option<Instant>,
    /// The ui pictures (tools/ui_art.py): name to texture (-1: none), and their sizes.
    ui: HashMap<String, i32>,
    sizes: Option<HashMap<String, (f32, f32)>>,
}

impl Art {
    pub fn load() -> Art {
        Art { window: (1920.0, 1080.0), looked: None, ui: HashMap::new(), sizes: None }
    }

    /// A picture of `<NAME>/ui` (tools/ui_art.py) and the size it takes in a 1013-tall game window (its `sizes.txt`),
    /// made the first time it is asked for.
    fn ui(&mut self, hook: &Hook, name: &str) -> Option<(i32, f32, f32)> {
        let sizes = self.sizes.get_or_insert_with(|| {
            std::fs::read_to_string(crate::data_dir().join("ui").join("sizes.txt"))
                .unwrap_or_default()
                .lines()
                .filter_map(|l| {
                    let w: Vec<&str> = l.split_whitespace().collect();
                    Some((w.first()?.to_string(), (w.get(1)?.parse().ok()?, w.get(2)?.parse().ok()?)))
                })
                .collect()
        });
        let (sw, sh) = *sizes.get(name)?;
        let texture = *self.ui.entry(name.to_owned()).or_insert_with(|| {
            let file = format!("{}\\ui\\{name}.png", crate::NAME);
            if !crate::plugin_dir().join(&file).is_file() {
                return -1;
            }
            let path = CString::new(file).expect("no NUL");
            (hook.create_texture)(path.as_ptr())
        });
        (texture >= 0).then_some((texture, sw, sh))
    }

    fn window(&mut self) -> (f32, f32) {
        let now = Instant::now();
        if self.looked.is_none_or(|t| now - t > Duration::from_secs(1)) {
            self.looked = Some(now);
            if let Some(size) = game_window() {
                self.window = size;
            }
        }
        self.window
    }
}

/// The client size of this process's largest visible window that is not ViceHook's overlay.
fn game_window() -> Option<(f32, f32)> {
    struct Found {
        pid: u32,
        best: (i32, i32),
    }
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> i32 {
        // SAFETY: `data` is our `Found`, alive through EnumWindows.
        let found = unsafe { &mut *(data as *mut Found) };
        let mut pid = 0;
        // SAFETY: plain queries on a window handle EnumWindows gave.
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != found.pid || IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let mut class = [0u16; 64];
            let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
            if String::from_utf16_lossy(&class[..n.max(0) as usize]) == "ViceHookOverlay" {
                return 1;
            }
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if GetClientRect(hwnd, &mut r) != 0 {
                let size = (r.right - r.left, r.bottom - r.top);
                if size.0 * size.1 > found.best.0 * found.best.1 {
                    found.best = size;
                }
            }
        }
        1
    }
    // SAFETY: a plain query.
    let mut found = Found { pid: unsafe { GetCurrentProcessId() }, best: (0, 0) };
    // SAFETY: the callback only reads windows and writes `found`.
    unsafe { EnumWindows(Some(each), &mut found as *mut Found as LPARAM) };
    (found.best.0 >= 320 && found.best.1 >= 200).then(|| (found.best.0 as f32, found.best.1 as f32))
}

/// Draws in pixels of the window.
struct Pen<'a> {
    hook: &'a Hook,
    w: f32,
    h: f32,
}

impl Pen<'_> {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, rgba: u32) {
        (self.hook.draw_rect)(x / self.w, y / self.h, w / self.w, h / self.h, rgba);
    }
    /// Text whose middle is at `cy`; `align` 0 left of `x`, 1 centred on it, 2 right of it.
    fn text(&self, text: &str, x: f32, cy: f32, px: f32, rgba: u32, align: i32) {
        let Ok(t) = CString::new(text) else { return };
        // Segoe UI's line is about 1.33 of its size; the box starts at its top.
        let top = cy - px * 0.68;
        (self.hook.draw_text)(t.as_ptr(), x / self.w, top / self.h, px / self.h, rgba, align);
    }
}


/// One picture at (x, y) in window pixels, `scale` window pixels per 1013-tall pixel.
fn put(hook: &Hook, w: f32, h: f32, (texture, sw, sh): (i32, f32, f32), x: f32, y: f32, scale: f32, alpha: f32) {
    (hook.draw_image)(texture, x / w, y / h, sw * scale / w, sh * scale / h, alpha);
}

/// Optional commands for other NPCs only.
pub fn takedown_prompt(hook: &Hook, art: &mut Art, takedown: bool, mark: Option<bool>, extra: u32) {
    let (w, h) = art.window();
    let (box_x, box_y, box_w, box_h) = hud_box(w, h);
    let u = box_h / 1013.0;
    let right = box_x + box_w - 37.5 * u;
    let keys = crate::keys::get();
    let mut rows = Vec::with_capacity(2);
    if let Some(marked) = mark {
        rows.push((if marked { "p-unmark" } else { "p-mark" }, keys.mark));
    }
    if takedown {
        rows.push(("p-takedown", keys.takedown));
    }
    let n = rows.len();
    for (i, (word, key)) in rows.into_iter().enumerate() {
        let extra = 48.0 * extra.min(6) as f32;
        let cy = box_y + box_h - (153.0 + extra + 48.0 * (n - i) as f32) * u;
        let Some(cap) = art.ui(hook, &format!("cap-{}", crate::keys::label(key))) else { continue };
        let cap_x = right - cap.1 * u;
        put(hook, w, h, cap, cap_x, cy - cap.2 * u / 2.0, u, 1.0);
        if let Some(text) = art.ui(hook, word) {
            put(hook, w, h, text, cap_x - 13.0 * u - text.1 * u, cy - text.2 * u / 2.0, u, 1.0);
        }
    }
}

/// The game's 16:9 HUD box in a `w` x `h` window: x, y, width, height (bars at the sides of a wider window, above and
/// below a narrower one).
fn hud_box(w: f32, h: f32) -> (f32, f32, f32, f32) {
    let (bw, bh) = if w * 9.0 > h * 16.0 { (h * 16.0 / 9.0, h) } else { (w, w * 9.0 / 16.0) };
    ((w - bw) / 2.0, (h - bh) / 2.0, bw, bh)
}

#[cfg(test)]
mod hud_tests {
    use super::hud_box;

    #[test]
    fn caps_where_the_game_draws_them() {
        // The 1850x1013 window the layout was measured in: caps' right edge 62 px from the window's right.
        let (x, _, bw, bh) = hud_box(1850.0, 1013.0);
        let right = x + bw - 37.5 * bh / 1013.0;
        assert!((1850.0 - right - 62.0).abs() < 0.5, "{right}");
        // Fullscreen 16:9: no bars.
        assert_eq!(hud_box(1920.0, 1080.0), (0.0, 0.0, 1920.0, 1080.0));
        // Ultrawide: bars at the sides; 16:10: bars above and below.
        assert_eq!(hud_box(3440.0, 1440.0), (440.0, 0.0, 2560.0, 1440.0));
        assert_eq!(hud_box(1920.0, 1200.0), (0.0, 60.0, 1920.0, 1080.0));
    }
}

/// The menu's top left corner, in 1013-tall pixels (top left: the map is bottom left, the game's prompts bottom right).
const MENU_AT: (f32, f32) = (48.0, 48.0);

/// Short startup notice.
pub fn banner(hook: &Hook, art: &mut Art, since: Option<Instant>) {
    if !since.is_some_and(|t| t.elapsed().as_secs()<5){return}
    let (w,h)=art.window();
    let pen=Pen{hook,w,h};
    let s=h/1013.;
    pen.rect(38.*s,48.*s,310.*s,60.*s,0x0B1725EC);
    pen.rect(38.*s,48.*s,3.*s,60.*s,0xF8B634FF);
    pen.text("VANGUARD SECURITY SERVICES",54.*s,66.*s,17.*s,TEXT,0);
    let key=crate::keys::label(crate::keys::get().menu);
    pen.text(&format!("Phone  /  Contacts     or     {key}"),54.*s,90.*s,14.*s,0x70E2C2FF,0);
}

include!("security_ui.rs");

/// A short notice (what a key did), top left: under the menu when it is open, else where the menu would start.
pub fn notice(hook: &Hook, art: &mut Art, words: &str, menu_open: bool) {
    let (w, h) = art.window();
    let u = h / 1013.0;
    let (cx, cy0, card_h) = menu_card_at(art, hook);
    let pen = Pen { hook, w, h };
    let px = 18.0 * u;
    let width = words.chars().count() as f32 * px * LETTER + 28.0 * u;
    let mid = if menu_open { cy0 + card_h + 24.0 } else { MENU_AT.1 + 16.0 };
    pen.rect(cx * u, (mid - 16.0) * u, width, 32.0 * u, 0x120F_18E0);
    pen.rect(cx * u, (mid - 16.0) * u, 3.0 * u, 32.0 * u, 0xF6B63FFF);
    pen.text(words, (cx + 14.0) * u, mid * u, px, TEXT, 0);
}
