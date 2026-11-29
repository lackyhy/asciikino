//! «Ночной поезд»: вид из окна вагона, ночь, дождь, 80 bpm.
//!
//! Таймлайн (24 секунды, зациклено):
//!    0.0 –  1.7  камера вылетает из гигантских букв, и из текста проявляется окно
//!    1.7 –  9.0  тишина: ползут столбы с проводами, луна, розовые отсветы за горами, дождь;
//!                пульс только на каждый четвёртый удар
//!    9.0         дроп: мимо окна с рёвом проносится встречный поезд
//!    9.6 – 11.0  небо светлеет, за горами разгорается свечение, пульс на каждый удар
//!   11.0 – 14.0  подъём: вагон кренится, столбы уходят вниз, под нами верхушки деревьев
//!   17.0 – 20.0  спуск обратно
//!   22.3 – 24.0  камера влетает в буквы, и цикл начинается заново
//!
//! С флагом `-r` поездка бесконечная: без интро и финала, небо светлеет и гаснет,
//! вагон поднимается над лесом и опускается, встречный поезд раз в 31 секунду.
//!
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;

const DURATION: f32 = 24.0;
const BPM: f32 = 80.0;
/// Момент «дропа»: 12 ударов при 80 bpm.
const DROP: f32 = 9.0;

/// Линия горизонта (подножие гор).
const H: f32 = 0.62;
/// Окно занимает весь экран, рама толщиной ровно в одну клетку.
const WIN_CY: f32 = 0.5;
/// Радиус скругления углов окна в высотах клетки.
const WIN_R_CELLS: f32 = 2.5;

/// Две палитры: «тишина» до дропа и «свет» после. Между ними плавный переход.
struct Palette {
    sky_top: Rgb,
    sky_mid: Rgb,
    sky_low: Rgb,
    sky_horizon: Rgb,
    mountain: Rgb,
    mist: Rgb,
    ground: Rgb,
    wire: Rgb,
}

const DARK: Palette = Palette {
    sky_top: Rgb::hex(54, 58, 122),
    sky_mid: Rgb::hex(88, 72, 142),
    sky_low: Rgb::hex(128, 80, 126),
    sky_horizon: Rgb::hex(200, 100, 112),
    mountain: Rgb::hex(72, 60, 124),
    mist: Rgb::hex(46, 32, 68),
    ground: Rgb::hex(18, 14, 30),
    wire: Rgb::hex(12, 10, 20),
};

const LIT: Palette = Palette {
    sky_top: Rgb::hex(100, 116, 186),
    sky_mid: Rgb::hex(160, 150, 210),
    sky_low: Rgb::hex(205, 190, 215),
    sky_horizon: Rgb::hex(236, 216, 186),
    mountain: Rgb::hex(150, 135, 200),
    mist: Rgb::hex(205, 195, 235),
    ground: Rgb::hex(22, 18, 34),
    wire: Rgb::hex(16, 14, 26),
};

const GLOW: Rgb = Rgb::hex(255, 222, 128);
const PINK: Rgb = Rgb::hex(226, 104, 112);
const MOON: Rgb = Rgb::hex(235, 230, 210);
const MOON_HALO: Rgb = Rgb::hex(120, 120, 160);
const RAIN: Rgb = Rgb::hex(190, 190, 225);
const WALL: Rgb = Rgb::hex(50, 48, 56);
const TRAIN_BODY: Rgb = Rgb::hex(40, 52, 64);
const TRAIN_WINDOW: Rgb = Rgb::hex(226, 214, 150);
const TRAIN_STRIPE: Rgb = Rgb::hex(192, 50, 66);
const HEADLIGHT: Rgb = Rgb::hex(255, 250, 228);

/// Встречный поезд: три вагона, проносится на дропе.
const TRAIN_START: f32 = DROP - 0.4;
const TRAIN_SPEED: f32 = 3.4;
const TRAIN_CAR: f32 = 1.58;
const TRAIN_LEN: f32 = 3.0 * TRAIN_CAR;

/// Скорость нашего поезда: до дропа ползём, после разгоняемся.
fn ride_speed(t: f32) -> f32 {
    0.25 + 0.85 * sstep(DROP + 0.5, DROP + 2.0, t)
}

/// Пройденный путь: численный интеграл скорости (раз в кадр, это дёшево).
fn ride_distance(t: f32) -> f32 {
    const STEPS: usize = 192;
    let dt = t / STEPS as f32;
    (0..STEPS)
        .map(|i| ride_speed((i as f32 + 0.5) * dt) * dt)
        .sum()
}

