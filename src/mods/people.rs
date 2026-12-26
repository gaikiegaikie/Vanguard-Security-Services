//! Bodyguards and guard posts. Ported from Kerosene 0.9.2
//! (`src/npc.cpp`, `src/bodyguards.cpp`; MIT License, Copyright (c) 2026 ACDevkit and the Kerosene contributors):
//! the natives and their neutral task arguments are its, the bodyguard is a small part of its watchdog (one
//! relationship group with you, your ped group, stand-and-fight combat settings).

use std::time::{Duration, Instant};

use super::natives::{self, Guid, Vec3, native};
use super::{exists, player};
use crate::vh;

/// The most bodyguards at once (Kerosene's: one per formation slot).
pub(super) const MOST_GUARDS: usize = 8;

/// Kerosene's combat settings for "stand and fight" (build 1.0.2.1 ids, `src/builds/b1794606036.h`).
const PROFESSIONAL: i32 = 2;

pub(super) fn joaat(text: &str) -> u32 {
    let mut h: u32 = 0;
    for b in text.to_ascii_lowercase().bytes() {
        h = h.wrapping_add(u32::from(b));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// Makes a ped of `model` at `at`, facing `heading`, through ViceHook's `spawnPed` (it waits for the game's async
/// create). Loaded first, let go after; the ped is made the script's so it stays.
pub(super) fn spawn(model: u64, at: Vec3, heading: f32) -> Result<Guid, String> {
    let hook = vh::get().ok_or("ViceHook is not there")?;
    let spawn = hook.spawn_ped.ok_or("This ViceHook cannot spawn peds")?;
    let valid: bool = native!(natives::IS_MODEL_VALID, model);
    let is_ped: bool = native!(natives::IS_MODEL_A_PED, model);
    if !valid || !is_ped {
        return Err("Not a ped in this game".into());
    }
    let () = native!(natives::REQUEST_MODEL, model);
    for _ in 0..200 {
        let loaded: bool = native!(natives::HAS_MODEL_LOADED, model);
        if loaded {
            break;
        }
        (hook.wait)(0);
    }
    let ready: bool = native!(natives::HAS_MODEL_LOADED, model);
    if !ready {
        let () = native!(natives::RELEASE_MODEL, model);
        return Err("Guard model still loading. Try again.".into());
    }
    let mut out = [0u64; 2];
    let made = spawn(model, vh::Vector3::new(at.x, at.y, at.z), heading, &mut out) != 0;
    let () = native!(natives::RELEASE_MODEL, model);
    let ped = Guid {
        low: out[0],
        high: out[1],
    };
    tracing::info!(
        model = format_args!("{model:#018x}"),
        made,
        "mod menu: ped spawn"
    );
    if !made || ped.some().is_none() {
        return Err("The game didn't make the guard".into());
    }
    let () = native!(natives::SET_ENTITY_AS_MISSION_ENTITY, ped, true, true);
    // A ped from spawnPed starts hidden (Kerosene's createPed shows each one): shown.
    let () = native!(natives::SET_ENTITY_VISIBLE, ped, true);
    Ok(ped)
}

/// Keeps the task given next from being cancelled by the ped's own reactions.
fn hold(npc: Guid) {
    let () = native!(natives::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, npc, true);
    let () = native!(natives::SET_PED_KEEP_TASK, npc, true);
}

/// Social prompts must stay blocked while the game changes tasks or group membership.
pub(super) fn block_social(p: Guid) {
    if natives::has(natives::BLOCK_ENTITY_INTERACTION) {
        let () = native!(natives::BLOCK_ENTITY_INTERACTION, p, true);
    }
    if natives::has(natives::PREVENT_ENTITY_INTERACTION) {
        let () = native!(natives::PREVENT_ENTITY_INTERACTION, p, true);
    }
    // Per-entity lock-on slots only. Leave all other NPCs and their labels alone.
    if natives::has(natives::SET_ENTITY_INTERACTION_ENABLED) {
        for slot in 0..16i32 {
            let () = native!(
                natives::SET_ENTITY_INTERACTION_ENABLED,
                p,
                slot,
                false,
                false
            );
        }
    }
}
/// Weapon assigned by the guard's contract tier.
static OWN: std::sync::Mutex<Vec<(Guid, u32)>> = std::sync::Mutex::new(Vec::new());

fn own_weapon(p: Guid) -> Option<u32> {
    OWN.lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|(q, _)| *q == p)
        .map(|(_, w)| *w)
}

fn set_own(p: Guid, own: Option<u32>) {
    let mut all = OWN.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|(q, _)| *q != p);
    if let Some(w) = own {
        all.push((p, w));
    }
}

fn chosen_for(p: Guid) -> u32 {
    own_weapon(p).unwrap_or(0)
}

/// Kerosene's "stand and fight" combat attributes for build 1.0.2.1: on, then off.
const FIGHT_ON: [i32; 13] = [7, 43, 38, 42, 48, 50, 54, 23, 115, 75, 61, 127, 113];
const FIGHT_OFF: [i32; 20] = [
    8, 15, 16, 17, 19, 25, 64, 65, 76, 78, 80, 90, 96, 102, 122, 123, 124, 144, 145, 13,
];
/// Its combat floats: last-man flee, bullet reaction, stumble, disarm, minimum distance, start stand-and-fire
/// distance, most shooting distance, charge times.
const FIGHT_FLOATS: [(i32, f32); 9] = [
    (8, 0.0),
    (7, 0.0),
    (69, 0.0),
    (12, 0.0),
    (44, 0.0),
    (55, 250.0),
    (30, 100.0),
    (61, 100_000.0),
    (62, 100_000.0),
];
const STATIONARY: i32 = 0;
const WILL_ADVANCE: i32 = 2;
const USE_COVER: i32 = 102;
const VERY_FAR: i32 = 3;
const NEVER_LOSE_TARGET: i32 = 1;
/// Relationship levels (0..=5 in 1.0.2.1, as horizonteam2026-dev/persistent-bodyguard-vn reads them): companion.
const REL_COMPANION: i32 = 0;
/// The name the guards' own relationship group is made under.
const GUARD_GROUP_NAME: &str = "PB_BODYGUARDS";
/// A TAKEDOWN target is fought until down, gone or this far from you.
const TAKEDOWN_RANGE: f32 = 120.0;
/// A guard further than this from a TAKEDOWN target runs after it, until within [`CHASE_TO`].
const CHASE_FROM: f32 = 22.0;
const CHASE_TO: f32 = 12.0;
/// Their health (Kerosene's "Tough").

/// A ped at or under this health is down (peds are left at 6-10 health, not flagged dead).
const DOWN_HEALTH: i32 = 20;
/// Threats looked for within this of you; a guard further than [`CATCH_UP`] is put back beside you.
const THREAT_RADIUS: f32 = 70.0;

/// A foe calm for this long is forgotten.
const FORGET: Duration = Duration::from_secs(15);
/// The pose a staying guard stands in: the scenario "Arms Crossed (Female, Male) #1" (Kerosene's scenario list).
const ARMS_CROSSED: u32 = 0x03F4_C5C7;
// The Fleeca bank guard's own scenario is 0xCE7F7450 (read off the Key Lento guard, 2026-12-09), but like every
// scenario it puts the weapon away, so an armed guard stands still with its weapon instead.

/// Stands `p` still on guard (snapped into it, no intro): the police guard pose armed, arms crossed when not.
fn stand_guard(p: Guid, armed: bool) {
    let before: bool = native!(natives::IS_PED_ARMED, p, 6i32);
    let () = native!(natives::CLEAR_PED_TASKS_IMMEDIATELY, p, false, false);
    // Weapon in hand or away first, always (2026-12-09: a holstered guard kept the gun it drew in the fight).
    arm(p, armed);
    if armed {
        // A scenario puts the weapon away (Arm while staying showed nothing in hand, the bank guard's pose too):
        // armed, it stands still holding its weapon instead.
        let () = native!(natives::TASK_STAND_STILL, p, -1i32);
    } else {
        let () = native!(
            natives::TASK_START_SCENARIO_IN_PLACE_HASH,
            p,
            ARMS_CROSSED,
            -1i32,
            false,
            0u32,
            -1.0f32,
            false
        );
    }
    let after: bool = native!(natives::IS_PED_ARMED, p, 6i32);
    tracing::info!(armed, before, after, "mod menu: bodyguard: stands guard");
}

/// An own weapon as saved: `-` for none, else hex.
fn own_text(own: Option<u32>) -> String {
    own.map_or_else(|| "-".into(), |w| format!("{w:#010x}"))
}

/// Formation slots around you: x right, y forward (metres).
const SLOTS: [(f32, f32); MOST_GUARDS] = [
    (-1.4, -1.2),
    (1.4, -1.2),
    (-2.4, -2.6),
    (2.4, -2.6),
    (0.0, -3.0),
    (-3.4, -0.2),
    (3.4, -0.2),
    (0., -4.4),
];

pub(super) fn coords(e: Guid) -> Vec3 {
    native!(natives::GET_ENTITY_COORDS, e, true)
}
fn offset(e: Guid, x: f32, y: f32) -> Vec3 {
    native!(
        natives::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS,
        e,
        Vec3::new(x, y, 0.0)
    )
}
fn speed(e: Guid) -> f32 {
    native!(natives::GET_ENTITY_SPEED, e)
}
fn vehicle(p: Guid) -> Option<Guid> {
    let v: Guid = native!(natives::GET_VEHICLE_PED_IS_IN, p, false);
    v.some()
}
/// The two story protagonists' models (player_story000_00 Lucia, _01 Jason; Menyoo's ped list).
const PARTNERS: [u64; 2] = [0x6B13_B6B4_3F95_9856, 0xFBF1_DAE4_1545_B75D];

/// Lucia or Jason (whoever you aren't): never a foe, a mark or a takedown target (2026-12-16: guards attacked Lucia,
/// and she killed one).
pub(super) fn is_partner(p: Guid) -> bool {
    let model: u64 = native!(natives::GET_ENTITY_MODEL, p);
    PARTNERS.contains(&model)
}

pub(super) fn down(p: Guid) -> bool {
    if !exists(p) {
        return true;
    }
    let dead: bool = native!(natives::IS_ENTITY_DEAD, p);
    let health: i32 = native!(natives::GET_ENTITY_HEALTH, p);
    dead || health <= DOWN_HEALTH
}
fn aimed_at(p: Guid, who: Guid) -> bool {
    natives::has(natives::IS_PED_TARGETTING_ENTITY)
        && native!(natives::IS_PED_TARGETTING_ENTITY, p, who)
}
fn keep_weapon(carry: bool, threat: bool, fists: bool, medic: bool) -> bool {
    !medic && !fists && (carry || threat)
}
#[test]
fn carry_is_independent_of_combat() {
    assert!(keep_weapon(true, false, false, false));
    assert!(!keep_weapon(false, false, false, false));
    assert!(keep_weapon(false, true, false, false));
    assert!(!keep_weapon(true, true, true, false));
    assert!(!keep_weapon(true, false, false, true));
}
fn punch_target(
    unarmed: bool,
    near: bool,
    directed: bool,
    damaged: bool,
    recent_shot: bool,
) -> bool {
    unarmed && near && !recent_shot && (directed || damaged)
}
fn melee_approach(fists: bool, stay: bool, foot: bool, chasing: bool, gap: f32) -> bool {
    fists && !stay && foot && gap > if chasing { 2.1 } else { 3.2 }
}
fn formation_allowed(brawl: bool, ordered: bool, moving: bool) -> bool {
    !brawl || ordered || moving
}
#[test]
fn fist_assist_and_spacing() {
    assert!(punch_target(true, true, true, false, false));
    assert!(punch_target(true, true, false, true, false));
    assert!(!punch_target(true, true, false, false, false));
    assert!(!punch_target(true, true, false, true, true));
    assert!(!punch_target(false, true, true, true, false));
    assert!(!punch_target(true, false, true, true, false));
    assert!(!formation_allowed(true, false, false));
    assert!(formation_allowed(true, true, false));
    assert!(formation_allowed(true, false, true));
    assert!(formation_allowed(false, false, false));
    assert!(melee_approach(true, false, true, false, 7.));
    assert!(!melee_approach(true, false, true, true, 1.9));
    assert!(!melee_approach(true, true, true, false, 7.));
    assert!(!melee_approach(true, false, false, false, 7.));
}
// Some(true) is a fist response, Some(false) an armed response.
fn response(
    gun: bool,
    engaged: bool,
    melee: bool,
    hit: bool,
    started: bool,
    close: bool,
    shot: bool,
) -> Option<bool> {
    if started || ((gun || shot) && (engaged || hit)) {
        Some(false)
    } else if melee || (close && (hit || engaged)) {
        Some(true)
    } else {
        None
    }
}
#[test]
fn directed_threat_and_response() {
    assert_eq!(
        response(true, false, false, false, false, true, false),
        None
    );
    assert_eq!(
        response(true, true, false, false, false, false, false),
        Some(false)
    );
    assert_eq!(
        response(true, false, false, true, false, false, false),
        Some(false)
    );
    assert_eq!(
        response(false, false, false, true, false, false, true),
        Some(false)
    );
    assert_eq!(
        response(false, true, true, false, false, true, false),
        Some(true)
    );
    assert_eq!(
        response(false, false, false, true, false, true, false),
        Some(true)
    );
    assert_eq!(
        response(false, false, false, false, true, true, false),
        Some(false)
    );
}
fn in_combat(p: Guid, with: Guid) -> bool {
    native!(natives::IS_PED_IN_COMBAT, p, with)
}

