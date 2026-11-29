//! «Глаз»: просыпается, оглядывается, моргает, а потом камера ныряет в зрачок,
//! где среди искр бьётся сердце.
//!
//! Таймлайн (29 секунд, зациклено):
//!    0.0 –  1.5  глаз закрыт
//!    1.5 –  3.0  веки открываются
//!    3.0 – 13.5  взгляд прыгает по сторонам, два моргания
//!   13.5 – 16.5  камера наезжает на радужку, зрачок расширяется
//!   16.8 – 18.8  ныряем в зрачок: внутри космос и маленькое сердце
//!   18.8 – 28.3  сердце растёт и бьётся «тук-тук», вокруг мерцают искры
//!   28.3 – 29.0  затемнение
//!
//! С флагом `-r` глаз просто живёт: смотрит по сторонам и моргает без начала и конца.
//!
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{rotate, sparkle, stroke};
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;

const DURATION: f32 = 29.0;

// Геометрия глаза в «мире» (до наезда камеры).
const EYE_CY: f32 = 0.56;
const EYE_W: f32 = 0.5;
const LID_UP: f32 = 0.2;
const LID_LO: f32 = 0.1;
const IRIS_R: f32 = 0.13;

/// Во сколько раз в итоге увеличивается зрачок: космос внутри задан в экранных
/// единицах финального кадра.
const Z_END: f32 = 70.0;

const SKIN: Rgb = Rgb::hex(214, 186, 160);
const SKIN_PINK: Rgb = Rgb::hex(196, 150, 150);
const BROW: Rgb = Rgb::hex(58, 40, 34);
const LASH: Rgb = Rgb::hex(28, 20, 26);
const SCLERA: Rgb = Rgb::hex(238, 234, 228);
const IRIS_IN: Rgb = Rgb::hex(220, 166, 44);
const IRIS_OUT: Rgb = Rgb::hex(150, 100, 18);
const LIMBUS: Rgb = Rgb::hex(48, 32, 10);
const PUPIL: Rgb = Rgb::hex(10, 8, 14);
const SPACE_A: Rgb = Rgb::hex(22, 12, 38);
const SPACE_B: Rgb = Rgb::hex(70, 34, 96);
const HEART: Rgb = Rgb::hex(240, 112, 162);
const HEART_HI: Rgb = Rgb::hex(255, 196, 220);

/// Куда смотрит глаз: (момент, смещение радужки).
const GAZE: [(f32, f32, f32); 6] = [
    (3.0, 0.0, 0.0),
    (4.6, -0.13, 0.01),
    (6.4, 0.14, 0.0),
    (8.6, 0.02, -0.025),
    (10.4, -0.08, 0.02),
    (12.2, 0.0, 0.0),
];
const BLINKS: [f32; 2] = [7.4, 12.6];

struct Params {
    t: f32,
    fade: f32,
    open: f32,
    iris: (f32, f32),
    pupil: f32,
    zoom: f32,
    cam: (f32, f32),
    /// Сердце: размер и удар.
    heart: f32,
    beat: f32,
    lashes: Vec<Stroke>,
}

pub struct Eye;