/// Ритм: до дропа редкий мягкий удар раз в такт (4 доли), после: резкий на каждую долю.
fn pulse(t: f32, beat: f32) -> f32 {
    if t < DROP {
        0.35 * (-(t % (4.0 * beat)) / 0.4).exp()
    } else {
        (-((t - DROP) % beat) / 0.16).exp()
    }
}

/// Всё, что считается один раз на кадр, а не для каждой клетки.
#[derive(Clone, Copy)]
struct Params {
    t: f32,
    pulse: f32,
    aspect: f32,
    /// 0..1: «тишина» → «свет».
    lit: f32,
    /// 0..1: насколько вагон поднялся над лесом.
    alt: f32,
    /// Крен вагона, радианы.
    tilt: f32,
    /// Пройденный путь (для параллакса).
    scroll: f32,
    /// Координата носа встречного поезда.
    train: f32,
}

pub struct NightTrain;

impl Scene for NightTrain {
    fn title(&self) -> &'static str {
        "Ночной поезд"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        BPM
    }

    fn source(&self) -> &'static str {
        include_str!("train.rs")
    }

    fn jitter(&self) -> f32 {
        0.3
    }

    fn zoom(&self, ctx: &Ctx) -> f32 {
        const MAX: f32 = 20.0;
        let k = (1.0 - sstep(0.15, 1.7, ctx.t)) + sstep(22.3, 24.0, ctx.t);
        MAX.powf(k)
    }

    fn zoom_center(&self, ctx: &Ctx) -> (f32, f32) {
        // Влетаем обратно в буквы там, где горит свечение.
        let outro = sstep(20.0, 22.3, ctx.t);
        (lerp(0.5, 0.38, outro), lerp(0.45, 0.42, outro))
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        if ctx.endless {
            return "бесконечно · в пути";
        }
        match ctx.t {
            t if t < 1.7 => "из букв",
            t if t < DROP - 0.1 => "тишина",
            t if t < 10.6 => "встречный",
            t if t < 11.0 => "дроп",
            t if t < 14.0 => "подъём",
            t if t < 17.0 => "над лесом",
            t if t < 20.0 => "спуск",
            t if t < 22.3 => "дождь",
            _ => "в буквы",
        }
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        if ctx.endless {
            let p = endless_params(ctx, frame.aspect());
            frame.shade(|px| shade(px, &p));
            return;
        }
        let t = ctx.t;
        let up = sstep(11.0, 12.2, t) - sstep(12.8, 14.0, t);
        let down = sstep(17.0, 18.2, t) - sstep(18.8, 20.0, t);
        let aspect = frame.aspect();
        let p = Params {
            t,
            pulse: pulse(t, ctx.beat()),
            aspect,
            lit: sstep(DROP + 0.6, DROP + 2.0, t),
            alt: sstep(11.0, 14.0, t) * (1.0 - sstep(17.0, 20.0, t)),
            tilt: 5.0_f32.to_radians() * (up - down),
            scroll: ride_distance(t),
            train: aspect * 0.5 + 0.2 - (t - TRAIN_START) * TRAIN_SPEED,
        };
        frame.shade(|px| shade(px, &p));
    }
}

/// Бесконечная поездка: без начала и конца. Всё считается по непрерывным часам,
/// поэтому ничего не обрывается: небо медленно светлеет и гаснет (минута),
/// вагон плавно поднимается над лесом и опускается (45 с),
/// встречный поезд проносится раз в 31 секунду.
fn endless_params(ctx: &Ctx, aspect: f32) -> Params {
    use std::f32::consts::TAU;
    let c = ctx.clock;
    let wave = |period: f32| 0.5 - 0.5 * (c * TAU / period).cos();
    let alt = sstep(0.25, 0.85, wave(45.0));
    // Крен по направлению движения: вверх при подъёме, вниз при спуске.
    let climb = (c * TAU / 45.0).sin() * (1.0 - (2.0 * alt - 1.0).powi(2));
    let since_train = c.rem_euclid(31.0);
    Params {
        t: c,
        pulse: 0.7 * (-(c.rem_euclid(ctx.beat())) / 0.16).exp(),
        aspect,
        lit: sstep(0.15, 0.85, wave(60.0)),
        alt,
        tilt: 5.0_f32.to_radians() * climb,
        scroll: 0.9 * c,
        train: aspect * 0.5 + 2.0 - since_train * TRAIN_SPEED,
    }
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);
    // Рама в одну строку при любом размере терминала: границы окна считаем в клетках.
    let half_w = p.aspect * 0.5 - px.cell_w;
    let half_h = 0.5 - px.row_h;
    let d = sd_round_box(x, y - WIN_CY, half_w, half_h, px.row_h * WIN_R_CELLS);

    // Стена вагона вокруг окна, тоже «из текста».
    if d > 0.0 {
        let grain = noise(x * 9.0, y * 9.0);
        return Shade::color(WALL * (0.8 + 0.3 * grain) * (1.0 + 0.1 * p.pulse));
    }

    // Вагон кренится на подъёме и спуске: поворачиваем всё, что за стеклом.
    let (sn, cs) = p.tilt.sin_cos();
    let (rx, ry) = (x, y - WIN_CY);
    let (x, y) = (cs * rx - sn * ry, sn * rx + cs * ry + WIN_CY);

    let mut c = landscape(x, y, p);
    c = power_line(c, x, y, px, p);
    c = oncoming_train(c, x, y, p);

    // Дождь: тонкие косые струйки поверх всего.
    c += RAIN * (0.42 * rain(px, p.t));
    // Удар бита: всё чуть вспыхивает.
    c = c * (1.0 + 0.12 * p.pulse);

    // Тень от рамы по краю стекла.
    let lip = 1.0 - sstep(-px.cell_w * 1.5, 0.0, d);
    Shade::color(c * lip.max(0.35))
}

