//! «Хиганбана»: светящиеся паучьи лилии ночью, ветер срывает лепестки.
//! Своя сцена asciikino.
//!
//! Таймлайн (24 секунды, зациклено):
//!    0.0 –  1.7  камера вылетает из гигантских букв
//!    1.5 –  6.0  цветы раскрываются: лепестки распрямляются, тычинки вытягиваются
//!    6.0 – 22.3  цветы качаются, медленно падают лепестки, свечение дышит в такт
//!   11.5 – 15.5  порыв ветра: лепестков больше, они летят наискосок
//!   22.3 – 24.0  камера влетает в буквы, цикл замыкается
//!
//! С флагом `-r` сцена бесконечная: цветы всегда раскрыты, качаются и роняют
//! лепестки без начала и конца, порывы ветра приходят сами.
//!
//! Каждая лилия: кольцо узких лепестков, закрученных назад, и длинные тычинки
//! с точкой на конце. Геометрия считается раз в кадр как набор отрезков,
//! а каждая клетка проверяет только отрезки цветков, в рамку которых попадает.
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;
use std::f32::consts::{PI, TAU};

const DURATION: f32 = 24.0;

const VOID: Rgb = Rgb::hex(8, 2, 10);
const HAZE: Rgb = Rgb::hex(70, 12, 50);
const PETAL: Rgb = Rgb::hex(255, 70, 170);
const PETAL_HOT: Rgb = Rgb::hex(255, 190, 235);
const STAMEN: Rgb = Rgb::hex(240, 130, 210);
const STEM: Rgb = Rgb::hex(90, 26, 70);
const GLOW: Rgb = Rgb::hex(255, 40, 150);

/// Где растут лилии: (x в долях полуширины экрана, y головки, радиус, яркость).
/// Сначала дальние, потом ближние, чтобы ближние рисовались поверх.
const LILIES: [(f32, f32, f32, f32); 22] = [
    // дальний ряд
    (-0.92, 0.52, 0.05, 0.45),
    (-0.6, 0.55, 0.045, 0.4),
    (-0.25, 0.52, 0.05, 0.45),
    (0.1, 0.56, 0.045, 0.4),
    (0.42, 0.53, 0.05, 0.45),
    (0.75, 0.56, 0.045, 0.4),
    (1.02, 0.52, 0.05, 0.45),
    // средний ряд
    (-0.8, 0.45, 0.085, 0.7),
    (-0.1, 0.44, 0.095, 0.75),
    (0.28, 0.5, 0.08, 0.7),
    (0.9, 0.43, 0.09, 0.75),
    // главные
    (-0.45, 0.33, 0.14, 1.0),
    (0.58, 0.3, 0.15, 1.0),
    // плотный нижний ряд, уходит за край кадра
    (-1.0, 0.78, 0.11, 0.85),
    (-0.7, 0.84, 0.12, 0.9),
    (-0.4, 0.76, 0.1, 0.8),
    (-0.12, 0.86, 0.12, 0.9),
    (0.15, 0.75, 0.1, 0.8),
    (0.42, 0.85, 0.12, 0.9),
    (0.68, 0.77, 0.1, 0.85),
    (0.95, 0.84, 0.12, 0.9),
    (0.0, 0.66, 0.08, 0.7),
];

/// Отрезок кривой цветка: концы, толщина, цвет и сила свечения.
#[derive(Clone, Copy)]
struct Seg {
    a: (f32, f32),
    b: (f32, f32),
    w: f32,
    color: Rgb,
    glow: f32,
}

impl Seg {
    fn new(a: (f32, f32), b: (f32, f32), w: f32, color: Rgb, glow: f32) -> Self {
        Self {
            a,
            b,
            w,
            color,
            glow,
        }
    }

    /// Пиксель далеко от рамки отрезка (с запасом `pad`): отрезок можно не проверять.
    #[inline]
    fn far(&self, x: f32, y: f32, pad: f32) -> bool {
        x < self.a.0.min(self.b.0) - pad
            || x > self.a.0.max(self.b.0) + pad
            || y < self.a.1.min(self.b.1) - pad
            || y > self.a.1.max(self.b.1) + pad
    }
}

