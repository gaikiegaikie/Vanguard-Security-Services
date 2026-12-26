// Do not infer a free seat from a missing occupant handle alone.
fn capacity(car: Guid) -> i32 {
    if !natives::has(natives::MAX_PASSENGERS) {
        return 0;
    }
    let n: i32 = native!(natives::MAX_PASSENGERS, car);
    if (1..=16).contains(&n) { n.min(8) } else { 0 }
}
fn occupant(car: Guid, s: i32) -> Option<Guid> {
    if !natives::has(natives::GET_PED_IN_VEHICLE_SEAT) {
        return None;
    }
    let d: Guid = native!(natives::GET_PED_IN_VEHICLE_SEAT, car, s);
    d.some().filter(|p| exists(*p))
}
fn vacant(car: Guid, s: i32) -> bool {
    natives::has(natives::GET_PED_IN_VEHICLE_SEAT)
        && native!(natives::IS_VEHICLE_SEAT_FREE, car, s)
        && occupant(car, s).is_none()
}
fn partner_aboard(car: Guid) -> bool {
    (-1..capacity(car)).any(|s| occupant(car, s).is_some_and(is_partner))
}
fn boarding(p: Guid) -> bool {
    natives::has(natives::IS_BOARDING) && native!(natives::IS_BOARDING, p)
}
fn rear_available(index: i32, seats: i32, stationary: bool, free: bool) -> bool {
    stationary && free && (1..=2).contains(&index) && index < seats
}
struct Transport {
    car: Guid,
    last: Vec3,
    moved: Instant,
    late: Option<Instant>,
    driver: Option<Guid>,
    parked: bool,
    rally: bool,
}
fn shut(c: Guid) {
    if natives::has(natives::SET_VEHICLE_DOOR_SHUT) && exists(c) {
        for d in 0..4i32 {
            let () = native!(natives::SET_VEHICLE_DOOR_SHUT, c, d, false);
        }
    }
}
fn release(c: Guid) {
    if natives::has(natives::RELEASE_SUV) && exists(c) {
        let mut a = c;
        let () = native!(natives::RELEASE_SUV, &raw mut a);
    }
}
fn clear_point(p: Vec3) -> bool {
    if !p.finite() {
        return false;
    }
    let from = Vec3::new(p.x, p.y, p.z + 0.5);
    let to = Vec3::new(p.x, p.y, p.z + 3.0);
    let t: i32 = native!(
        natives::SHAPE_TEST_LOS,
        from,
        to,
        -1i32,
        Guid::default(),
        7i32
    );
    let mut hit = Guid::default();
    let mut end = Vec3::default();
    let mut normal = Vec3::default();
    let mut e = Guid::default();
    let result: u32 = native!(
        natives::GET_SHAPE_TEST_RESULT,
        t,
        &raw mut hit,
        &raw mut end,
        &raw mut normal,
        &raw mut e,
        false
    );
    result == 2 && hit.low & 255 == 0
}
fn visible(p: Vec3) -> bool {
    natives::has(natives::IS_SPHERE_VISIBLE) && native!(natives::IS_SPHERE_VISIBLE, p, 2.0f32)
}
fn behind(me: Guid, index: usize, others: &[Vec3]) -> Option<Vec3> {
    let here = coords(me);
    let mut fallback = None;
    for dist in [32., 42., 50., 60., 72.] {
        let spot = offset(me, 0., -dist - index as f32 * 10.);
        if let Some(p) = road(spot)
            && p.far(spot) < 20.
            && p.far(here) > 25.
            && (here.z - p.z).abs() < 9.
            && others.iter().all(|q| q.far(p) > 9.)
            && clear_point(p)
            && clear_point(Vec3::new(p.x + 1.6, p.y, p.z))
            && clear_point(Vec3::new(p.x - 1.6, p.y, p.z))
        {
            if !visible(p) {
                return Some(p);
            }
            fallback.get_or_insert(p);
        }
    }
    fallback
}
fn spawn_car(p: Vec3, h: f32) -> Option<Guid> {
    let make = vh::get()?.spawn_vehicle?;
    let mut out = [0; 2];
    if make(GRANGER, vh::Vector3::new(p.x, p.y, p.z + 0.4), h, &mut out) == 0 {
        return None;
    }
    let c = Guid {
        low: out[0],
        high: out[1],
    }
    .some()
    .filter(|v| exists(*v))?;
    let () = native!(natives::SET_ENTITY_AS_MISSION_ENTITY, c, true, true);
    let () = native!(natives::SET_ENTITY_VISIBLE, c, true);
    Some(c)
}
fn catch_point(me: Guid, i: usize) -> Option<Vec3> {
    let here = coords(me);
    let mut fallback = None;
    for r in [7., 11., 15.] {
        let (x, y) = Mode::Spread.slot(i);
        if let Some(p) = safe_foot(offset(me, x, y - r))
            && (6.0..27.).contains(&p.far(here))
            && (p.z - here.z).abs() < 4.
            && clear_point(p)
        {
            if !visible(p) {
                return Some(p);
            }
            fallback.get_or_insert(p);
        }
    }
    fallback
}
fn late(timer: &mut Option<Instant>, bad: bool, now: Instant, secs: u32) -> bool {
    if !bad {
        *timer = None;
        return false;
    }
    now.saturating_duration_since(*timer.get_or_insert(now)) >= Duration::from_secs(secs as u64)
}
fn transport_count(guards: usize, free: usize) -> usize {
    guards.saturating_sub(free).div_ceil(4).min(2)
}
fn passenger(p: Guid, c: Guid, seat: i32, g: &mut Guard, now: Instant, recover: bool) {
    if vehicle(p) == Some(c) {
        g.ride = Some(c);
        g.enter_told = None;
        g.seat_since = None;
        return;
    }
    if vehicle(p).is_some() || !vacant(c, seat) || speed(c) > 0.7 || partner_aboard(c) {
        return;
    }
    let time = now.saturating_duration_since(*g.seat_since.get_or_insert(now));
    if recover
        && time >= Duration::from_secs(settings().recovery_seconds.into())
        && !boarding(p)
        && speed(c) < 0.3
        && settings().recovery_seconds > 0
    {
        let () = native!(natives::SET_PED_INTO_VEHICLE, p, c, seat);
        g.seat_since = None;
    } else if Guard::since(g.enter_told, now) > Duration::from_secs(5) {
        let () = native!(
            natives::TASK_ENTER_VEHICLE,
            p,
            c,
            10000i32,
            seat,
            2.0f32,
            0i32
        );
        g.enter_told = Some(now);
    }
}
impl Guards {
    pub(super) fn release_fleet(&mut self) {
        for t in self.ops.fleet.drain(..) {
            release(t.car)
        }
    }
    fn park_car(&mut self, c: Guid, now: Instant) {
        if c.some().is_none() || !exists(c) {
            return;
        }
        shut(c);
        if self.ops.fleet.len() >= 2 {
            release(c);
            return;
        }
        self.ops.fleet.push(Transport {
            car: c,
            last: coords(c),
            moved: now,
            late: None,
            driver: None,
            parked: true,
            rally: false,
        });
    }
    pub(super) fn rally(&mut self, me: Guid) -> Result<String, String> {
        if vehicle(me).is_some() {
            for t in &mut self.ops.fleet {
                t.rally = true;
            }
            return Ok("Escort recovery requested".into());
        }
        let mut n = 0;
        for (i, g) in self.list.iter_mut().enumerate() {
            if g.stay
                || boarding(g.ped)
                || g.medical
                || g.dead_at.is_some()
                || !exists(g.ped)
                || vehicle(g.ped).is_some()
                || self.ops.aid.is_some_and(|a| g.ped == a.helper)
            {
                continue;
            }
            if let Some(p) = catch_point(me, i) {
                super::put(g.ped, p, native!(natives::GET_ENTITY_HEADING, me));
                g.pace = 0;
                g.delayed = None;
                n += 1;
            }
        }
        Ok(format!("Regrouped {n} guards"))
    }
    fn convoy_tick(&mut self, me: Guid, mine: Option<Guid>, now: Instant) -> Vec<Guid> {
        let prefs = self.ops.prefs;
        let mut assigned = Vec::new();
        // Cancel pending escort entry if either protagonist takes that vehicle.
        for g in &mut self.list {
            if !g.medical
                && g.dead_at.is_none()
                && exists(g.ped)
                && let Some(c) = g.ride
                && exists(c)
                && (Some(c) == mine || partner_aboard(c))
                && g.enter_told.is_some()
                && vehicle(g.ped).is_none()
            {
                let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
                g.ride = None;
                g.enter_told = None;
                g.seat_since = None;
                g.pace = 0;
            }
        }
        self.ops.fleet.retain(|t| {
            if !exists(t.car) {
                return false;
            }
            if Some(t.car) == mine
                || partner_aboard(t.car)
                || Some(t.car) == self.chosen_car
                || native!(natives::IS_ENTITY_DEAD, t.car)
                || (natives::has(natives::IS_VEHICLE_DRIVEABLE)
                    && !native!(natives::IS_VEHICLE_DRIVEABLE, t.car, false))
            {
                release(t.car);
                return false;
            }
            true
        });
        let Some(car) = mine else {
            for t in &mut self.ops.fleet {
                if t.parked {
                    continue;
                }
                if speed(t.car) > 2.0
                    && let Some(d) = driver_of(t.car)
                    && self.list.iter().any(|g| g.ped == d)
                {
                    if let Some(to) = safe_foot(coords(t.car)) {
                        drive_to(d, t.car, to, 3., 3.)
                    }
                    assigned.extend(
                        self.list
                            .iter()
                            .filter(|g| {
                                !g.medical
                                    && g.dead_at.is_none()
                                    && exists(g.ped)
                                    && vehicle(g.ped) == Some(t.car)
                            })
                            .map(|g| g.ped),
                    );
                    continue;
                }
                let mut empty = true;
                for g in &mut self.list {
                    if g.dead_at.is_none()
                        && !g.medical
                        && exists(g.ped)
                        && vehicle(g.ped) == Some(t.car)
                    {
                        empty = false;
                        if Guard::since(g.exit_since, now) > Duration::from_secs(4) {
                            let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, g.ped, 0i32, 0i32);
                            g.exit_since = Some(now);
                        }
                        assigned.push(g.ped)
                    }
                }
                if empty {
                    shut(t.car);
                    t.parked = true;
                    t.driver = None;
                    t.late = None
                }
            }
            return assigned;
        };
        let mut seats = Vec::new();
        let mut overflow = Vec::new();
        let mut eligible = vec![];
        for (i, g) in self.list.iter().enumerate() {
            if g.stay
                || g.medical
                || g.dead_at.is_some()
                || Some(g.ped) == self.chosen_driver
                || self.errand.is_some_and(|(p, _)| p == g.ped)
                || !exists(g.ped)
                || self.ops.aid.is_some_and(|a| a.helper == g.ped)
            {
                continue;
            }
            let in_car = vehicle(g.ped);
            if in_car == mine {
                assigned.push(g.ped);
                continue;
            }
            if in_car.is_some_and(|c| self.ops.fleet.iter().any(|t| t.car == c)) {
                overflow.push(i)
            } else if in_car.is_none() && g.target.is_none() && self.foes.is_empty() {
                eligible.push(i)
            }
        }
        // Keep both front seats available to the protagonists. Never send a
        // door-entry task to their car. Use only positively verified rear seats.
        let cap = capacity(car);
        let stopped = speed(car) < 0.3 && driver_of(car).is_some();
        if prefs.ride && stopped && !on_bike(me) {
            for s in 1..cap.min(3) {
                if rear_available(s, cap, stopped, vacant(car, s)) {
                    seats.push(s)
                }
            }
        }
        for i in eligible {
            let g = &mut self.list[i];
            if !seats.is_empty()
                && g.ride.is_none()
                && !boarding(g.ped)
                && coords(g.ped).far(coords(car)) < 12.
            {
                let s = seats.remove(0);
                if vacant(car, s) && speed(car) < 0.3 && vehicle(me) == Some(car) {
                    let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
                    let () = native!(natives::SET_PED_INTO_VEHICLE, g.ped, car, s);
                    if vehicle(g.ped) == Some(car) && occupant(car, s) == Some(g.ped) {
                        tracing::info!(guard=?g.ped,seat=s,"VSS rear seat confirmed");
                        g.ride = Some(car);
                        g.enter_told = None;
                        g.seat_since = None;
                        g.pace = 0;
                        assigned.push(g.ped);
                        continue;
                    }
                }
            }
            overflow.push(i)
        }
        if !prefs.escort {
            for &i in &overflow {
                let g = &mut self.list[i];
                if let Some(c) = vehicle(g.ped) {
                    if speed(c) > 2. {
                        if driver_of(c) == Some(g.ped) {
                            drive_to(g.ped, c, coords(c), 2., 3.)
                        }
                    } else if Guard::since(g.exit_since, now) > Duration::from_secs(4) {
                        let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, g.ped, 0i32, 0i32);
                        g.exit_since = Some(now);
                    }
                    assigned.push(g.ped);
                }
            }
            return assigned;
        }
        if overflow.is_empty() {
            return assigned;
        }
        let n = transport_count(overflow.len(), 0);
        let mut positions: Vec<_> = self.ops.fleet.iter().map(|t| coords(t.car)).collect();
        let h: f32 = native!(natives::GET_ENTITY_HEADING, me);
        if self.ops.fleet.len() < n && self.ops.next_spawn.is_none_or(|t| t <= now) {
            self.ops.next_spawn = Some(now + Duration::from_secs(3));
            if let Some(point) = behind(me, self.ops.fleet.len(), &positions)
                && let Some(c) = spawn_car(point, h)
            {
                tracing::info!(vehicle=?c,"VSS escort spawned");
                self.park_car(c, now);
                positions.push(point)
            }
        }
        let mut todo: Vec<_> = overflow
            .iter()
            .copied()
            .filter(|i| vehicle(self.list[*i].ped).is_none())
            .collect();
        let reroute = self.ops.next_route.is_none_or(|t| t <= now);
        if reroute {
            self.ops.next_route = Some(now + Duration::from_secs(1))
        }
        for (j, t) in self.ops.fleet.iter_mut().enumerate() {
            let c = t.car;
            let mut riders: Vec<_> = overflow
                .iter()
                .copied()
                .filter(|i| vehicle(self.list[*i].ped) == Some(c))
                .collect();
            if riders.is_empty() && todo.is_empty() {
                continue;
            }
            let driver = driver_of(c);
            if driver.is_some_and(|p| !riders.iter().any(|i| self.list[*i].ped == p)) {
                continue;
            }
            let pos = coords(c);
            let gap = pos.far(coords(me));
            if t.parked || pos.far(t.last) > 4. {
                t.last = pos;
                t.moved = now;
            }
            t.parked = false;
            let tipped = natives::has(natives::IS_ENTITY_UPSIDEDOWN)
                && native!(natives::IS_ENTITY_UPSIDEDOWN, c);
            let stuck =
                gap > 55. && now.saturating_duration_since(t.moved) > Duration::from_secs(9);
            let cfg = settings();
            if (t.rally
                || (prefs.recover
                    && late(
                        &mut t.late,
                        gap > cfg.vehicle_distance as f32 || stuck || tipped,
                        now,
                        cfg.recovery_seconds,
                    )))
                && let Some(p) = behind(me, j, &positions)
            {
                t.rally = false;
                assigned.extend(riders.iter().map(|i| self.list[*i].ped));
                tracing::info!(vehicle=?c,gap,stuck,tipped,"VSS escort recovery");
                super::put(c, p, h);
                if natives::has(natives::SET_VEHICLE_ON_GROUND_PROPERLY) {
                    let () = native!(natives::SET_VEHICLE_ON_GROUND_PROPERLY, c, false);
                }
                t.late = None;
                t.moved = now;
                positions[j] = p;
                continue;
            }
            if driver.is_none() && !riders.is_empty() && speed(c) < 0.3 && vacant(c, -1) {
                let () = native!(
                    natives::SET_PED_INTO_VEHICLE,
                    self.list[riders[0]].ped,
                    c,
                    -1i32
                );
            }
            let initial = riders.len();
            for s in -1..3i32 {
                if todo.is_empty() || riders.len() >= 4 {
                    break;
                }
                if !vacant(c, s) || speed(c) > 0.7 {
                    continue;
                }
                let i = todo.remove(0);
                let g = &mut self.list[i];
                let () = native!(natives::REMOVE_PED_FROM_GROUP, g.ped);
                passenger(g.ped, c, s, g, now, prefs.recover);
                riders.push(i)
            }
            if let Some(d) = driver
                && reroute
                && initial == riders.len()
            {
                let dist = [10., 18., 30.][prefs.gap] + j as f32 * 14.;
                let to = offset(car, 0., -dist);
                if t.driver != Some(d) {
                    shut(c);
                    t.driver = Some(d)
                }
                let pace = (speed(car) + (gap - dist) * 0.23).clamp(4., 42.);
                drive_to(
                    d,
                    c,
                    road(to).filter(|p| p.far(to) < 10.).unwrap_or(to),
                    pace,
                    5.,
                );
            }
            for i in riders {
                let g = &mut self.list[i];
                g.ride = Some(c);
                g.pace = 0;
                assigned.push(g.ped)
            }
        }
        assigned
    }
}

