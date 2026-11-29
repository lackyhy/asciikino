//! «Звёздное поле»: ночное поле цветов под Млечным Путём.
//! Своя сцена asciikino.
//!
//! Таймлайн (36 секунд, зациклено):
//!    0.0 –  1.7  камера вылетает из гигантских букв
//!    0.0 – 10.0  фиолетовая ночь: Млечный Путь, мерцающие звёзды
//!   11.0 – 22.0  небо синеет, над холмами разгорается полярное сияние
//!   23.0 – 33.0  предрассветье: у горизонта розовеет
//!   17.0 – 33.0  над цветами летают светлячки
//!   6.2, 15.5, 27.0  падающие звёзды
//!   34.3 – 36.0  камера влетает в буквы, цикл замыкается
//!
//! Всё время по полю катятся волны ветра и цветы качаются, Млечный Путь
//! медленно поворачивается.
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{sparkle, starfield, stroke};
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;
use std::f32::consts::TAU;

const DURATION: f32 = 36.0;
const HORIZON: f32 = 0.46;

/// Небо в трёх настроениях: (верх, середина, низ).
const NIGHT: [Rgb; 3] = [
    Rgb::hex(22, 8, 44),
    Rgb::hex(58, 20, 92),
    Rgb::hex(96, 40, 118),
];
const BLUE: [Rgb; 3] = [
    Rgb::hex(6, 10, 38),
    Rgb::hex(18, 30, 82),
    Rgb::hex(40, 64, 112),
];
const DAWN: [Rgb; 3] = [
    Rgb::hex(40, 20, 72),
    Rgb::hex(112, 60, 132),
    Rgb::hex(232, 132, 150),
];
/// Чем подсвечены цветы в каждом настроении.
const AMBIENT: [Rgb; 3] = [
    Rgb::hex(190, 174, 238),
    Rgb::hex(150, 190, 240),
    Rgb::hex(236, 180, 210),
];

const MILKY_PINK: Rgb = Rgb::hex(232, 92, 164);
const MILKY_VIOLET: Rgb = Rgb::hex(150, 84, 224);
const AURORA_LOW: Rgb = Rgb::hex(60, 232, 168);
const AURORA_HIGH: Rgb = Rgb::hex(200, 80, 210);
const HILLS: Rgb = Rgb::hex(20, 10, 32);
const GROUND: Rgb = Rgb::hex(24, 13, 34);
const GRASS: Rgb = Rgb::hex(44, 28, 58);
const FIREFLY: Rgb = Rgb::hex(224, 255, 120);
const PISTIL: Rgb = Rgb::hex(255, 196, 90);

/// Виды цветов: (цвет лепестков, доля в поле).
const FLOWERS: [(Rgb, f32); 3] = [
    (Rgb::hex(222, 214, 255), 0.7),
    (Rgb::hex(255, 112, 60), 0.15),
    (Rgb::hex(120, 116, 240), 0.15),
];

/// Падающая звезда: момент, откуда и куда.
type Meteor = (f32, (f32, f32), (f32, f32));

const METEORS: [Meteor; 3] = [
    (6.2, (-0.3, 0.06), (0.15, 0.22)),
    (15.5, (0.55, 0.04), (0.2, 0.2)),
    (27.0, (-0.7, 0.15), (-0.35, 0.3)),
];

#[derive(Clone, Copy)]
struct Params {
    /// Непрерывные часы: для ветра, мерцания и светлячков.
    t: f32,
    /// Время сюжета по кругу: для падающих звёзд.
    story: f32,
    pulse: f32,
    /// Веса настроений неба: ночь, синева с сиянием, предрассветье (в сумме 1).
    mood: [f32; 3],
    /// Сила полярного сияния.
    aurora: f32,
    /// Поворот Млечного Пути.
    tilt: f32,
    /// Сила ветра.
    wind: f32,
    /// Сколько светлячков видно.
    fireflies: f32,
}

impl Params {
    fn blend(&self, set: &[Rgb; 3]) -> Rgb {
        set[0] * self.mood[0] + set[1] * self.mood[1] + set[2] * self.mood[2]
    }

    fn sky(&self, i: usize) -> Rgb {
        NIGHT[i] * self.mood[0] + BLUE[i] * self.mood[1] + DAWN[i] * self.mood[2]
    }
}

pub struct Field;

