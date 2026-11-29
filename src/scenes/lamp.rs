//! «Фонарь»: уличный фонарь ночью в морозном тумане, идёт снег.
//! Своя сцена asciikino.
//!
//! Таймлайн (30 секунд, зациклено):
//!    0.0 –  1.7  камера вылетает из гигантских букв
//!    1.7 – 28.3  тихо идёт снег; хлопья вспыхивают, пролетая через свет фонаря
//!   13.6 – 15.0  фонарь мигает
//!   17.0 – 23.0  метель: снега втрое больше, он летит наискосок
//!   28.3 – 30.0  камера влетает в буквы, цикл замыкается
//!
//! С флагом `-r` снег идёт бесконечно, метель и мигание приходят сами.
//!
//! Изогнутый столб слева, провод, тёмные ветки, зелёный блик объектива.
//! Камера чуть «дышит», как в руке.
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::stroke;
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;
use std::f32::consts::TAU;

const DURATION: f32 = 30.0;

const NIGHT: Rgb = Rgb::hex(10, 12, 12);
const FOG: Rgb = Rgb::hex(120, 132, 124);
const LIGHT: Rgb = Rgb::hex(255, 236, 200);
const CORE: Rgb = Rgb::hex(255, 252, 240);
const WARM: Rgb = Rgb::hex(255, 196, 120);
const POLE: Rgb = Rgb::hex(70, 72, 70);
const BRANCH: Rgb = Rgb::hex(6, 7, 7);
const FLARE: Rgb = Rgb::hex(60, 210, 120);
const SNOW: Rgb = Rgb::hex(235, 240, 245);
/// Цвет силуэтов в буквенном режиме: тусклый, но видимый на чёрном.
const SILHOUETTE_INK: Rgb = Rgb::hex(70, 78, 74);

/// Отрезок силуэта (ветки, столб, провод) с толщиной.
#[derive(Clone, Copy)]
struct Seg {
    a: (f32, f32),
    b: (f32, f32),
    w: f32,
}

struct Params {
    t: f32,
    /// Яркость фонаря 0..1 (мигание).
    power: f32,
    /// Метель 0..1.
    gust: f32,
    /// Смещение камеры «в руке».
    cam: (f32, f32),
    /// Левый край экрана.
    left: f32,
    lamp: (f32, f32),
    pole: Vec<Seg>,
    branches: Vec<Seg>,
    wire: [(f32, f32); 2],
}

pub struct Lamp;

impl Scene for Lamp {
    fn title(&self) -> &'static str {
        "Фонарь"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        60.0
    }

    fn source(&self) -> &'static str {
        include_str!("lamp.rs")
    }

    fn black_floor(&self) -> f32 {
        0.17
    }

    fn jitter(&self) -> f32 {
        0.18
    }

    fn zoom(&self, ctx: &Ctx) -> f32 {
        const MAX: f32 = 18.0;
        let k = (1.0 - sstep(0.15, 1.7, ctx.t)) + sstep(28.3, 30.0, ctx.t);
        MAX.powf(k)
    }

    fn zoom_center(&self, _ctx: &Ctx) -> (f32, f32) {
        (0.3, 0.17)
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        if ctx.endless {
            return "бесконечно · снег";
        }
        match ctx.t {
            t if t < 1.7 => "из букв",
            t if t < 13.6 => "снег",
            t if t < 15.0 => "фонарь мигает",
            t if t < 17.0 => "снег",
            t if t < 23.0 => "метель",
            t if t < 28.3 => "снег",
            _ => "в буквы",
        }
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let c = ctx.clock;
        let (gust, flicker) = if ctx.endless {
            let g = sstep(0.55, 0.95, (c * TAU / 43.0).sin());
            // Мигание: раз в 37 секунд на полторы секунды.
            let k = c.rem_euclid(37.0);
            (g, (25.0..26.5).contains(&k))
        } else {
            let t = ctx.t;
            (
                sstep(17.0, 18.5, t) * (1.0 - sstep(21.5, 23.0, t)),
                (13.6..15.0).contains(&t),
            )
        };
        // Мигает рвано: то гаснет почти полностью, то вспыхивает.
        let power = if flicker {
            if hash1((c * 13.0) as i32) > 0.45 {
                1.0
            } else {
                0.15
            }
        } else {
            1.0
        };
        let left = -frame.aspect() * 0.5;
        let x0 = left + 0.1;
        let lamp = (x0 + 0.44, 0.17);
        let p = Params {
            t: c,
            power,
            gust,
            cam: (
                0.006 * (c * 0.37).sin() + 0.003 * (c * 1.1).sin(),
                0.004 * (c * 0.29 + 1.0).sin(),
            ),
            left,
            lamp,
            pole: build_pole(x0, lamp),
            branches: build_branches(left),
            wire: [(x0 + 0.005, 0.66), (-left + 0.05, 0.75)],
        };
        frame.shade(|px| shade(px, &p));
    }
}

