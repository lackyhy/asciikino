//! «Сверхновая»: звезда раздувается в красного гиганта, коллапсирует и взрывается.
//! Рисуется символами собственного исходного кода (этого самого файла).
//!
//! Таймлайн (25 секунд, зациклено):
//!    0.0 –  1.5  из темноты загорается маленькая звезда
//!    1.5 – 10.0  звезда раздувается: кипящая поверхность, огненные языки по спирали
//!   10.0 – 11.2  нестабильность: мерцание, острые лучи
//!   11.2 – 11.7  коллапс ядра
//!   11.8         взрыв
//!   11.8 – 19.0  радужная оболочка из волокон летит наружу, в центре пульсар и его луч
//!   19.0 – 23.0  камера отъезжает, оболочка тускнеет
//!   23.0 – 25.0  остаётся только пульсирующая нейтронная звезда среди звёзд
//!
//! С флагом `-r` показывается вечный остаток: радужная оболочка дышит и переливается,
//! пульсар крутит луч, без начала и конца.
//!
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{heat, hue, rotate, starfield};
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::glyphs::GlyphMode;
use crate::engine::math::*;

const DURATION: f32 = 25.0;
const BANG: f32 = 11.8;

const SPACE: Rgb = Rgb::hex(4, 4, 10);
const PLUME: Rgb = Rgb::hex(200, 56, 30);
const BEAM: Rgb = Rgb::hex(225, 235, 255);
const NEUTRON: Rgb = Rgb::hex(200, 220, 255);

#[derive(Clone, Copy)]
struct Params {
    t: f32,
    fade: f32,
    /// Радиус звезды (до взрыва).
    star: f32,
    /// 0..1: нестабильность перед коллапсом.
    unstable: f32,
    /// Вспышка взрыва.
    flash: f32,
    /// Радиус ударной волны (после взрыва).
    shell: f32,
    /// Яркость оболочки.
    shell_glow: f32,
    /// Камера: во сколько раз «отъехали».
    zoom_out: f32,
    /// Угол луча пульсара.
    beam: f32,
    pulse: f32,
}

pub struct Supernova;

impl Scene for Supernova {
    fn title(&self) -> &'static str {
        "Сверхновая"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        84.0
    }

    fn source(&self) -> &'static str {
        include_str!("supernova.rs")
    }

    fn glyph_mode(&self) -> GlyphMode {
        GlyphMode::Source
    }

    fn black_floor(&self) -> f32 {
        0.03
    }

    fn jitter(&self) -> f32 {
        0.3
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        if ctx.endless {
            return "бесконечно · остаток и пульсар";
        }
        match ctx.t {
            t if t < 1.5 => "звезда",
            t if t < 10.0 => "красный гигант",
            t if t < 11.2 => "нестабильность",
            t if t < BANG => "коллапс ядра",
            t if t < 19.0 => "взрыв",
            t if t < 23.0 => "остаток",
            _ => "пульсар",
        }
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        if ctx.endless {
            // Без начала и конца: вечный остаток взрыва. Оболочка не разлетается,
            // а «дышит» и переливается, пульсар крутит свой луч.
            use std::f32::consts::TAU;
            let since = 2.0 + ctx.clock;
            let p = Params {
                t: BANG + since,
                fade: 1.0,
                star: 0.0,
                unstable: 0.0,
                flash: 0.0,
                shell: 0.78 + 0.035 * (ctx.clock * TAU / 17.0).sin(),
                shell_glow: 1.0,
                zoom_out: 1.25,
                beam: 0.1 + since * 0.33,
                pulse: ctx.pulse(),
            };
            frame.shade(|px| shade(px, &p));
            return;
        }
        let t = ctx.t;
        let grow = sstep(1.0, 10.5, t).powf(0.8);
        let collapse = sstep(11.2, 11.7, t);
        let since = (t - BANG).max(0.0);
        let p = Params {
            t,
            fade: sstep(0.0, 1.2, t) * (1.0 - sstep(24.3, 25.0, t)),
            star: (0.025 + 0.31 * grow) * (1.0 - 0.95 * collapse),
            unstable: sstep(10.0, 11.2, t) * (1.0 - collapse),
            flash: if t >= BANG - 0.1 {
                sstep(BANG - 0.1, BANG, t) * (-since / 0.5).exp()
            } else {
                0.0
            },
            shell: 0.05 + 0.85 * (1.0 - (-since / 2.6).exp()) + 0.05 * since,
            shell_glow: if t < BANG {
                0.0
            } else {
                sstep(BANG, BANG + 0.4, t) * (1.0 - sstep(19.5, 23.0, t))
            },
            zoom_out: 1.0 + 2.2 * sstep(18.5, 22.5, t),
            beam: 0.1 + since * 0.33,
            pulse: ctx.pulse(),
        };
        frame.shade(|px| shade(px, &p));
    }
}

