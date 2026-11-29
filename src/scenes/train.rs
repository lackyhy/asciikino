//! «Ночной поезд».
//!
//! Таймлайн (40 секунд, зациклено):
//!   0  – 11  у переезда: луна, ЛЭП, дождь; справа приближается фара, мимо проносится поезд
//!   12 – 38  мы в вагоне и смотрим в окно: параллакс гор, холмов, леса и столбов
//!     19 – 28  мост над рекой: лес уходит вниз, в воде дрожит луна, мелькают фермы
//!     30 – 34  тоннель: фонари пролетают ровно в такт музыке
//!   38 – 40  наплыв обратно к переезду, цикл бесшовный
//!
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;

const DURATION: f32 = 40.0;

// Палитра: фиолетовые сумерки, тёплый свет окон.
const SKY_TOP: Rgb = Rgb::hex(22, 18, 58);
const SKY_MID: Rgb = Rgb::hex(84, 66, 150);
const SKY_LOW: Rgb = Rgb::hex(196, 128, 176);
const SKY_GLOW: Rgb = Rgb::hex(255, 176, 160);
const CLOUD: Rgb = Rgb::hex(128, 108, 176);
const STAR: Rgb = Rgb::hex(215, 215, 255);
const MOON: Rgb = Rgb::hex(244, 236, 210);
const MOON_HALO: Rgb = Rgb::hex(150, 140, 205);
const MOUNT_HI: Rgb = Rgb::hex(104, 86, 160);
const MOUNT_LO: Rgb = Rgb::hex(62, 50, 108);
const HILL: Rgb = Rgb::hex(36, 30, 64);
const FOREST: Rgb = Rgb::hex(9, 8, 18);
const FIELD: Rgb = Rgb::hex(28, 23, 44);
const WATER: Rgb = Rgb::hex(30, 27, 62);
const WIRE: Rgb = Rgb::hex(16, 13, 26);
const RAIN: Rgb = Rgb::hex(165, 175, 225);
const WARM: Rgb = Rgb::hex(255, 212, 150);
const STRIPE: Rgb = Rgb::hex(214, 52, 72);
const STEEL_HI: Rgb = Rgb::hex(96, 100, 134);
const STEEL_LO: Rgb = Rgb::hex(44, 46, 68);
const RAIL: Rgb = Rgb::hex(130, 126, 160);
const GRAVEL: Rgb = Rgb::hex(34, 30, 46);
const LAMP: Rgb = Rgb::hex(255, 150, 60);
const WALL: Rgb = Rgb::hex(20, 16, 26);
const FRAME_RIM: Rgb = Rgb::hex(150, 140, 178);

// Геометрия поезда (сцена у переезда).
const CARS: f32 = 6.0;
const CAR: f32 = 0.92;
const GAP: f32 = 0.035;
const ROOF: f32 = 0.50;
const RAIL_Y: f32 = 0.85;

// Окно вагона (вторая часть).
const WIN_CY: f32 = 0.46;
const WIN_HALF_H: f32 = 0.36;

/// Скорость поезда во второй части: разгон, ход, торможение к концу.
fn ride_speed(t: f32) -> f32 {
    1.2 * sstep(11.0, 15.0, t) * (1.0 - 0.55 * sstep(34.5, 39.0, t))
}

/// Пройденный путь: численный интеграл скорости (раз в кадр, это дёшево).
fn ride_distance(t: f32) -> f32 {
    const STEPS: usize = 256;
    let dt = t / STEPS as f32;
    (0..STEPS)
        .map(|i| ride_speed((i as f32 + 0.5) * dt) * dt)
        .sum()
}

/// Всё, что считается один раз на кадр, а не для каждой клетки.
#[derive(Clone, Copy)]
struct Params {
    t: f32,
    pulse: f32,
    aspect: f32,
    /// Вес первой части (переезд). Вторая часть получает `1 - act1`.
    act1: f32,
    /// Координата носа поезда в первой части.
    front: f32,
    /// Пройденный путь во второй части.
    scroll: f32,
    /// 0..1: насколько мы «на мосту».
    bridge: f32,
    /// Наклон вагона, радианы.
    tilt: f32,
    /// 0..1: насколько мы в тоннеле.
    tunnel: f32,
    /// Расстояние между фонарями тоннеля: подобрано так, чтобы они пролетали в такт.
    lamp_period: f32,
}

