//! «Котик»: кот сидит на перилах ночью под луной и виляет хвостом.
//! Своя сцена asciikino.
//!
//! Таймлайн (30 секунд, зациклено; движение идёт по непрерывным часам,
//! поэтому с флагом `-r` сцена просто живёт без начала и конца):
//!    0.0 –  1.7  камера вылетает из гигантских букв
//!    всё время   хвост виляет, кот дышит, иногда дёргает ушами и поворачивает голову,
//!                облака плывут перед луной, окна в домах гаснут и загораются
//!   28.3 – 30.0  камера влетает в буквы, цикл замыкается
//!
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{starfield, stroke};
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;
use std::f32::consts::{PI, TAU};

const DURATION: f32 = 30.0;

const SKY_TOP: Rgb = Rgb::hex(10, 22, 70);
const SKY_MID: Rgb = Rgb::hex(22, 56, 150);
const SKY_LOW: Rgb = Rgb::hex(40, 90, 190);
const CLOUD: Rgb = Rgb::hex(70, 110, 190);
const MOON: Rgb = Rgb::hex(255, 236, 190);
const HALO: Rgb = Rgb::hex(255, 214, 150);
const PANEL: Rgb = Rgb::hex(52, 64, 110);
const PANEL_FAR: Rgb = Rgb::hex(60, 78, 130);
const WARM: Rgb = Rgb::hex(255, 196, 120);
const STAIRS: Rgb = Rgb::hex(110, 240, 140);
const RAIL: Rgb = Rgb::hex(64, 36, 30);
const GROUND: Rgb = Rgb::hex(8, 10, 20);
const CAT: Rgb = Rgb::hex(6, 6, 12);
const RIM: Rgb = Rgb::hex(150, 170, 230);

/// Перила: верх поручня.
const RAIL_Y: f32 = 0.63;
/// Где начинается тёмный передний план.
const GROUND_Y: f32 = 0.8;

struct Params {
    t: f32,
    pulse: f32,
    half: f32,
    moon: (f32, f32),
    /// Кот: где сидит, вдох, поворот головы, подёргивание ушей.
    cat: (f32, f32),
    breath: f32,
    look: f32,
    ears: f32,
    /// Хвост: точки кривой от основания к кончику.
    tail: Vec<(f32, f32)>,
}

pub struct Cat;

impl Scene for Cat {
    fn title(&self) -> &'static str {
        "Котик"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        64.0
    }

    fn source(&self) -> &'static str {
        include_str!("cat.rs")
    }

    fn black_floor(&self) -> f32 {
        0.03
    }

    fn jitter(&self) -> f32 {
        0.2
    }

    fn zoom(&self, ctx: &Ctx) -> f32 {
        const MAX: f32 = 18.0;
        let k = (1.0 - sstep(0.15, 1.7, ctx.t)) + sstep(28.3, 30.0, ctx.t);
        MAX.powf(k)
    }

    fn zoom_center(&self, _ctx: &Ctx) -> (f32, f32) {
        (0.5, 0.53)
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        if ctx.endless {
            "бесконечно · котик и луна"
        } else {
            match ctx.t {
                t if t < 1.7 => "из букв",
                t if t < 28.3 => "котик и луна",
                _ => "в буквы",
            }
        }
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let c = ctx.clock;
        let half = frame.aspect() * 0.5;
        let cat = (half * 0.33, RAIL_Y);

        // Голова иногда поворачивается к зрителю и обратно (раз в 11 с).
        let look = sstep(0.6, 0.9, (c * TAU / 11.0).sin());
        // Уши дёргаются коротко, примерно раз в 4 секунды.
        let ph = c.rem_euclid(4.3);
        let ears = (sstep(3.6, 3.7, ph) - sstep(3.75, 3.95, ph)).max(0.0);

        // Хвост: свисает с перил и виляет. Волна бежит от основания к кончику,
        // а размах то больше, то меньше: кот то спокоен, то недоволен.
        let mood = 0.6 + 0.4 * (c * TAU / 9.0).sin();
        let base = (cat.0 - 0.07, cat.1 - 0.012);
        let mut tail = vec![base];
        let (mut p, n, seg) = (base, 14, 0.019);
        for i in 0..n {
            let k = i as f32 / n as f32;
            let swing = mood * (0.35 + 1.1 * k) * (c * 2.4 - k * 3.2).sin();
            // Сначала хвост уходит вниз и назад, кончик загибается.
            let ang = PI * 0.5 + 0.35 + swing * 0.55 + k * k * 0.9 * (c * 1.3).sin();
            p = (p.0 + ang.cos() * seg, p.1 + ang.sin() * seg);
            tail.push(p);
        }

        let p = Params {
            t: c,
            pulse: ctx.pulse(),
            half,
            moon: (-half * 0.02, 0.52),
            cat,
            breath: (c * TAU / 3.6).sin(),
            look,
            ears,
            tail,
        };
        frame.shade(|px| shade(px, &p));
    }
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);
    let mut c = sky(x, y, px, p);
    c = buildings(c, x, y, p);
    c = rail(c, x, y, px);
    if y > GROUND_Y {
        c = GROUND * (0.8 + 0.4 * noise(x * 12.0, y * 20.0));
    }
    Shade::color(cat(c, x, y, px, p) * (1.0 + 0.04 * p.pulse))
}

