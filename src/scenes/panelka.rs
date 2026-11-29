//! «Панелька»: закат над спальным районом с крыши девятиэтажки.
//! Своя сцена asciikino.
//!
//! Таймлайн (32 секунды, зациклено):
//!    0.0 –  1.7  камера вылетает из гигантских букв
//!    1.7 – 28.0  солнце садится за соседнюю панельку, небо остывает
//!                от золотого к лиловым сумеркам, облака подсвечены снизу
//!    8.0 – 16.0  над районом пролетает стая голубей
//!   12.0 – 28.0  в окнах и в дальнем городе загораются огни
//!   16.0 – 30.0  по нашему парапету проходит кошка, садится и машет хвостом
//!   30.3 – 32.0  камера влетает в буквы, цикл замыкается
//!
//! С флагом `-r`: вечный золотой час, кошка сидит и машет хвостом, голуби пролетают сами.
//!
//! Слева крупно бетонная лифтовая будка с граффити, ржавыми перилами,
//! тарелками и антеннами. Всё, что смотрит на солнце, подсвечено по краю.
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::stroke;
use super::{Ctx, Scene};
use crate::engine::font;
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;

const DURATION: f32 = 32.0;
const HORIZON: f32 = 0.7;
/// Крыша соседней панельки.
const PANEL_ROOF: f32 = 0.645;
/// Верх нашего парапета.
const LEDGE: f32 = 0.86;

/// Палитры неба: «золотой час» и «сумерки».
const GOLD: [Rgb; 3] = [
    Rgb::hex(176, 84, 118),
    Rgb::hex(240, 118, 92),
    Rgb::hex(255, 172, 108),
];
const DUSK: [Rgb; 3] = [
    Rgb::hex(48, 42, 94),
    Rgb::hex(146, 78, 120),
    Rgb::hex(222, 122, 104),
];
const SUN: Rgb = Rgb::hex(255, 236, 180);
const SUN_GLOW: Rgb = Rgb::hex(255, 196, 120);
const CLOUD_DARK: Rgb = Rgb::hex(112, 60, 90);
const CLOUD_LIT: Rgb = Rgb::hex(255, 150, 112);
const CONCRETE: Rgb = Rgb::hex(196, 176, 178);
const RUST: Rgb = Rgb::hex(120, 62, 44);
const METAL: Rgb = Rgb::hex(38, 24, 28);
const RIM: Rgb = Rgb::hex(255, 150, 90);
const PAINT: Rgb = Rgb::hex(238, 238, 244);
const WINDOW_LIT: Rgb = Rgb::hex(255, 198, 118);
const CAT: Rgb = Rgb::hex(22, 14, 22);

#[derive(Clone, Copy)]
struct Params {
    t: f32,
    pulse: f32,
    /// Левый край экрана: будка привязана к нему при любых пропорциях.
    left: f32,
    right: f32,
    /// 0: золотой час, 1: сумерки.
    dusk: f32,
    sun: (f32, f32),
    /// Доля горящих окон.
    lit: f32,
    /// Кошка: положение, фаза шага, насколько села, взмах хвоста.
    cat: (f32, f32, f32, f32),
    /// Стая голубей: 0..1 пролёт через кадр, вне этого диапазона стаи нет.
    flock: f32,
}

pub struct Panelka;