/// Описание пейзажа: одна функция рисует его и для переезда, и для вида из окна.
struct View {
    horizon: f32,
    forest_base: f32,
    scroll: f32,
    bridge: f32,
    moon: (f32, f32),
    t: f32,
    pulse: f32,
}

#[derive(Default)]
pub struct NightTrain;

impl Scene for NightTrain {
    fn title(&self) -> &'static str {
        "Ночной поезд"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn source(&self) -> &'static str {
        include_str!("train.rs")
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        match ctx.t {
            t if t < 3.0 => "у переезда",
            t if t < 11.5 => "поезд",
            t if t < 19.0 => "из окна",
            t if t < 28.0 => "мост",
            t if t < 30.3 => "из окна",
            t if t < 33.8 => "тоннель",
            t if t < 38.0 => "из окна",
            _ => "у переезда",
        }
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let t = ctx.t;
        let aspect = frame.aspect();
        let up = sstep(19.0, 20.5, t) - sstep(20.5, 22.0, t);
        let down = sstep(25.0, 26.5, t) - sstep(26.5, 28.0, t);
        let p = Params {
            t,
            pulse: ctx.pulse(),
            aspect,
            act1: (1.0 - sstep(11.5, 13.0, t)) + sstep(38.0, 40.0, t),
            front: aspect * 0.5 + 0.25 - (t - 2.5).max(0.0) * 1.15,
            scroll: ride_distance(t),
            bridge: sstep(19.5, 21.5, t) * (1.0 - sstep(25.5, 27.5, t)),
            tilt: 4.0_f32.to_radians() * (up - down),
            tunnel: sstep(30.3, 30.6, t) * (1.0 - sstep(33.4, 33.8, t)),
            lamp_period: ctx.beat() * ride_speed(32.0) * 1.6,
        };
        frame.shade(|px| shade(px, &p));
    }
}

fn shade(px: &Px, p: &Params) -> Shade {
    if p.act1 >= 0.999 {
        return crossing(px, p);
    }
    if p.act1 <= 0.001 {
        return window(px, p);
    }
    let a = crossing(px, p);
    let b = window(px, p);
    Shade {
        color: mix(b.color, a.color, p.act1),
        glyph: if p.act1 > 0.5 { a.glyph } else { b.glyph },
    }
}

// ───────────────────────────── пейзаж ─────────────────────────────

