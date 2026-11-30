//! «Чёрная дыра»: одна огромная дыра во весь экран, гипнотически медленно.
//! Своя сцена asciikino. Всё по непрерывным часам, с `-r` бесконечно.
//!
//! Тень, фотонное кольцо и аккреционный диск берутся из «Слияния».
//! Фон (туманность и звёзды) искривлён гравитационной линзой: у края тени
//! он растягивается в кольцо. В диск по спирали падают потоки газа.
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{heat, intro_caption, intro_zoom};
use super::merger::{Hole as HoleShape, black_hole};
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;

const DURATION: f32 = 40.0;
const RS: f32 = 0.13;
const CY: f32 = 0.5;

const SPACE: Rgb = Rgb::hex(3, 3, 10);
const NEBULA_A: Rgb = Rgb::hex(60, 30, 110);
const NEBULA_B: Rgb = Rgb::hex(20, 60, 120);

struct Params {
    t: f32,
    hole: HoleShape,
}

pub struct Hole;

impl Scene for Hole {
    fn title(&self) -> &'static str {
        "Чёрная дыра"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        48.0
    }

    fn source(&self) -> &'static str {
        include_str!("hole.rs")
    }

    fn black_floor(&self) -> f32 {
        0.03
    }

    fn jitter(&self) -> f32 {
        0.25
    }

    fn zoom(&self, ctx: &Ctx) -> f32 {
        intro_zoom(ctx.t, DURATION)
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        intro_caption(
            ctx.t,
            DURATION,
            ctx.endless,
            "горизонт событий",
            "бесконечно · горизонт событий",
        )
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let c = ctx.clock;
        let p = Params {
            t: c,
            hole: HoleShape {
                x: 0.0,
                y: CY,
                r: RS,
                disk: 1.0,
                tilt: 0.2 + 0.03 * (c * std::f32::consts::TAU / 40.0).sin(),
                spin: c * 0.5,
            },
        };
        frame.shade(|px| shade(px, &p));
    }
}

/// Звёзды и туманность в точке источника (до искривления лучей).
fn background(sx: f32, sy: f32, t: f32, cell: f32) -> Rgb {
    let drift = t * 0.004;
    let neb = fbm(sx * 1.6 + drift, sy * 1.6, 5);
    let mut c =
        SPACE + mix(NEBULA_A, NEBULA_B, clamp01(sx * 0.6 + 0.5)) * (sstep(0.45, 0.85, neb) * 0.45);
    // Звёзды на сетке в координатах источника, поэтому линза их растягивает.
    let g = 0.018;
    let (u, v) = ((sx + drift) / g, sy / g);
    let id = (u.floor() as i32).wrapping_mul(7919) ^ (v.floor() as i32).wrapping_mul(104_729);
    if hash1(id) < 0.12 {
        let (ox, oy) = (0.3 + 0.4 * hash1(id + 1), 0.3 + 0.4 * hash1(id + 2));
        let d = ((fract(u) - ox).powi(2) + (fract(v) - oy).powi(2)).sqrt() * g;
        let b = 0.4 + 0.6 * hash1(id + 3);
        c += Rgb::hex(220, 225, 255) * (b * (1.0 - sstep(cell * 0.3, cell * 0.9, d)));
    }
    c
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);
    let (dx, dy) = (x, y - CY);
    let r2 = (dx * dx + dy * dy).max(1e-5);
    // Гравитационная линза: луч отклоняется тем сильнее, чем ближе к тени.
    let bend = 1.0 - (RS * 1.7).powi(2) / r2;
    let (sx, sy) = (dx * bend, dy * bend);
    let mut c = background(sx, sy, p.t, px.cell_w);
    // Кольцо Эйнштейна: свет фона собирается у края тени.
    let r = r2.sqrt();
    c += Rgb::hex(150, 140, 255) * (0.35 * (-((r - RS * 1.7).abs()) / 0.02).exp());

    // Потоки газа, падающие в диск по спирали.
    let (ex, ey) = (dx, dy / 0.25);
    let re = (ex * ex + ey * ey).sqrt();
    if re > RS * 3.5 && re < RS * 9.0 {
        let ang = ey.atan2(ex);
        let spiral = (ang * 2.0 + re.ln() * 5.0 - p.t * 0.4).sin();
        let k = sstep(0.75, 1.0, spiral) * (1.0 - sstep(RS * 5.0, RS * 9.0, re));
        c += heat(0.45) * (k * 0.35 * (0.6 + 0.4 * noise(ang * 6.0, re * 10.0)));
    }

    c = black_hole(c, x, y, &p.hole, p.t);
    Shade::color(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Hole;
        let mut f = Frame::new(60, 24, false);
        for i in 0..40 {
            s.render(&mut f, &Ctx::at(i as f32, 48.0));
            assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
        }
    }
}
