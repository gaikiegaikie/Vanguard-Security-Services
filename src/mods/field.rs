#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) enum Mode {
    Follow,
    #[default]
    Spread,
    Cover,
    Hold,
    Auto,
}
impl Mode {
    fn holds(self) -> bool {
        matches!(self, Self::Hold | Self::Cover)
    }
    fn formation(self, i: usize, speed: f32) -> (f32, f32) {
        if self == Self::Auto && speed > 4. {
            Self::Follow.slot(i)
        } else {
            self.slot(i)
        }
    }
    fn regroup_in_fight(self, moving: bool, error: f32, distance: f32, speed: f32) -> bool {
        match self {
            Self::Follow | Self::Spread => error > if moving { 1.8 } else { 4.0 },
            Self::Auto => {
                distance
                    > if moving {
                        8.
                    } else if speed > 4. {
                        10.
                    } else {
                        15.
                    }
            }
            _ => false,
        }
    }
    fn slot(self, i: usize) -> (f32, f32) {
        let (x, y) = SLOTS[i % 8];
        if self == Self::Follow {
            (x, y)
        } else {
            let col = if i % 2 == 0 { -1. } else { 1. };
            (
                col * [3.2, 5.8, 3.5, 6.4][(i / 2) % 4],
                [-1.5, -3.5, -6., -8.][(i / 2) % 4],
            )
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Prefs {
    pub opacity: usize,
    pub medic: bool,
    pub escort: bool,
    pub ride: bool,
    pub gap: usize,
    pub foot: bool,
    pub recover: bool,
    pub quiet: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            opacity: 4,
            medic: true,
            escort: true,
            ride: true,
            gap: 1,
            foot: true,
            recover: true,
            quiet: false,
        }
    }
}
impl Prefs {
    fn parse(s: &str) -> Self {
        let mut p = Self::default();
        for line in s.lines() {
            if let Some((k, v)) = line.split_once('=')
                && let Ok(n) = v.parse::<usize>()
            {
                match k {
                    "opacity" => p.opacity = n.min(4),
                    "medic" => p.medic = n == 1,
                    "escort" => p.escort = n == 1,
                    "ride" => p.ride = n == 1,
                    "gap" => p.gap = n.min(2),
                    "foot" => p.foot = n == 1,
                    "recover" => p.recover = n == 1,
                    "quiet" => p.quiet = n == 1,
                    _ => (),
                }
            }
        }
        p
    }
    fn encode(self) -> String {
        format!(
            "opacity={}\nmedic={}\nescort={}\nride={}\ngap={}\nfoot={}\nrecover={}\nquiet={}\n",
            self.opacity,
            self.medic as u8,
            self.escort as u8,
            self.ride as u8,
            self.gap,
            self.foot as u8,
            self.recover as u8,
            self.quiet as u8
        )
    }
    fn path() -> std::path::PathBuf {
        crate::data_dir().join("vss-preferences.ini")
    }
    pub fn save(self) -> bool {
        let path = Self::path();
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, self.encode())
            .and_then(|_| std::fs::rename(tmp, path))
            .is_ok()
    }
}
#[derive(Default)]
struct Ops {
    prefs: Prefs,
    loaded: bool,
    default_mode: Mode,
    default_carry: bool,
    fleet: Vec<Transport>,
    next_spawn: Option<Instant>,
    next_route: Option<Instant>,
    aid: Option<Aid>,
    rescue: Option<Guid>,
    hint: String,
    last_held: Option<Instant>,
    last_second: Option<Instant>,
    last_impact: Option<Instant>,
    health: Vec<(Guid, i32)>,
    shots: Vec<(Guid, Instant)>,
    check: Option<Instant>,
    recent_hit: Option<Instant>,
    fists: Vec<Guid>,
    partners: Vec<Guid>,
}
#[derive(Clone, Copy)]
struct Aid {
    patient: Guid,
    helper: Guid,
    start: Option<Instant>,
    sent: Instant,
}
const AI_CALL_RANGE: f32 = 10.;
const CASUALTY_RANGE: f32 = 15.;
fn can_respond(player: Vec3, patient: Vec3, helper: Vec3) -> bool {
    player.finite()
        && patient.finite()
        && helper.finite()
        && patient.far(player) <= CASUALTY_RANGE
        && patient.far(helper) <= AI_CALL_RANGE
        && (patient.z - helper.z).abs() <= 2.0
}
fn within_reach(patient: Vec3, helper: Vec3, manual: bool) -> bool {
    patient.finite()
        && helper.finite()
        && (patient.z - helper.z).abs() <= 0.9
        && patient.far(helper) <= if manual { 1.5 } else { 1.2 }
}
fn pose(p: Guid, hash: u32, duration: i32) {
    let () = native!(
        natives::TASK_START_SCENARIO_IN_PLACE_HASH,
        p,
        hash,
        duration,
        false,
        0u32,
        -1.0f32,
        false
    );
}
fn cancel_aid(ops: &mut Ops) {
    if let Some(a) = ops.aid.take()
        && exists(a.helper)
        && (a.start.is_some() || player() != Some(a.helper))
    {
        let () = native!(natives::CLEAR_PED_TASKS, a.helper, false, false);
    }
}
// Only freeze a VSS patient on foot, never a passenger or the helper.
fn anchor_patient(g: &mut Guard, enabled: bool) {
    let p = g.ped;
    let on = enabled && vehicle(p).is_none() && natives::has(natives::FREEZE_ENTITY_POSITION);
    if g.anchored != on {
        let () = native!(natives::FREEZE_ENTITY_POSITION, p, on);
        g.anchored = on;
        tracing::info!(patient=?p, anchored=on, "VSS patient position");
    }
}
fn exit_injury(p: Guid, force: bool) {
    if natives::has(natives::DISABLE_PED_INJURED_ON_GROUND_BEHAVIOUR) {
        let () = native!(natives::DISABLE_PED_INJURED_ON_GROUND_BEHAVIOUR, p, true);
    }
    if force && natives::has(natives::REVIVE_INJURED_PED) {
        let () = native!(natives::REVIVE_INJURED_PED, p);
    }
    if natives::has(natives::UNBLOCK_PED_GETUP) {
        let () = native!(natives::UNBLOCK_PED_GETUP, p);
    }
}
fn in_aid_range(patient: Vec3, helper: Vec3, manual: bool, started: bool) -> bool {
    within_reach(patient, helper, manual)
        || (manual && started && patient.finite() && helper.finite()
            && (patient.z - helper.z).abs() <= 0.9 && patient.far(helper) <= 1.85)
}
const PRONE: u32 = 0xF96C7EA6;
#[derive(Clone, Copy)]
enum Rising {
    Exiting(Instant),
    Standing(Instant),
    Reset(Instant),
}
#[derive(PartialEq, Debug)]
enum RiseStep {
    Wait,
    Stand,
    Force,
    Resume,
}
impl Rising {
    fn step(self, now: Instant, prone: Option<bool>, getting_up: bool) -> RiseStep {
        match self {
            Self::Exiting(t) => {
                let ms = now.saturating_duration_since(t).as_millis();
                if ms < 900 || (getting_up && ms < 4000) {
                    RiseStep::Wait
                } else if prone == Some(false) && !getting_up {
                    RiseStep::Stand
                } else if ms >= 2500 {
                    RiseStep::Force
                } else {
                    RiseStep::Wait
                }
            }
            Self::Standing(t) | Self::Reset(t) => {
                let ms = now.saturating_duration_since(t).as_millis();
                if ms < 1500 || (getting_up && ms < 3500) {
                    RiseStep::Wait
                } else if prone == Some(false) && !getting_up {
                    RiseStep::Resume
                } else if matches!(self, Self::Reset(_)) && ms < 3000 {
                    RiseStep::Wait
                } else if matches!(self, Self::Reset(_)) && prone.is_none() && !getting_up {
                    // Older profiles may have no posture probes. Log this separately.
                    RiseStep::Resume
                } else {
                    RiseStep::Force
                }
            }
        }
    }
}
// Observe normal orders without making a guard abandon cover or a hold command.
struct MovementCheck {
    start: Instant,
    last: Instant,
    previous: Vec3,
    meters: f32,
    samples: u32,
    lying_since: Option<Instant>,
    reported: bool,
}
impl MovementCheck {
    fn new(now: Instant, at: Vec3) -> Self {
        Self { start: now, last: now, previous: at, meters: 0., samples: 0, lying_since: None, reported: false }
    }
    fn relapse(&mut self, now: Instant, still_down: bool) -> bool {
        if !still_down {
            self.lying_since = None;
            return false;
        }
        now.saturating_duration_since(*self.lying_since.get_or_insert(now)) >= Duration::from_secs(2)
    }
    fn observe(&mut self, now: Instant, at: Vec3, walking: bool) -> bool {
        let elapsed = now.saturating_duration_since(self.last).as_secs_f32();
        let distance = (at.x - self.previous.x).hypot(at.y - self.previous.y);
        // Reject teleports, vertical pose changes and gaps between samples.
        if walking && elapsed <= 0.5 && at.finite() && self.previous.finite()
            && (at.z - self.previous.z).abs() <= 0.85
            && distance >= 0.035 && distance <= elapsed * 11.0
        {
            self.samples += 1;
            self.meters += distance;
        } else {
            self.samples = 0;
            self.meters = 0.;
        }
        self.previous = at;
        self.last = now;
        self.samples >= 3 && self.meters >= 0.6
    }
}
fn check_movement(g: &mut Guard, now: Instant, call: usize) {
    let Some(check) = g.movement_check.as_mut() else { return };
    if now.saturating_duration_since(check.last) < Duration::from_millis(180) { return; }
    let p = g.ped;
    let on_foot = vehicle(p).is_none() && !boarding(p)
        && natives::has(natives::IS_PED_ON_FOOT) && native!(natives::IS_PED_ON_FOOT, p);
    let gait = (natives::has(natives::IS_PED_WALKING) && native!(natives::IS_PED_WALKING, p))
        || (natives::has(natives::IS_PED_RUNNING) && native!(natives::IS_PED_RUNNING, p))
        || (natives::has(natives::IS_PED_SPRINTING) && native!(natives::IS_PED_SPRINTING, p));
    let lying = natives::has(natives::IS_PED_LYING_DOWN)
        .then(|| -> bool { native!(natives::IS_PED_LYING_DOWN, p) });
    let grounded = (natives::has(natives::IS_PED_IN_WRITHE) && native!(natives::IS_PED_IN_WRITHE, p))
        || (natives::has(natives::IS_PED_RAGDOLL) && native!(natives::IS_PED_RAGDOLL, p))
        || (natives::has(natives::IS_PED_GETTING_UP) && native!(natives::IS_PED_GETTING_UP, p))
        || (natives::has(natives::IS_PED_USING_SCENARIO_HASH)
            && native!(natives::IS_PED_USING_SCENARIO_HASH, p, PRONE));
    let confirmed = check.observe(now, coords(p), on_foot && gait && lying == Some(false) && !grounded);
    let elapsed = now.saturating_duration_since(check.start);
    let stuck = lying == Some(true) && vehicle(p).is_none() && !boarding(p)
        && !(natives::has(natives::IS_PED_GETTING_UP) && native!(natives::IS_PED_GETTING_UP, p))
        && !(natives::has(natives::IS_PED_RAGDOLL) && native!(natives::IS_PED_RAGDOLL, p));
    if check.relapse(now, stuck) && !g.retried_rise {
        tracing::warn!(guard=CALLS[call],patient=?p,"VSS persistent lying after revive, retrying once");
        g.retried_rise = true;
        g.movement_check = None;
        g.medical = true;
        g.rising = Some(Rising::Exiting(now));
        let () = native!(natives::CLEAR_PED_TASKS, p, false, false);
        return;
    }
    let timeout = elapsed >= Duration::from_secs(25);
    if !check.reported && (confirmed || timeout) {
        tracing::info!(guard=CALLS[call],patient=?p,confirmed,meters=check.meters,
            samples=check.samples,seconds=elapsed.as_secs_f32(),on_foot,gait,?lying,
            grounded,hold=g.stay,"VSS post-revive movement");
        check.reported = true;
    }
    // A guard can walk briefly and then collapse again.
    if timeout {
        g.movement_check = None;
    }
}
#[test]
fn transient_fall_does_not_retry_recovery() {
    let t = Instant::now();
    let mut c = MovementCheck::new(t, Vec3::default());
    let sec = Duration::from_secs;
    assert!(!c.relapse(t, true));
    assert!(!c.relapse(t + sec(1), false));
    assert!(!c.relapse(t + sec(3), true));
    assert!(!c.relapse(t + sec(4), true));
    assert!(c.relapse(t + sec(5), true));
}
#[test]
fn movement_requires_sustained_horizontal_travel_on_foot() {
    let t = Instant::now();
    let mut check = MovementCheck::new(t, Vec3::default());
    let mut sample = |i, x, z, gait| check.observe(t + Duration::from_millis(i), Vec3::new(x, 0., z), gait);
    assert!(!sample(200, 0., 1., true));
    assert!(!sample(400, 20., 1., true));
    assert!(!sample(600, 21., 1., false));
    assert!(!sample(800, 21.25, 1., true));
    assert!(!sample(1000, 21.5, 1., true));
    assert!(sample(1200, 21.75, 1., true));
}
fn stand_after_aid(g: &mut Guard, state: Rising, now: Instant) {
    let p = g.ped;
    let scenario = natives::has(natives::IS_PED_USING_SCENARIO_HASH)
        .then(|| -> bool { native!(natives::IS_PED_USING_SCENARIO_HASH, p, PRONE) });
    let lying = natives::has(natives::IS_PED_LYING_DOWN)
        .then(|| -> bool { native!(natives::IS_PED_LYING_DOWN, p) });
    let writhing = natives::has(natives::IS_PED_IN_WRITHE)
        && native!(natives::IS_PED_IN_WRITHE, p);
    let ragdoll = natives::has(natives::IS_PED_RAGDOLL)
        && native!(natives::IS_PED_RAGDOLL, p);
    // Ending the scripted pose alone says nothing about the game's injury tasks.
    let prone = if scenario == Some(true) || writhing || ragdoll { Some(true) } else { lying };
    let getting_up =
        natives::has(natives::IS_PED_GETTING_UP) && native!(natives::IS_PED_GETTING_UP, p);
    let action = state.step(now, prone, getting_up);
    match action {
        RiseStep::Wait => (),
        RiseStep::Stand | RiseStep::Force => {
            if action == RiseStep::Force {
                let hp: i32 = native!(natives::GET_ENTITY_HEALTH, p);
                exit_injury(p, true);
                let () = native!(natives::CLEAR_PED_TASKS_IMMEDIATELY, p, false, false);
                // Re-seat the same live ped at its own position only after a failed reset.
                if matches!(state, Rising::Reset(_)) && vehicle(p).is_none() {
                    let at = coords(p);
                    let heading: f32 = native!(natives::GET_ENTITY_HEADING, p);
                    if at.finite() && heading.is_finite() {
                        super::put(p, at, heading);
                    }
                }
                let () = native!(natives::SET_ENTITY_HEALTH, p, hp, Guid::default(), false, 0i32);
                g.rising = Some(Rising::Reset(now));
            } else {
                g.rising = Some(Rising::Standing(now));
            }
            let () = native!(natives::TASK_STAND_STILL, p, 600i32);
            tracing::info!(patient=?p,?action, ?scenario, ?lying, writhing, ragdoll, getting_up, "VSS post-revive stand");
        }
        RiseStep::Resume => {
            if prone.is_none() {
                tracing::warn!(patient=?p, "VSS posture unavailable after reset");
            }
            hold(p);
            block_social(p);
            g.rising = None;
            g.movement_check = Some(MovementCheck::new(now, coords(p)));
            g.medical = false;
            g.pace = 0;
            g.tasked = None;
            g.stuck = None;
            g.delayed = None;
            g.chasing = false;
            g.ride = None;
            g.seat_since = None;
            g.exit_since = None;
            g.enter_told = None;
            tracing::info!(patient=?p,?scenario, ?lying, writhing, ragdoll, getting_up, "VSS post-revive orders resumed");
        }
    }
}
fn casualty(g: &mut Guard, m: &mut Member) {
    g.rising = None;
    g.movement_check = None;
    g.retried_rise = false;
    g.medical = true;
    g.target = None;
    g.armed = false;
    g.pace = 0;
    g.recovery = RecoveryClock::default();
    let p = g.ped;
    let () = native!(natives::REMOVE_PED_FROM_GROUP, p);
    let () = native!(natives::CLEAR_PED_TASKS_IMMEDIATELY, p, false, false);
    arm(p, false);
    m.health = 1;
    m.armor = 0;
    let () = native!(natives::SET_ENTITY_INVINCIBLE, p, true);
    if natives::has(natives::DISABLE_PED_INJURED_ON_GROUND_BEHAVIOUR) {
        let () = native!(natives::DISABLE_PED_INJURED_ON_GROUND_BEHAVIOUR, p, true);
    }
    hold(p);
    set_pool(p, m.pool(), m.tier);
    anchor_patient(g, true);
    pose(p, PRONE, -1);
    tracing::info!(guard=CALLS[m.call],patient=?p,bleed=m.bleed,"VSS casualty");
    super::say(format!("{} down", CALLS[m.call]));
}
impl Guards {
    pub(super) fn prefs(&mut self) -> Prefs {
        if !self.ops.loaded {
            let mut p = std::fs::read_to_string(Prefs::path())
                .map(|s| Prefs::parse(&s))
                .unwrap_or_default();
            if !settings().bars {
                p.opacity = 0
            }
            self.ops.prefs = p;
            self.ops.loaded = true;
        }
        self.ops.prefs
    }
    pub(super) fn apply(&mut self, p: Prefs) {
        self.ops.prefs = p;
        if !p.save() {
            super::say("Preferences could not be saved")
        }
    }
    pub(super) fn wheel_team(&self) -> Vec<(Guid, &'static str)> {
        self.roster
            .iter()
            .flatten()
            .filter(|m| {
                m.active
                    && self
                        .list
                        .iter()
                        .any(|g| g.ped == m.ped && g.dead_at.is_none() && !g.medical)
            })
            .map(|m| (m.ped, CALLS[m.call]))
            .collect()
    }
    pub(super) fn carry_order(&mut self, who: Option<Guid>, draw: bool) -> Result<String, String> {
        let team = self.wheel_team();
        let mut changed = 0;
        for g in &mut self.list {
            if !team.iter().any(|(p, _)| *p == g.ped)
                || who.is_some_and(|p| p != g.ped)
                || !exists(g.ped)
            {
                continue;
            }
            g.carry = draw;
            g.next_draw = None;
            changed += 1;
        }
        if changed == 0 && (who.is_some() || self.count() == 0) {
            return Err("Guard unavailable".into());
        }
        if who.is_none() {
            self.ops.default_carry = draw;
        }
        Ok(if draw { "Armed" } else { "Hide Weapons" }.into())
    }
    pub(super) fn wheel_order(
        &mut self,
        who: Option<Guid>,
        mode: Mode,
        me: Guid,
    ) -> Result<String, String> {
        let index = match who {
            None => None,
            Some(p) => Some(
                self.roster
                    .iter()
                    .flatten()
                    .position(|m| m.ped == p && m.active)
                    .ok_or("Guard unavailable")?,
            ),
        };
        self.issue(index, mode, me)
    }
    pub(super) fn request_rescue(&mut self, me: Guid) -> Result<String, String> {
        if self.ops.aid.is_some() {
            return Err("Aid already in progress".into());
        }
        let at = coords(me);
        let p = self
            .list
            .iter()
            .filter(|g| g.medical && g.rising.is_none() && g.dead_at.is_none() && exists(g.ped))
            .map(|g| g.ped)
            .filter(|p| coords(*p).far(at) <= CASUALTY_RANGE)
            .min_by(|a, b| coords(*a).far(at).total_cmp(&coords(*b).far(at)))
            .ok_or("No downed guard within 15 m")?;
        self.ops.rescue = Some(p);
        Ok("Aid requested when safe".into())
    }
    pub(super) fn stop_medical(&mut self) {
        self.ops.rescue = None;
        cancel_aid(&mut self.ops);
        for g in self.list.iter_mut().filter(|g| exists(g.ped)) {
            if !g.medical {
                if natives::has(natives::DISABLE_PED_INJURED_ON_GROUND_BEHAVIOUR) {
                    let () = native!(natives::DISABLE_PED_INJURED_ON_GROUND_BEHAVIOUR, g.ped, false);
                }
                continue;
            }
            anchor_patient(g, false);
            if natives::has(natives::DISABLE_PED_INJURED_ON_GROUND_BEHAVIOUR) {
                let () = native!(natives::DISABLE_PED_INJURED_ON_GROUND_BEHAVIOUR, g.ped, false);
            }
            let () = native!(natives::SET_ENTITY_INVINCIBLE, g.ped, settings().godmode);
            let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
        }
    }
    pub(super) fn name_at(&self, i: usize) -> &'static str {
        self.roster
            .as_ref()
            .and_then(|v| v.get(i))
            .map_or("None", |m| CALLS[m.call])
    }
    pub(super) fn count(&self) -> usize {
        self.roster.as_ref().map_or(0, Vec::len)
    }
    pub(super) fn in_action(&self) -> bool {
        !self.foes.is_empty() || self.ops.aid.is_some() || !self.ops.hint.is_empty()
    }
    pub(super) fn issue(
        &mut self,
        index: Option<usize>,
        mode: Mode,
        me: Guid,
    ) -> Result<String, String> {
        let one = match index {
            None => None,
            Some(i) => Some(
                self.roster
                    .as_ref()
                    .and_then(|v| v.get(i))
                    .filter(|m| m.active)
                    .ok_or("Select an active guard")?
                    .ped,
            ),
        };
        if one.is_none() {
            self.ops.default_mode = mode
        }
        let mut n = 0;
        for (i, g) in self.list.iter_mut().enumerate() {
            if one.is_some_and(|p| p != g.ped) || g.dead_at.is_some() || g.medical || !exists(g.ped)
            {
                continue;
            }
            g.mode = mode;
            g.shelter = None;
            g.next_shelter = None;
            g.stay = mode.holds();
            g.pace = 0;
            g.tasked = None;
            g.delayed = None;
            g.cover = if mode == Mode::Cover {
                let (x, y) = mode.slot(i);
                safe_foot(offset(me, x, y))
            } else {
                None
            };
            if vehicle(g.ped).is_none()
                && !boarding(g.ped)
                && !self.ops.aid.is_some_and(|a| a.helper == g.ped)
            {
                g.target = None;
                g.chasing = false;
                g.regroup = None;
                g.retry_move = None;
                g.ordered = matches!(mode, Mode::Follow | Mode::Spread);
                if g.ordered {
                    g.next_shelter = Some(Instant::now() + Duration::from_secs(5));
                }
                let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
                if g.stay {
                    let () = native!(natives::REMOVE_PED_FROM_GROUP, g.ped);
                }
            }
            n += 1
        }
        if n == 0 && self.count() == 0 {
            Err("Hire a guard first".into())
        } else if n == 0 {
            Err("Wait for a mobile guard".into())
        } else {
            Ok(format!("Orders issued / {n} ready"))
        }
    }
    pub(super) fn medical(&mut self, me: Guid, now: Instant, can_use: bool) {
        let cfg = settings();
        self.ops.hint.clear();
        let Some(r) = self.roster.as_mut() else {
            return;
        };
        let elapsed = self.ops.last_second.map_or(0, |t| {
            now.saturating_duration_since(t).as_secs().min(1) as u32
        });
        if self.ops.last_second.is_none() || elapsed != 0 {
            self.ops.last_second = Some(now)
        }
        let mut save = false;
        for g in &mut self.list {
            if g.dead_at.is_some() || !exists(g.ped) {
                continue;
            }
            let Some(m) = r.iter_mut().find(|m| m.ped == g.ped && m.active) else {
                continue;
            };
            let raw: i32 = native!(natives::GET_ENTITY_HEALTH, g.ped);
            if raw <= 0 || killed(g.ped) {
                anchor_patient(g, false);
                continue;
            }
            if raw > FLOOR && m.bleed == 0 && !g.medical {
                check_movement(g, now, m.call);
            }
            if let Some(state) = g.rising {
                if raw > FLOOR && m.bleed == 0 {
                    stand_after_aid(g, state, now);
                    continue;
                }
                g.rising = None;
                g.medical = false;
            }
            if !g.medical && (m.bleed > 0 || raw <= FLOOR) {
                tracing::info!(guard=CALLS[m.call],patient=?g.ped,raw,floor=FLOOR,bleed=m.bleed,
                    saved_hp=m.health,revives=m.revives,"VSS casualty threshold");
                if m.revives < cfg.limit {
                    if m.bleed == 0 {
                        m.bleed = cfg.bleed
                    }
                    casualty(g, m);
                    save = true
                } else {
                    let () = native!(
                        natives::SET_ENTITY_HEALTH,
                        g.ped,
                        0i32,
                        Guid::default(),
                        false,
                        0i32
                    );
                    continue;
                }
            }
            if g.medical {
                anchor_patient(g, true);
            }
            if g.medical && elapsed > 0 {
                m.bleed = m.bleed.saturating_sub(elapsed);
                self.vitals_dirty = true;
                if m.bleed == 0 {
                    anchor_patient(g, false);
                    let () = native!(natives::SET_ENTITY_INVINCIBLE, g.ped, false);
                    let () = native!(
                        natives::SET_ENTITY_HEALTH,
                        g.ped,
                        0i32,
                        Guid::default(),
                        false,
                        0i32
                    );
                    g.medical = false;
                    super::say(format!("{} bled out", CALLS[m.call]));
                }
            }
        }
        if save {
            self.vitals_dirty = !save_roster(r)
        }
        let patients: Vec<_> = self
            .list
            .iter()
            .filter(|g| {
                g.medical
                    && g.rising.is_none()
                    && g.dead_at.is_none()
                    && exists(g.ped)
                    && !killed(g.ped)
            })
            .map(|g| g.ped)
            .collect();
        self.ops.rescue = self.ops.rescue.filter(|p| patients.contains(p));
        let here = coords(me);
        // Keep the original patient selected through small animation offsets.
        let treating = self.ops.aid.filter(|a| a.helper == me && a.start.is_some())
            .map(|a| a.patient).filter(|p| patients.contains(p)
                && vehicle(*p).is_none() && in_aid_range(coords(*p), here, true, true));
        let near = treating.or_else(|| patients
            .iter()
            .copied()
            .filter(|p| within_reach(coords(*p), here, true) && vehicle(*p).is_none())
            .min_by(|a, b| {
                coords(*a)
                    .far(coords(me))
                    .total_cmp(&coords(*b).far(coords(me)))
            }));
        let nearby = can_use && vehicle(me).is_none() && near.is_some() && !down(me);
        let pressed = super::key_down(0x45) || crate::menu_input::revive_held();
        if pressed && nearby {
            self.ops.last_held = Some(now);
        }
        let held = nearby && (pressed || (treating.is_some() && self.ops.last_held
            .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(160))));
        if nearby {
            self.ops.hint = "Hold Y / E to revive".into();
            for k in ["INPUT_ENTER", "INPUT_CONTEXT", "INPUT_CONTEXT_Y"] {
                let () = native!(natives::DISABLE_CONTROL_ACTION, 0i32, joaat(k), true);
            }
        }
        let safe = self.foes.is_empty()
            && self
                .ops
                .last_impact
                .is_none_or(|t| now.saturating_duration_since(t) > Duration::from_secs(3));
        if let Some(a) = self.ops.aid {
            let manual = a.helper == me;
            let cancel = !patients.contains(&a.patient)
                || !exists(a.helper)
                || down(a.helper)
                || vehicle(a.helper).is_some()
                || vehicle(a.patient).is_some()
                || boarding(a.helper)
                || if manual {
                    !held
                        || near != Some(a.patient)
                        || self.ops.last_impact.is_some_and(|t| t >= a.sent)
                } else {
                    !safe
                        || !can_respond(here, coords(a.patient), coords(a.helper))
                        || held
                        || (!self.ops.prefs.medic && self.ops.rescue != Some(a.patient))
                        || !self
                            .list
                            .iter()
                            .any(|g| g.ped == a.helper && !g.medical && g.dead_at.is_none())
                        || now.saturating_duration_since(a.sent)
                            > Duration::from_secs(20 + cfg.ally as u64)
                };
            if cancel {
                tracing::info!(patient=?a.patient,helper=?a.helper,manual,safe,held,pressed,nearby,same_patient=near==Some(a.patient),started=a.start.is_some(),"VSS aid interrupted");
                cancel_aid(&mut self.ops);
            }
        }
        if self.ops.aid.is_none() {
            if let Some(p) = near.filter(|_| held) {
                self.ops.aid = Some(Aid {
                    patient: p,
                    helper: me,
                    start: None,
                    sent: now,
                })
            } else if safe
                && (self.ops.prefs.medic || self.ops.rescue.is_some())
                && !patients.is_empty()
            {
                let mut best = None;
                for &p in &patients {
                    if self.ops.rescue.is_some_and(|asked| asked != p) || vehicle(p).is_some() {
                        continue;
                    }
                    let pos = coords(p);
                    if pos.far(here) > CASUALTY_RANGE {
                        continue;
                    }
                    for g in &self.list {
                        if g.stay
                            || g.medical
                            || g.dead_at.is_some()
                            || !exists(g.ped)
                            || down(g.ped)
                            || vehicle(g.ped).is_some()
                            || boarding(g.ped)
                            || g.target.is_some()
                        {
                            continue;
                        }
                        let from = coords(g.ped);
                        let range = from.far(pos);
                        if can_respond(here, pos, from) && best.is_none_or(|(_, _, d)| range < d) {
                            best = Some((p, g, range));
                        }
                    }
                }
                if let Some((p, g, range)) = best {
                    tracing::info!(patient=?p,helper=?g.ped,range,"VSS aid approach");
                    let () = native!(natives::REMOVE_PED_FROM_GROUP, g.ped);
                    let () = native!(
                        natives::TASK_FOLLOW_TO_OFFSET_OF_ENTITY,
                        g.ped,
                        p,
                        Vec3::new(0.72, 0., 0.),
                        2.0f32,
                        -1i32,
                        0.25f32,
                        true,
                        false,
                        false,
                        false,
                        false
                    );
                    self.ops.aid = Some(Aid {
                        patient: p,
                        helper: g.ped,
                        start: None,
                        sent: now,
                    });
                }
            }
        }
        if let Some(a) = self.ops.aid.as_mut() {
            let helper_name = if a.helper == me {
                "Player"
            } else {
                r.iter()
                    .find(|m| m.ped == a.helper)
                    .map_or("Unknown", |m| CALLS[m.call])
            };
            let Some(m) = r.iter_mut().find(|m| m.ped == a.patient && m.bleed > 0) else {
                cancel_aid(&mut self.ops);
                return;
            };
            let seconds = if a.helper == me { cfg.manual } else { cfg.ally };
            let patient = coords(a.patient);
            let helper = coords(a.helper);
            let distance = patient.far(helper);
            if !in_aid_range(patient, helper, a.helper == me, a.start.is_some()) {
                if a.start.is_some() {
                    tracing::info!(
                        guard = CALLS[m.call],
                        helper_name,
                        distance,
                        "VSS aid canceled out of reach"
                    );
                    cancel_aid(&mut self.ops)
                }
                return;
            }
            if a.start.is_none() {
                tracing::info!(
                    guard = CALLS[m.call],
                    helper_name,
                    distance,
                    seconds,
                    "VSS aid started"
                );
                pose(a.helper, 0x0E726ECF, (seconds * 1000) as i32);
                a.start = Some(now)
            }
            let pct = (now.saturating_duration_since(a.start.unwrap()).as_millis()
                / (seconds as u128 * 10))
                .min(100);
            self.ops.hint = format!("Reviving {}   {}%", CALLS[m.call], pct);
            if pct >= 100 {
                m.revive(cfg.revive_percent);
                tracing::info!(guard=CALLS[m.call],helper_name,distance,health=m.health,revives=m.revives,patient=?m.ped,"VSS aid completed");
                let p = m.ped;
                if let Some(g) = self.list.iter_mut().find(|g| g.ped == p) {
                    anchor_patient(g, false);
                }
                let () = native!(natives::SET_PED_KEEP_TASK, p, false);
                // Give the scenario its exit animation. A forced reset is
                // reserved for a failed transition in stand_after_aid.
                restore_stats(p, *m);
                exit_injury(p, false);
                let () = native!(natives::CLEAR_PED_TASKS, p, false, false);
                let applied: i32 = native!(natives::GET_ENTITY_HEALTH, p);
                tracing::info!(guard=CALLS[m.call],patient=?p,applied,expected=m.pool(),"VSS revive health");
                let () = native!(natives::SET_ENTITY_INVINCIBLE, p, cfg.godmode);
                if let Some(g) = self.list.iter_mut().find(|g| g.ped == p) {
                    g.rising = Some(Rising::Exiting(now));
                    g.pace = 0;
                    g.tasked = None;
                }
                cancel_aid(&mut self.ops);
                self.vitals_dirty = !save_roster(r);
                super::say("Guard revived")
            }
        }
    }
}

