// Logical order keeps keyboard shortcuts 1..8. Split the lower quadrants for carry controls.
pub const WHEEL_ANGLES: [f32; 10] = [0., 45., 90., 150., 180., 210., 270., 315., 120., 240.];
pub struct WheelView {
    pub selected: Option<usize>,
    pub pad: bool,
    pub target: &'static str,
    pub escort: bool,
}
static WHEEL_VIEW: Mutex<Option<WheelView>> = Mutex::new(None);
fn show_wheel(value: Option<WheelView>) {
    *WHEEL_VIEW.lock().unwrap_or_else(|e| e.into_inner()) = value;
}
pub fn wheel_view() -> Option<WheelView> {
    WHEEL_VIEW.lock().unwrap_or_else(|e| e.into_inner()).take()
}
fn sector(x: f32, y: f32) -> Option<usize> {
    if x * x + y * y < 0.45 * 0.45 {
        return None;
    }
    let angle = x.atan2(y).to_degrees();
    let gap = |i: usize| ((angle - WHEEL_ANGLES[i] + 180.).rem_euclid(360.) - 180.).abs();
    (0..10).min_by(|&a, &b| gap(a).total_cmp(&gap(b)))
}
#[derive(Default)]
struct CommandWheel {
    since: Option<Instant>,
    open: bool,
    lock: bool,
    pad: bool,
    who: Option<Guid>,
    selected: Option<usize>,
    cycle_down: bool,
}
#[derive(Debug, PartialEq)]
enum WheelResult {
    Idle,
    Draw,
    Closed,
    Send(usize),
}
impl CommandWheel {
    fn update(
        &mut self,
        now: Instant,
        delay: u64,
        held: bool,
        cancel: bool,
        selection: Option<usize>,
    ) -> WheelResult {
        if cancel || self.lock {
            let was = self.open;
            self.lock = held;
            self.open = false;
            self.since = None;
            self.selected = None;
            return if was {
                WheelResult::Closed
            } else {
                WheelResult::Idle
            };
        }
        if !held {
            self.since = None;
            if std::mem::take(&mut self.open) {
                return self
                    .selected
                    .take()
                    .map_or(WheelResult::Closed, WheelResult::Send);
            }
            return WheelResult::Idle;
        }
        if now
            .saturating_duration_since(*self.since.get_or_insert(now))
            .as_millis()
            < delay.into()
        {
            return WheelResult::Idle;
        }
        self.open = true;
        if selection.is_some() {
            self.selected = selection
        }
        WheelResult::Draw
    }
}
impl Mods {
    fn wheel_tick(&mut self, me: Guid, phone: bool, now: Instant) -> bool {
        let settings = crate::service::settings();
        let (buttons, x, y) = crate::menu_input::wheel_pad();
        let pad =
            settings.wheel_button != 0 && buttons & settings.wheel_button == settings.wheel_button;
        let kb = settings.wheel_key != 0 && key_down(settings.wheel_key);
        let w = &mut self.wheel;
        if w.since.is_none() && !pad && !kb {
            w.lock = false;
            return false;
        }
        if w.since.is_none() {
            w.pad = pad;
            w.who = None;
            w.cycle_down = true;
        }
        let held = if w.pad { pad } else { kb };
        let blocked = (w.pad && !crate::menu_input::has_pad())
            || phone
            || menu_box().is_some()
            || key_down(crate::keys::get().menu as usize)
            || self.guards.count() == 0
            || people::down(me)
            || self
                .guards
                .bridge
                .channel()
                .is_some_and(|c| c.phone_open.load(std::sync::atomic::Ordering::SeqCst) != 0)
            || (natives::has(natives::_GET_PAUSE_STATE_FLAGS)
                && native!(natives::_GET_PAUSE_STATE_FLAGS))
            || (!matches!(settings.wheel_button, 0x300 | 0x202) && buttons & 0x200 != 0);
        let cancel = blocked || buttons & 0x2000 != 0 || key_down(0x1b) || key_down(0x08);
        let direction = if w.pad {
            sector(x, y)
        } else {
            (0..10).find(|i| key_down(0x30 + (i + 1) % 10)).or_else(|| {
                sector(
                    (key_down(39) as i8 - key_down(37) as i8) as f32,
                    (key_down(38) as i8 - key_down(40) as i8) as f32,
                )
            })
        };
        let action = w.update(now, settings.wheel_hold, held, cancel, direction);
        if action == WheelResult::Idle || blocked {
            return false;
        }
        for input in [
            "INPUT_LOOK_LR",
            "INPUT_LOOK_UD",
            "INPUT_ATTACK",
            "INPUT_AIM",
            "INPUT_JUMP",
            "INPUT_DUCK",
            "INPUT_MELEE_ATTACK",
            "INPUT_FRONTEND_CANCEL",
            "INPUT_FRONTEND_LEFT",
            "INPUT_FRONTEND_RIGHT",
            "INPUT_PHONE",
            "INPUT_CHARACTER_WHEEL",
            "INPUT_SELECT_WEAPON",
            "INPUT_VEH_HORN",
        ] {
            let () = native!(
                natives::DISABLE_CONTROL_ACTION,
                0i32,
                people::joaat(input),
                true
            );
        }
        match action {
            WheelResult::Draw => {
                let team = self.guards.wheel_team();
                let change = buttons & 0x4000 != 0 || key_down(0x43);
                if change && !w.cycle_down {
                    w.who = match w.who {
                        None => team.first().map(|v| v.0),
                        Some(p) => team
                            .iter()
                            .position(|v| v.0 == p)
                            .and_then(|i| team.get(i + 1))
                            .map(|v| v.0),
                    };
                }
                w.cycle_down = change;
                let target = if matches!(w.selected, Some(4 | 6 | 7)) {
                    "All guards"
                } else {
                    match w.who {
                        None => "All guards",
                        Some(p) => team
                            .iter()
                            .find(|v| v.0 == p)
                            .map_or("Unavailable", |v| v.1),
                    }
                };
                show_wheel(Some(WheelView {
                    pad: w.pad,
                    selected: w.selected,
                    target,
                    escort: self.guards.prefs().escort,
                }));
            }
            WheelResult::Send(i) => {
                let result = match i {
                    4 => self.guards.rally(me),
                    6 => {
                        let mut p = self.guards.prefs();
                        p.escort = !p.escort;
                        self.guards.apply(p);
                        Ok(format!("Vehicle escort {}", yes(p.escort)))
                    }
                    7 => self.guards.request_rescue(me),
                    8 | 9 => self.guards.carry_order(w.who, i == 8),
                    _ => {
                        let (mode, name) = match i {
                            0 => (Mode::Follow, "Follow"),
                            1 => (Mode::Spread, "Spread follow"),
                            2 => (Mode::Cover, "Spread cover"),
                            3 => (Mode::Hold, "Hold position"),
                            _ => (Mode::Auto, "Autonomous"),
                        };
                        self.guards
                            .wheel_order(w.who, mode, me)
                            .map(|_| name.to_string())
                    }
                };
                tracing::info!(section=i+1,controller=w.pad,selected_guard=?w.who,?result,"VSS Command Wheel");
                say(result.unwrap_or_else(|e| e));
            }
            _ => (),
        }
        true
    }
}
#[cfg(test)]
mod wheel_tests {
    use super::*;
    #[test]
    fn clockwise_sectors_and_deadzone() {
        assert_eq!(sector(0.2, -0.3), None);
        for i in 0..10 {
            let a = WHEEL_ANGLES[i].to_radians();
            assert_eq!(sector(a.sin(), a.cos()), Some(i));
        }
    }
    #[test]
    fn keyboard_arrows_retain_original_eight_commands() {
        for i in 0..8 {
            let angle = i as f32 * std::f32::consts::FRAC_PI_4;
            assert_eq!(sector(angle.sin().round(), angle.cos().round()), Some(i));
        }
    }
    #[test]
    fn tap_never_sends_and_hold_commits_once() {
        use WheelResult::*;
        let mut w = CommandWheel::default();
        let t = Instant::now();
        let mut input = |ms, held, pick| {
            w.update(
                t + std::time::Duration::from_millis(ms),
                400,
                held,
                false,
                pick,
            )
        };
        assert_eq!(input(0, true, Some(3)), Idle);
        assert_eq!(input(250, false, None), Idle);
        assert_eq!(input(500, true, None), Idle);
        assert_eq!(input(900, true, Some(7)), Draw);
        assert_eq!(input(970, true, None), Draw);
        assert_eq!(input(990, false, None), Send(7));
        assert_eq!(input(1000, false, None), Idle);
    }
    #[test]
    fn cancel_requires_release() {
        use WheelResult::*;
        let mut w = CommandWheel::default();
        let t = Instant::now();
        assert_eq!(w.update(t, 0, true, false, Some(1)), Draw);
        assert_eq!(w.update(t, 0, true, true, None), Closed);
        assert_eq!(w.update(t, 0, true, false, Some(4)), Idle);
        assert_eq!(w.update(t, 0, false, false, None), Idle);
        assert_eq!(w.update(t, 0, true, false, None), Draw);
        assert_eq!(w.update(t, 0, false, false, None), Closed);
    }
}