fn sky(x: f32, y: f32, px: &Px, p: &Params) -> Rgb {
    let g = clamp01(y / 0.75);
    let mut c = mix(SKY_TOP, SKY_MID, sstep(0.0, 0.6, g));
    c = mix(c, SKY_LOW, sstep(0.5, 1.0, g));
    c += starfield(px, p.t, 0.008) * (1.0 - g) * 0.6;

    // Луна с тёплым ореолом.
    let (mx, my) = p.moon;
    let d = ((x - mx).powi(2) + (y - my).powi(2)).sqrt();
    c += HALO * (0.6 * (-d / 0.06).exp() + 0.25 * (-d / 0.2).exp());
    c = mix(c, MOON * 1.1, 1.0 - sstep(0.026, 0.033, d));

    // Перистые облака: длинные вытянутые полосы, медленно плывут вправо.
    // У луны они подсвечены и частично закрывают её.
    let drift = p.t * 0.012;
    let streaks = fbm((x - drift) * 1.6, y * 11.0 + (x * 3.0).sin() * 0.6, 5);
    let k = sstep(0.5, 0.72, streaks) * sstep(0.05, 0.25, y) * (1.0 - sstep(0.6, 0.72, y));
    let lit = (-d / 0.14).exp();
    c = mix(c, mix(CLOUD, HALO * 0.9, lit * 0.7), k * (0.6 + 0.3 * lit));
    c
}

/// Панельные высотки: слева и справа крупно, посередине вдали пониже.
fn buildings(mut c: Rgb, x: f32, y: f32, p: &Params) -> Rgb {
    let h = p.half;
    // (левый край, правый край, верх, ближе ли, номер дома)
    let blocks = [
        (-h * 1.02, -h * 0.71, 0.49, true, 1),
        (-h * 0.71, -h * 0.44, 0.5, true, 2),
        (-h * 0.42, -h * 0.03, 0.69, false, 3),
        (h * 0.0, h * 0.12, 0.71, false, 4),
        (h * 0.36, h * 0.66, 0.53, true, 5),
        (h * 0.7, h * 1.02, 0.5, true, 6),
    ];
    for (x0, x1, top, near, id) in blocks {
        if x < x0 || x > x1 || y < top || y > GROUND_Y + 0.05 {
            continue;
        }
        let base = if near { PANEL } else { PANEL_FAR };
        c = base * (0.85 + 0.2 * ((x - x0) / (x1 - x0)));
        // Сетка окон.
        let (ww, wh) = if near { (0.016, 0.02) } else { (0.009, 0.012) };
        let (u, v) = ((x - x0) / ww, (y - top - 0.008) / wh);
        if v < 0.0 {
            continue;
        }
        let (fu, fv) = (fract(u), fract(v));
        let (iu, iv) = (u.floor() as i32, v.floor() as i32);
        // Лестничный пролёт: вертикальная полоса зелёных окон.
        let stairs = near && iu == ((x1 - x0) / ww * 0.62) as i32;
        if (0.22..0.78).contains(&fu) && (0.25..0.75).contains(&fv) {
            let wid = iu * 131 + iv * 977 + id * 7919;
            // Окно иногда гаснет или загорается: у каждого свой медленный ритм.
            let on = hash2(wid, (p.t / (6.0 + 9.0 * hash1(wid))) as i32) < 0.42;
            if stairs {
                c = STAIRS * (0.5 + 0.3 * hash1(wid + 2));
            } else if on {
                let tone = if hash1(wid + 5) > 0.85 {
                    Rgb::hex(230, 240, 255)
                } else {
                    WARM
                };
                c = tone * (0.45 + 0.4 * hash1(wid + 3));
            } else {
                c = base * 0.55;
            }
        }
    }
    c
}