#[test]
fn two_vehicle_limit_and_overflow() {
    for (team, free, count) in [
        (1, 3, 0),
        (4, 0, 1),
        (5, 0, 2),
        (8, 3, 2),
        (8, 4, 1),
        (8, 0, 2),
        (8, 8, 0),
    ] {
        assert_eq!(transport_count(team, free), count);
    }
}
#[test]
fn recovery_needs_continuous_separation() {
    let mut since = None;
    let t = Instant::now();
    let seconds = Duration::from_secs;
    assert!(!late(&mut since, true, t, 10));
    assert!(!late(&mut since, false, t + seconds(9), 10));
    assert!(!late(&mut since, true, t + seconds(10), 10));
    assert!(late(&mut since, true, t + seconds(20), 10));
}
#[test]
fn field_preferences_roundtrip() {
    let p = Prefs {
        opacity: 0,
        quiet: true,
        medic: false,
        gap: 2,
        ride: false,
        ..Prefs::default()
    };
    assert_eq!(Prefs::parse(&p.encode()), p);
    let q = Prefs::parse("gap=99\nopacity=99");
    assert!(q.gap <= 2 && q.opacity <= 4)
}
#[test]
fn spread_has_eight_distinct_slots() {
    let mut slots = vec![];
    for i in 0..8 {
        let spot = Mode::Spread.slot(i);
        assert!(!slots.contains(&spot));
        slots.push(spot);
    }
    assert!(Mode::Cover.holds() && Mode::Hold.holds() && !Mode::Auto.holds());
}

#[test]
fn protagonists_keep_both_front_seats() {
    for i in [-1, 0, 3, 4, 7] {
        assert!(!rear_available(i, 8, true, true));
    }
    for i in [1, 2] {
        assert!(rear_available(i, 3, true, true));
        assert!(!rear_available(i, 3, true, false));
        assert!(!rear_available(i, 3, false, true));
        assert!(!rear_available(i, 1, true, true));
    }
}
