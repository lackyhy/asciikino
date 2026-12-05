//! «Рождение чёрной дыры»: звезда вспыхивает, коллапсирует, и из вспышки
//! появляется чёрная дыра с диском, линзой и джетом.
//! По мотивам ролика @jonn.wy, написано заново.
//!
//! Таймлайн (22.5 секунды, зациклено):
//!    0.0 –  1.2  тусклая серая звезда
//!    1.2 –  2.4  звезда разгорается белым, проступают звёзды
//!    2.4 –  3.0  коллапс: звезда сжимается, синее кольцо стягивается внутрь
//!    3.0 –  3.9  вспышка: белое кольцо ударной волны, небо светлеет
//!    3.6 –  5.5  чёрная дыра: фиолетовое фотонное кольцо, звёзды закручиваются дугами
//!    5.3 –  9.0  разгорается аккреционный диск: тонкая полоса и линза над и под тенью
//!    8.5 – 15.0  джет, диск раскрывается и толстеет, фиолетовая туманность
//!   15.0 – 19.5  диск снова сужается, вокруг светится линзированный фон
//!   19.6 – 22.5  камера ныряет к краю тени и наклоняется, всё гаснет
//!
//! С флагом `-r` дыра просто живёт: диск, линза, джет и закрученные звёзды.
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{heat, rotate, starfield};
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;
use std::f32::consts::TAU;

const DURATION: f32 = 22.5;
/// Радиус тени в долях высоты кадра.
const RS: f32 = 0.2;

const STAR_DIM: Rgb = Rgb::hex(95, 95, 90);
const STAR_HOT: Rgb = Rgb::hex(250, 245, 225);
const FLASH: Rgb = Rgb::hex(255, 250, 240);
const COLLAPSE: Rgb = Rgb::hex(110, 150, 255);
const PHOTON: Rgb = Rgb::hex(170, 120, 230);
const NEBULA: Rgb = Rgb::hex(80, 40, 120);
const HALO: Rgb = Rgb::hex(190, 180, 215);
const JET: Rgb = Rgb::hex(130, 165, 255);
const TRAIL: Rgb = Rgb::hex(215, 220, 240);

struct Params {
    t: f32,
    /// Камера: увеличение и куда смотрит (в единицах высоты от центра).
    zoom: f32,
    look: (f32, f32),
    /// Наклон камеры, радианы.
    roll: f32,
    /// Звезда: радиус, яркость 0..1, раскалённость 0..1.
    star_r: f32,
    star: f32,
    star_hot: f32,
    /// Синее кольцо коллапса и белая ударная волна: радиус и сила.
    collapse_r: f32,
    collapse: f32,
    shock_r: f32,
    shock: f32,
    /// Насколько появилась тень 0..1.
    hole: f32,
    /// Диск: сила, наклон (0 = ребром), скорость вращения по часам.
    disk: f32,
    tilt: f32,
    spin: f32,
    jet: f32,
    /// Неподвижные звёзды ↔ закрученные дуги.
    swirl: f32,
    nebula: f32,
    halo: f32,
    /// Затемнение в конце.
    fade: f32,
}

pub struct Birth;

impl Scene for Birth {
    fn title(&self) -> &'static str {
        "Рождение чёрной дыры"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        60.0
    }

    fn source(&self) -> &'static str {
        include_str!("birth.rs")
    }

    fn black_floor(&self) -> f32 {
        0.03
    }

    fn jitter(&self) -> f32 {
        0.25
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        if ctx.endless {
            return "бесконечно · чёрная дыра";
        }
        match ctx.t {
            t if t < 2.4 => "звезда",
            t if t < 3.6 => "коллапс",
            t if t < 5.5 => "горизонт событий",
            t if t < 8.5 => "аккреционный диск",
            t if t < 20.3 => "джет",
            _ => "за горизонт",
        }
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let p = if ctx.endless {
            endless(ctx.clock)
        } else {
            story(ctx.t)
        };
        frame.shade(|px| shade(px, &p));
    }
}

