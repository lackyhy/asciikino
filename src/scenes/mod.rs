//! Сцены. Каждая сцена: отдельный файл с одной главной функцией «время → кадр».
//!
//! Чтобы добавить сцену:
//! 1. создай `src/scenes/<имя>.rs` с типом, реализующим [`Scene`];
//! 2. добавь его в [`CATALOG`].

use crate::engine::frame::Frame;
use crate::engine::glyphs::GlyphMode;

pub mod aurora;
pub mod birth;
pub mod blue_eye;
pub mod candle;
pub mod cat;
mod common;
pub mod eye;
pub mod field;
pub mod fire;
pub mod hole;
pub mod jelly;
pub mod lamp;
pub mod lilies;
pub mod matrix;
pub mod merger;
pub mod panelka;
pub mod rain;
pub mod roof;
pub mod sakura;
pub mod supernova;
pub mod trails;
pub mod train;
pub mod tram;
pub mod video;
pub mod waterfall;
pub mod windows;

/// Всё, что сцена знает о текущем моменте.
#[derive(Clone, Copy, Debug)]
pub struct Ctx {
    /// Время внутри сцены в секундах, `0..duration`: по нему идёт сюжет.
    pub t: f32,
    /// Темп в ударах в минуту.
    pub bpm: f32,
    /// Непрерывные часы: не сбрасываются на новом круге. По ним сцены, которые
    /// умеют играть бесконечно, считают движение (ветер, качание, падение),
    /// чтобы на стыке круга ничего не дёргалось. В обычном режиме равны `t`.
    pub clock: f32,
    /// Бесконечный режим (`-r`): без интро и финала через буквы, без сюжета,
    /// только непрерывное движение.
    pub endless: bool,
}

impl Ctx {
    /// Обычный момент сцены.
    pub fn at(t: f32, bpm: f32) -> Self {
        Self {
            t,
            bpm,
            clock: t,
            endless: false,
        }
    }

    /// Длительность одного удара в секундах.
    pub fn beat(&self) -> f32 {
        60.0 / self.bpm
    }

    /// Импульс в такт: 1 в момент удара, экспоненциально гаснет до следующего.
    pub fn pulse(&self) -> f32 {
        (-(self.clock.rem_euclid(self.beat())) / 0.16).exp()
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
    /// Зум камеры: 1 = обычный вид, больше 1 = камера влетает в буквы.
    fn zoom(&self, _ctx: &Ctx) -> f32 {
        1.0
    }
    /// Куда летит камера при зуме: доли ширины и высоты кадра.
    fn zoom_center(&self, _ctx: &Ctx) -> (f32, f32) {
        (0.5, 0.5)
    }
    /// Какими символами сцена рисуется по умолчанию (флаг `--glyphs` важнее).
    fn glyph_mode(&self) -> GlyphMode {
        GlyphMode::Ramp
    }
    /// Порог темноты для буквенного режима: всё, что темнее этой яркости (0..1),
    /// рисуется пустыми клетками. Для ночных сцен, где фон должен быть чёрным.
    fn black_floor(&self) -> f32 {
        0.0
    }
    /// Разброс символов (см. [`crate::engine::glyphs::Glyphs::jitter`]).
    fn jitter(&self) -> f32 {
        0.06
    }
    /// Короткая подпись текущего момента («из окна», «тоннель»…).
    fn caption(&self, _ctx: &Ctx) -> &'static str {
        ""
    }
}

pub struct SceneEntry {
    pub id: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    /// С какой секунды начинать превью в меню (самый зрелищный момент).
    pub preview: f32,
    pub make: fn() -> Box<dyn Scene>,
}

