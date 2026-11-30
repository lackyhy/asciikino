//! «Слияние чёрных дыр»: 36 и 29 масс Солнца, как в первом событии LIGO.
//!
//! Таймлайн (20 секунд, зациклено):
//!    0.0 –  1.5  из темноты проступают звёзды и две дыры
//!    1.5 – 10.5  спираль: дыры кружат друг вокруг друга и сближаются всё быстрее,
//!                вокруг пары медленно вращается общий фиолетовый диск
//!   10.5 – 11.9  от дыр остаются только огненные кольца, вращение бешеное
//!   12.0 – 14.5  слияние и большой взрыв: вспышка, ударная волна, огненная
//!                оболочка, лучи и искры, камеру трясёт
//!   12.0 – 19.0  одна большая дыра «звенит», бьёт джет, расходятся гравитационные волны
//!   19.0 – 20.0  затемнение
//!
//! С флагом `-r` дыры кружат вечно и не сливаются: без начала и конца.
//!
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{heat, starfield};
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;

const DURATION: f32 = 20.0;
const MERGE: f32 = 12.0;
const M1: f32 = 36.0;
const M2: f32 = 29.0;

const SPACE: Rgb = Rgb::hex(5, 5, 14);
const CIRCUM_A: Rgb = Rgb::hex(150, 50, 120);
const CIRCUM_B: Rgb = Rgb::hex(90, 50, 150);
const JET: Rgb = Rgb::hex(220, 235, 255);
const WAVE: Rgb = Rgb::hex(110, 80, 190);

/// Дыра в кадре: центр, радиус тени и насколько ярок её диск.
#[derive(Clone, Copy)]
pub(super) struct Hole {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) r: f32,
    /// 0..1: яркость аккреционного диска (к слиянию гаснет, остаётся кольцо).
    pub(super) disk: f32,
    /// Наклон диска к лучу зрения: множитель по вертикали.
    pub(super) tilt: f32,
    /// Поворот текстуры диска (вращение газа).
    pub(super) spin: f32,
}

#[derive(Clone, Copy)]
struct Params {
    t: f32,
    fade: f32,
    holes: [Option<Hole>; 2],
    /// Вспышка слияния 0..1.
    flash: f32,
    /// 0..1: «после слияния» (джет, волны).
    after: f32,
    /// Угол поворота общего диска.
    circum_spin: f32,
    pulse: f32,
    /// Секунд после слияния (отрицательно до него).
    boom: f32,
    /// Тряска камеры.
    shake: (f32, f32),
}

pub struct Merger;

