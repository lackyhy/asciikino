//! «Голубой глаз»: огромный глаз на фоне цифрового мусора из символов.
//! По мотивам ролика @noahs.tech0, написано заново.
//!
//! Цикл 8 секунд, всё по непрерывным часам, поэтому с `-r` он просто живёт:
//! * взгляд прыгает между точками фиксации (быстрые саккады, между ними дрожь);
//! * зрачок медленно расширяется и сужается;
//! * глаз моргает раз в 2.4–4 секунды;
//! * иногда картинку рвёт глитч: полосы сдвигаются, цвета разъезжаются, кадр прыгает.
//!
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;
use std::f32::consts::{PI, TAU};

const DURATION: f32 = 8.0;

/// Полуширина глаза и высота век от средней линии.
const EYE_W: f32 = 0.74;
const LID_UP: f32 = 0.29;
const LID_LOW: f32 = 0.27;
/// Радиус радужки и зрачка (зрачок дышит вокруг этого значения).
const IRIS_R: f32 = 0.41;
const PUPIL_R: f32 = 0.175;

const NAVY: Rgb = Rgb::hex(4, 12, 32);
const SKIN: Rgb = Rgb::hex(6, 14, 34);
const LID_LINE: Rgb = Rgb::hex(3, 6, 16);
const SCLERA: Rgb = Rgb::hex(178, 184, 196);
const SCLERA_SHADOW: Rgb = Rgb::hex(55, 62, 80);
const VEIN: Rgb = Rgb::hex(70, 90, 150);
const IRIS_IN: Rgb = Rgb::hex(110, 210, 255);
const IRIS_MID: Rgb = Rgb::hex(45, 150, 245);
const IRIS_OUT: Rgb = Rgb::hex(25, 80, 200);
const IRIS_DARK: Rgb = Rgb::hex(15, 35, 120);
const LIMBUS: Rgb = Rgb::hex(8, 16, 50);
const PUPIL: Rgb = Rgb::hex(4, 6, 12);
const DIGIT: Rgb = Rgb::hex(80, 165, 255);
const DIGIT_HI: Rgb = Rgb::hex(175, 215, 255);

/// Набор символов для цифрового фона.
const DIGITS: &[char] = &['E', 'M', '2', 'H', '1', '-', '/', '=', 'A', '#', ':', 'N'];

struct Params {
    t: f32,
    /// Куда смотрит глаз: смещение радужки.
    gaze: (f32, f32),
    pupil: f32,
    /// Насколько закрыты веки 0..1.
    closure: f32,
    /// Сила глитча 0..1 и номер его «кадра» (для случайных сдвигов).
    glitch: f32,
    slot: i32,
}

pub struct BlueEye;

impl Scene for BlueEye {
    fn title(&self) -> &'static str {
        "Голубой глаз"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        90.0
    }

    fn source(&self) -> &'static str {
        include_str!("blue_eye.rs")
    }

    fn black_floor(&self) -> f32 {
        0.02
    }

    fn jitter(&self) -> f32 {
        0.15
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        if ctx.endless {
            "бесконечно · голубой глаз"
        } else {
            "blue_eye.py"
        }
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let t = ctx.clock;
        let (glitch, slot) = glitch(t);
        let p = Params {
            t,
            gaze: gaze(t),
            pupil: 1.0 + 0.1 * (t * TAU / 5.3).sin() + 0.05 * (t * TAU / 2.1).sin(),
            closure: blink(t),
            glitch,
            slot,
        };
        frame.shade(|px| shade(px, &p));
    }
}

