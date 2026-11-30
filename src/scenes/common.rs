//! Общие детали для сцен: звёзды, искры, палитры, повороты.

use crate::engine::frame::Px;
use crate::engine::math::*;

/// Поворот точки на угол `a` (радианы).
#[inline]
pub fn rotate(x: f32, y: f32, a: f32) -> (f32, f32) {
    let (s, c) = a.sin_cos();
    (c * x - s * y, s * x + c * y)
}

/// Звёздное небо, привязанное к клеткам: мерцающие точки. `density`: доля клеток со звездой.
pub fn starfield(px: &Px, t: f32, density: f32) -> Rgb {
    let h = hash2(px.col as i32 * 7 + 3, px.row as i32 * 13 + 1);
    if h > density {
        return Rgb::BLACK;
    }
    let k = h / density;
    let twinkle = 0.55 + 0.45 * (t * (1.5 + 3.0 * k) + k * 60.0).sin();
    let tint = mix(
        Rgb::hex(170, 180, 255),
        Rgb::hex(255, 230, 200),
        hash1(px.col as i32 ^ 0x5f),
    );
    tint * (twinkle * (0.25 + 0.75 * k * k))
}

/// Четырёхлучевая искра ✦ с центром `(cx, cy)` размера `size`. Возвращает яркость.
pub fn sparkle(x: f32, y: f32, cx: f32, cy: f32, size: f32) -> f32 {
    let (dx, dy) = ((x - cx).abs(), (y - cy).abs());
    let w = size * 0.08;
    let cross = (-dx / w).exp() * (-dy / size).exp() + (-dy / w).exp() * (-dx / size).exp();
    let core = (-(dx * dx + dy * dy).sqrt() / (size * 0.15)).exp();
    cross + core
}

/// Цвет раскалённого газа по «температуре» 0..1: тёмно-красный → оранжевый → жёлтый → белый.
pub fn heat(k: f32) -> Rgb {
    let k = clamp01(k);
    let stops = [
        Rgb::hex(70, 10, 12),
        Rgb::hex(190, 50, 22),
        Rgb::hex(255, 140, 40),
        Rgb::hex(255, 215, 120),
        Rgb::hex(255, 250, 235),
    ];
    let f = k * (stops.len() - 1) as f32;
    let i = (f.floor() as usize).min(stops.len() - 2);
    mix(stops[i], stops[i + 1], f - i as f32)
}

/// Насыщенный цвет по оттенку 0..1 (по кругу).
pub fn hue(h: f32) -> Rgb {
    let h = fract(h) * 6.0;
    let c = |v: f32| clamp01(v);
    Rgb::new(
        c((h - 3.0).abs() - 1.0),
        c(2.0 - (h - 2.0).abs()),
        c(2.0 - (h - 4.0).abs()),
    )
}

/// Штрих от `a` до `b` толщиной `w`: 1 на линии, 0 вдали.
pub fn stroke(x: f32, y: f32, a: (f32, f32), b: (f32, f32), w: f32) -> f32 {
    let (bx, by) = (b.0 - a.0, b.1 - a.1);
    let (px, py) = (x - a.0, y - a.1);
    let h = clamp01((px * bx + py * by) / (bx * bx + by * by + 1e-9));
    let d = ((px - bx * h).powi(2) + (py - by * h).powi(2)).sqrt();
    1.0 - sstep(w * 0.6, w, d)
}

/// Стандартное интро и финал сцены длиной `dur`: камера вылетает из букв
/// в первые 1.7 с и влетает обратно в последние 1.7 с.
pub fn intro_zoom(t: f32, dur: f32) -> f32 {
    18.0_f32.powf((1.0 - sstep(0.15, 1.7, t)) + sstep(dur - 1.7, dur, t))
}

/// Стандартная подпись: «из букв» / своя подпись / «в буквы», с `-r` своя бесконечная.
pub fn intro_caption(
    t: f32,
    dur: f32,
    endless: bool,
    main: &'static str,
    endless_text: &'static str,
) -> &'static str {
    if endless {
        endless_text
    } else if t < 1.7 {
        "из букв"
    } else if t > dur - 1.7 {
        "в буквы"
    } else {
        main
    }
}