impl Scene for Field {
    fn title(&self) -> &'static str {
        "Звёздное поле"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        60.0
    }

    fn source(&self) -> &'static str {
        include_str!("field.rs")
    }

    fn jitter(&self) -> f32 {
        0.25
    }

    fn zoom(&self, ctx: &Ctx) -> f32 {
        const MAX: f32 = 18.0;
        let k = (1.0 - sstep(0.15, 1.7, ctx.t)) + sstep(34.3, 36.0, ctx.t);
        MAX.powf(k)
    }

    fn zoom_center(&self, _ctx: &Ctx) -> (f32, f32) {
        (0.4, 0.3)
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        if ctx.endless {
            return match ctx.t {
                t if t < 11.0 => "бесконечно · Млечный Путь",
                t if t < 22.0 => "бесконечно · сияние",
                _ => "бесконечно · рассвет",
            };
        }
        match ctx.t {
            t if t < 1.7 => "из букв",
            t if t < 11.0 => "Млечный Путь",
            t if t < 22.0 => "полярное сияние",
            t if t < 33.0 => "светлячки и рассвет",
            t if t < 34.3 => "Млечный Путь",
            _ => "в буквы",
        }
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        // Сюжет неба идёт по кругу и на стыке сходится сам (ночь в начале и в конце),
        // а ветер, мерцание и светлячки идут по непрерывным часам.
        let t = ctx.t;
        let clock = ctx.clock;
        let blue = sstep(9.0, 13.0, t) * (1.0 - sstep(20.0, 24.0, t));
        let dawn = sstep(22.0, 26.0, t) * (1.0 - sstep(31.0, 34.5, t));
        let night = (1.0 - blue - dawn).max(0.0);
        let sum = night + blue + dawn;
        let p = Params {
            t: clock,
            story: t,
            pulse: ctx.pulse(),
            mood: [night / sum, blue / sum, dawn / sum],
            aurora: sstep(11.0, 14.0, t) * (1.0 - sstep(19.5, 22.5, t)),
            tilt: 0.1 * (t / DURATION * TAU).sin(),
            wind: 0.6 + 0.3 * (clock * 0.45).sin() + 0.25 * (clock * 1.3).sin().max(0.0),
            fireflies: sstep(17.0, 19.0, t) * (1.0 - sstep(31.0, 33.0, t)),
        };
        frame.shade(|px| shade(px, &p));
    }
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);
    let hill = HORIZON - 0.02 - 0.016 * (x * 2.3 + 1.0).sin() - 0.008 * (x * 5.7).sin();
    let (mut c, glyph) = if y < hill {
        (sky(x, y, px, p), None)
    } else if y < HORIZON + 0.005 {
        (mix(HILLS, p.sky(2) * 0.35, 0.25), None)
    } else {
        field(x, y, px, p)
    };
    c = fireflies(c, x, y, p);
    Shade {
        color: c,
        glyph,
        label: None,
        ink: None,
    }
}

fn sky(x: f32, y: f32, px: &Px, p: &Params) -> Rgb {
    let g = clamp01(y / HORIZON);
    let mut c = mix(p.sky(0), p.sky(1), sstep(0.0, 0.7, g));
    c = mix(c, p.sky(2), sstep(0.6, 1.0, g));

    // Млечный Путь: диагональная полоса с розовым ядром и тёмными пылевыми прожилками.
    let (s, co) = p.tilt.sin_cos();
    let (rx, ry) = (co * x - s * (y - 0.3), s * x + co * (y - 0.3));
    let along = rx * 0.82 + ry * 0.57;
    let across = -rx * 0.57 + ry * 0.82;
    let core = (-(across / 0.11).powi(2)).exp();
    let halo = (-(across / 0.26).powi(2)).exp();
    let clouds = fbm(along * 4.0 + 3.0, across * 9.0, 5);
    let dust = sstep(0.5, 0.72, fbm(along * 7.0 - 5.0, across * 18.0, 4));
    let tint = mix(MILKY_PINK, MILKY_VIOLET, clamp01(0.5 + along));
    let tint = mix(tint, Rgb::hex(120, 150, 240), p.mood[1] * 0.6);
    let glow = (core * (0.35 + 0.9 * clouds) + halo * 0.25 * clouds) * (1.0 - 0.75 * dust * core);
    c += tint * (glow * (0.75 - 0.35 * p.mood[2]));

    // Звёзды: много мелких, гуще в Млечном Пути, и несколько ярких с лучиками.
    let density = 0.03 + 0.05 * halo;
    c += starfield(px, p.t, density) * (1.0 - 0.6 * p.mood[2]) * (1.0 - 0.6 * g);
    for i in 0..9 {
        let (sx, sy) = ((hash1(i * 5) - 0.5) * 2.2, 0.04 + 0.34 * hash1(i * 5 + 1));
        let tw = 0.6 + 0.4 * (p.t * (0.8 + hash1(i)) + i as f32).sin();
        let col = if hash1(i * 5 + 2) > 0.5 {
            Rgb::hex(255, 150, 210)
        } else {
            Rgb::WHITE
        };
        c += col * (sparkle(x, y, sx, sy, 0.012) * tw * (0.7 + 0.2 * p.pulse));
    }

    // Полярное сияние: занавеси, снизу зелёные, кверху розовые, колышутся.
    if p.aurora > 0.0 {
        let base =
            0.36 + 0.035 * (x * 2.0 + p.t * 0.25).sin() + 0.015 * (x * 6.0 - p.t * 0.6).sin();
        if y < base + 0.01 {
            let up = base - y;
            let rays = 0.45 + 0.55 * noise(x * 26.0 + p.t * 0.7, p.t * 0.2);
            let fold = 0.6 + 0.4 * (x * 3.5 + (x * 9.0 + p.t).sin() * 0.6 - p.t * 0.3).sin();
            let k = (-up.max(0.0) / 0.13).exp() * sstep(-0.01, 0.01, up) * rays * fold;
            c += mix(AURORA_LOW, AURORA_HIGH, sstep(0.02, 0.2, up)) * (k * p.aurora * 0.9);
        }
    }

    // Падающие звёзды: яркая голова и тающий хвост.
    for (at, a, b) in METEORS {
        let k = (p.story - at) / 0.7;
        if (0.0..1.0).contains(&k) {
            let head = (lerp(a.0, b.0, k), lerp(a.1, b.1, k));
            let tail_k = (k - 0.35).max(0.0);
            let tail = (lerp(a.0, b.0, tail_k), lerp(a.1, b.1, tail_k));
            let fade = (1.0 - k).powf(0.5);
            c += Rgb::WHITE * (stroke(x, y, tail, head, 0.003) * fade * 1.2);
        }
    }

    // Розовый отсвет у горизонта (как облачко на закате), сильнее на рассвете.
    let cloud = (-((x / 0.22).powi(2)) - ((y - (HORIZON - 0.03)) / 0.016).powi(2)).exp();
    c += Rgb::hex(236, 124, 156) * (cloud * (0.25 + 0.7 * p.mood[2]));
    c
}