/// Один цветок: рамка для быстрого отсева и его отрезки.
struct Lily {
    lo: (f32, f32),
    hi: (f32, f32),
    segs: Vec<Seg>,
    /// Сетка `GRID × GRID` над рамкой цветка: в каждой ячейке номера отрезков,
    /// которые могут её задеть (с учётом свечения). Клетка проверяет только их.
    grid: Vec<Vec<u16>>,
    /// Центр и радиус для мягкого свечения вокруг головки.
    center: (f32, f32),
    r: f32,
    bright: f32,
}

struct Params {
    t: f32,
    pulse: f32,
    lilies: Vec<Lily>,
    /// Падающие лепестки: центр, угол, размер, яркость.
    falling: Vec<((f32, f32), f32, f32, f32)>,
}

pub struct Lilies;

impl Scene for Lilies {
    fn title(&self) -> &'static str {
        "Хиганбана"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        64.0
    }

    fn source(&self) -> &'static str {
        include_str!("lilies.rs")
    }

    fn black_floor(&self) -> f32 {
        0.15
    }

    fn jitter(&self) -> f32 {
        0.15
    }

    fn zoom(&self, ctx: &Ctx) -> f32 {
        const MAX: f32 = 18.0;
        let k = (1.0 - sstep(0.15, 1.7, ctx.t)) + sstep(22.3, 24.0, ctx.t);
        MAX.powf(k)
    }

    fn zoom_center(&self, _ctx: &Ctx) -> (f32, f32) {
        (0.63, 0.32)
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        if ctx.endless {
            return "бесконечно";
        }
        match ctx.t {
            t if t < 1.7 => "из букв",
            t if t < 6.0 => "цветение",
            t if t < 11.5 => "тишина",
            t if t < 15.5 => "ветер",
            t if t < 22.3 => "лепестки",
            _ => "в буквы",
        }
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        // Движение идёт по непрерывным часам: в бесконечном режиме они не сбрасываются,
        // и на стыке кругов ничего не дёргается.
        let t = ctx.clock;
        let half = frame.aspect() * 0.5;
        let (bloom, gust) = if ctx.endless {
            // Без начала и конца: цветы всегда раскрыты, порывы ветра приходят сами,
            // примерно раз в 23 секунды и разной силы.
            let wave = (t * TAU / 23.0).sin() * 0.7 + (t * TAU / 9.7).sin() * 0.3;
            (1.0, sstep(0.55, 0.95, wave))
        } else {
            (
                0.35 + 0.65 * sstep(1.5, 6.0, t),
                sstep(11.5, 12.8, t) * (1.0 - sstep(14.0, 15.5, t)),
            )
        };
        let lilies = LILIES
            .iter()
            .enumerate()
            .map(|(i, &(fx, y, r, bright))| {
                let sway = (t * 0.9 + i as f32 * 1.7).sin() * 0.012
                    + gust * 0.03 * (t * 3.0 + i as f32).sin();
                build_lily(i as i32, (fx * half * 0.95 + sway, y), r, bright, bloom, t)
            })
            .collect();
        let p = Params {
            t,
            pulse: ctx.pulse(),
            lilies,
            falling: falling_petals(t, half, gust),
        };
        frame.shade(|px| shade(px, &p));
    }
}

