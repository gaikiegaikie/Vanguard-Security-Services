//! Persistent Bodyguard: your bodyguards and guard posts, run from ViceHook's script fiber inside a game script
//! thread once a frame.
//!
//! The natives and how they are called are from gta6master (MIT License, Copyright (c) 2026 gta6master
//! contributors); the bodyguard behaviour is partly from Kerosene (MIT License, see `people.rs` and NOTICE.txt).

use std::sync::{Mutex, TryLockError};
use std::time::Instant;

use crate::menu;

mod animals;
mod labels;

pub(crate) mod natives;
mod people;
include!("mods/app.rs");
include!("mods/wheel.rs");
mod prompts;
mod speech;

use natives::{Guid, Vec3, native};

/// The local player's entity, while there is one.
const LOCAL_PLAYER: usize = 0xAB5_6E38;

/// The time and the size in the headers of `game_scarlett_master.exe` 1.0.2.1 (every offset used here is in that size).
const VERSION: (u32, u32) = (0x6AF7_83D4, 0x0B06_D000);

/// Whether the image at `base` is [`VERSION`]; what it is otherwise.
///
/// # Safety
/// `size` bytes are mapped at `base`, the headers first.
unsafe fn version(base: usize, size: usize) -> Result<(), (u32, u32)> {
    // SAFETY: the caller's image: its headers are on its first page.
    let head = unsafe { std::slice::from_raw_parts(base as *const u8, size.min(0x1000)) };
    let u32_at = |at: usize| {
        head.get(at..at + 4)
            .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let pe = (u32_at(0x3C) as usize).min(0xF00);
    let found = (u32_at(pe + 8), u32_at(pe + 24 + 56));
    if found == VERSION && size >= VERSION.1 as usize {
        Ok(())
    } else {
        Err(found)
    }
}

static STATE: Mutex<Option<Mods>> = Mutex::new(None);

/// The size the image at `base` says it has.
///
/// # Safety
/// `base` is a mapped image, its headers on its first page.
unsafe fn image_size(base: usize) -> usize {
    let at = |off: usize| read_u32(base + off).unwrap_or(0) as usize;
    let pe = at(0x3C).min(0xF00);
    at(pe + 24 + 56)
}

/// Checks the game at `base` and readies the bodyguards; off for any other game version.
///
/// # Safety
/// `base` is the game's mapped image (ViceHook's `getGameBase`).
pub unsafe fn start(base: usize) -> bool {
    let refuse = |why: String| {
        tracing::warn!("persistent bodyguards: off: {why}");
        false
    };
    if base == 0 {
        return refuse("ViceHook found no game".into());
    }
    // SAFETY: the caller's image.
    let size = unsafe { image_size(base) };
    // SAFETY: the caller's image.
    if let Err(found) = unsafe { version(base, size) } {
        return refuse(format!(
            "this exe is {found:x?} (time, size), 1.0.2.1 is {VERSION:x?}"
        ));
    }
    // SAFETY: the caller's image, large enough for every offset here.
    let bad = unsafe { natives::find(base) };
    // The interaction probe's natives are optional: without them the probe does nothing.
    let (optional, bad): (Vec<_>, Vec<_>) = bad.into_iter().partition(|n| OPTIONAL.contains(n));
    if !optional.is_empty() {
        tracing::warn!(
            ?optional,
            "persistent bodyguards: optional natives not found"
        );
    }
    if !bad.is_empty() {
        return refuse(format!(
            "{} of {} natives are not where they should be: {bad:?}",
            bad.len(),
            natives::ALL.len()
        ));
    }
    // The game's aim-menu rows with our words (off, and the overlay's rows instead, if the game's functions aren't found).
    // SAFETY: the caller's image.

    // SAFETY: as above.
    unsafe { prompts::find(base) };
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Mods::default());
    tracing::info!(
        base = format_args!("{base:#x}"),
        natives = natives::ALL.len(),
        "persistent bodyguards: ready"
    );
    true
}

/// Natives the mod starts without (the interaction probe's).
const OPTIONAL: [&str; 72] = [
    "MAX_PASSENGERS",
    "GET_MELEE_TARGET_FOR_PED",
    "IS_PED_IN_MELEE_COMBAT",
    "IS_PED_TARGETTING_ENTITY",
    "IS_BOARDING",
    "IS_PED_USING_SCENARIO_HASH",
    "IS_PED_GETTING_UP",
    "SET_VEHICLE_DOOR_SHUT",
    "IS_ENTITY_UPSIDEDOWN",
    "IS_VEHICLE_DRIVEABLE",
    "SET_VEHICLE_ON_GROUND_PROPERLY",
    "IS_SPHERE_VISIBLE",
    "_GET_PAUSE_STATE_FLAGS",
    "TASK_PUT_PED_DIRECTLY_INTO_COVER",
    "_IS_PED_CURRENT_WEAPON_SILENCED",
    "IS_ENTITY_IN_WATER",
    "GET_SELECTED_PED_WEAPON",
    "DISABLE_PLAYER_FIRING",
    "GET_GAME_TIMER",
    "SAFE_COORD",
    "SET_ZONE_ARMOR",
    "READ_ARMOR",
    "IS_PED_ON_ANY_BIKE",
    "SET_VEHICLE_DOORS_LOCKED",
    "IS_ENTITY_A_VEHICLE",
    "IS_WAYPOINT_ACTIVE",
    "GET_WAYPOINT_COORDS",
    "SET_VEHICLE_DOOR_OPEN",
    "TASK_CLEAR_LIST_MENU_ITEMS",
    "CREATE_LOCALIZED_TEXT",
    "INSERT_LIST_MENU_ITEM",
    "SET_ENTITY_LIST_MENU_HIGHLIGHT",
    "OPEN_LIST_MENU_AT_COORDS",
    "UPDATE_LIST_MENU_ITEM_STATE",
    "CLOSE_LIST_MENU",
    "IS_CONTROL_PRESSED",
    "UI_PROMPT_REGISTER_BEGIN",
    "UI_PROMPT_SET_TYPE",
    "UI_PROMPT_SET_CONTROL_ACTION",
    "UI_PROMPT_SET_STANDARD_MODE",
    "UI_PROMPT_END_REGISTRATION",
    "UI_PROMPT_IS_JUST_PRESSED",
    "UI_PROMPT_DELETE",
    "GET_ENTITY_POPULATION_TYPE",
    "GET_LINKED_INTERACTION_HASH_OF_ENTITY",
    "GET_PLAYER_GROUP_OPTION_FROM_INDEX",
    "GET_PED_INTERACTION_PERSONALITY",
    "REGISTER_INTERACTION_GROUP",
    "ADD_INTERACTION_OPTION",
    "INCLUDE_INTERACTION_GROUP",
    "UNREGISTER_INTERACTION_GROUP",
    "IS_INTERACTION_GROUP_VALID",
    "REGISTER_STANDALONE_INTERACTION",
    "UNREGISTER_STANDALONE_INTERACTION",
    "GRANT_INTERACTION",
    "GET_HAS_INTERACTION_BEEN_COMPLETED",
    "TASK_VEHICLE_DRIVE_TO_COORD",
    "IS_ENTITY_LAST_DAMAGED_BY_ENTITY",
    "GET_CLOSEST_VEHICLE",
    "GET_PED_IN_VEHICLE_SEAT",
    "TASK_VEHICLE_ESCORT",
    "SET_ENTITY_CAN_BE_DAMAGED",
    "SET_ENTITY_PROOFS",
    "GET_ENTITY_CAN_BE_DAMAGED",
    "GET_PLAYING_SPEECH_CONTEXT",
    "GET_LAST_PLAYED_SPEECH_FOR_PED",
    "GET_ENTITY_INTERACTION_ENABLED",
    "GET_ENTITY_INTERACTION_ACTIVE",
    "SET_ENTITY_INTERACTION_ENABLED",
    "BLOCK_ENTITY_INTERACTION",
    "PREVENT_ENTITY_INTERACTION",
    "SHOULD_PED_DEFER_INTERACTION",
];