impl Scene for Panelka {
    fn title(&self) -> &'static str {
        "Панелька"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        75.0
    }

    fn source(&self) -> &'static str {
        include_str!("panelka.rs")
    }

    fn jitter(&self) -> f32 {
        0.28
    }

    fn zoom(&self, ctx: &Ctx) -> f32 {
        const MAX: f32 = 18.0;
        let k = (1.0 - sstep(0.15, 1.7, ctx.t)) + sstep(30.3, 32.0, ctx.t);
        MAX.powf(k)
    }

    fn zoom_center(&self, _ctx: &Ctx) -> (f32, f32) {
        (0.58, 0.5)
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        if ctx.endless {
            return "бесконечно · золотой час";
        }
        match ctx.t {
            t if t < 1.7 => "из букв",
            t if t < 8.0 => "золотой час",
            t if t < 16.0 => "голуби",
            t if t < 24.0 => "кошка",
            t if t < 30.3 => "сумерки",
            _ => "в буквы",
        }
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let aspect = frame.aspect();
        let right = aspect * 0.5;
        if ctx.endless {
            // Без начала и конца: вечный золотой час. Кошка сидит на парапете
            // и машет хвостом, стая голубей пролетает раз в 22 секунды.
            let c = ctx.clock;
            let p = Params {
                t: c,
                pulse: ctx.pulse(),
                left: -right,
                right,
                dusk: 0.3,
                sun: (0.14, 0.6),
                lit: 0.14,
                cat: (0.16, 0.0, 1.0, (c * 2.2).sin()),
                flock: c.rem_euclid(22.0) / 8.0,
            };
            frame.shade(|px| shade(px, &p));
            return;
        }
        let t = ctx.t;
        // Кошка идёт справа налево по парапету, потом садится.
        let walk = clamp01((t - 16.0) / 8.0);
        let cat_x = lerp(right + 0.12, 0.16, walk * walk * (3.0 - 2.0 * walk));
        let p = Params {
            t,
            pulse: ctx.pulse(),
            left: -right,
            right,
            dusk: sstep(6.0, 28.0, t),
            sun: (0.14, lerp(0.5, 0.76, sstep(0.0, 29.0, t))),
            lit: 0.04 + 0.42 * sstep(12.0, 28.0, t),
            cat: (cat_x, t * 7.0, sstep(23.6, 24.6, t), (t * 2.2).sin()),
            flock: (t - 8.0) / 8.0,
        };
        frame.shade(|px| shade(px, &p));
    }
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);
    let mut c = sky(x, y, p);
    c = panel_house(c, x, y, p);
    c = wires(c, x, y, px, p);
    c = birds(c, x, y, p);
    c = ledge(c, x, y, p);
    c = cat(c, x, y, p);
    c = booth(c, x, y, px, p);
    Shade::color(c * (1.0 + 0.05 * p.pulse))
}

fn palette(p: &Params, i: usize) -> Rgb {
    mix(GOLD[i], DUSK[i], p.dusk)
}

fn sky(x: f32, y: f32, p: &Params) -> Rgb {
    let g = clamp01(y / HORIZON);
    let mut c = mix(palette(p, 0), palette(p, 1), sstep(0.0, 0.65, g));
    c = mix(c, palette(p, 2), sstep(0.55, 1.0, g));

    // Солнце и его ореол.
    let (sx, sy) = p.sun;
    let d = ((x - sx).powi(2) + (y - sy).powi(2)).sqrt();
    let fade = 1.0 - 0.6 * p.dusk;
    c += SUN_GLOW
        * ((0.8 * (-d / 0.06).exp() + 0.35 * (-d / 0.28).exp()) * fade * (1.0 + 0.15 * p.pulse));
    c = mix(c, SUN, (1.0 - sstep(0.032, 0.038, d)) * fade);

    // Облака: большие сверху и тонкие перья у горизонта, подсвечены снизу и со стороны солнца.
    let drift = p.t * 0.012;
    let big = fbm(x * 1.4 + drift, y * 3.2, 5);
    let k_big = sstep(0.5, 0.68, big) * (1.0 - sstep(0.42, 0.6, y));
    let wisp = fbm(x * 0.8 + drift * 1.5, y * 14.0, 4);
    let k_wisp =
        sstep(0.55, 0.72, wisp) * sstep(0.42, 0.52, y) * (1.0 - sstep(0.64, 0.69, y)) * 0.7;
    let lit = clamp01(0.3 + 0.6 * sstep(0.08, 0.5, y) + 0.5 * (-d / 0.4).exp());
    let cloud = mix(
        mix(CLOUD_DARK, CLOUD_LIT, lit),
        Rgb::hex(86, 58, 100),
        p.dusk * 0.7,
    );
    c = mix(c, cloud, k_big.max(k_wisp));

    // Дальний город в дымке у горизонта, к ночи в нём загораются огни.
    let col = (x / 0.018).floor() as i32;
    let h = 0.006 + 0.03 * hash1(col * 5 + 1).powi(2);
    if y > HORIZON - h {
        c = mix(palette(p, 2) * 0.75, Rgb::hex(70, 52, 84), p.dusk * 0.8);
        let spark = hash2(col, (y / 0.006) as i32);
        if spark < 0.12 * p.dusk {
            c += WINDOW_LIT * (0.6 * (0.6 + 0.4 * (p.t * 2.0 + spark * 50.0).sin()));
        }
    }
    c
}

