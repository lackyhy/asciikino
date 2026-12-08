//! «Водопад»: пиксельный пейзаж, в котором по кругу сменяются времена года.
//! По мотивам ролика @dwcminh.ascii, написано заново.
//!
//! Слева рыжий утёс из песчаника, справа сиреневая скала со мхом, между ними
//! водопад, внизу туман брызг, озерцо, ручей, дерево и скамейка.
//!
//! Цикл 23 секунды, всё по непрерывным часам, поэтому с `-r` он просто идёт дальше:
//!    0.0 –  5.6  зима: снег на уступах, белое дерево, снегопад
//!    5.6 –  9.6  зимняя ночь: луна, звёзды
//!    9.6 – 10.6  снег тает, дерево розовеет
//!   10.6 – 17.2  весна: сакура в цвету, лепестки, птицы
//!   17.2 – 21.2  весенняя ночь: дерево сиреневое, светлячки
//!   21.2 – 23.0  снова зима
//!
//! Внизу, как в оригинале, строка состояния: сезон и счётчики частиц, справа время.
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{starfield, stroke};
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;

const DURATION: f32 = 23.0;

// Небо.
const SKY_SPRING_TOP: Rgb = Rgb::hex(95, 160, 230);
const SKY_SPRING_LOW: Rgb = Rgb::hex(195, 222, 245);
const SKY_WINTER_TOP: Rgb = Rgb::hex(165, 168, 212);
const SKY_WINTER_LOW: Rgb = Rgb::hex(236, 214, 226);
const SKY_NIGHT_TOP: Rgb = Rgb::hex(10, 16, 44);
const SKY_NIGHT_LOW: Rgb = Rgb::hex(38, 48, 92);
const CLOUD: Rgb = Rgb::hex(245, 248, 255);
const MOON: Rgb = Rgb::hex(250, 250, 240);
// Левый утёс: песчаник.
const SAND_HI: Rgb = Rgb::hex(240, 180, 115);
const SAND: Rgb = Rgb::hex(212, 138, 86);
const SAND_DARK: Rgb = Rgb::hex(150, 84, 60);
const SAND_WINTER: Rgb = Rgb::hex(178, 108, 98);
const CLIFF_SHADOW: Rgb = Rgb::hex(100, 82, 128);
// Правая скала.
const ROCK_HI: Rgb = Rgb::hex(132, 126, 180);
const ROCK: Rgb = Rgb::hex(100, 95, 148);
const ROCK_DARK: Rgb = Rgb::hex(62, 58, 104);
const MOSS: Rgb = Rgb::hex(96, 168, 60);
const MOSS_DARK: Rgb = Rgb::hex(52, 112, 46);
// Вода.
const WATER: Rgb = Rgb::hex(140, 182, 232);
const WATER_EDGE: Rgb = Rgb::hex(86, 118, 188);
const FOAM: Rgb = Rgb::hex(232, 242, 255);
const MIST: Rgb = Rgb::hex(218, 230, 246);
const POOL: Rgb = Rgb::hex(112, 172, 222);
// Земля.
const GRASS: Rgb = Rgb::hex(98, 172, 66);
const GRASS_DARK: Rgb = Rgb::hex(54, 118, 46);
const GRASS_HI: Rgb = Rgb::hex(150, 205, 84);
const SNOW: Rgb = Rgb::hex(232, 238, 248);
const SNOW_SHADOW: Rgb = Rgb::hex(170, 186, 222);
const PINE: Rgb = Rgb::hex(38, 92, 62);
const PINE_HI: Rgb = Rgb::hex(72, 138, 72);
const BARK: Rgb = Rgb::hex(82, 52, 40);
const WOOD: Rgb = Rgb::hex(128, 84, 50);
const STONE: Rgb = Rgb::hex(120, 120, 135);
// Дерево.
const PINK: Rgb = Rgb::hex(252, 168, 200);
const PINK_HI: Rgb = Rgb::hex(255, 222, 236);
const PINK_SHADOW: Rgb = Rgb::hex(200, 100, 150);
const FROST: Rgb = Rgb::hex(238, 243, 252);
const FROST_SHADOW: Rgb = Rgb::hex(150, 166, 212);
// Частицы.
const FIREFLY: Rgb = Rgb::hex(220, 255, 120);
const HUD: Rgb = Rgb::hex(230, 232, 240);