impl Scene for Merger {
    fn title(&self) -> &'static str {
        "Слияние чёрных дыр"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        96.0
    }

    fn source(&self) -> &'static str {
        include_str!("merger.rs")
    }

    fn black_floor(&self) -> f32 {
        0.035
    }

    fn jitter(&self) -> f32 {
        0.3
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        if ctx.endless {
            return "бесконечно · танец двух дыр · 36 + 29 масс Солнца";
        }
        match ctx.t {
            t if t < 10.5 => "спираль · 36 + 29 масс Солнца",
            t if t < MERGE => "кольца",
            t if t < MERGE + 2.5 => "слияние · большой взрыв",
            _ => "джет и гравитационные волны · 62 массы Солнца",
        }
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        if ctx.endless {
            let p = endless_params(ctx);
            frame.shade(|px| shade(px, &p));
            return;
        }
        let t = ctx.t;
        let mut holes = [None, None];
        if t < MERGE {
            // Спираль: расстояние ~ τ^(1/4), фаза ~ τ^(5/8), где τ: время до слияния.
            let tau = (MERGE - t).max(0.02);
            let a = 0.36 * (tau / MERGE).powf(0.25);
            let phase = -3.2 * tau.powf(0.625);
            let (c, s) = (phase.cos(), phase.sin());
            let total = M1 + M2;
            let ring_only = sstep(10.5, 11.6, t);
            for (i, (m, sign)) in [(M1, -1.0), (M2, 1.0)].into_iter().enumerate() {
                let arm = a * (total - m) / total * sign;
                holes[i] = Some(Hole {
                    x: arm * c,
                    y: 0.5 + arm * s * 0.45,
                    r: 0.065 * (m / M1).sqrt() * (1.0 - 0.25 * ring_only),
                    disk: 1.0 - ring_only,
                    tilt: 0.36,
                    spin: t * (1.5 + 4.0 * ring_only),
                });
            }
        } else {
            // Одна дыра: в первые секунды «звенит» (рингдаун).
            let since = t - MERGE;
            let ring = 1.0 + 0.15 * (-since / 0.8).exp() * (since * 22.0).sin();
            holes[0] = Some(Hole {
                x: 0.0,
                y: 0.5,
                r: 0.115 * ring,
                disk: sstep(1.0, 3.0, since),
                tilt: 0.24,
                spin: t * 1.2,
            });
        }
        let p = Params {
            t,
            fade: sstep(0.0, 1.5, t) * (1.0 - sstep(19.0, 20.0, t)),
            holes,
            // Белый экран держится четверть секунды и гаснет полторы.
            flash: sstep(MERGE - 0.2, MERGE, t) * (-(t - MERGE - 0.25).max(0.0) / 0.45).exp(),
            after: sstep(MERGE, MERGE + 1.5, t),
            circum_spin: t * 0.12,
            boom: t - MERGE,
            shake: {
                let k =
                    0.035 * (-(t - MERGE).max(0.0) / 0.35).exp() * sstep(MERGE - 0.05, MERGE, t);
                (k * (t * 71.0).sin(), k * 0.6 * (t * 53.0).cos())
            },
            pulse: ctx.pulse(),
        };
        frame.shade(|px| shade(px, &p));
    }
}

/// Бесконечный танец: две дыры вечно кружат друг вокруг друга, не сливаясь.
/// Расстояние между ними медленно «дышит», общий диск вращается.
fn endless_params(ctx: &Ctx) -> Params {
    use std::f32::consts::TAU;
    let c = ctx.clock;
    let a = 0.3 + 0.035 * (c * TAU / 30.0).sin();
    let phase = -c * 0.75;
    let (co, si) = (phase.cos(), phase.sin());
    let total = M1 + M2;
    let mut holes = [None, None];
    for (i, (m, sign)) in [(M1, -1.0), (M2, 1.0)].into_iter().enumerate() {
        let arm = a * (total - m) / total * sign;
        holes[i] = Some(Hole {
            x: arm * co,
            y: 0.5 + arm * si * 0.45,
            r: 0.065 * (m / M1).sqrt(),
            disk: 1.0,
            tilt: 0.36,
            spin: c * 1.5,
        });
    }
    Params {
        t: c,
        fade: 1.0,
        holes,
        flash: 0.0,
        after: 0.0,
        circum_spin: c * 0.12,
        pulse: ctx.pulse(),
        boom: -1.0,
        shake: (0.0, 0.0),
    }
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x + p.shake.0, px.y + p.shake.1);
    let mut c = SPACE + starfield(px, p.t, 0.02);

    c += circumbinary(x, y, p);
    if p.after > 0.0 {
        c += waves(x, y, p) * p.after;
    }

    for hole in p.holes.iter().flatten() {
        c = black_hole(c, x, y, hole, p.t);
    }

    if p.after > 0.0 {
        c += jet(x, y, p) * p.after;
    }
    if (0.0..5.0).contains(&p.boom) {
        c += explosion(x, y, p.boom);
    }

    c = mix(c, Rgb::WHITE, clamp01(p.flash));
    Shade::color(c * p.fade)
}

