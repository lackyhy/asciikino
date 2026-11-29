//! Вывод в терминал: альтернативный экран, сырой режим и быстрое кодирование кадра
//! в ANSI-последовательности с 24-битным цветом.
//!
//! Два режима вывода:
//! * обычный: одна клетка кадра = один символ, яркость передаётся плотностью символа;
//! * HD: в каждой текстовой строке два «пикселя» через символ `▀`
//!   (цвет символа = верхний пиксель, цвет фона = нижний), деталей вдвое больше.

use super::font;
use super::frame::Frame;
use super::glyphs::Glyphs;
use super::math::{Rgb, clamp01, hash2};
use crossterm::{cursor, execute, terminal};
use std::io::{self, Write};

/// Включает «полноэкранный» режим и гарантированно выключает его при выходе,
/// даже если программа упала с паникой.
pub struct TerminalGuard;

impl TerminalGuard {
    pub fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        execute!(
            io::stdout(),
            terminal::EnterAlternateScreen,
            cursor::Hide,
            terminal::Clear(terminal::ClearType::All)
        )?;
        Ok(Self)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = execute!(
            io::stdout(),
            crossterm::style::ResetColor,
            cursor::Show,
            terminal::LeaveAlternateScreen
        );
        let _ = terminal::disable_raw_mode();
    }
}

type Rgb8 = [u8; 3];
const BLACK: Rgb8 = [0; 3];

#[inline]
fn rgb8(c: Rgb) -> Rgb8 {
    let q = |v: f32| (clamp01(v) * 255.0 + 0.5) as u8;
    [q(c.r), q(c.g), q(c.b)]
}

/// Цвет пикселя в HD-режиме. Пиксель закрашен целиком (в отличие от редкого символа),
/// поэтому яркие места мягко «сжимаем», чтобы свечение не выжигалось в белое пятно.
#[inline]
fn hd_rgb(c: Rgb) -> Rgb8 {
    const KNEE: f32 = 0.62;
    let soft = |v: f32| {
        let v = v.max(0.0) * 0.92;
        if v <= KNEE {
            v
        } else {
            KNEE + (1.0 - KNEE) * (1.0 - (-(v - KNEE) / (1.0 - KNEE)).exp())
        }
    };
    rgb8(Rgb::new(soft(c.r), soft(c.g), soft(c.b)))
}

/// Перевод цвета клетки в «плотность» символа и в цвет, которым он печатается.
#[inline]
fn tone(color: Rgb) -> (f32, Rgb8) {
    let c = color.clamp01();
    let level = clamp01(c.luma().powf(0.65) * 1.2);
    // Редкий символ сам по себе выглядит темнее, поэтому цвет немного подтягиваем,
    // но не до конца: контраст между тенями и светом должен остаться.
    let m = c.max_channel().max(1e-4);
    (level, rgb8(c * (1.0 / m.powf(0.25)).min(2.5)))
}

/// Камера с лупой: что видно в точке `(u, v)` экрана (в клетках сетки символов),
/// если смотреть на сетку `cols × rows` с увеличением `zoom` в точку `center`.
/// Каждая клетка становится буквой размером `zoom × zoom` клеток, нарисованной
/// по растру из [`font`]. Возвращает символ и цвет, если в точке есть «чернила».
#[inline]
fn lens(
    cells: &[(char, Rgb8)],
    (cols, rows): (usize, usize),
    (u, v): (f32, f32),
    zoom: f32,
    center: (f32, f32),
) -> Option<(char, Rgb8)> {
    let vx = center.0 * cols as f32 + (u - cols as f32 * 0.5) / zoom;
    let vy = center.1 * rows as f32 + (v - rows as f32 * 0.5) / zoom;
    let (sc, sr) = (vx.floor(), vy.floor());
    if sc < 0.0 || sr < 0.0 || sc >= cols as f32 || sr >= rows as f32 {
        return None;
    }
    let (ch, rgb) = cells[sr as usize * cols + sc as usize];
    let fx = ((vx - sc) * font::W as f32) as usize;
    let fy = ((vy - sr) * font::H as f32) as usize;
    font::ink(ch, fx, fy).then_some((ch, rgb))
}