/// Поле: в перспективе, у горизонта цветы сливаются в точки, внизу видны лепестки.
fn field(x: f32, y: f32, px: &Px, p: &Params) -> (Rgb, Option<char>) {
    let depth = y - HORIZON + 0.03;
    let near = clamp01((y - HORIZON) / (1.0 - HORIZON));
    let ambient = p.blend(&AMBIENT);

    // Координаты на земле: чем дальше, тем мельче клетки на экране.
    let (gu, gv) = (x / depth, 1.0 / depth);

    // Ветер: волны бегут по полю к зрителю.
    let wave = (p.t * 1.8 - gu * 0.25 - gv * 0.45).sin();
    let gust = 0.5 + 0.5 * (p.t * 0.7 - gv * 0.2 + gu * 0.1).sin();
    let sway = wave * p.wind * (0.6 + 0.6 * gust);

    // Земля и трава: тёмные стебли, качаются вместе с цветами.
    let blades = noise((gu + sway * 0.3) * 30.0 + gv * 7.0, gv * 3.0).powi(3);
    let mut c = mix(GROUND, GRASS, blades * (0.4 + 0.6 * near));
    c += ambient * (0.04 + 0.05 * gust * near);
    // Туман к горизонту.
    c = mix(c, p.sky(2) * 0.45, (1.0 - near).powi(4) * 0.8);

    // Два слоя цветов со сдвигом, чтобы не проступала сетка.
    let mut glyph = None;
    for layer in 0..2 {
        let (fc, g) = flower(c, (x, y), px, (gu, gv), sway, gust, ambient, layer);
        c = fc;
        glyph = g.or(glyph);
    }
    (c, glyph)
}