impl Scene for Eye {
    fn title(&self) -> &'static str {
        "Глаз"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        72.0
    }

    fn source(&self) -> &'static str {
        include_str!("eye.rs")
    }

    fn jitter(&self) -> f32 {
        0.28
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        if ctx.endless {
            return "бесконечно · смотрит";
        }
        match ctx.t {
            t if t < 1.5 => "спит",
            t if t < 3.0 => "просыпается",
            t if t < 13.5 => "смотрит",
            t if t < 16.8 => "наезд",
            t if t < 18.8 => "в зрачок",
            _ => "сердце",
        }
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        if ctx.endless {
            let p = endless_params(ctx, frame.aspect());
            frame.shade(|px| shade(px, &p));
            return;
        }
        let t = ctx.t;
        let mut open = sstep(1.5, 3.0, t);
        for b in BLINKS {
            open *= 1.0 - (sstep(b, b + 0.12, t) - sstep(b + 0.16, b + 0.36, t));
        }
        // Саккады: взгляд почти мгновенно перепрыгивает между точками.
        let mut gaze = (0.0, 0.0);
        for (i, &(at, gx, gy)) in GAZE.iter().enumerate() {
            let k = if i == 0 { 1.0 } else { sstep(at, at + 0.12, t) };
            gaze = (lerp(gaze.0, gx, k), lerp(gaze.1, gy, k));
        }
        let iris = (gaze.0, EYE_CY - 0.012 + gaze.1);
        // Глаз занимает ~70% ширины экрана при любых пропорциях терминала.
        let fit = (frame.aspect() * 0.7 / (2.0 * EYE_W)).clamp(0.9, 1.7);
        let dive = 5.0_f32.powf(sstep(13.5, 16.5, t)) * (Z_END / 5.0).powf(sstep(16.8, 18.8, t));
        let zoom = lerp(fit, 1.0, sstep(13.5, 16.5, t)) * dive;
        let follow = sstep(13.5, 15.0, t);
        let phase = t % ctx.beat();
        let p = Params {
            t,
            fade: sstep(0.0, 0.5, t) * (1.0 - sstep(28.3, 29.0, t)),
            open,
            iris,
            pupil: 0.05 + 0.045 * sstep(15.0, 17.0, t),
            zoom,
            cam: (lerp(0.0, iris.0, follow), lerp(0.47, iris.1, follow)),
            heart: 0.05 + 0.25 * sstep(17.5, 22.0, t),
            // «Тук-тук»: удар и чуть слабее второй сразу за ним.
            beat: (-phase / 0.07).exp()
                + 0.6 * (-(phase - 0.2).max(0.0) / 0.07).exp() * sstep(0.17, 0.2, phase),
            lashes: build_lashes(open),
        };
        frame.shade(|px| shade(px, &p));
    }
}

/// Бесконечно: глаз открыт и живёт сам по себе. Взгляд перепрыгивает в случайные
/// точки примерно раз в две секунды, глаз моргает в случайные моменты,
/// зрачок слегка дышит. Без пробуждения и без ныряния в зрачок.
fn endless_params(ctx: &Ctx, aspect: f32) -> Params {
    const LOOK: f32 = 2.1;
    const BLINK: f32 = 4.7;
    let c = ctx.clock;
    let target = |n: i32| -> (f32, f32) {
        // Иногда взгляд возвращается в центр.
        if hash1(n * 3 + 1) < 0.25 {
            return (0.0, 0.0);
        }
        ((hash1(n * 3) - 0.5) * 0.28, (hash1(n * 3 + 2) - 0.5) * 0.05)
    };
    let n = (c / LOOK).floor() as i32;
    let jump = sstep(0.0, 0.12, c - n as f32 * LOOK);
    let (a, b) = (target(n - 1), target(n));
    let gaze = (lerp(a.0, b.0, jump), lerp(a.1, b.1, jump));

    // Моргание: в каждом отрезке по 4.7 с одно, в случайный момент (иногда пропускает).
    let m = (c / BLINK).floor() as i32;
    let at = m as f32 * BLINK + 0.5 + 3.5 * hash1(m * 5 + 11);
    let blink = if hash1(m * 5 + 12) > 0.15 {
        sstep(at, at + 0.12, c) - sstep(at + 0.16, at + 0.36, c)
    } else {
        0.0
    };
    let open = 1.0 - blink;
    let iris = (gaze.0, EYE_CY - 0.012 + gaze.1);
    Params {
        t: c,
        fade: 1.0,
        open,
        iris,
        pupil: 0.05 + 0.006 * (c * 0.7).sin(),
        zoom: (aspect * 0.7 / (2.0 * EYE_W)).clamp(0.9, 1.7),
        cam: (0.0, 0.47),
        heart: 0.05,
        beat: 0.0,
        lashes: build_lashes(open),
    }
}