fn story(t: f32) -> Params {
    let dive = sstep(19.6, 22.2, t);
    Params {
        t,
        zoom: (1.0 + 0.22 * sstep(9.0, 12.0, t) * (1.0 - sstep(14.5, 17.5, t)))
            * (dive * 0.95).exp(),
        look: (-0.03 * dive, 0.01 * dive),
        roll: -0.4 * dive,
        star_r: 0.18 - 0.01 * sstep(1.2, 2.2, t) - 0.08 * sstep(2.3, 2.9, t),
        star: (0.45 + 0.55 * sstep(1.1, 1.7, t)) * (1.0 - sstep(2.9, 3.1, t)),
        star_hot: sstep(1.1, 1.8, t),
        collapse_r: lerp(0.3, 0.06, sstep(2.5, 3.0, t)),
        collapse: sstep(2.4, 2.6, t) * (1.0 - sstep(2.95, 3.1, t)),
        shock_r: lerp(0.06, 0.5, sstep(2.95, 3.6, t).sqrt()),
        shock: sstep(2.95, 3.05, t) * (1.0 - sstep(3.4, 4.0, t)),
        hole: sstep(3.3, 4.2, t),
        disk: sstep(5.3, 7.0, t) * (0.6 + 0.5 * sstep(7.0, 9.0, t)),
        tilt: 0.05
            + 0.05 * sstep(6.5, 9.0, t)
            + 0.28 * sstep(9.5, 11.8, t) * (1.0 - sstep(14.0, 17.0, t))
            - 0.02 * sstep(17.0, 19.0, t),
        spin: t * 0.9,
        jet: sstep(8.5, 10.0, t),
        swirl: sstep(3.5, 4.6, t),
        nebula: 0.35 * sstep(1.2, 2.2, t) * (1.0 - sstep(3.8, 4.4, t))
            + sstep(9.0, 11.0, t) * (1.0 - sstep(17.0, 19.0, t)),
        halo: sstep(15.0, 16.8, t) * (1.0 - sstep(18.5, 19.8, t)),
        fade: 1.0 - sstep(21.9, 22.45, t),
    }
}

fn endless(c: f32) -> Params {
    let breathe = 0.5 - 0.5 * (c * TAU / 40.0).cos();
    Params {
        t: c,
        zoom: 1.0 + 0.1 * breathe,
        look: (0.0, 0.0),
        roll: 0.0,
        star_r: 0.0,
        star: 0.0,
        star_hot: 0.0,
        collapse_r: 0.0,
        collapse: 0.0,
        shock_r: 0.0,
        shock: 0.0,
        hole: 1.0,
        disk: 1.1,
        tilt: 0.045 + 0.2 * breathe,
        spin: c * 0.9,
        jet: 1.0,
        swirl: 1.0,
        nebula: 0.4 + 0.5 * breathe,
        halo: 0.0,
        fade: 1.0,
    }
}

/// Свет диска в точке его плоскости `(u, w)` (в радиусах тени):
/// концентрические струи, правая сторона летит на нас и потому белее.
fn disk_light(u: f32, w: f32, spin: f32, outer: f32) -> (f32, f32) {
    let rho = (u * u + w * w).sqrt();
    if !(1.45..7.0).contains(&rho) {
        return (0.0, 0.0);
    }
    // Вращение: внутренние кольца быстрее.
    let a = w.atan2(u) - spin / rho.powf(1.5);
    let flow = fbm(a.cos() * 1.6 + 7.0, a.sin() * 1.6, 3);
    // Струи вдоль орбит: шум по радиусу, сдвинутый потоком.
    let streak = sstep(0.3, 0.8, noise(rho * 13.0, flow * 1.2 + 1.0));
    let fine = 0.55 + 0.45 * noise(rho * 41.0, flow * 2.5);
    let edge = sstep(1.45, 1.7, rho) * (1.0 - sstep(outer * 0.55, outer, rho));
    let doppler = clamp01(0.5 + 0.45 * u / rho);
    let k =
        edge * (0.25 + 0.95 * streak.powf(1.6) * fine) * (0.55 + 0.9 * doppler) / rho.powf(0.55);
    (k, doppler)
}

