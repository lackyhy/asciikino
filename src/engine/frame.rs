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
    /// Высота одной текстовой строки терминала. В обычном режиме равна `cell_h`,
    /// в HD-режиме вдвое больше (в строке два пикселя).
    pub row_h: f32,
}

/// Результат шейдера для одной клетки.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shade {
    pub color: Rgb,
    /// Если задано, вместо символа по яркости рисуется этот (провода, дождь…).
    pub glyph: Option<char>,
    /// Надпись: символ, который виден в любом режиме, даже в HD (вывески, подписи).
    pub label: Option<char>,
    /// Цвет символа `glyph` в буквенном режиме, если он должен отличаться от `color`.
    /// Нужен тёмным силуэтам: в HD они темнее фона, а в буквах на чёрном фоне
    /// их надо нарисовать видимой линией.
    pub ink: Option<Rgb>,
}

impl Shade {
    pub fn color(color: Rgb) -> Self {
        Self {
            color,
            glyph: None,
            label: None,
            ink: None,
        }
    }
}

impl From<Rgb> for Shade {
    fn from(color: Rgb) -> Self {
        Shade::color(color)
    }
}

/// Сколько символ выше, чем шире. Для большинства моноширинных шрифтов около 2.
pub const CELL_RATIO: f32 = 2.0;

/// Кадр. В обычном режиме одна клетка кадра = один символ терминала.
/// В HD-режиме клеток по вертикали вдвое больше: каждая текстовая строка
/// показывает два квадратных «пикселя» через символ `▀`.
pub struct Frame {
    pub cols: usize,
    pub rows: usize,
    pub hd: bool,
    pub cells: Vec<Shade>,
}

impl Frame {
    pub fn new(cols: usize, rows: usize, hd: bool) -> Self {
        Self {
            cols,
            rows,
            hd,
            cells: vec![Shade::default(); cols * rows],
        }
    }

    /// Подогнать кадр под терминал `cols × text_rows` символов.
    pub fn fit(&mut self, cols: usize, text_rows: usize, hd: bool) {
        let rows = if hd { text_rows * 2 } else { text_rows };
        if cols != self.cols || rows != self.rows || hd != self.hd {
            *self = Frame::new(cols, rows, hd);
        }
    }

    /// Сколько текстовых строк терминала занимает кадр.
    pub fn text_rows(&self) -> usize {
        if self.hd { self.rows / 2 } else { self.rows }
    }

    /// Во сколько раз клетка кадра выше, чем шире.
    fn cell_ratio(&self) -> f32 {
        if self.hd {
            CELL_RATIO / 2.0
        } else {
            CELL_RATIO
        }
    }

    pub fn aspect(&self) -> f32 {
        self.cols as f32 / (self.rows as f32 * self.cell_ratio())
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
        let row_h = if self.hd { cell_h * 2.0 } else { cell_h };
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
                        row_h,
                    };
                    *cell = shader(&px);
                }
            });
    }
}
