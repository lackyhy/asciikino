//! «Последний трамвай»: пустая остановка зимней ночью, идёт снег,
//! раз в 40 секунд подъезжает трамвай, стоит и уезжает.
//! Своя сцена asciikino. Всё по непрерывным часам, с `-r` бесконечно.
//!
//! Трамвай двухцветный (красный низ, кремовый верх), окна горят, внутри
//! силуэты пассажиров; токоприёмник скользит по проводу и иногда искрит.
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{intro_caption, intro_zoom, stroke};
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;

const DURATION: f32 = 40.0;
const GROUND: f32 = 0.8;
const WIRE: f32 = 0.16;
const TRAM_TOP: f32 = 0.4;
const TRAM_BOTTOM: f32 = 0.8;
const TRAM_LEN: f32 = 1.5;

const SKY_TOP: Rgb = Rgb::hex(10, 12, 32);
const SKY_LOW: Rgb = Rgb::hex(60, 40, 60);
const HOUSE: Rgb = Rgb::hex(22, 22, 36);
const WARM: Rgb = Rgb::hex(255, 200, 120);
const SNOW: Rgb = Rgb::hex(220, 228, 245);
const RED: Rgb = Rgb::hex(196, 40, 44);
const CREAM: Rgb = Rgb::hex(236, 220, 186);
const METAL: Rgb = Rgb::hex(26, 26, 34);
const SPARK: Rgb = Rgb::hex(170, 220, 255);

struct Params {
    t: f32,
    half: f32,
    /// Левый край (нос) трамвая; трамвай едет справа налево.
    front: f32,
    /// Искра на проводе 0..1.
    spark: f32,
    /// Открыты ли двери 0..1.
    doors: f32,
}

pub struct Tram;

impl Scene for Tram {
    fn title(&self) -> &'static str {
        "Последний трамвай"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        62.0
    }

    fn source(&self) -> &'static str {
        include_str!("tram.rs")
    }

    fn black_floor(&self) -> f32 {
        0.02
    }

    fn jitter(&self) -> f32 {
        0.18
    }

    fn zoom(&self, ctx: &Ctx) -> f32 {
        intro_zoom(ctx.t, DURATION)
    }

    fn zoom_center(&self, _ctx: &Ctx) -> (f32, f32) {
        (0.25, 0.6)
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        let k = ctx.clock.rem_euclid(DURATION);
        let main = match k {
            k if k < 9.0 => "подъезжает",
            k if k < 17.0 => "стоит",
            k if k < 25.0 => "уезжает",
            _ => "пустая остановка",
        };
        intro_caption(ctx.t, DURATION, ctx.endless, main, main)
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let c = ctx.clock;
        let half = frame.aspect() * 0.5;
        let k = c.rem_euclid(DURATION);
        // Где стоит нос: двери напротив остановки.
        let stop = -half * 0.7;
        let front = if k < 9.0 {
            let e = sstep(0.0, 9.0, k);
            lerp(half + 0.2, stop, 1.0 - (1.0 - e).powi(2))
        } else if k < 17.0 {
            stop
        } else if k < 25.0 {
            let e = (k - 17.0) / 8.0;
            stop - (e * e) * (2.0 * half + 1.0)
        } else {
            half + 0.2
        };
        let moving = !(9.0..17.0).contains(&k) && k < 25.0;
        let spark = if moving && hash1((c * 7.0) as i32) > 0.82 {
            1.0
        } else {
            0.0
        };
        let p = Params {
            t: c,
            half,
            front,
            spark,
            doors: sstep(10.0, 11.0, k) * (1.0 - sstep(15.0, 16.0, k)),
        };
        frame.shade(|px| shade(px, &p));
    }
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);
    let mut c = mix(SKY_TOP, SKY_LOW, sstep(0.0, 0.6, y));

    // Дома на той стороне улицы с редкими окнами.
    let u = x / 0.32;
    let id = u.floor() as i32;
    let top = 0.22 + 0.15 * hash1(id * 3);
    if y > top && y < GROUND {
        c = HOUSE * (0.9 + 0.2 * hash1(id));
        let (wu, wv) = (
            (x / 0.03).floor() as i32,
            ((y - top) / 0.045).floor() as i32,
        );
        let (fu, fv) = (fract(x / 0.03), fract((y - top) / 0.045));
        if (0.25..0.75).contains(&fu) && (0.3..0.75).contains(&fv) && hash2(wu, wv + id * 50) < 0.18
        {
            c = WARM * 0.55;
        }
    }

    // Провод и опоры.
    if (y - WIRE).abs() < px.cell_h * 0.5 {
        c = METAL * 1.6;
    }
    let pole = fract((x + 3.0) / 0.9);
    if pole < (px.cell_w * 1.2 / 0.9).max(0.012) && y > WIRE - 0.02 && y < GROUND {
        c = METAL;
    }

    // Снег на земле: светлый, с отсветом фонаря остановки.
    let (lx, ly) = (-p.half * 0.62, 0.5);
    let dl = ((x - lx).powi(2) + (y - ly).powi(2)).sqrt();
    if y > GROUND {
        c = SNOW * (0.35 + 0.15 * noise(x * 20.0, y * 30.0)) + WARM * (0.35 * (-dl / 0.35).exp());
        // Рельсы.
        for ry in [0.86, 0.9] {
            if (y - ry).abs() < px.cell_h * 0.5 {
                c = Rgb::hex(110, 110, 130);
            }
        }
    }

    // Остановка: навес, стекло, свет внутри.
    let (sx0, sx1) = (-p.half * 0.9, -p.half * 0.4);
    if x > sx0 && x < sx1 && y > 0.5 && y < GROUND {
        c = mix(c, WARM * 0.5, 0.35);
        if (x - sx0) < 0.012 || (sx1 - x) < 0.012 {
            c = METAL * 1.5;
        }
    }
    if x > sx0 - 0.02 && x < sx1 + 0.02 && (0.47..0.5).contains(&y) {
        c = Rgb::hex(70, 70, 90);
    }
    if x > sx0 - 0.02 && x < sx1 + 0.02 && (0.455..0.47).contains(&y) {
        c = SNOW * 0.8;
    }
    c += WARM * (0.25 * (-dl / 0.12).exp());

    // Трамвай.
    c = tram(c, x, y, p);

    // Снег.
    let (flake, glyph) = snowfall(px, x, y, p.t);
    c = mix(c, SNOW, flake);
    let mut s = Shade::color(c);
    if flake > 0.5 {
        s.glyph = glyph;
    }
    s
}

