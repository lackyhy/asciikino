//! «Крыша»: вечер на крыше высотки, идёт снег, город зажигает окна.
//! Своя сцена asciikino, не по мотивам роликов.
//!
//! Таймлайн (30 секунд, зациклено):
//!    0.0 –  1.7  камера вылетает из гигантских букв
//!    1.7 – 22.0  закат догорает: небо остывает от оранжевого к синему, проступают звёзды,
//!                окна в городе загораются одно за другим
//!   10.8 – 12.4  неоновая вывеска «ASCII» моргает и загорается
//!   13.2 – 14.6  под ней так же загорается ник «Lcky»
//!    7.0 – 25.0  по небу пролетает самолёт
//!   17.0 – 22.5  порыв ветра: метель
//!   28.3 – 30.0  камера влетает в буквы, цикл замыкается
//!
//! С флагом `-r`: вечный вечер со снегом, метель и самолёт приходят сами.
//!
//! На всём копится снег: на парапете, перилах, антенне и кондиционере.
//! Под вывеской «ASCII» горит ник автора: «Lcky».
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::starfield;
use super::{Ctx, Scene};
use crate::engine::font;
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;

const DURATION: f32 = 30.0;
const HORIZON: f32 = 0.66;

const SKY_TOP_NIGHT: Rgb = Rgb::hex(10, 12, 34);
const SKY_MID_NIGHT: Rgb = Rgb::hex(34, 32, 78);
const SKY_LOW_NIGHT: Rgb = Rgb::hex(86, 60, 110);
const SKY_TOP_DUSK: Rgb = Rgb::hex(40, 50, 110);
const SKY_MID_DUSK: Rgb = Rgb::hex(150, 90, 140);
const SKY_LOW_DUSK: Rgb = Rgb::hex(255, 150, 100);
const CITY_GLOW: Rgb = Rgb::hex(255, 160, 110);
const MOON: Rgb = Rgb::hex(236, 232, 214);
const WARM_WINDOW: Rgb = Rgb::hex(255, 206, 130);
const COOL_WINDOW: Rgb = Rgb::hex(170, 210, 255);
const NEON: Rgb = Rgb::hex(255, 70, 170);
const NEON_NICK: Rgb = Rgb::hex(80, 225, 255);
const RED_LIGHT: Rgb = Rgb::hex(255, 40, 40);
const SNOW: Rgb = Rgb::hex(226, 232, 246);
const ROOF: Rgb = Rgb::hex(26, 26, 36);
const SILHOUETTE: Rgb = Rgb::hex(12, 12, 20);

/// Слой города: чем дальше, тем ниже дома, светлее дымка и медленнее параллакс.
struct Layer {
    slot: f32,
    h_min: f32,
    h_max: f32,
    color: Rgb,
    window: f32,
    parallax: f32,
    seed: i32,
    haze: f32,
}

const LAYERS: [Layer; 3] = [
    Layer {
        slot: 0.07,
        h_min: 0.05,
        h_max: 0.2,
        color: Rgb::hex(58, 56, 96),
        window: 0.006,
        parallax: 0.2,
        seed: 11,
        haze: 0.55,
    },
    Layer {
        slot: 0.11,
        h_min: 0.1,
        h_max: 0.34,
        color: Rgb::hex(34, 33, 62),
        window: 0.009,
        parallax: 0.45,
        seed: 37,
        haze: 0.3,
    },
    Layer {
        slot: 0.16,
        h_min: 0.14,
        h_max: 0.42,
        color: Rgb::hex(20, 20, 38),
        window: 0.013,
        parallax: 0.72,
        seed: 73,
        haze: 0.1,
    },
];

#[derive(Clone, Copy)]
struct Params {
    t: f32,
    pulse: f32,
    /// 1 на закате, 0 ночью.
    dusk: f32,
    /// Доля горящих окон.
    lit: f32,
    /// Яркость неона 0..1: «ASCII» и ник под ней.
    neon: f32,
    neon_nick: f32,
    /// Ветер: горизонтальная скорость снега и сила порыва.
    wind: f32,
    gust: f32,
    /// Камера медленно плывёт вправо.
    cam: f32,
    /// Сколько снега накопилось 0..1.
    snowpack: f32,
    /// Самолёт: координаты и видим ли.
    plane: (f32, f32, f32),
}

pub struct Roof;