#[test]
fn patient_can_finish_getting_up_before_resuming() {
    let t = Instant::now();
    let step = Rising::Exiting(t);
    let ms = Duration::from_millis;
    assert_eq!(step.step(t + ms(100), Some(false), false), RiseStep::Wait);
    assert_eq!(step.step(t + ms(400), Some(false), false), RiseStep::Wait);
    assert_eq!(step.step(t + ms(1700), Some(true), false), RiseStep::Wait);
    assert_eq!(Rising::Standing(t).step(t + ms(700), Some(false), false), RiseStep::Wait);
    assert_eq!(step.step(t + ms(1500), Some(false), true), RiseStep::Wait);
    assert_eq!(step.step(t + ms(1800), Some(false), false), RiseStep::Stand);
    assert_eq!(
        Rising::Standing(t).step(t + ms(1500), Some(false), false),
        RiseStep::Resume
    );
}
#[test]
fn prone_or_unknown_pose_has_bounded_exit() {
    let t = Instant::now();
    let step = Rising::Exiting(t);
    for state in [Some(true), None] {
        assert_eq!(
            step.step(t + Duration::from_secs(3), state, false),
            RiseStep::Force
        );
    }
    assert_eq!(
        step.step(t + Duration::from_secs(4), Some(true), true),
        RiseStep::Force
    );
}