fn shade(px: &Px, p: &Params) -> Shade {
    // Камера отъезжает: всё, кроме звёзд, становится меньше.
    let (x, y) = (px.x * p.zoom_out, (px.y - 0.5) * p.zoom_out);
    let r = (x * x + y * y).sqrt();
    let ang = y.atan2(x);

    let mut c = SPACE + starfield(px, p.t, 0.025);
    if p.t < BANG {
        c += star(r, ang, p);
    } else {
        c += remnant(x, y, r, ang, p);
    }
    c = mix(c, Rgb::WHITE, clamp01(p.flash));
    Shade::color(c * p.fade)
}

/// Звезда до взрыва: кипящий диск и огненные языки, закрученные по спирали.
fn star(r: f32, ang: f32, p: &Params) -> Rgb {
    let rs = p.star.max(1e-3);
    let q = r / rs;
    let t = p.t;
    let mut c = Rgb::BLACK;

    // Поверхность: конвекция и потемнение к краю.
    if q < 1.0 {
        let boil = fbm(
            ang.cos() * 3.0 * q + t * 0.3,
            ang.sin() * 3.0 * q - t * 0.2,
            4,
        );
        let limb = (1.0 - q * q).sqrt();
        let temp = 0.45 + 0.45 * limb + 0.25 * (boil - 0.5) + 0.15 * p.unstable * (t * 30.0).sin();
        c += heat(temp) * (0.6 + 0.5 * limb);
    }

    // Языки пламени: вне диска, закручены, тянутся наружу.
    let twist = ang + q * 1.6 - t * 0.15;
    let flame = fbm(twist.cos() * 2.5 + q * 1.5, twist.sin() * 2.5 - t * 0.25, 4);
    let reach = sstep(0.5, 0.78, flame) * (-(q - 1.0).max(0.0) / 0.35).exp();
    let corona = (-(q - 1.0).max(0.0) / 0.12).exp() * 0.5;
    c += (PLUME * reach + heat(0.55) * corona) * sstep(0.9, 1.0, q) * (0.8 + 0.4 * p.unstable);

    // Перед коллапсом: острые лучи.
    if p.unstable > 0.0 {
        let spikes = (ang * 7.0 + (ang * 3.0).sin() * 2.0).sin().abs().powi(40);
        c += heat(0.85) * (spikes * p.unstable * (-(q - 1.0).max(0.0) / 1.2).exp() * 0.9);
    }
    c
}

/// После взрыва: волокнистая радужная оболочка, нейтронная звезда и луч пульсара.
fn remnant(x: f32, y: f32, r: f32, ang: f32, p: &Params) -> Rgb {
    let since = p.t - BANG;
    let s = p.shell;
    let mut c = Rgb::BLACK;

    // Оболочка: толстый слой, к внешнему краю ярче, изнутри тёмная полость.
    let body = sstep(0.42 * s, 0.9 * s, r) * (1.0 - sstep(0.97 * s, 1.03 * s, r));
    if body > 0.0 {
        // Волокна: радиальные волнистые нити, у каждой свой цвет.
        let wob = (r / s * 18.0 - since * 2.0).sin() * 0.25 + noise(ang * 5.0, r * 6.0) * 0.6;
        let threads = (ang * 46.0 + wob * 3.0).sin().abs().powi(6);
        let clumps = fbm(ang.cos() * 4.0 + r * 3.0, ang.sin() * 4.0 - r * 3.0, 3);
        let tint = hue(ang / std::f32::consts::TAU + r * 0.6 + 0.08 * since);
        let tint = mix(tint, Rgb::hex(230, 120, 255), 0.25);
        let rim = 1.0 + 1.2 * sstep(0.85 * s, s, r);
        c += tint * (body * threads * (0.35 + 0.9 * clumps) * rim * p.shell_glow * 1.3);
        c += Rgb::hex(70, 40, 110) * (body * 0.18 * p.shell_glow);
    }

    // Нейтронная звезда: яркая точка, мигает с периодом вращения пульсара.
    let spin = 0.6 + 0.4 * (since * 25.0).sin().abs();
    c += NEUTRON
        * ((-r / 0.012).exp() * 2.0 * spin + (-r / 0.05).exp() * 0.3 * (0.7 + 0.5 * p.pulse));

    // Луч пульсара: прямая через центр, медленно поворачивается.
    let (bx, _) = rotate(x, y, -p.beam);
    let beam = (-bx.abs() / 0.005).exp() + 0.25 * (-bx.abs() / 0.025).exp();
    let fade = (1.0 - sstep(0.6, 1.4, r)) * sstep(BANG + 0.3, BANG + 1.0, p.t);
    c += BEAM * (beam * fade * (0.75 + 0.25 * spin));
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Supernova;
        let mut f = Frame::new(40, 20, false);
        for i in 0..100 {
            let t = i as f32 * DURATION / 100.0;
            s.render(&mut f, &Ctx::at(t, 84.0));
            assert!(
                f.cells
                    .iter()
                    .all(|c| c.color.r.is_finite() && c.color.b.is_finite())
            );
        }
    }
}