fn shade(px: &Px, p: &Params) -> Shade {
    // Камера: мир = центр камеры + экран / зум.
    let x = p.cam.0 + px.x / p.zoom;
    let y = p.cam.1 + (px.y - 0.5) / p.zoom;
    Shade::color(face(x, y, px, p) * p.fade)
}

/// Линии век: верхняя и нижняя граница открытой части глаза при данном `open`.
fn lids(x: f32, open: f32) -> Option<(f32, f32)> {
    let u = x / EYE_W;
    if u.abs() >= 1.0 {
        return None;
    }
    // Внешний (правый) уголок чуть выше внутреннего.
    let base = EYE_CY + 0.015 - 0.04 * (u + 1.0) * 0.5;
    let arc = 1.0 - u * u;
    let closed = base + 0.045 * arc.powf(0.9);
    let up = base - LID_UP * arc.powf(0.75) * (1.0 + 0.12 * u);
    let lo = base + LID_LO * arc.powf(0.9);
    let y_up = lerp(closed, up, open);
    let y_lo = lerp(closed, lo, open).max(y_up);
    Some((y_up, y_lo))
}

fn face(x: f32, y: f32, px: &Px, p: &Params) -> Rgb {
    let grain = fbm(x * 40.0, y * 40.0, 3);
    let mut c = SKIN * (0.9 + 0.16 * grain);

    // Розовая тень вокруг глаза и складка века.
    let dx = x / (EYE_W * 1.15);
    let dy = (y - EYE_CY + 0.05) / 0.22;
    let socket = (1.0 - (dx * dx + dy * dy)).max(0.0);
    c = mix(c, SKIN_PINK, socket.powf(0.7) * 0.55);
    if let Some((up_open, _)) = lids(x, 1.0) {
        let crease = up_open - 0.075;
        c = c * (1.0 - 0.18 * (-((y - crease).abs()) / 0.008).exp() * p.open);
    }

    c = eyebrow(c, x, y);

    if let Some((y_up, y_lo)) = lids(x, p.open) {
        if y > y_up && y < y_lo {
            c = eyeball(x, y, y_up, px, p);
        }
        // Линия века: тёмная кромка, к внешнему уголку толще.
        let u = x / EYE_W;
        let liner = 0.007 + 0.006 * (u + 1.0) * 0.5;
        if (y - y_up).abs() < liner && p.open > 0.02 || (p.open <= 0.02 && (y - y_up).abs() < liner)
        {
            c = LASH;
        }
    }
    lashes(c, x, y, &p.lashes)
}

fn eyebrow(c: Rgb, x: f32, y: f32) -> Rgb {
    let u = (x + 0.02) / 0.56;
    if u.abs() >= 1.0 {
        return c;
    }
    let mid = EYE_CY - 0.37 - 0.06 * (1.0 - (u - 0.1).powi(2));
    let thick = 0.045 * (1.0 - u * u).powf(0.5) * (1.0 - 0.35 * u);
    let d = (y - mid).abs();
    if d > thick {
        return c;
    }
    // Волоски: штрихи, наклонённые вдоль брови.
    let hair = noise(x * 90.0 + y * 40.0, y * 25.0).powf(1.5);
    let k = (1.0 - d / thick).powf(0.4) * (0.8 + 0.45 * hair);
    mix(c, BROW, clamp01(k))
}