impl Scene for Roof {
    fn title(&self) -> &'static str {
        "Крыша"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        70.0
    }

    fn source(&self) -> &'static str {
        include_str!("roof.rs")
    }

    fn jitter(&self) -> f32 {
        0.28
    }

    fn zoom(&self, ctx: &Ctx) -> f32 {
        const MAX: f32 = 18.0;
        let k = (1.0 - sstep(0.15, 1.7, ctx.t)) + sstep(28.3, 30.0, ctx.t);
        MAX.powf(k)
    }

    fn zoom_center(&self, _ctx: &Ctx) -> (f32, f32) {
        (0.5, 0.42)
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        if ctx.endless {
            return "бесконечно · снег";
        }
        match ctx.t {
            t if t < 1.7 => "из букв",
            t if t < 9.0 => "закат",
            t if t < 17.0 => "зажигаются окна",
            t if t < 22.5 => "метель",
            t if t < 28.3 => "ночь",
            _ => "в буквы",
        }
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        if ctx.endless {
            // Без начала и конца: вечер уже наступил, окна и неон горят, снег идёт всегда,
            // метель налетает сама примерно раз в 40 секунд, самолёт раз в 32 секунды,
            // камера медленно плывёт туда и обратно.
            use std::f32::consts::TAU;
            let c = ctx.clock;
            let gust = sstep(0.6, 0.95, (c * TAU / 41.0).sin());
            let plane_k = c.rem_euclid(32.0) / 18.0;
            let p = Params {
                t: c,
                pulse: ctx.pulse(),
                dusk: 0.22,
                lit: 0.75,
                neon: 1.0,
                neon_nick: 1.0,
                wind: 0.04 + 0.32 * gust,
                gust,
                cam: 0.06 * (c * TAU / 90.0).sin(),
                snowpack: 0.7,
                plane: (
                    -0.9 + 1.8 * plane_k,
                    0.17 - 0.05 * plane_k,
                    f32::from(plane_k < 1.0),
                ),
            };
            frame.shade(|px| shade(px, &p));
            return;
        }
        let t = ctx.t;
        let gust = sstep(17.0, 18.5, t) * (1.0 - sstep(21.0, 22.5, t));
        // Неон: перед тем как загореться, нервно моргает.
        let flicker = if (10.8..12.4).contains(&t) {
            f32::from(hash1((t * 14.0) as i32) > 0.45)
        } else {
            f32::from(t >= 12.4)
        };
        let plane_k = (t - 7.0) / 18.0;
        let p = Params {
            t,
            pulse: ctx.pulse(),
            dusk: 1.0 - sstep(1.0, 22.0, t),
            lit: 0.12 + 0.68 * sstep(3.0, 20.0, t),
            neon: flicker,
            neon_nick: if (13.2..14.6).contains(&t) {
                f32::from(hash1((t * 17.0) as i32 + 99) > 0.4)
            } else {
                f32::from(t >= 14.6)
            },
            wind: 0.04 + 0.32 * gust,
            gust,
            cam: -0.06 + 0.12 * (t / DURATION),
            snowpack: sstep(0.0, 28.0, t),
            plane: (
                -0.9 + 1.8 * plane_k,
                0.17 - 0.05 * plane_k,
                f32::from((0.0..1.0).contains(&plane_k)),
            ),
        };
        frame.shade(|px| shade(px, &p));
    }
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);
    let mut c = sky(x, y, px, p);
    for layer in &LAYERS {
        if let Some(b) = building(x + p.cam * layer.parallax, y, layer, p) {
            c = mix(b, sky_haze(y, p), layer.haze * (1.0 - 0.4 * (1.0 - p.dusk)));
        }
    }
    // Небоскрёб и дом с вывеской стоят перед остальным городом.
    let (lc, sign) = landmarks(c, x + p.cam * 0.8, y, px, p);
    c = lc;
    // Световое загрязнение над городом.
    c += CITY_GLOW * (0.22 * (1.0 - p.dusk * 0.6) * (-(HORIZON + 0.08 - y).abs() / 0.09).exp());

    c = rooftop(c, x + p.cam, y, px, p);

    let (flake, glyph) = snow(px, x, y, p);
    c = mix(c, SNOW, flake);
    let mut s = Shade::color(c * (1.0 + 0.06 * p.pulse));
    if flake > 0.55 {
        s.glyph = glyph;
    } else {
        s.label = sign;
    }
    s
}

fn sky_haze(y: f32, p: &Params) -> Rgb {
    let low = mix(SKY_LOW_NIGHT, SKY_LOW_DUSK, p.dusk);
    mix(low, CITY_GLOW * 0.5, sstep(0.4, HORIZON + 0.1, y) * 0.4)
}

