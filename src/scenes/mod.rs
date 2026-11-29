//! Сцены. Каждая сцена: отдельный файл с одной главной функцией «время → кадр».
//!
//! Чтобы добавить сцену:
//! 1. создай `src/scenes/<имя>.rs` с типом, реализующим [`Scene`];
//! 2. добавь его в [`CATALOG`].

use crate::engine::frame::Frame;

pub mod train;

/// Всё, что сцена знает о текущем моменте.
#[derive(Clone, Copy, Debug)]
pub struct Ctx {
    /// Время внутри сцены в секундах, `0..duration`.
    pub t: f32,
    /// Темп в ударах в минуту.
    pub bpm: f32,
}

impl Ctx {
    /// Длительность одного удара в секундах.
    pub fn beat(&self) -> f32 {
        60.0 / self.bpm
    }

    /// Импульс в такт: 1 в момент удара, экспоненциально гаснет до следующего.
    pub fn pulse(&self) -> f32 {
        (-(self.t % self.beat()) / 0.16).exp()
    }
}

pub trait Scene: Send {
    /// Название для статус-строки.
    fn title(&self) -> &'static str;
    /// Длительность цикла в секундах (сцена зациклена).
    fn duration(&self) -> f32;
    /// Темп по умолчанию.
    fn bpm(&self) -> f32 {
        90.0
    }
    /// Исходный код сцены, нужен для режима `--glyphs source`.
    fn source(&self) -> &'static str;
    /// Нарисовать кадр.
    fn render(&mut self, frame: &mut Frame, ctx: &Ctx);
    /// Короткая подпись текущего момента («из окна», «тоннель»…).
    fn caption(&self, _ctx: &Ctx) -> &'static str {
        ""
    }
}

pub struct SceneEntry {
    pub id: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    pub make: fn() -> Box<dyn Scene>,
}

pub const CATALOG: &[SceneEntry] = &[SceneEntry {
    id: "train",
    title: "Ночной поезд",
    about: "Сумерки, ЛЭП и дождь, мимо проносится поезд, а потом мы едем в нём: горы, лес, тоннель",
    make: || Box::new(train::NightTrain),
}];

pub fn find(id: &str) -> Option<&'static SceneEntry> {
    CATALOG.iter().find(|s| s.id == id)
}
