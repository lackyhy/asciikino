//! Кадр: сетка клеток, которую сцена «закрашивает» шейдером.

use super::math::Rgb;
use rayon::prelude::*;

/// Что шейдер сцены знает о клетке.
#[derive(Clone, Copy, Debug)]
pub struct Px {
    /// Колонка и строка в терминале.
    pub col: usize,
    pub row: usize,
    /// Экранные координаты с поправкой на пропорции символа:
    /// `y` от 0 (верх) до 1 (низ), `x` от `-aspect/2` до `aspect/2`, 0 по центру.
    /// Одна единица по `x` визуально равна одной единице по `y`.
    pub x: f32,
    pub y: f32,
    /// Размер одной клетки в этих единицах (удобно для толщины линий).
    pub cell_w: f32,
    pub cell_h: f32,
}

/// Результат шейдера для одной клетки.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shade {
    pub color: Rgb,
    /// Если задано, вместо символа по яркости рисуется этот (провода, дождь…).
    pub glyph: Option<char>,
}

impl Shade {
    pub fn color(color: Rgb) -> Self {
        Self { color, glyph: None }
    }
}

impl From<Rgb> for Shade {
    fn from(color: Rgb) -> Self {
        Shade::color(color)
    }
}

/// Сколько символ выше, чем шире. Для большинства моноширинных шрифтов около 2.
pub const CELL_RATIO: f32 = 2.0;

pub struct Frame {
    pub cols: usize,
    pub rows: usize,
    pub cells: Vec<Shade>,
}

impl Frame {
    pub fn new(cols: usize, rows: usize) -> Self {
        Self {
            cols,
            rows,
            cells: vec![Shade::default(); cols * rows],
        }
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        if cols != self.cols || rows != self.rows {
            *self = Frame::new(cols, rows);
        }
    }

    pub fn aspect(&self) -> f32 {
        self.cols as f32 / (self.rows as f32 * CELL_RATIO)
    }

    /// Закрасить весь кадр шейдером, строки считаются параллельно на всех ядрах.
    pub fn shade<F>(&mut self, shader: F)
    where
        F: Fn(&Px) -> Shade + Sync,
    {
        let (cols, rows) = (self.cols, self.rows);
        if cols == 0 || rows == 0 {
            return;
        }
        let aspect = self.aspect();
        let cell_w = aspect / cols as f32;
        let cell_h = 1.0 / rows as f32;
        self.cells
            .par_chunks_mut(cols)
            .enumerate()
            .for_each(|(row, line)| {
                let y = (row as f32 + 0.5) * cell_h;
                for (col, cell) in line.iter_mut().enumerate() {
                    let x = (col as f32 + 0.5) * cell_w - aspect * 0.5;
                    let px = Px {
                        col,
                        row,
                        x,
                        y,
                        cell_w,
                        cell_h,
                    };
                    *cell = shader(&px);
                }
            });
    }
}