fn landscape(x: f32, y: f32, v: &View) -> Rgb {
    let h = v.horizon;

    // Небо: градиент от тёмно-синего к розовому зареву у горизонта.
    let g = clamp01(y / h);
    let mut c = mix(SKY_TOP, SKY_MID, sstep(0.0, 0.75, g));
    c = mix(c, SKY_LOW, sstep(0.6, 1.0, g));
    c = mix(c, SKY_GLOW, sstep(0.9, 1.0, g) * 0.45);

    // Луна, гало и облака, подсвеченные луной.
    let (mx, my) = v.moon;
    let (dx, dy) = (x - mx, y - my);
    let d = (dx * dx + dy * dy).sqrt();
    let r = 0.065;
    let halo = (-(d - r).max(0.0) / 0.09).exp() * (0.32 + 0.12 * v.pulse);
    c += MOON_HALO * halo * (1.0 - 0.5 * g);
    let cl = fbm((x + v.scroll * 0.01 + v.t * 0.015) * 2.2, y * 7.0 + 3.0, 4);
    let cloud = sstep(0.52, 0.76, cl) * (1.0 - sstep(0.5, 1.0, g));
    c = mix(c, CLOUD + MOON_HALO * (halo * 0.8), cloud * 0.7);
    let disc = 1.0 - sstep(r - 0.006, r, d);
    if disc > 0.0 {
        let crater = fbm(dx * 30.0 + 5.0, dy * 30.0, 3);
        c = mix(c, MOON * (0.8 + 0.28 * crater), disc * (1.0 - 0.45 * cloud));
    }

    // Дальние горы: самый медленный слой параллакса.
    let xm = x + v.scroll * 0.03;
    let peaks = 0.09 * (0.5 + 0.5 * (xm * 1.7 + 0.6).sin()).powi(3)
        + 0.05 * (0.5 + 0.5 * (xm * 3.9 + 2.0).sin()).powi(4);
    let ridge = h - 0.06 - peaks
        + periodic(xm, 5.0, &[(1.0, 0.018, 0.3), (4.0, 0.008, 1.1), (9.0, 0.004, 2.3)]);
    if y > ridge {
        let mut m = mix(MOUNT_HI, MOUNT_LO, sstep(ridge, h + 0.02, y));
        m += MOON_HALO * (0.25 * (1.0 - sstep(0.0, 0.012, y - ridge)));
        c = mix(m, c, 0.22);
    }

    // Холмы.
    let xh = x + v.scroll * 0.12;
    let hill = h - 0.012
        + periodic(xh, 3.0, &[(1.0, 0.018, 0.2), (3.0, 0.01, 1.4), (7.0, 0.004, 0.7)]);
    if y > hill {
        c = HILL;
        // Под холмами: поле или (на мосту) река с дрожащим отражением луны.
        let below = y - (hill + 0.03);
        if below > 0.0 {
            let field = mix(FIELD, FIELD * 0.6, sstep(0.0, 0.3, below));
            let ripple = noise((x + v.scroll * 0.2) * 30.0, y * 90.0 - v.t * 3.0);
            let column = (-(x - mx).abs() / (0.02 + below * 0.15)).exp();
            let water = mix(WATER, SKY_LOW * 0.5, (1.0 - sstep(0.0, 0.2, below)) * 0.5)
                + MOON * (column * sstep(0.45, 0.8, ripple) * 0.8);
            c = mix(field, water, v.bridge);
        }
    }

    // Лес: два ряда елей разной высоты, самый быстрый слой пейзажа.
    let xt = x + v.scroll * 0.5;
    for (w, off, hmax) in [(0.045, 0.0, 0.10), (0.033, 0.37, 0.07)] {
        let u = (xt + off) / w;
        let i = u.floor() as i32;
        let prof = 1.0 - (2.0 * fract(u) - 1.0).abs();
        let tiers = prof * (0.82 + 0.18 * fract(prof * 4.0));
        let hh = hmax * (0.45 + 0.55 * hash1(i));
        if y > v.forest_base - hh * tiers {
            c = mix(FOREST, HILL, 0.15 * hash1(i + 11));
        }
    }
    if y > v.forest_base {
        // Земля у полотна смазана скоростью.
        let streak = noise((x + v.scroll * 2.5) * 3.0, y * 60.0);
        c = FIELD * (0.55 + 0.35 * streak);
    }
    c
}

/// Звёзды привязаны к клеткам, чтобы быть острыми точками.
fn star(px: &Px, sky_limit: f32, t: f32) -> Option<Shade> {
    if px.y > sky_limit {
        return None;
    }
    let h = hash2(px.col as i32 * 3 + 1, px.row as i32 * 5 + 7);
    if h < 0.985 {
        return None;
    }
    let tw = 0.55 + 0.45 * (t * 2.5 + h * 300.0).sin();
    let glyph = if h > 0.997 { '*' } else if h > 0.992 { '+' } else { '.' };
    Some(Shade {
        color: STAR * tw * (1.0 - px.y / sky_limit * 0.6),
        glyph: Some(glyph),
    })
}

/// ЛЭП: столбы с периодом `period`, провода провисают между ними.
fn power_line(px: &Px, x: f32, y: f32, xoff: f32, period: f32, top: f32, sag: f32) -> Option<Shade> {
    let u = (x + xoff) / period;
    let f = fract(u);
    let to_pole = f.min(1.0 - f) * period;
    let dark = |glyph| Some(Shade { color: WIRE, glyph: Some(glyph) });
    if y > top - 0.01 && to_pole < px.cell_w * 0.9 {
        return dark('|');
    }
    if to_pole < 0.06 && (y - (top + 0.012)).abs() < px.cell_h * 0.6 {
        return dark('=');
    }
    for i in 0..3 {
        let wy = top + 0.015 + i as f32 * 0.024 + sag * 4.0 * f * (1.0 - f);
        if (y - wy).abs() < px.cell_h * 0.55 {
            // Наклон провода в клетках: какой символ лучше его рисует.
            let slope = sag * 4.0 * (1.0 - 2.0 * f) / period * px.cell_w / px.cell_h;
            let glyph = if slope.abs() < 0.35 {
                '-'
            } else if slope > 0.0 {
                '\\'
            } else {
                '/'
            };
            return dark(glyph);
        }
    }
    None
}