/// Цветы слоя `layer`. Головка цветка поднята над основанием на стебель и может
/// оказаться над соседними рядами, поэтому проверяем несколько рядов ближе к зрителю
/// и соседние столбцы.
#[allow(clippy::too_many_arguments)]
fn flower(
    mut c: Rgb,
    (x, y): (f32, f32),
    px: &Px,
    (_, gv): (f32, f32),
    sway: f32,
    gust: f32,
    ambient: Rgb,
    layer: i32,
) -> (Rgb, Option<char>) {
    // Цветы крупные и не слишком частые: в буквенном режиме важнее читаемость, чем густота.
    let (cu, cv) = (0.2, 0.26);
    let mut glyph = None;
    let shift = layer as f32 * 0.5;
    let iv0 = (gv / cv + shift).floor() as i32;
    for dv in 0..5 {
        let iv = iv0 - dv;
        if iv < 1 {
            break;
        }
        // Глубина ряда: по ней считаем столбцы.
        let row_depth = 1.0 / ((iv as f32 - shift + 0.5) * cv);
        let iu0 = (x / row_depth / cu + shift).floor() as i32;
        for iu in iu0 - 1..=iu0 + 1 {
            let id = iu.wrapping_mul(7919) ^ iv.wrapping_mul(104_729) ^ (layer * 31_337);
            // Цветы редкие, между ними тёмная трава, как на настоящем поле.
            if hash1(id) > 0.34 - 0.1 * layer as f32 {
                continue;
            }
            // Где цветок растёт (основание стебля) и где его головка.
            let (ou, ov) = (0.1 + 0.8 * hash1(id + 1), 0.1 + 0.8 * hash1(id + 2));
            let base_depth = 1.0 / ((iv as f32 - shift + ov) * cv);
            let base_x = (iu as f32 - shift + ou) * cu * base_depth;
            let base_y = HORIZON - 0.03 + base_depth;
            let cell_w = cu * base_depth;
            let stem = cell_w * (0.45 + 0.4 * hash1(id + 6));
            let head = (base_x + sway * cell_w * 0.5, base_y - stem);
            let r = cell_w * 0.42 * (0.7 + 0.6 * hash1(id + 4));
            if (x - head.0).abs() > r + cell_w && (y - base_y).abs() > stem + r {
                continue;
            }
            let kind = hash1(id + 3);
            let petals = if kind < FLOWERS[0].1 {
                FLOWERS[0].0
            } else if kind < FLOWERS[0].1 + FLOWERS[1].1 {
                FLOWERS[1].0
            } else {
                FLOWERS[2].0
            };

            // Стебель: от основания к качающейся головке.
            if r > px.cell_w * 2.0 && y > head.1 && y < base_y {
                let w = (cell_w * 0.03).max(px.cell_w * 0.5);
                let s = stroke(x, y, (base_x, base_y), head, w);
                c = mix(c, GRASS * 1.5 + ambient * 0.05, s * 0.9);
                if s > 0.5 {
                    // Стебель символом с нужным наклоном.
                    let lean = (head.0 - base_x) / stem;
                    glyph = Some(if lean > 0.25 {
                        '/'
                    } else if lean < -0.25 {
                        '\\'
                    } else {
                        '|'
                    });
                }
            }

            let (dx, dy) = (x - head.0, (y - head.1) / 0.8);
            let d = (dx * dx + dy * dy).sqrt();
            if d < r {
                let q = d / r;
                let lit = petals * ambient * (0.9 + 0.25 * gust);
                if r > px.cell_w * 3.0 {
                    // Крупный цветок: пять лепестков и серединка.
                    let ang = dy.atan2(dx) + hash1(id + 5) * TAU + sway * 0.4;
                    let edge = 0.5 + 0.5 * (2.5 * ang).cos().abs();
                    if q < 0.26 {
                        c = PISTIL * ambient * 0.95;
                        glyph = Some('@');
                    } else if q < edge {
                        c = lit * (0.75 + 0.3 * (1.0 - q));
                        glyph = Some(if q < 0.6 { '0' } else { 'o' });
                    }
                } else {
                    // Маленький цветок: одна звёздочка, ярко.
                    c = lit * (0.85 + 0.3 * (1.0 - q));
                    glyph = Some(if r > px.cell_w * 1.2 { '*' } else { '+' });
                }
            }
        }
    }
    (c, glyph)
}

/// Светлячки: мигающие жёлто-зелёные огоньки, плавают над цветами.
fn fireflies(mut c: Rgb, x: f32, y: f32, p: &Params) -> Rgb {
    if p.fireflies <= 0.0 || y < HORIZON + 0.04 {
        return c;
    }
    for i in 0..22 {
        let k = hash1(i * 7);
        let fx = (hash1(i * 7 + 1) - 0.5) * 2.4 + 0.12 * (p.t * (0.2 + 0.3 * k) + i as f32).sin();
        let fy =
            0.52 + 0.4 * hash1(i * 7 + 2) + 0.03 * (p.t * (0.35 + 0.2 * k) + i as f32 * 2.0).cos();
        let blink = sstep(0.55, 0.85, (p.t * (0.9 + k) + i as f32 * 3.0).sin());
        let d = ((x - fx).powi(2) + (y - fy).powi(2)).sqrt();
        c += FIREFLY * (blink * p.fireflies * (1.6 * (-d / 0.004).exp() + 0.3 * (-d / 0.03).exp()));
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Field;
        for (cols, rows) in [(60, 24), (200, 50)] {
            let mut f = Frame::new(cols, rows, false);
            for i in 0..72 {
                let t = i as f32 * DURATION / 72.0;
                s.render(&mut f, &Ctx::at(t, 60.0));
                assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
            }
        }
    }
}