#[test]
fn stand_timer_cannot_override_a_grounded_guard() {
    let t = Instant::now();
    let later = t + Duration::from_secs(4);
    for state in [Rising::Standing(t), Rising::Reset(t)] {
        assert_eq!(state.step(later, Some(true), false), RiseStep::Force);
        assert_eq!(state.step(later, Some(false), true), RiseStep::Force);
        assert_eq!(state.step(later, Some(false), false), RiseStep::Resume);
    }
    assert_eq!(Rising::Standing(t).step(later, None, false), RiseStep::Force);
}
#[test]
fn aid_tolerance_only_applies_to_active_player_treatment() {
    let p = Vec3::default();
    let shifted = Vec3::new(1.7, 0., 0.);
    assert!(in_aid_range(p, shifted, true, true));
    assert!(!in_aid_range(p, shifted, true, false));
    assert!(!in_aid_range(p, shifted, false, true));
    assert!(!in_aid_range(p, Vec3::new(2., 0., 0.), true, true));
}
#[test]
fn medic_stays_local_and_close() {
    let p = Vec3::default();
    let at = |x| Vec3::new(x, 0., 0.);
    assert!(can_respond(at(15.), p, at(10.)));
    assert!(!can_respond(at(16.), p, at(1.)));
    assert!(!can_respond(p, p, at(39.)));
    assert!(within_reach(p, at(1.2), false));
    assert!(!within_reach(p, at(1.3), false));
    assert!(within_reach(p, at(1.3), true));
    assert!(!within_reach(p, at(1.6), true));
    assert!(!within_reach(p, Vec3::new(0., 0., 1.1), false));
    assert!(!within_reach(p, at(f32::NAN), true));
}