/// Whether `n` bytes at `at` can be read.
fn readable(at: u64, n: usize) -> bool {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery,
    };
    if at < 0x10000 || at.checked_add(n as u64).is_none() {
        return false;
    }
    let mut page = at & !0xFFF;
    while page < at + n as u64 {
        // SAFETY: a query about our own address space.
        let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        let got = unsafe {
            VirtualQuery(
                page as *const _,
                &mut info,
                size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if got == 0
            || info.State != MEM_COMMIT
            || info.Protect & (PAGE_GUARD | PAGE_NOACCESS) != 0
            || info.Protect & 0xEE == 0
        {
            return false;
        }
        page += 0x1000;
    }
    true
}

/// The peds the game knows are around `me` (GET_PED_NEARBY_PEDS writes a pointer to its own array: {type, ?,
/// count, ?, element type, then 16-byte references}; Kerosene's reading, seen in game 2026-12-02).
pub(super) fn nearby_peds(me: Guid) -> Vec<Guid> {
    let mut buf = [0u64; 8];
    let () = native!(natives::GET_PED_NEARBY_PEDS, me, buf.as_mut_ptr(), -1i32);
    let array = buf[0];
    if !readable(array, 0x30) {
        return Vec::new();
    }
    // SAFETY: checked readable just above.
    let count = unsafe { *((array + 16) as *const u64) };
    if count == 0 || count > 512 || !readable(array + 0x28, count as usize * 16) {
        return Vec::new();
    }
    (0..count)
        .map(|i| {
            // SAFETY: inside the range checked above.
            let at = (array + 0x28 + i * 16) as *const u64;
            unsafe {
                Guid {
                    low: *at,
                    high: *at.add(1),
                }
            }
        })
        .filter(|g| g.some().is_some())
        .collect()
}

/// One bodyguard and what it is doing.
struct Guard {
    mode: Mode,
    delayed: Option<Instant>,
    cover: Option<Vec3>,
    next_gear: Option<Instant>,
    muzzle: bool,
    medical: bool,
    anchored: bool,
    rising: Option<Rising>,
    movement_check: Option<MovementCheck>,
    retried_rise: bool,

    recovery: RecoveryClock,
    ped: Guid,
    /// Who it was told to fight.
    target: Option<Guid>,
    /// The pace of its follow task (1 walk, 2 run, 3 sprint); 0: none.
    pace: u8,
    tasked: Option<Instant>,
    regroup: Option<Instant>,
    retry_move: Option<Instant>,
    shelter: Option<MoveToCover>,
    next_shelter: Option<Instant>,
    last_fire: Option<Instant>,
    ordered: bool,
    stuck: Option<Instant>,
    last_distance: f32,
    ride: Option<Guid>,
    seat_since: Option<Instant>,
    exit_since: Option<Instant>,
    dead_at: Option<Instant>,
    /// Told to stay (aim at it, T): stands where it is, still fights.
    stay: bool,
    /// The guard post it stands at (index in the posts).
    post: Option<usize>,
    /// A posted guard you gave an order (stay or follow): not put back on its post until it is let go far away.
    free: bool,
    /// Weapon in hand (Y toggles).
    armed: bool,
    carry: bool,
    next_draw: Option<Instant>,
    /// A posted guard walking back to its post after a fight: since when.
    returning: Option<Instant>,
    /// Aim diagnostic (2026-12-14): last time this guard's aim was logged.
    aim_logged: Option<Instant>,
    /// Running after a TAKEDOWN target that is too far to shoot.
    chasing: bool,
    /// When it was last told to walk to your car and get in.
    enter_told: Option<Instant>,
    /// The menu's weapon this guard was last handed (tried once each: a refusal is not tried again and again).
    given: u32,
}

/// The pistol a guard with no gun at all is handed (Klose K17, VISE's example key; in the weapons list).
const FALLBACK_GUN: u32 = 0x5875_B5DC;

/// A guard with no gun at all (2026-12-16 log: two guards taken back after a reload had none, `weapon=0`, and stood
/// still on TAKEDOWN): the loadout again, then the menu's weapon or a pistol through ViceHook's giveWeapon (which waits
/// a few frames). The gun it has now, or 0.
fn rearm(p: Guid, chosen: u32) -> u32 {
    // Once in 30 s a guard: a fight is ordered again and again, and giveWeapon waits frames each time.
    static TRIED: std::sync::Mutex<Vec<(Guid, Instant)>> = std::sync::Mutex::new(Vec::new());
    {
        let mut tried = TRIED.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        tried.retain(|(_, at)| now - *at < Duration::from_secs(30));
        if tried.iter().any(|(q, _)| *q == p) {
            return 0;
        }
        tried.push((p, now));
    }
    let key = if chosen != 0 { chosen } else { FALLBACK_GUN };
    let got = vh::get().and_then(|h| h.give_weapon).is_some_and(|give| {
        give(
            vh::Entity {
                a: p.low,
                b: p.high,
            },
            key,
        ) != 0
    });
    let has: bool = native!(natives::HAS_PED_WEAPON, p, key, 0i32, false);
    tracing::info!(
        weapon = format_args!("{key:#010x}"),
        got,
        has,
        "mod menu: bodyguard: had no gun: handed one"
    );
    if got || has { key } else { 0 }
}

/// Puts a weapon in `p`'s hand (its best), or puts it away.
fn arm(p: Guid, armed: bool) {
    let weapon: u32 = if armed {
        let chosen = chosen_for(p);
        if chosen != 0 && native!(natives::HAS_PED_WEAPON, p, chosen, 0i32, false) {
            chosen
        } else {
            rearm(p, chosen)
        }
    } else {
        let unarmed: u32 = native!(natives::GET_DEFAULT_UNARMED_WEAPON_HASH, p);
        if unarmed != 0 {
            unarmed
        } else {
            joaat("weapon_unarmed")
        }
    };
    if weapon != 0 {
        let () = native!(
            natives::SET_CURRENT_PED_WEAPON,
            p,
            weapon,
            true,
            0i32,
            false,
            false,
            0i32
        );
    }
    tracing::info!(
        armed,
        weapon = format_args!("{weapon:#010x}"),
        "mod menu: bodyguard: weapon set"
    );
}

impl Guard {
    fn new(ped: Guid) -> Guard {
        Guard {
            mode: Mode::Spread,
            delayed: None,
            cover: None,
            next_gear: None,
            muzzle: false,
            medical: false,
            anchored: false,
            rising: None,
            movement_check: None,
            retried_rise: false,
            recovery: RecoveryClock::default(),
            ped,
            target: None,
            pace: 0,
            tasked: None,
            regroup: None,
            retry_move: None,
            shelter: None,
            next_shelter: None,
            last_fire: None,
            ordered: false,
            stuck: None,
            last_distance: 0.0,
            ride: None,
            seat_since: None,
            exit_since: None,
            dead_at: None,
            aim_logged: None,
            chasing: false,
            given: 0,
            enter_told: None,
            stay: false,
            post: None,
            free: false,
            armed: false,
            carry: false,
            next_draw: None,
            returning: None,
        }
    }
    fn since(t: Option<Instant>, now: Instant) -> Duration {
        t.map_or(Duration::MAX, |t| now - t)
    }
}

/// Your bodyguards: they follow you in formation, ride with you, fight anyone who attacks you or them, catch up
/// after a teleport and never turn on you (Kerosene's watchdog, run every 300 ms).
#[derive(Default)]
pub(super) struct Guards {
    ops: Ops,

    pub(super) bridge: crate::service::Link,
    pending: Option<(Vec<Member>, crate::service::Checkout)>,
    arrivals: Vec<Arrival>,
    next_arrival: Option<Instant>,
    pub(super) quantity: usize,
    shuffle: std::hash::RandomState,
    clock: Option<i64>,
    next_clock: Option<Instant>,
    next_hud: Option<Instant>,
    pub(super) selected: usize,

    list: Vec<Guard>,
    foes: Vec<(Guid, Instant)>,
    /// Foes that are only someone who would not leave a post, with that post's guard: only it fights them, until they
    /// attack you or hurt a guard (2026-12-12: one such person drew all eleven guards off their posts).
    intruders: Vec<(Guid, Guid)>,
    next: Option<Instant>,
    /// What was logged last: peds the game listed around you, foes (logged when they change).
    logged: (usize, usize),
    /// Story allies guarded at the last scan (logged when it changes).
    logged_allies: usize,
    next_regroup: Option<Instant>,
    /// Stay here (the menu's toggle): no following, riding or catching up; they still fight.
    stay: bool,

    /// Your bodyguards as saved (`PersistentBodyguards\bodyguards.txt`): made again after a restart, taken back after a reload.
    roster: Option<Vec<Member>>,
    next_roster: Option<Instant>,
    save_vitals: Option<Instant>,
    vitals_dirty: bool,
    first_tick: Option<Instant>,
    /// The guards' own relationship group (made once a run).
    guard_group: Option<u32>,
    /// People you told the guards to take down (TAKEDOWN): foes until down, gone or far.
    marked: Vec<Guid>,
    watching: Option<Guid>,
    /// MARK (2026-12-16): people you marked, each with its map marker (ViceHook's id, 0: none); TAKEDOWN with nobody
    /// aimed at sends the guards after all of them.
    /// Each with its model: a despawned person's handle can be given to someone new (2026-12-16: guards chased "the
    /// wrong marker"), so a mark whose handle now holds another model is dropped.
    to_mark: Vec<(Guid, i32, u64)>,
    /// A car order one guard is carrying out (2026-12-21): the guard, and the errand.
    errand: Option<(Guid, Errand)>,
    /// FOLLOW ME IN THIS CAR: the car, and the one guard who drives it after you (v4: the rest stay with you).
    chosen_car: Option<Guid>,
    chosen_driver: Option<Guid>,
    /// A small blue dot on the map and minimap for each guard (2026-12-21): guard, ViceHook's marker id (0: none made).
    dots: Vec<(Guid, i32)>,
    /// The DRIVE ME driver is back in your group (you got in): the regroup keeps it there.
    driver_rejoined: bool,
}

/// ViceHook's VH_MARKER_FRIENDLY: BLIP_STYLE_FRIENDLY, a small blue dot (seen drawn on map and minimap).
const DOT_STYLE: u32 = 0xFAAB_68A9;

/// A car order from the ORDERS list on a car you aim at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CarOrder {
    /// Take it (the driver pulled out), bring it to you if you are far, park, get out, the driver's door left open.
    #[allow(dead_code)]
    Steal,
    /// Take the wheel; once you are in, drive to the waypoint, careful.
    DriveMe,
    /// Guards your car has no seat for ride in this one after you.
    Follow,
    /// The follow car's driver gets out and follows you on foot again.
    Release,
}

/// An order to the guard driving you (the DRIVER list).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DriverOrder {
    Faster,
    Slower,
    Stop,
    Go,
    NewWaypoint,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Errand {
    /// Getting to the car's wheel (`then`: what to do once there), since when, last told when, driver told out.
    Board {
        car: Guid,
        then: CarOrder,
        since: Instant,
        told: Option<Instant>,
    },
    /// Bringing the car to you: last told when, since when.
    Bring {
        car: Guid,
        told: Option<Instant>,
        since: Instant,
    },
    /// Stopped beside you: getting out once the car is still (since when).
    Park { car: Guid, since: Instant },
    /// Waiting for you to get in, or driving you: where to (None: no waypoint yet), the speed step, stopped, last told.
    /// `boarding`: since when it waits for the other guards to get in (v2: it drove off without them).
    Drive {
        car: Guid,
        to: Option<Vec3>,
        step: usize,
        stopped: bool,
        told: Option<Instant>,
        rode: bool,
        boarding: Option<Instant>,
    },
}

impl Errand {
    fn car(&self) -> Guid {
        match *self {
            Errand::Board { car, .. }
            | Errand::Bring { car, .. }
            | Errand::Park { car, .. }
            | Errand::Drive { car, .. } => car,
        }
    }
}

/// The driver's seat (as GTA V; the player's own seat read -1 in game, `driver_seat` log).
const DRIVER_SEAT: i32 = -1;
/// Driving you: speed steps (m/s), starting at the second; careful style (GTA V's "normal": stops at lights).
const SPEEDS: [f32; 5] = [8.0, 13.0, 18.0, 25.0, 34.0];
const CAREFUL: i32 = 786_603;
/// TASK_ENTER_VEHICLE's flags: 0, walking to the door (2026-12-21: 8, GTA V's JackAnyone, put the guard straight in
/// the seat from 6 m in VI). Reserved for parked escort vehicles.
const WALK_IN: i32 = 0;

fn waypoint() -> Option<Vec3> {
    if !natives::has(natives::IS_WAYPOINT_ACTIVE) || !natives::has(natives::GET_WAYPOINT_COORDS) {
        return None;
    }
    let set: bool = native!(natives::IS_WAYPOINT_ACTIVE);
    let to: Vec3 = native!(natives::GET_WAYPOINT_COORDS);
    (set && to.finite()).then_some(to)
}

pub(super) fn on_bike(p: Guid) -> bool {
    natives::has(natives::IS_PED_ON_ANY_BIKE) && native!(natives::IS_PED_ON_ANY_BIKE, p)
}

/// The first free passenger seat of `car` (0, the front one, first).
pub(super) fn passenger_seat(car: Guid) -> Option<i32> {
    (0..capacity(car)).find(|s| vacant(car, *s))
}

fn flat(a: Vec3, b: Vec3) -> f32 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
}

fn driver_of(car: Guid) -> Option<Guid> {
    if !natives::has(natives::GET_PED_IN_VEHICLE_SEAT) {
        return None;
    }
    let d: Guid = native!(natives::GET_PED_IN_VEHICLE_SEAT, car, DRIVER_SEAT);
    d.some().filter(|d| exists(*d))
}

fn drive_to(g: Guid, car: Guid, to: Vec3, pace: f32, stop: f32) {
    let () = native!(
        natives::TASK_VEHICLE_DRIVE_TO_COORD,
        g,
        car,
        to,
        pace,
        1i32,
        0u32,
        CAREFUL,
        stop,
        -1.0f32
    );
}

/// A saved bodyguard: its model and weapon set, and the ped it is this run (with the game process it was made in).
#[derive(Clone, Copy)]
struct Member {
    revives: u32,
    bleed: u32,