/// Большой взрыв слияния: ударная волна, огненная оболочка, лучи и искры.
/// `s`: секунд после слияния.
fn explosion(x: f32, y: f32, s: f32) -> Rgb {
    let (dx, dy) = (x, y - 0.5);
    let r = (dx * dx + dy * dy).sqrt();
    let ang = dy.atan2(dx);
    let mut c = Rgb::BLACK;

    // Ударная волна: тонкое бело-голубое кольцо, уносится за край экрана.
    let shock_r = s * 1.15;
    let shock = (-((r - shock_r).abs()) / (0.006 + 0.012 * s)).exp() * (-s / 1.6).exp();
    c += Rgb::hex(200, 225, 255) * (shock * 1.8);

    // Огненная оболочка: медленнее, с рваным краем, остывает от белого к красному.
    let fire_r = 0.62 * (1.0 - (-s / 0.9).exp()) + 0.08 * s;
    let ragged = fbm(ang.cos() * 3.0 + s * 0.4, ang.sin() * 3.0 - s * 0.3, 4);
    let edge = fire_r * (0.8 + 0.35 * ragged);
    let shell = sstep(edge * 0.55, edge * 0.95, r) * (1.0 - sstep(edge * 0.95, edge * 1.05, r));
    let core = (1.0 - sstep(0.0, edge * 0.9, r)) * (-s / 0.6).exp();
    let cool = clamp01(1.0 - s / 3.0);
    c +=
        heat(0.2 + 0.65 * cool * cool) * ((shell * (0.6 + 0.8 * ragged) + core * 1.4) * cool * 1.6);

    // Лучи: острые радиальные полосы света в первые секунды.
    let rays = (ang * 9.0 + (ang * 4.0).sin() * 1.5).sin().abs().powi(24)
        + 0.6 * (ang * 23.0 + 1.3).sin().abs().powi(40);
    c += Rgb::hex(255, 240, 210) * (rays * (-r / (0.25 + 0.5 * s)).exp() * (-s / 0.8).exp() * 1.4);

    // Искры: в каждом из 240 секторов летит своя искра со своей скоростью.
    const SECTORS: f32 = 240.0;
    let sector = ((ang / std::f32::consts::TAU + 0.5) * SECTORS).floor();
    let id = sector as i32;
    let speed = 0.25 + 0.9 * hash1(id * 7 + 1);
    let spark_r = speed * s;
    let mid_ang = ((sector + 0.5) / SECTORS - 0.5) * std::f32::consts::TAU;
    let lateral = (ang - mid_ang).abs() * r;
    let along = (r - spark_r).abs();
    let spark = (-along / 0.012).exp() * (-lateral / 0.004).exp();
    let tail = if r < spark_r {
        (-(spark_r - r) / (0.05 * speed)).exp() * (-lateral / 0.003).exp() * 0.4
    } else {
        0.0
    };
    c += heat(0.9 - 0.5 * clamp01(s / 2.5)) * ((spark + tail) * (-s / 1.8).exp() * 1.5);
    c
}

/// Общий диск вокруг пары: наклонное кольцо с рваной текстурой, медленно вращается.
fn circumbinary(x: f32, y: f32, p: &Params) -> Rgb {
    let (dx, dy) = (x, (y - 0.5) / 0.45);
    let r = (dx * dx + dy * dy).sqrt();
    let band = sstep(0.28, 0.38, r) * (1.0 - sstep(0.46, 0.62, r));
    if band <= 0.0 {
        return Rgb::BLACK;
    }
    let ang = dy.atan2(dx) + p.circum_spin;
    let streak = fbm(ang.cos() * 3.0 + r * 6.0, ang.sin() * 3.0 + r * 6.0, 3);
    let col = mix(CIRCUM_B, CIRCUM_A, clamp01(0.5 + 0.5 * ang.sin()));
    // После слияния диск рассеивается волнами.
    col * (band * (0.35 + 0.9 * streak) * (1.0 - 0.6 * p.after))
}

