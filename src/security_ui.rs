// VSS Command Wheel art is drawn in one pass, with the current roster overlaid.
pub fn command_wheel(hook: &Hook, art: &mut Art, v: &crate::mods::WheelView) {
    let (w, h) = art.window();
    let (_, _, bw, bh) = hud_box(w, h);
    let s = (bh / 1013.).min(bw / 900.);
    let (x, y) = (w * 0.5, h * 0.5);
    let pen = Pen { hook, w, h };
    pen.rect(0., 0., w, h, 0x060A114D);
    let file = format!("wheel{}", v.selected.map_or(0, |i| i + 1));
    let label = |t: &str, dx: f32, dy: f32, px: f32, c: u32| {
        pen.text(t, x + dx * s, y + dy * s, px * s, c, 1)
    };
    let labels = [
        "Follow",
        "Spread follow",
        "Spread cover",
        "Hold position",
        "Regroup",
        "Autonomous",
        "Vehicle escort",
        "Revive ally",
        "Armed",
        "Hide Weapons",
    ];
    if let Some((tex, _, _)) = art.ui(hook, &file) {
        (hook.draw_image)(
            tex,
            (x - 330. * s) / w,
            (y - 330. * s) / h,
            660. * s / w,
            660. * s / h,
            1.,
        );
    } else {
        pen.rect(x - 147. * s, y - 90. * s, 294. * s, 180. * s, 0x11151AF0);
        for (i, t) in labels.iter().enumerate() {
            let a = crate::mods::WHEEL_ANGLES[i].to_radians();
            let (u, vv) = (238. * a.sin(), -238. * a.cos());
            pen.rect(
                x + (u - 78.) * s,
                y + (vv - 21.) * s,
                156. * s,
                42. * s,
                0x14161AEF,
            );
            label(
                t,
                u,
                vv,
                17.,
                if v.selected == Some(i) {
                    0xFFBE45FF
                } else {
                    TEXT
                },
            );
        }
    }
    label("VSS Command Wheel", 0., -51., 16., 0xFFBF48FF);
    label(v.target, 0., -12., 26., TEXT);
    let action = match v.selected {
        Some(6) if v.escort => "Disable escort",
        Some(6) => "Enable escort",
        Some(i) => labels[i],
        None if v.pad => "Aim with right stick",
        None => "Use arrows or 1–9 / 0",
    };
    label(action, 0., 23., 18., 0xF9CA72FF);
    label(
        if v.pad {
            "X   Change guard"
        } else {
            "C   Change guard"
        },
        0.,
        56.,
        14.,
        0xCED3DDFF,
    );
    let footer = if v.pad {
        "Release to confirm       B   Cancel"
    } else {
        "Release to confirm       Backspace   Cancel"
    };
    pen.rect(x - 207. * s, y + 346. * s, 414. * s, 40. * s, 0x10151DE6);
    label(footer, 0., 366., 17., TEXT);
}

fn menu_card_at(_: &mut Art, _: &Hook) -> (f32, f32, f32) {
    (38., 48., 648.)
}