/// Ночной свет: всё синеет и темнеет.
const NIGHT: Rgb = Rgb::new(0.3, 0.37, 0.66);

struct Params {
    t: f32,
    /// Снег 0..1 (зима), ночь 0..1, цветение 0..1 (весна).
    snow: f32,
    night: f32,
    bloom: f32,
    /// Строка состояния: строка и столбец текста и символ.
    hud: Vec<(usize, usize, char)>,
    hd: bool,
    /// Растяжка раскладки по ширине: кадр оригинала вертикальный, а терминал широкий.
    sx: f32,
}

pub struct Waterfall;

impl Scene for Waterfall {
    fn title(&self) -> &'static str {
        "Водопад"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        72.0
    }

    fn source(&self) -> &'static str {
        include_str!("waterfall.rs")
    }

    fn jitter(&self) -> f32 {
        0.1
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        let (snow, night) = seasons(ctx.clock);
        match (snow > 0.5, night > 0.5) {
            (true, false) => "зима",
            (true, true) => "зимняя ночь",
            (false, false) => "весна",
            (false, true) => "весенняя ночь",
        }
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let t = ctx.clock;
        let (snow, night) = seasons(t);
        let text_rows = if frame.hd { frame.rows / 2 } else { frame.rows };
        let p = Params {
            t,
            snow,
            night,
            bloom: 1.0 - snow,
            hud: hud(t, snow, night, frame.cols, text_rows),
            hd: frame.hd,
            sx: (frame.aspect() / 0.834).clamp(1.0, 2.2).powf(0.8),
        };
        frame.shade(|px| shade(px, &p));
    }
}

/// Зима и ночь по времени цикла.
fn seasons(t: f32) -> (f32, f32) {
    let k = t.rem_euclid(DURATION);
    let snow = 1.0 - sstep(9.6, 10.6, k) + sstep(21.2, 22.4, k);
    let night = sstep(5.6, 6.4, k) * (1.0 - sstep(9.6, 10.4, k))
        + sstep(17.2, 17.9, k) * (1.0 - sstep(21.2, 22.2, k));
    (clamp01(snow), clamp01(night))
}

/// Строка состояния: подпись автора, сезон, счётчики и время.
fn hud(t: f32, snow: f32, night: f32, cols: usize, rows: usize) -> Vec<(usize, usize, char)> {
    let mut out = Vec::new();
    if rows < 8 || cols < 40 {
        return out;
    }
    let k = t.rem_euclid(DURATION);
    let tick = (t * 2.0).floor() as i32;
    let jitter = |base: f32, spread: f32, salt: i32| {
        (base + spread * (hash1(tick * 7 + salt) - 0.5)).round() as i32
    };
    let season = match (snow > 0.5, night > 0.5) {
        (true, false) => "winter",
        (true, true) => "winter night",
        (false, false) => "spring",
        (false, true) => "spring night",
    };
    let extra = match (snow > 0.5, night > 0.5) {
        (true, false) => format!("snowflakes {}", jitter(331.0, 12.0, 1)),
        (true, true) => format!("stars {}", jitter(130.0, 6.0, 2)),
        (false, false) => format!("petals {}", jitter(50.0, 8.0, 3)),
        (false, true) => format!("fireflies {}", jitter(14.0, 4.0, 4)),
    };
    let mut put = |row: usize, col: usize, s: &str| {
        for (i, ch) in s.chars().enumerate() {
            if ch != ' ' && col + i < cols {
                out.push((row, col + i, ch));
            }
        }
    };
    put(rows - 4, 2, "@Lcky");
    put(rows - 2, 2, season);
    put(rows - 2, 18, &format!("spray {}", jitter(42.0, 10.0, 5)));
    put(rows - 2, 30, &extra);
    let clock = format!("* t {k:05.2}s");
    put(1, cols.saturating_sub(clock.len() + 2), &clock);
    out
}

// ---------------------------------------------------------------- геометрия

