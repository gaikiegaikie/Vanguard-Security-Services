use people::Mode;
#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Screen {
    #[default]
    Home,
    Hire,
    Duty,
    Squad,
    Escort,
    Gear,
    Medical,
    Hud,
    Recovery,
    Vehicle,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Open(Screen),
    Hire,
    Size,
    Tier,
    Duty,
    Dismiss,
    Recall,
    Who,
    Order(Mode),
    Rally,
    Escort,
    Ride,
    Gap,
    Quiet,
    Medic,
    Opacity,
    Foot,
    Recover,
    Vehicle(usize),
}
fn cycle(i: usize, n: usize, right: bool) -> usize {
    if n == 0 {
        0
    } else {
        (i + if right { 1 } else { n - 1 }) % n
    }
}
fn yes(v: bool) -> String {
    if v { "On" } else { "Off" }.into()
}
impl Mods {
    fn rows(&mut self, d: &Display) -> (&'static str, Vec<(Action, String, String)>) {
        use Action::*;
        let p = self.guards.prefs();
        let cfg = crate::service::settings();
        let t = menu::TIERS[self.tier];
        let mut rows = Vec::new();
        let mut row = |a: Action, l: &str, r: String| rows.push((a, l.to_owned(), r));
        let title = match self.screen {
            Screen::Home => {
                for (s, label) in [
                    (Screen::Hire, "Hire security"),
                    (Screen::Duty, "Manage contracts"),
                    (Screen::Squad, "Squad commands"),
                    (Screen::Escort, "Vehicle escort"),
                    (Screen::Gear, "Equipment"),
                    (Screen::Medical, "Medical & revival"),
                    (Screen::Hud, "HUD settings"),
                    (Screen::Recovery, "Automatic recovery"),
                ] {
                    row(
                        Open(s),
                        label,
                        match s {
                            Screen::Duty => format!("{}/8", d.count),
                            Screen::Hire => t.name.to_string(),
                            _ => ">".into(),
                        },
                    )
                }
                "VSS   /   by Gaikie"
            }
            Screen::Hire => {
                row(
                    Hire,
                    &format!("Hire for {} days", cfg.days),
                    cfg.quote(self.tier, d.quantity).map_or_else(
                        || {
                            if d.quantity == 0 {
                                "Full".into()
                            } else {
                                "Check price".into()
                            }
                        },
                        |v| format!("${v} total"),
                    ),
                );
                row(
                    Size,
                    "Team size",
                    format!("{}  /  {} SUV", d.quantity, d.quantity.div_ceil(4)),
                );
                row(
                    Tier,
                    "Tier",
                    format!("{}  ${} each", t.name, cfg.prices[self.tier]),
                );
                "DISPATCH"
            }
            Screen::Duty => {
                row(
                    Duty,
                    if d.action.is_empty() {
                        "Contracts"
                    } else {
                        d.action
                    },
                    d.name.clone(),
                );
                row(Dismiss, "Dismiss all", "Keep contracts".into());
                row(Recall, "Recall all", "Free".into());
                "CONTRACTS"
            }
            Screen::Squad => {
                row(
                    Who,
                    "Command",
                    if self.scope == 0 {
                        "All guards"
                    } else {
                        self.guards.name_at(self.scope - 1)
                    }
                    .into(),
                );
                for (m, l) in [
                    (Mode::Follow, "Follow"),
                    (Mode::Spread, "Spread out & follow"),
                    (Mode::Cover, "Spread out & cover"),
                    (Mode::Hold, "Hold position"),
                    (Mode::Auto, "Autonomous"),
                ] {
                    row(
                        Order(m),
                        l,
                        if m == Mode::Auto {
                            "Cover + regroup"
                        } else {
                            ""
                        }
                        .into(),
                    )
                }
                row(Rally, "Regroup all guards", "".into());
                "SQUAD COMMANDS"
            }
            Screen::Escort => {
                row(Escort, "Automatic escort", yes(p.escort));
                row(Ride, "Ride with player", yes(p.ride));
                row(
                    Gap,
                    "Escort distance",
                    ["Close", "Normal", "Far"][p.gap].into(),
                );
                "VEHICLE ESCORT"
            }
            Screen::Gear => {
                row(Quiet, "Suppressors", yes(p.quiet));
                "EQUIPMENT"
            }
            Screen::Medical => {
                row(Medic, "Auto revive", yes(p.medic));
                "MEDICAL & REVIVAL"
            }
            Screen::Hud => {
                row(
                    Opacity,
                    "Health bar opacity",
                    ["Off", "25%", "50%", "75%", "100%"][p.opacity].into(),
                );
                "HUD SETTINGS"
            }
            Screen::Recovery => {
                row(Foot, "Auto catch-up", yes(p.foot));
                row(Recover, "Vehicle recovery", yes(p.recover));
                row(Rally, "Regroup all guards", "".into());
                "RECOVERY"
            }
            Screen::Vehicle => {
                for (i, label) in self.vehicle_labels.iter().enumerate() {
                    row(Vehicle(i), label, "".into())
                }
                "VEHICLE ORDERS"
            }
        };
        (title, rows)
    }
    fn operate(
        &mut self,
        a: Action,
        choose: bool,
        right: bool,
        me: Guid,
        at: &mut usize,
    ) -> Result<String, String> {
        use Action::*;
        let mut p = self.guards.prefs();
        let old = p;
        match a {
            Open(to) if choose => {
                self.home_row = *at;
                self.screen = to;
                *at = 0;
            }
            Hire if choose => return self.guards.hire(me, self.tier),
            Size => self.guards.resize_team(right),
            Tier => self.tier = cycle(self.tier, menu::TIERS.len(), right),
            Duty if choose => return self.guards.change_duty(None),
            Duty => self.guards.select(right),
            Dismiss if choose => return self.guards.change_duty(Some(false)),
            Recall if choose => return self.guards.change_duty(Some(true)),
            Who => self.scope = cycle(self.scope, self.guards.count() + 1, right),
            Order(mode) if choose => return self.guards.issue(self.scope.checked_sub(1), mode, me),
            Rally if choose => return self.guards.rally(me),
            Escort => p.escort = !p.escort,
            Ride => p.ride = !p.ride,
            Gap => p.gap = cycle(p.gap, 3, right),
            Quiet => p.quiet = !p.quiet,
            Medic => p.medic = !p.medic,
            Opacity => p.opacity = cycle(p.opacity, 5, right),
            Foot => p.foot = !p.foot,
            Recover => p.recover = !p.recover,
            Vehicle(i) if choose => {
                if let Some((ped, _, acts)) = self.loadout.take()
                    && exists(ped)
                {
                    return Ok(match acts[i] {
                        Act::Car(order) => self.guards.car_order(ped, order, me),
                        Act::Driver(order) => self.guards.driver_order(order),
                    });
                }
            }
            _ => (),
        }
        if old != p {
            self.guards.apply(p)
        }
        Ok(String::new())
    }
    fn refresh_app(&mut self) {
        let d = display();
        let (title, rows) = self.rows(&d);
        let cfg = crate::service::settings();
        let t = menu::TIERS[self.tier];
        let sub = match self.screen {
            Screen::Hire => format!("{} HP   /   {} ARMOR   /   {}", t.hp, t.armor, t.primary),
            Screen::Duty => format!("{}   {}", d.remaining, d.command),
            Screen::Medical => format!(
                "{}s bleedout   /   {} revives per contract",
                cfg.bleed, cfg.limit
            ),
            Screen::Gear => "Tier weapons   /   Compatible guns only".into(),
            Screen::Recovery => format!(
                "{} m on foot   /   {} m by car",
                cfg.foot_distance, cfg.vehicle_distance
            ),
            Screen::Squad => "Select a guard or issue a team order".into(),
            Screen::Hud => "Adjust with left / right".into(),
            _ => format!("{} of 8 contracted   /   {} en route", d.count, d.en_route),
        };
        let mut view = DISPLAY.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = view.as_mut() {
            v.title = title;
            v.sub = sub;
            v.rows = rows.into_iter().map(|(_, l, r)| (l, r)).collect();
        }
    }
}