fn tram(mut c: Rgb, x: f32, y: f32, p: &Params) -> Rgb {
    let l = x - p.front;
    // Токоприёмник: ромб от крыши к проводу.
    let mid = p.front + TRAM_LEN * 0.5;
    let panto = stroke(x, y, (mid - 0.06, TRAM_TOP), (mid, WIRE), 0.004).max(stroke(
        x,
        y,
        (mid + 0.06, TRAM_TOP),
        (mid, WIRE),
        0.004,
    ));
    if panto > 0.0 {
        c = mix(c, METAL * 1.8, panto);
    }
    let ds = ((x - mid).powi(2) + (y - WIRE).powi(2)).sqrt();
    c += SPARK * (p.spark * (1.8 * (-ds / 0.01).exp() + 0.4 * (-ds / 0.08).exp()));

    if !(0.0..TRAM_LEN).contains(&l) || y < TRAM_TOP || y > TRAM_BOTTOM {
        // Фара светит вперёд по снегу.
        if l < 0.0 && l > -0.8 && y > 0.6 {
            let beam = (-(-l) / 0.4).exp() * (-((y - 0.74 - (-l) * 0.05).abs()) / 0.05).exp();
            c += WARM * (beam * 0.5);
        }
        return c;
    }
    // Скруглённая крыша спереди и сзади.
    let round = sd_round_box(
        l - TRAM_LEN * 0.5,
        y - (TRAM_TOP + TRAM_BOTTOM) * 0.5,
        TRAM_LEN * 0.5,
        0.2,
        0.05,
    );
    if round > 0.0 {
        return c;
    }
    let mut body = if y < 0.6 { CREAM * 0.8 } else { RED * 0.85 };
    // Окна: широкая лента, внутри свет и пассажиры.
    let wl = (l - 0.04) / 0.16;
    if (0.47..0.6).contains(&y) && fract(wl) < 0.82 && wl > 0.0 && l < TRAM_LEN - 0.05 {
        body = WARM * 0.85;
        let seat = (wl.floor() as i32) * 7 + 3;
        if hash1(seat) > 0.55 {
            let cx = (wl.floor() + 0.45) * 0.16 + 0.04;
            let head = ((l - cx).powi(2) + (y - 0.53).powi(2)).sqrt() < 0.022;
            if head || (y > 0.555 && (l - cx).abs() < 0.035) {
                body = Rgb::hex(70, 50, 40);
            }
        }
    }
    // Двери: тёмные створки, открываются на остановке.
    for dl in [0.32, 1.02] {
        let half_w = 0.05;
        let open = p.doors * half_w;
        if (l - dl).abs() < half_w && y > 0.47 {
            body = if (l - dl).abs() < open {
                WARM * 0.7
            } else {
                Rgb::hex(60, 30, 30)
            };
        }
    }
    // Номер маршрута и фара спереди.
    if l < 0.05 && (0.43..0.47).contains(&y) {
        body = WARM;
    }
    if l < 0.03 && (0.68..0.72).contains(&y) {
        body = Rgb::hex(255, 250, 220);
    }
    // Снег на крыше.
    if y < TRAM_TOP + 0.01 {
        body = SNOW * 0.8;
    }
    if y > 0.76 {
        body = METAL;
    }
    body
}

fn snowfall(px: &Px, x: f32, y: f32, t: f32) -> (f32, Option<char>) {
    let mut best: (f32, Option<char>) = (0.0, None);
    for (i, &(cell, fall, depth, glyph)) in [(0.02, 0.08, 0.4, '.'), (0.045, 0.15, 1.0, '*')]
        .iter()
        .enumerate()
    {
        let drift = t * 0.03 * (0.5 + depth);
        let column = ((x - drift) / cell).floor() as i32;
        let sway = 0.4 * cell * (t * 0.9 + hash1(column * 3 + i as i32) * 6.0).sin();
        let (u, v) = ((x - drift - sway) / cell, (y - t * fall) / cell);
        let id = (u.floor() as i32).wrapping_mul(7919)
            ^ (v.floor() as i32).wrapping_mul(104_729)
            ^ i as i32;
        if hash1(id) > 0.12 {
            continue;
        }
        let (ox, oy) = (0.25 + 0.5 * hash1(id + 1), 0.25 + 0.5 * hash1(id + 2));
        let d = ((fract(u) - ox).powi(2) + (fract(v) - oy).powi(2)).sqrt() * cell;
        let r = (cell * 0.12).max(px.cell_w * 0.6);
        let k = (1.0 - sstep(r * 0.5, r, d)) * (0.5 + 0.5 * depth);
        if k > best.0 {
            best = (k, Some(glyph));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Tram;
        let mut f = Frame::new(60, 24, false);
        for i in 0..40 {
            s.render(&mut f, &Ctx::at(i as f32, 62.0));
            assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
        }
    }
}
