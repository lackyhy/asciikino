//! «Сакура»: из искр вырастает дерево, цветёт, облетает и рассыпается обратно.
//! По мотивам ролика @jonn.wy, написано заново.
//!
//! Таймлайн (22 секунды, зациклено):
//!    0.0 –  1.6  искры падают сверху и собираются над красным заревом
//!    1.2 –  2.2  светящееся семечко
//!    2.0 –  4.0  растёт ствол
//!    4.0 –  8.2  ветки делятся всё мельче
//!    7.2 –  8.8  на кончиках набухают почки
//!    8.5 –  9.7  взрывается розовый цвет
//!    9.8 – 14.6  камера наезжает на крону и отъезжает
//!   13.0 – 19.0  лепестки облетают, крона редеет
//!   18.4 – 19.8  крона желтеет
//!   19.8 – 22.0  дерево рассыпается искрами, остаётся зарево
//!
//! С флагом `-r` дерево всегда в цвету, качается на ветру и роняет лепестки.
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::stroke;
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;

const DURATION: f32 = 22.0;
const GROUND: f32 = 0.82;
const DEPTH: usize = 6;

const BG_TOP: Rgb = Rgb::hex(10, 10, 18);
const BG_LOW: Rgb = Rgb::hex(22, 16, 24);
const EMBER: Rgb = Rgb::hex(255, 70, 30);
const BARK: Rgb = Rgb::hex(205, 120, 70);
const BUD: Rgb = Rgb::hex(255, 150, 90);
const PINK: Rgb = Rgb::hex(255, 140, 200);
const PINK_HI: Rgb = Rgb::hex(255, 225, 240);
const PINK_LO: Rgb = Rgb::hex(190, 70, 140);
const GOLD: Rgb = Rgb::hex(255, 170, 70);
const SEED: Rgb = Rgb::hex(255, 230, 120);

/// Ветка: начало, конец, глубина, насколько выросла 0..1.
#[derive(Clone, Copy)]
struct Branch {
    a: (f32, f32),
    b: (f32, f32),
    depth: usize,
    #[allow(dead_code)]
    grown: f32,
}

/// Облако цвета на кончике ветки.
#[derive(Clone, Copy)]
struct Bloom {
    c: (f32, f32),
    r: f32,
    seed: i32,
}

struct Params {
    t: f32,
    branches: Vec<Branch>,
    blooms: Vec<Bloom>,
    /// Яркость семечка, почек, цвета, распада.
    seed: f32,
    buds: f32,
    bloom: f32,
    gold: f32,
    dissolve: f32,
    /// Сколько лепестков летит 0..1.
    fall: f32,
    /// Падающие искры в начале 0..1.
    gather: f32,
    zoom: f32,
}

pub struct Sakura;

impl Scene for Sakura {
    fn title(&self) -> &'static str {
        "Сакура"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        70.0
    }

    fn source(&self) -> &'static str {
        include_str!("sakura.rs")
    }

    fn black_floor(&self) -> f32 {
        0.025
    }

    fn jitter(&self) -> f32 {
        0.2
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        if ctx.endless {
            return "бесконечно · сакура в цвету";
        }
        match ctx.t {
            t if t < 2.0 => "семечко",
            t if t < 8.2 => "растёт",
            t if t < 13.0 => "цветёт",
            t if t < 19.8 => "облетает",
            _ => "рассыпается",
        }
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let (t, c) = (ctx.t, ctx.clock);
        let endless = ctx.endless;
        let p = if endless {
            build(c, 99.0, 1.0).with(|p| {
                p.bloom = 1.0;
                p.buds = 0.0;
                p.fall = 0.7;
            })
        } else {
            let zoom = 1.0 + 0.9 * sstep(9.8, 11.8, t) * (1.0 - sstep(12.8, 14.6, t))
                - 0.12 * sstep(14.0, 15.0, t) * (1.0 - sstep(16.0, 17.5, t));
            build(c, t, 1.0).with(|p| {
                p.t = t;
                p.seed = sstep(1.0, 1.4, t) * (1.0 - sstep(2.2, 3.0, t));
                p.buds = sstep(7.2, 8.0, t) * (1.0 - sstep(8.8, 9.6, t));
                p.bloom = sstep(8.5, 9.7, t) * (1.0 - 0.35 * sstep(14.0, 19.0, t));
                p.gold = sstep(18.4, 19.8, t);
                p.dissolve = sstep(19.8, 21.6, t);
                p.fall = sstep(13.0, 14.0, t) * (1.0 - sstep(20.5, 21.5, t));
                p.gather = 1.0 - sstep(1.2, 1.8, t);
                p.zoom = zoom;
            })
        };
        frame.shade(|px| shade(px, &p));
    }
}