fn eyeball(x: f32, y: f32, y_up: f32, px: &Px, p: &Params) -> Rgb {
    // Белок: тень от верхнего века и розовый внутренний уголок.
    let u = x / EYE_W;
    let mut c = SCLERA * (1.0 - 0.38 * (-(y - y_up) / 0.035).exp());
    c = mix(c, Rgb::hex(220, 150, 150), (-(u + 1.0) / 0.09).exp() * 0.8);
    c = c * (0.9 + 0.1 * (1.0 - u * u));

    let (ix, iy) = p.iris;
    let (dx, dy) = (x - ix, y - iy);
    let d = (dx * dx + dy * dy).sqrt();
    if d < IRIS_R {
        let rr = d / IRIS_R;
        let ang = dy.atan2(dx);
        let streak = noise(ang * 14.0, rr * 2.5) * 0.6 + noise(ang * 41.0, rr * 6.0) * 0.4;
        let mut ic = mix(IRIS_IN, IRIS_OUT, rr) * (0.7 + 0.55 * streak);
        ic += Rgb::hex(255, 220, 120) * (0.25 * (-((rr - 0.48).abs()) / 0.06).exp());
        ic = mix(ic, LIMBUS, sstep(0.86, 1.0, rr));
        ic = ic * (1.0 - 0.45 * (-(y - y_up) / 0.04).exp());
        c = ic;

        // Зрачок — окно в космос.
        if d < p.pupil {
            let edge = sstep(p.pupil * 0.94, p.pupil, d);
            let inside = cosmos(dx * Z_END, dy * Z_END, px, p);
            let k = sstep(4.0, 12.0, p.zoom);
            c = mix(mix(PUPIL, inside, k), c, edge);
        }
        // Блики.
        for (ox, oy, r, k) in [(-0.38, -0.38, 0.022, 1.0), (0.3, 0.22, 0.009, 0.6)] {
            let hd = ((x - ix - ox * IRIS_R).powi(2) + (y - iy - oy * IRIS_R).powi(2)).sqrt();
            c = mix(c, Rgb::WHITE, k * (1.0 - sstep(r * 0.7, r, hd)));
        }
    }
    c
}

/// Отрезок ресницы с заранее посчитанной рамкой, чтобы быстро отбрасывать далёкие клетки.
#[derive(Clone, Copy)]
struct Stroke {
    a: (f32, f32),
    b: (f32, f32),
    w: f32,
    ink: f32,
    lo: (f32, f32),
    hi: (f32, f32),
}

impl Stroke {
    fn new(a: (f32, f32), b: (f32, f32), w: f32, ink: f32) -> Self {
        Self {
            a,
            b,
            w,
            ink,
            lo: (a.0.min(b.0) - w, a.1.min(b.1) - w),
            hi: (a.0.max(b.0) + w, a.1.max(b.1) + w),
        }
    }
}

/// Ресницы: изогнутые штрихи от кромки века. Открытый глаз: вверх и наружу,
/// закрытый: вниз. Считаются один раз на кадр.
fn build_lashes(open: f32) -> Vec<Stroke> {
    let mut out = Vec::with_capacity(120);
    // Верхние ресницы: два отрезка на каждую, чтобы получился изгиб.
    for i in 0..48 {
        let u = -0.86 + 1.84 * i as f32 / 47.0;
        let rx = u * EYE_W;
        let Some((ry, _)) = lids(rx, open) else {
            continue;
        };
        let len = 0.035 + 0.06 * ((u + 1.0) * 0.5).powf(1.6) + 0.006 * hash1(i);
        let tilt = 0.15 + 0.85 * u; // наклон наружу
        let up_dir = rotate(0.0, -1.0, tilt * 0.6);
        let down_dir = rotate(0.0, 1.0, -tilt * 0.5);
        let dir = (
            lerp(down_dir.0, up_dir.0, open),
            lerp(down_dir.1, up_dir.1, open),
        );
        let curl = rotate(dir.0, dir.1, tilt * 0.7 * open);
        let mid = (rx + dir.0 * len * 0.55, ry + dir.1 * len * 0.55);
        let tip = (mid.0 + curl.0 * len * 0.5, mid.1 + curl.1 * len * 0.5);
        let w = 0.0045 * (1.0 + 0.4 * (u + 1.0) * 0.5);
        out.push(Stroke::new((rx, ry), mid, w, 1.0));
        out.push(Stroke::new(mid, tip, w * 0.7, 1.0));
    }
    // Нижние ресницы: короткие и редкие, видны только у открытого глаза.
    if open > 0.3 {
        for i in 0..18 {
            let u = -0.6 + 1.5 * i as f32 / 17.0;
            let rx = u * EYE_W;
            let Some((_, ry)) = lids(rx, open) else {
                continue;
            };
            let len = (0.012 + 0.016 * ((u + 1.0) * 0.5)) * open;
            let dir = rotate(0.0, 1.0, -(0.2 + 0.6 * u) * 0.6);
            let tip = (rx + dir.0 * len, ry + dir.1 * len);
            out.push(Stroke::new((rx, ry), tip, 0.003, 0.7));
        }
    }
    out
}

