//! «Цифровой дождь»: падающие колонки символов из исходного кода asciikino.
//! Своя сцена asciikino. Всё по непрерывным часам, с `-r` бесконечно.
//!
//! В каждом столбце один-два потока: яркая белая голова и тающий зелёный хвост.
//! Символы берутся из исходника этого файла и иногда меняются. Раз в 20 секунд
//! из дождя проступает крупная надпись «Lcky».
//! Экранные координаты: `y` от 0 (верх) до 1 (низ), `x` от центра, единицы одинаковые по осям.

use super::common::{intro_caption, intro_zoom};
use super::{Ctx, Scene};
use crate::engine::font;
use crate::engine::frame::{Frame, Px, Shade};
use crate::engine::math::*;

const DURATION: f32 = 40.0;
const NAME: &str = "Lcky";

const GREEN: Rgb = Rgb::hex(40, 255, 110);
const DARK_GREEN: Rgb = Rgb::hex(0, 70, 30);
const HEAD: Rgb = Rgb::hex(220, 255, 230);
const GLOW: Rgb = Rgb::hex(140, 255, 200);

struct Params {
    t: f32,
    half: f32,
    /// Насколько проявлена надпись 0..1.
    reveal: f32,
}

pub struct Matrix {
    chars: Vec<char>,
}

impl Matrix {
    pub fn new() -> Self {
        Self {
            chars: include_str!("matrix.rs")
                .chars()
                .filter(char::is_ascii_graphic)
                .collect(),
        }
    }
}

impl Scene for Matrix {
    fn title(&self) -> &'static str {
        "Цифровой дождь"
    }

    fn duration(&self) -> f32 {
        DURATION
    }

    fn bpm(&self) -> f32 {
        90.0
    }

    fn source(&self) -> &'static str {
        include_str!("matrix.rs")
    }

    fn black_floor(&self) -> f32 {
        0.02
    }

    fn zoom(&self, ctx: &Ctx) -> f32 {
        intro_zoom(ctx.t, DURATION)
    }

    fn caption(&self, ctx: &Ctx) -> &'static str {
        intro_caption(
            ctx.t,
            DURATION,
            ctx.endless,
            "цифровой дождь",
            "бесконечно · цифровой дождь",
        )
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let c = ctx.clock;
        let k = c.rem_euclid(20.0);
        let p = Params {
            t: c,
            half: frame.aspect() * 0.5,
            reveal: sstep(9.0, 11.0, k) * (1.0 - sstep(15.0, 17.0, k)),
        };
        let chars = &self.chars;
        frame.shade(|px| shade(px, &p, chars));
    }
}

/// Попадает ли точка в крупную надпись по центру экрана.
fn in_name(x: f32, y: f32, half: f32) -> bool {
    let n = NAME.len() as f32;
    let cw = (half * 1.5 / n).min(0.22);
    let ch = cw * 1.8;
    let (u, v) = ((x + cw * n * 0.5) / cw, (y - 0.5 + ch * 0.5) / ch);
    if u < 0.0 || u >= n || !(0.0..1.0).contains(&v) {
        return false;
    }
    let chr = NAME.as_bytes()[u as usize] as char;
    font::ink(
        chr,
        (fract(u) * font::W as f32) as usize,
        (v * font::H as f32) as usize,
    )
}

fn shade(px: &Px, p: &Params, chars: &[char]) -> Shade {
    let (x, y) = (px.x, px.y);
    let col = px.col as i32;
    let mut best: f32 = 0.0;
    let mut head = false;
    for s in 0..2 {
        let id = col * 2 + s;
        if s == 1 && hash1(id * 5) > 0.5 {
            continue;
        }
        let speed = 0.18 + 0.4 * hash1(id * 5 + 1);
        let len = 0.25 + 0.5 * hash1(id * 5 + 2);
        let pos = fract(p.t * speed / (1.0 + len) + hash1(id * 5 + 3)) * (1.0 + len);
        let dist = pos - y;
        if (0.0..len).contains(&dist) {
            let k = 1.0 - dist / len;
            if k > best {
                best = k;
                head = dist < px.cell_h * 1.2;
            }
        }
    }
    let name = p.reveal > 0.0 && in_name(x, y, p.half);
    if best <= 0.0 && !name {
        return Shade::color(Rgb::BLACK);
    }
    // Символ клетки: из исходника, иногда меняется.
    let swap = (p.t * (2.0 + 6.0 * hash2(col, px.row as i32))) as usize;
    let i = (px.col * 31 + px.row * 17 + swap * 7) % chars.len();
    let mut s = Shade::color(Rgb::BLACK);
    s.glyph = Some(chars[i]);
    let mut c = if head {
        HEAD
    } else {
        mix(DARK_GREEN, GREEN, best.powf(1.4))
    };
    if name {
        c = mix(c, GLOW, p.reveal);
        // Буквы надписи плотными символами, чтобы читались и в маленьком окне.
        if p.reveal > 0.5 {
            s.glyph = Some(['@', '#', '%', '&'][(px.col + px.row + swap) % 4]);
        }
    }
    s.color = c * if best > 0.0 || name { 1.0 } else { 0.0 };
    s.ink = Some(s.color);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_timeline_is_finite() {
        let mut s = Matrix::new();
        let mut f = Frame::new(60, 24, false);
        for i in 0..40 {
            s.render(&mut f, &Ctx::at(i as f32 * 0.5, 90.0));
            assert!(f.cells.iter().all(|c| c.color.g.is_finite()));
        }
    }
}