fn pal(p: &Params, f: impl Fn(&Palette) -> Rgb) -> Rgb {
    mix(f(&DARK), f(&LIT), p.lit)
}

fn landscape(x: f32, y: f32, p: &Params) -> Rgb {
    // Небо.
    let g = clamp01(y / H);
    let mut c = mix(
        pal(p, |q| q.sky_top),
        pal(p, |q| q.sky_mid),
        sstep(0.0, 0.6, g),
    );
    c = mix(c, pal(p, |q| q.sky_low), sstep(0.5, 0.95, g));
    c = mix(c, pal(p, |q| q.sky_horizon), sstep(0.88, 1.0, g) * 0.6);
    c = c * (0.92 + 0.12 * fbm(x * 3.0 + p.t * 0.02, y * 5.0, 3));

    // До дропа: розовые отсветы заката у горизонта.
    let patches = 0.5 + 0.5 * (x * 5.0 + 1.3).sin();
    c += PINK * ((1.0 - p.lit) * 1.1 * patches * (-(H - y).max(0.0) / 0.09).exp());

    // После дропа: свечение за горами.
    let (gx, gy) = (-0.12 * p.aspect, H - 0.2 + 0.02 * p.alt);
    let gd = ((x - gx).powi(2) + (y - gy).powi(2)).sqrt();
    // Широкое зарево вдоль гор и яркое ядро вокруг диска.
    let band = ((x - gx) / 4.0).powi(2) + ((y - (H - 0.08)) / 0.5).powi(2);
    let glow = p.lit
        * (0.9 * (-gd / 0.07).exp()
            + 0.35 * (-gd / 0.25).exp()
            + 1.4 * (-band.sqrt() / 0.06).exp())
        * (1.0 + 0.3 * p.pulse);
    c += GLOW * glow;
    c = mix(c, GLOW * 1.15, p.lit * (1.0 - sstep(0.05, 0.057, gd)));

    // Луна: гаснет, когда разгорается свечение.
    let (mx, my) = (p.aspect * 0.36, 0.13);
    let md = ((x - mx).powi(2) + (y - my).powi(2)).sqrt();
    let moon = 1.0 - 0.65 * p.lit;
    c += MOON_HALO * (0.4 * moon * (-(md - 0.045).max(0.0) / 0.06).exp());
    c = mix(c, MOON, moon * (1.0 - sstep(0.039, 0.045, md)));

    // Горы: полупрозрачные, чтобы свечение и закат чуть проступали сквозь них.
    let xm = x + p.scroll * 0.08;
    let w = std::f32::consts::TAU / 2.6;
    let peaks = 0.09 * (w * 4.0 * xm + 0.7).sin().abs().powi(3)
        + 0.05 * (w * 7.0 * xm + 1.3).sin().abs().powi(4);
    let ridge = periodic(
        xm,
        2.6,
        &[(1.0, 0.035, 0.2), (3.0, 0.018, 1.1), (6.0, 0.008, 2.0)],
    );
    let mount = H - 0.05 - peaks - ridge + 0.04 * p.alt;
    c = mix(
        c,
        pal(p, |q| q.mountain),
        clamp01((y - mount) / 0.004) * (0.85 - 0.07 * p.lit),
    );

    // Полоса тумана над лесом.
    let xh = x + p.scroll * 0.3;
    let hill = H + 0.005 + 0.06 * p.alt
        - periodic(
            xh,
            1.8,
            &[(1.0, 0.012, 0.3), (2.0, 0.008, 1.0), (5.0, 0.004, 0.4)],
        );
    let mist = pal(p, |q| q.mist) * (1.0 - 0.45 * sstep(hill, hill + 0.12, y));
    c = mix(c, mist, clamp01((y - hill) / 0.004));

    // Лес и поле: на подъёме под нами проступают круглые верхушки деревьев.
    let fy = H + 0.08 + 0.1 * p.alt;
    let xt = x + p.scroll * 0.8;
    let u = xt / 0.09;
    let f = 2.0 * fract(u) - 1.0;
    let blob = (1.0 - f * f).max(0.0).sqrt() * (0.6 + 0.4 * hash1(u.floor() as i32));
    let tops = (0.012 + 0.06 * p.alt) * blob + 0.006 * (xt * 47.0).sin().abs().powi(3);
    let ground = pal(p, |q| q.ground) * (0.8 + 0.4 * noise(xt * 30.0, y * 50.0));
    mix(c, ground, clamp01((y - (fy - tops)) / 0.004))
}