/// The game's lock-on option controls (VISE's ui_kit_game list): logged when pressed on a guard, to learn which row is
/// which before they give orders.
const LOCKON_OPTIONS: [u32; 3] = [0xF63A_17F9, 0x26A1_8F47, 0x09A9_2B8B];

/// TAKEDOWN's prompt shows (aiming at someone, a bodyguard following you).
static TAKEDOWN: Mutex<bool> = Mutex::new(false);

pub fn takedown_prompt() -> bool {
    *TAKEDOWN.lock().unwrap_or_else(|e| e.into_inner())
}

/// MARK's prompt shows (aiming at someone): whether they are marked already (the row reads UNMARK then).
static MARK: Mutex<Option<bool>> = Mutex::new(None);

pub fn mark_prompt() -> Option<bool> {
    *MARK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Rows the game's aim menu has on the aimed one beyond a person's two (GREET / TAUNT): one on an animal (a dog's
/// PRAISE / SCOLD / STUDY); a game script's own lines (a bartender's ORDER / TIP, counted by the spy) less one (they
/// show GREET only). Ours sit above them.
static EXTRA_ROWS: Mutex<u32> = Mutex::new(0);

pub fn extra_rows() -> u32 {
    *EXTRA_ROWS.lock().unwrap_or_else(|e| e.into_inner())
}

/// A short notice and when it was said (drawn on the overlay).
static NOTICE: Mutex<Option<(String, Instant)>> = Mutex::new(None);

pub fn notice() -> Option<String> {
    let notice = NOTICE.lock().unwrap_or_else(|e| e.into_inner());
    notice
        .as_ref()
        .filter(|(_, at)| at.elapsed() < std::time::Duration::from_secs(4))
        .map(|(w, _)| w.clone())
}

/// When the player was first in the game this run (the load banner's clock).
static SHOWN: Mutex<Option<Instant>> = Mutex::new(None);

pub fn shown_since() -> Option<Instant> {
    *SHOWN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Persistent Bodyguard's menu when open: (the picked row, the guard to hire).
static MENU: Mutex<Option<(usize, usize)>> = Mutex::new(None);

pub fn menu_box() -> Option<(usize, usize)> {
    *MENU.lock().unwrap_or_else(|e| e.into_inner())
}

static MENU_TIER: Mutex<usize> = Mutex::new(0);
pub fn menu_tier() -> usize {
    *MENU_TIER.lock().unwrap_or_else(|e| e.into_inner())
}

/// Release activity and vehicles before the plugin unloads.
pub fn on_unload() {
    if let Ok(mut lock) = STATE.try_lock()
        && let Some(m) = lock.as_mut()
    {
        m.guards.stop_medical();
        m.guards.release_fleet();
        m.guards.cancel_dispatch();
    }

    if let Some(id) = MARK_LINE_ID
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
    {
        let () = native!(natives::UNREGISTER_INTERACTION_GROUP, id);
    }
    for h in PRESS_IDS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .drain(..)
    {
        prompts::hide(h);
    }
}

/// The game "Press" prompts up now (taken back on a reload).
static PRESS_IDS: Mutex<Vec<i32>> = Mutex::new(Vec::new());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Car,
    Driver,
}
#[derive(Clone, Copy, Debug)]
enum Act {
    Car(people::CarOrder),
    Driver(people::DriverOrder),
}

/// Put there by the game for a job, not a street person: population type 5 or more (2026-12-17: a dive bar's bartender
/// read 5, a street person 4; 6 and 7 are permanent and mission ones), or a mission entity. Their menu may hold a
/// script's own lines (ORDER, TIP) that a group of ours would replace.
fn script_made(p: Guid) -> bool {
    let pop: u32 = if natives::has(natives::GET_ENTITY_POPULATION_TYPE) {
        native!(natives::GET_ENTITY_POPULATION_TYPE, p)
    } else {
        0
    };
    pop >= 5 || native!(natives::IS_ENTITY_A_MISSION_ENTITY, p)
}

/// The MARK line's interaction id while there is one (taken back on a reload).
static MARK_LINE_ID: Mutex<Option<i32>> = Mutex::new(None);

/// The bartender's TIP group as the game's script makes it (2026-12-17 spy): its definition and two options.
const GROUP_DEFINITION: u32 = 0x40D3_3625;
const OPTION_FIRST: u32 = 0x6336_4687;
const OPTION_WORDS: u32 = 0xC430_8FF9;

/// The game's controls kept from it while the menu is open (ScriptHook VI's list for its own menu, names checked against
/// the hash scripts pass for INPUT_MOVE_LR, plus jump, sprint and duck): under larp the menu's keys also reach the game
/// as the pad (Enter is A: 2026-12-09, choosing a row made you jump), and ViceHook can't keep them from it.
const MENU_CONTROLS: [&str; 18] = [
    "INPUT_FRONTEND_UP",
    "INPUT_FRONTEND_DOWN",
    "INPUT_FRONTEND_LEFT",
    "INPUT_FRONTEND_RIGHT",
    "INPUT_FRONTEND_ACCEPT",
    "INPUT_FRONTEND_CANCEL",
    "INPUT_FRONTEND_RDOWN",
    "INPUT_FRONTEND_RRIGHT",
    "INPUT_PHONE",
    "INPUT_CHARACTER_WHEEL",
    "INPUT_SELECT_WEAPON_UNARMED",
    "INPUT_ATTACK",
    "INPUT_AIM",
    "INPUT_MELEE_ATTACK",
    "INPUT_JUMP",
    "INPUT_SPRINT",
    "INPUT_DUCK",
    "INPUT_ENTER",
];

/// A sound of `<NAME>/sounds` (`open` when the menu opens, `move` for each step and choice),
/// played without waiting. Read once; nothing when the file is not there.
fn sound(name: &'static str) {
    use std::collections::HashMap;
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    static SOUNDS: Mutex<Option<HashMap<&'static str, &'static [u8]>>> = Mutex::new(None);
    let mut sounds = SOUNDS.lock().unwrap_or_else(|e| e.into_inner());
    let bytes = *sounds
        .get_or_insert_with(HashMap::new)
        .entry(name)
        .or_insert_with(|| {
            let file = crate::data_dir().join("sounds").join(format!("{name}.wav"));
            // Kept for the run: PlaySound reads it while it plays.
            Box::leak(std::fs::read(file).unwrap_or_default().into_boxed_slice())
        });
    if !bytes.is_empty() {
        // SAFETY: a whole WAV file in memory that lives for the run.
        unsafe {
            PlaySoundW(
                bytes.as_ptr().cast(),
                std::ptr::null_mut(),
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
            )
        };
    }
}

/// Must match the service menu in security_ui.rs.
#[derive(Default, Clone)]
pub struct Display {
    pub rows: Vec<(String, String)>,
    pub title: &'static str,
    pub sub: String,
    pub opacity: usize,
    pub aid: String,
    pub flash: bool,
    pub paused: bool,

    pub phone: bool,
    pub quantity: usize,
    pub en_route: usize,
    pub command: String,
    pub name: String,
    pub action: &'static str,
    pub remaining: String,
    pub count: usize,
    pub status: String,
    pub health: Vec<(usize, &'static str, f32, f32, u32, bool, bool)>,
}
static DISPLAY: Mutex<Option<Display>> = Mutex::new(None);
pub fn display() -> Display {
    DISPLAY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default()
}

/// One frame of Persistent Bodyguard.
pub fn tick_standalone() {
    let ran = std::panic::catch_unwind(|| {
        let mut state = match STATE.try_lock() {
            Ok(state) => state,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => return,
        };
        if let Some(mods) = &mut *state {
            mods.standalone(Instant::now());
        }
    });
    if ran.is_err() {
        *STATE.lock().unwrap_or_else(|e| e.into_inner()) = None;
        tracing::error!("persistent bodyguards: failed; off for this run");
    }
}

/// `N` bytes at `at`, if they can be read.
fn read<const N: usize>(at: usize) -> Option<[u8; N]> {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut out = [0u8; N];
    let mut got = 0;
    // SAFETY: the kernel copies at most `N` bytes into `out`, and fails where there is nothing to read.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            at as *const _,
            out.as_mut_ptr().cast(),
            N,
            &mut got,
        )
    };
    (at != 0 && ok != 0 && got == N).then_some(out)
}
fn read_u32(at: usize) -> Option<u32> {
    read(at).map(u32::from_le_bytes)
}
fn read_u64(at: usize) -> Option<u64> {
    read(at).map(u64::from_le_bytes)
}

/// The player, there now.
fn player() -> Option<Guid> {
    let ped: Guid = native!(natives::GET_PLAYER_PED, 0i32);
    ped.some().filter(|p| exists(*p))
}

fn exists(entity: Guid) -> bool {
    native!(natives::DOES_ENTITY_EXIST, entity)
}

fn put(entity: Guid, at: Vec3, heading: f32) {
    native!(
        natives::SET_ENTITY_COORDS_AND_HEADING,
        entity,
        at,
        heading,
        false,
        0i32,
        0.0f32
    )
}

/// Where a shot lands, along the gameplay camera's line as the crosshair is, and what it hit (Kerosene's aimHit).
fn aim_hit(me: Guid) -> Option<(Vec3, Guid)> {
    let from: Vec3 = native!(natives::GET_GAMEPLAY_CAM_COORD);
    let turn: Vec3 = native!(natives::GET_CAMERA_ROTATION, 2i32);
    if !from.finite() || !turn.finite() {
        return None;
    }
    let d = flight([0.0, 1.0, 0.0], (turn.x, turn.z), 1000.0);
    let to = Vec3::new(from.x + d.x, from.y + d.y, from.z + d.z);
    let test: i32 = native!(natives::SHAPE_TEST_LOS, from, to, -1i32, me, 7i32);
    // 16 bytes the game writes "hit" into (a Guid is such a buffer).
    let mut hit = Guid::default();
    let mut end = Vec3::default();
    let mut normal = Vec3::default();
    let mut entity = Guid::default();
    let status: u32 = native!(
        natives::GET_SHAPE_TEST_RESULT,
        test,
        &raw mut hit,
        &raw mut end,
        &raw mut normal,
        &raw mut entity,
        false
    );
    (status == 2 && hit.low & 0xFF != 0).then_some((end, entity))
}

/// Persistent Bodyguard's state from frame to frame.
#[derive(Default)]
struct Mods {
    wheel: CommandWheel,
    screen: Screen,
    scope: usize,
    home_row: usize,
    vehicle_labels: Vec<String>,
    /// The menu's keys were down last frame (a press is acted on once).
    input: crate::menu_input::Input,
    /// The last person the aim menu was on (for the log).
    last_target: Option<Guid>,
    /// The TAKEDOWN key was down last frame.
    takedown_key: bool,
    /// The MARK key was down last frame.
    mark_key: bool,
    phone_menu: bool,
    tier: usize,
    /// The speech spy (which lines Jason says to Lucia).
    speech: speech::Spy,
    /// MARK as a line of the game's aim menu (2026-12-17 test): the person it is on and its interaction id.
    mark_line: Option<(Guid, i32, i32)>,
    mark_line_words: &'static str,
    /// The MARK line's (group valid, option done, group done) as last logged.
    mark_line_seen: (bool, bool, bool),
    mark_line_first: i32,
    mark_line_first_done: bool,
    mark_line_tick: u32,
    mark_line_c: bool,
    /// The MARK line is in a game script's group (a bartender's), not one of ours.
    mark_line_theirs: bool,
    /// Our lines added to game scripts' groups: group -> (MARK option, TAKEDOWN option).
    their_lines: std::collections::HashMap<i32, (i32, i32)>,
    mark_line_first_was: bool,
    /// Which of their lines were done last tick: group -> (MARK, TAKEDOWN).
    their_done: std::collections::HashMap<i32, (bool, bool)>,
    their_tick: u32,
    /// The game "Press" prompts for someone whose aim menu takes no line of ours: (them, MARK, TAKEDOWN, marked).
    press_on: Option<(Guid, i32, i32, bool)>,
    /// The game's list menu, and the guard and page of the LOADOUT list in it.
    loadout: Option<(Guid, Page, Vec<Act>)>,
    /// The ORDERS prompt on a car you aim at, and the DRIVER prompt while a guard drives you: (car or 0, handle).
    car_prompt: Option<(Guid, i32)>,
    /// When a car was last aimed at (the ORDERS prompt is kept 1 s past it: v2, it was made again each time the
    /// lock-on jumped between a car and its driver, too quick to press).
    car_seen: Option<Instant>,
    /// F down last frame (passenger_entry).
    enter_key: bool,
    /// The car of the person the game's aim menu is on, if they sit in one.
    aim_person_car: Option<Guid>,
    npc_focus: bool,
    guard_focus: bool,
    driver_prompt: Option<i32>,
    /// The next page to open, and in how many ticks (v2, 2026-12-21: a page opened on the tick the last one closed
    /// showed the last list's rows, the weapons, instead of its own).
    next_page: Option<(Guid, Page, u32)>,
    guards: people::Guards,
}

impl Mods {
    /// MARK as a line of the game's own aim menu (2026-12-17 test v2): as the game's script gives a bartender TIP
    /// (spy log): an interaction group on the person (definition 0x40D33625), its two options (0x63364687, then
    /// 0xC4308FF9, the one given words), included. Taken back when you aim elsewhere. True on the frame it was pressed.
    /// `first`: the F line's words (MARK, UNMARK, or ORDERS for someone in a car: 2026-12-21).
    fn mark_line(&mut self, on: Option<Guid>, first: &'static str) -> (bool, bool) {
        if !natives::has(natives::REGISTER_INTERACTION_GROUP)
            || !natives::has(natives::ADD_INTERACTION_OPTION)
        {
            return (false, false);
        }
        if let Some((who, group, _)) = self.mark_line
            && Some(who) != on
        {
            // Our own group goes; a game script's (a bartender's) stays, our lines in it kept for next time.
            if group != 0 && !self.mark_line_theirs {
                let () = native!(natives::UNREGISTER_INTERACTION_GROUP, group);
            }
            self.mark_line = None;
            self.mark_line_seen = (false, false, false);
            *MARK_LINE_ID.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
        // Someone a game script gave its own lines (a bartender's ORDER / TIP, 2026-12-17): a group of ours replaced
        // theirs, and our two line types are theirs. Left alone: the overlay sits above their lines.
        // Also anyone a script made (a mission entity): a bartender whose lines were made before a reload, unseen.
        // v2 (2026-12-21): someone a script made with no lines seen gets our group too (the "Press" prompts showed MARK only).
        let on = on.filter(|p| speech::script_group(*p).is_none());
        if self.mark_line.is_some_and(|(who, _, _)| Some(who) != on) {
            if let Some((_, group, _)) = self.mark_line
                && group != 0
            {
                let () = native!(natives::UNREGISTER_INTERACTION_GROUP, group);
            }
            self.mark_line = None;
            self.mark_line_seen = (false, false, false);
            *MARK_LINE_ID.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
        let Some(hit) = on else { return (false, false) };
        let words = first;
        match self.mark_line {
            None => {
                self.mark_line_theirs = false;
                let zero = Vec3::default();
                let group: i32 = native!(
                    natives::REGISTER_INTERACTION_GROUP,
                    GROUP_DEFINITION,
                    zero,
                    hit,
                    zero,
                    true,
                    false,
                    0i32,
                    false,
                    false
                );
                let (mut first, mut option, mut texted) = (0, 0, false);
                if group != 0 {
                    first = native!(natives::ADD_INTERACTION_OPTION, group, OPTION_FIRST);
                    option = native!(natives::ADD_INTERACTION_OPTION, group, OPTION_WORDS);
                    texted = option != 0 && prompts::set_text(option, "TAKEDOWN");
                    // Test v3: which option type is enabled on anyone: the first gets MARK.
                    if first != 0 {
                        prompts::set_text(first, words);
                    }
                    let () = native!(natives::INCLUDE_INTERACTION_GROUP, group);
                    *MARK_LINE_ID.lock().unwrap_or_else(|e| e.into_inner()) = Some(group);
                }
                tracing::info!(
                    group,
                    first,
                    option,
                    texted,
                    words,
                    "mod menu: mark line: group made on the person aimed at"
                );
                self.mark_line = Some((hit, group, option));
                self.mark_line_first = first;
                self.mark_line_words = words;
                (false, false)
            }
            Some((_, 0, _)) => (false, false),
            Some((_, group, option)) => {
                // Words given again every 15 frames (2026-12-17: a fresh person showed the option's own TIP, the
                // words set once before the game drew the line lost).
                self.mark_line_tick = self.mark_line_tick.wrapping_add(1);
                if self.mark_line_words != words || self.mark_line_tick % 2 == 0 {
                    if self.mark_line_first != 0 {
                        prompts::set_text(self.mark_line_first, words);
                    }
                    if option != 0 {
                        prompts::set_text(option, "TAKEDOWN");
                    }
                    self.mark_line_words = words;
                }
                let valid: bool = native!(natives::IS_INTERACTION_GROUP_VALID, group);
                let done_option: bool =
                    option != 0 && native!(natives::GET_HAS_INTERACTION_BEEN_COMPLETED, option);
                let first = self.mark_line_first;
                let done_first: bool =
                    first != 0 && native!(natives::GET_HAS_INTERACTION_BEEN_COMPLETED, first);
                if done_first != self.mark_line_first_done {
                    tracing::info!(
                        first,
                        done_first,
                        "mod menu: mark line: first option (MARK)"
                    );
                    self.mark_line_first_done = done_first;
                }
                let done_group: bool = native!(natives::GET_HAS_INTERACTION_BEEN_COMPLETED, group);
                let seen = (valid, done_option, done_group);
                if seen != self.mark_line_seen {
                    tracing::info!(
                        group,
                        option,
                        valid,
                        done_option,
                        done_group,
                        "mod menu: mark line: state"
                    );
                    self.mark_line_seen = seen;
                }
                // The TAKEDOWN line's press never reads as completed (2026-12-17): its key (C) read from Windows while
                // the line is up, and the game's lock-on option controls logged to learn which is C.
                // SAFETY: a plain key-state query.
                let c_down = unsafe {
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x43)
                } as u16
                    & 0x8000
                    != 0;
                let c_pressed = c_down && !self.mark_line_c;
                self.mark_line_c = c_down;
                for (i, control) in LOCKON_OPTIONS.into_iter().enumerate() {
                    let pressed: bool = native!(natives::IS_CONTROL_JUST_PRESSED, 0i32, control);
                    if pressed {
                        tracing::info!(
                            i,
                            control = format_args!("{control:#010x}"),
                            "mod menu: mark line: lock-on control pressed"
                        );
                    }
                }
                let mark_pressed = done_first && !self.mark_line_first_was;
                self.mark_line_first_was = done_first;
                let takedown_pressed = done_option || c_pressed;
                if (mark_pressed || done_option) && !self.mark_line_theirs {
                    // Made again next frame, ready for another press.
                    let () = native!(natives::UNREGISTER_INTERACTION_GROUP, group);
                    self.mark_line = None;
                    self.mark_line_seen = (false, false, false);
                    self.mark_line_first_was = false;
                    *MARK_LINE_ID.lock().unwrap_or_else(|e| e.into_inner()) = None;
                }
                (mark_pressed, takedown_pressed)
            }
        }
    }

    /// MARK and TAKEDOWN added into the group a game script already gave `hit` (a bartender's ORDER / TIP, 2026-12-21):
    /// a group of ours would replace theirs. (MARK pressed, TAKEDOWN pressed, our lines are in).
    fn their_line(&mut self, group: i32, marked: bool) -> (bool, bool, bool) {
        if !natives::has(natives::ADD_INTERACTION_OPTION)
            || !natives::has(natives::IS_INTERACTION_GROUP_VALID)
        {
            return (false, false, false);
        }
        let valid: bool = native!(natives::IS_INTERACTION_GROUP_VALID, group);
        if !valid {
            if self.their_lines.remove(&group).is_some() {
                tracing::info!(group, "persistent bodyguards: their line: group gone");
            }
            self.their_done.remove(&group);
            return (false, false, false);
        }
        let words = if marked { "UNMARK" } else { "MARK" };
        let (mark, takedown) = *self.their_lines.entry(group).or_insert_with(|| {
            let mark: i32 = native!(natives::ADD_INTERACTION_OPTION, group, OPTION_FIRST);
            let takedown: i32 = native!(natives::ADD_INTERACTION_OPTION, group, OPTION_WORDS);
            let texted = (
                mark != 0 && prompts::set_text(mark, words),
                takedown != 0 && prompts::set_text(takedown, "TAKEDOWN"),
            );
            tracing::info!(
                group,
                mark,
                takedown,
                ?texted,
                "persistent bodyguards: their line: added to a script's group"
            );
            (mark, takedown)
        });
        self.their_tick = self.their_tick.wrapping_add(1);
        if mark != 0 {
            prompts::set_text(mark, words);
        }
        if takedown != 0 {
            prompts::set_text(takedown, "TAKEDOWN");
        }
        let done_mark: bool =
            mark != 0 && native!(natives::GET_HAS_INTERACTION_BEEN_COMPLETED, mark);
        let done_takedown: bool =
            takedown != 0 && native!(natives::GET_HAS_INTERACTION_BEEN_COMPLETED, takedown);
        let was = self
            .their_done
            .insert(group, (done_mark, done_takedown))
            .unwrap_or((false, false));
        if (done_mark, done_takedown) != was {
            tracing::info!(
                group,
                done_mark,
                done_takedown,
                "persistent bodyguards: their line: state"
            );
        }
        (
            done_mark && !was.0,
            done_takedown && !was.1,
            mark != 0 || takedown != 0,
        )
    }

    /// MARK and TAKEDOWN as the game's own "Press" prompts, for someone a script made whose lines we can't see (a mission
    /// character; 2026-12-21): MARK on context Y, TAKEDOWN on context X. (MARK pressed, TAKEDOWN pressed, shown).
    fn press_line(&mut self, on: Option<Guid>, marked: bool) -> (bool, bool, bool) {
        if let Some((who, m, t, was_marked)) = self.press_on
            && (Some(who) != on || was_marked != marked)
        {
            for h in [m, t] {
                if h != 0 {
                    prompts::hide(h);
                }
            }
            PRESS_IDS.lock().unwrap_or_else(|e| e.into_inner()).clear();
            self.press_on = None;
        }
        let Some(hit) = on else {
            return (false, false, false);
        };
        let Some((_, m, t, _)) = self.press_on else {
            let m = prompts::show(if marked { "UNMARK" } else { "MARK" }, prompts::CONTEXT_Y)
                .unwrap_or(0);
            let t = prompts::show("TAKEDOWN", prompts::CONTEXT_X).unwrap_or(0);
            *PRESS_IDS.lock().unwrap_or_else(|e| e.into_inner()) =
                [m, t].into_iter().filter(|h| *h != 0).collect();
            self.press_on = Some((hit, m, t, marked));
            return (false, false, m != 0 || t != 0);
        };
        let mark = m != 0 && prompts::pressed(m);
        let takedown = t != 0 && prompts::pressed(t);
        if mark || takedown {
            tracing::info!(
                mark,
                takedown,
                "persistent bodyguards: press prompt pressed"
            );
            // A press leaves the prompt spent: made again next frame.
            for h in [m, t] {
                if h != 0 {
                    prompts::hide(h);
                }
            }
            PRESS_IDS.lock().unwrap_or_else(|e| e.into_inner()).clear();
            self.press_on = None;
        }
        (mark, takedown, m != 0 || t != 0)
    }

    /// ORDERS (2026-12-21): aiming at a car with guards along, the game's "Press" prompt; pressed, the car's list.
    /// DRIVER: while a guard drives you, the same kind of prompt; pressed, its list.
    fn car_prompts(&mut self, ped: Guid, aiming: bool, lock: Option<Guid>, hit: Option<Guid>) {
        let listing = menu_box().is_some()
            || self.guards.in_action()
            || self.next_page.is_some()
            || native!(natives::IS_PED_ARMED, ped, 4i32);
        // The car you aim at (not yours).
        let npc_focus = self.guard_focus || (!crate::keys::get().npc_prompts && self.npc_focus);
        let aimed = (!listing
            && !npc_focus
            && self.guards.any()
            && natives::has(natives::IS_ENTITY_A_VEHICLE)
            && aiming)
            .then(|| {
                hit.filter(|e| native!(natives::IS_ENTITY_A_VEHICLE, *e))
                    .or(lock)
                    .or(hit)
            })
            .flatten()
            .filter(|e| !self.guards.protected(*e))
            // v2: the lock-on takes the driver of a car with someone in it: their car then.
            .map(|e| {
                let is_ped: bool = native!(natives::IS_ENTITY_A_PED, e);
                if is_ped {
                    let theirs: Guid = native!(natives::GET_VEHICLE_PED_IS_IN, e, false);
                    theirs.some().unwrap_or(e)
                } else {
                    e
                }
            })
            .filter(|e| {
                let is_car: bool = native!(natives::IS_ENTITY_A_VEHICLE, *e);
                is_car
            })
            .filter(|e| {
                let mine: Guid = native!(natives::GET_VEHICLE_PED_IS_IN, ped, false);
                mine != *e
            })
            // Someone the aim menu is on sits in it: their lines have ORDERS (or GET OUT).
            .filter(|e| self.aim_person_car != Some(*e));
        let now = Instant::now();
        if aimed.is_some() {
            self.car_seen = Some(now);
        }
        let lost = self
            .car_seen
            .is_none_or(|t| now - t > std::time::Duration::from_millis(1000));
        if let Some((_, h)) = self.car_prompt
            && (lost || listing || npc_focus)
        {
            prompts::hide(h);
            self.car_prompt = None;
        }
        // Another car aimed at: the same prompt, on it.
        if let (Some(car), Some((old, h))) = (aimed, self.car_prompt)
            && car != old
        {
            self.car_prompt = Some((car, h));
        }
        if let Some(car) = aimed.or(self.car_prompt.map(|(c, _)| c)) {
            match self.car_prompt {
                None if aimed.is_some() => {
                    if let Some(h) = prompts::show("ORDERS", prompts::CONTEXT_Y) {
                        self.car_prompt = Some((car, h));
                        tracing::info!("persistent bodyguards: ORDERS shown on a car");
                    }
                }
                Some((_, h)) if prompts::pressed(h) => {
                    prompts::hide(h);
                    self.car_prompt = None;
                    self.next_page = Some((car, Page::Car, 0));
                }
                _ => {}
            }
        }
        // DRIVER while a guard drives you.
        let driven = !self.guard_focus && !listing && self.guards.driving_you(ped);
        match (self.driver_prompt, driven) {
            (Some(h), false) => {
                prompts::hide(h);
                self.driver_prompt = None;
            }
            (None, true) => self.driver_prompt = prompts::show("DRIVER", prompts::CONTEXT_Y),
            (Some(h), true) if prompts::pressed(h) => {
                prompts::hide(h);
                self.driver_prompt = None;
                self.next_page = Some((ped, Page::Driver, 0));
            }
            _ => {}
        }
        let ids: Vec<i32> = self
            .car_prompt
            .map(|(_, h)| h)
            .into_iter()
            .chain(self.driver_prompt)
            .collect();
        let mut kept = PRESS_IDS.lock().unwrap_or_else(|e| e.into_inner());
        kept.retain(|h| !ids.contains(h));
        kept.extend(ids);
    }

    /// DRIVE ME (2026-12-21): with a guard at the wheel waiting for you, F near that car walks you to a passenger
    /// door. The game's own entry (also F) went for the nearest door: the driver's, and it pulled the guard out.
    fn passenger_entry(&mut self, ped: Guid) {
        let Some(car) = self.guards.waiting_for_you(ped) else {
            self.enter_key = false;
            return;
        };
        let enter = people::joaat("INPUT_ENTER");
        let game_press: bool = native!(natives::IS_CONTROL_JUST_PRESSED, 0i32, enter);
        let f = key_down(0x46);
        let pressed = game_press || (f && !self.enter_key);
        self.enter_key = f;
        // The game's own entry off near that car, every frame.
        let () = native!(natives::DISABLE_CONTROL_ACTION, 0i32, enter, false);
        if pressed {
            // The driver back in your group first: a stranger at the wheel fought you getting in (2026-12-21).
            self.guards.rejoin_driver(ped);
            let Some(seat) = people::passenger_seat(car) else {
                say("No passenger seat free");
                return;
            };
            let () = native!(
                natives::TASK_ENTER_VEHICLE,
                ped,
                car,
                10000i32,
                seat,
                1.0f32,
                0i32
            );
            tracing::info!(
                seat,
                game_press,
                "persistent bodyguards: car order: you to a passenger door"
            );
        }
    }

    /// Opens `page` of guard `ped`'s LOADOUT list in the game's list menu (or the ORDERS of car `ped`, or DRIVER).
    fn open_loadout(&mut self, ped: Guid, page: Page) {
        let (rows, at) = match page {
            // The follow car (2026-12-21): already your guard's, so GET OUT and the drive only.
            Page::Car if self.guards.is_follow_car(ped) => (
                vec![
                    (
                        if self.guards.follow_on_bike() {
                            "GET OFF"
                        } else {
                            "GET OUT"
                        }
                        .to_owned(),
                        Act::Car(people::CarOrder::Release),
                    ),
                    (
                        "DRIVE ME TO THE WAYPOINT".to_owned(),
                        Act::Car(people::CarOrder::DriveMe),
                    ),
                ],
                0,
            ),
            Page::Car => (
                vec![
                    (
                        "DRIVE ME TO THE WAYPOINT".to_owned(),
                        Act::Car(people::CarOrder::DriveMe),
                    ),
                    (
                        "FOLLOW ME IN THIS CAR".to_owned(),
                        Act::Car(people::CarOrder::Follow),
                    ),
                ],
                0,
            ),
            Page::Driver => {
                let stop = if self.guards.driver_stopped() {
                    ("GO ON".to_owned(), Act::Driver(people::DriverOrder::Go))
                } else {
                    ("STOP".to_owned(), Act::Driver(people::DriverOrder::Stop))
                };
                (
                    vec![
                        (
                            "FASTER".to_owned(),
                            Act::Driver(people::DriverOrder::Faster),
                        ),
                        (
                            "SLOWER".to_owned(),
                            Act::Driver(people::DriverOrder::Slower),
                        ),
                        stop,
                        (
                            "NEW WAYPOINT".to_owned(),
                            Act::Driver(people::DriverOrder::NewWaypoint),
                        ),
                    ],
                    0,
                )
            }
        };
        let (words, acts): (Vec<String>, Vec<Act>) = rows.into_iter().unzip();
        self.vehicle_labels = words;
        self.loadout = Some((ped, page, acts));
        self.screen = Screen::Vehicle;
        *MENU.lock().unwrap_or_else(|e| e.into_inner()) = Some((at, 0));
    }
    fn mind_loadout(&mut self) {
        if let Some((ped, page, _)) = self.next_page.take()
            && menu_box().is_none()
            && !self.guards.in_action()
            && exists(ped)
        {
            self.open_loadout(ped, page)
        }
    }
    /// Logs the model of each new person the game's aim menu is on (2026-12-17: which model Jason / Lucia have as a
    /// companion), with whether they count as a partner or on your side.
    fn log_new_target(&mut self, ped: Guid) {
        if !natives::has(natives::GET_PLAYER_INTERACTION_TARGET_ENTITY) {
            return;
        }
        let mut seen = Guid::default();
        let found: bool = native!(
            natives::GET_PLAYER_INTERACTION_TARGET_ENTITY,
            0i32,
            &raw mut seen,
            false,
            false
        );
        let target = found.then_some(seen).and_then(Guid::some);
        if target == self.last_target {
            return;
        }
        self.last_target = target;
        if let Some(t) = target {
            let model: u64 = native!(natives::GET_ENTITY_MODEL, t);
            let pop: u32 = if natives::has(natives::GET_ENTITY_POPULATION_TYPE) {
                native!(natives::GET_ENTITY_POPULATION_TYPE, t)
            } else {
                0
            };
            let mission: bool = native!(natives::IS_ENTITY_A_MISSION_ENTITY, t);
            tracing::info!(
                model = format_args!("{model:#018x}"),
                pop,
                mission,
                script_lines = speech::script_group(t).is_some(),
                partner = people::is_partner(t),
                my_side = on_my_side(t, ped),
                "persistent bodyguards: aim target"
            );
        }
    }

    // Block the player's trigger for this frame only. Do not shield a guard from other damage.
    fn block_guard_shot(&self, ped: Guid) {
        if crate::service::settings().friendly_fire {
            return;
        }
        let weapon: u32 = if natives::has(natives::GET_SELECTED_PED_WEAPON) {
            native!(natives::GET_SELECTED_PED_WEAPON, ped, 0i32)
        } else {
            0
        };
        if !direct_firearm(weapon, native!(natives::IS_PED_ARMED, ped, 4i32)) {
            return;
        }
        if natives::has(natives::DISABLE_PLAYER_FIRING) {
            let player: i32 = native!(natives::GET_PLAYER_INDEX);
            let () = native!(natives::DISABLE_PLAYER_FIRING, player, true);
        }
        for control in [
            "INPUT_ATTACK",
            "INPUT_ATTACK2",
            "INPUT_VEH_ATTACK",
            "INPUT_VEH_ATTACK2",
            "INPUT_VEH_PASSENGER_ATTACK",
        ] {
            let () = native!(
                natives::DISABLE_CONTROL_ACTION,
                0i32,
                people::joaat(control),
                true
            );
        }
    }

    fn guard_aim(&mut self, ped: Guid) -> (bool, Option<Guid>, Option<Guid>) {
        self.log_new_target(ped);
        // SAFETY: a plain key-state query.
        let right_mouse =
            unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x02) }
                as u16
                & 0x8000
                != 0;
        // Read from Windows: under larp, ViceHook's key feed only has the keys larp maps to the pad (T, G, Y aren't).
        let k = crate::keys::get();

        // Social focus may be absent precisely because the guard has no interactions.
        // Also check the actual lock and camera ray, including during hip fire.
        let aiming = right_mouse || menu::pad_aim();
        let tracking = self.guards.has_detail() || aiming;
        let lock = tracking.then(aim_lock).flatten();
        let hit = tracking
            .then(|| aim_hit(ped))
            .flatten()
            .and_then(|(_, e)| e.some());
        let target = if natives::has(natives::GET_PLAYER_INTERACTION_TARGET_ENTITY) {
            let mut seen = Guid::default();
            let found: bool = native!(
                natives::GET_PLAYER_INTERACTION_TARGET_ENTITY,
                0i32,
                &raw mut seen,
                false,
                false
            );
            found.then_some(seen).and_then(Guid::some)
        } else if aiming {
            lock.or(hit)
        } else {
            None
        };
        let (focused_guard, block_shot) =
            guard_targets(target, lock, hit, aiming, |p| self.guards.protected(p));
        if block_shot {
            self.block_guard_shot(ped);
        }
        self.guard_focus = focused_guard.is_some();
        self.npc_focus =
            !self.guard_focus && target.is_some_and(|t| native!(natives::IS_ENTITY_A_PED, t));
        // The car of whoever the game's aim menu is on (its lines carry ORDERS / GET OUT; no prompt for that car).
        self.aim_person_car = target.and_then(|t| {
            let is_ped: bool = native!(natives::IS_ENTITY_A_PED, t);
            if !is_ped {
                return None;
            }
            let v: Guid = native!(natives::GET_VEHICLE_PED_IS_IN, t, false);
            v.some()
        });
        // Never route civilian lock-on buttons or weapon menus to hired guards.
        if let Some(t) = focused_guard {
            people::block_social(t);
            for key in LOCKON_OPTIONS {
                let () = native!(natives::DISABLE_CONTROL_ACTION, 0i32, key, true);
            }
        }
        let target = target.filter(|_| !self.guard_focus);
        // TAKEDOWN (2026-12-16): someone else you aim at, a bodyguard following you: they take them down.
        let busy =
            menu_box().is_some() || self.next_page.is_some() || key_down(usize::from(k.menu));
        let takedown_down = key_down(usize::from(k.takedown));
        let mark_down = key_down(usize::from(k.mark));
        let mut takedown = false;
        let mut mark = None;
        if self.guards.any()
            && let Some(hit) = target
            && self.guards.state(hit).is_none()
            && hit != ped
            && self.guards.can_take_down(ped)
            && native!(natives::IS_ENTITY_A_PED, hit)
            && !people::down(hit)
            && !people::is_partner(hit)
            && !on_my_side(hit, ped)
        {
            let player: bool = native!(natives::IS_PED_A_PLAYER, hit);
            if !player {
                takedown = true;
                if !busy && takedown_down && !self.takedown_key {
                    // On someone marked: all the marked (them too); else just them.
                    if self.guards.is_marked(hit) {
                        say(self.guards.take_down_marked(ped));
                    } else {
                        say(self.guards.take_down(hit, ped));
                    }
                }
            }
        }
        // MARK (2026-12-16): aiming at someone (not a guard, not a player, not down, not on your side), with guards
        // hired, O marks or unmarks them (2026-12-17: MARK showed with no guards, and on Jason along as a companion).
        if self.guards.any()
            && let Some(hit) = target
            && self.guards.state(hit).is_none()
            && hit != ped
            && native!(natives::IS_ENTITY_A_PED, hit)
            && !people::down(hit)
            && !people::is_partner(hit)
            && !on_my_side(hit, ped)
            && !native!(natives::IS_PED_A_PLAYER, hit)
        {
            mark = Some(self.guards.is_marked(hit));
            let marked = mark == Some(true);
            let their_car: Option<Guid> = {
                let v: Guid = native!(natives::GET_VEHICLE_PED_IS_IN, hit, false);
                v.some()
            };
            // Our lines in the aim menu: in the group a game script gave them (a bartender), else the game's "Press"
            // prompts for someone a script made with no lines seen (a mission character), else a group of ours.
            let (line_mark, line_takedown) = if !k.npc_prompts {
                (false, false)
            } else if let Some((group, _)) = speech::script_group(hit) {
                self.mark_line(None, "MARK");
                self.press_line(None, false);
                // v3: no "Press" prompts when their group won't take our lines (they showed MARK only, and were made
                // again every frame while the group flickered).
                let (m, t, _) = self.their_line(group, marked);
                (m, t)
            } else {
                self.press_line(None, false);
                // Someone in a car: ORDERS (its car's list) on F instead of MARK.
                self.mark_line(
                    Some(hit),
                    if their_car.is_some() {
                        "ORDERS"
                    } else if marked {
                        "UNMARK"
                    } else {
                        "MARK"
                    },
                )
            };
            if let Some(c) = their_car {
                if !busy && (line_mark || (!k.npc_prompts && mark_down && !self.mark_key)) {
                    tracing::info!(
                        "persistent bodyguards: ORDERS line pressed on someone in a car"
                    );
                    self.next_page = Some((c, Page::Car, 0));
                }
            } else if !busy && ((mark_down && !self.mark_key) || line_mark) {
                say(self.guards.mark(hit, ped));
            }
            // The game's TAKEDOWN line: as U on them.
            if !busy && line_takedown && takedown && !(takedown_down && !self.takedown_key) {
                if self.guards.is_marked(hit) {
                    say(self.guards.take_down_marked(ped));
                } else {
                    say(self.guards.take_down(hit, ped));
                }
            }
        }
        if mark.is_none() {
            self.mark_line(None, "MARK");
            self.press_line(None, false);
        }
        // TAKEDOWN with nobody aimed at: the guards go after everyone marked.
        if !busy
            && !self.guard_focus
            && target.is_none()
            && takedown_down
            && !self.takedown_key
            && self.guards.marked_count() > 0
        {
            say(self.guards.take_down_marked(ped));
        }
        self.mark_key = mark_down;
        self.takedown_key = takedown_down;
        // The game's own MARK / TAKEDOWN lines up: ours not drawn over them.
        // Someone with a game script's own lines (a bartender, 2026-12-17): no overlay either (it lay over TIP); O
        // and U still work.
        // 2026-12-21: our lines are the game's for everyone now (their group, or its "Press" prompts): no overlay.
        let in_theirs = target.and_then(speech::script_group).is_some_and(|(g, _)| {
            self.their_lines
                .get(&g)
                .is_some_and(|(m, t)| *m != 0 || *t != 0)
        });
        let game_line = self.mark_line.is_some_and(|(_, group, _)| group != 0)
            || self.press_on.is_some()
            || in_theirs;
        let overlay = k.npc_prompts && !busy && !game_line;
        *TAKEDOWN.lock().unwrap_or_else(|e| e.into_inner()) = takedown && overlay;
        *MARK.lock().unwrap_or_else(|e| e.into_inner()) = mark.filter(|_| overlay);
        let extra = match target.filter(|_| takedown || mark.is_some()) {
            Some(t) => match speech::script_group(t) {
                Some((_, lines)) => lines.saturating_sub(1),
                // Placed for a job, no script lines seen (a grocer: GREET only, 2026-12-17): a person's rows less
                // TAUNT. (Right after a reload a bartender's lines go unseen; a fresh game sees them made.)
                None if script_made(t) => 0,
                None => u32::from(animals::is_animal(native!(natives::GET_ENTITY_MODEL, t))),
            },
            None => 0,
        };
        *EXTRA_ROWS.lock().unwrap_or_else(|e| e.into_inner()) = if overlay { extra } else { 0 };
        (aiming, lock, hit)
    }

    /// One frame of Persistent Bodyguard: the bodyguards and their prompts, and its keys (F5 to F8).
    fn standalone(&mut self, now: Instant) {
        show_wheel(None);
        // No native is called before there is a player (the start, a loading screen).
        let Some(ped) = read_u64(natives::base() + LOCAL_PLAYER)
            .filter(|p| *p != 0)
            .and_then(|_| player())
        else {
            return;
        };
        SHOWN
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert(now);
        let phone = self.guards.contracts(ped, now);
        self.guards.prefs();
        let using_wheel = self.wheel_tick(ped, phone, now);
        self.guards.watch_hits(ped, now);
        self.guards
            .medical(ped, now, !phone && !using_wheel && menu_box().is_none());
        self.guards.tick(ped, now);
        self.speech.tick(ped);
        let (aiming, lock, hit) = self.guard_aim(ped);
        if using_wheel {
            self.guards.display(now, false, false);
            return;
        }
        self.car_prompts(ped, aiming, lock, hit);
        if !self.guards.in_action() && menu_box().is_none() {
            self.passenger_entry(ped);
        }
        self.mind_loadout();
        if let Some(words) = people::said() {
            say(words);
        }
        // The menu: its key opens and closes it; up and down pick a row, left and right the guard to hire, choose does
        // the row, back closes it.
        let k = crate::keys::get();
        let keys = [k.menu, k.up, k.down, k.left, k.right, k.choose, k.back]
            .map(|vk| key_down(usize::from(vk)));
        let mut open = menu_box();
        let events = self.input.update(keys, open.is_some(), phone);
        let pressed = |i: usize| events[i];
        let mut words = None;
        let before = open;
        let closed = self.phone_menu
            && self
                .guards
                .bridge
                .channel()
                .is_none_or(|c| c.screen.load(std::sync::atomic::Ordering::SeqCst) == 0);
        if closed || pressed(0) && open.is_some() && !phone {
            open = None
        } else if phone || pressed(0) {
            self.phone_menu = phone;
            self.screen = Screen::Home;
            open = Some((0, 0));
            sound("open");
        } else if let Some((at, _)) = open.as_mut() {
            let (_, rows) = self.rows(&display());
            let n = rows.len();
            if n == 0 {
                open = None
            } else if pressed(6) {
                if matches!(self.screen, Screen::Home | Screen::Vehicle) {
                    open = None;
                    self.loadout = None
                } else {
                    self.screen = Screen::Home;
                    *at = self.home_row;
                }
            } else if pressed(1) || pressed(2) {
                *at = cycle(*at, n, pressed(2))
            } else {
                *at = (*at).min(n - 1);
                let a = rows[*at].0;
                if pressed(3) || pressed(4) || pressed(5) {
                    let result = self.operate(a, pressed(5), !pressed(3), ped, at);
                    if !matches!(&result,Ok(msg) if msg.is_empty()) {
                        words = Some(result);
                    }
                    if matches!(a, Action::Vehicle(_)) && pressed(5) {
                        open = None;
                    }
                }
            }
        }
        if before.is_some() && open.is_some() && (open != before || pressed(5)) {
            sound("move");
        }
        if open.is_some() || before.is_some() {
            for control in MENU_CONTROLS.into_iter().chain([
                "INPUT_PHONE_UP",
                "INPUT_PHONE_DOWN",
                "INPUT_PHONE_LEFT",
                "INPUT_PHONE_RIGHT",
                "INPUT_PHONE_SELECT",
                "INPUT_PHONE_CANCEL",
                "INPUT_GAME_MENU_ACCEPT",
                "INPUT_GAME_MENU_CANCEL",
            ]) {
                let () = native!(
                    natives::DISABLE_CONTROL_ACTION,
                    0i32,
                    people::joaat(control),
                    true
                );
            }
        }
        *MENU.lock().unwrap_or_else(|e| e.into_inner()) = open;
        *MENU_TIER.lock().unwrap_or_else(|e| e.into_inner()) = self.tier;
        if open.is_none() {
            self.phone_menu = false;
            if let Some(c) = self.guards.bridge.channel() {
                c.screen.store(0, std::sync::atomic::Ordering::SeqCst);
            }
        }
        self.guards.display(now, open.is_some(), self.phone_menu);
        if open.is_some() {
            self.refresh_app();
        }
        if let Some(Ok(words) | Err(words)) = words {
            say(words);
        }
    }
}