/// Соседняя панельная девятиэтажка: сетка панелей, окна, будки и перила на крыше.
fn panel_house(mut c: Rgb, x: f32, y: f32, p: &Params) -> Rgb {
    let x0 = p.left + 0.47;
    if x < x0 {
        return c;
    }
    let face = mix(Rgb::hex(214, 190, 188), Rgb::hex(96, 84, 116), p.dusk);
    let rx = x - x0;

    // Надстройки на крыше.
    let boxes = [(0.18, 0.42, 0.585), (0.52, 0.64, 0.61)];
    for (a, b, top) in boxes {
        if (a..b).contains(&rx) && (top..PANEL_ROOF).contains(&y) {
            c = face * 0.88;
            if (rx - a) < 0.01 {
                c = face * 0.7;
            }
        }
        // Перила над надстройкой.
        let rail = top - 0.026;
        let post = fract((rx - a) / 0.04) < 0.12;
        if (a..b).contains(&rx) && ((rail..top).contains(&y) && post || (y - rail).abs() < 0.002) {
            c = METAL;
        }
    }
    // Антенна над первой надстройкой.
    if (rx - 0.22).abs() < 0.0025 && (0.52..0.585).contains(&y) {
        c = METAL;
    }

    if y >= PANEL_ROOF {
        c = face * (0.92 + 0.12 * noise(x * 20.0, y * 20.0));
        // Карниз.
        if y < PANEL_ROOF + 0.008 {
            c = face * 1.08;
        }
        let (pw, ph) = (0.038, 0.032);
        let (u, v) = (rx / pw, (y - PANEL_ROOF - 0.012) / ph);
        if v > 0.0 {
            let (fu, fv) = (fract(u), fract(v));
            // Швы между панелями.
            if fu < 0.05 || fv < 0.06 {
                c = face * 0.78;
            }
            // Окна: стекло отражает небо, часть окон горит.
            if (0.3..0.72).contains(&fu) && (0.28..0.78).contains(&fv) {
                let id = (u.floor() as i32) * 37 + (v.floor() as i32) * 911;
                let glass = mix(Rgb::hex(58, 52, 70), palette(p, 1), 0.25);
                c = if hash1(id) < p.lit {
                    WINDOW_LIT * (0.6 + 0.4 * hash1(id + 3))
                } else {
                    glass
                };
            }
        }
    }
    c
}

/// Провода: провисают от антенн на будке к правому краю экрана.
fn wires(mut c: Rgb, x: f32, y: f32, px: &Px, p: &Params) -> Rgb {
    let spans = [
        ((p.left + 0.11, 0.1), (p.right, 0.56), 0.05),
        ((p.left + 0.19, 0.13), (p.right, 0.585), 0.06),
        ((p.left + 0.42, 0.5), (p.right, 0.6), 0.025),
        ((p.left + 0.42, 0.53), (p.right, 0.625), 0.02),
    ];
    for ((x0, y0), (x1, y1), sag) in spans {
        if x < x0 || x > x1 {
            continue;
        }
        let u = (x - x0) / (x1 - x0);
        let wy = lerp(y0, y1, u) + sag * 4.0 * u * (1.0 - u);
        if (y - wy).abs() < (px.cell_h * 0.5).max(0.0025) {
            c = mix(c, METAL, 0.8);
        }
    }
    c
}

/// Стая голубей: машут крыльями и летят слева направо.
fn birds(mut c: Rgb, x: f32, y: f32, p: &Params) -> Rgb {
    let k = p.flock;
    if !(0.0..1.0).contains(&k) {
        return c;
    }
    let (fx, fy) = (lerp(p.left - 0.2, p.right + 0.2, k), 0.3 - 0.06 * k);
    if (x - fx).abs() > 0.25 || (y - fy).abs() > 0.12 {
        return c;
    }
    for i in 0..13 {
        let (ox, oy) = ((hash1(i * 3) - 0.5) * 0.36, (hash1(i * 3 + 1) - 0.5) * 0.14);
        let (bx, by) = (fx + ox, fy + oy + 0.008 * (p.t * 1.7 + i as f32).sin());
        let flap = (p.t * (11.0 + hash1(i) * 4.0) + i as f32).sin();
        let size = 0.016 + 0.01 * hash1(i * 3 + 2);
        let tip_y = by - size * 0.7 * flap;
        let ink = stroke(x, y, (bx, by), (bx - size, tip_y), 0.004).max(stroke(
            x,
            y,
            (bx, by),
            (bx + size, tip_y),
            0.004,
        ));
        c = mix(c, Rgb::hex(44, 24, 34), ink);
    }
    c
}

/// Наш парапет внизу: верх освещён, лицевая сторона в тени.
fn ledge(mut c: Rgb, x: f32, y: f32, p: &Params) -> Rgb {
    if y < LEDGE {
        return c;
    }
    let lit = mix(Rgb::hex(186, 150, 152), Rgb::hex(86, 72, 100), p.dusk);
    let shade = mix(Rgb::hex(70, 54, 66), Rgb::hex(34, 28, 44), p.dusk);
    let grain = 0.88 + 0.2 * noise(x * 40.0, y * 40.0);
    c = if y < LEDGE + 0.025 {
        lit * grain
    } else {
        shade * grain
    };
    // Швы между плитами парапета.
    if fract((x + 2.0) / 0.22) < 0.012 {
        c = c * 0.7;
    }
    c
}