fn sky(x: f32, y: f32, px: &Px, p: &Params) -> Rgb {
    let g = clamp01(y / HORIZON);
    let top = mix(SKY_TOP_NIGHT, SKY_TOP_DUSK, p.dusk);
    let mid = mix(SKY_MID_NIGHT, SKY_MID_DUSK, p.dusk);
    let low = mix(SKY_LOW_NIGHT, SKY_LOW_DUSK, p.dusk);
    let mut c = mix(top, mid, sstep(0.0, 0.7, g));
    c = mix(c, low, sstep(0.55, 1.0, g));
    // Перистые облака, подсвеченные закатом снизу.
    let cl = fbm(x * 2.5 + p.t * 0.01, y * 9.0, 4);
    c = mix(
        c,
        mix(Rgb::hex(70, 60, 100), Rgb::hex(255, 140, 120), p.dusk),
        sstep(0.55, 0.8, cl) * 0.45 * g,
    );

    // Звёзды проступают по мере того, как темнеет.
    c += starfield(px, p.t, 0.02 * (1.0 - p.dusk)) * (1.0 - g);

    // Луна сквозь дымку.
    let (mx, my) = (-0.42, 0.16);
    let d = ((x - mx).powi(2) + (y - my).powi(2)).sqrt();
    c += MOON * (0.3 * (-(d - 0.03).max(0.0) / 0.07).exp() * (1.0 - 0.5 * p.dusk));
    c = mix(c, MOON, 1.0 - sstep(0.026, 0.031, d));

    // Самолёт: белый строб и красный бортовой огонь.
    let (ax, ay, on) = p.plane;
    if on > 0.0 {
        let strobe = f32::from(fract(p.t * 0.9) < 0.08);
        for (ox, col, k) in [(0.0, Rgb::WHITE, strobe), (0.012, RED_LIGHT, 0.7)] {
            let dd = ((x - ax - ox).powi(2) + (y - ay).powi(2)).sqrt();
            c += col * (k * 1.6 * (-dd / 0.004).exp());
        }
    }
    c
}

/// Дом слоя `layer` в точке, если он там есть: силуэт с горящими окнами.
fn building(x: f32, y: f32, l: &Layer, p: &Params) -> Option<Rgb> {
    // Два ряда домов со сдвигом на полслота, чтобы город был плотным.
    let mut best: Option<(f32, f32, f32, i32)> = None;
    for k in 0..2 {
        let u = x / l.slot + k as f32 * 0.5;
        let slot = u.floor() as i32 * 2 + k + l.seed * 1000;
        let width = 0.55 + 0.4 * hash1(slot);
        let local = fract(u) - 0.5;
        if local.abs() > width * 0.5 {
            continue;
        }
        let h = lerp(l.h_min, l.h_max, hash1(slot + 7).powf(1.4));
        let mut top = HORIZON + 0.06 - h;
        // Форма крыши: ступенька или шпиль.
        let kind = hash1(slot + 13);
        if kind > 0.7 && local.abs() > width * 0.25 {
            top += h * 0.18;
        } else if kind < 0.12 && local.abs() < 0.04 {
            top -= h * 0.25;
        }
        if y >= top && best.is_none_or(|b| top < b.0) {
            best = Some((top, local + width * 0.5, width, slot));
        }
    }
    let (top, lx, _, slot) = best?;
    let mut c = l.color * (0.9 + 0.2 * (lx / 0.5));

    // Окна: сетка, каждое со своей вероятностью гореть.
    let ws = l.window;
    let (gx, gy) = (lx * l.slot / ws, (y - top - ws) / (ws * 1.5));
    if gy > 0.0 {
        let (wx, wy) = (fract(gx), fract(gy));
        if (0.2..0.8).contains(&wx) && (0.25..0.8).contains(&wy) {
            let id = (gx.floor() as i32) * 131 + (gy.floor() as i32) * 977 + slot * 17;
            let h = hash1(id);
            // Некоторые окна иногда гаснут и зажигаются.
            let blink = hash2(id, (p.t * 0.25 + h * 9.0) as i32) > 0.08;
            if h < p.lit && blink {
                let col = if hash1(id + 5) > 0.8 {
                    COOL_WINDOW
                } else {
                    WARM_WINDOW
                };
                c = col * (0.55 + 0.45 * hash1(id + 3));
            }
        }
    }
    Some(c)
}