/// Верх левого утёса и его край у водопада.
fn left_top(u: f32) -> f32 {
    if u < -0.417 {
        (0.108 + (u + 0.417) * 0.08).max(0.06)
    } else {
        0.108 + (u + 0.417) * 0.17
    }
}

fn left_edge(v: f32) -> f32 {
    -0.06 - (v - 0.18).max(0.0) * 0.06
}

/// Верх правой скалы и её край у водопада.
fn right_top(u: f32) -> f32 {
    (0.147 - (u - 0.14) * 0.06).max(0.08)
}

fn right_edge(v: f32) -> f32 {
    0.15 + (v - 0.18).max(0.0) * 0.05
}

const LIP: f32 = 0.178;
const POOL_TOP: f32 = 0.83;

/// Где начинается земля (по `x`): слева трава, посередине озерцо, справа берег.
fn ground(u: f32) -> f32 {
    let dip = (-((u - 0.05) / 0.14).powi(2)).exp();
    0.8 + 0.012 * (u * 9.0).sin() + 0.11 * dip + 0.05 * sstep(0.15, 0.3, u) * (1.0 - dip)
}

/// Центр и полуширина ручья на высоте `v`.
fn river(v: f32) -> (f32, f32) {
    let k = (v - 0.88).max(0.0);
    (0.02 + k * 1.5 + 0.015 * (v * 28.0).sin(), 0.035 + k * 0.35)
}

// ---------------------------------------------------------------- слои

fn sky(u: f32, ul: f32, v: f32, px: &Px, p: &Params) -> Rgb {
    let h = clamp01(v / 0.3);
    let day = mix(
        mix(SKY_SPRING_TOP, SKY_SPRING_LOW, h),
        mix(SKY_WINTER_TOP, SKY_WINTER_LOW, h),
        p.snow,
    );
    let night = mix(SKY_NIGHT_TOP, SKY_NIGHT_LOW, h);
    let mut c = mix(day, night, p.night);
    // Облака: пиксельные клубы над водопадом.
    let cl = fbm(u * 7.0 + p.t * 0.01, v * 11.0, 4)
        + 0.35 * (-((u - 0.02) / 0.14).powi(2) - ((v - 0.12) / 0.05).powi(2)).exp();
    let cloud = sstep(0.62, 0.7, cl);
    c = mix(c, mix(CLOUD, Rgb::hex(70, 80, 120), p.night), cloud * 0.9);
    // Звёзды и луна ночью.
    if p.night > 0.0 {
        c += starfield(px, p.t, 0.05) * (p.night * (1.0 - cloud));
        let d = ((u - 0.13 * p.sx).powi(2) + (v - 0.06).powi(2)).sqrt();
        c = mix(c, MOON, p.night * (1.0 - sstep(0.022, 0.026, d)));
        c += Rgb::hex(150, 170, 230) * (p.night * 0.35 * (-d / 0.06).exp());
    }
    // Птицы весенним днём: две «галочки».
    let day_spring = p.bloom * (1.0 - p.night);
    if day_spring > 0.0 {
        for i in 0..3 {
            let bx = 0.05 + 0.06 * i as f32 + 0.02 * (p.t * 0.3 + i as f32).sin();
            let by = 0.1 + 0.012 * i as f32 + 0.004 * (p.t * 4.0 + i as f32 * 2.0).sin();
            let (dx, dy) = (ul - bx, v - by);
            let wing = dy + 0.6 * dx.abs() - 0.004 * (p.t * 9.0 + i as f32).sin();
            if dx.abs() < 0.012 && wing.abs() < 0.0035 {
                c = mix(c, Rgb::hex(60, 60, 80), day_spring);
            }
        }
    }
    c
}