    recovered_at: Option<i64>,
    call: usize,
    until: i64,
    active: bool,
    health: i32,
    armor: i32,
    model: u64,
    tier: usize,
    pid: u32,
    ped: Guid,
    /// Its own weapon from the LOADOUT list (2026-12-21); None: the menu's Weapon row.
    own: Option<u32>,
}

fn roster_file() -> std::path::PathBuf {
    crate::data_dir().join("contracts-v1.txt")
}

fn load_roster() -> Vec<Member> {
    let text = std::fs::read_to_string(roster_file()).unwrap_or_default();
    decode(&text)
}
fn decode(text: &str) -> Vec<Member> {
    use crate::menu::{GUARDS, TIERS};
    let mut used = Vec::new();
    let mut models = Vec::new();
    text.lines()
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            let hex = |i: usize| u64::from_str_radix(w.get(i)?.trim_start_matches("0x"), 16).ok();
            let old = hex(0)?;
            let until = w.get(6)?.parse().ok()?;
            let active = *w.get(7)? == "1";
            let legacy = w.len() == 10 || w.len() == 9;
            let tier = if legacy {
                settings().legacy_tier
            } else {
                w.get(10)
                    .and_then(|v| v.parse::<usize>().ok())
                    .filter(|n| *n < TIERS.len())
                    .unwrap_or(0)
            };
            let spec = TIERS[tier];
            let health = w.get(8)?.parse::<i32>().ok()?.clamp(1, spec.hp);
            let armor = if legacy || w.len() < 14 {
                spec.armor
            } else {
                w.get(11)
                    .and_then(|v| v.parse::<i32>().ok())
                    .unwrap_or(0)
                    .clamp(0, spec.armor)
            };
            let health = if legacy && health == 400 {
                spec.hp
            } else {
                health
            };
            let call = w
                .get(9)
                .and_then(|v| v.parse::<usize>().ok())
                .filter(|c| *c < CALLS.len() && !used.contains(c))
                .unwrap_or_else(|| pick_call(&used));
            // Keep each retired model in its original slot regardless of roster order.
            let preferred = match old {
                0x3282AC605A54387E | 0x37E46824DE0001A9 => GUARDS[4].1,
                0xF7A6C86F38CFFD2D | 0x05FE32FB3876D61D => GUARDS[5].1,
                0x40C17C1590B37EBE => GUARDS[6].1,
                0xE29F89F31D9CFBDA => GUARDS[7].1,
                _ => old,
            };
            let model = GUARDS
                .iter()
                .find(|(_, m)| *m == preferred && !models.contains(m))
                .or_else(|| GUARDS.iter().find(|(_, m)| !models.contains(m)))?
                .1;
            models.push(model);
            used.push(call);
            Some(Member {
                revives: w.get(13).and_then(|x| x.parse().ok()).unwrap_or(0),
                bleed: w
                    .get(14)
                    .and_then(|x| x.parse::<u32>().ok())
                    .unwrap_or(0)
                    .min(300),
                recovered_at: if active {
                    None
                } else {
                    w.get(12)
                        .and_then(|v| v.parse::<i64>().ok())
                        .filter(|v| *v > 0)
                },
                call,
                until,
                active,
                health,
                armor,
                model,
                tier,
                pid: if model != old {
                    0
                } else {
                    w.get(2).and_then(|x| x.parse().ok()).unwrap_or(0)
                },
                ped: Guid {
                    low: hex(3).unwrap_or(0),
                    high: hex(4).unwrap_or(0),
                },
                own: Some(spec.weapon),
            })
        })
        .take(MOST_GUARDS)
        .collect()
}

fn encode(roster: &[Member]) -> String {
    roster
        .iter()
        .map(|m| {
            format!(
                "{:#018x} 0 {} {:016x} {:016x} {} {} {} {} {} {} {} {} {} {}\n",
                m.model,
                m.pid,
                m.ped.low,
                m.ped.high,
                own_text(m.own),
                m.until,
                m.active as u8,
                m.health,
                m.call,
                m.tier,
                m.armor,
                m.recovered_at.unwrap_or(0),
                m.revives,
                m.bleed
            )
        })
        .collect()
}
fn write_roster(path: &std::path::Path, roster: &[Member]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, encode(roster))?;
    std::fs::rename(temp, path)
}
fn save_roster(roster: &[Member]) -> bool {
    if let Err(e) = write_roster(&roster_file(), roster) {
        tracing::error!(?e, "contract save failed");
        super::say("Contract save failed");
        return false;
    }
    true
}

/// No fear: only our tasks (follow, or fight), stand-and-fight combat.
fn harden(p: Guid) {
    hold(p);
    let () = native!(natives::SET_PED_ACCURACY, p, 100i32);
    let () = native!(natives::SET_PED_SHOOT_RATE, p, 400i32);
    let () = native!(natives::SET_PED_COMBAT_ABILITY, p, PROFESSIONAL);
    let () = native!(natives::SET_PED_COMBAT_MOVEMENT, p, STATIONARY);
    let () = native!(natives::SET_PED_COMBAT_RANGE, p, VERY_FAR);
    let () = native!(natives::SET_PED_TARGET_LOSS_RESPONSE, p, NEVER_LOSE_TARGET);
    for id in FIGHT_ON {
        let () = native!(natives::SET_PED_COMBAT_ATTRIBUTES, p, id, true);
    }
    for id in FIGHT_OFF {
        let () = native!(natives::SET_PED_COMBAT_ATTRIBUTES, p, id, false);
    }
    for (id, value) in FIGHT_FLOATS {
        let () = native!(natives::SET_COMBAT_FLOAT, p, id, value);
    }
}