/// Whether key `vk` is held now: from Windows, or from ViceHook's key feed. Windows misses keys while ViceHook keeps
/// them from the game (an open menu: 2026-12-09, the menu took no keys at all); the feed misses keys larp doesn't map
/// to the pad (T, G, Y). Either one is enough.
fn key_down(vk: usize) -> bool {
    // SAFETY: a plain key-state query.
    let windows =
        (unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(vk as i32) }
            as u16)
            & 0x8000
            != 0;
    windows || crate::key_held(vk)
}

/// The game owns social focus. When it supplies no target, either a lock
/// or an aimed ray on a guard must suppress nearby car prompts. A guard
/// crossing the line of fire still blocks the shot while an NPC has focus.
fn guard_targets(
    target: Option<Guid>,
    lock: Option<Guid>,
    hit: Option<Guid>,
    aiming: bool,
    protected: impl Fn(Guid) -> bool,
) -> (Option<Guid>, bool) {
    let social = target.filter(|p| protected(*p));
    let locked = lock.filter(|p| protected(*p));
    let crossing = hit.filter(|p| protected(*p));
    let focused = if target.is_some() {
        social
    } else {
        locked.or(crossing.filter(|_| aiming))
    };
    (focused, social.or(locked).or(crossing).is_some())
}

#[test]
fn guard_focus_and_direct_shots_are_separate() {
    let guard = Guid { low: 1, high: 1 };
    let other = Guid { low: 2, high: 1 };
    let g = Some(guard);
    let n = Some(other);
    let check =
        |target, lock, hit, aiming| guard_targets(target, lock, hit, aiming, |p| p == guard);
    assert_eq!(check(g, None, None, false), (g, true));
    assert_eq!(check(None, g, n, true), (g, true));
    assert_eq!(check(None, n, g, true), (g, true));
    assert_eq!(check(None, None, g, false), (None, true));
    assert_eq!(check(n, n, g, true), (None, true));
    assert_eq!(check(n, n, n, true), (None, false));
    assert_eq!(check(None, None, None, true), (None, false));
}