/// Ржавые перила: поручень чуть наклонён, стойки вниз.
fn rail(mut c: Rgb, x: f32, y: f32, px: &Px) -> Rgb {
    let top = RAIL_Y + 0.012 * x;
    if (top..top + 0.022).contains(&y) {
        c = RAIL * (1.0 + 0.4 * (1.0 - (y - top) / 0.022));
    }
    let post = fract((x + 3.0) / 0.42);
    if y > top && y < GROUND_Y && post < (px.cell_w * 1.2 / 0.42).max(0.02) {
        c = RAIL * 0.7;
    }
    c
}

/// Кот-силуэт: туловище, голова с ушами, свисающий хвост.
fn cat(c: Rgb, x: f32, y: f32, px: &Px, p: &Params) -> Rgb {
    let (cx, base) = p.cat;
    if (x - cx).abs() > 0.3 || y < base - 0.32 || y > GROUND_Y + 0.05 {
        return c;
    }
    let breathe = 1.0 + 0.02 * p.breath;
    // Туловище: груша, сидит на поручне, чуть сужается кверху.
    let by = y - (base - 0.085);
    let bx = x - (cx - 0.01);
    let width = 0.075 * breathe * (1.0 - 0.25 * clamp01(-by / 0.09));
    let body = (bx / width).powi(2) + (by / (0.09 * breathe)).powi(2) - 1.0;
    // Голова: справа сверху, поворачивается немного к зрителю.
    let (hx, hy) = (cx + 0.045 + 0.008 * p.look, base - 0.19 + 0.003 * p.breath);
    let head = ((x - hx) / 0.045).powi(2) + ((y - hy) / 0.04).powi(2) - 1.0;
    // Шея соединяет голову и туловище.
    let neck = stroke(
        x,
        y,
        (cx + 0.02, base - 0.12),
        (hx - 0.005, hy + 0.01),
        0.032,
    );
    // Уши: треугольники, при подёргивании одно ухо прижимается.
    let ear = |ox: f32, tilt: f32| -> f32 {
        let (ex, ey) = (hx + ox, hy - 0.028);
        let (u, v) = (x - ex, ey - y);
        let h = 0.042 - tilt * 0.015;
        let w = 0.02 * (1.0 - v / h);
        f32::from(v > 0.0 && v < h && (u - v * 0.15 * ox.signum()).abs() < w)
    };
    let ears = ear(-0.02, 0.0).max(ear(0.024, p.ears));
    // Хвост: толстый у основания, тонкий к кончику.
    let mut tail: f32 = 0.0;
    for (i, pair) in p.tail.windows(2).enumerate() {
        let k = i as f32 / p.tail.len() as f32;
        let w = (0.019 * (1.0 - 0.45 * k)).max(px.cell_w * 0.7);
        tail = tail.max(stroke(x, y, pair[0], pair[1], w));
    }

    let inside = body < 0.0 || head < 0.0 || neck > 0.5 || ears > 0.5 || tail > 0.5;
    if !inside {
        return c;
    }
    // Контровой свет: край туловища и головы со стороны луны (слева) светлее,
    // хвост остаётся чёрным.
    let shape = body.min(head);
    let rim = if shape < 0.0 {
        clamp01(1.0 + shape * 6.0) * clamp01((cx - x) * 12.0 + 0.3)
    } else {
        0.0
    };
    CAT + RIM * (0.25 * rim)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Cat;
        for (cols, rows) in [(60, 24), (204, 56)] {
            let mut f = Frame::new(cols, rows, false);
            for i in 0..60 {
                let t = i as f32 * DURATION / 60.0;
                s.render(&mut f, &Ctx::at(t, 64.0));
                assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
            }
        }
    }
}