fn lashes(c: Rgb, x: f32, y: f32, strokes: &[Stroke]) -> Rgb {
    let mut ink: f32 = 0.0;
    for s in strokes {
        if x < s.lo.0 || x > s.hi.0 || y < s.lo.1 || y > s.hi.1 {
            continue;
        }
        ink = ink.max(s.ink * stroke(x, y, s.a, s.b, s.w));
    }
    mix(c, LASH, ink)
}

/// Космос внутри зрачка. Координаты: экранные единицы финального кадра (центр = 0).
fn cosmos(x: f32, y: f32, px: &Px, p: &Params) -> Rgb {
    let r = (x * x + y * y).sqrt();
    let neb = fbm(x * 2.0 + p.t * 0.03, y * 2.0, 4);
    let mut c = mix(
        SPACE_A,
        SPACE_B,
        clamp01(neb * 1.3 - 0.2) * (1.0 - 0.3 * r.min(1.0)),
    );

    // Искры ✦: разбросаны по кругу, мерцают каждая в своём ритме.
    for i in 0..26 {
        let a = hash1(i * 3) * std::f32::consts::TAU;
        let rad = 0.18 + 0.75 * hash1(i * 3 + 1).sqrt();
        let (sx, sy) = (a.cos() * rad * 1.4, a.sin() * rad * 0.62);
        let tw = (0.5 + 0.5 * (p.t * (1.5 + hash1(i * 7) * 2.0) + i as f32).sin()).powi(2);
        let size = 0.012 + 0.028 * hash1(i * 3 + 2);
        c += Rgb::hex(255, 240, 255) * (sparkle(x, y, sx, sy, size) * tw * 0.9);
    }
    // Мелкая звёздная пыль, привязанная к клеткам.
    let h = hash2(px.col as i32 * 5 + 1, px.row as i32 * 11 + 7);
    if h < 0.03 {
        c += Rgb::hex(220, 200, 255) * (0.3 + 0.4 * (p.t * 3.0 + h * 400.0).sin().abs());
    }

    // Сердце: классическая кривая (x²+y²−1)³ − x²y³ ≤ 0, бьётся «тук-тук».
    let s = p.heart * (1.0 + 0.1 * p.beat);
    let (hx, hy) = (x / s, -(y / s) * 1.1 + 0.1);
    let f = (hx * hx + hy * hy - 1.0).powi(3) - hx * hx * hy.powi(3);
    if f <= 0.0 {
        let shine = (-(((hx + 0.45).powi(2) + (hy - 0.45).powi(2)).sqrt()) / 0.35).exp();
        let rim = sstep(-0.04, 0.0, f);
        let mut h = HEART * (0.85 + 0.25 * p.beat) + HEART_HI * (shine * 0.7);
        h = mix(h, HEART * 0.6, rim);
        c = h;
    } else {
        c += HEART * (0.25 * p.beat * (-(f.powf(0.3)) / 0.25).exp());
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Eye;
        let mut f = Frame::new(48, 20, false);
        for i in 0..116 {
            let t = i as f32 * DURATION / 116.0;
            s.render(&mut f, &Ctx::at(t, 72.0));
            assert!(f.cells.iter().all(|c| c.color.g.is_finite()));
        }
    }

    #[test]
    fn closed_eye_has_no_gap() {
        let (up, lo) = lids(0.0, 0.0).unwrap();
        assert!((lo - up).abs() < 1e-6);
        let (up, lo) = lids(0.0, 1.0).unwrap();
        assert!(lo - up > 0.25);
    }
}
