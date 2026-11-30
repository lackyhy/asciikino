//! «Окна»: фасад панельки во весь экран, в каждом окне своя жизнь.
//! Своя сцена asciikino. Всё по непрерывным часам, с `-r` бесконечно.
//!
//! Окна гаснут и загораются, в одних мигает телевизор, в других ходят люди,
//! на одном балконе кто-то курит, и огонёк сигареты разгорается на затяжке.
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{intro_caption, intro_zoom, starfield};
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;

const DURATION: f32 = 30.0;
/// Размер окна вместе с простенком.
const COL_W: f32 = 0.13;
const ROW_H: f32 = 0.105;
/// Верх фасада (выше небо).
const ROOF: f32 = 0.12;

const SKY: Rgb = Rgb::hex(14, 18, 44);
const WALL: Rgb = Rgb::hex(70, 72, 92);
const SEAM: Rgb = Rgb::hex(48, 50, 66);
const GLASS: Rgb = Rgb::hex(22, 26, 40);
const WARM: Rgb = Rgb::hex(255, 190, 110);
const COOL: Rgb = Rgb::hex(200, 220, 255);
const TV: Rgb = Rgb::hex(110, 150, 255);
const PERSON: Rgb = Rgb::hex(40, 26, 22);
const EMBER: Rgb = Rgb::hex(255, 90, 30);

struct Params {
    t: f32,
    /// Где курильщик: столбец и этаж.
    smoker: (i32, i32),
}

pub struct Windows;

impl Scene for Windows {
    fn title(&self) -> &'static str {
        "Окна"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        60.0
    }

    fn source(&self) -> &'static str {
        include_str!("windows.rs")
    }

    fn jitter(&self) -> f32 {
        0.15
    }

    fn zoom(&self, ctx: &Ctx) -> f32 {
        intro_zoom(ctx.t, DURATION)
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        intro_caption(
            ctx.t,
            DURATION,
            ctx.endless,
            "чужие окна",
            "бесконечно · чужие окна",
        )
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let p = Params {
            t: ctx.clock,
            smoker: ((frame.aspect() * 0.5 / COL_W * 0.4) as i32, 4),
        };
        frame.shade(|px| shade(px, &p));
    }
}

/// Что сейчас в окне: 0 темно, 1 тёплый свет, 2 холодный свет, 3 телевизор.
fn state(id: i32, t: f32) -> (u8, f32) {
    // Каждое окно живёт своими «сменами» по 7–19 секунд.
    let period = 7.0 + 12.0 * hash1(id * 3 + 1);
    let shift = hash1(id * 3 + 2) * period;
    let slot = ((t + shift) / period).floor() as i32;
    let k = ((t + shift) / period).fract();
    let h = hash2(id, slot);
    let kind = if h < 0.38 {
        0
    } else if h < 0.72 {
        1
    } else if h < 0.86 {
        2
    } else {
        3
    };
    (kind, k)
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);
    if y < ROOF {
        let mut c = SKY + starfield(px, p.t, 0.02) * 0.7;
        c += Rgb::hex(240, 230, 200)
            * (1.0 - sstep(0.025, 0.03, ((x + 0.5).powi(2) + (y - 0.06).powi(2)).sqrt()));
        return Shade::color(c);
    }
    // Крыша-карниз.
    if y < ROOF + 0.015 {
        return Shade::color(WALL * 1.1);
    }

    let (u, v) = ((x + 10.0 * COL_W) / COL_W, (y - ROOF - 0.015) / ROW_H);
    let (col, row) = (u.floor() as i32, v.floor() as i32);
    let (fu, fv) = (fract(u), fract(v));
    let mut c = WALL * (0.92 + 0.12 * noise(x * 30.0, y * 30.0));
    // Швы между панелями.
    if fu < 0.03 || fv < 0.04 {
        c = SEAM;
    }

    let id = col * 101 + row * 7;
    let in_window = (0.18..0.82).contains(&fu) && (0.22..0.8).contains(&fv);
    // Балконы на каждом втором столбце.
    let balcony = col % 3 == 1;
    if in_window {
        let (kind, k) = state(id, p.t);
        let (wx, wy) = ((fu - 0.18) / 0.64, (fv - 0.22) / 0.58);
        c = match kind {
            0 => GLASS,
            1 => WARM * (0.6 + 0.25 * hash1(id + 9)),
            2 => COOL * 0.6,
            _ => {
                // Телевизор: мерцает и меняет цвет кадра.
                let flick = hash2(id, (p.t * 6.0) as i32);
                TV * (0.35 + 0.35 * flick)
            }
        };
        if kind != 0 {
            // Рама и занавески по краям.
            if (wx - 0.5).abs() < 0.03 {
                c = SEAM;
            }
            if (wx < 0.14 || wx > 0.86) && hash1(id + 4) > 0.4 {
                c = c * 0.7 + Rgb::hex(80, 40, 50) * 0.3;
            }
            // Человек проходит по комнате.
            if hash1(id + 5) > 0.55 {
                let walk = (k * 1.7 + hash1(id + 6)).fract();
                let px_ = 0.15 + 0.7 * (0.5 - 0.5 * (walk * std::f32::consts::TAU).cos());
                let head =
                    ((wx - px_) * 0.64 * COL_W).powi(2) + ((wy - 0.35) * 0.58 * ROW_H).powi(2);
                let body = (wx - px_).abs() < 0.1 && wy > 0.45;
                if head < (0.012f32).powi(2) || body {
                    c = PERSON;
                }
            }
        }
    }
    // Балкон: решётка перед нижней частью окна.
    if balcony && fv > 0.62 && (0.1..0.9).contains(&fu) {
        let rail = fv < 0.66 || fract(fu * 12.0) < 0.15;
        if rail {
            c = SEAM * 0.8;
        }
    }
    // Курильщик на балконе: силуэт и огонёк, разгорается на затяжке.
    if (col, row) == p.smoker {
        let (sx, sy) = (0.7, 0.5);
        let d = ((fu - sx) * COL_W).hypot((fv - sy) * ROW_H);
        if d < 0.016 || ((fu - sx).abs() < 0.09 && fv > 0.55) {
            c = Rgb::hex(16, 14, 18);
        }
        let puff = (-((p.t % 6.0) - 2.0).abs() / 0.5).exp();
        let ed = ((fu - sx + 0.12) * COL_W).hypot((fv - 0.58) * ROW_H);
        c += EMBER * ((0.6 + 1.2 * puff) * (-ed / 0.004).exp() + 0.25 * puff * (-ed / 0.02).exp());
    }
    Shade::color(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Windows;
        let mut f = Frame::new(60, 24, false);
        for i in 0..30 {
            s.render(&mut f, &Ctx::at(i as f32, 60.0));
            assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
        }
    }
}
