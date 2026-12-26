// Only living on-duty guards who have reached the player get a recovery clock.
#[derive(Default)]
struct RecoveryClock {
    previous: Option<(u32, i32, i32)>,
    quiet: u32,
    credit: u32,
}
impl RecoveryClock {
    fn step(
        &mut self,
        now: u32,
        hp: i32,
        armor: i32,
        combat: bool,
        maximum: i32,
        r: crate::service::Recovery,
    ) -> i32 {
        let previous = self.previous.replace((now, hp, armor));
        let Some((last, old_hp, old_armor)) = previous else {
            return hp;
        };
        let elapsed = now.wrapping_sub(last);
        let cap = maximum * r.cap_percent / 100;
        // Never bank idle healing or award a burst after a pause or loading screen.
        if hp <= DOWN_HEALTH
            || hp >= cap
            || combat
            || hp < old_hp
            || armor < old_armor
            || elapsed > 2000
            || r.rate == 0
        {
            self.quiet = 0;
            self.credit = 0;
            return hp;
        }
        let before = self.quiet;
        self.quiet = self.quiet.saturating_add(elapsed);
        let eligible = self.quiet.saturating_sub(r.delay_ms) - before.saturating_sub(r.delay_ms);
        self.credit += eligible;
        if self.credit < 1000 {
            return hp;
        }
        self.credit %= 1000;
        let next = (hp + r.rate).min(cap);
        self.previous = Some((now, next, armor));
        next
    }
}
impl Guards {
    fn recover(&mut self, now: Instant) {
        let Some(roster) = self.roster.as_mut() else {
            return;
        };
        let ms: u32 = if natives::has(natives::GET_GAME_TIMER) {
            native!(natives::GET_GAME_TIMER)
        } else {
            static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
            now.saturating_duration_since(*START.get_or_init(|| now))
                .as_millis() as u32
        };
        for g in self.list.iter_mut().filter(|g| g.dead_at.is_none()) {
            let Some(m) = roster
                .iter_mut()
                .find(|m| m.active && m.pid == std::process::id() && m.ped == g.ped)
            else {
                continue;
            };
            let hp: i32 = native!(natives::GET_ENTITY_HEALTH, g.ped);
            if hp <= 0 {
                continue;
            }
            if m.bleed > 0 || g.medical {
                continue;
            }
            let (hp, armor) = m.split(hp);
            if hp <= 0 {
                continue;
            }
            let engaged = g.target.is_some()
                || !self.foes.is_empty()
                || native!(natives::IS_PED_SHOOTING, g.ped);
            let next = g
                .recovery
                .step(ms, hp, armor, engaged, TIERS[m.tier].hp, settings().regen);
            if next > hp {
                let () = native!(
                    natives::SET_ENTITY_HEALTH,
                    g.ped,
                    next + armor + FLOOR,
                    Guid::default(),
                    false,
                    0i32
                );
            }
            if m.health != next || m.armor != armor {
                m.health = next;
                m.armor = armor;
                self.vitals_dirty = true;
            }
        }
        if self.vitals_dirty && self.save_vitals.is_none_or(|t| now >= t) {
            self.vitals_dirty = !save_roster(roster);
            self.save_vitals = Some(now + Duration::from_secs(10));
        }
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    const RULE: crate::service::Recovery = crate::service::Recovery {
        rate: 1,
        delay_ms: 15000,
        cap_percent: 75,
    };
    #[test]
    fn delay_rate_cap_and_no_revive() {
        for tier in TIERS {
            let mut clock = RecoveryClock::default();
            let cap = tier.hp * 3 / 4;
            let mut hp = cap - 2;
            for s in 0..=20 {
                hp = clock.step(s * 1000, hp, 10, false, tier.hp, RULE);
                assert_eq!(
                    hp,
                    match s {
                        0..=15 => cap - 2,
                        16 => cap - 1,
                        _ => cap,
                    }
                );
            }
            for s in 21..44 {
                assert_eq!(clock.step(s * 1000, 0, 0, false, tier.hp, RULE), 0)
            }
            assert_eq!(clock.step(45000, tier.hp, 0, false, tier.hp, RULE), tier.hp);
        }
    }
    #[test]
    fn combat_hp_damage_and_armor_damage_restart_delay() {
        let mut clock = RecoveryClock::default();
        for t in 0..=59 {
            let hp = if t < 15 { 150 } else { 149 };
            let armor = if t < 30 { 30 } else { 28 };
            assert_eq!(clock.step(t * 1000, hp, armor, t == 45, 400, RULE), hp);
        }
        assert_eq!(clock.step(120000, 149, 28, false, 400, RULE), 149);
        assert_eq!(clock.step(120000, 149, 28, false, 400, RULE), 149);
    }
    #[test]
    fn game_time_wrap_and_subsecond_ticks() {
        let mut clock = RecoveryClock::default();
        let mut hp = 80;
        for i in 0..=100u32 {
            hp = clock.step(
                (u32::MAX - 900).wrapping_add(i * 300),
                hp,
                0,
                false,
                400,
                RULE,
            );
        }
        assert_eq!(hp, 95);
    }
}