/// Геометрия одной лилии. Настоящая хиганбана: соцветие из нескольких цветков,
/// смотрящих в разные стороны; у каждого узкие лепестки, сильно закрученные назад,
/// и длинные тычинки, которые дугой уходят вверх и в стороны.
fn build_lily(id: i32, (cx, cy): (f32, f32), r: f32, bright: f32, bloom: f32, t: f32) -> Lily {
    let mut segs = Vec::with_capacity(200);
    let w = (r * 0.05).max(0.002);
    let dim = 0.55 + 0.45 * bright;

    // Стебель вниз за край экрана.
    segs.push(Seg::new(
        (cx, cy + r * 0.2),
        (cx + 0.01 * (id as f32).sin(), 1.05),
        w * 1.2,
        STEM * dim,
        0.1,
    ));

    const FLORETS: i32 = 5;
    for f in 0..FLORETS {
        let hf = hash1(id * 53 + f);
        // Цветки смотрят в стороны и вверх; соцветие видно сбоку, поэтому по вертикали сжато.
        let dir = -PI * 0.5 + (f as f32 - 2.0) * 0.62 + (hf - 0.5) * 0.3;
        let (dx, dy) = (dir.cos(), dir.sin() * 0.7);
        let fc = (cx + dx * r * 0.28, cy + dy * r * 0.28);
        let side = if dx >= 0.0 { 1.0 } else { -1.0 };

        // Лепестки: узкие ленты, выходят из цветка веером почти прямо,
        // а к концу закручиваются назад в завиток.
        for k in 0..5 {
            let hk = hash1(id * 977 + f * 31 + k);
            let a0 = dir + (k as f32 - 2.0) * 0.38 + (hk - 0.5) * 0.25;
            let len = r * (0.85 + 0.3 * hk) * (0.5 + 0.5 * bloom);
            let curl = (3.4 + 1.0 * hk) * (0.4 + 0.6 * bloom) * side;
            let wave = 0.008 * r / 0.15 * (t * 1.1 + hk * 9.0).sin();
            let pts = arc_power(fc, a0, len, curl, 8, wave, 2.2);
            for (j, pair) in pts.windows(2).enumerate() {
                let along = j as f32 / 8.0;
                // Лепесток узкий: толще в первой трети, к кончику сходит на нет.
                let width = w * (0.35 + 0.75 * (along * PI).sin() * (1.0 - 0.5 * along));
                let color = mix(PETAL_HOT, PETAL, sstep(0.0, 0.6, along)) * dim;
                segs.push(Seg::new(pair[0], pair[1], width, color, 0.9));
            }
        }

        // Тычинки: длинные тонкие дуги, загибаются кверху; на конце пыльник.
        for k in 0..4 {
            let hk = hash1(id * 131 + f * 17 + k);
            let a0 = dir + (k as f32 - 1.5) * 0.22 + (hk - 0.5) * 0.2;
            let len = r * (1.25 + 0.55 * hk) * bloom;
            // Закрутка тянет кривую вверх: справа против часовой стрелки, слева по ней.
            let up = -(0.9 + 0.5 * hk) * side;
            let pts = arc(fc, a0, len, up, 6, 0.006 * (t * 1.7 + hk * 11.0).sin());
            for pair in pts.windows(2) {
                segs.push(Seg::new(pair[0], pair[1], w * 0.32, STAMEN * dim, 0.3));
            }
            let tip = pts[pts.len() - 1];
            segs.push(Seg::new(
                tip,
                (tip.0 + 0.0008, tip.1),
                w * 0.8,
                PETAL_HOT * dim,
                0.6,
            ));
        }
    }

    let reach = r * 1.9;
    let lo = (cx - reach, cy - reach * 1.1);
    let hi = (cx + reach, cy + reach * 0.8);
    let grid = build_grid(&segs, lo, hi, r * 0.36);
    Lily {
        lo,
        hi,
        segs,
        grid,
        center: (cx, cy),
        r,
        bright,
    }
}

const GRID: usize = 12;

fn build_grid(segs: &[Seg], lo: (f32, f32), hi: (f32, f32), pad: f32) -> Vec<Vec<u16>> {
    let mut grid = vec![Vec::new(); GRID * GRID];
    let (cw, ch) = ((hi.0 - lo.0) / GRID as f32, (hi.1 - lo.1) / GRID as f32);
    let cell =
        |v: f32, o: f32, step: f32| (((v - o) / step).floor().max(0.0) as usize).min(GRID - 1);
    for (i, s) in segs.iter().enumerate() {
        let pad = pad + s.w;
        let (x0, x1) = (s.a.0.min(s.b.0) - pad, s.a.0.max(s.b.0) + pad);
        let (y0, y1) = (s.a.1.min(s.b.1) - pad, s.a.1.max(s.b.1) + pad);
        if x1 < lo.0 || x0 > hi.0 || y1 < lo.1 || y0 > hi.1 {
            continue;
        }
        for gy in cell(y0, lo.1, ch)..=cell(y1, lo.1, ch) {
            for gx in cell(x0, lo.0, cw)..=cell(x1, lo.0, cw) {
                grid[gy * GRID + gx].push(i as u16);
            }
        }
    }
    grid
}

