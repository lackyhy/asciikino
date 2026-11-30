//! «Окно в дождь»: ночной двор через мокрое стекло.
//! Своя сцена asciikino. Всё движение по непрерывным часам, с `-r` бесконечно.
//!
//! За стеклом размытые огни: фонари, окна, проезжающие машины (боке).
//! На стекле неподвижные капли, в которых перевёрнуто отражается улица,
//! и капли, которые сползают вниз, оставляя мокрый след. Иногда молния.
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{intro_caption, intro_zoom};
use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;

const DURATION: f32 = 30.0;

const NIGHT_TOP: Rgb = Rgb::hex(8, 12, 28);
const NIGHT_LOW: Rgb = Rgb::hex(22, 26, 44);
const FRAME: Rgb = Rgb::hex(18, 16, 20);
const LIGHTS: [Rgb; 5] = [
    Rgb::hex(255, 180, 90),
    Rgb::hex(255, 210, 140),
    Rgb::hex(255, 90, 70),
    Rgb::hex(120, 200, 255),
    Rgb::hex(255, 150, 200),
];

struct Params {
    t: f32,
    half: f32,
    flash: f32,
}

pub struct Rain;

impl Scene for Rain {
    fn title(&self) -> &'static str {
        "Окно в дождь"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        66.0
    }

    fn source(&self) -> &'static str {
        include_str!("rain.rs")
    }

    fn black_floor(&self) -> f32 {
        0.02
    }

    fn jitter(&self) -> f32 {
        0.15
    }

    fn zoom(&self, ctx: &Ctx) -> f32 {
        intro_zoom(ctx.t, DURATION)
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        intro_caption(ctx.t, DURATION, ctx.endless, "дождь", "бесконечно · дождь")
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let c = ctx.clock;
        // Молния: раз в 23 секунды двойная вспышка.
        let k = c.rem_euclid(23.0);
        let flash = (-((k - 15.0).max(0.0)) / 0.08).exp() * f32::from(k >= 15.0)
            + 0.7 * (-((k - 15.35).max(0.0)) / 0.12).exp() * f32::from(k >= 15.35);
        let p = Params {
            t: c,
            half: frame.aspect() * 0.5,
            flash: flash.min(1.0),
        };
        frame.shade(|px| shade(px, &p));
    }
}

/// Улица за стеклом, сильно размытая: градиент неба, силуэт домов, пятна огней.
fn street(x: f32, y: f32, p: &Params) -> Rgb {
    let mut c = mix(NIGHT_TOP, NIGHT_LOW, sstep(0.0, 0.8, y));
    c += Rgb::hex(150, 160, 200) * (p.flash * 0.6 * (1.0 - sstep(0.2, 0.6, y)));
    // Размытые дома: тёмная масса снизу.
    let roof = 0.35 + 0.06 * (x * 3.0).sin() + 0.04 * (x * 7.3 + 1.0).sin();
    c = mix(
        c,
        Rgb::hex(12, 12, 20),
        sstep(roof - 0.04, roof + 0.04, y) * 0.8,
    );
    // Неподвижные огни: окна и фонари, мягкие диски с чуть более ярким краем.
    for i in 0..34 {
        let lx = (hash1(i * 5) - 0.5) * 2.2 * p.half;
        let ly = 0.3 + 0.45 * hash1(i * 5 + 1);
        let r = 0.025 + 0.045 * hash1(i * 5 + 2);
        let d = ((x - lx).powi(2) + (y - ly).powi(2)).sqrt() / r;
        if d < 1.3 {
            let disk = 1.0 - sstep(0.85, 1.0, d);
            let rim = (-((d - 0.92).abs()) / 0.06).exp() * 0.4;
            let col = LIGHTS[(hash1(i * 5 + 3) * 4.0) as usize % 4];
            c += col * ((disk * 0.35 + rim) * (0.4 + 0.6 * hash1(i * 5 + 4)));
        }
    }
    // Машины: пары фар и задних огней едут по дороге внизу.
    for i in 0..4 {
        let speed = 0.12 + 0.08 * hash1(i * 13);
        let dir = if i % 2 == 0 { 1.0 } else { -1.0 };
        let span = 2.0 * p.half + 1.0;
        let pos = fract(p.t * speed / span + hash1(i * 13 + 1)) * span - span * 0.5;
        let cx = pos * dir;
        let cy = 0.78 + 0.03 * (i as f32 % 2.0);
        let col = if dir > 0.0 {
            Rgb::hex(255, 240, 210)
        } else {
            Rgb::hex(255, 60, 50)
        };
        for ox in [-0.05, 0.05] {
            let d = ((x - cx - ox).powi(2) + (y - cy).powi(2)).sqrt();
            c += col * (0.55 * (1.0 - sstep(0.025, 0.035, d)) + 0.2 * (-d / 0.08).exp());
        }
    }
    c
}

