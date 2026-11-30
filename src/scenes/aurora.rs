//! «Сияние над озером»: северное сияние, горы и ели, всё отражается в тихой воде.
//! Своя сцена asciikino. Всё по непрерывным часам, с `-r` бесконечно.
//!
//! Сияние: несколько занавесей, снизу зелёные, кверху розовые, медленно
//! колышутся и меняют яркость. Вода отражает небо с лёгкой рябью.
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{intro_caption, intro_zoom, starfield, stroke};
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;

const DURATION: f32 = 36.0;
/// Линия берега: выше небо и горы, ниже вода.
const SHORE: f32 = 0.6;

const SKY_TOP: Rgb = Rgb::hex(4, 8, 22);
const SKY_LOW: Rgb = Rgb::hex(12, 30, 48);
const GREEN: Rgb = Rgb::hex(60, 255, 150);
const PINK: Rgb = Rgb::hex(220, 80, 200);
const MOUNTAIN: Rgb = Rgb::hex(14, 20, 32);
const SPRUCE: Rgb = Rgb::hex(4, 8, 10);

struct Params {
    t: f32,
    /// Падающая звезда: начало, конец, прогресс (вне 0..1 нет).
    meteor: ((f32, f32), (f32, f32), f32),
}

pub struct Aurora;

impl Scene for Aurora {
    fn title(&self) -> &'static str {
        "Сияние над озером"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        56.0
    }

    fn source(&self) -> &'static str {
        include_str!("aurora.rs")
    }

    fn black_floor(&self) -> f32 {
        0.025
    }

    fn jitter(&self) -> f32 {
        0.2
    }

    fn zoom(&self, ctx: &Ctx) -> f32 {
        intro_zoom(ctx.t, DURATION)
    }

    fn zoom_center(&self, _ctx: &Ctx) -> (f32, f32) {
        (0.5, 0.35)
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        intro_caption(
            ctx.t,
            DURATION,
            ctx.endless,
            "северное сияние",
            "бесконечно · северное сияние",
        )
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let c = ctx.clock;
        let half = frame.aspect() * 0.5;
        // Падающая звезда раз в 13 секунд, каждый раз в новом месте.
        let n = (c / 13.0).floor() as i32;
        let k = (c.rem_euclid(13.0) - 6.0) / 0.8;
        let a = (
            (hash1(n * 3) - 0.5) * 1.6 * half,
            0.05 + 0.15 * hash1(n * 3 + 1),
        );
        let dir = if hash1(n * 3 + 2) > 0.5 { 1.0 } else { -1.0 };
        let p = Params {
            t: c,
            meteor: (a, (a.0 + dir * 0.35, a.1 + 0.15), k),
        };
        frame.shade(|px| shade(px, &p));
    }
}

/// Небо с сиянием, звёздами и горами (без воды): используется и для отражения.
fn sky(x: f32, y: f32, px: &Px, p: &Params, stars: bool) -> Rgb {
    let g = clamp01(y / SHORE);
    let mut c = mix(SKY_TOP, SKY_LOW, sstep(0.0, 1.0, g));
    if stars {
        c += starfield(px, p.t, 0.03) * (1.0 - g * 0.7);
    }

    // Занавеси сияния: у каждой своя линия основания, складки и яркость.
    for i in 0..3 {
        let fi = i as f32;
        let base = 0.36
            + 0.05 * fi
            + 0.05 * (x * (1.3 + 0.4 * fi) + p.t * (0.08 + 0.03 * fi) + fi * 2.0).sin()
            + 0.02 * (x * 4.1 - p.t * 0.2 + fi).sin();
        let up = base - y;
        if up < -0.02 {
            continue;
        }
        let folds = 0.55
            + 0.45 * (x * (6.0 + 2.0 * fi) + (x * 13.0 + p.t * 0.5).sin() * 0.7 - p.t * 0.25).sin();
        let rays = 0.6 + 0.4 * noise(x * 40.0 + p.t * 0.3 + fi * 9.0, fi);
        let breathe = 0.6 + 0.4 * (p.t * 0.3 + fi * 2.1).sin();
        let height = 0.16 + 0.06 * fi;
        let k = sstep(-0.02, 0.01, up) * (-up.max(0.0) / height).exp() * folds * rays * breathe;
        let col = mix(GREEN, PINK, sstep(0.04, height * 1.6, up));
        c += col * (k * (0.7 - 0.15 * fi));
    }

    // Падающая звезда.
    let (a, b, k) = p.meteor;
    if (0.0..1.0).contains(&k) {
        let head = (lerp(a.0, b.0, k), lerp(a.1, b.1, k));
        let tail = (
            lerp(a.0, b.0, (k - 0.35).max(0.0)),
            lerp(a.1, b.1, (k - 0.35).max(0.0)),
        );
        c += Rgb::WHITE * (stroke(x, y, tail, head, 0.003) * (1.0 - k).sqrt());
    }

    // Горы вдали, к основанию синеют в дымке.
    let ridge = SHORE
        - 0.05
        - 0.09 * (0.5 + 0.5 * (x * 2.2 + 1.0).sin()).powi(2)
        - 0.04 * (0.5 + 0.5 * (x * 5.3).sin()).powi(3);
    if y > ridge {
        c = mix(MOUNTAIN, SKY_LOW, sstep(ridge, SHORE, y) * 0.5);
        // Снег на вершинах ловит свет сияния.
        if y < ridge + 0.012 {
            c += GREEN * 0.08;
        }
    }
    // Ели на берегу.
    let u = x / 0.035;
    let f = fract(u) - 0.5;
    let h = 0.03 + 0.06 * hash1(u.floor() as i32 * 5 + 1);
    if y > SHORE - h + f.abs() * h * 2.4 && y <= SHORE {
        c = SPRUCE;
    }
    c
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);
    if y <= SHORE {
        return Shade::color(sky(x, y, px, p, true));
    }
    // Вода: зеркало с рябью, темнее неба, к берегу ярче.
    let depth = y - SHORE;
    let ripple = 0.004 * (y * 90.0 - p.t * 1.5).sin() * (0.3 + depth * 4.0)
        + 0.003 * noise(x * 30.0, y * 60.0 - p.t);
    let ry = SHORE - depth * 1.1 + ripple * 0.5;
    let mut c = sky(x + ripple, ry, px, p, false) * (0.55 - 0.2 * depth);
    // Блики звёзд на воде: короткие черточки.
    let h = hash2(px.col as i32 * 3, px.row as i32 * 7 + 1);
    if h < 0.01 * (1.0 - depth) {
        c += Rgb::hex(180, 200, 255) * (0.3 * (0.5 + 0.5 * (p.t * 3.0 + h * 500.0).sin()));
    }
    Shade::color(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Aurora;
        let mut f = Frame::new(60, 24, false);
        for i in 0..36 {
            s.render(&mut f, &Ctx::at(i as f32, 56.0));
            assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
        }
    }
}