/// Насколько цвет может отличаться от уже включённого, чтобы не переключать его заново.
const COLOR_TOLERANCE: u8 = 6;

#[inline]
fn close(a: Rgb8, b: Rgb8) -> bool {
    a.iter()
        .zip(b)
        .all(|(&x, y)| x.abs_diff(y) <= COLOR_TOLERANCE)
}

pub struct Encoder {
    buf: Vec<u8>,
    /// Сетка символов: для обычного режима и для «лупы» в обоих режимах.
    cells: Vec<(char, Rgb8)>,
}

impl Encoder {
    pub fn new() -> Self {
        Self {
            buf: Vec::with_capacity(1 << 20),
            cells: Vec::new(),
        }
    }

    /// Собрать кадр целиком в один буфер и отправить одной записью.
    /// Цветовая escape-последовательность пишется только когда цвет заметно меняется.
    ///
    /// `zoom > 1` включает «лупу»: камера влетает в точку `center` (доли кадра),
    /// и каждый символ рисуется крупной буквой.
    pub fn draw(
        &mut self,
        out: &mut impl Write,
        frame: &Frame,
        glyphs: &Glyphs,
        tick: usize,
        (zoom, center): (f32, (f32, f32)),
        status: Option<&str>,
    ) -> io::Result<()> {
        let zoomed = zoom > 1.5;
        let (cols, text_rows) = (frame.cols, frame.text_rows());
        if !frame.hd || zoomed {
            self.build_cells(frame, glyphs, tick);
        }

        self.buf.clear();
        // Synchronized output: терминал покажет кадр только целиком, без мерцания.
        self.buf.extend_from_slice(b"\x1b[?2026h\x1b[H");
        let mut pen = Pen::default();
        for row in 0..text_rows {
            if row > 0 {
                self.buf.extend_from_slice(b"\r\n");
            }
            for col in 0..cols {
                let u = col as f32 + 0.5;
                if frame.hd {
                    // Две половинки строки: верхний и нижний пиксель.
                    let [top, bottom] = [0usize, 1].map(|half| {
                        if zoomed {
                            let v = row as f32 + 0.25 + 0.5 * half as f32;
                            lens(&self.cells, (cols, text_rows), (u, v), zoom, center)
                                .map_or(BLACK, |(_, rgb)| rgb)
                        } else {
                            hd_rgb(frame.cells[(row * 2 + half) * cols + col].color)
                        }
                    });
                    pen.half_block(&mut self.buf, top, bottom);
                } else {
                    let (ch, rgb) = if zoomed {
                        let v = row as f32 + 0.5;
                        lens(&self.cells, (cols, text_rows), (u, v), zoom, center)
                            .unwrap_or((' ', BLACK))
                    } else {
                        self.cells[row * cols + col]
                    };
                    pen.glyph(&mut self.buf, ch, rgb);
                }
            }
        }
        let b = &mut self.buf;
        if let Some(text) = status {
            b.extend_from_slice(b"\x1b[0m\r\n\x1b[38;2;120;116;150m\x1b[K");
            b.extend_from_slice(text.as_bytes());
        }
        b.extend_from_slice(b"\x1b[0m\x1b[?2026l");
        out.write_all(b)?;
        out.flush()
    }

    /// Сетка символов: каждой клетке (в HD: каждой паре пикселей) символ и цвет.
    fn build_cells(&mut self, frame: &Frame, glyphs: &Glyphs, tick: usize) {
        let (cols, text_rows) = (frame.cols, frame.text_rows());
        self.cells.clear();
        self.cells.extend((0..cols * text_rows).map(|idx| {
            let (col, row) = (idx % cols, idx / cols);
            let (color, fixed) = if frame.hd {
                let top = frame.cells[(row * 2) * cols + col];
                let bottom = frame.cells[(row * 2 + 1) * cols + col];
                ((top.color + bottom.color) * 0.5, top.glyph.or(bottom.glyph))
            } else {
                let s = frame.cells[idx];
                (s.color, s.glyph)
            };
            let (level, rgb) = tone(color);
            let ch = fixed.unwrap_or_else(|| {
                let dither = hash2(col as i32, row as i32) - 0.5;
                glyphs.pick(level, dither, idx, tick)
            });
            (ch, rgb)
        }));
    }
}

