//! Вывод в терминал: альтернативный экран, сырой режим и быстрое кодирование кадра
//! в ANSI-последовательности с 24-битным цветом.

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

/// Перевод цвета клетки в «плотность» символа и в цвет, которым он печатается.
#[inline]
fn tone(color: Rgb) -> (f32, [u8; 3]) {
    let c = color.clamp01();
    let level = clamp01(c.luma().powf(0.65) * 1.2);
    // Редкий символ сам по себе выглядит темнее, поэтому цвет немного подтягиваем,
    // но не до конца: контраст между тенями и светом должен остаться.
    let m = c.max_channel().max(1e-4);
    let out = c * (1.0 / m.powf(0.25)).min(2.5);
    let q = |v: f32| (clamp01(v) * 255.0 + 0.5) as u8;
    (level, [q(out.r), q(out.g), q(out.b)])
}

/// Что видно в клетке терминала `(col, row)`, если смотреть на кадр через лупу `zoom`.
/// `center`: точка, в которую летит камера, в долях ширины и высоты.
/// Клетка кадра становится буквой размером `zoom × zoom` клеток (по высоте символ
/// и так вдвое выше ширины, поэтому пропорции буквы сохраняются).
fn magnify(
    cells: &[(char, [u8; 3])],
    cols: usize,
    rows: usize,
    col: usize,
    row: usize,
    zoom: f32,
    center: (f32, f32),
) -> (char, [u8; 3]) {
    let (cx, cy) = (center.0 * cols as f32, center.1 * rows as f32);
    let vx = cx + (col as f32 + 0.5 - cols as f32 * 0.5) / zoom;
    let vy = cy + (row as f32 + 0.5 - rows as f32 * 0.5) / zoom;
    let (sc, sr) = (vx.floor(), vy.floor());
    if sc < 0.0 || sr < 0.0 || sc >= cols as f32 || sr >= rows as f32 {
        return (' ', [0; 3]);
    }
    let (ch, rgb) = cells[sr as usize * cols + sc as usize];
    let fx = ((vx - sc) * font::W as f32) as usize;
    let fy = ((vy - sr) * font::H as f32) as usize;
    if font::ink(ch, fx, fy) {
        (ch, rgb)
    } else {
        (' ', rgb)
    }
}

pub struct Encoder {
    buf: Vec<u8>,
    cells: Vec<(char, [u8; 3])>,
}

impl Encoder {
    pub fn new() -> Self {
        Self {
            buf: Vec::with_capacity(1 << 20),
            cells: Vec::new(),
        }
    }

    /// Собрать кадр целиком в один буфер и отправить одной записью.
    /// Цветовая escape-последовательность пишется только когда цвет меняется.
    ///
    /// `zoom > 1` включает «лупу»: камера влетает в центр кадра, и каждая клетка
    /// рисуется крупной буквой по растру из [`font`] размером `zoom × zoom` клеток.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        out: &mut impl Write,
        frame: &Frame,
        glyphs: &Glyphs,
        tick: usize,
        zoom: (f32, (f32, f32)),
        status: Option<&str>,
    ) -> io::Result<()> {
        // 1. Каждой клетке: символ и цвет.
        self.cells.clear();
        self.cells
            .extend(frame.cells.iter().enumerate().map(|(idx, shade)| {
                let (level, rgb) = tone(shade.color);
                let ch = shade.glyph.unwrap_or_else(|| {
                    let (col, row) = (idx % frame.cols, idx / frame.cols);
                    let dither = hash2(col as i32, row as i32) - 0.5;
                    glyphs.pick(level, dither, idx, tick)
                });
                (ch, rgb)
            }));

        // 2. Вывод.
        let b = &mut self.buf;
        b.clear();
        // Synchronized output: терминал покажет кадр только целиком, без мерцания.
        b.extend_from_slice(b"\x1b[?2026h\x1b[H");
        let mut last: Option<[u8; 3]> = None;
        let mut utf8 = [0u8; 4];
        let (cols, rows) = (frame.cols, frame.rows);
        let (zoom, center) = zoom;
        let zoomed = zoom > 1.5;
        for row in 0..rows {
            if row > 0 {
                b.extend_from_slice(b"\r\n");
            }
            for col in 0..cols {
                let (ch, rgb) = if zoomed {
                    magnify(&self.cells, cols, rows, col, row, zoom, center)
                } else {
                    self.cells[row * cols + col]
                };
                // Почти одинаковый цвет на мелком символе глазом не отличить,
                // а лишняя escape-последовательность стоит ~19 байт на клетку.
                if ch != ' ' && !last.is_some_and(|l| close(l, rgb)) {
                    push_color(b, rgb);
                    last = Some(rgb);
                }
                b.extend_from_slice(ch.encode_utf8(&mut utf8).as_bytes());
            }
        }
        if let Some(text) = status {
            b.extend_from_slice(b"\r\n\x1b[0m\x1b[38;2;120;116;150m\x1b[K");
            b.extend_from_slice(text.as_bytes());
        }
        b.extend_from_slice(b"\x1b[0m\x1b[?2026l");
        out.write_all(b)?;
        out.flush()
    }
}

/// Насколько цвет может отличаться от уже включённого, чтобы не переключать его заново.
const COLOR_TOLERANCE: u8 = 6;

#[inline]
fn close(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter()
        .zip(b)
        .all(|(&x, y)| x.abs_diff(y) <= COLOR_TOLERANCE)
}

fn push_color(b: &mut Vec<u8>, [r, g, bl]: [u8; 3]) {
    b.extend_from_slice(b"\x1b[38;2;");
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
}