/// Сосны и лиственные деревья на краях утёсов.
fn treeline(c: Rgb, u: f32, v: f32, p: &Params) -> (Rgb, bool) {
    let sx = p.sx;
    let mut c = c;
    let mut hit = false;
    if v > 0.3 {
        return (c, hit);
    }
    // Сосны на левом утёсе.
    for i in 0..60 {
        let lx = -1.0 + i as f32 * 0.045 / sx + 0.015 * hash1(i * 3);
        if lx > -0.08 {
            break;
        }
        let tx = lx * sx;
        if (u - tx).abs() > 0.05 {
            continue;
        }
        let base = left_top(lx) + 0.008;
        let ht = 0.1 + 0.08 * hash1(i * 3 + 1);
        let top = base - ht;
        if v < top || v > base {
            continue;
        }
        let k = (v - top) / ht;
        // Ярусы: ширина пилой растёт к низу.
        let tier = fract(k * 4.0);
        let w = 0.004 + 0.034 * k * (0.5 + 0.5 * tier);
        if (u - tx).abs() < w {
            let lit = u < tx;
            let mut col = if lit { PINE_HI } else { PINE };
            // Снег лежит на верхушках ярусов.
            col = mix(
                col,
                if lit { SNOW } else { SNOW_SHADOW },
                p.snow * sstep(0.5, 0.15, tier),
            );
            c = col;
            hit = true;
        }
    }
    // Лиственные деревья на правой скале.
    for i in 0..16 {
        let lx = 0.22 + i as f32 * 0.075 / sx + 0.02 * hash1(i * 5);
        let tx = lx * sx;
        if (u - tx).abs() > 0.07 {
            continue;
        }
        let base = right_top(lx) + 0.004;
        let r = 0.035 + 0.02 * hash1(i * 5 + 1);
        let cy = base - 0.035 - r;
        if stroke(u, v, (tx, base), (tx, cy), 0.005) > 0.5 {
            c = BARK;
            hit = true;
        }
        let d = ((u - tx).powi(2) + ((v - cy) * 1.2).powi(2)).sqrt();
        let blob = d / r + 0.25 * (noise(u * 70.0, v * 70.0) - 0.5);
        if blob < 1.0 {
            let lit = clamp01(0.5 - (u - tx) / r * 0.4 - (v - cy) / r * 0.4);
            let leaf = mix(GRASS_DARK, GRASS_HI, lit);
            c = mix(leaf, mix(SNOW_SHADOW, SNOW, lit), p.snow * 0.9);
            hit = true;
        }
    }
    (c, hit)
}