/// On your side, kept there (the game puts a ped back in its model's group now and then), and you can't hurt it.
/// Degrees between `g`'s facing and the line from it to `to` (flat).
fn off_aim(ped: Guid, at: Vec3, to: Vec3) -> f32 {
    let ahead = offset(ped, 0.0, 1.0);
    let (fx, fy) = (ahead.x - at.x, ahead.y - at.y);
    let (tx, ty) = (to.x - at.x, to.y - at.y);
    let (fl, tl) = ((fx * fx + fy * fy).sqrt(), (tx * tx + ty * ty).sqrt());
    if fl < 1e-3 || tl < 1e-3 {
        return 180.0;
    }
    ((fx * tx + fy * ty) / (fl * tl))
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

/// Logs (once a second at most per guard) a guard that shoots, or faces you within 15 degrees while armed:
/// angle to you, to its target and to the foe nearest its line, so a foe behind you shows up.
#[allow(dead_code)]
fn aim_check(
    g: &mut Guard,
    me: Guid,
    here: Vec3,
    at: Vec3,
    foes: &[Guid],
    group: u32,
    now: Instant,
) {
    if g.aim_logged
        .is_some_and(|t| now - t < Duration::from_secs(1))
    {
        return;
    }
    let shooting: bool = native!(natives::IS_PED_SHOOTING, g.ped);
    let armed: bool = native!(natives::IS_PED_ARMED, g.ped, 6i32);
    let to_you = off_aim(g.ped, at, here);
    let you_m = at.far(here);
    if !shooting && !(armed && to_you < 15.0 && you_m > 1.5) {
        return;
    }
    g.aim_logged = Some(now);
    let to_target = g.target.map_or(-1.0, |t| off_aim(g.ped, at, coords(t)));
    let target_m = g.target.map_or(-1.0, |t| at.far(coords(t)));
    // The foe nearest its facing line.
    let (line_foe_deg, line_foe_m) = foes
        .iter()
        .map(|f| {
            let c = coords(*f);
            (off_aim(g.ped, at, c), at.far(c))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or((-1.0, -1.0));
    let guard_side: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, g.ped);
    let hit_you: bool = native!(
        natives::HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY,
        me,
        g.ped,
        true,
        false
    );
    tracing::info!(
        shooting,
        to_you = format_args!("{to_you:.0}"),
        you_m = format_args!("{you_m:.1}"),
        to_target = format_args!("{to_target:.0}"),
        target_m = format_args!("{target_m:.1}"),
        line_foe_deg = format_args!("{line_foe_deg:.0}"),
        line_foe_m = format_args!("{line_foe_m:.1}"),
        foes = foes.len(),
        in_combat_you = in_combat(g.ped, me),
        own_group = guard_side == group,
        hit_you,
        "mod menu: bodyguard aim"
    );
}

/// Assign the private VSS relationship group, regardless of the model's old faction.
fn make_ours(p: Guid, my_side: u32, guard_side: u32) {
    let () = native!(natives::SET_ENTITY_INVINCIBLE, p, settings().godmode);
    // Not the law (2026-12-14): a security model acts like a cop on a wanted player and aims at you.
    let () = native!(natives::SET_PED_LAW_BEHAVIOUR, p, false);
    let side = if guard_side != 0 { guard_side } else { my_side };
    if side == 0 {
        return;
    }
    let () = native!(natives::SET_PED_RELATIONSHIP_GROUP_HASH, p, side);
    let () = native!(natives::SET_PED_RELATIONSHIP_GROUP_DEFAULT_HASH, p, side);
    if my_side != 0 {
        // Keep player splash and fire damage enabled. Direct shots are stopped at input.
        let () = native!(
            natives::SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP,
            p,
            true,
            my_side
        );
    }
    if side != my_side {
        let () = native!(
            natives::SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP,
            p,
            false,
            side
        );
    }
}

fn follow(p: Guid, me: Guid, slot: usize, pace: u8) {
    let (x, y) = SLOTS[slot % MOST_GUARDS];
    let () = native!(
        natives::TASK_FOLLOW_TO_OFFSET_OF_ENTITY,
        p,
        me,
        Vec3::new(x, y, 0.0),
        f32::from(pace),
        -1i32,
        0.75f32,
        true,
        false,
        false,
        false,
        false
    );
}

fn clear_shot(p: Guid, target: Guid) -> bool {
    let mut a = coords(p);
    let mut b = coords(target);
    a.z += 1.15;
    b.z += 1.0;
    let test: i32 = native!(natives::SHAPE_TEST_LOS, a, b, -1i32, p, 7i32);
    let mut hit = Guid::default();
    let mut end = Vec3::default();
    let mut normal = Vec3::default();
    let mut entity = Guid::default();
    let state: u32 = native!(
        natives::GET_SHAPE_TEST_RESULT,
        test,
        &raw mut hit,
        &raw mut end,
        &raw mut normal,
        &raw mut entity,
        false
    );
    state == 2 && (hit.low & 255 == 0 || entity == target)
}
fn stalled_fire(task: Option<Instant>, shot: Option<Instant>, now: Instant) -> bool {
    Guard::since(task, now) >= Duration::from_secs(4)
        && Guard::since(shot, now) >= Duration::from_secs(4)
}
#[test]
fn combat_orders_and_timeout() {
    assert!(Mode::Follow.regroup_in_fight(false, 5., 5., 0.));
    assert!(Mode::Spread.regroup_in_fight(true, 2., 5., 0.));
    assert!(!Mode::Spread.regroup_in_fight(false, 2., 5., 0.));
    assert!(!Mode::Hold.regroup_in_fight(true, 25., 25., 0.));
    assert!(!Mode::Cover.regroup_in_fight(true, 25., 25., 0.));
    assert!(!Mode::Auto.regroup_in_fight(false, 10., 12., 0.));
    assert!(Mode::Auto.regroup_in_fight(false, 10., 12., 5.));
    assert!(!Mode::Auto.regroup_in_fight(true, 9., 8., 5.));
    let t = Instant::now();
    let now = t + Duration::from_secs(5);
    assert!(stalled_fire(Some(t), None, now));
    assert!(!stalled_fire(Some(t), Some(now), now));
    assert!(!stalled_fire(Some(now), None, now));
}
fn fight(g: &mut Guard, target: Guid, now: Instant, fists: bool) {
    if fists {
        let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
        arm(g.ped, false);
        g.armed = false;
        g.target = Some(target);
        g.pace = 0;
        g.tasked = Some(now);
        let () = native!(
            natives::TASK_COMBAT_PED,
            g.ped,
            target,
            0u32,
            0i32,
            0i32,
            0i32
        );
        let () = native!(natives::SET_PED_COMBAT_MOVEMENT, g.ped, WILL_ADVANCE);
        let () = native!(natives::SET_PED_COMBAT_ATTRIBUTES, g.ped, USE_COVER, false);
        return;
    }
    // A gun in hand first: a ped holding nothing stands there with a combat task (2026-12-09: told to fight, never
    // fired). Any weapon (7: melee, explosives or guns).
    let armed: bool = native!(natives::IS_PED_ARMED, g.ped, 6i32);
    let shooting: bool = native!(natives::IS_PED_SHOOTING, g.ped);
    let best: u32 = native!(natives::GET_BEST_PED_WEAPON, g.ped, false, false);
    if !armed || !g.armed {
        arm(g.ped, true);
        g.armed = true;
    }
    let () = native!(natives::REGISTER_TARGET, g.ped, target, true);
    let armed_now: bool = native!(natives::IS_PED_ARMED, g.ped, 6i32);
    tracing::info!(
        lost = g.target != Some(target),
        armed,
        armed_now,
        shooting,
        best = format_args!("{best:#010x}"),
        "mod menu: bodyguard: told to fight"
    );
    g.target = Some(target);
    g.pace = 0;
    g.tasked = Some(now);
    let () = native!(
        natives::TASK_COMBAT_PED,
        g.ped,
        target,
        0u32,
        0i32,
        0i32,
        0i32
    );
    // The task loads the profile's own settings: "stand here, never flee" put back.
    harden(g.ped);
    if g.post.is_some() || g.mode != Mode::Hold {
        // A posted guard moves freely in a fight (advances, takes cover), then walks back to its post.
        g.returning = None;
        let () = native!(natives::SET_PED_COMBAT_MOVEMENT, g.ped, WILL_ADVANCE);
        let () = native!(natives::SET_PED_COMBAT_ATTRIBUTES, g.ped, USE_COVER, true);
    }
}

impl Guards {
    pub(super) fn has_detail(&self) -> bool {
        !self.list.is_empty() || !self.arrivals.is_empty()
    }
    fn is_guard(&self, p: Guid) -> bool {
        self.list.iter().any(|g| g.ped == p)
    }

    /// (your group, the guards' group): the guards' made once a run (companions with yours both ways), and you
    /// can't be hurt by it (set each call: you may be another character now). The guards' group is yours when it
    /// could not be made.
    fn sides(&mut self, me: Guid) -> (u32, u32) {
        let my_side: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, me);
        if self.guard_group.is_none() && my_side != 0 {
            let mut made: u32 = 0;
            let ok: bool = native!(
                natives::ADD_RELATIONSHIP_GROUP,
                joaat(GUARD_GROUP_NAME),
                &raw mut made
            );
            tracing::info!(
                ok,
                group = format_args!("{made:#010x}"),
                your_side = format_args!("{my_side:#010x}"),
                "mod menu: bodyguards: own group"
            );
            if made != 0 && made != my_side {
                self.guard_group = Some(made);
            } else {
                // Not made (or no answer): don't ask every tick.
                self.guard_group = Some(0);
            }
        }
        let guard_side = match self.guard_group {
            Some(g) if g != 0 => g,
            _ => my_side,
        };
        if guard_side != my_side && my_side != 0 {
            let () = native!(
                natives::SET_RELATIONSHIP_BETWEEN_GROUPS,
                REL_COMPANION,
                guard_side,
                my_side
            );
            let () = native!(
                natives::SET_RELATIONSHIP_BETWEEN_GROUPS,
                REL_COMPANION,
                my_side,
                guard_side
            );
            let () = native!(
                natives::SET_RELATIONSHIP_BETWEEN_GROUPS,
                REL_COMPANION,
                guard_side,
                guard_side
            );
            // FriendlyFire=1 also allows guards to hurt the player.
            let () = native!(
                natives::SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP,
                me,
                settings().friendly_fire,
                guard_side
            );
        }
        (my_side, guard_side)
    }

    /// Whether a ped of group `side` is on your side (yours or the guards').
    fn friendly(&self, side: u32, my_side: u32) -> bool {
        side != 0 && (side == my_side || self.guard_group.is_some_and(|g| g != 0 && g == side))
    }

    /// Whether a bodyguard is following you near enough to take someone down (TAKEDOWN's prompt shows then).
    pub(super) fn can_take_down(&self, _: Guid) -> bool {
        false
    }

    /// TAKEDOWN: your bodyguards fight `target` (the person you aim at) until it is down; what to say.
    /// MARK: marks `target` (a map marker on it) or unmarks it; what to say.
    pub(super) fn mark(&mut self, target: Guid, me: Guid) -> String {
        if self.is_guard(target) || target == me || down(target) || is_partner(target) {
            return "Can't mark them".into();
        }
        let hook = vh::get();
        if let Some(i) = self.to_mark.iter().position(|(p, _, _)| *p == target) {
            let (_, marker, _) = self.to_mark.remove(i);
            if marker != 0
                && let Some(remove) = hook.and_then(|h| h.marker_remove)
            {
                remove(marker);
            }
            tracing::info!(left = self.to_mark.len(), "mod menu: bodyguards: unmarked");
            return format!("Unmarked. Targets: {}", self.to_mark.len());
        }
        // The game's objective marker (a pink dot) on the map and minimap.
        let marker = hook.and_then(|h| h.marker_add).map_or(0, |add| {
            add(
                vh::Entity {
                    a: target.low,
                    b: target.high,
                },
                0x1857_A152,
            )
            .max(0)
        });
        let model: u64 = native!(natives::GET_ENTITY_MODEL, target);
        self.to_mark.push((target, marker, model));
        tracing::info!(
            marked = self.to_mark.len(),
            marker,
            "mod menu: bodyguards: marked"
        );
        format!("Marked. Targets: {}", self.to_mark.len())
    }

    /// Whether `p` is marked.
    pub(super) fn is_marked(&self, p: Guid) -> bool {
        self.to_mark.iter().any(|(q, _, _)| *q == p)
    }

    /// How many people are marked (still there and up).
    pub(super) fn marked_count(&self) -> usize {
        self.to_mark.len()
    }

    /// Marked people who are down or gone lose their mark and map marker (each tick).
    fn tidy_marks(&mut self) {
        let remove = vh::get().and_then(|h| h.marker_remove);
        let mut gone = Vec::new();
        self.to_mark.retain(|&(p, marker, model)| {
            let same: bool = exists(p) && {
                let now: u64 = native!(natives::GET_ENTITY_MODEL, p);
                now == model
            };
            let keep = same && !down(p);
            if !keep {
                if marker != 0
                    && let Some(remove) = remove
                {
                    let removed = remove(marker) != 0;
                    tracing::info!(
                        removed,
                        someone_else = exists(p) && !same,
                        "mod menu: bodyguards: mark dropped"
                    );
                }
                gone.push(p);
            }
            keep
        });
        // Not hunted any more either (the handle may be someone new now).
        if !gone.is_empty() {
            self.marked.retain(|m| !gone.contains(m));
            self.foes.retain(|(f, _)| !gone.contains(f));
            for g in self
                .list
                .iter_mut()
                .filter(|g| g.target.is_some_and(|t| gone.contains(&t)))
            {
                (g.target, g.chasing, g.pace) = (None, false, 0);
            }
        }
    }

    /// Never turn marking or a legacy takedown key into permission to fire.
    pub(super) fn take_down_marked(&mut self, _: Guid) -> String {
        "Return fire only".into()
    }
    pub(super) fn take_down(&mut self, _: Guid, _: Guid) -> String {
        "Return fire only".into()
    }

    fn group_of(&self, me: Guid) -> Option<Guid> {
        let group: Guid = native!(natives::GET_PED_GROUP_INDEX, me);
        group.some()
    }
    fn join(&mut self, p: Guid, me: Guid) {
        // Native follower AI may commandeer the player's car. Keep VSS formation control.
        let (side, ours) = self.sides(me);
        make_ours(p, side, ours);
        let () = native!(natives::REMOVE_PED_FROM_GROUP, p);
    }

    /// Spawn beside the player, equip the guard and join the formation.
    fn make_follower(
        &mut self,
        model: u64,
        me: Guid,
        tier: usize,
        slot: usize,
    ) -> Result<Guid, String> {
        let heading: f32 = native!(natives::GET_ENTITY_HEADING, me);
        let (x, y) = SLOTS[slot % MOST_GUARDS];
        let to = if vehicle(me).is_some() {
            boarding_point(me, slot).ok_or("Waiting for safe ground")?
        } else {
            offset(me, x, y)
        };
        let guard = self.spawn_security(model, to, heading)?;
        self.enlist(guard, me, tier);
        Ok(guard)
    }

    /// Associate the tier before any combat or equipment update runs.
    fn enlist(&mut self, guard: Guid, me: Guid, tier: usize) {
        let () = native!(natives::SET_ENTITY_VISIBLE, guard, true);
        let (my_side, guard_side) = self.sides(me);
        let () = native!(natives::SET_ENTITY_AS_MISSION_ENTITY, guard, true, true);
        make_ours(guard, my_side, guard_side);
        let () = native!(natives::REMOVE_PED_FROM_GROUP, guard);
        harden(guard);
        block_social(guard);
        set_own(guard, Some(crate::menu::TIERS[tier].weapon));
        let () = native!(natives::CLEAR_PED_TASKS_IMMEDIATELY, guard, false, false);
        self::arm(guard, false);
        let mut g = Guard::new(guard);
        g.mode = self.ops.default_mode;
        g.carry = self.ops.default_carry;
        g.stay = g.mode.holds();
        self.list.push(g);
        tracing::info!(
            group = self.group_of(me).is_some(),
            side = format_args!("{my_side:#010x}"),
            "mod menu: bodyguard added"
        );
    }

    /// Every 3 s (from 10 s after the scripts start): each saved bodyguard that is not with you is taken back (still
    /// in this game after a reload) or made again beside you (a new game).
    fn mind_roster(&mut self, me: Guid, now: Instant) {
        if now - *self.first_tick.get_or_insert(now) < Duration::from_secs(10)
            || self.next_roster.is_some_and(|t| now < t)
        {
            return;
        }
        self.next_roster = Some(now + Duration::from_secs(3));
        let roster = self.roster.get_or_insert_with(load_roster).clone();
        let pid = std::process::id();
        let mut changed = false;
        let mut new = roster.clone();
        for (i, m) in roster.iter().enumerate() {
            if self.in_transit(m.ped) || !m.active || self.clock.is_none_or(|t| t >= m.until) {
                continue;
            }
            if m.pid == pid && self.list.iter().any(|g| g.ped == m.ped && g.post.is_none()) {
                continue;
            }
            let model: u64 = if m.pid == pid && exists(m.ped) {
                native!(natives::GET_ENTITY_MODEL, m.ped)
            } else {
                0
            };
            if m.pid == pid && model == m.model {
                if killed(m.ped) {
                    self.lost(m.ped);
                    return;
                }
                let hp: i32 = native!(natives::GET_ENTITY_HEALTH, m.ped);
                tracing::info!(at = i, "mod menu: bodyguard taken back");
                self.enlist(m.ped, me, m.tier);
                set_pool(m.ped, hp, m.tier);
                set_own(m.ped, m.own);
                continue;
            }
            let slot = self.list.iter().filter(|g| g.post.is_none()).count();
            match self.make_follower(m.model, me, m.tier, slot) {
                Ok(ped) => {
                    tracing::info!(at = i, "mod menu: bodyguard made again");
                    set_own(ped, m.own);
                    restore_stats(ped, *m);
                    new[i] = Member { pid, ped, ..*m };
                    changed = true;
                }
                Err(e) => tracing::info!(at = i, e, "mod menu: bodyguard could not be made again"),
            }
            // One a turn: spawning waits on the model.
            break;
        }
        if changed {
            save_roster(&new);
            self.roster = Some(new);
        }
    }

    /// A bodyguard that died: off the saved list.
    fn lost(&mut self, ped: Guid) {
        let roster = self.roster.get_or_insert_with(load_roster);
        let before = roster.len();
        remove_dead(roster, ped);
        if roster.len() != before {
            save_roster(roster);
        }
    }

    pub(super) fn any(&self) -> bool {
        !self.list.is_empty()
    }

    /// `ped`'s state if it is one of your bodyguards: (staying, weapon in hand, a posted guard away from its post on
    /// your order); `None`: not one (or down).
    pub(super) fn state(&self, ped: Guid) -> Option<(bool, bool, bool)> {
        self.list
            .iter()
            .find(|g| g.ped == ped && g.dead_at.is_none())
            .map(|g| {
                (
                    g.stay || (self.stay && g.post.is_none()),
                    g.armed,
                    g.post.is_some() && g.free,
                )
            })
    }

    /// An order to the bodyguard `ped` (the one you aim at).
    /// Keep friendly story characters out of combat.
    fn scan_foes(&mut self, me: Guid, here: Vec3, now: Instant) {
        let (my_side, _) = self.sides(me);
        // Story allies near you (Lucia or Jason, whoever you aren't): guarded like you (2026-12-14: someone
        // attacked Lucia and the guards stood by). A story character on your side or in your group only.
        let group: Guid = native!(natives::GET_PED_GROUP_INDEX, me);
        let allies: Vec<Guid> = nearby_peds(me)
            .into_iter()
            .filter(|&p| {
                if p == me || self.is_guard(p) || down(p) || coords(p).far(here) > THREAT_RADIUS {
                    return false;
                }
                if is_partner(p) {
                    return true;
                }
                let story: u32 = native!(natives::PERSCHAR_HASH_OF_PED, p);
                if story == 0 {
                    return false;
                }
                let theirs: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, p);
                let member: bool = match group.some() {
                    Some(g) => native!(natives::IS_PED_GROUP_MEMBER, p, g, false),
                    None => false,
                };
                self.friendly(theirs, my_side) || member
            })
            .collect();
        if allies.len() != self.logged_allies {
            tracing::info!(
                allies = allies.len(),
                "mod menu: bodyguards: story allies guarded"
            );
            self.logged_allies = allies.len();
        }
        // Your partner and the guards are friends both ways and can't hurt each other, whatever group the partner is
        // in now (split up, in a mission); a guard set on the partner drops it.
        let guard_side = self.guard_group.filter(|g| *g != 0);
        for &a in allies.iter().filter(|a| is_partner(**a)) {
            let theirs: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, a);
            if let Some(gs) = guard_side
                && theirs != 0
                && theirs != gs
            {
                let () = native!(
                    natives::SET_RELATIONSHIP_BETWEEN_GROUPS,
                    REL_COMPANION,
                    gs,
                    theirs
                );
                let () = native!(
                    natives::SET_RELATIONSHIP_BETWEEN_GROUPS,
                    REL_COMPANION,
                    theirs,
                    gs
                );
                let () = native!(
                    natives::SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP,
                    a,
                    false,
                    gs
                );
                for g in self
                    .list
                    .iter()
                    .filter(|g| theirs != my_side && g.dead_at.is_none())
                {
                    let () = native!(
                        natives::SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP,
                        g.ped,
                        false,
                        theirs
                    );
                }
            }
            // 2026-12-21 (still fighting each other, groups friendly): a fight either way is stopped at once, logged with
            // who started it.
            for g in self.list.iter_mut().filter(|g| g.dead_at.is_none()) {
                let guard_on_partner = in_combat(g.ped, a);
                let partner_on_guard = in_combat(a, g.ped);
                if guard_on_partner || partner_on_guard {
                    let gs_now: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, g.ped);
                    tracing::info!(
                        guard_on_partner,
                        partner_on_guard,
                        partner_side = format_args!("{theirs:#010x}"),
                        guard_side = format_args!("{gs_now:#010x}"),
                        "mod menu: bodyguard and your partner fighting: stopped"
                    );
                    if guard_on_partner {
                        let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
                        (g.target, g.chasing, g.pace) = (None, false, 0);
                    }
                    if partner_on_guard && vehicle(a).is_none() && !boarding(a) {
                        let () = native!(natives::CLEAR_PED_TASKS, a, false, false);
                    }
                }
            }
            self.foes.retain(|(f, _)| *f != a);
            self.marked.retain(|m| *m != a);
            for g in self.list.iter_mut().filter(|g| g.target == Some(a)) {
                let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
                (g.target, g.chasing, g.pace) = (None, false, 0);
                tracing::info!("mod menu: bodyguard: was set on your partner: stood down");
            }
        }
        let seen = allies.len();
        let list: Vec<Guid> = self.list.iter().map(|g| g.ped).collect();
        let marked = &self.marked;
        self.foes.retain(|(f, seen)| {
            let range = if marked.contains(f) {
                TAKEDOWN_RANGE
            } else {
                THREAT_RADIUS * 1.5
            };
            exists(*f)
                && !down(*f)
                && *f != me
                && !native!(natives::IS_PED_A_PLAYER, *f)
                && !is_partner(*f)
                && !allies.contains(f)
                && !super::on_my_side(*f, me)
                && !list.contains(f)
                && (if self.ops.fists.contains(f) {
                    now.saturating_duration_since(*seen) < Duration::from_secs(4)
                        && coords(*f).far(here) < 12.
                } else {
                    now.saturating_duration_since(*seen) < FORGET || in_combat(*f, me)
                })
                && coords(*f).far(here) < range
        });
        self.ops
            .fists
            .retain(|p| self.foes.iter().any(|(f, _)| p == f));
        let foes = &self.foes;
        self.intruders
            .retain(|(i, _)| foes.iter().any(|(f, _)| f == i));
        if (seen.min(1), self.foes.len()) != (self.logged.0.min(1), self.logged.1) {
            tracing::info!(
                peds_around = seen,
                foes = self.foes.len(),
                "mod menu: bodyguards: threats"
            );
            self.logged = (seen, self.foes.len());
        }
    }

    fn protect_team(&mut self, me: Guid) {
        let my_side: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, me);
        let ours = self.guard_group.filter(|s| *s != 0).unwrap_or(my_side);
        for g in &mut self.list {
            let p = g.ped;
            if g.medical || g.dead_at.is_some() || !exists(p) {
                continue;
            }
            let side: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, p);
            if side != ours && ours != 0 {
                make_ours(p, my_side, ours);
            }
            let gun: bool = native!(natives::IS_PED_ARMED, p, 4i32);
            let friendly = |a| g.target == Some(a) || in_combat(p, a) || (gun && aimed_at(p, a));
            if friendly(me)
                || self
                    .ops
                    .partners
                    .iter()
                    .copied()
                    .any(|a| exists(a) && friendly(a))
            {
                arm(p, false);
                if vehicle(p).is_none() {
                    let () = native!(natives::CLEAR_PED_TASKS_IMMEDIATELY, p, false, false);
                } else {
                    let () = native!(natives::CLEAR_PED_TASKS, p, false, false);
                }
                let () = native!(natives::CLEAR_ENTITY_LAST_DAMAGE_ENTITY, p);
                make_ours(p, my_side, ours);
                hold(p);
                g.target = None;
                g.armed = false;
                g.chasing = false;
                g.pace = 0;
                g.tasked = None;
            } else if gun
                && !keep_weapon(
                    g.carry,
                    g.target
                        .is_some_and(|t| self.foes.iter().any(|(f, _)| *f == t)),
                    g.target.is_some_and(|t| self.ops.fists.contains(&t)),
                    self.ops.aid.is_some_and(|a| a.helper == p),
                )
            {
                arm(p, false);
                g.armed = false;
            }
        }
    }
    pub(super) fn watch_hits(&mut self, me: Guid, now: Instant) {
        if self.list.is_empty() {
            self.foes.clear();
            self.ops.fists.clear();
            self.ops.partners.clear();
            self.ops.shots.clear();
            self.ops.health.clear();
            return;
        }
        if self.watching != Some(me) {
            self.ops.partners.clear();
        }
        self.protect_team(me);
        let ops = &mut self.ops;
        let shot: bool = native!(natives::IS_PED_SHOOTING, me);
        if !shot
            && ops.check.is_some_and(|t| t > now)
            && !self.list.iter().any(|g| {
                !g.medical && g.dead_at.is_none() && exists(g.ped) && {
                    let hp: i32 = native!(natives::GET_ENTITY_HEALTH, g.ped);
                    hp <= FLOOR
                }
            })
        {
            return;
        }
        ops.check = Some(now + Duration::from_millis(65));

        if self.watching != Some(me) {
            self.watching = Some(me);
            self.foes.clear();
            ops.health.clear();
            ops.shots.clear();
            ops.fists.clear();
            ops.partners.clear();
        }
        let mut team: Vec<Guid> = self
            .list
            .iter()
            .filter(|g| g.dead_at.is_none() && !g.medical && exists(g.ped))
            .map(|g| g.ped)
            .chain(std::iter::once(me))
            .collect();
        let mut nearby = nearby_peds(me);
        for &g in &team {
            if g != me && coords(g).far(coords(me)) > 27. {
                for p in nearby_peds(g) {
                    if !nearby.contains(&p) {
                        nearby.push(p)
                    }
                }
            }
        }
        ops.partners = nearby
            .iter()
            .copied()
            .filter(|p| *p != me && exists(*p) && is_partner(*p) && !down(*p))
            .collect();
        team.extend(ops.partners.iter().copied());
        let enemy: Vec<_> = nearby
            .into_iter()
            .filter(|p| {
                *p != me
                    && exists(*p)
                    && !self.list.iter().any(|g| g.ped == *p)
                    && !self.arrivals.iter().any(|a| a.team.contains(p))
                    && !is_partner(*p)
                    && !native!(natives::IS_PED_A_PLAYER, *p)
                    && !down(*p)
                    && !super::on_my_side(*p, me)
                    && coords(*p).far(coords(me)) < THREAT_RADIUS
            })
            .collect();
        ops.shots
            .retain(|(_, t)| now.saturating_duration_since(*t) < Duration::from_millis(600));
        let mut hits = Vec::new();
        let mut fresh = Vec::new();
        for &p in team.iter().chain(&enemy) {
            if (if p == me {
                shot
            } else {
                native!(natives::IS_PED_SHOOTING, p)
            }) && native!(natives::IS_PED_ARMED, p, 4i32)
            {
                ops.shots.retain(|(q, _)| *q != p);
                ops.shots.push((p, now));
            }
            let hp: i32 = native!(natives::GET_ENTITY_HEALTH, p);
            if let Some((_, old)) = ops.health.iter().find(|(q, _)| *q == p)
                && hp < *old
            {
                hits.push((p, *old, hp))
            }
            fresh.push((p, hp));
        }
        ops.health = fresh;
        let known = natives::has(natives::IS_ENTITY_LAST_DAMAGED_BY_ENTITY);
        for &(victim, before, after) in &hits {
            if team.contains(&victim) {
                if self.list.iter().any(|g| g.ped == victim && !g.medical) {
                    tracing::info!(patient=?victim,before,after,"VSS guard health drop");
                }
                ops.last_impact = Some(now)
            }
        }
        let player_brawling = natives::has(natives::IS_PED_IN_MELEE_COMBAT)
            && native!(natives::IS_PED_IN_MELEE_COMBAT, me);
        let opponent = if player_brawling && natives::has(natives::GET_MELEE_TARGET_FOR_PED) {
            let t: Guid = native!(natives::GET_MELEE_TARGET_FOR_PED, me);
            t.some()
        } else {
            None
        };
        let armed: bool = native!(natives::IS_PED_ARMED, me, 7i32);
        let unarmed = !armed;
        let fired = ops.shots.iter().any(|(q, _)| *q == me);
        for &p in &enemy {
            let gun: bool = native!(natives::IS_PED_ARMED, p, 4i32);
            let brawl = natives::has(natives::IS_PED_IN_MELEE_COMBAT)
                && native!(natives::IS_PED_IN_MELEE_COMBAT, p);
            let melee = if brawl && natives::has(natives::GET_MELEE_TARGET_FOR_PED) {
                let q: Guid = native!(natives::GET_MELEE_TARGET_FOR_PED, p);
                team.contains(&q)
            } else {
                false
            };
            let hit = known
                && hits.iter().any(|(v, _, _)| {
                    team.contains(v)
                        && native!(
                            natives::IS_ENTITY_LAST_DAMAGED_BY_ENTITY,
                            *v,
                            p,
                            true,
                            false
                        )
                });
            let punched = punch_target(
                unarmed,
                coords(p).far(coords(me)) <= 3.5,
                opponent == Some(p),
                player_brawling
                    && known
                    && hits.iter().any(|(v, _, _)| {
                        *v == p
                            && native!(
                                natives::IS_ENTITY_LAST_DAMAGED_BY_ENTITY,
                                p,
                                me,
                                true,
                                false
                            )
                    }),
                fired,
            );
            let started = known
                && hits.iter().any(|(v, old, hp)| {
                    *v == p
                        && allow_response(
                            *old,
                            *hp,
                            native!(
                                natives::IS_ENTITY_LAST_DAMAGED_BY_ENTITY,
                                p,
                                me,
                                true,
                                false
                            ),
                            ops.shots.iter().any(|(q, _)| *q == me),
                            true,
                        )
                });
            let engaged = team
                .iter()
                .any(|&q| in_combat(p, q) || (gun && aimed_at(p, q)));
            let recent = ops.shots.iter().any(|(q, _)| *q == p);
            let close =
                (hit || engaged) && !gun && team.iter().any(|&q| coords(q).far(coords(p)) < 4.);
            let Some(fists) = response(
                gun,
                engaged,
                punched || melee || (brawl && engaged),
                hit,
                started,
                close,
                recent,
            ) else {
                continue;
            };
            if !self.foes.iter().any(|(q, _)| *q == p) || ops.fists.contains(&p) != fists {
                tracing::info!(
                    gun,
                    engaged,
                    melee,
                    punched,
                    hit,
                    started,
                    fists,
                    "VSS squad threat"
                );
            }
            self.foes.retain(|(q, _)| *q != p);
            self.foes.push((p, now));
            ops.fists.retain(|q| *q != p);
            if fists {
                ops.fists.push(p);
            }
            ops.recent_hit = Some(now);
        }
    }
    fn mind_options(&mut self, now: Instant) {
        let mut sent = false;
        for g in &mut self.list {
            if g.dead_at.is_some() || g.medical || g.next_gear.is_some_and(|t| t > now) {
                continue;
            }
            let p = g.ped;
            let want = chosen_for(p);
            if want == 0 {
                continue;
            }
            let has: bool = native!(natives::HAS_PED_WEAPON, p, want, 0i32, false);
            if !has {
                g.given = 0;
                g.muzzle = false;
                if !sent && self.bridge.queue_item(p.low, p.high, want) {
                    sent = true;
                    g.next_gear = Some(now + Duration::from_secs(4));
                }
                continue;
            }
            if g.given != want {
                g.given = want;
                if g.target.is_some_and(|t| !self.ops.fists.contains(&t)) {
                    arm(p, true)
                }
            }
            let quiet = self.ops.prefs.quiet;
            if g.muzzle != quiet {
                let part = match (want, quiet) {
                    (0x298D4E30, true) => 0xF70AEB6B,
                    (0x298D4E30, false) => 0x9BA8A4F5,
                    (0x5875B5DC, true) => 0x4CDD20B8,
                    (0x5875B5DC, false) => 0xFA359386,
                    (0x9B877501, true) => 0xE08CC7D5,
                    (0x9B877501, false) => 0x91E5CEC5,
                    _ => 0,
                };
                if !sent && part != 0 && self.bridge.queue_item(p.low, p.high, part) {
                    sent = true;
                    g.muzzle = quiet;
                }
            }
            g.next_gear = Some(now + Duration::from_secs(2));
        }
    }

    /// Every frame: every 300 ms, what each guard should be doing.
    pub(super) fn tick(&mut self, me: Guid, now: Instant) {
        if self.next.is_some_and(|t| now < t) {
            return;
        }
        self.mind_dots();
        let here = coords(me);

        self.mind_roster(me, now);
        if self.list.is_empty() {
            if self.arrivals.is_empty() {
                self.release_fleet();
            }
            return;
        }

        self.next = Some(now + Duration::from_millis(300));
        // Gone, or dead for 10 s (the body left a moment): off the list. A follower that died is off the saved list too.
        let mut died = Vec::new();
        self.list.retain_mut(|g| {
            if !exists(g.ped) {
                return false;
            }
            if g.dead_at.is_none()
                && (if g.post.is_none() {
                    killed(g.ped)
                } else {
                    down(g.ped)
                })
            {
                g.dead_at = Some(now);
                if g.post.is_none() {
                    died.push(g.ped);
                }
                super::say("Guard down");
            }
            if g.dead_at.is_some_and(|d| now - d > Duration::from_secs(10)) {
                let mut handle = g.ped;
                let () = native!(natives::DELETE_PED, &raw mut handle);
                return false;
            }
            true
        });
        for ped in died {
            self.lost(ped);
        }
        self.recover(now);
        self.mind_options(now);
        self.tidy_marks();
        if self.list.is_empty() {
            return;
        }
        let (my_side, guard_side) = self.sides(me);
        // Every 2 s: back on your side and in your group (game scripts reset peds); not mid-fight (the group's follow
        // task cancels combat, and resetting combat restarts the shooting).
        if self.next_regroup.is_none_or(|t| now >= t) {
            self.next_regroup = Some(now + Duration::from_secs(2));
            let peds: Vec<(Guid, bool)> = self
                .list
                .iter()
                .filter(|g| {
                    g.dead_at.is_none()
                        && !g.medical
                        && !self.ops.aid.is_some_and(|a| a.helper == g.ped)
                })
                .map(|g| (g.ped, g.stay || g.mode != Mode::Follow))
                .collect();
            for (p, _) in peds {
                block_social(p);
                make_ours(p, my_side, guard_side);
                if self.foes.is_empty() {
                    harden(p);
                }
            }
        }
        let car = vehicle(me);
        let in_air: bool = native!(natives::IS_ENTITY_IN_AIR, me);
        self.scan_foes(me, here, now);
        // Foes nearest you first; each guard keeps its own until it is down.
        let mut foes: Vec<(f32, Guid)> = self
            .foes
            .iter()
            .map(|(f, _)| (coords(*f).far(here), *f))
            .collect();
        foes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut foe_list: Vec<Guid> = foes.iter().map(|(_, f)| *f).collect();
        // Prioritize a directed gun threat over a simultaneous brawl.
        if foe_list.iter().any(|f| !self.ops.fists.contains(f)) {
            foe_list.retain(|f| !self.ops.fists.contains(f));
        }
        let brawl_only = foe_list.first().is_some_and(|p| self.ops.fists.contains(p));
        let intruders = self.intruders.clone();
        let marked = self.marked.clone();
        let mut taken: Vec<Guid> = Vec::new();
        let mut occupied = Vec::new();
        let mut available = 0;
        let mut moving = 0;
        if !foe_list.is_empty() && !brawl_only {
            for (i, g) in self.list.iter().enumerate() {
                if g.dead_at.is_none() && exists(g.ped) {
                    occupied.push((i, coords(g.ped)));
                    if !g.medical
                        && vehicle(g.ped).is_none()
                        && !self.ops.aid.is_some_and(|a| a.helper == g.ped)
                    {
                        available += 1;
                        if g.shelter.is_some() || g.regroup.is_some() {
                            moving += 1;
                        }
                    }
                    if let Some(m) = g.shelter {
                        occupied.push((i, m.point))
                    }
                }
            }
        }
        let mut probes = move_budget(available, moving);
        let assigned = self.convoy_tick(me, car, now);
        let my_speed = speed(me);
        let group = self.group_of(me);
        let all_stay = self.stay;
        let busy = self.errand.map(|(p, _)| p);
        // FOLLOW ME IN THIS CAR (v2, 2026-12-21): your guards get into the chosen car and follow you in it, on foot or
        // driving; you getting into it yourself ends it (they ride with you as usual).
        let driver_ok = self.chosen_driver.is_some_and(|d| {
            self.list.iter().any(|g| g.ped == d && g.dead_at.is_none()) && exists(d) && !down(d)
        });
        if self.chosen_car.is_some()
            && (self
                .chosen_car
                .is_some_and(|c| !exists(c) || car == Some(c))
                || !driver_ok)
        {
            tracing::info!(
                gone = self.chosen_car.is_some_and(|c| !exists(c)),
                driver_ok,
                "persistent bodyguards: follow car: over"
            );
            self.chosen_car = None;
            self.chosen_driver = None;
        }
        let chosen_car = self.chosen_car;
        let chosen_driver = self.chosen_driver;
        let mut chosen_claimed: Vec<i32> = Vec::new();
        for (slot, g) in self.list.iter_mut().enumerate() {
            if g.dead_at.is_some()
                || g.medical
                || self.ops.aid.is_some_and(|a| a.helper == g.ped)
                || Some(g.ped) == busy
            {
                continue;
            }
            let stay = all_stay || g.stay;
            let theirs = vehicle(g.ped);
            let at = coords(g.ped);
            let distance = at.far(here);
            if g.target.is_some_and(|t| !foe_list.contains(&t)) {
                g.pace = 0;
                let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
                g.target = None;
                g.chasing = false;
            }
            if foe_list.is_empty() || brawl_only || theirs.is_some() || car.is_some() {
                g.shelter = None;
                g.next_shelter = None;
            }
            if foe_list.is_empty() {
                g.regroup = None;
                g.ordered = false;
                g.retry_move = None;
                let armed: bool = native!(natives::IS_PED_ARMED, g.ped, 4i32);
                if g.carry
                    && theirs.is_none()
                    && !boarding(g.ped)
                    && !assigned.contains(&g.ped)
                    && g.rising.is_none()
                {
                    if (!armed || !g.armed) && g.next_draw.is_none_or(|t| now >= t) {
                        if g.mode == Mode::Hold && g.pace == 4 {
                            stand_guard(g.ped, true)
                        } else {
                            arm(g.ped, true)
                        }
                        g.armed = true;
                        g.next_draw = Some(now + Duration::from_secs(2));
                    }
                } else if !g.carry && (armed || g.armed) {
                    arm(g.ped, false);
                    g.armed = false;
                }
            }
            if assigned.contains(&g.ped) {
                // Dismount at rest before fighting. Never task the driver to fight while moving.
                if !foe_list.is_empty()
                    && let Some(c) = theirs
                    && speed(c) < 0.3
                    && driver_of(c) != Some(g.ped)
                    && Guard::since(g.exit_since, now) > Duration::from_secs(4)
                {
                    let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, g.ped, 0i32, 0i32);
                    g.exit_since = Some(now);
                }
                continue;
            }
            if let Some(c) = chosen_car
                && Some(g.ped) == chosen_driver
            {
                if follow_in(g, c, me, car, now, &mut chosen_claimed) {
                    g.last_distance = distance;
                    continue;
                }
            }
            if let Some(v) = car
                && theirs == Some(v)
            {
                g.ride = Some(v);
                g.enter_told = None;
                g.seat_since = None;
            }
            // Out when you get out.
            if car.is_none() && theirs.is_some_and(|c| speed(c) < 0.7) && theirs == g.ride {
                match g.exit_since {
                    None => {
                        g.exit_since = Some(now);
                        let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, g.ped, 0i32, 0i32);
                    }
                    Some(t) if now - t > Duration::from_secs(4) && !in_air => {
                        let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, g.ped, 0i32, 0i32);
                        g.exit_since = Some(now);
                    }
                    _ => {}
                }
            } else if theirs.is_none() {
                g.exit_since = None;
                if car.is_none() {
                    g.ride = None;
                }
            }
            // Fight: one combat task, kept until that target is down. Not while riding in your moving car.
            let riding = theirs.is_some_and(|v| speed(v) > 0.7);
            if !foe_list.is_empty() {
                // Out of the group once (its follow task cancels combat), not every tick: each call reset the fight.
                if let Some(group) = group
                    && native!(natives::IS_PED_GROUP_MEMBER, g.ped, group, false)
                {
                    let () = native!(natives::REMOVE_PED_FROM_GROUP, g.ped);
                    let () = native!(natives::REMOVE_PED_DEFENSIVE_AREA, g.ped, false);
                }
                // Let the navigation task finish before issuing a new combat task.
                let (x, y) = g.mode.formation(slot, my_speed);
                let eligible = !stay
                    && theirs.is_none()
                    && car.is_none()
                    && !in_air
                    && !boarding(me)
                    && !boarding(g.ped);
                let error = if eligible {
                    at.far(offset(me, x, y))
                } else {
                    0.
                };
                let wants_move = eligible
                    && formation_allowed(brawl_only, g.ordered, g.regroup.is_some())
                    && formation_needed(
                        g.mode,
                        g.ordered,
                        g.regroup.is_some(),
                        distance,
                        my_speed > 4.,
                    )
                    && g.mode.regroup_in_fight(
                        g.ordered || g.regroup.is_some(),
                        error,
                        distance,
                        my_speed,
                    );
                g.ordered = false;
                let timeout =
                    g.regroup.is_some() && Guard::since(g.regroup, now) >= Duration::from_secs(5);
                if wants_move
                    && !timeout
                    && Guard::since(g.retry_move, now) >= Duration::from_secs(4)
                {
                    g.shelter = None;
                    if g.regroup.is_none()
                        || g.pace == 0
                        || (Guard::since(g.tasked, now) >= Duration::from_secs(2)
                            && speed(g.ped) < 0.3)
                    {
                        tracing::info!(?slot,mode=?g.mode,error,distance,"VSS combat regroup");
                        let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
                        let () = native!(
                            natives::TASK_FOLLOW_TO_OFFSET_OF_ENTITY,
                            g.ped,
                            me,
                            Vec3::new(x, y, 0.),
                            3f32,
                            -1i32,
                            0.75f32,
                            true,
                            false,
                            false,
                            false,
                            false
                        );
                        g.regroup.get_or_insert(now);
                        g.tasked = Some(now);
                        g.pace = 3;
                        g.chasing = false;
                    }
                    g.last_distance = distance;
                    continue;
                }
                if g.regroup.take().is_some() {
                    if timeout {
                        g.retry_move = Some(now);
                    }
                    g.target = None;
                    g.tasked = None;
                    g.pace = 0;
                }
                if !riding {
                    // Every guard fights: its own target while that one is still a foe, else the foe the fewest guards
                    // are on (2026-12-11: one guard per foe left the rest standing still with two attackers).
                    let on = |f: &Guid| taken.iter().filter(|t| *t == f).count();
                    // A post's intruder is its guard's alone.
                    let mine = |f: &Guid| {
                        intruders
                            .iter()
                            .find(|(i, _)| i == f)
                            .is_none_or(|(_, owner)| *owner == g.ped)
                    };
                    if self.ops.shots.iter().any(|(p, _)| *p == g.ped)
                        || native!(natives::IS_PED_SHOOTING, g.ped)
                    {
                        if Guard::since(g.last_fire, now) >= Duration::from_secs(4) {
                            tracing::info!(slot,mode=?g.mode,"VSS guard firing observed");
                        }
                        g.last_fire = Some(now);
                    }
                    let current = g.target.filter(|t| foe_list.contains(t) && mine(t));
                    let stalled = current.is_some_and(|t| !self.ops.fists.contains(&t))
                        && stalled_fire(g.tasked, g.last_fire, now);
                    let best = current.filter(|_| !stalled).or_else(|| {
                        foe_list
                            .iter()
                            .copied()
                            .filter(|f| mine(f))
                            .take(16)
                            .min_by_key(|f| {
                                let blocked = !self.ops.fists.contains(f) && !clear_shot(g.ped, *f);
                                let range = at.far(coords(*f)) as usize;
                                (
                                    blocked,
                                    stalled && current == Some(*f),
                                    if g.mode == Mode::Auto { range } else { on(f) },
                                    range,
                                )
                            })
                    });
                    if let Some(best) = best {
                        taken.push(best);
                        let fists = self.ops.fists.contains(&best);
                        let gap = at.far(coords(best));
                        let mobile = !fists
                            && !all_stay
                            && g.mode != Mode::Hold
                            && g.post.is_none()
                            && theirs.is_none()
                            && car.is_none()
                            && !in_air
                            && !boarding(me)
                            && !boarding(g.ped)
                            && g.rising.is_none()
                            && !marked.contains(&best)
                            && gap > 4.;
                        if let Some(m) = g.shelter {
                            if mobile
                                && best == m.enemy
                                && at.far(m.point) > 1.25
                                && Guard::since(Some(m.started), now) < Duration::from_millis(2300)
                            {
                                continue;
                            }
                            g.shelter = None;
                            g.target = None;
                        }
                        if mobile
                            && probes > 0
                            && g.next_shelter.is_none_or(|t| now >= t)
                            && (g.target != Some(best)
                                || stalled
                                || !spaced(at, slot, &occupied)
                                || g.next_shelter.is_none())
                        {
                            probes -= 1;
                            g.next_shelter = Some(now + Duration::from_secs(9));
                            if let Some((point, shielded)) =
                                shelter_position(g.ped, slot, at, here, best, &occupied)
                            {
                                occupied.push((slot, point));
                                tracing::info!(
                                    slot,
                                    shielded,
                                    meters = at.far(point),
                                    "VSS combat position"
                                );
                                if !g.armed {
                                    arm(g.ped, true);
                                    g.armed = true;
                                }
                                let () = native!(
                                    natives::TASK_GO_TO_COORD_ANY_MEANS,
                                    g.ped,
                                    point,
                                    3.0f32,
                                    Guid::default(),
                                    false,
                                    0u32,
                                    -1.0f32
                                );
                                g.shelter = Some(MoveToCover {
                                    point,
                                    enemy: best,
                                    started: now,
                                });
                                g.target = Some(best);
                                g.tasked = Some(now);
                                g.pace = 0;
                                g.chasing = false;
                                continue;
                            }
                        }
                        let lost = g.target != Some(best) || g.armed == fists;
                        let quiet = stalled
                            || (fists
                                && Guard::since(g.tasked, now) >= Duration::from_secs(3)
                                && (!in_combat(g.ped, best) || (gap > 2. && speed(g.ped) < 0.25)));
                        // v3 (2026-12-21): a guard in the follow car got a fight there and drove off with it: out first.
                        if (marked.contains(&best) || (theirs.is_some() && theirs == chosen_car))
                            && theirs.is_some()
                        {
                            // Never fought from a vehicle (it drives off): out first.
                            if lost || Guard::since(g.tasked, now) > Duration::from_secs(3) {
                                let () =
                                    native!(natives::TASK_LEAVE_ANY_VEHICLE, g.ped, 0i32, 0i32);
                                (g.target, g.tasked, g.pace) = (Some(best), Some(now), 0);
                            }
                        } else if melee_approach(
                            fists,
                            stay,
                            theirs.is_none()
                                && car.is_none()
                                && !boarding(g.ped)
                                && !boarding(me)
                                && !in_air,
                            g.chasing,
                            gap,
                        ) {
                            if lost
                                || !g.chasing
                                || (Guard::since(g.tasked, now) > Duration::from_secs(2)
                                    && speed(g.ped) < 0.3)
                            {
                                tracing::info!(slot, gap, "VSS melee approach");
                                let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
                                arm(g.ped, false);
                                g.armed = false;
                                let () = native!(
                                    natives::TASK_GO_TO_ENTITY,
                                    g.ped,
                                    best,
                                    -1i32,
                                    3f32,
                                    1.4f32
                                );
                                (g.chasing, g.target, g.tasked, g.pace) =
                                    (true, Some(best), Some(now), 0);
                            }
                        } else if marked.contains(&best) && gap > CHASE_FROM {
                            // A TAKEDOWN target running off (2026-12-16 log: the guard stood still, the target went from
                            // 25 m to 110 m and got away): run after it, then fight once close.
                            if !g.chasing
                                || lost
                                || Guard::since(g.tasked, now) > Duration::from_secs(2)
                            {
                                if !g.chasing {
                                    tracing::info!(
                                        gap,
                                        "mod menu: bodyguard: chasing the takedown target"
                                    );
                                }
                                let () = native!(
                                    natives::TASK_GO_TO_ENTITY,
                                    g.ped,
                                    best,
                                    -1i32,
                                    3.0f32,
                                    CHASE_TO
                                );
                                (g.chasing, g.target, g.tasked, g.pace) =
                                    (true, Some(best), Some(now), 0);
                            }
                        } else if lost || quiet || g.chasing {
                            g.chasing = false;
                            if stalled && theirs.is_none() {
                                tracing::info!(slot,mode=?g.mode,changed=g.target!=Some(best),gap,"VSS combat retry");
                                let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
                                g.armed = false;
                            }
                            if fists {
                                tracing::info!(slot, gap, "VSS melee task issued");
                            }
                            fight(g, best, now, fists);
                            if stalled && !fists && !stay {
                                let () =
                                    native!(natives::SET_PED_COMBAT_MOVEMENT, g.ped, WILL_ADVANCE);
                            }
                            if marked.contains(&best) {
                                // It moves in on the target rather than standing where it is.
                                let () =
                                    native!(natives::SET_PED_COMBAT_MOVEMENT, g.ped, WILL_ADVANCE);
                            }
                        }
                    }
                }
            }
            let cfg = settings();
            let foot = !stay
                && !boarding(g.ped)
                && !boarding(me)
                && !in_air
                && theirs.is_none()
                && car.is_none()
                && foe_list.is_empty()
                && self.ops.prefs.foot;
            let stuck = distance > 14. && speed(g.ped) < 0.2;
            if late(
                &mut g.delayed,
                foot && (distance > cfg.foot_distance as f32 || stuck),
                now,
                cfg.recovery_seconds,
            ) && let Some(p) = catch_point(me, slot)
            {
                super::put(g.ped, p, native!(natives::GET_ENTITY_HEADING, me));
                g.delayed = None;
                g.pace = 0;
            }
            if g.mode == Mode::Cover && g.target.is_none() && theirs.is_none() && g.pace != 4 {
                if let Some(to) = g.cover
                    && natives::has(natives::TASK_PUT_PED_DIRECTLY_INTO_COVER)
                {
                    let () = native!(
                        natives::TASK_PUT_PED_DIRECTLY_INTO_COVER,
                        g.ped,
                        to,
                        -1i32,
                        true,
                        false,
                        false,
                        false,
                        0i32,
                        false,
                        false,
                        false
                    );
                    g.pace = 4;
                    g.tasked = Some(now);
                }
            }
            // Follow when there is nobody to shoot, at your pace (a step up when behind).
            if theirs.is_some() || g.target.is_some() {
                g.pace = 0;
            }
            let at_post = g.post.is_some() && !g.free;
            if stay
                && !at_post
                && g.target.is_none()
                && g.pace == 0
                && Guard::since(g.tasked, now) > Duration::from_secs(5)
            {
                // A fight over, or just told to stay: stand guard where they are, arms crossed.
                stand_guard(g.ped, g.armed);
                g.tasked = Some(now);
                // Standing (4): not told again until a fight or a ride resets it.
                g.pace = 4;
            }
            if !stay && g.target.is_none() && car.is_none() && theirs.is_none() {
                let own_speed = speed(g.ped);
                let bolting = g.pace == 0
                    && g.last_distance > 1.0
                    && distance > g.last_distance + 1.2
                    && own_speed > 3.0;
                let mut pace: u8 = if my_speed < 2.2 {
                    1
                } else if my_speed < 5.0 {
                    2
                } else {
                    3
                };
                if distance > 7.0 {
                    pace = (pace + 1).min(3);
                }
                if distance > 12.0 && own_speed < 0.3 {
                    g.stuck.get_or_insert(now);
                } else {
                    g.stuck = None;
                }
                let cooled = Guard::since(g.tasked, now) > Duration::from_secs(1);
                let (x, y) = g.mode.formation(slot, my_speed);
                let drifted = cooled && at.far(offset(me, x, y)) > 2.5 && own_speed < 0.4;
                let refresh = g.pace == 0
                    || drifted
                    || (bolting && cooled)
                    || (pace != g.pace && cooled)
                    || g.stuck
                        .is_some_and(|s| now - s > Duration::from_millis(1500));
                if refresh {
                    if bolting {
                        let () = native!(natives::CLEAR_PED_TASKS_IMMEDIATELY, g.ped, false, false);
                    }
                    let () = native!(
                        natives::TASK_FOLLOW_TO_OFFSET_OF_ENTITY,
                        g.ped,
                        me,
                        Vec3::new(x, y, 0.),
                        f32::from(pace),
                        -1i32,
                        0.75f32,
                        true,
                        false,
                        false,
                        false,
                        false
                    );
                    g.pace = pace;
                    g.tasked = Some(now);
                    g.stuck = None;
                }
            }
            g.last_distance = distance;
        }

        if self.chosen_car.is_some_and(|c| !exists(c)) {
            self.chosen_car = None;
        }
        self.mind_errand(me, now);
    }

    /// Each guard alive has its dot on the map (ViceHook moves it with the guard); a guard gone loses it.
    fn mind_dots(&mut self) {
        let Some(h) = vh::get() else { return };
        let (Some(add), Some(remove)) = (h.marker_add, h.marker_remove) else {
            return;
        };
        let live: Vec<Guid> = self
            .list
            .iter()
            .filter(|g| g.dead_at.is_none() && exists(g.ped))
            .map(|g| g.ped)
            .collect();
        self.dots.retain(|(p, id)| {
            let keep = live.contains(p);
            if !keep && *id != 0 {
                remove(*id);
            }
            keep
        });
        for p in live {
            if !self.dots.iter().any(|(q, _)| *q == p) {
                let id = add(
                    vh::Entity {
                        a: p.low,
                        b: p.high,
                    },
                    DOT_STYLE,
                )
                .max(0);
                tracing::info!(id, "persistent bodyguards: guard dot on the map");
                self.dots.push((p, id));
            }
        }
    }

    /// A car order from the ORDERS list on `car` (2026-12-21).
    pub(super) fn car_order(&mut self, car: Guid, order: CarOrder, me: Guid) -> String {
        if order == CarOrder::Release {
            let d = self.chosen_driver.take();
            self.chosen_car = None;
            if let Some(d) = d {
                if vehicle(d).is_some() {
                    let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, d, 0i32, 0i32);
                }
                if let Some(g) = self.list.iter_mut().find(|g| g.ped == d) {
                    (g.pace, g.tasked, g.enter_told, g.ride) = (0, None, None, None);
                }
            }
            tracing::info!("persistent bodyguards: car order: follow car released");
            return "Guard getting out".into();
        }
        if vehicle(me) == Some(car) || partner_aboard(car) || !vacant(car, DRIVER_SEAT) {
            return "Choose a parked car with an empty driver seat".into();
        }
        if order == CarOrder::Follow {
            let () = native!(natives::SET_ENTITY_AS_MISSION_ENTITY, car, true, true);
            self.chosen_car = Some(car);
            tracing::info!("persistent bodyguards: car order: follow in this car");
            let at = coords(car);
            let Some(d) = self
                .list
                .iter_mut()
                .filter(|g| g.dead_at.is_none() && !g.medical && g.post.is_none())
                .min_by(|a, b| coords(a.ped).far(at).total_cmp(&coords(b.ped).far(at)))
            else {
                self.chosen_car = None;
                return "No free guard for that".into();
            };
            (d.enter_told, d.target, d.pace) = (None, None, 0);
            let () = native!(natives::CLEAR_PED_TASKS, d.ped, false, false);
            let () = native!(natives::REMOVE_PED_FROM_GROUP, d.ped);
            self.chosen_driver = Some(d.ped);
            return "A guard will follow you in this car".into();
        }
        let words = match order {
            CarOrder::Steal => "Guard taking that car",
            _ => "Guard taking the wheel. Get in",
        };
        self.board_for(car, order, me, words)
    }

    /// The nearest free guard (the follow car's own driver for that car) is sent to `car`'s wheel for `order`.
    fn board_for(&mut self, car: Guid, order: CarOrder, me: Guid, words: &str) -> String {
        let at = coords(car);
        // The follow car's own driver drives you (it is no longer the follow car).
        let follow_driver = if self.chosen_car == Some(car) {
            self.chosen_car = None;
            self.chosen_driver.take()
        } else {
            None
        };
        let Some(g) = follow_driver.or_else(|| {
            self.list
                .iter()
                .filter(|g| {
                    g.dead_at.is_none() && !g.medical && g.post.is_none() && g.target.is_none()
                })
                .min_by(|a, b| coords(a.ped).far(at).total_cmp(&coords(b.ped).far(at)))
                .map(|g| g.ped)
        }) else {
            return "No free guard for that".into();
        };
        if let Some((old, _)) = self.errand.take() {
            let () = native!(natives::CLEAR_PED_TASKS, old, false, false);
        }
        let () = native!(natives::SET_ENTITY_AS_MISSION_ENTITY, car, true, true);
        // Out of your group while on the order (it rejoins after: end_errand).
        let () = native!(natives::REMOVE_PED_FROM_GROUP, g);
        // Unlocked (1, as GTA V), so the guard isn't stuck at a locked door.
        if natives::has(natives::SET_VEHICLE_DOORS_LOCKED) {
            let () = native!(natives::SET_VEHICLE_DOORS_LOCKED, car, 1i32);
        }
        let () = native!(natives::CLEAR_PED_TASKS, g, false, false);
        self.errand = Some((
            g,
            Errand::Board {
                car,
                then: order,
                since: Instant::now(),
                told: None,
            },
        ));
        tracing::info!(
            ?order,
            distance = coords(g).far(at),
            you = coords(me).far(at),
            "persistent bodyguards: car order"
        );
        words.into()
    }

    /// The DRIVE ME driver back in your group (you are getting in: as its leader you get in as a friend).
    pub(super) fn rejoin_driver(&mut self, me: Guid) {
        if let Some((g, Errand::Drive { .. })) = self.errand {
            self.join(g, me);
            self.driver_rejoined = true;
            tracing::info!("persistent bodyguards: car order: driver back in your group");
        }
        // Getting into the follow car: it is over, its driver yours again (out of your group it fought you too).
        if let Some(d) = self.chosen_driver
            && let Some(c) = self.chosen_car
            && coords(me).far(coords(c)) < 8.0
        {
            self.chosen_car = None;
            self.chosen_driver = None;
            self.join(d, me);
            tracing::info!(
                "persistent bodyguards: follow car: you're getting in: its driver back in your group"
            );
        }
    }

    /// The car a guard waits at the wheel of for you to get in (DRIVE ME), when you are on foot within 8 m of it.
    pub(super) fn waiting_for_you(&self, me: Guid) -> Option<Guid> {
        if vehicle(me).is_some() {
            return None;
        }
        if let Some((
            g,
            Errand::Drive {
                car, rode: false, ..
            },
        )) = self.errand
        {
            return (vehicle(g) == Some(car) && coords(me).far(coords(car)) < 8.0).then_some(car);
        }
        // The follow car with its driver at the wheel, too.
        let (c, d) = (self.chosen_car?, self.chosen_driver?);
        (vehicle(d) == Some(c) && coords(me).far(coords(c)) < 8.0).then_some(c)
    }

    /// Whether the follow car's driver is on a bike (GET OFF then).
    pub(super) fn follow_on_bike(&self) -> bool {
        self.chosen_driver.is_some_and(on_bike)
    }

    /// Whether `car` is the follow car (its ORDERS list offers GET OUT).
    pub(super) fn is_follow_car(&self, car: Guid) -> bool {
        self.chosen_car == Some(car)
    }

    /// Whether a guard is driving the car you sit in (the DRIVER list is offered).
    pub(super) fn driving_you(&self, me: Guid) -> bool {
        matches!(self.errand, Some((_, Errand::Drive { car, .. })) if vehicle(me) == Some(car))
    }

    /// Whether the guard driving you is stopped (the list reads GO ON then).
    pub(super) fn driver_stopped(&self) -> bool {
        matches!(self.errand, Some((_, Errand::Drive { stopped: true, .. })))
    }

    /// An order from the DRIVER list.
    pub(super) fn driver_order(&mut self, order: DriverOrder) -> String {
        let Some((
            _,
            Errand::Drive {
                to,
                step,
                stopped,
                told,
                ..
            },
        )) = self.errand.as_mut()
        else {
            return "Nobody is driving you".into();
        };
        let words = match order {
            DriverOrder::Faster => {
                *step = (*step + 1).min(SPEEDS.len() - 1);
                *stopped = false;
                "Faster"
            }
            DriverOrder::Slower => {
                *step = step.saturating_sub(1);
                *stopped = false;
                "Slower"
            }
            DriverOrder::Stop => {
                *stopped = true;
                "Stopping"
            }
            DriverOrder::Go => {
                *stopped = false;
                "Going on"
            }
            DriverOrder::NewWaypoint => match waypoint() {
                Some(w) => {
                    *to = Some(w);
                    *stopped = false;
                    "Heading to the waypoint"
                }
                None => "Set a waypoint on the map first",
            },
        };
        // Told again on the next tick.
        *told = None;
        tracing::info!(?order, "persistent bodyguards: driver order");
        words.into()
    }

    /// Every tick: the guard on a car order, a step at a time; it goes back to following when done or stuck.
    fn mind_errand(&mut self, me: Guid, now: Instant) {
        let Some((g, errand)) = self.errand else {
            return;
        };
        let car = errand.car();
        let alive =
            exists(g) && !down(g) && self.list.iter().any(|x| x.ped == g && x.dead_at.is_none());
        if !alive || !exists(car) {
            tracing::info!(
                alive,
                car = exists(car),
                "persistent bodyguards: car order: dropped"
            );
            self.end_errand(g, me, None);
            say_later("Car order dropped");
            return;
        }
        let theirs = vehicle(g);
        let mine = vehicle(me);
        let at_wheel = theirs == Some(car) && driver_of(car) == Some(g);
        match errand {
            Errand::Board {
                then, since, told, ..
            } => {
                // You took the wheel yourself before the guard got there: nothing left to do.
                if mine == Some(car) && driver_of(car) == Some(me) {
                    tracing::info!(
                        ?then,
                        "persistent bodyguards: car order: you're at the wheel: dropped"
                    );
                    self.end_errand(g, me, Some(car));
                    say_later("You're driving");
                    return;
                }
                if at_wheel {
                    tracing::info!(
                        ?then,
                        secs = (now - since).as_secs(),
                        "persistent bodyguards: car order: at the wheel"
                    );
                    if then == CarOrder::Follow {
                        self.errand = None;
                        self.chosen_car = Some(car);
                        self.chosen_driver = Some(g);
                        if let Some(x) = self.list.iter_mut().find(|x| x.ped == g) {
                            (x.pace, x.tasked, x.enter_told, x.ride) = (0, None, None, None);
                        }
                        say_later("Following you in this car");
                        return;
                    }
                    self.errand = Some((
                        g,
                        match then {
                            CarOrder::Steal => Errand::Bring {
                                car,
                                told: None,
                                since: now,
                            },
                            _ => Errand::Drive {
                                car,
                                to: None,
                                step: 1,
                                stopped: true,
                                told: None,
                                rode: false,
                                boarding: None,
                            },
                        },
                    ));
                    if then == CarOrder::DriveMe {
                        say_later("Get in. Set a waypoint and I'll drive");
                    }
                    return;
                }
                if now - since > Duration::from_secs(45) {
                    tracing::info!("persistent bodyguards: car order: could not get to the wheel");
                    self.end_errand(g, me, None);
                    say_later("The guard couldn't get to the wheel");
                    return;
                }
                if mine == Some(car)
                    || !vacant(car, DRIVER_SEAT)
                    || partner_aboard(car)
                    || speed(car) > 0.7
                {
                    let () = native!(natives::CLEAR_PED_TASKS, g, false, false);
                    self.end_errand(g, me, None);
                    say_later("Vehicle occupied or moving");
                    return;
                }
                if told.is_none_or(|t| now - t > Duration::from_secs(6)) {
                    let () = native!(
                        natives::TASK_ENTER_VEHICLE,
                        g,
                        car,
                        20000i32,
                        DRIVER_SEAT,
                        2.0f32,
                        WALK_IN
                    );
                    self.errand = Some((
                        g,
                        Errand::Board {
                            car,
                            then,
                            since,
                            told: Some(now),
                        },
                    ));
                }
            }
            Errand::Bring { told, since, .. } => {
                let gap = flat(coords(car), coords(me));
                if gap < 15.0 || mine.is_some() {
                    self.errand = Some((g, Errand::Park { car, since: now }));
                    return;
                }
                if !at_wheel || now - since > Duration::from_secs(240) {
                    tracing::info!(
                        at_wheel,
                        "persistent bodyguards: car order: bringing the car stopped"
                    );
                    self.end_errand(g, me, None);
                    return;
                }
                if told.is_none_or(|t| now - t > Duration::from_secs(3)) {
                    drive_to(g, car, coords(me), SPEEDS[2], 8.0);
                    self.errand = Some((
                        g,
                        Errand::Bring {
                            car,
                            told: Some(now),
                            since,
                        },
                    ));
                }
            }
            Errand::Park { since, .. } => {
                if theirs.is_none() {
                    if natives::has(natives::SET_VEHICLE_DOOR_OPEN) {
                        let () = native!(natives::SET_VEHICLE_DOOR_OPEN, car, 0i32, false, false);
                    }
                    tracing::info!("persistent bodyguards: car order: car brought, door open");
                    self.end_errand(g, me, None);
                    say_later("Your car is here");
                    return;
                }
                // Out once the car is still (or after 6 s).
                if speed(car) < 0.6 || now - since > Duration::from_secs(6) {
                    if now - since > Duration::from_secs(1) {
                        let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, g, 0i32, 0i32);
                    }
                } else {
                    drive_to(g, car, coords(car), 0.0, 50.0);
                }
            }
            Errand::Drive {
                to,
                step,
                stopped,
                told,
                rode,
                boarding,
                ..
            } => {
                let inside = mine == Some(car);
                // Never a fight with you (2026-12-21: the driver fought you getting in).
                if in_combat(g, me) {
                    let () = native!(natives::CLEAR_PED_TASKS, g, false, false);
                    self.join(g, me);
                    self.driver_rejoined = true;
                    tracing::info!(
                        inside,
                        "persistent bodyguards: car order: the driver was fighting you: stopped"
                    );
                    return;
                }
                // In the car with you: in your group (riding as a friend).
                if inside && !self.driver_rejoined {
                    self.join(g, me);
                    self.driver_rejoined = true;
                }
                // You got out after riding: the drive is over (the guard gets out with you, as usual).
                if rode && !inside {
                    tracing::info!("persistent bodyguards: car order: you got out: drive over");
                    self.end_errand(g, me, Some(car));
                    return;
                }
                if !at_wheel {
                    tracing::info!("persistent bodyguards: car order: the driver left the wheel");
                    self.end_errand(g, me, theirs);
                    return;
                }
                let mut to = to;
                let mut stopped = stopped;
                let mut told = told;
                // You're in: first the other guards with you get in (10 s at most), held still meanwhile.
                let mut boarding = boarding;
                // Off (2026-12-21, user: the previous way was better): the guards are not waited for.
                let _ = boarding;
                let mut rode = rode;
                if let Some(since) = boarding {
                    let waiting = self.list.iter().any(|x| {
                        x.ped != g
                            && x.dead_at.is_none()
                            && x.post.is_none()
                            && !x.stay
                            && exists(x.ped)
                            && vehicle(x.ped) != Some(car)
                            && coords(x.ped).far(coords(car)) < 30.0
                    });
                    if waiting && now - since < Duration::from_secs(10) {
                        if told.is_none_or(|t| now - t > Duration::from_secs(2)) {
                            drive_to(g, car, coords(car), 0.0, 50.0);
                            told = Some(now);
                        }
                        self.errand = Some((
                            g,
                            Errand::Drive {
                                car,
                                to,
                                step,
                                stopped,
                                told,
                                rode: true,
                                boarding,
                            },
                        ));
                        return;
                    }
                    tracing::info!(
                        all_in = !waiting,
                        secs = (now - since).as_secs(),
                        "persistent bodyguards: car order: guards in, driving"
                    );
                    boarding = None;
                    rode = false;
                }
                if inside && !rode {
                    // You're in: off to the waypoint (or waiting for one).
                    to = waypoint();
                    stopped = to.is_none();
                    told = None;
                    if to.is_none() {
                        say_later("Set a waypoint, then DRIVER > NEW WAYPOINT");
                    }
                }
                if let Some(dest) = to
                    && !stopped
                    && flat(coords(car), dest) < 25.0
                {
                    tracing::info!("persistent bodyguards: car order: at the waypoint");
                    say_later("We're here");
                    stopped = true;
                    told = None;
                }
                // Waiting for you: a drive task holding it where it is (2026-12-21: idle at the wheel, the game pulled the
                // guard out for you; the follow car's driver, always on a drive task, let you in as a passenger).
                if !inside && told.is_none_or(|t| now - t > Duration::from_secs(2)) {
                    drive_to(g, car, coords(car), 0.0, 50.0);
                    told = Some(now);
                }
                if inside && told.is_none_or(|t| now - t > Duration::from_secs(8)) {
                    match to.filter(|_| !stopped) {
                        Some(dest) => drive_to(g, car, dest, SPEEDS[step], 20.0),
                        // Stopped: driven to where it is (it pulls up there).
                        None => drive_to(g, car, coords(car), 0.0, 50.0),
                    }
                    told = Some(now);
                }
                self.errand = Some((
                    g,
                    Errand::Drive {
                        car,
                        to,
                        step,
                        stopped,
                        told,
                        rode: rode || inside,
                        boarding,
                    },
                ));
            }
        }
    }

    /// The car order is over: the guard back to following you (out of the car with you as usual: `ride`).
    fn end_errand(&mut self, g: Guid, me: Guid, ride: Option<Guid>) {
        self.errand = None;
        self.driver_rejoined = false;
        if exists(g) && !down(g) {
            self.join(g, me);
        }
        if let Some(x) = self.list.iter_mut().find(|x| x.ped == g) {
            (x.pace, x.tasked, x.enter_told, x.seat_since) = (0, None, None, None);
            x.ride = ride.or(vehicle(g));
        }
        if vehicle(me).is_none() && vehicle(g).is_some() {
            let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, g, 0i32, 0i32);
        }
    }
}