/// Дуга из точки `c` под углом `ang` длиной `len`, направление поворачивается
/// всего на `curl` радиан; `wave` добавляет волнистость, как у края лепестка.
fn arc(c: (f32, f32), ang: f32, len: f32, curl: f32, steps: usize, wave: f32) -> Vec<(f32, f32)> {
    arc_power(c, ang, len, curl, steps, wave, 1.0)
}

/// Как [`arc`], но закрутка нарастает к концу со степенью `power`:
/// при `power > 1` основание почти прямое, а кончик скручивается в завиток.
fn arc_power(
    c: (f32, f32),
    ang: f32,
    len: f32,
    curl: f32,
    steps: usize,
    wave: f32,
    power: f32,
) -> Vec<(f32, f32)> {
    let mut pts = Vec::with_capacity(steps + 1);
    let (mut x, mut y) = c;
    let step = len / steps as f32;
    pts.push((x, y));
    for i in 0..steps {
        let a = ang + curl * ((i as f32 + 0.5) / steps as f32).powf(power);
        let wob = wave * ((i as f32) * 2.1).sin();
        x += a.cos() * step - a.sin() * wob;
        y += a.sin() * step + a.cos() * wob;
        pts.push((x, y));
    }
    pts
}

/// Падающие лепестки: каждый падает по своей траектории, кружится и раскачивается.
fn falling_petals(t: f32, half: f32, gust: f32) -> Vec<((f32, f32), f32, f32, f32)> {
    let count = 26;
    (0..count)
        .map(|i| {
            let speed = 0.06 + 0.06 * hash1(i * 3);
            let phase = hash1(i * 3 + 1);
            let k = fract(phase + t * speed);
            let x0 = (hash1(i * 3 + 2) - 0.5) * 2.4 * half;
            let drift = 0.08 * (t * 0.8 + i as f32).sin() + gust * 0.35 * k;
            let pos = (x0 + drift, -0.05 + 1.1 * k);
            let spin = t * (1.5 + 2.0 * hash1(i * 5)) + i as f32;
            let size = 0.013 + 0.012 * hash1(i * 5 + 1);
            let shown = if i < 14 { 1.0 } else { gust };
            (pos, spin, size, shown)
        })
        .collect()
}