/// Дождь: косые струи, каждая «полоса» со своей скоростью и фазой. Возвращает яркость 0..1.
fn rain(px: &Px, t: f32, slant: f32, speed: f32, density: f32) -> f32 {
    let lane = (px.col as f32 + px.row as f32 * slant).floor() as i32;
    if hash1(lane.wrapping_mul(7) + 3) > density {
        return 0.0;
    }
    let v = speed * (0.8 + 0.5 * hash1(lane + 99));
    let s = fract(t * v - px.y * 1.5 + hash1(lane) * 13.0);
    let len = 0.08;
    if s < len { 1.0 - s / len } else { 0.0 }
}

fn add_rain(mut s: Shade, k: f32, glyph: char, gain: f32) -> Shade {
    if k > 0.0 {
        s.color += RAIN * (k * gain);
        if k > 0.35 {
            s.glyph = Some(glyph);
        }
    }
    s
}

// ───────────────────────────── у переезда ─────────────────────────────

fn crossing(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);
    let view = View {
        horizon: 0.56,
        forest_base: 0.62,
        scroll: 0.0,
        bridge: 0.0,
        moon: (p.aspect * 0.22, 0.17),
        t: p.t,
        pulse: p.pulse,
    };
    let mut s = Shade::color(landscape(x, y, &view));
    if let Some(st) = star(px, 0.4, p.t) {
        if s.color.luma() < 0.35 {
            s = st;
        }
    }

    // Насыпь и рельсы.
    if y > RAIL_Y - 0.008 {
        let gravel = noise(x * 60.0, y * 40.0);
        s = Shade::color(GRAVEL * (0.7 + 0.5 * gravel));
        let rail = |ry: f32| (y - ry).abs() < px.cell_h * 0.5;
        if rail(RAIL_Y) || rail(RAIL_Y + 0.024) {
            s = Shade { color: RAIL, glyph: Some('=') };
        }
    }

    // Отсвет окон на насыпи, пока поезд проезжает.
    let u = x - p.front;
    if (0.0..CARS * CAR).contains(&u) && y > RAIL_Y {
        let k = (u / CAR).floor();
        let l = u - k * CAR;
        let wi = ((l - 0.06) / 0.16).floor() as i32;
        if lit_window(k as i32, wi) && l > 0.1 {
            s.color += WARM * (0.2 * (1.0 - sstep(RAIL_Y, 1.0, y)));
        }
    }

    if let Some(c) = train(px, p) {
        s = Shade::color(c);
    }

    // Фара: яркая точка и луч впереди поезда, подсвечивает и дождь.
    let ahead = -u;
    let mut beam = 0.0;
    if ahead > 0.0 {
        let spread = 0.012 + ahead * 0.07;
        beam = (-ahead * 1.1).exp() * (-((y - 0.74 - ahead * 0.02).abs()) / spread).exp();
        s.color += WARM * (beam * 0.9);
    }
    let lamp = ((u * u + (y - 0.74).powi(2)).sqrt() / 0.018).min(10.0);
    s.color += WARM * ((-lamp).exp() * 2.0);

    if let Some(w) = power_line(px, x, y, p.aspect * 0.2, p.aspect * 0.85, 0.1, 0.1) {
        s = w;
    }

    let k = rain(px, p.t, 0.18, 1.6, 0.3);
    add_rain(s, k, '|', 0.28 + beam * 1.5)
}

fn lit_window(car: i32, idx: i32) -> bool {
    hash2(car, idx) > 0.12
}