/// Плиты камня: ячейки Вороного. Возвращает номер плиты, ширину щели до
/// соседней плиты и положение точки относительно центра плиты (в долях ячейки).
fn slabs(x: f32, y: f32, cw: f32, ch: f32, salt: i32) -> (i32, f32, (f32, f32)) {
    let (gx, gy) = (x / cw, y / ch);
    let (ix, iy) = (gx.floor() as i32, gy.floor() as i32);
    let (mut d1, mut d2) = (9.0f32, 9.0f32);
    let mut id = 0;
    let mut rel = (0.0, 0.0);
    for j in -1..=1 {
        for i in -1..=1 {
            let (cx, cy) = (ix + i, iy + j);
            let ox = cx as f32 + 0.15 + 0.7 * hash2(cx * 7 + salt, cy * 3);
            let oy = cy as f32 + 0.15 + 0.7 * hash2(cx * 5, cy * 11 + salt);
            let (dx, dy) = (gx - ox, gy - oy);
            let d = (dx * dx + dy * dy).sqrt();
            if d < d1 {
                d2 = d1;
                d1 = d;
                id = cx * 131 + cy * 17;
                rel = (dx, dy);
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    (id, d2 - d1, rel)
}

fn left_cliff(u: f32, ul: f32, v: f32, p: &Params) -> Rgb {
    // Плиты песчаника: неровные, скошенные, у каждой светлая кромка сверху
    // и тень снизу, между плитами тёмные щели.
    let (wx, wy) = (u + 0.03 * noise(v * 9.0, 3.0), v + 0.18 * ul);
    let (id, gap, rel) = slabs(wx, wy, 0.17, 0.085, 1);
    let tone = 0.86 + 0.24 * hash1(id);
    let mut c = mix(SAND, SAND_WINTER, p.snow) * tone;
    c = mix(
        c,
        SAND_HI * tone,
        sstep(0.0, -0.45, rel.1) * 0.65 * (1.0 - 0.5 * p.snow),
    );
    c = mix(
        c,
        SAND_DARK,
        sstep(0.1, 0.55, rel.1) * 0.5 + sstep(0.1, 0.6, rel.0) * 0.25,
    );
    // Снег копится на верхних кромках плит.
    let ledge = sstep(-0.35, -0.6, rel.1) * sstep(0.02, 0.1, gap);
    c = mix(c, SNOW, p.snow * ledge);
    if gap < 0.06 {
        c = SAND_DARK * (0.7 + 0.2 * tone);
    }
    // Пиксельный шум.
    c = c * (0.93 + 0.1 * hash2((u * 220.0) as i32, (v * 220.0) as i32));
    // К водопаду утёс уходит в сиреневую тень.
    let sh = sstep(left_edge(v) - 0.13, left_edge(v) - 0.01, ul);
    c = mix(c, CLIFF_SHADOW * (0.9 + 0.15 * tone), sh * 0.85);
    // Трава или снег на кромке.
    let top = left_top(ul);
    if v < top + 0.012 {
        c = mix(
            mix(GRASS, GRASS_HI, hash2((u * 200.0) as i32, 3)),
            SNOW,
            p.snow,
        );
    }
    c
}

fn right_cliff(u: f32, ul: f32, v: f32, p: &Params) -> Rgb {
    // Широкие вертикальные грани с тёмными расщелинами, кое-где сколы.
    // Сжатая по высоте сетка: плиты вытянуты в вертикальные колонны.
    let (id, gap, rel) = slabs(u + 0.02 * noise(v * 6.0, 1.0), v * 0.4, 0.085, 0.1, 7);
    let tone = 0.85 + 0.25 * hash1(id * 13);
    let grain = 0.9 + 0.18 * noise(u * 90.0, v * 5.0);
    let mut c = mix(ROCK_HI, ROCK, sstep(-0.4, 0.4, rel.0)) * (tone * grain);
    c = mix(c, ROCK_DARK, sstep(0.2, 0.6, rel.0) * 0.5);
    if gap < 0.07 {
        c = mix(
            ROCK_DARK * 0.85,
            SNOW,
            p.snow * 0.5 * sstep(-0.2, -0.5, rel.1),
        );
    }
    c = c * (0.93 + 0.1 * hash2((u * 220.0) as i32, (v * 220.0) as i32));
    // Край у водопада светлее: на него падают брызги.
    c = mix(
        c,
        ROCK_HI,
        sstep(right_edge(v) + 0.06, right_edge(v), ul) * 0.3,
    );
    let top = right_top(ul);
    // Мох свисает с кромки (зимой вместо него снег и сосульки).
    let strand = (u * 140.0).floor() as i32;
    let len = 0.03 + 0.22 * hash1(strand).powi(3) * sstep(0.6, 0.18, ul);
    let hang = v - top;
    if hang < len && hash1(strand * 7) > 0.35 {
        let k = hang / len;
        let moss = mix(
            MOSS,
            MOSS_DARK,
            hash2(strand, (v * 200.0) as i32) * 0.6 + k * 0.3,
        );
        let ice = mix(SNOW, SNOW_SHADOW, k);
        let a = if p.snow > 0.5 {
            sstep(1.0, 0.4, k) * 0.9
        } else {
            1.0
        };
        c = mix(c, mix(moss, ice, p.snow), a);
    }
    if v < top + 0.01 {
        c = mix(GRASS, SNOW, p.snow);
    }
    c
}

fn falls(u: f32, ul: f32, v: f32, p: &Params) -> Rgb {
    let (l, r) = (left_edge(v), right_edge(v));
    let k = (ul - l) / (r - l);
    let flow = v * 3.0 - p.t * 2.4;
    let s1 = noise(u * 95.0, flow * 1.3);
    let s2 = noise(u * 38.0 + 7.0, flow * 0.6);
    let streak = sstep(0.55, 0.85, s1 * 0.6 + s2 * 0.5);
    let mut c = mix(WATER, FOAM, streak * 0.85);
    // Края темнее, у кромки вода светлая и гладкая.
    c = mix(
        c,
        WATER_EDGE,
        sstep(0.25, 0.0, k) * 0.6 + sstep(0.8, 1.0, k) * 0.5,
    );
    c = mix(c, FOAM, sstep(LIP + 0.025, LIP, v) * 0.6);
    c
}

/// Туман брызг: клубы у подножия водопада.
fn mist(u: f32, v: f32, t: f32) -> f32 {
    let env = (-((u - 0.04) / 0.4).powi(2) - ((v - 0.79) / 0.12).powi(2)).exp();
    if env < 0.02 {
        return 0.0;
    }
    let n = fbm(u * 5.0 + t * 0.12, v * 7.0 - t * 0.25, 4);
    clamp01(env * (0.75 + 1.1 * (n - 0.35)))
}

fn land(u: f32, ul: f32, v: f32, p: &Params) -> Option<Rgb> {
    let g = ground(ul);
    // Озерцо под водопадом.
    let pool_k = (-((ul - 0.05) / 0.2).powi(2)).exp();
    let (rc, rw) = river(v);
    let in_river = v > 0.86 && (ul - rc).abs() < rw;
    if in_river || (v > POOL_TOP && v < g && pool_k > 0.3) {
        let rip = noise(u * 60.0 - p.t * 0.6, v * 140.0);
        let mut c = mix(POOL, FOAM, sstep(0.7, 0.85, rip) * 0.6);
        c = mix(c, Rgb::hex(170, 200, 230), p.snow * 0.4);
        if in_river && (ul - rc).abs() > rw - 0.01 {
            c = mix(c, mix(Rgb::hex(150, 105, 70), SNOW, p.snow), 0.7);
        }
        return Some(c);
    }
    if v < g {
        return None;
    }
    // Трава пикселями (зимой снег с голубыми тенями).
    let cell = hash2((u * 160.0) as i32, (v * 160.0) as i32);
    let blades = noise(u * 90.0, v * 40.0);
    let mut c = mix(GRASS_DARK, GRASS, sstep(0.3, 0.6, blades));
    c = mix(c, GRASS_HI, sstep(0.82, 0.95, cell));
    let snow = mix(
        SNOW_SHADOW,
        SNOW,
        sstep(0.25, 0.65, blades) * 0.8 + 0.2 * cell,
    );
    c = mix(c, snow, p.snow);
    // Кусты справа и камни слева.
    let bu = u - 0.38 * (p.sx - 1.0);
    let bush = ((bu - 0.38) / 0.09).powi(2) + ((v - 0.8) / 0.06).powi(2);
    if bush < 1.0 + 0.3 * (noise(u * 50.0, v * 50.0) - 0.5) {
        let lit = clamp01(0.6 - (bu - 0.38) * 4.0 - (v - 0.8) * 6.0);
        c = mix(
            mix(GRASS_DARK, GRASS_HI, lit),
            mix(SNOW_SHADOW, SNOW, lit),
            p.snow * 0.9,
        );
    }
    let stone = ((u + 0.37 * p.sx) / 0.05).powi(2) + ((v - 0.93) / 0.025).powi(2);
    if stone < 1.0 {
        c = mix(STONE, SNOW, p.snow * sstep(0.95, 0.91, v));
    }
    Some(c)
}

/// Дерево у скамейки: ствол, ветки и пышная крона из клубов.
fn tree(c: Rgb, u: f32, v: f32, p: &Params) -> Rgb {
    let mut c = c;
    let (bx, by) = (-0.215, 0.895);
    // Ствол и ветки.
    let limbs = [
        ((bx, by), (-0.205, 0.74), 0.02),
        ((-0.205, 0.76), (-0.27, 0.64), 0.008),
        ((-0.205, 0.75), (-0.13, 0.62), 0.008),
        ((-0.21, 0.72), (-0.2, 0.55), 0.007),
        ((-0.27, 0.66), (-0.33, 0.6), 0.005),
        ((-0.14, 0.64), (-0.08, 0.6), 0.005),
    ];
    let mut wood = 0.0f32;
    for &(a, b, w) in &limbs {
        wood = wood.max(stroke(u, v, a, b, w));
    }
    // Крона: клубы с тенью снизу справа.
    let (cx, cy) = (-0.19, 0.6);
    if (u - cx).abs() < 0.24 && (v - cy).abs() < 0.22 {
        let mut best = 0.0f32;
        let mut lit = 0.0;
        for i in 0..16 {
            let a = i as f32 * 2.4;
            let rr = 0.13 * hash1(i * 3).sqrt();
            let (ox, oy) = (cx + a.cos() * rr * 1.15, cy + a.sin() * rr * 0.95 - 0.01);
            let r = 0.06 + 0.035 * hash1(i * 3 + 1);
            let d = ((u - ox).powi(2) + (v - oy).powi(2)).sqrt() / r;
            let edge = d + 0.22 * (noise(u * 80.0 + i as f32, v * 80.0) - 0.5);
            let k = 1.0 - sstep(0.85, 1.0, edge);
            if k > best {
                best = k;
                lit = clamp01(0.55 - (u - ox) / r * 0.35 - (v - oy) / r * 0.45);
            }
        }
        if best > 0.0 {
            let speck = hash2((u * 260.0) as i32, (v * 260.0) as i32);
            let blossom = mix(
                mix(PINK_SHADOW, PINK, lit),
                PINK_HI,
                sstep(0.75, 0.95, speck) * lit,
            );
            let frost = mix(FROST_SHADOW, FROST, lit + 0.2 * speck);
            let leaf = mix(blossom, frost, p.snow);
            // Сквозь крону местами видны тёмные ветки.
            let show = if noise(u * 40.0, v * 40.0) < 0.42 {
                0.0
            } else {
                1.0
            };
            c = mix(c, leaf, best);
            wood *= 1.0 - best * show;
        }
    }
    if wood > 0.0 {
        let bark = BARK * (0.85 + 0.3 * noise(u * 200.0, v * 30.0));
        c = mix(c, bark, wood);
        // Зимой снег на верхней стороне веток.
        c = mix(c, SNOW, wood * p.snow * 0.35);
    }
    c
}

fn bench(c: Rgb, u: f32, v: f32, p: &Params) -> Rgb {
    if !(-0.175..-0.075).contains(&u) || !(0.86..0.945).contains(&v) {
        return c;
    }
    let mut c = c;
    let posts = [-0.165, -0.085];
    let mut hit = false;
    for &x in &posts {
        if (u - x).abs() < 0.006 {
            hit = true;
        }
    }
    let rails = [0.872, 0.885, 0.905];
    for &y in &rails {
        if (v - y).abs() < 0.005 && (-0.172..-0.078).contains(&u) {
            hit = true;
        }
    }
    if hit {
        let snow_top = rails.iter().any(|&y| (v - (y - 0.004)).abs() < 0.0025);
        c = WOOD * (0.85 + 0.3 * noise(u * 300.0, v * 50.0));
        if snow_top {
            c = mix(c, SNOW, p.snow);
        }
    }
    c
}

/// Частицы на сетке, которая сама едет: в каждой клетке одна частица.
fn drift(u: f32, v: f32, size: f32, vel: (f32, f32), t: f32, salt: i32, dot: f32) -> (f32, f32) {
    let (gu, gv) = ((u - vel.0 * t) / size, (v - vel.1 * t) / size);
    let (iu, iv) = (gu.floor() as i32, gv.floor() as i32);
    let h = hash2(iu * 3 + salt, iv * 5 - salt);
    let (ox, oy) = (
        0.2 + 0.6 * hash2(iu + salt * 7, iv),
        0.2 + 0.6 * hash2(iu, iv + salt * 7),
    );
    let sway = 0.15 * (t * 1.7 + h * 20.0).sin();
    let d = ((fract(gu) - ox - sway).powi(2) + (fract(gv) - oy).powi(2)).sqrt() * size;
    (1.0 - sstep(dot * 0.5, dot, d), h)
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (u, v) = (px.x, px.y);
    let ul = u / p.sx;
    let (l, r) = (left_edge(v), right_edge(v));

    // Фон: небо, утёсы, водопад.
    let mut water = false;
    let in_left = ul < l && v > left_top(ul);
    let in_right = ul > r && v > right_top(ul);
    let mut c = if in_left {
        left_cliff(u, ul, v, p)
    } else if in_right {
        right_cliff(u, ul, v, p)
    } else if v > LIP {
        water = true;
        falls(u, ul, v, p)
    } else {
        sky(u, ul, v, px, p)
    };
    let (tc, trees) = treeline(c, u, v, p);
    c = tc;

    // Озерцо, ручей и земля перед утёсами.
    if let Some(g) = land(u, ul, v, p) {
        c = g;
        water = water || v < ground(ul);
    }
    // Туман брызг поверх воды и низа утёсов.
    let m = mist(ul, v, p.t);
    c = mix(c, MIST, m * 0.85);

    // Дерево и скамейка не растягиваются, только сдвигаются вместе с раскладкой.
    c = tree(c, u + 0.2 * (p.sx - 1.0), v, p);
    c = bench(c, u + 0.125 * (p.sx - 1.0), v, p);

    // Ночь: всё синеет, вода остаётся светлее.
    // Ночью цвета выцветают и уходят в синеву.
    let sky_here = !trees && !in_left && !in_right && v < LIP + 0.01;
    if !sky_here && p.night > 0.0 {
        let grey = c.luma();
        let faded = mix(Rgb::new(grey, grey, grey), c, 0.55);
        let night = if water || m > 0.3 {
            Rgb::new(0.5, 0.56, 0.78)
        } else {
            NIGHT
        };
        c = mix(c, faded * night, p.night);
    }

    // Частицы.
    // Снег: два слоя, ближний крупнее и быстрее.
    if p.snow > 0.0 {
        let (a, ha) = drift(u, v, 0.05, (0.02, 0.09), p.t, 1, 0.004);
        let (b, hb) = drift(u, v, 0.08, (0.03, 0.15), p.t, 2, 0.006);
        let flake = (a * f32::from(ha > 0.5)).max(b * f32::from(hb > 0.6));
        c = mix(c, SNOW, flake * p.snow * 0.9);
    }
    // Лепестки летят от дерева вправо и вниз.
    if p.bloom > 0.0 {
        let env = (-((u + 0.05 * p.sx) / (0.3 * p.sx)).powi(2) - ((v - 0.72) / 0.2).powi(2)).exp();
        if env > 0.05 {
            let (a, h) = drift(u, v, 0.06, (0.05, 0.06), p.t, 3, 0.007);
            let petal = mix(PINK, PINK_HI, h) * lerp(1.0, 0.6, p.night);
            c = mix(c, petal, a * env * p.bloom * f32::from(h > 0.35));
        }
    }
    // Светлячки весенней ночью.
    let ff = p.bloom * p.night;
    if ff > 0.0 && v > 0.55 {
        let (a, h) = drift(u, v, 0.09, (0.01, -0.01), p.t, 4, 0.012);
        let blink = 0.5 + 0.5 * (p.t * 3.0 + h * 40.0).sin();
        c += FIREFLY * (a * ff * blink * f32::from(h > 0.55) * 1.2);
    }
    // Брызги у подножия водопада.
    if m > 0.2 {
        let (a, h) = drift(
            u,
            v,
            0.03,
            (0.04 * (ul - 0.04).signum(), -0.05),
            p.t,
            5,
            0.004,
        );
        c = mix(c, FOAM, a * f32::from(h > 0.6) * 0.8);
    }

    let mut s = Shade::color(c);
    // Строка состояния поверх кадра.
    let text_row = if p.hd { px.row / 2 } else { px.row };
    if !p.hd || px.row % 2 == 0 {
        if let Some(&(_, _, ch)) = p
            .hud
            .iter()
            .find(|&&(r, col, _)| r == text_row && col == px.col)
        {
            s.color = HUD;
            s.label = Some(ch);
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Waterfall;
        let mut f = Frame::new(80, 30, false);
        for i in 0..46 {
            s.render(&mut f, &Ctx::at(i as f32 * 0.5, 72.0));
            assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
        }
    }

    #[test]
    fn seasons_cycle() {
        assert_eq!(seasons(2.0), (1.0, 0.0));
        assert_eq!(seasons(8.0), (1.0, 1.0));
        assert_eq!(seasons(14.0), (0.0, 0.0));
        assert_eq!(seasons(19.0), (0.0, 1.0));
    }
}