/// Небоскрёб со шпилем и красным огнём, и дом с неоновой вывеской «ASCII».
fn landmarks(mut c: Rgb, x: f32, y: f32, px: &Px, p: &Params) -> (Rgb, Option<char>) {
    // Небоскрёб справа.
    let (tx, top) = (0.3, 0.16);
    let half = 0.055 - 0.012 * (1.0 - sstep(top, top + 0.08, y));
    if (x - tx).abs() < half && y > top {
        c = Rgb::hex(24, 24, 44) * (0.85 + 0.3 * ((x - tx) / half + 1.0) * 0.5);
        // Вертикальные полосы окон.
        let band = fract((x - tx) / 0.012);
        if band > 0.55
            && fract(y / 0.016) > 0.3
            && hash2((x / 0.012) as i32, (y / 0.016) as i32) < p.lit
        {
            c = COOL_WINDOW * 0.6;
        }
    }
    // Шпиль и огонь на нём.
    if (x - tx).abs() < (px.cell_w * 0.6).max(0.003) && (0.05..top).contains(&y) {
        c = Rgb::hex(30, 30, 50);
    }
    let blink = (-(p.t % 1.7) / 0.25).exp();
    let d = ((x - tx).powi(2) + (y - 0.05).powi(2)).sqrt();
    c += RED_LIGHT * (blink * (1.4 * (-d / 0.006).exp() + 0.3 * (-d / 0.04).exp()));

    // Дом с неоном слева.
    let (bx, btop) = (-0.42, 0.28);
    if (x - bx).abs() < 0.16 && y > btop {
        c = Rgb::hex(28, 26, 48);
    }
    // Вывески: «ASCII» розовым и ник автора «Lcky» голубым под ней.
    let (sx, sy) = (bx - 0.13, btop + 0.035);
    let (c, a) = neon_text(
        c,
        x,
        y,
        px,
        "ASCII",
        (sx, sy),
        (0.052, 0.104),
        NEON,
        p.neon,
        p.pulse,
    );
    let (c, b) = neon_text(
        c,
        x,
        y,
        px,
        "Lcky",
        (sx + 0.03, sy + 0.125),
        (0.05, 0.1),
        NEON_NICK,
        p.neon_nick,
        p.pulse,
    );
    (c, a.or(b))
}

/// Неоновая надпись. В крупной сетке буквы рисуются по растру шрифта, а в мелкой
/// (меньше 5 клеток на букву) пишутся настоящими символами, по одному на клетку,
/// иначе текст расплывается в кляксы. Вокруг мягкий ореол.
#[allow(clippy::too_many_arguments)]
fn neon_text(
    mut c: Rgb,
    x: f32,
    y: f32,
    px: &Px,
    text: &str,
    (sx, sy): (f32, f32),
    (cw, ch): (f32, f32),
    color: Rgb,
    on: f32,
    pulse: f32,
) -> (Rgb, Option<char>) {
    let n = text.len() as f32;
    let (u, v) = ((x - sx) / cw, (y - sy) / ch);
    let glow_d = ((x - (sx + cw * n * 0.5)).abs() - cw * n * 0.52)
        .max(0.0)
        .hypot(((y - (sy + ch * 0.5)).abs() - ch * 0.5).max(0.0));
    c += color * (on * 0.35 * (-glow_d / 0.035).exp() * (0.85 + 0.3 * pulse));
    if !(u >= 0.0 && u < n && (0.0..1.0).contains(&v)) {
        return (c, None);
    }
    let bright = mix(color * 0.22, color * (1.2 + 0.3 * pulse), on);
    let chr = text.as_bytes()[u as usize] as char;
    let literal = cw / px.cell_w < 5.0 || ch / px.row_h < 2.5;
    if literal {
        // Слово целиком, буквы подряд, по центру вывески.
        let start = sx + cw * n * 0.5 - px.cell_w * n * 0.5;
        let k = ((x - start) / px.cell_w).floor();
        // Ровно одна текстовая строка: та, в которую попадает середина вывески.
        if (y / px.row_h).floor() == ((sy + ch * 0.5) / px.row_h).floor() {
            if (0.0..n).contains(&k) {
                return (bright, Some(text.as_bytes()[k as usize] as char));
            }
            return (c, Some(' '));
        }
        return (c, None);
    }
    let fx = (fract(u) * font::W as f32) as usize;
    let fy = (v * font::H as f32) as usize;
    if font::ink(chr, fx, fy) {
        c = bright;
    }
    (c, None)
}

