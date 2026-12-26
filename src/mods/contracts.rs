use crate::service::{minutes, settings};

fn calendar() -> Option<i64> {
    minutes(
        native!(natives::CLOCK_YEAR),
        native!(natives::CLOCK_MONTH),
        native!(natives::CLOCK_DAY),
        native!(natives::CLOCK_HOUR),
        native!(natives::CLOCK_MINUTE),
    )
}

fn killed(p: Guid) -> bool {
    let dead: bool = native!(natives::IS_ENTITY_DEAD, p);
    let hp: i32 = native!(natives::GET_ENTITY_HEALTH, p);
    dead || hp <= 0
}
use crate::menu::TIERS;

// A guard has one damage pool, plus a hidden floor to intercept a lethal hit.
// Body zone capacities vary by model, so no armor depends on wardrobe.
const FLOOR: i32 = 120;
fn set_pool(p: Guid, hp: i32, tier: usize) {
    let spec = TIERS[tier];
    let () = native!(
        natives::SET_ENTITY_MAX_HEALTH,
        p,
        spec.hp + spec.armor + FLOOR
    );
    let () = native!(
        natives::SET_ENTITY_HEALTH,
        p,
        hp,
        Guid::default(),
        false,
        0i32
    );
}
fn restore_stats(p: Guid, m: Member) {
    if natives::has(natives::SET_ZONE_ARMOR) {
        for zone in 0..6i32 {
            let () = native!(natives::SET_ZONE_ARMOR, p, 0.0f32, zone, false);
        }
    }
    set_pool(p, m.pool(), m.tier);
}
impl Member {
    fn pool(&self) -> i32 {
        if self.bleed > 0 {
            // VSS owns the downed pose and bleed timer. Avoid triggering a
            // second, native injury by leaving the live ped at critical HP.
            FLOOR + TIERS[self.tier].hp + TIERS[self.tier].armor
        } else {
            self.health + self.armor + FLOOR
        }
    }
    fn split(&self, raw: i32) -> (i32, i32) {
        if self.bleed > 0 {
            return (0, 0);
        }
        let remaining = (raw - FLOOR).max(0);
        let armor = (remaining - self.health).clamp(0, self.armor);
        ((remaining - armor).min(TIERS[self.tier].hp), armor)
    }
    fn revive(&mut self, pct: u32) {
        self.bleed = 0;
        self.revives += 1;
        self.health = TIERS[self.tier].hp * pct as i32 / 100;
        self.armor = 0;
    }
}
fn remove_dead(roster: &mut Vec<Member>, ped: Guid) {
    roster.retain(|m| !(m.active && m.pid == std::process::id() && m.ped == ped));
}
impl Member {
    fn expires(&self, t: i64) -> bool {
        t >= self.until
    }
    fn medical_leave(&mut self, t: i64) -> bool {
        if self.active || self.expires(t) || self.health <= 0 || self.health >= TIERS[self.tier].hp
        {
            return false;
        }
        match self.recovered_at {
            None => {
                self.recovered_at = Some(t + 1440);
                true
            }
            Some(due) if t >= due => {
                self.health = TIERS[self.tier].hp;
                self.recovered_at = None;
                true
            }
            _ => false,
        }
    }
    fn stand_down(&mut self, hp: i32, t: i64) {
        self.recovered_at = (hp < TIERS[self.tier].hp).then_some(t + 1440);
        self.active = false;
        self.health = hp.clamp(1, TIERS[self.tier].hp);
        self.ped = Guid::default();
        self.pid = 0;
    }
    fn recall(&mut self, t: i64) -> bool {
        if self.active || self.expires(t) {
            return false;
        }
        self.medical_leave(t);
        self.recovered_at = None;
        self.active = true;
        true
    }
}
impl Guards {
    fn remove_follower(&mut self, p: Guid) {
        if !self.list.iter().any(|g| g.ped == p && g.post.is_none()) {
            return;
        }
        if let Some(g) = self.list.iter_mut().find(|g| g.ped == p && g.anchored && exists(p)) {
            anchor_patient(g, false);
        }
        self.list.retain(|g| g.ped != p);
        set_own(p, None);
        if exists(p) && player() != Some(p) {
            let () = native!(natives::REMOVE_PED_FROM_GROUP, p);
            let mut handle = p;
            let () = native!(natives::DELETE_PED, &raw mut handle);
        }
    }
    pub(super) fn hire(&mut self, me: Guid, tier: usize) -> Result<String, String> {
        if self.pending.is_some() || !self.arrivals.is_empty() {
            return Err("Dispatch in progress".into());
        }
        let t = calendar().ok_or("Game clock unavailable")?;
        let roster = self.roster.get_or_insert_with(load_roster);
        if !save_roster(roster) {
            return Err("Cannot save contracts".into());
        }
        let spec = TIERS.get(tier).ok_or("Unknown tier")?;
        let plan = self.plan();
        let price = settings()
            .quote(tier, plan.len())
            .ok_or("Check team size or price")?;
        self.bridge.check_price(price)?;
        let mut used: Vec<_> = self.roster.iter().flatten().map(|m| m.call).collect();
        let mut batch: Vec<_> = plan
            .iter()
            .map(|i| Member {
                call: {
                    let c = pick_call(&used);
                    used.push(c);
                    c
                },
                model: crate::menu::GUARDS[*i].1,
                ped: Guid::default(),
                tier,
                own: Some(spec.weapon),
                active: true,
                recovered_at: None,
                revives: 0,
                bleed: 0,
                health: spec.hp,
                armor: spec.armor,
                until: t + settings().days * 1440,
                pid: std::process::id(),
            })
            .collect();
        tracing::info!(
            guards = batch.len(),
            tier = spec.name,
            price,
            "VSS hire requested"
        );
        self.stage(me, &mut batch)?;
        if price == 0 {
            return Ok(self.activate(batch));
        }
        self.pending = Some((
            batch,
            crate::service::Checkout::staged(&self.bridge, price, Instant::now()),
        ));
        Ok(format!("Checking BuckMe  ${price}"))
    }
    fn activate(&mut self, batch: Vec<Member>) -> String {
        let roster = self.roster.get_or_insert_with(load_roster);
        self.selected = roster.len();
        roster.extend(batch);
        self.shuffle = Default::default();
        self.quantity = 0;
        let saved = save_roster(roster);
        let note = self.start_dispatch();
        if !saved {
            return "Hired, but contract save failed".into();
        }
        note
    }
    pub(super) fn protected(&self, p: Guid) -> bool {
        self.is_guard(p) || self.in_transit(p)
    }
    pub(super) fn change_duty(&mut self, all: Option<bool>) -> Result<String, String> {
        if self.pending.is_some() {
            return Err("Wait for payment".into());
        }
        let t = calendar().ok_or("Game clock unavailable")?;
        let mut roster = self.roster.get_or_insert_with(load_roster).clone();
        let mut changed = 0;
        let mut lost = Vec::new();
        let mut recall = Vec::new();
        for (i, m) in roster.iter_mut().enumerate() {
            if all.is_none() && i != self.selected {
                continue;
            }
            if m.expires(t) {
                continue;
            }
            if all.unwrap_or(!m.active) {
                if m.recall(t) {
                    recall.push(i);
                    changed += 1
                }
            } else if m.active {
                let live = m.pid == std::process::id()
                    && exists(m.ped)
                    && (self.in_transit(m.ped)
                        || self.list.iter().any(|g| g.ped == m.ped && g.post.is_none()));
                if live && killed(m.ped) {
                    lost.push(m.ped);
                    continue;
                }
                if m.bleed > 0 {
                    continue;
                }
                let mut hp = m.health;
                if live {
                    (hp, m.armor) = m.split(native!(natives::GET_ENTITY_HEALTH, m.ped));
                    if hp == 0 {
                        continue;
                    }
                    self.remove_follower(m.ped)
                }
                m.stand_down(hp, t);
                changed += 1;
            }
        }
        if !recall.is_empty() {
            let mut batch: Vec<_> = recall.iter().map(|i| roster[*i]).collect();
            self.stage(player().ok_or("Player unavailable")?, &mut batch)?;
            for (i, m) in recall.into_iter().zip(batch) {
                roster[i] = m;
            }
            self.start_dispatch();
        }
        for p in &lost {
            remove_dead(&mut roster, *p);
        }
        if changed == 0 && lost.is_empty() {
            return Err("No eligible contracts".into());
        }
        let saved = save_roster(&roster);
        self.roster = Some(roster);
        self.next_roster = None;
        self.first_tick = Instant::now().checked_sub(Duration::from_secs(11));
        if !saved {
            return Err("Contract save failed".into());
        }
        if !lost.is_empty() {
            return Ok("Fallen guards removed".into());
        }
        Ok(format!("Duty updated for {changed}  /  No charge"))
    }
    pub(super) fn select(&mut self, forward: bool) {
        let n = self.roster.as_ref().map_or(0, Vec::len);
        if n > 0 {
            self.selected = (self.selected + if forward { 1 } else { n - 1 }) % n;
        }
    }
    pub(super) fn contracts(&mut self, me: Guid, now: Instant) -> bool {
        let launch = self.bridge.poll(now);
        if launch {
            tracing::info!("VSS phone opened");
        }
        if let Some((_, checkout)) = &mut self.pending
            && let Some(result) = checkout.advance(&self.bridge, now)
        {
            let (m, _) = self.pending.take().unwrap();
            tracing::info!(guards = m.len(), ?result, "VSS checkout finished");
            match result {
                Ok(()) => {
                    super::say(self.activate(m));
                }
                Err(e) => {
                    self.cancel_dispatch();
                    super::say(e);
                }
            }
        }
        if self.next_clock.is_none_or(|at| now >= at) {
            self.next_clock = Some(now + Duration::from_millis(500));
            self.clock = calendar();
            let roster = self.roster.get_or_insert_with(load_roster);
            if let Some(t) = self.clock {
                let mut remove = Vec::new();
                let before = roster.len();
                roster.retain(|m| {
                    if m.expires(t) {
                        if m.active && m.pid == std::process::id() {
                            remove.push(m.ped)
                        }
                        false
                    } else {
                        true
                    }
                });
                let mut changed = false;
                for m in roster.iter_mut() {
                    changed |= m.medical_leave(t)
                }
                if changed || roster.len() != before {
                    save_roster(roster);
                }
                if roster.len() != before {
                    for p in remove {
                        self.remove_follower(p)
                    }
                    super::say("Security contract expired");
                }
            }
        }
        self.arrivals_tick(me, now);
        launch
    }
    pub(super) fn display(&mut self, now: Instant, open: bool, phone: bool) {
        if !open && self.next_hud.is_some_and(|at| now < at) {
            return;
        }
        self.next_hud = Some(now + Duration::from_millis(150));
        let roster = self.roster.get_or_insert_with(load_roster);
        self.selected = self.selected.min(roster.len().saturating_sub(1));
        let mut hud = super::Display::default();
        if open {
            hud.phone = phone;
            hud.status = self.bridge.status();
            hud.count = roster.len();
            self.quantity = self
                .quantity
                .min(MOST_GUARDS.saturating_sub(roster.len() + 1));
            let ids = lineup(
                &self.shuffle,
                self.quantity + 1,
                &roster.iter().map(|m| m.model).collect::<Vec<_>>(),
            );
            hud.quantity = ids.len();
            hud.en_route = self.arrivals.len();
            if let Some(m) = roster.get(self.selected) {
                hud.name = format!("{} / {}", CALLS[m.call], TIERS[m.tier].name);
                hud.command = if let Some(g) = self
                    .list
                    .iter()
                    .find(|g| m.active && m.ped == g.ped && g.dead_at.is_none())
                {
                    format!(
                        "{} / {}",
                        CALLS[m.call],
                        if g.stay { "Follow" } else { "Hold" }
                    )
                } else if m.active {
                    "En route".into()
                } else {
                    if let (Some(due), Some(t)) = (m.recovered_at, self.clock) {
                        let left = due.saturating_sub(t).max(0);
                        format!("Medical {:02}h {:02}m", left / 60, left % 60)
                    } else {
                        "Off duty / Fit".into()
                    }
                };
                hud.action = if m.active { "Dismiss" } else { "Recall free" };
                hud.remaining = self.clock.map_or_else(
                    || "Clock unavailable".into(),
                    |t| {
                        let a = (m.until - t).max(0);
                        format!("{}d {:02}h {:02}m", a / 1440, a / 60 % 24, a % 60)
                    },
                );
            }
        }
        hud.paused = natives::has(natives::_GET_PAUSE_STATE_FLAGS)
            && native!(natives::_GET_PAUSE_STATE_FLAGS);
        hud.opacity = self.ops.prefs.opacity;
        hud.aid = self.ops.hint.clone();
        hud.flash = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_millis()
            < 500;
        if hud.opacity > 0 {
            for (i, m) in roster.iter().enumerate() {
                if m.active
                    && m.pid == std::process::id()
                    && (self.arrivals.iter().any(|a| a.team.contains(&m.ped))
                        || self
                            .list
                            .iter()
                            .any(|g| g.ped == m.ped && g.dead_at.is_none() && g.post.is_none()))
                    && exists(m.ped)
                {
                    let hp: i32 = native!(natives::GET_ENTITY_HEALTH, m.ped);
                    if hp > 0 {
                        let (hp, armor) = m.split(hp);
                        hud.health.push((
                            i,
                            CALLS[m.call],
                            hp as f32 / TIERS[m.tier].hp as f32,
                            armor as f32 / TIERS[m.tier].armor.max(1) as f32,
                            m.bleed,
                            self.arrivals.iter().any(|a| a.team.contains(&m.ped)),
                            self.ops
                                .aid
                                .is_some_and(|a| a.patient == m.ped && a.start.is_some()),
                        ))
                    }
                }
            }
        }
        *super::DISPLAY.lock().unwrap_or_else(|e| e.into_inner()) = Some(hud);
    }
}