/// Точки фиксации: каждая держится 0.4–1.2 с, переход за 0.08 с.
fn gaze(t: f32) -> (f32, f32) {
    // Расписание фиксаций повторяется каждые 8 секунд, чтобы цикл сходился.
    let k = t.rem_euclid(DURATION);
    let mut start = 0.0;
    let mut i = 0;
    let target = |i: i32| -> (f32, f32) {
        if i == 0 {
            return (-0.05, -0.05);
        }
        let h = i * 31;
        ((hash1(h) - 0.5) * 0.28, -0.05 + (hash1(h + 1) - 0.5) * 0.05)
    };
    loop {
        let hold = 0.4 + 0.8 * hash1(i * 17 + 3);
        if start + hold > k || start + hold > DURATION - 0.3 {
            break;
        }
        start += hold;
        i += 1;
    }
    let (a, b) = (target(i - 1), target(i));
    let s = if i == 0 {
        1.0
    } else {
        sstep(0.0, 0.08, k - start)
    };
    // Мелкая дрожь глаза во время фиксации.
    let jx = 0.004 * (t * 37.0).sin() * (t * 11.0).cos();
    (
        lerp(a.0, b.0, s) + jx,
        lerp(a.1, b.1, s) + 0.003 * (t * 23.0).sin(),
    )
}

/// Моргания в моменты 1.25, 4.75 и 7.5 секунды цикла, каждое 0.3 с.
fn blink(t: f32) -> f32 {
    let k = t.rem_euclid(DURATION);
    [1.15, 4.65, 7.4]
        .iter()
        .map(|&b| {
            let d = k - b;
            if (0.0..0.32).contains(&d) {
                (d / 0.32 * PI).sin().powf(0.7)
            } else {
                0.0
            }
        })
        .fold(0.0, f32::max)
}

/// Глитчи: короткие срывы картинки в одни и те же моменты цикла.
fn glitch(t: f32) -> (f32, i32) {
    let k = t.rem_euclid(DURATION);
    let slot = (t * 12.0).floor() as i32;
    let g = [
        (2.13, 0.2),
        (2.68, 0.1),
        (4.93, 0.24),
        (5.5, 0.1),
        (6.3, 0.6),
        (7.82, 0.18),
    ]
    .iter()
    .map(|&(s, d)| {
        if (s..s + d).contains(&k) {
            // Внутри срыва сила скачет от кадра к кадру.
            0.55 + 0.45 * hash1(slot * 7 + 1)
        } else {
            0.0
        }
    })
    .fold(0.0, f32::max);
    (g, slot)
}

/// Верхнее и нижнее веко в точке `x` (с учётом моргания) и средняя линия.
fn lids(x: f32, closure: f32) -> (f32, f32) {
    let s = (x / EYE_W).clamp(-1.0, 1.0);
    // Глаз чуть наклонён: внутренний (левый) угол выше.
    let mid = lerp(-0.02, 0.06, 0.5 + 0.5 * s);
    let up = mid - LID_UP * (1.0 - s * s).powf(0.75) * (1.0 - 0.15 * s);
    let low = mid + LID_LOW * (1.0 - s * s).powf(0.85);
    let meet = mid + 0.1 * LID_LOW * (1.0 - s * s);
    (lerp(up, meet, closure), lerp(low, meet, closure))
}

/// Цифровой фон: ступенчатые треугольники, облака символов и полосы.
/// Возвращает яркость 0..1 и символ.
fn digital(x: f32, y: f32, t: f32) -> (f32, char) {
    let g = 0.012;
    let (gx, gy) = ((x / g).floor(), (y / (g * 1.7)).floor());
    let (ix, iy) = (gx as i32, gy as i32);
    let h = hash2(ix * 3 + 11, iy * 7 + 5);
    let swap = (t * 6.0).floor() as i32;
    let ch = DIGITS[(hash2(ix + swap * 13, iy) * DIGITS.len() as f32) as usize % DIGITS.len()];
    let (cx, cy) = ((gx + 0.5) * g, (gy + 0.5) * g * 1.7);
    let mut v: f32 = 0.0;
    // Треугольные «горы» из символов внизу.
    for &(tx, base, hw, ht) in &[
        (-0.62, 1.02, 0.34, 0.36),
        (-0.3, 1.0, 0.16, 0.18),
        (0.5, 1.03, 0.22, 0.2),
        (0.95, 1.0, 0.2, 0.25),
        (-1.05, 0.95, 0.2, 0.3),
    ] {
        let up = base - cy;
        if up > 0.0 && up < ht * (1.0 - (cx - tx).abs() / hw) {
            let top = up / ht;
            v = v.max(if h < 0.78 { 0.55 + 0.45 * top } else { 0.15 });
        }
    }
    // Облака символов, медленно плывут.
    let n = fbm(cx * 3.2 + t * 0.03, cy * 3.2, 3);
    if n > 0.55 && h < 0.6 {
        v = v.max(0.35 + 0.9 * (n - 0.55));
    }
    // Короткие горизонтальные штрихи.
    let dash = hash2((cx / 0.11).floor() as i32 + 400, iy * 3 + swap / 3);
    if dash < 0.05 {
        v = v.max(0.45);
    }
    // Редкие одиночные символы и мерцание, плюс тусклый шум по всему фону.
    if h > 0.985 {
        v = v.max(0.6 * hash1(ix + iy * 7 + swap));
    } else if h > 0.8 {
        v = v.max(0.12 + 0.1 * hash1(ix * 5 + iy + swap));
    }
    (v, ch)
}