/// Гравитационные волны: эллиптические кольца бегут от центра.
fn waves(x: f32, y: f32, p: &Params) -> Rgb {
    let since = p.t - MERGE;
    let (dx, dy) = (x, (y - 0.5) / 0.55);
    let r = (dx * dx + dy * dy).sqrt();
    let front = since * 0.32;
    if r > front {
        return Rgb::BLACK;
    }
    let wave = 0.5 + 0.5 * ((r - front) * 70.0).cos();
    let decay = (-(front - r) / 0.9).exp() * (0.4 + 0.6 * (-r / 0.8).exp());
    WAVE * (wave.powi(3) * decay * (0.9 + 0.35 * p.pulse))
}

/// Джет: тонкий бело-голубой луч вдоль оси вращения, по нему бегут сгустки.
fn jet(x: f32, y: f32, p: &Params) -> Rgb {
    let dy = (y - 0.5).abs();
    let core = 1.4 * (-x.abs() / 0.005).exp();
    let halo = (-x.abs() / 0.02).exp() * 0.25;
    let knots = 0.6 + 0.4 * noise(dy * 25.0 - p.t * 6.0, 3.0);
    JET * ((core + halo) * knots * sstep(0.06, 0.12, dy) * (0.85 + 0.3 * p.pulse))
}

/// Чёрная дыра: тень, фотонное кольцо, наклонный аккреционный диск и его
/// линзированное изображение, которое «обнимает» тень сверху и снизу.
pub(super) fn black_hole(c: Rgb, x: f32, y: f32, h: &Hole, t: f32) -> Rgb {
    let (dx, dy) = (x - h.x, y - h.y);
    let d = (dx * dx + dy * dy).sqrt();
    if d > h.r * 5.5 {
        return c;
    }
    let mut c = c;
    let rs = h.r;

    // Плоский диск в наклонной плоскости.
    let (ex, ey) = (dx, dy / h.tilt);
    let re = (ex * ex + ey * ey).sqrt() / rs;
    let ang = ey.atan2(ex);
    let swirl = fbm(
        (ang + h.spin).cos() * 2.0 + re * 2.0,
        (ang + h.spin).sin() * 2.0 + re * 2.0,
        3,
    );
    let doppler = 1.0 + 0.55 * (ex / (re * rs + 1e-4)); // приближающаяся сторона ярче
    let disk_k = sstep(1.3, 1.6, re) * (1.0 - sstep(3.2, 4.6, re));
    let disk = 1.9 * disk_k * h.disk * (0.45 + 0.75 * swirl) * doppler / re.powf(0.8);

    // Линзированный диск: светящийся ореол вокруг тени, ярче сверху и снизу.
    let lens_k = sstep(1.02, 1.1, d / rs) * (1.0 - sstep(1.5, 2.1, d / rs));
    let poles = 0.55 + 0.45 * (dy / (d + 1e-4)).abs();
    let lens = 1.5 * lens_k * h.disk * poles * (0.6 + 0.5 * swirl);

    // Фотонное кольцо: тонкий яркий ободок, он остаётся и когда диск гаснет.
    let ring = (-((d / rs - 1.05).abs()) / 0.05).exp() * (0.6 + 0.8 * (1.0 - h.disk));

    // Задняя половина диска (над центром) прячется за тенью, передняя её перекрывает.
    let front = dy > 0.0;
    if d < rs && !(front && disk > 0.02) {
        c = Rgb::BLACK;
    } else {
        c += heat(0.35 + 0.5 * disk.min(1.2)) * disk.min(1.6);
    }
    c += heat(0.55 + 0.3 * lens) * lens;
    c += heat(0.75) * ring * (0.85 + 0.15 * (t * 9.0).sin());
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holes_inspiral_then_merge() {
        let mut s = Merger;
        let mut f = Frame::new(40, 20, false);
        s.render(&mut f, &Ctx::at(5.0, 96.0));
        s.render(&mut f, &Ctx::at(15.0, 96.0));
        // Сцена не должна давать NaN ни в один момент.
        for t in [0.0, 3.0, 11.0, 11.99, 12.0, 12.01, 19.9] {
            s.render(&mut f, &Ctx::at(t, 96.0));
            assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
        }
    }
}