pub fn health(hook: &Hook, art: &mut Art) {
    let view = crate::mods::display();
    if view.paused {
        return;
    }
    let (w, h) = art.window();
    let (x, y, bw, bh) = hud_box(w, h);
    let pen = Pen { hook, w, h };
    let cfg = crate::service::settings();
    let s = bh / 1013.;
    if !view.aid.is_empty() {
        pen.rect(
            x + bw * 0.5 - 130. * s,
            y + bh * 0.804,
            260. * s,
            31. * s,
            0x161A20E8,
        );
        pen.text(
            &view.aid,
            x + bw * 0.5,
            y + bh * 0.804 + 15. * s,
            16. * s,
            TEXT,
            1,
        );
    }
    if view.health.is_empty() || view.opacity == 0 {
        return;
    }
    let left = (x + bw * cfg.left).min(x + bw - 314. * s);
    let base = y + bh * (1. - cfg.bottom);
    let use_color = |c: u32| (c & 0xFFFFFF00) | ((c & 255) * view.opacity as u32 / 4);
    for &(slot, name, hp, armor, bleed, coming, help) in &view.health {
        let l = left + (slot / 4) as f32 * 161. * s;
        let top = base - (4 - slot % 4) as f32 * 30. * s;
        let box_at = |u: f32, v: f32, a: f32, b: f32, color: u32| {
            if a > 0. {
                pen.rect(l + u * s, top + v * s, a * s, b * s, use_color(color))
            }
        };
        let label = |str: &str, u: f32, v: f32, px: f32, c: u32| {
            pen.text(
                str,
                l + (u + 1.) * s,
                top + (v + 1.) * s,
                px * s,
                use_color(0x08090BEF),
                0,
            );
            pen.text(str, l + u * s, top + v * s, px * s, use_color(c), 0);
        };
        let pink = if hp < 0.26 { 0xFF596BFF } else { 0xF0A1C5FF };
        let tint = if bleed > 0 {
            if view.flash { 0xFF596BFF } else { 0xFFB1B7FF }
        } else if coming {
            0xF8C466FF
        } else {
            pink
        };
        // A dark coin with a heart, an inbound chevron or the aid cross.
        for (j, width) in [10., 16., 19., 21., 22., 22., 22., 21., 19., 16., 10.]
            .iter()
            .enumerate()
        {
            box_at(11. - width / 2., 2. + j as f32 * 2., *width, 2., 0x131520E8)
        }
        let icon = if bleed > 0 {
            "cross"
        } else if coming {
            "inbound"
        } else {
            "heart"
        };
        if let Some((tex, _, _)) = art.ui(hook, icon) {
            (hook.draw_image)(
                tex,
                (l + 4. * s) / w,
                (top + 6. * s) / h,
                14. * s / w,
                14. * s / h,
                view.opacity as f32 * 0.25,
            );
        } else {
            box_at(8., 10., 6., 6., tint)
        }
        box_at(23., 3., 51., 20., 0x131520BD);
        label(name, 26., 13., 13., TEXT);
        if bleed > 0 {
            box_at(74., 3., 75., 20., 0x16121DEF);
            label(
                &format!("{} {}s", if help { "AID" } else { "SOS" }, bleed),
                79.,
                13.,
                13.,
                tint,
            );
            continue;
        }
        box_at(74., 3., 75., 12., 0x0D0F17FA);
        box_at(75.5, 4.5, 72., 9., 0x543C50D0);
        box_at(75.5, 4.5, 72. * hp.clamp(0., 1.), 9., pink);
        box_at(111., 4., 1.5, 10., 0x191620DF);
        if armor > 0. {
            box_at(74., 16., 75., 7., 0x101522EF);
            box_at(75.5, 17.5, 72. * armor.min(1.), 4., 0x79CEFFFF);
            if let Some((tex, _, _)) = art.ui(hook, "vest") {
                (hook.draw_image)(
                    tex,
                    (l + 13. * s) / w,
                    (top + 15. * s) / h,
                    11. * s / w,
                    11. * s / h,
                    view.opacity as f32 * 0.25,
                );
            }
        }
    }
}
pub fn menu_box(hook: &Hook, art: &mut Art, at: usize, _who: usize, tier_index: usize) {
    let (w, h) = art.window();
    let pen = Pen { hook, w, h };
    let view = crate::mods::display();
    let cfg = crate::service::settings();
    let _ = tier_index;
    let banner = art.ui(hook, "vss");
    let (bx, by, bw, bh) = hud_box(w, h);
    let [cx, cy, pw, ph, slant] = cfg.phone;
    let s = h / 1013.;
    let (left, top, width, height, tilt) = if view.phone {
        let height = bh * ph / 100.;
        let width = bw * pw / 100.;
        (
            bx + bw * cx / 100. - width * 0.5,
            by + bh * cy / 100. - height * 0.5,
            width,
            height,
            height * slant / 100.,
        )
    } else {
        ((w - 462. * s).max(0.), 48. * s, 424. * s, 648. * s, 0.)
    };
    let x = |t: f32| left + tilt * (t - 0.5);
    let y = |t: f32| top + height * t;
    let ink = 0x0D0F13FF;
    let amber = 0xF6B63FFF;
    let muted = 0xBFC5CCFF;
    let fs = (width / 20.5).min(height / 40.);
    let band = |t: f32, ht: f32, inset: f32, c: u32| {
        let n = if view.phone {
            (ht * 80.).ceil().max(1.) as usize
        } else {
            1
        };
        for i in 0..n {
            let v = t + ht * (i as f32 + 0.5) / n as f32;
            pen.rect(
                x(v) + inset * width,
                y(t + ht * i as f32 / n as f32),
                width * (1. - 2. * inset),
                height * ht / n as f32 + 0.7,
                c,
            );
        }
    };
    let text = |t: f32, value: &str, scale: f32, c: u32, align: i32, allowance: f32| {
        let max = width * allowance / (value.chars().count().max(1) as f32 * 0.56);
        let size = (fs * scale).min(max);
        let pos = match align {
            0 => 0.049,
            1 => 0.5,
            _ => 0.951,
        };
        pen.text(value, x(t) + width * pos, y(t), size, c, align);
    };
    band(0., 1., 0., ink);
    let header = (width / 3. / height).min(0.207);
    if let Some((tex, _, _)) = banner {
        (hook.draw_image)(
            tex,
            x(header / 2.) / w,
            top / h,
            width / w,
            height * header / h,
            1.,
        );
    } else {
        text(header * 0.44, "VANGUARD", 1.65, TEXT, 1, 0.85);
        text(header * 0.73, "SECURITY SERVICES", 0.88, amber, 1, 0.85);
    }
    band(header, 0.003, 0., amber);
    let start = header + 0.006;
    let line = (0.836 - start) / (view.rows.len() + 1).max(7) as f32;
    band(start, line * 0.92, 0., 0x252931FF);
    text(start + line * 0.45, view.title, 0.85, amber, 0, 0.54);
    text(start + line * 0.45, &view.status, 0.76, muted, 2, 0.35);
    for (i, (label, val)) in view.rows.iter().enumerate() {
        let r = start + line * (i + 1) as f32;
        if i == at {
            band(r, line * 0.94, 0.017, amber);
        } else if i % 2 == 1 {
            band(r, line * 0.94, 0.017, 0x171A20FF);
        }
        let room = if val.is_empty() {
            0.89
        } else if val.len() > 11 {
            0.39
        } else {
            0.59
        };
        text(
            r + line * 0.46,
            label,
            1.,
            if i == at { ink } else { TEXT },
            0,
            room,
        );
        text(
            r + line * 0.46,
            val,
            0.96,
            if i == at { ink } else { amber },
            2,
            (0.88f32 - room).max(0.01),
        );
    }
    band(0.841, 0.002, 0.04, 0x624B2AFF);
    text(0.872, &view.sub, 0.86, muted, 1, 0.90);
    let fallback = "Engage on confirmed hits".to_string();
    let note = crate::mods::notice().unwrap_or(fallback);
    band(0.901, 0.045, 0., 0x191C21FF);
    text(0.923, &note, 0.87, TEXT, 1, 0.91);
    let k = crate::keys::get();
    let hint = if crate::menu_input::pad_hint() {
        "D-pad  Change     A  Select     B  Back".into()
    } else {
        format!(
            "Arrows  Change     {}  Select     {}  Back",
            crate::keys::label(k.choose),
            crate::keys::label(k.back)
        )
    };
    text(0.97, &hint, 0.79, muted, 1, 0.91);
}