#[cfg(test)]
mod contract_tests {
    use super::*;
    fn hired() -> Member {
        Member {
            revives: 0,
            bleed: 0,
            call: 3,
            pid: std::process::id(),
            ped: Guid { low: 123, high: 4 },
            model: crate::menu::GUARDS[0].1,
            tier: 2,
            armor: 156,
            own: Some(TIERS[2].weapon),
            active: true,
            recovered_at: None,
            until: 10080,
            health: 400,
        }
    }
    #[test]
    fn armor_absorbs_damage_on_all_eight_models() {
        for (_, model) in crate::menu::GUARDS.iter().take(8) {
            let mut m = hired();
            m.model = *model;
            m.health = TIERS[2].hp;
            m.armor = TIERS[2].armor;
            assert_eq!(m.split(m.pool() - 10), (m.health, m.armor - 10));
            assert_eq!(m.split(m.pool() - m.armor - 20), (m.health - 20, 0));
            assert_eq!(m.split(FLOOR), (0, 0));
        }
    }
    #[test]
    fn down_and_revived_states_survive_reload() {
        let mut m = hired();
        m.health = 1;
        m.armor = 0;
        m.bleed = 41;
        let mut m = decode(&encode(&[m]))[0];
        assert_eq!(m.bleed, 41);
        assert_eq!(m.pool(), FLOOR + TIERS[2].hp + TIERS[2].armor);
        assert_eq!(m.split(m.pool()), (0, 0));
        m.revive(30);
        assert_eq!(m.pool(), FLOOR + TIERS[2].hp * 30 / 100);
        let m = decode(&encode(&[m]))[0];
        assert_eq!(
            (m.bleed, m.revives, m.health, m.armor),
            (0, 1, TIERS[2].hp * 30 / 100, 0)
        );
    }
    #[test]
    fn repeat_recalls_keep_the_same_end_time() {
        let mut m = hired();
        for t in [1, 2, 3000, 10079] {
            m.stand_down(180, t);
            assert!(m.recall(t));
            assert!(!m.recall(t));
            assert_eq!(m.until, 10080);
        }
        m.stand_down(65, 10079);
        assert!(!m.recall(10080));
    }
    #[test]
    fn medical_leave_takes_a_full_game_day_and_preserves_armor() {
        let mut m = hired();
        m.stand_down(83, 200);
        let mut early = decode(&encode(&[m]))[0];
        assert!(early.recall(1639));
        assert_eq!(early.health, 83);
        assert!(early.recovered_at.is_none());
        early.stand_down(83, 1640);
        assert_eq!(early.recovered_at, Some(3080));
        let mut full = decode(&encode(&[m]))[0];
        assert!(full.recall(1640));
        assert_eq!(
            (full.health, full.armor, full.until),
            (TIERS[2].hp, 156, 10080)
        );
        assert!(m.medical_leave(1700));
        assert!(!m.active);
        assert_eq!(m.health, TIERS[2].hp);
    }
    #[test]
    fn contract_expiry_beats_medical_leave() {
        let mut m = hired();
        m.stand_down(68, 8640);
        assert!(!m.recall(10080));
        assert!(!m.medical_leave(10080));
        assert_eq!(m.health, 68);
    }
    #[test]
    fn dismissed_survives_restart() {
        let mut m = hired();
        m.stand_down(73, 88);
        let row = decode(&encode(&[m]))[0];
        assert_eq!(row.call, 3);
        assert_eq!(
            (
                row.health, row.active, row.until, row.own, row.tier, row.armor
            ),
            (73, false, 10080, Some(TIERS[2].weapon), 2, 156)
        );
    }
    #[test]
    fn old_contracts_keep_time_and_call_but_lose_civilian_models() {
        let old = "0x60ef4825ce79bdfe 0 0 0 0 - 123456 0 193 4\n0xf63449a8e51db6a3 2 0 0 0 - 123457 1 240 5";
        let r = decode(old);
        assert_eq!(r.len(), 2);
        assert!(
            r.iter()
                .all(|m| crate::menu::GUARDS.iter().any(|g| g.1 == m.model) && m.tier == 0)
        );
        assert_ne!(r[0].model, r[1].model);
        assert_eq!(
            (r[0].call, r[0].until, r[0].health, r[1].active),
            (4, 123456, 193, true)
        );
    }
    #[test]
    fn venue_migration_preserves_other_guards() {
        let old = "0x3282AC605A54387E 0 0 0 0 - 123456 0 193 4\n0x338C29CB996D7D58 0 0 0 0 - 123457 1 193 5";
        let team = decode(old);
        assert_eq!(team[0].model, crate::menu::GUARDS[4].1);
        assert_eq!(team[1].model, crate::menu::GUARDS[0].1);
    }
    #[test]
    fn retired_models_keep_their_contracts_and_leave_security_slots_alone() {
        let old = [0x37E46824DE0001A9u64, 0x05FE32FB3876D61D, 0x40C17C1590B37EBE, 0xE29F89F31D9CFBDA];
        let mut roster = vec![hired(); 8];
        for (i, m) in roster.iter_mut().enumerate() {
            m.model = if i < 4 { old[i] } else { crate::menu::GUARDS[i-4].1 };
            m.call = i;
            m.pid = 99;
        }
        let team = decode(&encode(&roster));
        assert_eq!(team.len(), 8);
        for (i, m) in team.iter().enumerate() {
            assert_eq!(m.model, crate::menu::GUARDS[(i+4)%8].1);
            assert!(!old.contains(&m.model));
            assert_eq!(m.pid, if i < 4 { 0 } else { 99 });
            assert_eq!((m.call,m.tier,m.until,m.health,m.armor),
                (i,roster[i].tier,roster[i].until,roster[i].health,roster[i].armor));
        }
        assert_eq!(encode(&decode(&encode(&team))), encode(&team));
    }
    #[test]
    fn full_legacy_team_has_eight_unique_security_models() {
        let keys = [
            "338c29cb996d7d58",
            "0cf7d6e42b585a9f",
            "1db6838691f188b1",
            "93dc85e366c863a5",
            "f63449a8e51db6a3",
            "9840711075ae2dd8",
            "47552309e06e00eb",
            "60ef4825ce79bdfe",
        ];
        let old = keys
            .iter()
            .enumerate()
            .map(|(i, key)| format!("0x{key} 0 0 0 0 - 123456 {} 400 {i}\n", usize::from(i > 3)))
            .collect::<String>();
        let team = decode(&old);
        assert_eq!(team.len(), 8);
        assert_eq!(team.iter().filter(|g| g.active).count(), 4);
        assert_eq!(
            team.iter()
                .map(|m| m.model)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            8
        );
        for (i, m) in team.iter().enumerate() {
            assert_eq!(m.call, i);
            assert!(crate::menu::GUARDS.iter().any(|g| g.1 == m.model));
        }
        let once = encode(&team);
        assert_eq!(encode(&decode(&once)), once);
    }
    #[test]
    fn death_removes_only_the_matching_contract() {
        let m = hired();
        let mut other = hired();
        other.ped.low = 321;
        let mut v = vec![m, other];
        remove_dead(&mut v, m.ped);
        assert_eq!(decode(&encode(&v))[0].ped.low, 321);
        assert_eq!(v.len(), 1);
    }
}