pub const CATALOG: &[SceneEntry] = &[
    SceneEntry {
        id: "train",
        title: "Ночной поезд",
        about: "Вид из окна вагона: ночь, дождь, ЛЭП, встречный поезд на дропе и подъём над лесом",
        preview: 8.4,
        make: || Box::new(train::NightTrain),
    },
    SceneEntry {
        id: "merger",
        title: "Слияние чёрных дыр",
        about: "Две дыры в 36 и 29 масс Солнца сходятся по спирали, вспышка, джет и гравитационные волны",
        preview: 4.0,
        make: || Box::new(merger::Merger),
    },
    SceneEntry {
        id: "supernova",
        title: "Сверхновая",
        about: "Красный гигант раздувается, коллапсирует и взрывается; рисуется символами своего же кода",
        preview: 5.0,
        make: || Box::new(supernova::Supernova),
    },
    SceneEntry {
        id: "eye",
        title: "Глаз",
        about: "Глаз просыпается и оглядывается, а потом камера ныряет в зрачок, где бьётся сердце",
        preview: 2.0,
        make: || Box::new(eye::Eye),
    },
    SceneEntry {
        id: "roof",
        title: "Крыша",
        about: "Вечер на крыше высотки: идёт снег, город зажигает окна, неон «ASCII» и «Lcky», самолёт и метель",
        preview: 13.0,
        make: || Box::new(roof::Roof),
    },
    SceneEntry {
        id: "panelka",
        title: "Панелька",
        about: "Закат над спальным районом: будка с граффити и тарелками, голуби, огни в окнах и кошка на парапете",
        preview: 18.0,
        make: || Box::new(panelka::Panelka),
    },
    SceneEntry {
        id: "field",
        title: "Звёздное поле",
        about: "Ночное поле цветов под Млечным Путём: цветы качаются на ветру, небо меняется, сияние, светлячки",
        preview: 14.0,
        make: || Box::new(field::Field),
    },
    SceneEntry {
        id: "lilies",
        title: "Хиганбана",
        about: "Светящиеся паучьи лилии ночью: цветы раскрываются, качаются, ветер срывает лепестки",
        preview: 8.0,
        make: || Box::new(lilies::Lilies),
    },
    SceneEntry {
        id: "lamp",
        title: "Фонарь",
        about: "Фонарь ночью в морозном тумане: снег вспыхивает, пролетая через свет, ветки, провод и блик объектива",
        preview: 18.0,
        make: || Box::new(lamp::Lamp),
    },
    SceneEntry {
        id: "cat",
        title: "Котик",
        about: "Котик сидит на перилах под луной и виляет хвостом, вокруг панельки с огнями в окнах",
        preview: 5.0,
        make: || Box::new(cat::Cat),
    },
    SceneEntry {
        id: "fire",
        title: "Костёр",
        about: "Ночной костёр в лесу: языки пламени из символов, искры летят вверх, тлеют брёвна",
        preview: 4.0,
        make: || Box::new(fire::Fire),
    },
    SceneEntry {
        id: "rain",
        title: "Окно в дождь",
        about: "Ночной двор через мокрое стекло: капли сползают, огни машин размыты, иногда молния",
        preview: 12.0,
        make: || Box::new(rain::Rain),
    },
    SceneEntry {
        id: "tram",
        title: "Последний трамвай",
        about: "Зимняя ночь, пустая остановка, снег; трамвай подъезжает, открывает двери и уезжает",
        preview: 3.0,
        make: || Box::new(tram::Tram),
    },
    SceneEntry {
        id: "windows",
        title: "Окна",
        about: "Фасад панельки во весь экран: окна гаснут и загораются, телевизоры, люди, курильщик на балконе",
        preview: 6.0,
        make: || Box::new(windows::Windows),
    },
    SceneEntry {
        id: "aurora",
        title: "Сияние над озером",
        about: "Северное сияние над горами и елями, всё отражается в тихом озере, падают звёзды",
        preview: 6.0,
        make: || Box::new(aurora::Aurora),
    },
    SceneEntry {
        id: "trails",
        title: "Звёздные следы",
        about: "Звёзды кружат вокруг Полярной и оставляют дуги, внизу холм и светящаяся палатка",
        preview: 20.0,
        make: || Box::new(trails::Trails),
    },
    SceneEntry {
        id: "hole",
        title: "Чёрная дыра",
        about: "Одна огромная чёрная дыра: линза искривляет звёзды, диск вращается, газ падает по спирали",
        preview: 6.0,
        make: || Box::new(hole::Hole),
    },
    SceneEntry {
        id: "matrix",
        title: "Цифровой дождь",
        about: "Колонки символов из исходного кода падают дождём, и из них проступает надпись «Lcky»",
        preview: 9.5,
        make: || Box::new(matrix::Matrix::new()),
    },
    SceneEntry {
        id: "jelly",
        title: "Медузы",
        about: "Светящиеся медузы всплывают в тёмной воде: купол пульсирует, щупальца колышутся",
        preview: 6.0,
        make: || Box::new(jelly::Jellyfish),
    },
    SceneEntry {
        id: "candle",
        title: "Свеча",
        about: "Спичка зажигает свечу, свеча горит, падает, и огонь растекается по полу",
        preview: 5.0,
        make: || Box::new(candle::Candle),
    },
    SceneEntry {
        id: "sakura",
        title: "Сакура",
        about: "Из искр вырастает сакура, цветёт, облетает, желтеет и рассыпается обратно в искры",
        preview: 10.0,
        make: || Box::new(sakura::Sakura),
    },
    SceneEntry {
        id: "birth",
        title: "Рождение чёрной дыры",
        about: "Звезда вспыхивает и коллапсирует, рождается чёрная дыра: диск, линза и джет, потом камера ныряет за горизонт",
        preview: 9.0,
        make: || Box::new(birth::Birth),
    },
    SceneEntry {
        id: "blue",
        title: "Голубой глаз",
        about: "Огромный голубой глаз среди цифрового мусора: оглядывается, моргает, картинку рвут глитчи",
        preview: 2.0,
        make: || Box::new(blue_eye::BlueEye),
    },
    SceneEntry {
        id: "waterfall",
        title: "Водопад",
        about: "Пиксельный водопад между утёсами: зима, зимняя ночь, весна с сакурой и весенняя ночь со светлячками",
        preview: 12.0,
        make: || Box::new(waterfall::Waterfall),
    },
];

/// Камера сцены: зум в буквы и куда он летит. В бесконечном режиме зума нет.
pub fn camera(scene: &dyn Scene, ctx: &Ctx) -> (f32, (f32, f32)) {
    if ctx.endless {
        (1.0, (0.5, 0.5))
    } else {
        (scene.zoom(ctx), scene.zoom_center(ctx))
    }
}

pub fn find(id: &str) -> Option<&'static SceneEntry> {
    CATALOG.iter().find(|s| s.id == id)
}
