// Granger, from Kerosene's vehicle list. Seat -1 is the driver, 0..2 passengers.
const GRANGER: u64 = 0x1226_EFAF_EE3C_CE80;
const CAPACITY: usize = 4;
struct Arrival {
    car: Guid,
    team: Vec<Guid>,
    marker: i32,
    destination: Vec3,
    started: Instant,
    routed: Instant,
    exit: Option<Instant>,
    progress: Instant,
    recovered: bool,
    last_pos: Vec3,
    walking: Vec<Guid>,
    unit: usize,
}
fn lineup(shuffle: &std::hash::RandomState, n: usize, used: &[u64]) -> Vec<usize> {
    let mut indices = Vec::new();
    if n == 0 || n > MOST_GUARDS || used.len() + n > MOST_GUARDS {
        return indices;
    }
    use std::hash::BuildHasher;
    // Reuse this randomized ordering until payment succeeds so the quote matches checkout.
    indices.extend(
        (0..crate::menu::GUARDS.len()).filter(|&i| !used.contains(&crate::menu::GUARDS[i].1)),
    );
    indices.sort_by_key(|&i| shuffle.hash_one(crate::menu::GUARDS[i].1));
    indices.truncate(n);
    indices
}
fn staged_health(actual: i32, expected: i32) -> bool {
    actual > FLOOR && actual.abs_diff(expected) <= 1
}
#[test]
fn elite_health_readback() {
    assert!(staged_health(1119, 1120));
    assert!(staged_health(1120, 1120));
    assert!(!staged_health(1118, 1120));
    assert!(!staged_health(700, 1120));
    assert!(!staged_health(0, 1120));
    assert!(!staged_health(FLOOR, FLOOR + 1));
}
// VISE resolves a spawned guard using the closest ped within ten metres.
// Prefer an isolated, loaded point away from view, then immediately seat them.
fn boarding_point(me: Guid, seed: usize) -> Option<Vec3> {
    let here = coords(me);
    let occupied: Vec<_> = nearby_peds(me)
        .into_iter()
        .filter(|p| exists(*p))
        .map(coords)
        .collect();
    let mut backup = None;
    for r in [46., 34., 56.] {
        for i in 0..8 {
            if let Some(p) = safe_foot(radial(here, r, i + seed))
                && (22.0..=65.0).contains(&p.far(here))
                && occupied.iter().all(|q| q.far(p) > 11.)
            {
                if !visible(p) {
                    return Some(p);
                }
                backup.get_or_insert(p);
            }
        }
    }
    backup
}
fn road(near: Vec3) -> Option<Vec3> {
    if !natives::has(natives::ROAD_NODE) {
        return None;
    }
    // Kerosene teleport.cpp roadNode uses aligned, tightly packed float output.
    let mut pos = [Vec3::default(); 2];
    let mut heading = Vec3::default();
    let ok: bool = native!(
        natives::ROAD_NODE,
        near,
        pos.as_mut_ptr(),
        &raw mut heading,
        1i32,
        3.0f32,
        false
    );
    (ok && pos[0].finite() && pos[0].far(near) < 310.).then_some(pos[0])
}
fn safe_foot(at: Vec3) -> Option<Vec3> {
    if !natives::has(natives::SAFE_COORD) {
        return None;
    }
    let mut out = Vec3::default();
    let ok: bool = native!(natives::SAFE_COORD, at, true, &raw mut out, 12i32);
    (ok && out.finite() && at.far(out) < 28.).then_some(out)
}
fn radial(at: Vec3, r: f32, i: usize) -> Vec3 {
    let a = i as f32 * std::f32::consts::FRAC_PI_4;
    Vec3::new(at.x + r * a.cos(), at.y + r * a.sin(), at.z)
}
// All limits are checked on the resolved road point, not the search probe.
const LOCAL_MAX: f32 = 60.;
fn local_road(here: Vec3, p: Vec3) -> bool {
    p.finite() && here.finite() && p.far(here) <= LOCAL_MAX && (p.z - here.z).abs() <= 4.5
}
fn dropoff(here: Vec3) -> Option<Vec3> {
    let mut best = road(here).filter(|p| local_road(here, *p) && p.far(here) <= 38.);
    if best.is_some_and(|p| p.far(here) < 10.) {
        return best;
    }
    for radius in [12., 27.] {
        for i in 0..8 {
            if let Some(p) = road(radial(here, radius, i))
                && local_road(here, p)
                && p.far(here) <= 38.
                && best.is_none_or(|q| q.far(here) > p.far(here))
            {
                best = Some(p);
            }
        }
        if best.is_some_and(|p| p.far(here) < 16.) {
            break;
        }
    }
    best
}
fn local_score(here: Vec3, dest: Vec3, p: Vec3, desired: f32, others: &[Vec3]) -> Option<f32> {
    let range = p.far(here);
    let trip = p.far(dest);
    if !local_road(here, p)
        || !local_road(here, dest)
        || range < 21.
        || !(15.0..=62.).contains(&trip)
        || (p.z - dest.z).abs() > 4.
        || others.iter().any(|q| q.far(p) < 12.)
    {
        return None;
    }
    let spacing = others
        .first()
        .map_or(0., |q| (p.far(*q) - 16.).abs() * 0.32);
    Some((range - desired).abs() + trip * 0.13 + (p.z - dest.z).abs() * 3. + spacing)
}
fn local_lane(here: Vec3, dest: Vec3, desired: f32, others: &[Vec3], unit: usize) -> Option<Vec3> {
    let mut options = Vec::new();
    for radius in [desired, (desired - 13.).max(23.), (desired + 13.).min(56.)] {
        for i in 0..12 {
            let angle = (i + unit * 6) as f32 * std::f32::consts::PI / 6.;
            let probe = Vec3::new(
                here.x + radius * angle.cos(),
                here.y + radius * angle.sin(),
                here.z,
            );
            let Some(p) = road(probe) else { continue };
            if options.iter().any(|(_, q): &(f32, Vec3)| p.far(*q) < 3.) {
                continue;
            }
            if let Some(mut score) = local_score(here, dest, p, desired, others) {
                if visible(p) {
                    score += 6.;
                }
                options.push((score, p));
            }
        }
    }
    options.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best = None;
    for (mut score, p) in options {
        if best.is_some_and(|(s, _)| score >= s) {
            break;
        }
        // Prefer a continuous street over a parallel carriageway, overpass or exit ramp.
        let mid = Vec3::new(
            (p.x + dest.x) * 0.5,
            (p.y + dest.y) * 0.5,
            (p.z + dest.z) * 0.5,
        );
        let Some(node) = road(mid).filter(|m| m.far(mid) < 12. && (m.z - mid.z).abs() < 3.) else {
            continue;
        };
        score += node.far(mid) * 1.2;
        if !clear_point(p) {
            continue;
        }
        if !safe_foot(p).is_some_and(|q| q.far(p) < 11. && (q.z - p.z).abs() < 1.8) {
            score += 10.;
        }
        if best.is_none_or(|(s, _)| score < s) {
            best = Some((score, p));
        }
    }
    best.map(|(_, p)| p)
}
fn curb(node: Vec3, here: Vec3, index: usize) -> Vec3 {
    let mut best = None;
    for i in 0..8 {
        if let Some(p) = safe_foot(radial(
            node,
            if index == 0 { 6. } else { 12. },
            i + index * 4,
        )) && (p.z - node.z).abs() < 1.6
            && p.far(node) < 16.
            && p.far(here) > 5.
            && clear_point(p)
            && best.is_none_or(|q: Vec3| q.far(here) > p.far(here))
        {
            best = Some(p)
        }
    }
    best.unwrap_or(node)
}
fn unload_now(at: f32, to_player: f32, driver_ok: bool, stalled: Duration) -> bool {
    !driver_ok || at < 8. || to_player < 12. || stalled >= Duration::from_secs(32)
}
fn delete_guard(p: Guid) {
    if exists(p) && player() != Some(p) {
        let mut p = p;
        let () = native!(natives::DELETE_PED, &raw mut p);
    }
}
impl Arrival {
    fn cleanup(&mut self) {
        if self.marker > 0
            && let Some(remove) = vh::get().and_then(|h| h.marker_remove)
        {
            remove(self.marker);
            self.marker = 0
        }
        if self.car.some().is_some() && exists(self.car) && natives::has(natives::RELEASE_SUV) {
            let mut car = self.car;
            let () = native!(natives::RELEASE_SUV, &raw mut car);
        }
    }
    fn begin(&mut self, style: u32) {
        self.started = Instant::now();
        self.routed = self.started;
        self.progress = self.started;
        let vehicle = self.car.some().is_some();
        let pin = if vehicle { self.car } else { self.team[0] };
        if let Some(add) = vh::get().and_then(|h| h.marker_add) {
            let e = vh::Entity {
                a: pin.low,
                b: pin.high,
            };
            if style != 0 {
                self.marker = add(e, style);
            }
            if self.marker <= 0 {
                self.marker = add(
                    vh::Entity {
                        a: pin.low,
                        b: pin.high,
                    },
                    0x1857_A152,
                )
            }
        }
        tracing::info!(
            unit = self.unit,
            vehicle,
            distance = self.last_pos.far(self.destination),
            "VSS dispatch"
        );
        if vehicle {
            drive_to(self.team[0], self.car, self.destination, 12., 4.);
        } else {
            self.exit = Some(self.started);
        }
    }
}
impl Guards {
    fn in_transit(&self, p: Guid) -> bool {
        self.arrivals.iter().any(|a| a.team.contains(&p))
    }
    fn plan(&self) -> Vec<usize> {
        let used: Vec<_> = self.roster.iter().flatten().map(|m| m.model).collect();
        lineup(&self.shuffle, self.quantity + 1, &used)
    }
    pub(super) fn resize_team(&mut self, up: bool) {
        let limit = MOST_GUARDS
            .saturating_sub(self.roster.as_ref().map_or(0, Vec::len))
            .max(1);
        self.quantity = (self.quantity + if up { 1 } else { limit - 1 }) % limit;
    }
    fn stage(&mut self, me: Guid, team: &mut [Member]) -> Result<(), String> {
        if !self.arrivals.is_empty() {
            return Err("Team already on the way".into());
        }
        let result = self.stage_all(me, team);
        if result.is_err() {
            self.cancel_dispatch()
        }
        result
    }
    pub(super) fn cancel_dispatch(&mut self) {
        for mut a in self.arrivals.drain(..) {
            for p in &a.team {
                delete_guard(*p)
            }
            a.cleanup();
        }
    }
    // Compare the game's whole appearance when available. The model allowlist
    // remains authoritative even if the runner cannot report appearance.
    fn spawn_security(&self, model: u64, pos: Vec3, heading: f32) -> Result<Guid, String> {
        if !crate::menu::GUARDS.iter().any(|&(_, id)| id == model) {
            return Err("Unsupported guard model".into());
        }
        let appearance = |p: Guid| -> Option<u64> {
            if !natives::has(natives::GET_ENTITY_APPEARANCE_HASH) {
                return None;
            }
            let id: u64 = native!(natives::GET_ENTITY_APPEARANCE_HASH, p);
            (!matches!(id, 0 | u64::MAX | 0xFFFFFFFF)).then_some(id)
        };
        for attempt in 1..=3 {
            let p = spawn(model, pos, heading)?;
            if self.is_guard(p) || self.in_transit(p) || player() == Some(p) {
                return Err("Guard identity mismatch. No charge.".into());
            }
            let actual: u64 = native!(natives::GET_ENTITY_MODEL, p);
            let look = appearance(p);
            let duplicate = look.is_some() && self.list.iter()
                .filter(|g| g.dead_at.is_none()).map(|g| g.ped)
                .chain(self.arrivals.iter().flat_map(|a| a.team.iter().copied()))
                .any(|other| exists(other) && appearance(other) == look);
            tracing::info!(?p, model, actual, ?look, duplicate, attempt, "VSS security appearance");
            if actual == model && !duplicate {
                return Ok(p);
            }
            delete_guard(p);
        }
        Err("Distinct guard unavailable. No charge.".into())
    }
    fn stage_all(&mut self, me: Guid, team: &mut [Member]) -> Result<(), String> {
        let hook = vh::get().ok_or("ViceHook unavailable")?;
        let (my_side, side) = self.sides(me);
        for (index, group) in team.chunks_mut(CAPACITY).enumerate() {
            // The first SUV can take several seconds to board.
            let here = coords(me);
            let end = dropoff(here);
            let desired = settings().approach;
            let others: Vec<_> = self.arrivals.iter().map(|a| a.last_pos).collect();
            let lane = end.and_then(|dest| local_lane(here, dest, desired, &others, index));
            let car_start = lane.zip(hook.spawn_vehicle);
            let end = curb(end.unwrap_or(here), here, index);
            let start = if let Some((start, _)) = car_start {
                start
            } else {
                [30., 22., 40., 16.]
                    .into_iter()
                    .flat_map(|r| (0..8).map(move |i| radial(here, r, i + index * 4)))
                    .filter_map(safe_foot)
                    .find(|p| {
                        (14.0..=45.).contains(&p.far(here))
                            && (p.z - here.z).abs() < 4.5
                            && self.arrivals.iter().all(|a| a.last_pos.far(*p) > 15.)
                    })
                    .ok_or("No safe approach. Try again shortly.")?
            };
            tracing::info!(
                unit = index + 1,
                vehicle = car_start.is_some(),
                desired,
                player_distance = start.far(here),
                pickup_distance = end.far(here),
                height = start.z - here.z,
                "VSS local pickup"
            );
            let heading = (-(end.x - start.x))
                .atan2(end.y - start.y)
                .to_degrees()
                .rem_euclid(360.);
            let mut out = [0; 2];
            let car = if let Some((_, make)) = car_start {
                if make(
                    GRANGER,
                    vh::Vector3::new(start.x, start.y, start.z + 0.4),
                    heading,
                    &mut out,
                ) == 0
                {
                    return Err("SUV unavailable".into());
                }
                let car = Guid {
                    low: out[0],
                    high: out[1],
                }
                .some()
                .filter(|c| exists(*c))
                .ok_or("SUV missing")?;
                let () = native!(natives::SET_ENTITY_AS_MISSION_ENTITY, car, true, true);
                let () = native!(natives::SET_ENTITY_VISIBLE, car, true);
                car
            } else {
                Guid::default()
            };
            self.arrivals.push(Arrival {
                unit: index + 1,
                walking: Vec::new(),
                progress: Instant::now(),
                recovered: false,
                last_pos: start,
                car,
                team: Vec::new(),
                marker: 0,
                destination: end,
                started: Instant::now(),
                routed: Instant::now(),
                exit: None,
            });
            for (i, m) in group.iter_mut().enumerate() {
                let seat = i as i32 - 1;
                let free: bool =
                    car.some().is_none() || native!(natives::IS_VEHICLE_SEAT_FREE, car, seat);
                if !free {
                    return Err("SUV seat unavailable".into());
                }
                let pos = if car.some().is_some() {
                    boarding_point(me, index * 4 + i).unwrap_or_else(|| offset(car, 3., i as f32))
                } else {
                    safe_foot(radial(start, 2., i * 2)).unwrap_or(start)
                };
                let p = match self.spawn_security(m.model, pos, heading) {
                    Ok(p) => p,
                    Err(e) if e == "The game didn't make the guard" => {
                        tracing::warn!(index, i, "VSS spawn unresolved, retrying once");
                        for _ in 0..6 {
                            (hook.wait)(0);
                        }
                        let retry = boarding_point(me, index * 4 + i + 4)
                            .filter(|p| p.far(pos) > 11.)
                            .ok_or("Guard unavailable. No charge.")?;
                        self.spawn_security(m.model, retry, heading)
                            .map_err(|_| "Guard unavailable. No charge.")?
                    }
                    Err(e) => return Err(e),
                };
                let actual: u64 = native!(natives::GET_ENTITY_MODEL, p);
                tracing::info!(
                    call = CALLS[m.call],
                    expected = m.model,
                    actual,
                    "VSS guard model"
                );
                if actual != m.model
                    || self.arrivals.iter().any(|a| a.team.contains(&p))
                    || self.is_guard(p)
                {
                    return Err("Guard identity mismatch. No charge.".into());
                }
                self.arrivals.last_mut().unwrap().team.push(p);
                hold(p);
                make_ours(p, my_side, side);
                arm(p, false);
                block_social(p);
                restore_stats(p, *m);
                let applied: i32 = native!(natives::GET_ENTITY_HEALTH, p);
                tracing::info!(applied, expected = m.pool(), "VSS staged guard");
                if !staged_health(applied, m.pool()) {
                    return Err("Tier health unavailable. No charge.".into());
                }
                m.ped = p;
                m.pid = std::process::id();
                m.active = true;
                if car.some().is_none() {
                    continue;
                }
                let () = native!(natives::SET_PED_INTO_VEHICLE, p, car, seat);
                for _ in 0..12 {
                    if vehicle(p) == Some(car) {
                        break;
                    }
                    (hook.wait)(0);
                }
                if vehicle(p) != Some(car) {
                    return Err("Guard could not board SUV".into());
                }
            }
        }
        if self.arrivals.iter().any(|a| {
            (a.car.some().is_some() && !exists(a.car))
                || a.team
                    .iter()
                    .any(|p| !exists(*p) || killed(*p) || vehicle(*p) != a.car.some())
        }) {
            return Err("Boarding interrupted".into());
        }
        Ok(())
    }
    fn start_dispatch(&mut self) -> String {
        let style = self.bridge.channel().map_or(0, |c| {
            c.shield.load(std::sync::atomic::Ordering::SeqCst) as u32
        });
        for a in &mut self.arrivals {
            a.begin(style)
        }
        self.next_arrival = None;
        if self.arrivals.iter().any(|a| a.car.some().is_none()) {
            "Foot approach required".into()
        } else if self.arrivals.len() == 2 {
            "Two SUVs dispatched".into()
        } else {
            "SUV dispatched".into()
        }
    }
    fn arrivals_tick(&mut self, me: Guid, now: Instant) {
        if self.arrivals.is_empty()
            || self.pending.is_some()
            || self.next_arrival.is_some_and(|t| now < t)
        {
            return;
        }
        self.next_arrival = Some(now + Duration::from_millis(350));
        let here = coords(me);
        let mut underway = Vec::new();
        let positions: Vec<_> = self.arrivals.iter().map(|a| (a.unit, a.last_pos)).collect();
        for mut a in std::mem::take(&mut self.arrivals) {
            let driver = a.team.first().copied();
            a.team.retain(|p| {
                if !self
                    .roster
                    .iter()
                    .flatten()
                    .any(|m| m.active && m.ped == *p)
                {
                    delete_guard(*p);
                    return false;
                }
                if !exists(*p) {
                    self.failed_arrival(*p);
                    return false;
                }
                if killed(*p) {
                    self.lost(*p);
                    super::say("Guard killed en route");
                    return false;
                }
                true
            });
            if a.team.is_empty() {
                a.cleanup();
                continue;
            }
            let valid = a.car.some().is_some() && exists(a.car);
            let elapsed = now.saturating_duration_since(a.routed);
            if a.exit.is_none() {
                let pos = if valid { coords(a.car) } else { a.last_pos };
                let driving =
                    valid && driver == a.team.first().copied() && vehicle(a.team[0]) == Some(a.car);
                if pos.far(a.last_pos) > 5. {
                    a.progress = now;
                    a.last_pos = pos
                }
                // A moving vehicle can circle forever. Revert to walking, never cancel a living team.
                let elapsed_trip = now.saturating_duration_since(a.started);
                let stalled = if elapsed_trip > Duration::from_secs(100)
                    && (!driving || speed(a.car) < 3.5)
                {
                    Duration::from_secs(32)
                } else {
                    now.saturating_duration_since(a.progress)
                };
                // One local reroute for a stuck vehicle or a long detour. Use the
                // same distance and elevation checks as the original pickup.
                if self.ops.prefs.recover
                    && !a.recovered
                    && driving
                    && pos.far(here) > 30.
                    && (stalled >= Duration::from_secs(12)
                        || (elapsed_trip >= Duration::from_secs(10) && pos.far(here) > 78.))
                    && elapsed >= Duration::from_secs(2)
                    && !partner_aboard(a.car)
                    && vehicle(me) != Some(a.car)
                    && let Some(dest) = dropoff(here)
                {
                    let mut others: Vec<_> = positions
                        .iter()
                        .filter(|(u, _)| *u != a.unit)
                        .map(|(_, p)| *p)
                        .collect();
                    others.extend(underway.iter().map(|t: &Arrival| t.last_pos));
                    others.push(pos);
                    a.recovered = true;
                    if let Some(next) = local_lane(here, dest, 27., &others, a.unit - 1)
                        .filter(|p| p.far(here) < pos.far(here))
                    {
                        let heading = (-(dest.x - next.x))
                            .atan2(dest.y - next.y)
                            .to_degrees()
                            .rem_euclid(360.);
                        tracing::info!(
                            unit = a.unit,
                            old_distance = pos.far(here),
                            player_distance = next.far(here),
                            "VSS local reroute"
                        );
                        super::put(a.car, next, heading);
                        a.progress = now;
                        a.last_pos = next;
                        a.routed = now;
                        a.destination = curb(dest, here, a.unit - 1);
                        drive_to(a.team[0], a.car, a.destination, 10., 4.);
                        underway.push(a);
                        continue;
                    }
                }
                let near = unload_now(pos.far(a.destination), pos.far(here), driving, stalled);
                if near && (!driving || speed(a.car) < 3.5) {
                    tracing::info!(
                        unit = a.unit,
                        ?stalled,
                        driving,
                        range = pos.far(here),
                        "VSS continuing on foot"
                    );
                    for &p in &a.team {
                        if vehicle(p).is_some() {
                            let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, p, 0i32, 0i32);
                        }
                    }
                    a.exit = Some(now);
                    a.routed = now;
                } else if driving && elapsed > Duration::from_secs(5) {
                    if let Some(dest) = dropoff(here) {
                        a.destination = curb(dest, here, a.unit - 1)
                    }
                    drive_to(
                        a.team[0],
                        a.car,
                        a.destination,
                        if near { 4. } else { 12. },
                        7.,
                    );
                    a.routed = now;
                }
            }
            if let Some(t) = a.exit {
                let retry = now.saturating_duration_since(a.routed) > Duration::from_secs(6);
                let unit = a.unit;
                let walk = &mut a.walking;
                a.team.retain(|p| {
                    let age = now.saturating_duration_since(t);
                    if vehicle(*p).is_some() {
                        if retry {
                            let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, *p, 0i32, 0i32);
                        }
                        if age > Duration::from_secs(18) && retry {
                            let () =
                                native!(natives::CLEAR_PED_TASKS_IMMEDIATELY, *p, false, false);
                        }
                        return true;
                    }
                    let Some((i, m)) = self
                        .roster
                        .iter()
                        .flatten()
                        .enumerate()
                        .find(|(_, m)| m.ped == *p && m.active)
                    else {
                        return false;
                    };
                    let m = *m;
                    if coords(*p).far(here) > 14. {
                        if !walk.contains(p) || retry {
                            if !walk.contains(p) {
                                walk.push(*p)
                            }
                            hold(*p);
                            follow(*p, me, i, 3);
                            if self.ops.prefs.foot
                                && age > Duration::from_secs(35)
                                && vehicle(me).is_none()
                                && !boarding(me)
                                && vehicle(*p).is_none()
                                && !boarding(*p)
                            {
                                if let Some(spot) = catch_point(me, i) {
                                    super::put(*p, spot, native!(natives::GET_ENTITY_HEADING, me));
                                    tracing::info!(unit, "VSS recovered blocked pedestrian route");
                                }
                            }
                        }
                        return true;
                    }
                    let hp: i32 = native!(natives::GET_ENTITY_HEALTH, *p);
                    self.enlist(*p, me, m.tier);
                    set_pool(*p, hp, m.tier);
                    false
                });
                if retry {
                    a.routed = now
                }
                if a.team.is_empty() {
                    let c = std::mem::take(&mut a.car);
                    self.park_car(c, now);
                    a.cleanup();
                    tracing::info!(unit, "VSS team on site");
                    super::say(format!("Unit {unit} on site"));
                    continue;
                }
            }
            underway.push(a)
        }
        self.arrivals = underway;
    }
    fn failed_arrival(&mut self, p: Guid) {
        if let Some(r) = self.roster.as_mut()
            && let Some(m) = r.iter_mut().find(|m| m.ped == p)
        {
            m.stand_down(m.health, self.clock.unwrap_or(0));
            if self.clock.is_none() {
                m.recovered_at = None;
            }
            save_roster(r);
        }
        super::say("Dispatch interrupted. Recall free.");
    }
}
#[cfg(test)]
mod dispatch_tests {
    use super::*;
    #[test]
    fn local_dispatch_bounds() {
        let here = Vec3::default();
        let at = |x, z| Vec3::new(x, 0., z);
        let score = |p| local_score(here, here, p, 38., &[]);
        assert!(score(at(38., 0.)).unwrap() < score(at(55., 0.)).unwrap());
        for p in [
            at(142., 0.),
            at(123., 0.),
            at(60.1, 0.),
            at(38., 8.),
            at(38., -8.),
            at(12., 0.),
            at(f32::NAN, 0.),
        ] {
            assert_eq!(score(p), None);
        }
        assert!(score(at(60., 0.)).is_some());
        assert!(local_score(here, at(25., 0.), at(-42., 0.), 38., &[]).is_none());
    }
    #[test]
    fn second_vehicle_separation() {
        let here = Vec3::default();
        let a = Vec3::new(38., 0., 0.);
        assert!(local_score(here, here, Vec3::new(41., 0., 0.), 38., &[a]).is_none());
        assert!(local_score(here, here, Vec3::new(52., 0., 0.), 38., &[a]).is_some());
    }
    #[test]
    fn road_dropoff_works_even_far_from_player() {
        assert!(unload_now(7., 180., true, Duration::ZERO));
        assert!(unload_now(90., 120., true, Duration::from_secs(33)));
        assert!(!unload_now(120., 160., true, Duration::from_secs(1)));
        assert!(unload_now(100., 110., false, Duration::ZERO));
    }
    #[test]
    fn formation() {
        for (n, seats) in [
            (1, vec![1]),
            (2, vec![2]),
            (3, vec![3]),
            (4, vec![4]),
            (5, vec![4, 1]),
            (6, vec![4, 2]),
            (7, vec![4, 3]),
            (8, vec![4, 4]),
        ] {
            let plan = lineup(&Default::default(), n, &[]);
            assert_eq!(
                plan.chunks(CAPACITY).map(|g| g.len()).collect::<Vec<_>>(),
                seats
            );
            let mut keys: Vec<_> = plan.iter().map(|i| crate::menu::GUARDS[*i].1).collect();
            keys.sort();
            keys.dedup();
            assert_eq!(keys.len(), n);
        }
        assert!(lineup(&Default::default(), 9, &[]).is_empty());
    }
    #[test]
    fn stable_quote_until_checkout() {
        let key = std::hash::RandomState::new();
        let all = lineup(&key, 8, &[]);
        assert_eq!(lineup(&key, 3, &[]), all[..3]);
        assert!((0..8).any(|_| lineup(&Default::default(), 8, &[]) != all));
    }
    #[test]
    fn distinct_from_existing() {
        let reserved = crate::menu::GUARDS[0].1;
        assert!(!lineup(&Default::default(), 5, &[reserved]).contains(&0));
        assert!(lineup(&Default::default(), 8, &[reserved]).is_empty());
    }
}

const CALLS: [&str; 20] = [
    "Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel", "India", "Juliet",
    "Kilo", "Lima", "Mike", "Oscar", "Romeo", "Sierra", "Tango", "Victor", "X-ray", "Zulu",
];
fn pick_call(used: &[usize]) -> usize {
    use std::hash::{BuildHasher, RandomState};
    let start = RandomState::new().hash_one(used) as usize % CALLS.len();
    (0..CALLS.len())
        .map(|i| (start + i) % CALLS.len())
        .find(|n| !used.contains(n))
        .unwrap_or(0)
}
fn allow_response(before: i32, hp: i32, last: bool, firing: bool, firearm: bool) -> bool {
    before > hp && last && firing && firearm
}
#[test]
fn unique_radio_names() {
    let mut used = vec![];
    for _ in 0..8 {
        let c = pick_call(&used);
        assert!(!used.contains(&c));
        used.push(c);
    }
}
#[test]
fn no_fire_for_threats_or_melee() {
    assert!(!allow_response(100, 100, true, true, true));
    assert!(!allow_response(100, 90, false, true, true));
    assert!(!allow_response(100, 90, true, false, true));
    assert!(!allow_response(100, 90, true, true, false));
    assert!(allow_response(100, 90, true, true, true));
}