fn train(px: &Px, p: &Params) -> Option<Rgb> {
    let (x, y) = (px.x, px.y);
    let u = x - p.front;
    if !(0.0..CARS * CAR).contains(&u) || y < ROOF - 0.01 || y > RAIL_Y {
        return None;
    }
    let k = (u / CAR).floor();
    let l = u - k * CAR;
    let len = CAR - GAP;
    let loco = k == 0.0;

    // Сцепка между вагонами.
    if l > len {
        return ((y - 0.75).abs() < px.cell_h).then_some(STEEL_LO * 0.6);
    }

    // Крыша: скруглённые края, у локомотива скошенный нос.
    let roof = if loco {
        ROOF + (0.16 - l).max(0.0) * 0.8
    } else {
        ROOF + (0.025 - l).max(0.0) + (l - (len - 0.025)).max(0.0)
    };
    if y < roof {
        return None;
    }

    // Тележки и колёса.
    if y > 0.80 {
        for w in [0.12, 0.24, len - 0.24, len - 0.12] {
            let d = ((l - w).powi(2) + (y - 0.825).powi(2)).sqrt();
            if d < 0.024 {
                let rim = sstep(0.016, 0.022, d);
                return Some(mix(STEEL_LO * 0.5, RAIL * 0.7, rim));
            }
        }
        return (y < 0.812 && l > 0.08 && l < len - 0.08).then_some(STEEL_LO * 0.45);
    }

    let mut c = mix(STEEL_HI, STEEL_LO, sstep(ROOF, 0.8, y));
    // Блик луны вдоль крыши.
    c += MOON_HALO * (0.45 * (1.0 - sstep(0.0, 0.014, y - roof)));

    // Двери посередине вагона.
    let door = !loco && (l - len * 0.5).abs() < 0.04;
    if door && y > 0.55 {
        c = STEEL_LO * 0.8;
        if (l - len * 0.5).abs() < 0.022 && (0.57..0.64).contains(&y) {
            c = WARM * (0.75 + 0.2 * p.pulse);
        }
    }

    // Окна с пассажирами.
    let wl = (l - 0.06) / 0.16;
    let wi = wl.floor() as i32;
    let in_row = l > if loco { 0.22 } else { 0.06 } && l < len - 0.08;
    if !door && in_row && (0.56..0.665).contains(&y) && (0.12..0.82).contains(&fract(wl)) {
        let ki = k as i32;
        c = if lit_window(ki, wi) {
            let mut w = WARM * ((0.78 + 0.2 * hash2(ki, wi + 50)) * (0.85 + 0.25 * p.pulse));
            if hash2(ki, wi + 7) > 0.55 {
                let cx = 0.06 + (wi as f32 + 0.47) * 0.16;
                let head = ((l - cx).powi(2) + (y - 0.605).powi(2)).sqrt() < 0.02;
                let body = y > 0.632 && (l - cx).abs() < 0.04;
                if head || body {
                    w = w * 0.35;
                }
            }
            w
        } else {
            Rgb::hex(38, 38, 58)
        };
    }
    // Кабина машиниста.
    if loco && (0.04..0.18).contains(&l) && (0.56..0.64).contains(&y) && y > roof + 0.04 {
        c = WARM * 0.55;
    }

    // Красная полоса, пульсирующая в такт.
    if (0.705..0.725).contains(&y) {
        c = STRIPE * (0.85 + 0.3 * p.pulse);
    }
    if y > 0.77 {
        c = STEEL_LO * 0.6;
    }
    Some(c)
}

// ───────────────────────────── из окна ─────────────────────────────

