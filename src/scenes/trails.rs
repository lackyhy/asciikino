//! «Звёздные следы»: звёзды кружат вокруг Полярной и оставляют дуги,
//! как на снимке с длинной выдержкой. Внизу холм и светящаяся палатка.
//! Своя сцена asciikino. Всё по непрерывным часам, с `-r` бесконечно.
//!
//! Небо разбито на кольца вокруг полюса; в каждом кольце несколько звёзд,
//! у каждой свой угол, цвет и длина следа. Клетка проверяет только своё кольцо.
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{intro_caption, intro_zoom};
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;
use std::f32::consts::TAU;

const DURATION: f32 = 40.0;
/// Ширина кольца.
const RING: f32 = 0.0075;
/// Скорость вращения неба, рад/с (ускорено в тысячи раз).
const SPIN: f32 = 0.035;

const SKY_TOP: Rgb = Rgb::hex(4, 6, 18);
const SKY_LOW: Rgb = Rgb::hex(20, 26, 52);
const HILL: Rgb = Rgb::hex(6, 8, 12);
const TENT: Rgb = Rgb::hex(255, 160, 70);

const STAR_COLORS: [Rgb; 4] = [
    Rgb::hex(200, 220, 255),
    Rgb::hex(255, 255, 255),
    Rgb::hex(255, 210, 160),
    Rgb::hex(160, 190, 255),
];

struct Params {
    t: f32,
    pole: (f32, f32),
}

pub struct Trails;

impl Scene for Trails {
    fn title(&self) -> &'static str {
        "Звёздные следы"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        50.0
    }

    fn source(&self) -> &'static str {
        include_str!("trails.rs")
    }

    fn black_floor(&self) -> f32 {
        0.03
    }

    fn jitter(&self) -> f32 {
        0.12
    }

    fn zoom(&self, ctx: &Ctx) -> f32 {
        intro_zoom(ctx.t, DURATION)
    }

    fn zoom_center(&self, _ctx: &Ctx) -> (f32, f32) {
        (0.6, 0.15)
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        intro_caption(
            ctx.t,
            DURATION,
            ctx.endless,
            "звёздные следы",
            "бесконечно · звёздные следы",
        )
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let p = Params {
            t: ctx.clock,
            pole: (frame.aspect() * 0.1, 0.16),
        };
        frame.shade(|px| shade(px, &p));
    }
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);
    let mut c = mix(SKY_TOP, SKY_LOW, sstep(0.0, 0.8, y));

    // Следы звёзд.
    let (dx, dy) = (x - p.pole.0, y - p.pole.1);
    let r = (dx * dx + dy * dy).sqrt();
    let a = dy.atan2(dx);
    let ring = (r / RING).floor() as i32;
    let mut glyph = None;
    for j in 0..3 {
        let id = ring * 17 + j;
        if hash1(id) > 0.55 {
            continue;
        }
        let sr = (ring as f32 + 0.3 + 0.4 * hash1(id + 1)) * RING;
        let start = hash1(id + 2) * TAU;
        let head = start + p.t * SPIN;
        let len = 0.5 + 1.4 * hash1(id + 3);
        // Сколько угла позади головы до этой точки.
        let behind = (head - a).rem_euclid(TAU);
        if behind > len {
            continue;
        }
        let w = (px.cell_h * 0.55).max(0.0025);
        let radial = 1.0 - sstep(w * 0.5, w, (r - sr).abs());
        if radial <= 0.0 {
            continue;
        }
        let along = 1.0 - behind / len;
        let bright = 0.3 + 0.7 * hash1(id + 4).powi(2);
        let col = STAR_COLORS[(hash1(id + 5) * 4.0) as usize % 4];
        c += col * (radial * bright * (0.25 + 0.75 * along.powf(0.6)) * 0.9);
        if radial > 0.5 {
            glyph = Some(if behind < 0.03 { '*' } else { trail_glyph(a) });
        }
    }
    // Сама Полярная звезда.
    c += Rgb::WHITE * (1.2 * (-r / 0.005).exp());

    // Холм и палатка.
    let hill = 0.78 - 0.08 * (-(x + 0.3).powi(2) / 0.4).exp() + 0.02 * (x * 3.0).sin();
    if y > hill {
        c = HILL;
        glyph = None;
    }
    let (tx, ty) = (-0.3, hill_at(-0.3));
    let (u, v) = (x - tx, ty - y);
    if v > -0.005 && v < 0.07 && u.abs() < 0.06 * (1.0 - v / 0.07) {
        c = TENT * (0.55 + 0.4 * (1.0 - v / 0.07));
        if u.abs() < 0.006 && v < 0.04 {
            c = TENT * 1.2;
        }
    }
    let d = (u.powi(2) + (v - 0.02).powi(2)).sqrt();
    c += TENT * (0.25 * (-d / 0.08).exp());

    let mut s = Shade::color(c);
    s.glyph = glyph;
    s
}

fn hill_at(x: f32) -> f32 {
    0.78 - 0.08 * (-(x + 0.3).powi(2) / 0.4).exp() + 0.02 * (x * 3.0).sin()
}

/// Символ дуги по касательной: дуга перпендикулярна радиусу.
fn trail_glyph(a: f32) -> char {
    use std::f32::consts::PI;
    // Касательная к окружности: угол a + 90°; клетка вдвое выше ширины.
    let (tx, ty) = (-a.sin(), a.cos() * 0.5);
    match ty.atan2(tx).rem_euclid(PI) {
        k if !(PI / 8.0..PI * 7.0 / 8.0).contains(&k) => '-',
        k if k < PI * 3.0 / 8.0 => '\\',
        k if k < PI * 5.0 / 8.0 => '|',
        _ => '/',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Trails;
        let mut f = Frame::new(60, 24, false);
        for i in 0..40 {
            s.render(&mut f, &Ctx::at(i as f32, 50.0));
            assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
        }
    }
}