/// Звёзды, закрученные вокруг дыры: каждая оставляет дугу.
fn trails(r: f32, ang: f32, t: f32, cell: f32) -> f32 {
    let step = cell * 1.1;
    let ring = (r / step).floor();
    let id = ring as i32;
    let mut v: f32 = 0.0;
    for s in 0..2 {
        let h = hash1(id * 7 + s * 131);
        if h > 0.55 {
            continue;
        }
        let rr = (ring + 0.5) * step;
        let omega = 0.35 / (rr + 0.08).powf(1.5);
        let head = hash1(id * 7 + s * 131 + 1) * TAU + t * omega;
        let len = (0.15 + 0.35 * hash1(id * 7 + s * 131 + 2)) * (0.6 + 0.6 * sstep(0.5, 0.1, rr));
        let behind = (head - ang).rem_euclid(TAU);
        if behind < len {
            let b = (1.0 - behind / len) * (0.35 + 0.65 * hash1(id * 7 + s * 131 + 3));
            v = v.max(b);
        }
    }
    v * (1.0 - sstep(cell * 0.35, cell * 0.6, (r - (ring + 0.5) * step).abs()))
}

fn shade(px: &Px, p: &Params) -> Shade {
    // Координаты в радиусах тени, центр дыры в центре кадра.
    let (x, y) = rotate(px.x / p.zoom, (px.y - 0.5) / p.zoom, p.roll);
    let (x, y) = (p.look.0 + x, p.look.1 + y);
    let cell = px.cell_h / p.zoom;
    let r = (x * x + y * y).sqrt();
    let ang = y.atan2(x);
    let (u, v) = (x / RS, y / RS);
    let d = r / RS;

    // Фон: туманность и звёзды; после коллапса звёзды тянутся дугами вокруг дыры.
    let neb = fbm(x * 2.2 + 3.0, y * 2.2 + p.t * 0.01, 4);
    let corner = clamp01(0.6 * (x + 0.1) - 0.6 * y);
    let mut c = NEBULA * (p.nebula * sstep(0.4, 0.85, neb) * (0.5 + 0.8 * corner));
    if p.swirl < 1.0 {
        c += starfield(px, p.t, 0.04 * (0.35 + 0.65 * p.star_hot)) * (1.0 - p.swirl);
    }
    if p.swirl > 0.0 {
        let tr = trails(r, ang, p.t, cell);
        let near = sstep(RS * 1.05, RS * 1.6, r);
        c += TRAIL * (tr * p.swirl * near * 0.9);
    }
    // Линзированный фон: светлое кольцо вокруг дыры.
    if p.halo > 0.0 {
        let ringk = (-((r - 0.52).abs()) / 0.16).exp();
        c += HALO * (p.halo * 0.4 * ringk * (0.7 + 0.5 * neb));
    }

    // Звезда до коллапса.
    if p.star > 0.0 {
        let k = 1.0 - sstep(p.star_r - cell * 0.6, p.star_r + cell * 0.2, r);
        let tex = 0.85 + 0.15 * noise(x * 40.0, y * 40.0);
        let col = mix(STAR_DIM, STAR_HOT, p.star_hot) * tex;
        c = mix(c, col, k * p.star);
        c += STAR_HOT * (p.star * p.star_hot * 0.35 * (-(r - p.star_r).max(0.0) / 0.04).exp());
    }
    // Синее кольцо коллапса.
    if p.collapse > 0.0 {
        c += COLLAPSE * (p.collapse * 1.2 * (-((r - p.collapse_r).abs()) / 0.02).exp());
    }
    // Вспышка: белое кольцо и светлое небо.
    if p.shock > 0.0 {
        let ring = (-((r - p.shock_r).abs()) / 0.03).exp();
        c += Rgb::hex(70, 62, 85) * (p.shock * 0.9);
        c += FLASH * (p.shock * (1.6 * ring + 0.5 * (-r / 0.12).exp()));
    }

    if p.hole > 0.0 {
        // Фотонное кольцо: фиолетовое, пока нет диска.
        let photon = (-((d - 1.03).abs()) / 0.06).exp();
        c += PHOTON * (p.hole * photon * (0.2 + 0.75 * (1.0 - p.disk.min(1.0))));

        // Прямой диск: плоскость под малым углом, ближняя половина ниже центра.
        let tilt = p.tilt.max(0.02);
        let (dk, dop) = disk_light(u, v / tilt, p.spin, 6.0);
        // Линзированный задний край над тенью: эллипс шириной ρ и высотой b(ρ).
        let (tk, tdop) = if v < 0.0 {
            lensed_top(u, v, p.spin, tilt)
        } else {
            (0.0, 0.0)
        };
        // Нижнее изображение: кольца, обнимающие тень снизу.
        // Берём свет того же диска, сжатый в узкое кольцо 1.03–1.4.
        let bk = if v > 0.0 && d > 1.0 {
            let rho = 1.45 + (d - 1.03) * 5.0;
            let (k, _) = disk_light(ang.cos() * rho, ang.sin() * rho, p.spin, 6.0);
            k * 1.1 * sstep(0.0, 0.3, v)
        } else {
            0.0
        };

        let shadow = d < 1.0;
        // Задняя половина прямого диска уходит за тень.
        // Над плоскостью прямой диск виден лишь тонкой линией: остальное даёт линза.
        let dk = if v < 0.0 {
            if shadow {
                0.0
            } else {
                dk * (1.0 - sstep(0.0, 0.15 + tilt * 0.6, -v))
            }
        } else {
            dk
        };
        if shadow {
            c = c * (1.0 - p.hole);
        }
        let glow = p.disk * p.hole;
        // Левая сторона оранжево-красная, правая (летит на нас) почти белая.
        let tone = |k: f32, dop: f32| -> Rgb {
            let hot = heat(0.24 + 0.2 * k.min(1.5));
            mix(hot, Rgb::hex(255, 240, 225), dop.powi(3) * 0.9) * (k * 1.8)
        };
        c += tone(dk * glow, dop);
        c += tone(tk * glow, tdop);
        c += tone(bk * glow, 0.5);

        // Джет вдоль оси вращения, сгустки бегут от дыры.
        if p.jet > 0.0 && !shadow {
            let ay = y.abs();
            let core = (-x.abs() / 0.008).exp() + 0.35 * (-x.abs() / 0.04).exp();
            let knots = 0.6 + 0.4 * noise(ay * 14.0 - p.t * 3.0, 1.7);
            let reach = sstep(RS * 0.9, RS * 1.3, ay) * (1.0 - sstep(0.4, 1.1, ay));
            c += JET * (p.jet * core * knots * reach * 0.9);
        }
    }

    c = c * p.fade;
    Shade::color(c)
}

