//! «Костёр»: ночной костёр в лесу, языки пламени, искры летят вверх.
//! Своя сцена asciikino. Всё движение по непрерывным часам, с `-r` бесконечно.
//!
//! Пламя: несколько языков, каждый: силуэт-капля, искажённый бегущим вверх шумом;
//! цвет по «температуре» от тёмно-красного к белому. Брёвна тлеют, вокруг круг
//! камней, свет от огня пляшет на ёлках и на земле.
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{heat, intro_caption, intro_zoom, starfield, stroke};
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;

const DURATION: f32 = 30.0;
/// Основание пламени и уровень земли.
const BASE: f32 = 0.8;
const GROUND: f32 = 0.78;

const SKY_TOP: Rgb = Rgb::hex(4, 5, 14);
const SKY_LOW: Rgb = Rgb::hex(16, 12, 28);
const TREE: Rgb = Rgb::hex(8, 7, 10);
const FIRELIGHT: Rgb = Rgb::hex(255, 120, 40);
const WOOD: Rgb = Rgb::hex(46, 26, 18);
const STONE: Rgb = Rgb::hex(70, 62, 60);

/// Языки пламени: (смещение по x, полуширина, высота, фаза).
const TONGUES: [(f32, f32, f32, f32); 6] = [
    (0.0, 0.11, 0.46, 0.0),
    (-0.07, 0.07, 0.3, 1.7),
    (0.075, 0.075, 0.34, 3.1),
    (-0.025, 0.05, 0.56, 4.6),
    (0.04, 0.045, 0.42, 2.2),
    (-0.11, 0.04, 0.2, 5.3),
];

struct Params {
    t: f32,
    flicker: f32,
    pulse: f32,
}

pub struct Fire;