/// Цвет кадра в точке (без глитча): фон, кожа, белок, радужка, зрачок, блик.
fn scene_color(x: f32, y: f32, p: &Params) -> (Rgb, Option<char>) {
    let ey = y - 0.5;
    let (up, low) = lids(x, p.closure);
    let s = x / EYE_W;
    let inside = s.abs() < 1.0 && ey > up && ey < low;

    // Расстояние до разреза глаза снаружи: тёмная кожа вокруг, дальше фон.
    let out_d = if s.abs() < 1.0 {
        (up - ey).max(ey - low).max(0.0)
    } else {
        let corner = lids(x.signum() * EYE_W, 0.0).0;
        ((x.abs() - EYE_W).powi(2) + (ey - corner).powi(2)).sqrt()
    };
    if !inside {
        let (v, ch) = digital(x, y, p.t);
        let mut c = NAVY + mix(DIGIT, DIGIT_HI, v * v) * v;
        // Вокруг глаза тёмная кожа и линия века.
        let skin = 1.0 - sstep(0.02, 0.16, out_d);
        c = mix(c, SKIN, skin * 0.92);
        c = mix(c, LID_LINE, 1.0 - sstep(0.0, 0.03, out_d));
        let glyph = if v > 0.1 && skin < 0.5 {
            Some(ch)
        } else {
            None
        };
        return (c, glyph);
    }

    // Белок: светлый, в тени у верхнего века и у уголков, с прожилками.
    let from_up = ey - up;
    let from_low = low - ey;
    let tex = 0.85 + 0.15 * noise(x * 90.0, y * 90.0);
    let mut c = SCLERA * tex;
    let shade_k = sstep(0.12, 0.0, from_up) * 0.7
        + sstep(0.45, 1.0, s.abs()) * 0.55
        + sstep(0.06, 0.0, from_low) * 0.4
        + sstep(0.0, -0.8, s) * 0.3;
    c = mix(c, SCLERA_SHADOW, clamp01(shade_k));
    let vein = (noise(x * 9.0 + 3.0, y * 9.0) - 0.5).abs();
    let vein2 = (noise(x * 17.0, y * 17.0 + 5.0) - 0.5).abs();
    let veins = (1.0 - sstep(0.0, 0.025, vein)) * 0.6 + (1.0 - sstep(0.0, 0.015, vein2)) * 0.4;
    c = mix(c, VEIN, veins * sstep(0.3, 0.6, s.abs()) * 0.6);

    // Радужка.
    let (ix, iy) = (x - p.gaze.0, ey - p.gaze.1);
    let r = (ix * ix + iy * iy).sqrt();
    let a = iy.atan2(ix);
    let pr = PUPIL_R * p.pupil * (1.0 + 0.03 * (a * 3.0).sin());
    if r < IRIS_R + 0.02 {
        let k = clamp01((r - pr) / (IRIS_R - pr));
        let mut ic = if k < 0.5 {
            mix(IRIS_IN, IRIS_MID, k * 2.0)
        } else {
            mix(IRIS_MID, IRIS_OUT, (k - 0.5) * 2.0)
        };
        // Светлые волокна от зрачка к краю.
        let fib = noise(a * 26.0 / TAU * 6.0, r * 6.0);
        let fib2 = noise((a + PI) * 70.0 / TAU * 3.0, r * 14.0);
        ic = ic * (0.75 + 0.5 * fib + 0.25 * fib2);
        // Тёмные лучи, слегка волнистые.
        let rays = (a * 14.0 + 1.5 * noise(r * 10.0, a)).sin();
        ic = mix(
            ic,
            IRIS_DARK,
            sstep(0.75, 1.0, rays) * 0.75 * sstep(0.15, 0.4, k),
        );
        // Светлое неровное кольцо вокруг зрачка.
        let collar = (-((k - 0.18 - 0.05 * noise(a * 4.0, 2.0)).abs()) / 0.05).exp();
        ic = mix(ic, IRIS_IN * 1.15, collar * 0.35);
        // Тень от верхнего века на радужке.
        ic = ic * (1.0 - 0.55 * sstep(0.1, 0.0, from_up));
        // Тёмный ободок (лимб).
        let limbus = sstep(IRIS_R - 0.035, IRIS_R - 0.012, r);
        ic = mix(ic, LIMBUS, limbus);
        let edge = 1.0 - sstep(IRIS_R + 0.005, IRIS_R + 0.02, r);
        c = mix(c, ic, edge);
    }
    // Зрачок и блик.
    if r < pr + 0.01 {
        let k = 1.0 - sstep(pr - 0.008, pr + 0.006, r);
        c = mix(c, PUPIL, k);
    }
    let (hx, hy) = (ix + 0.012, iy + 0.012);
    let hd = (hx * hx + hy * hy).sqrt();
    c += Rgb::hex(235, 245, 255) * ((-hd / 0.012).exp() * 1.4 + (-hd / 0.05).exp() * 0.25);
    // Ресницы и край века тенят глаз сверху.
    c = c * (1.0 - 0.6 * sstep(0.03, 0.0, from_up));
    (c, None)
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (mut x, mut y) = (px.x, px.y);
    let g = p.glitch;
    if g > 0.0 {
        // Прыжок кадра: зум и сдвиг.
        let z = 1.0 + 0.25 * g * hash1(p.slot * 3 + 7);
        let (ox, oy) = (
            (hash1(p.slot * 5) - 0.5) * 0.2 * g,
            (hash1(p.slot * 5 + 1) - 0.5) * 0.08 * g,
        );
        x = x / z + ox;
        y = 0.5 + (y - 0.5) / z + oy;
        // Горизонтальные полосы сдвигаются в стороны.
        let band = (y * 18.0).floor() as i32;
        let hb = hash2(band, p.slot);
        if hb > 0.55 {
            x += (hash2(band + 50, p.slot) - 0.5) * 0.25 * g;
        }
    }
    let (mut c, glyph) = scene_color(x, y, p);
    if g > 0.0 {
        // Цвета разъезжаются: красный и синий каналы берутся со сдвигом.
        let d = 0.012 * g;
        // Красный берётся справа, зелёный слева: на краях жёлто-зелёная кайма.
        let (cr, _) = scene_color(x + d, y, p);
        let (cg, _) = scene_color(x - d, y, p);
        c = Rgb::new(cr.r.max(c.r * 0.6), cg.g.max(c.g * 0.8), c.b);
    }
    let mut s = Shade::color(c);
    s.glyph = glyph;
    if glyph.is_some() {
        s.ink = Some(c);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = BlueEye;
        let mut f = Frame::new(60, 24, false);
        for i in 0..32 {
            s.render(&mut f, &Ctx::at(i as f32 * 0.25, 90.0));
            assert!(f.cells.iter().all(|c| c.color.b.is_finite()));
        }
    }
}