trait With: Sized {
    fn with(self, f: impl FnOnce(&mut Self)) -> Self;
}

impl With for Params {
    fn with(mut self, f: impl FnOnce(&mut Self)) -> Self {
        f(&mut self);
        self
    }
}

/// Дерево к моменту `story`: рост по таймлайну, качание по непрерывным часам `clock`.
fn build(clock: f32, story: f32, _scale: f32) -> Params {
    let mut branches = Vec::with_capacity(160);
    let mut blooms = Vec::with_capacity(80);
    // Ствол растёт 2–4 с, каждый следующий ярус за 0.7 с.
    let grow = |depth: usize| -> f32 {
        let start = if depth == 0 {
            2.0
        } else {
            4.0 + (depth - 1) as f32 * 0.7
        };
        let dur = if depth == 0 { 2.0 } else { 0.75 };
        sstep(start, start + dur, story)
    };
    #[allow(clippy::too_many_arguments)]
    fn grow_branch(
        out: &mut Vec<Branch>,
        blooms: &mut Vec<Bloom>,
        a: (f32, f32),
        ang: f32,
        len: f32,
        depth: usize,
        id: i32,
        clock: f32,
        grow: &dyn Fn(usize) -> f32,
    ) {
        let g = grow(depth);
        if g <= 0.0 {
            return;
        }
        // Ветер качает тонкие ветки сильнее.
        let sway = 0.02 * depth as f32 * (clock * 0.9 + id as f32 * 0.37).sin();
        // Ветка не прямая: два отрезка с изгибом посередине.
        let bend = (hash1(id * 29) - 0.5) * 0.45;
        let a0 = ang + sway;
        let mid = (
            a.0 + a0.cos() * len * 0.5 * g,
            a.1 + a0.sin() * len * 0.5 * g,
        );
        // Изгиб тянет ветку обратно вверх, чтобы крона не свисала.
        let a1 = lerp(a0 + bend, -std::f32::consts::FRAC_PI_2, 0.12);
        let b = (
            mid.0 + a1.cos() * len * 0.5 * g,
            mid.1 + a1.sin() * len * 0.5 * g,
        );
        out.push(Branch {
            a,
            b: mid,
            depth,
            grown: g,
        });
        out.push(Branch {
            a: mid,
            b,
            depth,
            grown: g,
        });
        // Цвет комьями вдоль веток: на конце и в середине.
        if depth >= 2 {
            blooms.push(Bloom {
                c: b,
                r: 0.05 + 0.03 * hash1(id) - 0.004 * depth as f32,
                seed: id,
            });
            if depth <= 4 {
                blooms.push(Bloom {
                    c: mid,
                    r: 0.04 + 0.025 * hash1(id * 3 + 7),
                    seed: id * 3 + 7,
                });
            }
        }
        if depth >= DEPTH || g < 1.0 {
            return;
        }
        // Развилка: низкая широкая «V», дальше 2–3 ветки вверх и в стороны.
        let kids = if depth >= 2 && hash1(id * 7 + 1) > 0.5 {
            3
        } else {
            2
        };
        for k in 0..kids {
            let spread = if depth == 0 {
                0.55 + 0.08 * hash1(id + k)
            } else {
                0.3 + 0.3 * hash1(id * 13 + k)
            };
            let off = if kids == 2 {
                if k == 0 {
                    -spread
                } else {
                    spread * (0.85 + 0.3 * hash1(id * 5 + k))
                }
            } else {
                (k as f32 - 1.0) * spread
            };
            let shrink = if depth == 0 {
                1.05
            } else {
                0.7 + 0.12 * hash1(id * 17 + k)
            };
            grow_branch(
                out,
                blooms,
                b,
                a1 + off,
                len * shrink,
                depth + 1,
                id * 3 + k + 1,
                clock,
                grow,
            );
        }
    }
    grow_branch(
        &mut branches,
        &mut blooms,
        (0.0, GROUND),
        -std::f32::consts::FRAC_PI_2 + 0.05,
        0.17,
        0,
        1,
        clock,
        &grow,
    );
    Params {
        t: clock,
        branches,
        blooms,
        seed: 0.0,
        buds: 0.0,
        bloom: 0.0,
        gold: 0.0,
        dissolve: 0.0,
        fall: 0.0,
        gather: 0.0,
        zoom: 1.0,
    }
}