/// Линзированное изображение дальней половины диска над тенью.
/// Кольцо диска радиуса ρ видно горбом: высота b(ρ) над центром, к краям
/// `±ρ` он опускается в плоскость диска.
fn lensed_top(u: f32, v: f32, spin: f32, tilt: f32) -> (f32, f32) {
    // Высота горба быстро упирается в ~1.8 радиуса: дуга узкая и обнимает тень.
    let b = |rho: f32| 1.85 - 0.63 * (-(rho - 1.45) / 1.3).exp() + tilt * 1.3;
    // Внутренние кольца почти круглые, внешние расходятся крыльями.
    let h = |rho: f32| {
        b(rho)
            * (1.0 - (u / rho).powi(2))
                .max(0.0)
                .powf(0.5 + 0.35 * (rho - 1.45))
    };
    let target = -v;
    let (mut lo, mut hi) = (1.45f32.max(u.abs()), 7.0f32);
    if lo >= hi || h(lo) > target || h(hi) < target {
        return (0.0, 0.0);
    }
    for _ in 0..14 {
        let mid = 0.5 * (lo + hi);
        if h(mid) < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let rho = 0.5 * (lo + hi);
    // Точка дальней стороны диска, которую мы видим в этом месте.
    let w = -(rho * rho - u * u).max(0.0).sqrt();
    let (k, dop) = disk_light(u, w, spin, 4.2 + tilt * 4.0);
    (k * 1.05, dop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Birth;
        let mut f = Frame::new(60, 24, false);
        for i in 0..46 {
            s.render(&mut f, &Ctx::at(i as f32 * 0.5, 60.0));
            assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
        }
    }
}