/// Крыша, на которой мы стоим: парапет, перила, антенна и кондиционер.
fn rooftop(mut c: Rgb, x: f32, y: f32, px: &Px, p: &Params) -> Rgb {
    let snow_h = 0.004 + 0.012 * p.snowpack;
    let snow_cap = |c: Rgb, y: f32, top: f32| -> Rgb {
        if y < top && y > top - snow_h {
            SNOW * 0.85
        } else {
            c
        }
    };

    // Перила: стойки и поручень.
    let rail_top = 0.705;
    if (rail_top..0.79).contains(&y) && fract(x / 0.16) < 0.04 {
        c = SILHOUETTE;
    }
    if (y - rail_top).abs() < 0.004 {
        c = SILHOUETTE * 1.4;
    }
    c = snow_cap(c, y, rail_top - 0.004);

    // Парапет.
    let wall = 0.79;
    if y > wall {
        c = ROOF * (1.0 + 0.15 * noise(x * 30.0, y * 30.0));
    }
    c = snow_cap(c, y, wall);

    // Пол крыши под снегом.
    if y > 0.88 {
        let drift = fbm(x * 6.0, y * 20.0, 3);
        c = mix(
            ROOF * 0.8,
            SNOW * 0.7,
            clamp01(0.25 + 0.6 * p.snowpack * drift),
        );
    }

    // Кондиционер слева.
    let (ax0, ax1, ay0) = (-0.62, -0.42, 0.8);
    if (ax0..ax1).contains(&x) && (ay0..0.9).contains(&y) {
        c = Rgb::hex(48, 50, 60);
        if fract((x - ax0) / 0.012) < 0.3 && y > ay0 + 0.02 {
            c = c * 0.6;
        }
    }
    if (ax0..ax1).contains(&x) {
        c = snow_cap(c, y, ay0);
    }

    // Антенна справа: мачта, перекладины и красный огонь.
    let mx = 0.5;
    let mast = (px.cell_w * 1.2).max(0.006) * (1.0 + 0.6 * sstep(0.3, 0.9, y));
    if (x - mx).abs() < mast && (0.3..0.9).contains(&y) {
        c = SILHOUETTE;
    }
    for (by, w) in [(0.4, 0.05), (0.5, 0.04), (0.62, 0.07)] {
        if (y - by).abs() < 0.0045 && (x - mx).abs() < w {
            c = SILHOUETTE;
        }
        // Снег на перекладинах.
        if (y - (by - 0.006)).abs() < 0.002 + 0.002 * p.snowpack && (x - mx).abs() < w {
            c = SNOW * 0.75;
        }
    }
    let beat = (-(p.t % (60.0 / 35.0)) / 0.3).exp();
    let d = ((x - mx).powi(2) + (y - 0.29).powi(2)).sqrt();
    c += RED_LIGHT * (beat * (1.3 * (-d / 0.005).exp() + 0.25 * (-d / 0.05).exp()));

    c
}

/// Снег: три слоя хлопьев с параллаксом. Возвращает яркость хлопьев и символ для крупных.
fn snow(px: &Px, x: f32, y: f32, p: &Params) -> (f32, Option<char>) {
    let mut best: (f32, Option<char>) = (0.0, None);
    // (размер ячейки, скорость падения, глубина, радиус, доля ячеек с хлопьем, символ)
    let layers: [(f32, f32, f32, f32, f32, char); 3] = [
        (0.014, 0.09, 0.25, 0.0035, 0.10, '.'),
        (0.026, 0.14, 0.5, 0.005, 0.08, '+'),
        (0.05, 0.22, 0.85, 0.008, 0.06, '*'),
    ];
    for (i, &(cell, fall, depth, radius, share, glyph)) in layers.iter().enumerate() {
        let density = share * (1.0 + 2.2 * p.gust);
        let drift = p.wind * p.t * (0.5 + depth) + p.cam * depth;
        let column = ((x - drift) / cell).floor() as i32;
        let sway = 0.6 * cell * (p.t * 0.9 + hash1(column * 3 + i as i32) * 6.0).sin();
        let (u, v) = (
            (x - drift - sway) / cell,
            (y - p.t * fall * (1.0 + 0.4 * p.gust)) / cell,
        );
        let id = (u.floor() as i32) * 7919 + (v.floor() as i32) * 104_729 + i as i32;
        if hash1(id) > density {
            continue;
        }
        let (ox, oy) = (0.25 + 0.5 * hash1(id + 1), 0.25 + 0.5 * hash1(id + 2));
        let d = ((fract(u) - ox).powi(2) + (fract(v) - oy).powi(2)).sqrt() * cell;
        let r = radius.max(px.cell_w * 0.6);
        let k = (1.0 - sstep(r * 0.5, r, d)) * (0.45 + 0.55 * depth);
        if k > best.0 {
            best = (k, Some(glyph));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Roof;
        let mut f = Frame::new(60, 24, false);
        for i in 0..60 {
            let t = i as f32 * DURATION / 60.0;
            s.render(&mut f, &Ctx::at(t, 70.0));
            assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
        }
    }
}