/// Столб: вертикально вверх, потом плавная дуга вправо к фонарю.
fn build_pole(x0: f32, lamp: (f32, f32)) -> Vec<Seg> {
    let mut segs = vec![Seg {
        a: (x0, 1.05),
        b: (x0, 0.5),
        w: 0.012,
    }];
    // Квадратичная кривая Безье: от верха столба через «колено» к основанию плафона.
    let (p0, p1, p2) = ((x0, 0.5), (x0 + 0.02, 0.2), (lamp.0 - 0.06, lamp.1 + 0.015));
    let n = 14;
    let mut prev = p0;
    for i in 1..=n {
        let s = i as f32 / n as f32;
        let q = (
            (1.0 - s).powi(2) * p0.0 + 2.0 * (1.0 - s) * s * p1.0 + s * s * p2.0,
            (1.0 - s).powi(2) * p0.1 + 2.0 * (1.0 - s) * s * p1.1 + s * s * p2.1,
        );
        segs.push(Seg {
            a: prev,
            b: q,
            w: 0.011 - 0.005 * s,
        });
        prev = q;
    }
    segs
}

/// Тёмные ветки дерева внизу слева: несколько веток с отростками.
fn build_branches(left: f32) -> Vec<Seg> {
    let mut segs = Vec::new();
    let roots = [
        (0.58, 0.35, -0.25),
        (0.72, 0.28, 0.1),
        (0.86, 0.32, -0.05),
        (0.97, 0.2, 0.3),
    ];
    for (i, &(y, len, bend)) in roots.iter().enumerate() {
        let mut p = (left - 0.02, y);
        let mut ang = bend;
        let steps = 5;
        for j in 0..steps {
            let k = hash1(i as i32 * 17 + j);
            ang += (k - 0.5) * 0.7;
            let step = len / steps as f32;
            let q = (p.0 + ang.cos() * step, p.1 + ang.sin() * step * 0.8);
            let w = 0.011 * (1.0 - j as f32 / steps as f32) + 0.003;
            segs.push(Seg { a: p, b: q, w });
            // Отросток вбок.
            if hash1(i as i32 * 31 + j) > 0.35 {
                let side = if hash1(i as i32 * 7 + j) > 0.5 {
                    1.0
                } else {
                    -1.0
                };
                let a2 = ang + side * (0.7 + 0.5 * k);
                let l2 = step * (0.8 + 0.8 * k);
                let r = (p.0 + a2.cos() * l2, p.1 + a2.sin() * l2 * 0.8);
                segs.push(Seg {
                    a: p,
                    b: r,
                    w: w * 0.5,
                });
                // И ещё мелкий прутик с почкой на конце.
                let a3 = a2 - side * 0.6;
                let s = (r.0 + a3.cos() * l2 * 0.5, r.1 + a3.sin() * l2 * 0.4);
                segs.push(Seg {
                    a: r,
                    b: s,
                    w: w * 0.35,
                });
            }
            p = q;
        }
    }
    segs
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x + p.cam.0, px.y + p.cam.1);
    let (lx, ly) = p.lamp;
    let dl = ((x - lx).powi(2) + ((y - ly) * 1.15).powi(2)).sqrt();
    let power = p.power;

    // Освещённость точки: ореол вокруг фонаря и широкий конус света вниз.
    let below = (y - ly).max(0.0);
    let cone = (-((x - lx - below * 0.15).abs() / (0.08 + below * 0.55)).powi(2)).exp()
        * (-below / 0.9).exp();
    let light = power * (0.9 * (-dl / 0.09).exp() + 0.35 * (-dl / 0.25).exp() + 0.2 * cone);

    // Фон: ночь и туман, который светится там, куда достаёт свет.
    let mut c = NIGHT + FOG * (light * 0.55);
    // Ровный слабый туман, чтобы тёмные силуэты читались на фоне.
    c += FOG * (0.05 + 0.05 * fbm(x * 2.0 + p.t * 0.02, y * 3.0, 3));

    // Силуэты (провод, ветки, столб) в буквенном режиме рисуются линиями.
    let mut line: Option<(char, Rgb)> = None;

    // Провод: провисает от столба вправо.
    let [w0, w1] = p.wire;
    if x > w0.0 && x < w1.0 {
        let u = (x - w0.0) / (w1.0 - w0.0);
        let wy = lerp(w0.1, w1.1, u) + 0.03 * 4.0 * u * (1.0 - u);
        let k = 1.0 - sstep(px.cell_h * 0.3, px.cell_h * 0.6, (y - wy).abs());
        // Провод всегда темнее тумана, рядом со светом слегка поблёскивает.
        c = mix(c, BRANCH + LIGHT * (0.12 * clamp01(light)), k * 0.9);
        if k > 0.5 {
            line = Some(('_', SILHOUETTE_INK * (0.6 + light)));
        }
    }

    // Ветки внизу слева: тёмные, сверху припорошены инеем.
    let mut ink: f32 = 0.0;
    let mut frost: f32 = 0.0;
    for s in &p.branches {
        let w = s.w.max(px.cell_w * 0.5);
        if x > s.a.0.max(s.b.0) + w || y < s.a.1.min(s.b.1) - w || y > s.a.1.max(s.b.1) + w {
            continue;
        }
        let k = stroke(x, y, s.a, s.b, w);
        if k > 0.5 && k > ink {
            line = Some((line_glyph(s.a, s.b), SILHOUETTE_INK * (0.7 + light)));
        }
        ink = ink.max(k);
        // Верхний край ветки: здесь ветка есть, а чуть ниже по линии уже середина.
        let lower = stroke(x, y + w * 0.7, s.a, s.b, w);
        frost = frost.max(k * (1.0 - lower));
    }
    c = mix(c, BRANCH, ink);
    c = mix(c, SNOW * (0.22 + 0.5 * light), frost * 0.8);

    // Столб: металл, с одной стороны подсвечен фонарём.
    let mut pole: f32 = 0.0;
    for s in &p.pole {
        let k = stroke(x, y, s.a, s.b, s.w.max(px.cell_w * 0.6));
        if k > 0.5 && k > pole {
            line = Some((line_glyph(s.a, s.b), POLE * (1.2 + light)));
        }
        pole = pole.max(k);
    }
    if pole > 0.0 {
        let rim = clamp01((x - (p.left + 0.1)) * 8.0 + 0.3) * (0.3 + light);
        c = mix(c, POLE * (0.35 + 0.65 * rim) + WARM * (0.08 * light), pole);
    }

    // Плафон: вытянутый, слегка наклонённый, с раскалённой серединой.
    let (rx, ry) = {
        let (dx, dy) = (x - lx, y - ly);
        let (s, co) = (-0.2f32).sin_cos();
        (co * dx - s * dy, s * dx + co * dy)
    };
    let shell = sd_round_box(rx, ry, 0.07, 0.033, 0.03);
    if shell < 0.0 {
        let hot = clamp01(-shell / 0.02);
        c = mix(WARM * (0.6 * power + 0.1), CORE, hot * power);
    }
    // Свечение плафона в тумане.
    c += LIGHT * (power * (0.9 * (-shell.max(0.0) / 0.035).exp() + 0.35 * (-dl / 0.16).exp()));

    // Зелёный блик объектива: отражение фонаря через центр кадра.
    let (gx, gy) = (-lx * 0.75, 0.5 + (0.5 - ly) * 0.9);
    let dg = ((x - gx).powi(2) + ((y - gy) * 0.85).powi(2)).sqrt();
    c += FLARE * (power * (0.14 * (-dg / 0.2).exp() + 0.32 * (1.0 - sstep(0.012, 0.05, dg))));

    // Снег: виден там, где на него падает свет.
    let (flake, glyph) = snow(px, x, y, p);
    let lit = 0.035 + light * 2.4;
    c += SNOW * (flake * lit);
    if shell < 0.0 {
        // Плафон в буквах заливается плотными символами по яркости.
        line = None;
    }
    // Снежинка всегда рисуется своим символом: в темноте тускло, в свете ярко.
    if flake > 0.3 {
        return Shade {
            color: c,
            glyph,
            label: None,
            ink: Some(SNOW * (0.25 + 0.75 * clamp01(flake * lit * 1.5))),
        };
    }
    Shade {
        color: c,
        glyph: line.map(|l| l.0),
        label: None,
        ink: line.map(|l| l.1),
    }
}