fn window(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);
    let half_w = p.aspect * 0.5 - 0.07;
    let d = sd_round_box(x, y - WIN_CY, half_w, WIN_HALF_H, 0.07);

    // Стена вагона вокруг окна.
    if d > 0.0 {
        let panel = fract((x + p.aspect) / 0.4);
        let mut c = WALL * (0.85 + 0.2 * (1.0 - y)) + WARM * (0.05 * (1.0 - y));
        c += LAMP * (0.12 * p.tunnel * lamp_flash(x, p));
        if panel < 0.012 {
            c = c * 0.6;
        }
        if d < 0.022 {
            // Металлическая рамка, сверху светлее.
            c = FRAME_RIM * (if y < WIN_CY { 1.0 } else { 0.7 });
        }
        return Shade::color(c);
    }

    // Вагон слегка наклоняется на подъёме и спуске.
    let (sn, cs) = p.tilt.sin_cos();
    let (rx, ry) = (x, y - WIN_CY);
    let (x, y) = (cs * rx - sn * ry, sn * rx + cs * ry + WIN_CY);

    let view = View {
        horizon: 0.56,
        forest_base: 0.64 + 0.5 * p.bridge,
        scroll: p.scroll,
        bridge: p.bridge,
        moon: (p.aspect * 0.26, 0.2),
        t: p.t,
        pulse: p.pulse,
    };
    let mut s = Shade::color(landscape(x, y, &view));
    if let Some(st) = star(px, 0.36, p.t) {
        if s.color.luma() < 0.35 {
            s = st;
        }
    }

    // Столбы проносятся мимо, провода «плывут» вверх-вниз.
    if p.bridge < 0.5 {
        if let Some(w) = power_line(px, x, y, p.scroll * 1.6, 1.3, 0.13, 0.08) {
            s = w;
        }
    } else if let Some(g) = truss(px, x, y, p) {
        s = g;
    }

    if p.tunnel > 0.0 {
        let tc = tunnel(x, y, p);
        s = Shade {
            color: mix(s.color, tc, p.tunnel),
            glyph: if p.tunnel > 0.5 { None } else { s.glyph },
        };
    }

    // Блик на стекле и отражение салона (сильнее в тоннеле).
    let streak = (x * 0.9 + y * 0.6 - p.aspect * 0.1).abs();
    s.color += Rgb::hex(200, 190, 230) * (0.05 * (-streak / 0.05).exp());
    s.color += WARM * (0.07 * p.tunnel * (1.0 - sstep(0.0, 0.25, -d)));

    // Капли на стекле срывает ветром наискосок.
    let k = rain(px, p.t, 1.6, 0.8, 0.12);
    add_rain(s, k, '/', 0.35)
}

/// Мост: стальные фермы проносятся перед окном.
fn truss(px: &Px, x: f32, y: f32, p: &Params) -> Option<Shade> {
    let (top, bottom, period) = (0.1, 0.86, 0.45);
    if y < top - 0.01 || y > bottom {
        return None;
    }
    let f = fract((x + p.scroll * 1.4) / period);
    let yy = (y - top) / (bottom - top);
    let tol = px.cell_w * 1.1 / period;
    let steel = |glyph| {
        Some(Shade {
            color: Rgb::hex(44, 40, 64) + MOON_HALO * 0.15,
            glyph: Some(glyph),
        })
    };
    if (y - top).abs() < px.cell_h * 0.6 {
        return steel('=');
    }
    if f < tol * 1.5 {
        return steel('|');
    }
    if (f - yy).abs() < tol {
        return steel('\\');
    }
    if (f - (1.0 - yy)).abs() < tol {
        return steel('/');
    }
    None
}

/// Насколько близко ближайший фонарь тоннеля (для подсветки стен вагона).
fn lamp_flash(x: f32, p: &Params) -> f32 {
    let f = fract((x + p.scroll * 1.6) / p.lamp_period);
    let dx = (f - 0.5) * p.lamp_period;
    (-dx.abs() / 0.4).exp()
}

fn tunnel(x: f32, y: f32, p: &Params) -> Rgb {
    let xl = x + p.scroll * 1.6;
    let f = fract(xl / p.lamp_period);
    let dx = (f - 0.5) * p.lamp_period;
    // Свет ближайшего фонаря на стенах.
    let light = (-dx.abs() / 0.45).exp();
    // Стена смазана движением: шум сильно растянут по горизонтали.
    let wall = fbm(xl * 1.5, y * 14.0, 3);
    let mut c = Rgb::hex(22, 18, 26) * (0.4 + 0.8 * wall) + LAMP * (0.22 * light);
    // Рёбра тюбингов.
    if fract(xl / 0.22) < 0.12 {
        c = c * 0.45;
    }
    // Сами фонари: вытянутые скоростью полосы, верхний ряд ярче нижнего.
    for (ly, k) in [(0.2, 1.8), (0.74, 0.7)] {
        let d = ((dx * 0.12).powi(2) + (y - ly).powi(2)).sqrt();
        c += LAMP * ((-d / 0.012).exp() * k) + Rgb::hex(255, 230, 180) * ((-d / 0.004).exp() * k);
    }
    c
}