impl Scene for Fire {
    fn title(&self) -> &'static str {
        "Костёр"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        70.0
    }

    fn source(&self) -> &'static str {
        include_str!("fire.rs")
    }

    fn black_floor(&self) -> f32 {
        0.03
    }

    fn jitter(&self) -> f32 {
        0.15
    }

    fn zoom(&self, ctx: &Ctx) -> f32 {
        intro_zoom(ctx.t, DURATION)
    }

    fn zoom_center(&self, _ctx: &Ctx) -> (f32, f32) {
        (0.5, 0.65)
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        intro_caption(
            ctx.t,
            DURATION,
            ctx.endless,
            "костёр",
            "бесконечно · костёр",
        )
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let c = ctx.clock;
        let p = Params {
            t: c,
            flicker: 0.82 + 0.18 * noise(c * 5.0, 1.3) + 0.06 * (c * 17.0).sin(),
            pulse: ctx.pulse(),
        };
        frame.shade(|px| shade(px, &p));
    }
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);
    let g = clamp01(y / GROUND);
    let mut c = mix(SKY_TOP, SKY_LOW, g) + starfield(px, p.t, 0.015) * ((1.0 - g) * 0.8);

    // Символы для брёвен и камней в буквенном режиме.
    let mut line: Option<(char, Rgb)> = None;

    // Свет от огня: пляшет вместе с пламенем.
    let (fx, fy) = (0.0, BASE - 0.1);
    let d = ((x - fx).powi(2) + ((y - fy) * 1.4).powi(2)).sqrt();
    let glow = p.flicker * (0.55 * (-d / 0.16).exp() + 0.3 * (-d / 0.4).exp());
    c += FIRELIGHT * (glow * 0.3);

    // Ёлки: ряд треугольников за костром, освещены снизу.
    let u = x / 0.075;
    let f = fract(u) - 0.5;
    let id = u.floor() as i32;
    let h = 0.18 + 0.22 * hash1(id * 7 + 3);
    let top = GROUND - h;
    if y > top + f.abs() * h * 2.4 && y < GROUND + 0.01 {
        let lit = glow * (0.4 + 0.6 * sstep(top, GROUND, y));
        c = TREE + FIRELIGHT * (lit * 0.35);
    }

    // Земля: лужа тёплого света вокруг костра.
    if y > GROUND {
        let grain = 0.8 + 0.4 * noise(x * 25.0, y * 40.0);
        c = Rgb::hex(18, 13, 14) * grain + FIRELIGHT * (glow * 0.55);
        // Камни по кругу (вид чуть сверху: эллипс).
        let (ex, ey) = (x / 0.2, (y - (BASE + 0.035)) / 0.035);
        let ring = (ex * ex + ey * ey).sqrt();
        if (0.85..1.15).contains(&ring) && fract((ey.atan2(ex) + 3.2) * 1.6) < 0.8 {
            c = STONE * (0.5 + 0.6 * glow) + FIRELIGHT * (0.2 * glow);
            line = Some(('o', c * 1.3));
        }
    }

    // Брёвна крест-накрест, с тлеющими трещинами.
    for (a, b) in [
        ((-0.13, BASE + 0.03), (0.1, BASE - 0.05)),
        ((0.13, BASE + 0.03), (-0.1, BASE - 0.06)),
    ] {
        let k = stroke(x, y, a, b, 0.02);
        if k > 0.0 {
            let along = (x - a.0) / (b.0 - a.0);
            let cracks = sstep(0.55, 0.8, noise(along * 30.0, p.t * 0.6 + a.0 * 9.0));
            let col = WOOD * (0.6 + 0.6 * glow) + heat(0.45 + 0.2 * p.pulse) * (cracks * 0.9);
            c = mix(c, col, k);
            if k > 0.5 {
                let glyph = if cracks > 0.5 {
                    '#'
                } else if (b.1 - a.1) * (b.0 - a.0) < 0.0 {
                    '/'
                } else {
                    '\\'
                };
                line = Some((glyph, WOOD * 2.2 + heat(0.5) * cracks));
            }
        }
    }

    // Пламя.
    let (flame, temp) = flame(x, y, p);
    if flame > 0.0 {
        // Почти весь огонь оранжево-жёлтый, белеет только самое ядро внизу.
        c = mix(
            c,
            heat(0.18 + 0.62 * temp + 0.2 * temp.powi(4)) * (0.65 + 0.5 * flame),
            clamp01(flame * 1.6),
        );
    }

    // Искры: летят вверх, раскачиваются, гаснут.
    let mut spark: f32 = 0.0;
    for i in 0..36 {
        let period = 2.2 + 2.5 * hash1(i * 3);
        let k = fract(p.t / period + hash1(i * 3 + 1));
        let sx = (hash1(i * 3 + 2) - 0.5) * 0.12 + 0.06 * k * (p.t * 2.5 + i as f32).sin();
        let sy = BASE - 0.15 - k * 0.65;
        let dd = ((x - sx).powi(2) + (y - sy).powi(2)).sqrt();
        let life = (1.0 - k).powf(1.5) * (0.6 + 0.4 * (p.t * 20.0 + i as f32).sin().abs());
        spark = spark.max(life * (-dd / 0.006).exp());
    }
    c += heat(0.85) * (spark * 1.6);

    let mut s = Shade::color(c);
    if let Some((g, ink)) = line.filter(|_| flame < 0.12) {
        s.glyph = Some(g);
        s.ink = Some(ink);
    }
    if spark > 0.35 {
        s.glyph = Some(if spark > 0.7 { '*' } else { '.' });
    } else if flame > 0.12 {
        // В буквах огонь рисуется «огненными» символами: у основания плотные
        // и светлые, к верху и краям редкие и красные. Символ в клетке
        // меняется много раз в секунду, поэтому огонь мерцает.
        let flick = hash2(
            px.col as i32 * 7 + 1,
            px.row as i32 * 13 + (p.t * 14.0) as i32,
        );
        let heat_k = clamp01(temp * 1.15 + (flick - 0.5) * 0.25);
        let set: &[char] = match heat_k {
            k if k > 0.7 => &['@', '#', '&', '8'],
            k if k > 0.5 => &['%', '#', '$', 'W'],
            k if k > 0.32 => &['*', 'x', '%', 'v'],
            k if k > 0.18 => &['^', '(', ')', '/'],
            _ => &['\'', '^', ',', '`'],
        };
        s.glyph = Some(set[(flick * set.len() as f32) as usize % set.len()]);
        // Цвет символа: от тёмно-красного на краях до жёлто-белого в ядре.
        s.ink = Some(heat(0.25 + 0.75 * heat_k) * (0.8 + 0.4 * flame.min(1.0)));
    }
    s
}

/// Сила пламени и его «температура» в точке.
fn flame(x: f32, y: f32, p: &Params) -> (f32, f32) {
    let (mut best, mut temp): (f32, f32) = (0.0, 0.0);
    for (i, &(ox, w, h, ph)) in TONGUES.iter().enumerate() {
        let hh = h * (0.8 + 0.35 * noise(p.t * 2.2 + ph, i as f32 * 3.1)) * p.flicker;
        let v = (BASE - 0.03 - y) / hh;
        if !(0.0..1.3).contains(&v) {
            continue;
        }
        // Язык извивается: чем выше, тем сильнее.
        let sway = 0.035 * v * v * (p.t * 2.3 + v * 4.0 + ph).sin();
        let u = (x - ox - sway) / w;
        // Шум бежит вверх и рвёт края.
        let n = fbm(x * 9.0 + ph, y * 7.0 + p.t * 2.8, 3);
        let profile = (1.0 - v).max(0.0).powf(0.75) * (v * 5.0).min(1.0).powf(0.4);
        let k = profile * (1.0 + (n - 0.5) * 1.1) - u.abs();
        let f = sstep(0.0, 0.3, k);
        if f > best {
            best = f;
            // Горячее всего у основания по центру, к краям и кверху остывает.
            let core = (1.0 - u.abs()).max(0.0).powi(3) * (1.0 - v).max(0.0);
            temp = clamp01(f * (0.62 - 0.5 * v) + 0.45 * core);
        }
    }
    (best, temp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Fire;
        let mut f = Frame::new(60, 24, false);
        for i in 0..40 {
            s.render(&mut f, &Ctx::at(i as f32 * 0.75, 70.0));
            assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
        }
    }
}