/// Кошка: идёт по парапету, потом садится и машет хвостом.
fn cat(mut c: Rgb, x: f32, y: f32, p: &Params) -> Rgb {
    let (cx, step, sit, wag) = p.cat;
    if (x - cx).abs() > 0.12 || y < LEDGE - 0.14 || y > LEDGE {
        return c;
    }
    let mut ink: f32 = 0.0;
    let ground = LEDGE;
    if sit < 0.5 {
        // Идёт налево: тело, голова впереди, уши, хвост трубой, лапы в шаге.
        let body = ((x - cx) / 0.05).powi(2) + ((y - (ground - 0.042)) / 0.019).powi(2);
        let head = ((x - (cx - 0.052)).powi(2) + (y - (ground - 0.06)).powi(2)).sqrt();
        if body < 1.0 || head < 0.017 {
            ink = 1.0;
        }
        for ex in [-0.062, -0.045] {
            ink = ink.max(stroke(
                x,
                y,
                (cx + ex, ground - 0.072),
                (cx + ex - 0.002, ground - 0.088),
                0.006,
            ));
        }
        let tail_tip = (cx + 0.07 + 0.008 * wag, ground - 0.1);
        ink = ink.max(stroke(x, y, (cx + 0.045, ground - 0.05), tail_tip, 0.006));
        for (i, lx) in [-0.035, -0.02, 0.025, 0.04].into_iter().enumerate() {
            let swing = 0.012 * (step + i as f32 * std::f32::consts::PI).sin();
            ink = ink.max(stroke(
                x,
                y,
                (cx + lx, ground - 0.035),
                (cx + lx + swing, ground),
                0.0055,
            ));
        }
    } else {
        // Сидит: тело вертикально, голова сверху, хвост обвивает лапы и подрагивает.
        let body = ((x - cx) / 0.028).powi(2) + ((y - (ground - 0.04)) / 0.04).powi(2);
        let head = ((x - (cx - 0.006)).powi(2) + (y - (ground - 0.09)).powi(2)).sqrt();
        if body < 1.0 || head < 0.019 {
            ink = 1.0;
        }
        for ex in [-0.018, 0.006] {
            ink = ink.max(stroke(
                x,
                y,
                (cx + ex, ground - 0.102),
                (cx + ex - 0.002, ground - 0.12),
                0.006,
            ));
        }
        let tip = (cx + 0.045 + 0.01 * wag, ground - 0.012 - 0.01 * wag.abs());
        ink = ink.max(stroke(x, y, (cx + 0.02, ground - 0.006), tip, 0.006));
    }
    if ink > 0.0 {
        // Контровой свет заката по правому краю силуэта.
        let rim = RIM * (0.35 * (1.0 - p.dusk) * clamp01((x - cx) * 30.0));
        c = mix(c, CAT + rim, ink);
    }
    c
}