fn direct_firearm(weapon: u32, armed: bool) -> bool {
    match menu::catalog::WEAPONS
        .iter()
        .find(|class| class.keys.contains(&weapon))
        .map(|c| c.name)
    {
        Some("Explosives" | "Launchers" | "Melee" | "Sports gear" | "Equipment") => false,
        Some("Special") | None => armed,
        Some(_) => true,
    }
}

#[test]
fn direct_shots_exclude_explosives_and_fire() {
    for weapon in [0xC24E18BF, 0x517AB3F0, 0x25EAE03C] {
        assert!(!direct_firearm(weapon, true));
    }
    for tier in menu::TIERS {
        assert!(direct_firearm(tier.weapon, false));
    }
    assert!(direct_firearm(0, true));
    assert!(!direct_firearm(0, false));
}

fn aim_lock() -> Option<Guid> {
    let player: i32 = native!(natives::GET_PLAYER_INDEX);
    let mut target = Guid::default();
    let locked: bool = native!(natives::GET_PLAYER_TARGET_ENTITY, player, &raw mut target);
    if locked && target.some().is_some() {
        return Some(target);
    }
    let mut free = Guid::default();
    let aiming: bool = native!(
        natives::GET_ENTITY_PLAYER_IS_FREE_AIMING_AT,
        player,
        &raw mut free
    );
    if aiming && free.some().is_some() {
        return Some(free);
    }
    None
}

fn say(words: impl Into<String>) {
    let words = words.into();
    tracing::info!(words, "persistent bodyguards");
    *NOTICE.lock().unwrap_or_else(|e| e.into_inner()) = Some((words, Instant::now()));
}

fn flight(pushed: [f32; 3], (pitch, yaw): (f32, f32), far: f32) -> Vec3 {
    let [side, forward, up] = pushed;
    // No faster across than straight on.
    let far = far / (side * side + forward * forward + up * up).sqrt().max(1.0);
    Vec3::new(
        (-yaw.sin() * pitch.cos() * forward + yaw.cos() * side) * far,
        (yaw.cos() * pitch.cos() * forward + yaw.sin() * side) * far,
        (pitch.sin() * forward + up) * far,
    )
}

/// Whether `p` is in your own relationship group (a companion along with you, such as Jason or Lucia in a mission).
fn on_my_side(p: Guid, me: Guid) -> bool {
    let mine: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, me);
    let theirs: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, p);
    mine != 0 && mine == theirs
}
