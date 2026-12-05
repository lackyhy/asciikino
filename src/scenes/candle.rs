//! «Свеча»: спичка зажигает свечу, свеча горит, падает, и огонь растекается по полу.
//! По мотивам ролика @buildmeri, написано заново.
//!
//! Таймлайн (12.5 секунды, зациклено):
//!    0.0 –  1.3  темнота, в ней едва видна незажжённая свеча
//!    1.3 –  1.6  слева чиркает спичка: искра
//!    1.6 –  3.2  огонёк спички плывёт к фитилю
//!    3.2 –  4.2  фитиль загорается, свеча освещается сверху вниз
//!    4.2 –  9.2  свеча горит, пламя растёт и колышется
//!    8.6 –  9.3  свеча падает вправо
//!    9.3         удар: вспышка и кольцо
//!    9.3 – 12.5  огонь растекается полосой, вверх летят искры и дым
//!
//! С флагом `-r` свеча просто горит бесконечно.
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{heat, rotate};
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;

const DURATION: f32 = 12.5;
const FLOOR: f32 = 0.88;
const CANDLE_X: f32 = -0.12;
const CANDLE_W: f32 = 0.1;
const CANDLE_H: f32 = 0.42;
const FALL: f32 = 8.6;
const IMPACT: f32 = 9.3;
/// Линия, по которой растекается огонь после падения.
const FIRE_LINE: f32 = 0.74;

const WAX: Rgb = Rgb::hex(255, 176, 110);

struct Params {
    t: f32,
    /// Огонёк спички: где и насколько ярок.
    match_flame: Option<((f32, f32), f32)>,
    /// Искра от чирка спички.
    strike: f32,
    /// Горит ли фитиль (0..1) и высота пламени.
    lit: f32,
    flame_h: f32,
    /// Угол наклона свечи (падение), радианы.
    tilt: f32,
    /// Огонь на полу: ширина полосы и вспышка удара.
    floor_fire: f32,
    flash: f32,
}

pub struct Candle;

