//! Превращение яркости в символ.
//!
//! Два режима:
//! * [`GlyphMode::Ramp`]: классическая «лестница» из 94 печатных ASCII-символов,
//!   отсортированных по тому, сколько «чернил» они занимают в клетке;
//! * [`GlyphMode::Source`]: картинка рисуется символами исходного кода самой сцены,
//!   яркость передаётся только цветом.

/// Все 94 печатных символа ASCII (кроме пробела), от самого «пустого» к самому «плотному».
pub const RAMP: &str = "`.-'\":_,~^=;><+!rc*/\\z?sLTv)J7(|Fi{C}fI31tlu[neoZ5Yxjya]2ESwqkP6h9d4VpOGbUAKXHm8RD#$Bg0MNWQ%&@";

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum GlyphMode {
    /// Лестница плотности из 94 символов
    Ramp,
    /// Символы исходного кода сцены
    Source,
}

pub struct Glyphs {
    ramp: Vec<char>,
    source: Vec<char>,
    pub mode: GlyphMode,
    /// Насколько случайно разбросан выбор символа вокруг «правильного» по яркости.
    /// Маленькое значение: чистая лестница плотности. Большое: картинка похожа на текст.
    pub jitter: f32,
    /// Цветная подложка под символами: картинка читается даже в маленьком окне.
    pub backdrop: bool,
    /// Порог темноты (яркость 0..1): клетки темнее остаются пустыми.
    pub floor: f32,
}

impl Glyphs {
    pub fn new(mode: GlyphMode, source_code: &str) -> Self {
        let source: Vec<char> = source_code
            .chars()
            .filter(|c| c.is_ascii_graphic())
            .collect();
        Self {
            ramp: RAMP.chars().collect(),
            source,
            mode,
            jitter: 0.06,
            backdrop: true,
            floor: 0.0,
        }
    }

    /// Сколько разных символов реально используется в текущем режиме.
    pub fn count(&self) -> usize {
        match self.mode {
            GlyphMode::Ramp => self.ramp.len(),
            GlyphMode::Source => self.source.len(),
        }
    }

    pub fn toggle(&mut self) {
        self.mode = match self.mode {
            GlyphMode::Ramp if !self.source.is_empty() => GlyphMode::Source,
            _ => GlyphMode::Ramp,
        };
    }

    /// Выбрать символ для клетки.
    /// `level`: плотность 0..1, `dither`: шум -0.5..0.5, `cell`: номер клетки, `tick`: номер «шага» анимации.
    #[inline]
    pub fn pick(&self, level: f32, dither: f32, cell: usize, tick: usize) -> char {
        if level < 0.015 {
            return ' ';
        }
        match self.mode {
            GlyphMode::Ramp => {
                let n = self.ramp.len();
                let k = (level + dither * self.jitter).clamp(0.0, 0.9999);
                self.ramp[(k * n as f32) as usize]
            }
            GlyphMode::Source => {
                // Код «течёт» по экрану: сдвиг зависит от времени.
                let n = self.source.len();
                self.source[(cell * 3 + tick) % n]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ramp_has_all_94_printable_ascii() {
        let set: HashSet<char> = RAMP.chars().collect();
        assert_eq!(RAMP.chars().count(), 94);
        assert_eq!(set.len(), 94);
        assert!(set.iter().all(|c| c.is_ascii_graphic()));
    }
}
