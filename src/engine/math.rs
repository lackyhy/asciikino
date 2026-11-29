//! Математика для шейдеров: цвета, плавные переходы, шум.
//!
//! Всё намеренно простое и `f32`: каждый кадр считается заново для каждой
//! клетки терминала, поэтому функции должны быть дешёвыми и без аллокаций.

use std::ops::{Add, AddAssign, Mul, Sub};

/// Цвет в линейном RGB, компоненты в диапазоне 0..=1 (могут выходить за него
/// при сложении свечений, обрезаются при выводе).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rgb {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Rgb {
    pub const BLACK: Rgb = Rgb::new(0.0, 0.0, 0.0);
    pub const WHITE: Rgb = Rgb::new(1.0, 1.0, 1.0);

    pub const fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    /// Цвет из привычных 0..=255.
    pub const fn hex(r: u8, g: u8, b: u8) -> Self {
        Self::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
    }

    /// Воспринимаемая яркость (Rec. 709).
    pub fn luma(self) -> f32 {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }

    pub fn max_channel(self) -> f32 {
        self.r.max(self.g).max(self.b)
    }

    pub fn clamp01(self) -> Self {
        Self::new(clamp01(self.r), clamp01(self.g), clamp01(self.b))
    }
}

impl Add for Rgb {
    type Output = Rgb;
    fn add(self, o: Rgb) -> Rgb {
        Rgb::new(self.r + o.r, self.g + o.g, self.b + o.b)
    }
}

impl AddAssign for Rgb {
    fn add_assign(&mut self, o: Rgb) {
        *self = *self + o;
    }
}

impl Sub for Rgb {
    type Output = Rgb;
    fn sub(self, o: Rgb) -> Rgb {
        Rgb::new(self.r - o.r, self.g - o.g, self.b - o.b)
    }
}

impl Mul<f32> for Rgb {
    type Output = Rgb;
    fn mul(self, k: f32) -> Rgb {
        Rgb::new(self.r * k, self.g * k, self.b * k)
    }
}

impl Mul<Rgb> for Rgb {
    type Output = Rgb;
    fn mul(self, o: Rgb) -> Rgb {
        Rgb::new(self.r * o.r, self.g * o.g, self.b * o.b)
    }
}

#[inline]
pub fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

/// Линейная интерполяция между цветами.
#[inline]
pub fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    a + (b - a) * k
}

#[inline]
pub fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// Плавная ступенька: 0 до `a`, 1 после `b`, кубический S-переход между ними.
/// Главный инструмент таймлайна: `sstep(11.0, 14.0, t)` = «плавно с 11-й по 14-ю секунду».
#[inline]
pub fn sstep(a: f32, b: f32, x: f32) -> f32 {
    let k = clamp01((x - a) / (b - a));
    k * k * (3.0 - 2.0 * k)
}

/// Дробная часть, всегда в 0..1 (и для отрицательных чисел тоже).
#[inline]
pub fn fract(x: f32) -> f32 {
    x - x.floor()
}

/// Быстрый детерминированный хеш двух целых → 0..1.
#[inline]
pub fn hash2(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841);
    h = (h ^ (h >> 13)).wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0x00ff_ffff) as f32 / 16_777_216.0
}

#[inline]
pub fn hash1(x: i32) -> f32 {
    hash2(x, 0x2c1b_3c6d)
}

/// Value noise: гладкий шум на сетке, 0..1.
pub fn noise(x: f32, y: f32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (xf, yf) = (fract(x), fract(y));
    let (u, v) = (xf * xf * (3.0 - 2.0 * xf), yf * yf * (3.0 - 2.0 * yf));
    let a = hash2(xi, yi);
    let b = hash2(xi + 1, yi);
    let c = hash2(xi, yi + 1);
    let d = hash2(xi + 1, yi + 1);
    lerp(lerp(a, b, u), lerp(c, d, u), v)
}

/// Фрактальный шум из нескольких октав, примерно 0..1.
pub fn fbm(mut x: f32, mut y: f32, octaves: u32) -> f32 {
    let (mut sum, mut amp, mut norm) = (0.0, 0.5, 0.0);
    for _ in 0..octaves {
        sum += amp * noise(x, y);
        norm += amp;
        amp *= 0.5;
        x = x * 2.03 + 17.1;
        y = y * 2.03 - 9.7;
    }
    sum / norm
}

/// Сумма синусоид с периодом `period`: `(гармоника, амплитуда, фаза)`.
/// Удобно для силуэтов гор и холмов, которые бесшовно повторяются.
pub fn periodic(x: f32, period: f32, terms: &[(f32, f32, f32)]) -> f32 {
    let w = std::f32::consts::TAU / period;
    terms
        .iter()
        .map(|&(k, amp, ph)| amp * (w * k * x + ph).sin())
        .sum()
}

/// Сигнальная функция расстояния до прямоугольника со скруглёнными углами.
/// Отрицательная внутри, положительная снаружи.
pub fn sd_round_box(px: f32, py: f32, half_w: f32, half_h: f32, radius: f32) -> f32 {
    let qx = px.abs() - half_w + radius;
    let qy = py.abs() - half_h + radius;
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - radius
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sstep_bounds() {
        assert_eq!(sstep(1.0, 2.0, 0.0), 0.0);
        assert_eq!(sstep(1.0, 2.0, 3.0), 1.0);
        assert!((sstep(1.0, 2.0, 1.5) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn hash_in_range() {
        for i in -500..500 {
            let h = hash2(i, i * 7 - 3);
            assert!((0.0..1.0).contains(&h));
        }
    }

    #[test]
    fn fract_negative() {
        assert!((fract(-0.25) - 0.75).abs() < 1e-6);
    }
}