fn shade(px: &Px, p: &Params) -> Shade {
    let (x, y) = (px.x, px.y);

    // Рама окна: края экрана и вертикальная перекладина.
    let mullion = p.half * 0.3;
    let edge = (p.half - x.abs()).min(y).min(1.0 - y);
    if edge < px.cell_h * 1.2 || (x - mullion).abs() < 0.018 {
        return Shade::color(FRAME + Rgb::hex(150, 160, 200) * (p.flash * 0.08));
    }
    // Подоконник снизу.
    if y > 0.93 {
        return Shade::color(Rgb::hex(40, 36, 40) * (0.8 + 0.3 * noise(x * 20.0, y * 10.0)));
    }

    let mut c = street(x, y, p);
    // Мокрое стекло чуть светлее и туманнее.
    c = c * 0.85 + Rgb::hex(30, 34, 50) * 0.25;

    let mut glyph = None;
    // Сползающие капли: полоски по столбцам, капля и мокрый след над ней.
    let lane_w = 0.045;
    let lane = (x / lane_w).floor() as i32;
    if hash1(lane * 7 + 1) < 0.55 {
        let lx = (lane as f32 + 0.3 + 0.4 * hash1(lane * 7 + 2)) * lane_w;
        let speed = 0.05 + 0.08 * hash1(lane * 7 + 3);
        // Капля то замирает, то срывается вниз.
        let stutter = p.t + 0.6 * (p.t * 1.7 + lane as f32).sin();
        let dy = fract(stutter * speed + hash1(lane * 7 + 4)) * 1.3 - 0.1;
        let wob = 0.004 * (y * 40.0 + lane as f32).sin();
        let dx = x - lx - wob;
        let drop_d = (dx * dx + ((y - dy) * 0.8).powi(2)).sqrt();
        if drop_d < 0.012 {
            let refl = street(lx - dx * 4.0, dy - (y - dy) * 4.0, p);
            c = refl * 1.5 + Rgb::WHITE * (0.25 * f32::from(y < dy - 0.004));
            glyph = Some('o');
        } else if y < dy && y > dy - 0.35 && dx.abs() < 0.0035 {
            let fade = 1.0 - (dy - y) / 0.35;
            c = c + Rgb::hex(140, 150, 190) * (0.25 * fade);
            glyph = Some('|');
        }
    }
    // Неподвижные капли: в каждой перевёрнутая улица.
    if glyph.is_none() {
        let cell = 0.026;
        let (u, v) = (x / cell, y / cell);
        let id = (u.floor() as i32).wrapping_mul(7919) ^ (v.floor() as i32).wrapping_mul(104_729);
        if hash1(id) < 0.35 {
            let r = cell * (0.12 + 0.25 * hash1(id + 1));
            let (cx, cy) = ((u.floor() + 0.5) * cell, (v.floor() + 0.5) * cell);
            let (dx, dy) = (x - cx, y - cy);
            let d = (dx * dx + dy * dy).sqrt();
            if d < r {
                let refl = street(cx - dx * 5.0, cy - dy * 5.0, p);
                c = refl * 1.4 + Rgb::WHITE * (0.2 * f32::from(dy < -r * 0.4));
                glyph = Some(if r > cell * 0.25 { 'o' } else { '.' });
            }
        }
    }
    let mut s = Shade::color(c);
    s.glyph = glyph;
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Rain;
        let mut f = Frame::new(60, 24, false);
        for i in 0..40 {
            s.render(&mut f, &Ctx::at(i as f32 * 0.75, 66.0));
            assert!(f.cells.iter().all(|c| c.color.r.is_finite()));
        }
    }
}