/// Words for the notice, from the guards' tick (mods.rs shows them).
static LATER: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn say_later(words: &str) {
    tracing::info!(words, "persistent bodyguards: car order says");
    *LATER.lock().unwrap_or_else(|e| e.into_inner()) = Some(words.to_owned());
}

/// What a car order has to say, once.
pub(super) fn said() -> Option<String> {
    LATER.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// FOLLOW ME IN THIS CAR: `g` gets into `c` (the wheel first, then the other seats) and its driver follows you: 10 m
/// behind your car when you drive, a few metres off when you walk.
fn follow_in(
    g: &mut Guard,
    c: Guid,
    me: Guid,
    mine: Option<Guid>,
    now: Instant,
    _claimed: &mut Vec<i32>,
) -> bool {
    if mine == Some(c) || partner_aboard(c) || driver_of(c).is_some_and(|p| p != g.ped) {
        if g.enter_told.take().is_some() && vehicle(g.ped).is_none() {
            let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
        }
        return false;
    }
    let gap = flat(coords(c), coords(me));
    g.pace = 0;
    g.ride = None;
    g.seat_since = None;
    g.target = None;
    if vehicle(g.ped) == Some(c) {
        if driver_of(c) == Some(g.ped)
            && g.enter_told
                .is_none_or(|t| now - t > Duration::from_secs(1))
        {
            // You driving: 12 m behind your car, faster than you when behind (the convoy's fast style); far behind
            // (150 m, out of the drive's reach): put 30 m behind you. On foot: it waits within 20 m of you.
            if let Some(v) = mine
                && gap > 150.0
            {
                let heading: f32 = native!(natives::GET_ENTITY_HEADING, v);
                super::put(c, offset(v, 0.0, -30.0), heading);
                tracing::info!(
                    gap,
                    "persistent bodyguards: follow car: far behind: put behind you"
                );
            }
            let (to, pace, style, stop) = match mine {
                Some(v) => (
                    offset(v, 0.0, -12.0),
                    (speed(v) + if gap > 30.0 { 15.0 } else { 4.0 }).clamp(15.0, 60.0),
                    786_468i32,
                    6.0f32,
                ),
                None if gap > 20.0 => (
                    coords(me),
                    if gap > 60.0 { 18.0 } else { 9.0 },
                    CAREFUL,
                    12.0f32,
                ),
                None => (coords(c), 0.0, CAREFUL, 50.0f32),
            };
            if g.aim_logged
                .is_none_or(|t| now - t > Duration::from_secs(5))
            {
                tracing::info!(
                    you_driving = mine.is_some(),
                    gap,
                    speed = speed(c),
                    pace,
                    "persistent bodyguards: follow car: driving after you"
                );
                g.aim_logged = Some(now);
            }
            let () = native!(
                natives::TASK_VEHICLE_DRIVE_TO_COORD,
                g.ped,
                c,
                to,
                pace,
                1i32,
                0u32,
                style,
                stop,
                -1.0f32
            );
            g.enter_told = Some(now);
        }
        return true;
    }
    if vehicle(g.ped).is_some() {
        // In some other car (yours, before): out first.
        if g.enter_told
            .is_none_or(|t| now - t > Duration::from_secs(4))
        {
            let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, g.ped, 0i32, 0i32);
            g.enter_told = Some(now);
        }
        return true;
    }
    let far = coords(g.ped).far(coords(c));
    // Only an empty car is got into from far (one with a driver popped the driver out).
    if !vacant(c, DRIVER_SEAT) || speed(c) > 0.7 {
        return false;
    }
    if far > 60.0 && settings().recovery_seconds > 0 {
        let () = native!(natives::SET_PED_INTO_VEHICLE, g.ped, c, DRIVER_SEAT);
        tracing::info!(
            far,
            "persistent bodyguards: follow car: driver put in (far)"
        );
    } else if g
        .enter_told
        .is_none_or(|t| now - t > Duration::from_secs(6))
    {
        let () = native!(
            natives::TASK_ENTER_VEHICLE,
            g.ped,
            c,
            20000i32,
            DRIVER_SEAT,
            2.0f32,
            WALK_IN
        );
        g.enter_told = Some(now);
        tracing::info!(
            far,
            "persistent bodyguards: follow car: driver walking to it"
        );
    }
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn tier_weapons_match_catalog() {
        let mut last = (0, -1);
        for (t, class) in crate::menu::TIERS
            .iter()
            .zip(["Pistols", "SMGs", "Assault rifles"])
        {
            assert!(
                crate::menu::catalog::WEAPONS
                    .iter()
                    .any(|c| c.name == class && c.keys.contains(&t.weapon))
            );
            assert!(t.hp > last.0 && t.armor > last.1);
            last = (t.hp, t.armor);
        }
    }
    #[test]
    fn joaat_is_the_games() {
        // The hash the game's scripts pass for INPUT_MOVE_LR (ScriptHook VI's check).
        assert_eq!(super::joaat("INPUT_MOVE_LR"), 0x4D8F_B4C1);
    }
}

include!("field.rs");
include!("shelter.rs");
include!("motor.rs");
include!("recovery.rs");
include!("contracts.rs");
include!("dispatch.rs");