/// Лифтовая будка слева: бетон с потёками, граффити, ржавые перила,
/// тарелки и антенны.
fn booth(mut c: Rgb, x: f32, y: f32, px: &Px, p: &Params) -> Rgb {
    let l = p.left;
    let rx = x - l;
    if rx > 0.45 {
        return c;
    }
    let (top, front_w, side_w) = (0.4, 0.36, 0.42);
    let warm = mix(CONCRETE, Rgb::hex(92, 80, 104), p.dusk);

    // Корпус: лицевая сторона и торец, освещённый закатом.
    if y > top && rx < side_w {
        let streaks = noise(x * 70.0, y * 3.0);
        let stains = fbm(x * 9.0, y * 9.0, 4);
        let mut b = warm * (0.72 + 0.22 * stains - 0.12 * streaks);
        if rx >= front_w {
            b = mix(warm * 1.08, RIM * 0.6, 0.25 * (1.0 - p.dusk));
        }
        // Ржавые потёки от перил вниз.
        let drip = noise(x * 120.0, 3.0);
        if drip > 0.72 && y < top + 0.12 * (drip - 0.6) * 5.0 {
            b = mix(b, RUST, 0.5);
        }
        // Грязь снизу.
        b = b * (1.0 - 0.3 * sstep(0.75, 1.0, y));
        c = graffiti(b, rx, y);
    }
    // Бетонная плита-козырёк сверху.
    if (top - 0.012..top).contains(&y) && rx < side_w + 0.008 {
        c = warm * 1.05;
    }

    // Ржавые перила на крыше будки.
    let rail_top = 0.29;
    let posts = [0.03, 0.14, 0.25, 0.35];
    for px_ in posts {
        if (rx - px_).abs() < (px.cell_w * 0.6).max(0.004) && (rail_top..top).contains(&y) {
            c = METAL;
        }
    }
    for ry in [rail_top, 0.33] {
        if (y - ry).abs() < 0.003 && rx < 0.355 {
            c = METAL;
        }
    }
    c = mix(
        c,
        METAL,
        stroke(rx, y, (0.14, top - 0.012), (0.25, rail_top), 0.003),
    );

    // Антенны: тонкие мачты, одна загнута крючком.
    let antenna = stroke(rx, y, (0.11, top), (0.115, 0.1), 0.003)
        .max(stroke(rx, y, (0.19, top), (0.19, 0.16), 0.003))
        .max(stroke(rx, y, (0.19, 0.16), (0.16, 0.11), 0.003))
        .max(stroke(rx, y, (0.09, 0.16), (0.135, 0.16), 0.0025))
        .max(stroke(rx, y, (0.05, top), (0.04, 0.27), 0.003));
    c = mix(c, METAL, antenna);

    // Тарелки: большая светлая и маленькая тёмная, у обеих кронштейны.
    c = dish(c, rx, y, (0.3, 0.215), 0.045, true, p);
    c = dish(c, rx, y, (0.07, 0.25), 0.03, false, p);
    c
}

fn dish(mut c: Rgb, x: f32, y: f32, (cx, cy): (f32, f32), r: f32, light: bool, p: &Params) -> Rgb {
    c = mix(c, METAL, stroke(x, y, (cx, cy + r * 0.6), (cx, 0.4), 0.003));
    let d = (((x - cx) / (r * 0.82)).powi(2) + ((y - cy) / r).powi(2)).sqrt();
    if d < 1.0 {
        let base = if light {
            mix(Rgb::hex(210, 196, 204), Rgb::hex(100, 90, 120), p.dusk)
        } else {
            METAL * 1.6
        };
        // Вогнутость: к краю темнее, блик со стороны солнца.
        c = base * (0.75 + 0.25 * (1.0 - d)) + RIM * (0.3 * clamp01((x - cx) / r) * (1.0 - p.dusk));
        if d > 0.88 {
            c = c * 0.7;
        }
    }
    // Облучатель на штанге.
    c = mix(
        c,
        METAL,
        stroke(x, y, (cx, cy), (cx - r * 1.1, cy + r * 0.4), 0.0025),
    );
    c
}

/// Граффити-тег «KINO»: наклонные буквы по растру шрифта, с обводкой и подтёками.
fn graffiti(c: Rgb, rx: f32, y: f32) -> Rgb {
    let (x0, y0, cw, ch) = (0.035, 0.55, 0.068, 0.12);
    let text = b"KINO";
    let v = (y - y0) / ch;
    let u = (rx - x0 + (v - 0.5) * 0.03) / cw; // наклон
    let sample = |u: f32, v: f32| -> bool {
        if u < 0.0 || u >= text.len() as f32 || !(0.0..1.0).contains(&v) {
            return false;
        }
        let ch = text[u as usize] as char;
        font::ink(
            ch,
            (fract(u) * font::W as f32) as usize,
            (v * font::H as f32) as usize,
        )
    };
    if sample(u, v) {
        return PAINT * 0.92;
    }
    // Обводка: рядом есть краска, а здесь нет.
    let near = [(0.06, 0.0), (-0.06, 0.0), (0.0, 0.04), (0.0, -0.04)]
        .iter()
        .any(|&(du, dv)| sample(u + du, v + dv));
    if near {
        return Rgb::hex(24, 20, 28);
    }
    // Подтёки краски вниз из некоторых столбцов.
    if (0.0..text.len() as f32).contains(&u) && v > 0.7 && v < 1.45 {
        let col = (u * font::W as f32) as i32;
        let len = 0.15 + 0.4 * hash1(col * 13 + 5);
        if hash1(col * 7 + 1) > 0.78 && fract(u * font::W as f32) < 0.35 && v < 1.0 + len {
            return PAINT * 0.8;
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Panelka;
        for (cols, rows) in [(60, 24), (200, 50)] {
            let mut f = Frame::new(cols, rows, false);
            for i in 0..64 {
                let t = i as f32 * DURATION / 64.0;
                s.render(&mut f, &Ctx::at(t, 75.0));
                assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
            }
        }
    }
}
