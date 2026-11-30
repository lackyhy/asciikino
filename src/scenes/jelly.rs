//! «Медузы»: светящиеся медузы медленно всплывают в тёмной воде.
//! Своя сцена asciikino. Всё по непрерывным часам, с `-r` бесконечно.
//!
//! У каждой купол, который сжимается и разжимается (на сжатии медуза
//! толкается вверх), светящийся край и щупальца, по которым бежит волна.
//! Сверху пробиваются лучи света, в воде плавает «морской снег».
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{intro_caption, intro_zoom, stroke};
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;
use std::f32::consts::PI;

const DURATION: f32 = 40.0;
const COUNT: i32 = 6;

const DEEP: Rgb = Rgb::hex(0, 4, 14);
const SHALLOW: Rgb = Rgb::hex(10, 50, 80);
const RAY: Rgb = Rgb::hex(60, 140, 170);
const COLORS: [Rgb; 4] = [
    Rgb::hex(90, 220, 255),
    Rgb::hex(255, 110, 200),
    Rgb::hex(170, 120, 255),
    Rgb::hex(255, 190, 110),
];

/// Медуза в этом кадре: центр купола, размер, сжатие, цвет, щупальца.
struct Jelly {
    c: (f32, f32),
    size: f32,
    squeeze: f32,
    color: Rgb,
    dim: f32,
    tentacles: Vec<Vec<(f32, f32)>>,
    lo: (f32, f32),
    hi: (f32, f32),
}

struct Params {
    t: f32,
    jellies: Vec<Jelly>,
}

pub struct Jellyfish;

impl Scene for Jellyfish {
    fn title(&self) -> &'static str {
        "Медузы"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        52.0
    }

    fn source(&self) -> &'static str {
        include_str!("jelly.rs")
    }

    fn black_floor(&self) -> f32 {
        0.03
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
            "медузы",
            "бесконечно · медузы",
        )
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let t = ctx.clock;
        let half = frame.aspect() * 0.5;
        let jellies = (0..COUNT).map(|i| build(i, t, half)).collect();
        let p = Params { t, jellies };
        frame.shade(|px| shade(px, &p));
    }
}

fn build(i: i32, t: f32, half: f32) -> Jelly {
    let depth = hash1(i * 7);
    let size = 0.06 + 0.08 * depth;
    let period = 2.2 + 1.2 * hash1(i * 7 + 1);
    let phase = (t / period + hash1(i * 7 + 2)).fract();
    // Сжатие короткое и резкое, расслабление долгое.
    let squeeze = if phase < 0.25 {
        (phase / 0.25 * PI).sin()
    } else {
        0.0
    };
    // Всплывает рывками и по кругу возвращается снизу.
    let rise = 0.025 + 0.02 * depth;
    let travel = t * rise + 0.012 * (t / period).floor() + hash1(i * 7 + 3) * 1.6;
    let y = 1.25 - travel.rem_euclid(1.6);
    let x = (hash1(i * 7 + 4) - 0.5) * 1.7 * half + 0.05 * (t * 0.2 + i as f32).sin();
    let color = COLORS[i as usize % COLORS.len()];

    // Щупальца: свисают из-под купола, по ним бежит волна.
    let mut tentacles = Vec::new();
    for k in 0..7 {
        let ox = (k as f32 / 6.0 - 0.5) * size * 1.4 * (1.0 - 0.25 * squeeze);
        let mut pts = vec![(x + ox, y + size * 0.15)];
        let len = size * (2.2 + 1.2 * hash1(i * 31 + k));
        for j in 1..=10 {
            let s = j as f32 / 10.0;
            let wave = 0.25 * size * s * (t * 1.8 - s * 6.0 + k as f32 * 1.3).sin();
            pts.push((x + ox * (1.0 - 0.3 * s) + wave, y + size * 0.15 + len * s));
        }
        tentacles.push(pts);
    }
    let reach = size * 1.4;
    Jelly {
        c: (x, y),
        size,
        squeeze,
        color,
        dim: 0.45 + 0.55 * depth,
        tentacles,
        lo: (x - reach, y - size * 1.2),
        hi: (x + reach, y + size * 4.0),
    }
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);
    let mut c = mix(SHALLOW, DEEP, sstep(0.0, 0.9, y));
    // Лучи света сверху: медленно перемещаются.
    let rays = (0.5 + 0.5 * (x * 7.0 + y * 1.5 + (p.t * 0.15).sin() * 2.0).sin()).powi(6)
        * (0.5 + 0.5 * (x * 3.1 - p.t * 0.05).sin());
    c += RAY * (rays * 0.35 * (1.0 - sstep(0.0, 0.75, y)));
    // Морской снег: редкие светлые частички плывут вниз.
    let h = hash2(
        px.col as i32 * 5 + 3,
        px.row as i32 * 3 + (p.t * 0.6) as i32,
    );
    if h < 0.004 {
        c += Rgb::hex(150, 190, 210) * 0.35;
    }

    let mut glyph = None;
    for j in &p.jellies {
        if x < j.lo.0 || x > j.hi.0 || y < j.lo.1 || y > j.hi.1 {
            continue;
        }
        let (dx, dy) = (x - j.c.0, y - j.c.1);
        // Купол: полуэллипс, при сжатии уже и выше.
        let w = j.size * (1.0 - 0.22 * j.squeeze);
        let h = j.size * 0.8 * (1.0 + 0.15 * j.squeeze);
        let e = (dx / w).powi(2) + (dy / h).powi(2);
        // Мягкое свечение вокруг купола, гаснет от края наружу.
        let glow = (4.0 * (1.0 - e.sqrt().max(1.0))).exp();
        c += j.color * (0.18 * j.dim * glow);
        if dy < h * 0.15 && e < 1.0 {
            // Полупрозрачный: светится по краю и узором внутри.
            let rim = sstep(0.55, 1.0, e);
            let pattern = 0.5 + 0.5 * (dy.atan2(dx) * 8.0).sin();
            let k = 0.25 + 0.75 * rim + 0.2 * pattern * (1.0 - rim);
            c += j.color * (k * j.dim * 0.9);
            if rim > 0.5 {
                glyph = Some(if dy < 0.0 { '(' } else { '~' });
            }
        }
        // Щупальца.
        for t in &j.tentacles {
            for (n, pair) in t.windows(2).enumerate() {
                let fade = 1.0 - n as f32 / t.len() as f32;
                let k = stroke(
                    x,
                    y,
                    pair[0],
                    pair[1],
                    (0.004 * fade + 0.001).max(px.cell_w * 0.45),
                );
                if k > 0.0 {
                    c += j.color * (k * j.dim * 0.7 * fade);
                    if k > 0.5 {
                        glyph = Some(
                            if (pair[1].0 - pair[0].0).abs() * 2.0 > (pair[1].1 - pair[0].1).abs() {
                                if pair[1].0 > pair[0].0 { '\\' } else { '/' }
                            } else {
                                '|'
                            },
                        );
                    }
                }
            }
        }
    }
    let mut s = Shade::color(c);
    s.glyph = glyph;
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Jellyfish;
        let mut f = Frame::new(60, 24, false);
        for i in 0..40 {
            s.render(&mut f, &Ctx::at(i as f32, 52.0));
            assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
        }
    }
}