impl Scene for Candle {
    fn title(&self) -> &'static str {
        "Свеча"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        72.0
    }

    fn source(&self) -> &'static str {
        include_str!("candle.rs")
    }

    fn black_floor(&self) -> f32 {
        0.02
    }

    fn jitter(&self) -> f32 {
        0.3
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        if ctx.endless {
            return "бесконечно · свеча горит";
        }
        match ctx.t {
            t if t < 1.3 => "темнота",
            t if t < 3.2 => "спичка",
            t if t < FALL => "свеча горит",
            t if t < IMPACT => "падает",
            _ => "пожар",
        }
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let t = ctx.t;
        let p = if ctx.endless {
            Params {
                t: ctx.clock,
                match_flame: None,
                strike: 0.0,
                lit: 1.0,
                flame_h: 0.17,
                tilt: 0.0,
                floor_fire: 0.0,
                flash: 0.0,
            }
        } else {
            let wick = (CANDLE_X, FLOOR - CANDLE_H - 0.01);
            // Спичка: загорается слева внизу и плывёт к фитилю.
            let match_flame = if (1.4..3.6).contains(&t) {
                let k = sstep(1.7, 3.1, t);
                let start = (CANDLE_X - 0.42, 0.6);
                let pos = (
                    lerp(start.0, wick.0 - 0.02, k),
                    lerp(start.1, wick.1 - 0.02, k) - 0.04 * (k * std::f32::consts::PI).sin(),
                );
                Some((pos, sstep(1.4, 1.6, t) * (1.0 - sstep(3.3, 3.6, t))))
            } else {
                None
            };
            Params {
                t,
                match_flame,
                strike: (-((t - 1.35).abs()) / 0.06).exp(),
                lit: sstep(3.1, 3.5, t),
                flame_h: lerp(0.08, 0.17, sstep(3.5, 8.0, t)),
                tilt: 1.45 * sstep(FALL, IMPACT - 0.05, t).powi(2),
                floor_fire: sstep(IMPACT, 10.1, t),
                flash: if t >= IMPACT - 0.05 {
                    (-(t - IMPACT).max(0.0) / 0.25).exp()
                } else {
                    0.0
                },
            }
        };
        frame.shade(|px| shade(px, &p));
    }
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);
    let mut c = Rgb::BLACK;
    let mut glow_total = 0.0;

    // Свеча в своей системе координат: поворачивается вокруг нижнего правого угла.
    let pivot = (CANDLE_X + CANDLE_W, FLOOR);
    let (lx, ly) = rotate(x - pivot.0, y - pivot.1, -p.tilt);
    let (cx, cy) = (lx + CANDLE_W, ly); // cx: от центра свечи, cy: от пола вверх отрицательно
    let top = -CANDLE_H;
    let wick = rotate(-CANDLE_W, top - 0.012, p.tilt);
    let wick = (pivot.0 + wick.0, pivot.1 + wick.1);

    // Пламя фитиля: колышущаяся капля над фитилём.
    let mut flame_k = 0.0;
    if p.lit > 0.0 && p.floor_fire < 0.5 {
        let (fx, fy) = (x - wick.0, wick.1 - y);
        let h = p.flame_h * (0.9 + 0.15 * noise(p.t * 4.0, 1.0));
        let v = fy / h;
        if (-0.15..1.1).contains(&v) {
            let sway = 0.012 * v * v * (p.t * 5.0 + v * 3.0).sin();
            let w = 0.045 * (1.0 - v).max(0.0).powf(0.7) * (v * 4.0 + 0.6).min(1.0);
            let k = 1.0 - sstep(w * 0.4, w + 0.002, (fx - sway).abs());
            flame_k = k * p.lit;
            if flame_k > 0.0 {
                let temp = clamp01(1.0 - v * 0.9) * (1.0 - (fx - sway).abs() / (w + 1e-3));
                c = mix(c, heat(0.35 + 0.65 * temp), flame_k);
            }
        }
        let dw = ((x - wick.0).powi(2) + (y - wick.1 + p.flame_h * 0.4).powi(2)).sqrt();
        glow_total += p.lit
            * (0.5 * (-dw / 0.07).exp() + 0.08 * (-dw / 0.18).exp())
            * (0.85 + 0.15 * (p.t * 9.0).sin());
    }

    // Тело свечи: столбик воска, освещён сверху; до поджига едва видно.
    // После падения свеча скрывается в огне.
    let gone = p.floor_fire > 0.05;
    if !gone && cx.abs() < CANDLE_W && cy < 0.0 && cy > top && flame_k < 0.3 {
        let from_top = (cy - top) / CANDLE_H;
        // Свет от пламени сверху, книзу свеча уходит в темноту.
        let ambient = 0.015 + p.lit * (0.45 * (1.0 - from_top).powf(2.2) + 0.04);
        let edge = 1.0 - 0.4 * (cx.abs() / CANDLE_W).powi(2);
        let mut col = WAX * (ambient * edge);
        // Яркая кромка вверху (растаявший воск) и подтёки.
        if from_top < 0.1 {
            col = mix(WAX, Rgb::hex(255, 240, 210), 0.5) * (0.03 + 0.95 * p.lit);
        }
        let drip = hash1((cx / 0.012).floor() as i32 + 50);
        if from_top < 0.12 + 0.25 * drip * drip && drip > 0.6 {
            col = WAX * (0.02 + 0.55 * p.lit);
        }
        c = col;
    }
    // Фитиль.
    if !gone && (x - wick.0).abs() < 0.004 && (y - (wick.1 + 0.006)).abs() < 0.012 && flame_k < 0.5
    {
        c = Rgb::hex(30, 20, 16);
    }

    // Спичка: искра при чирке и маленький огонёк.
    if let Some(((mx, my), on)) = p.match_flame {
        let (fx, fy) = (x - mx, my - y);
        let v = fy / 0.06;
        if (-0.2..1.0).contains(&v) {
            let w = 0.018 * (1.0 - v).max(0.0).powf(0.6) * (v * 4.0 + 0.8).min(1.0);
            let k = (1.0 - sstep(w * 0.4, w + 0.002, fx.abs())) * on;
            c = mix(c, heat(0.4 + 0.5 * (1.0 - v)), k);
        }
        let d = (fx * fx + (fy - 0.02).powi(2)).sqrt();
        glow_total += on * 0.35 * (-d / 0.07).exp();
        // Палочка спички вниз-влево.
        let stick = super::common::stroke(x, y, (mx, my + 0.01), (mx - 0.05, my + 0.12), 0.004);
        c = mix(c, Rgb::hex(70, 50, 30) * (0.3 + on), stick * on);
    }
    let strike_pos = (CANDLE_X - 0.42, 0.6);
    let ds = ((x - strike_pos.0).powi(2) + (y - strike_pos.1).powi(2)).sqrt();
    c += heat(0.9) * (p.strike * 1.4 * (-ds / 0.02).exp());

    // Огонь после падения: раскалённая белая полоса, над ней языки пламени,
    // под ней тусклый отсвет.
    if p.floor_fire > 0.0 || p.flash > 0.0 {
        let impact = (CANDLE_X + CANDLE_W + CANDLE_H * 0.55, FIRE_LINE);
        let reach = 0.1 + 1.5 * p.floor_fire;
        let dx = (x - impact.0).abs();
        let spread = 1.0 - sstep(reach * 0.75, reach, dx);
        let line = (-((y - FIRE_LINE).abs()) / 0.01).exp() * spread;
        c += Rgb::hex(255, 240, 215) * (line * 1.2);
        let up = FIRE_LINE - y;
        if up > 0.0 {
            let n = fbm(x * 14.0, y * 9.0 + p.t * 3.0, 3);
            // Холм огня: выше всего над местом падения.
            let mound = 1.0 + 1.6 * (-dx / 0.3).exp();
            let height = (0.05 + 0.13 * n) * spread * mound;
            let k = sstep(0.0, 0.35, 1.0 - up / height.max(1e-3)) * f32::from(up < height);
            c = mix(
                c,
                heat(0.3 + 0.5 * (1.0 - up / height.max(1e-3))) * 0.75,
                k * 0.85,
            );
            // Дым: тусклые точки уходят высоко вверх.
            let smoke = fbm(x * 6.0, y * 4.0 + p.t * 0.8, 3);
            c += Rgb::hex(70, 50, 40)
                * (spread * sstep(0.55, 0.8, smoke) * (1.0 - sstep(0.0, 0.45, up)) * 0.6);
        } else {
            // Отсвет ниже полосы.
            c += heat(0.35) * (0.25 * spread * (-(-up) / 0.08).exp());
        }
        glow_total += 0.3 * spread * (-((y - FIRE_LINE).abs()) / 0.12).exp();
        // Вспышка удара: кольцо расходится от точки падения.
        let r = ((x - impact.0).powi(2) + ((y - impact.1) * 1.6).powi(2)).sqrt();
        let ring_r = 0.05 + 0.45 * (1.0 - p.flash);
        c += heat(0.7) * (p.flash * 0.7 * (-((r - ring_r).abs()) / 0.02).exp());
        c += heat(0.7) * (p.flash * 0.5 * (-r / 0.12).exp());
    }

    // Искры: летят вверх от пламени или от пожара.
    let mut spark: f32 = 0.0;
    if p.lit > 0.5 || p.floor_fire > 0.0 {
        let base = if p.floor_fire > 0.0 {
            FIRE_LINE - 0.04
        } else {
            wick.1 - p.flame_h
        };
        let span = if p.floor_fire > 0.0 {
            1.2 * p.floor_fire
        } else {
            0.02
        };
        let cx0 = if p.floor_fire > 0.0 {
            CANDLE_X + CANDLE_W + CANDLE_H * 0.55
        } else {
            wick.0
        };
        let count = if p.floor_fire > 0.0 { 70 } else { 6 };
        for i in 0..count {
            let period = 1.5 + 2.0 * hash1(i * 3);
            let k = fract(p.t / period + hash1(i * 3 + 1));
            // Искры гуще над местом падения: разброс по колоколу.
            let off = (hash1(i * 3 + 2) - 0.5) * (hash1(i * 7 + 5) + 0.2);
            let sx = cx0 + off * 2.0 * span + 0.03 * k * (p.t * 3.0 + i as f32).sin();
            let sy = base - k * (0.15 + 0.55 * f32::from(p.floor_fire > 0.0));
            let d = ((x - sx).powi(2) + (y - sy).powi(2)).sqrt();
            spark = spark.max((1.0 - k) * (-d / 0.0032).exp());
        }
    }
    c += heat(0.85) * (spark * 1.5);

    // Тёплый свет на всём вокруг (в темноте почти невидим).
    c += heat(0.35) * (glow_total * 0.2);

    let mut s = Shade::color(c);
    if spark > 0.4 {
        s.glyph = Some('*');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Candle;
        let mut f = Frame::new(60, 24, false);
        for i in 0..50 {
            s.render(&mut f, &Ctx::at(i as f32 * DURATION / 50.0, 72.0));
            assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
        }
    }
}
