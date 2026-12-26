// A short, interruptible approach. Combat AI owns crouching, peeking and firing.
#[derive(Clone, Copy)]
struct MoveToCover {
    point: Vec3,
    enemy: Guid,
    started: Instant,
}
fn move_budget(available: usize, moving: usize) -> usize {
    available.div_ceil(2).saturating_sub(moving).min(2)
}
#[test]
fn stagger_cover_moves() {
    assert_eq!(move_budget(1, 0), 1);
    assert_eq!(move_budget(2, 1), 0);
    assert_eq!(move_budget(8, 0), 2);
    assert_eq!(move_budget(8, 3), 1);
    assert_eq!(move_budget(8, 4), 0);
}
fn spaced(point: Vec3, slot: usize, occupied: &[(usize, Vec3)]) -> bool {
    occupied
        .iter()
        .all(|&(owner, other)| owner == slot || point.far(other) >= 2.4)
}
fn local_barrier(from: Vec3, hit: Vec3) -> bool {
    hit.finite() && (0.25..=3.2).contains(&from.far(hit))
}
fn screened(point: Vec3, ped: Guid, enemy: Guid, mut danger: Vec3) -> bool {
    let from = Vec3::new(point.x, point.y, point.z + 0.85);
    danger.z += 1.25;
    let t: i32 = native!(natives::SHAPE_TEST_LOS, from, danger, -1i32, ped, 7i32);
    let mut hit = Guid::default();
    let mut end = Vec3::default();
    let mut normal = Vec3::default();
    let mut object = Guid::default();
    let state: u32 = native!(
        natives::GET_SHAPE_TEST_RESULT,
        t,
        &raw mut hit,
        &raw mut end,
        &raw mut normal,
        &raw mut object,
        false
    );
    if state != 2 || hit.low & 255 == 0 || object == enemy || !local_barrier(from, end) {
        return false;
    }
    if object.some().is_some() && exists(object) {
        let person: bool = native!(natives::IS_ENTITY_A_PED, object);
        if person || speed(object) > 0.4 {
            return false;
        }
    }
    true
}
fn probe(at: Vec3, danger: Vec3, side: f32, across: f32, back: f32) -> Vec3 {
    let dx = danger.x - at.x;
    let dy = danger.y - at.y;
    let len = dx.hypot(dy).max(0.1);
    Vec3::new(
        at.x - (side * across * dy + back * dx) / len,
        at.y + (side * across * dx - back * dy) / len,
        at.z,
    )
}
fn shelter_position(
    ped: Guid,
    slot: usize,
    at: Vec3,
    here: Vec3,
    enemy: Guid,
    occupied: &[(usize, Vec3)],
) -> Option<(Vec3, bool)> {
    let danger = coords(enemy);
    let crowded = !spaced(at, slot, occupied) || at.far(here) < 2.;
    let protected = screened(at, ped, enemy, danger);
    if !crowded && protected {
        return None;
    }
    let side = if slot % 2 == 0 { -1. } else { 1. };
    let mut fallback = None;
    for (x, y) in [
        (3., 0.),
        (4.5, 2.),
        (2., -1.5),
        (-3., 0.),
        (-4., 2.),
        (6., 0.),
        (-6., 0.),
        (0., 3.),
    ] {
        let sample = probe(at, danger, side, x, y);
        let Some(p) = safe_foot(sample) else { continue };
        if p.far(sample) > 2.
            || p.far(at) > 7.
            || p.far(at) < 1.4
            || (p.z - at.z).abs() > 1.6
            || p.far(here) < 2.
            || p.far(here) > 14.
            || p.far(danger) < 4.
            || !spaced(p, slot, occupied)
            || !clear_point(p)
        {
            continue;
        }
        if screened(p, ped, enemy, danger) {
            return Some((p, true));
        }
        if crowded && !protected && fallback.is_none() && p.far(danger) >= at.far(danger) - 0.5 {
            fallback = Some((p, false))
        }
    }
    fallback
}
fn formation_needed(mode: Mode, ordered: bool, moving: bool, distance: f32, running: bool) -> bool {
    ordered
        || moving
        || mode == Mode::Auto
        || distance
            > if running {
                9.
            } else if mode == Mode::Follow {
                11.
            } else {
                15.
            }
}
#[test]
fn cover_spacing_and_threat_direction() {
    let p = Vec3::new(0., 0., 0.);
    let enemy = Vec3::new(0., 15., 0.);
    let a = probe(p, enemy, 1., 3., 1.);
    let b = probe(p, enemy, -1., 3., 1.);
    assert!(a.x < 0. && b.x > 0. && a.y < 0.);
    assert!(spaced(a, 0, &[(1, b)]));
    assert!(!spaced(a, 0, &[(1, a)]));
    assert!(spaced(a, 0, &[(0, a)]));
    assert!(local_barrier(p, a));
    assert!(!local_barrier(p, enemy));
    assert!(!formation_needed(Mode::Spread, false, false, 8., false));
    assert!(formation_needed(Mode::Spread, true, false, 8., false));
    assert!(formation_needed(Mode::Follow, false, false, 10., true));
}