/// Снег: три слоя с параллаксом. Ближний слой крупный и размытый, как боке.
fn snow(px: &Px, x: f32, y: f32, p: &Params) -> (f32, Option<char>) {
    // (размер ячейки, скорость падения, глубина, радиус, доля ячеек с хлопьем, размытие, символ)
    let layers: [(f32, f32, f32, f32, f32, f32, char); 3] = [
        (0.016, 0.07, 0.2, 0.0025, 0.12, 0.0, '.'),
        (0.03, 0.12, 0.5, 0.0045, 0.12, 0.3, '*'),
        (0.07, 0.2, 1.0, 0.012, 0.07, 0.8, 'o'),
    ];
    let wind = 0.02 + 0.3 * p.gust;
    let mut best: (f32, Option<char>) = (0.0, None);
    for (i, &(cell, fall, depth, radius, share, blur, glyph)) in layers.iter().enumerate() {
        let density = share * (1.0 + 2.0 * p.gust);
        let drift = wind * p.t * (0.4 + depth) - p.cam.0 * depth * 3.0;
        let column = ((x - drift) / cell).floor() as i32;
        let sway = 0.5 * cell * (p.t * 0.8 + hash1(column * 3 + i as i32) * 6.0).sin();
        let fall_y = y - p.t * fall * (1.0 + 0.5 * p.gust);
        let (u, v) = ((x - drift - sway) / cell, fall_y / cell);
        let id = (u.floor() as i32).wrapping_mul(7919)
            ^ (v.floor() as i32).wrapping_mul(104_729)
            ^ i as i32;
        if hash1(id) > density {
            continue;
        }
        let (ox, oy) = (0.25 + 0.5 * hash1(id + 1), 0.25 + 0.5 * hash1(id + 2));
        let d = ((fract(u) - ox).powi(2) + (fract(v) - oy).powi(2)).sqrt() * cell;
        let r = radius.max(px.cell_w * 0.6);
        // Резкий край у дальних хлопьев, мягкий у ближних.
        let edge = r * (1.0 - 0.7 * blur);
        let k = (1.0 - sstep(edge * 0.6, r, d)) * (0.55 + 0.45 * depth) * (1.0 - 0.35 * blur);
        if k > best.0 {
            best = (k, Some(glyph));
        }
    }
    best
}

/// Символ, который лучше всего рисует отрезок с таким наклоном (клетка вдвое выше ширины).
fn line_glyph(a: (f32, f32), b: (f32, f32)) -> char {
    use std::f32::consts::PI;
    let (dx, dy) = (b.0 - a.0, (b.1 - a.1) * 0.5);
    match dy.atan2(dx).rem_euclid(PI) {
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
        let mut s = Lamp;
        for (cols, rows) in [(60, 24), (200, 50)] {
            let mut f = Frame::new(cols, rows, false);
            for i in 0..60 {
                let t = i as f32 * DURATION / 60.0;
                s.render(&mut f, &Ctx::at(t, 60.0));
                assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
            }
        }
    }
}