/// Столбы с проводами проплывают мимо; на подъёме уходят вниз из кадра.
fn power_line(c: Rgb, x: f32, y: f32, px: &Px, p: &Params) -> Rgb {
    let period = 1.05;
    let top = 0.1 + 0.75 * p.alt;
    let wire = pal(p, |q| q.wire);
    let u = (x + p.scroll + 0.3) / period;
    let f = fract(u);
    let to_pole = f.min(1.0 - f) * period;

    if y > top - 0.012 && to_pole < (px.cell_w * 1.1).max(0.011) {
        return wire;
    }
    let arm = top + 0.016;
    if to_pole < 0.075 && (y - arm).abs() < px.cell_h * 0.5 {
        return wire;
    }
    let thick = (px.cell_h * 0.5).max(0.004);
    for i in 0..3 {
        let wy = arm + 0.004 + i as f32 * 0.02 + 0.075 * 4.0 * f * (1.0 - f);
        if (y - wy).abs() < thick {
            return mix(c, wire, 0.85);
        }
    }
    c
}

/// Встречный поезд: тёмный вагон с жёлтыми окнами и красной полосой, впереди фара.
fn oncoming_train(mut c: Rgb, x: f32, y: f32, p: &Params) -> Rgb {
    let u = x - p.train;
    let (roof, bottom) = (0.27, 0.92);

    // Фара светит ещё до того, как поезд въедет в кадр.
    let hd = (u.powi(2) + (y - 0.7).powi(2)).sqrt();
    let near = 1.0 - sstep(0.2, 1.5, p.train.abs());
    c += HEADLIGHT * (near * (1.6 * (-hd / 0.03).exp() + 0.25 * (-hd / 0.2).exp()));

    if !(0.0..TRAIN_LEN).contains(&u) || y < roof || y > bottom {
        return c;
    }
    let car = (u / TRAIN_CAR).floor();
    let l = u - car * TRAIN_CAR;
    if car == 0.0 && y < roof + (0.05 - l).max(0.0) * 1.5 {
        return c; // скошенный нос
    }

    let mut body = TRAIN_BODY * (1.05 - 0.25 * sstep(roof, bottom, y));
    if y < roof + 0.012 {
        body = Rgb::hex(64, 74, 94);
    }
    let wl = (l - 0.06) / 0.27;
    if (0.39..0.52).contains(&y) && wl > 0.0 && fract(wl) < 0.72 && l < TRAIN_CAR - 0.08 {
        let flicker = 0.9 + 0.1 * noise(u * 40.0, y * 40.0);
        body = TRAIN_WINDOW * (flicker * (1.0 + 0.15 * p.pulse));
    }
    if (0.665..0.678).contains(&y) {
        body = TRAIN_STRIPE;
    }
    if y > 0.84 {
        body = Rgb::hex(18, 20, 28);
    }
    body
}

/// Дождь: косые полосы, у каждой своя скорость и фаза. Возвращает яркость 0..1.
fn rain(px: &Px, t: f32) -> f32 {
    let lane = (px.col as f32 + px.row as f32 * 0.12).floor() as i32;
    if hash1(lane.wrapping_mul(7) + 3) > 0.3 {
        return 0.0;
    }
    let v = 1.8 * (0.8 + 0.5 * hash1(lane + 99));
    let s = fract(t * v - px.y * 1.4 + hash1(lane) * 13.0);
    let len = 0.06;
    if s < len { 1.0 - s / len } else { 0.0 }
}