fn shade(px: &Px, p: &Params) -> Shade {
    // Камера: наезд на крону.
    let (cx, cy) = (0.0, 0.42);
    let x = cx + px.x / p.zoom;
    let y = cy + (px.y - cy) / p.zoom;

    let mut c = mix(BG_TOP, BG_LOW, sstep(0.0, 1.0, y));
    // Красное зарево у земли.
    let e = ((x / 0.3).powi(2) + ((y - GROUND - 0.02) / 0.07).powi(2)).sqrt();
    c += EMBER * ((-e * 1.3).exp() * (1.15 - 0.45 * p.bloom));

    let mut glyph = None;
    let fade = 1.0 - p.dissolve;

    // Ветки.
    if fade > 0.0 {
        for br in &p.branches {
            let w = (0.02 * 0.62f32.powi(br.depth as i32)).max(px.cell_w * 0.5 / p.zoom);
            let (lo_x, hi_x) = (br.a.0.min(br.b.0) - w, br.a.0.max(br.b.0) + w);
            let (lo_y, hi_y) = (br.a.1.min(br.b.1) - w, br.a.1.max(br.b.1) + w);
            if x < lo_x || x > hi_x || y < lo_y || y > hi_y {
                continue;
            }
            let k = stroke(x, y, br.a, br.b, w);
            if k > 0.0 {
                // Ветки из мерцающих искорок, как в оригинале.
                let tex = 0.55
                    + 0.6 * hash2(px.col as i32, px.row as i32 + (p.t * 3.0) as i32 * 7).powi(2);
                c = mix(c, BARK * tex * fade, k * fade);
                if k > 0.5 {
                    glyph = None;
                }
            }
        }
    }

    // Почки на кончиках.
    if p.buds > 0.0 {
        for b in &p.blooms {
            let d = ((x - b.c.0).powi(2) + (y - b.c.1).powi(2)).sqrt();
            c += BUD * (p.buds * (-d / 0.008).exp());
        }
    }

    // Цвет: облака из розовых лепестков на кончиках, с бликами и тенью.
    if p.bloom > 0.0 && fade > 0.0 {
        let mut best: f32 = 0.0;
        let mut tone = 0.0;
        for b in &p.blooms {
            let r = b.r * p.bloom;
            let (dx, dy) = (x - b.c.0, y - b.c.1);
            if dx.abs() > r * 1.4 || dy.abs() > r * 1.4 {
                continue;
            }
            // Рваный край облака.
            let n = noise(dx * 60.0 + b.seed as f32, dy * 60.0);
            let d = (dx * dx + dy * dy).sqrt() / r - 0.35 * (n - 0.5);
            let k = 1.0 - sstep(0.75, 1.0, d);
            if k > best {
                best = k;
                tone = clamp01(0.5 - dy / r * 0.5 + 0.3 * (n - 0.5));
            }
        }
        if best > 0.0 {
            // Каждая клетка: свой лепесток, ярче или темнее; белые блёстки.
            let cell = hash2(px.col as i32 * 3, px.row as i32 * 5 + (p.t * 2.0) as i32);
            let mut col = mix(PINK_LO, PINK, tone) * (0.7 + 0.45 * cell);
            col = mix(col, PINK_HI, sstep(0.8, 0.97, cell) * 0.9);
            col = mix(col, GOLD * (0.7 + 0.4 * tone), p.gold);
            c = mix(c, col * fade, best * fade);
        }
    }

    // Частицы: падающие в начале, лепестки при облете, искры при распаде.
    let mut dot: f32 = 0.0;
    let mut dot_col = PINK;
    if p.gather > 0.0 {
        for i in 0..40 {
            let k = clamp01(1.0 - p.gather + hash1(i) * 0.4);
            let sx = (hash1(i * 3) - 0.5) * 0.7 * (1.0 - k);
            let sy = lerp(0.02 + 0.2 * hash1(i * 3 + 1), GROUND - 0.05, k);
            let d = ((x - sx).powi(2) + (y - sy).powi(2)).sqrt();
            let v = p.gather * (-d / 0.004).exp();
            if v > dot {
                dot = v;
                dot_col = if i % 3 == 0 { PINK } else { BUD };
            }
        }
    }
    // Пока дерево растёт, вокруг сыплются искры.
    let drift = sstep(1.5, 2.5, p.t) * (1.0 - sstep(8.5, 9.5, p.t)) * f32::from(p.bloom < 0.01);
    if drift > 0.0 {
        for i in 0..36 {
            let period = 4.0 + 4.0 * hash1(i * 11);
            let k = fract(p.t / period + hash1(i * 11 + 1));
            let sx = (hash1(i * 11 + 2) - 0.5) * 0.9 + 0.04 * (p.t + i as f32).sin();
            let sy = 0.02 + k * 0.6;
            let d = ((x - sx).powi(2) + (y - sy).powi(2)).sqrt();
            let v = drift * (1.0 - k) * (-d / 0.004).exp();
            if v > dot {
                dot = v;
                dot_col = if i % 4 == 0 { PINK } else { BUD };
            }
        }
    }
    if p.fall > 0.0 && !p.blooms.is_empty() {
        for i in 0..140 {
            let b = p.blooms[(hash1(i * 5) * p.blooms.len() as f32) as usize % p.blooms.len()];
            let period = 3.0 + 3.0 * hash1(i * 5 + 1);
            let k = fract(p.t / period + hash1(i * 5 + 2));
            let sx = b.c.0 + 0.15 * k + 0.03 * (p.t * 2.0 + i as f32).sin();
            let sy = b.c.1 + k * (GROUND + 0.1 - b.c.1);
            let d = ((x - sx).powi(2) + ((y - sy) * 1.5).powi(2)).sqrt();
            let v = p.fall * (1.0 - k * 0.6) * (-d / 0.0045).exp();
            if v > dot {
                dot = v;
                dot_col = mix(PINK, GOLD, p.gold);
            }
        }
    }
    if p.dissolve > 0.0 && p.dissolve < 1.0 {
        for (i, b) in p.blooms.iter().enumerate().take(60) {
            let sx = b.c.0 + (hash1(i as i32 * 9) - 0.5) * 0.4 * p.dissolve;
            let sy = b.c.1 - 0.35 * p.dissolve * hash1(i as i32 * 9 + 1);
            let d = ((x - sx).powi(2) + (y - sy).powi(2)).sqrt();
            let v = (1.0 - p.dissolve) * (-d / 0.006).exp();
            if v > dot {
                dot = v;
                dot_col = mix(PINK, GOLD, 0.6);
            }
        }
    }
    c += dot_col * (dot * 1.3);

    // Семечко.
    if p.seed > 0.0 {
        let d = (x.powi(2) + (y - GROUND + 0.02).powi(2)).sqrt();
        c += SEED * (p.seed * (1.6 * (-d / 0.008).exp() + 0.4 * (-d / 0.05).exp()));
    }

    let mut s = Shade::color(c);
    if dot > 0.4 {
        glyph = Some('*');
    }
    s.glyph = glyph;
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Sakura;
        let mut f = Frame::new(60, 24, false);
        for i in 0..44 {
            s.render(&mut f, &Ctx::at(i as f32 * 0.5, 70.0));
            assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
        }
    }
}