/// Помнит текущие цвета символа и фона, чтобы не повторять escape-последовательности.
#[derive(Default)]
struct Pen {
    fg: Option<Rgb8>,
    bg: Option<Rgb8>,
}

impl Pen {
    fn glyph(&mut self, b: &mut Vec<u8>, ch: char, rgb: Rgb8) {
        if ch != ' ' && !self.fg.is_some_and(|l| close(l, rgb)) {
            push_color(b, b"38", rgb);
            self.fg = Some(rgb);
        }
        let mut utf8 = [0u8; 4];
        b.extend_from_slice(ch.encode_utf8(&mut utf8).as_bytes());
    }

    fn half_block(&mut self, b: &mut Vec<u8>, top: Rgb8, bottom: Rgb8) {
        if !self.fg.is_some_and(|l| close(l, top)) {
            push_color(b, b"38", top);
            self.fg = Some(top);
        }
        if !self.bg.is_some_and(|l| close(l, bottom)) {
            push_color(b, b"48", bottom);
            self.bg = Some(bottom);
        }
        b.extend_from_slice("▀".as_bytes());
    }
}

/// `layer`: `38` для цвета символа, `48` для цвета фона.
fn push_color(b: &mut Vec<u8>, layer: &[u8], [r, g, bl]: Rgb8) {
    b.extend_from_slice(b"\x1b[");
    b.extend_from_slice(layer);
    b.extend_from_slice(b";2;");
    push_u8(b, r);
    b.push(b';');
    push_u8(b, g);
    b.push(b';');
    push_u8(b, bl);
    b.push(b'm');
}

fn push_u8(b: &mut Vec<u8>, v: u8) {
    if v >= 100 {
        b.push(b'0' + v / 100);
    }
    if v >= 10 {
        b.push(b'0' + (v / 10) % 10);
    }
    b.push(b'0' + v % 10);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn u8_formatting() {
        for v in [0u8, 7, 10, 99, 100, 255] {
            let mut b = Vec::new();
            push_u8(&mut b, v);
            assert_eq!(String::from_utf8(b).unwrap(), v.to_string());
        }
    }

    #[test]
    fn hd_frame_has_two_pixels_per_row() {
        let mut f = Frame::new(0, 0, false);
        f.fit(10, 4, true);
        assert_eq!((f.cols, f.rows, f.text_rows()), (10, 8, 4));
        // Пиксели в HD квадратные: 10 столбцов × 8 пикселей → 10 / 8.
        assert!((f.aspect() - 10.0 / 8.0).abs() < 1e-6);
    }

    #[test]
    fn hd_output_uses_half_blocks() {
        let mut f = Frame::new(3, 2, true);
        f.cells[0].color = Rgb::new(1.0, 0.0, 0.0);
        let glyphs = Glyphs::new(crate::engine::glyphs::GlyphMode::Ramp, "");
        let mut enc = Encoder::new();
        let mut out = Vec::new();
        enc.draw(&mut out, &f, &glyphs, 0, (1.0, (0.5, 0.5)), None)
            .unwrap();
        let s = String::from_utf8(out).unwrap();
        assert_eq!(s.matches('▀').count(), 3);
        // Первый пиксель красный (яркость мягко сжата, поэтому не ровно 255).
        let red = hd_rgb(Rgb::new(1.0, 0.0, 0.0));
        assert!(red[0] > 200 && red[1] == 0 && red[2] == 0);
        assert!(s.contains(&format!("\x1b[38;2;{};0;0m", red[0])));
        // Нижний пиксель первой клетки чёрный: фон.
        assert!(s.contains("\x1b[48;2;0;0;0m"));
    }

    #[test]
    fn hd_soft_clip_keeps_darks_and_tames_highlights() {
        let dark = hd_rgb(Rgb::new(0.2, 0.2, 0.2));
        assert!(dark[0].abs_diff(47) <= 1); // 0.2 · 0.92 ≈ 0.184 → 47
        let hot = hd_rgb(Rgb::new(2.5, 2.5, 2.5));
        assert!(hot[0] < 255 && hot[0] > 240);
    }
}