#[inline]
fn seg_dist(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (bx, by) = (b.0 - a.0, b.1 - a.1);
    let (px, py) = (x - a.0, y - a.1);
    let h = clamp01((px * bx + py * by) / (bx * bx + by * by + 1e-9));
    ((px - bx * h).powi(2) + (py - by * h).powi(2)).sqrt()
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);

    // Фон: почти чёрный, к середине розовая дымка, дышит в такт.
    let haze = (-((y - 0.55) / 0.25).powi(2)).exp();
    let mut c = VOID + HAZE * (haze * (0.5 + 0.15 * p.pulse));
    // Редкие розовые искры в воздухе.
    let h = hash2(px.col as i32 * 9 + 2, px.row as i32 * 5 + 11);
    if h < 0.006 {
        c += PETAL * (0.4 * (0.5 + 0.5 * (p.t * 2.0 + h * 900.0).sin()));
    }

    // Внизу клумба уходит в розовый туман.
    c += PETAL * (0.18 * sstep(0.55, 1.0, y));

    let mut glyph = None;
    for lily in &p.lilies {
        if x < lily.lo.0 || x > lily.hi.0 || y < lily.lo.1 || y > lily.hi.1 {
            continue;
        }
        // Мягкое свечение вокруг головки.
        let dc = ((x - lily.center.0).powi(2) + (y - lily.center.1).powi(2)).sqrt();
        c += GLOW * (0.3 * lily.bright * (-dc / (lily.r * 0.8)).exp() * (0.85 + 0.25 * p.pulse));
        let glow_r = lily.r * 0.12;
        let pad = glow_r * 3.0;
        let mut best = f32::MAX; // насколько пиксель «внутри» ближайшего отрезка
        let mut hit: Option<&Seg> = None;
        let mut glow: f32 = 0.0;
        let gx = (((x - lily.lo.0) / (lily.hi.0 - lily.lo.0) * GRID as f32) as usize).min(GRID - 1);
        let gy = (((y - lily.lo.1) / (lily.hi.1 - lily.lo.1) * GRID as f32) as usize).min(GRID - 1);
        for &i in &lily.grid[gy * GRID + gx] {
            let seg = &lily.segs[i as usize];
            if seg.far(x, y, pad) {
                continue;
            }
            let d = seg_dist(x, y, seg.a, seg.b);
            let w = seg.w.max(px.cell_w * 0.4);
            if d - w < best {
                best = d - w;
                hit = Some(seg);
            }
            // Свечение: берём самый сильный ближний отрезок, без экспоненты на каждый.
            glow = glow.max(seg.glow * (1.0 - d / pad).max(0.0));
        }
        c += GLOW * (glow * glow * 0.4 * lily.bright);
        if let Some(seg) = hit {
            let w = seg.w.max(px.cell_w * 0.4);
            let ink = 1.0 - sstep(-0.45 * w, 0.0, best);
            c = mix(c, seg.color, ink);
            if ink > 0.5 && seg.glyph_ok() {
                glyph = Some(line_glyph(seg.a, seg.b));
            }
        }
    }

    // Падающие лепестки поверх всего.
    for &((fx, fy), spin, size, shown) in &p.falling {
        if shown <= 0.0 || (x - fx).abs() > size * 2.0 || (y - fy).abs() > size * 2.0 {
            continue;
        }
        let (dx, dy) = (x - fx, y - fy);
        let (s, co) = spin.sin_cos();
        let (u, v) = (co * dx + s * dy, -s * dx + co * dy);
        // Лепесток: вытянутый эллипс, «переворачивается» при вращении.
        let flip = 0.35 + 0.65 * (spin * 0.7).cos().abs();
        let e = (u / size).powi(2) + (v / (size * 0.45 * flip)).powi(2);
        if e < 1.0 {
            c = mix(c, mix(PETAL, PETAL_HOT, 0.3), shown * (1.0 - e.powi(3)));
        }
        c += GLOW * (shown * 0.25 * (-e.sqrt() / 1.2).exp());
    }

    Shade {
        color: c,
        glyph,
        label: None,
        ink: None,
    }
}

impl Seg {
    /// Символом-линией рисуем только тонкие тычинки и стебли, лепестки остаются заливкой.
    fn glyph_ok(&self) -> bool {
        self.glow < 0.5
    }
}

/// Символ, который лучше всего рисует отрезок с таким наклоном.
fn line_glyph(a: (f32, f32), b: (f32, f32)) -> char {
    // Клетка вдвое выше ширины: наклон считаем в клетках.
    let (dx, dy) = (b.0 - a.0, (b.1 - a.1) * 0.5);
    let ang = dy.atan2(dx).rem_euclid(PI);
    match ang {
        a if !(PI / 8.0..PI * 7.0 / 8.0).contains(&a) => '-',
        a if a < PI * 3.0 / 8.0 => '\\',
        a if a < PI * 5.0 / 8.0 => '|',
        _ => '/',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Lilies;
        for (cols, rows) in [(60, 24), (200, 50)] {
            let mut f = Frame::new(cols, rows, false);
            for i in 0..48 {
                let t = i as f32 * DURATION / 48.0;
                s.render(&mut f, &Ctx::at(t, 64.0));
                assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
            }
        }
    }

    #[test]
    fn line_glyphs_follow_direction() {
        assert_eq!(line_glyph((0.0, 0.0), (1.0, 0.0)), '-');
        assert_eq!(line_glyph((0.0, 0.0), (0.0, 1.0)), '|');
        assert_eq!(line_glyph((0.0, 0.0), (1.0, 2.0)), '\\');
        assert_eq!(line_glyph((0.0, 0.0), (1.0, -2.0)), '/');
    }
}
