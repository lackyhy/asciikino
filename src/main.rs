//! asciikino: процедурное ASCII-кино в терминале.

mod engine;
mod menu;
mod scenes;

use clap::Parser;
use engine::glyphs::{GlyphMode, Glyphs};
use engine::player::{self, Settings};
use std::io::IsTerminal;
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(
    name = "asciikino",
    version,
    about = "Процедурное ASCII-кино в терминале",
    long_about = "Процедурное ASCII-кино в терминале.\n\
                  Каждый кадр считается из формул и рисуется символами в 24-битном цвете.\n\n\
                  Запусти без аргументов, чтобы увидеть список сцен.",
    after_help = "Управление во время показа:\n  \
                  пробел   пауза\n  \
                  ← →      перемотка на 2 секунды\n  \
                  + - 0    скорость быстрее / медленнее / обычная\n  \
                  ↑ ↓      темп (bpm)\n  \
                  h        HD: пиксели ▀ ↔ буквы\n  \
                  b        цветная подложка под буквами вкл/выкл\n  \
                  g        глифы: лестница плотности ↔ исходный код сцены\n  \
                  s        показать / скрыть строку статуса\n  \
                  q Esc    выход"
)]
struct Cli {
    /// Сцена для показа (список: `asciikino list`)
    scene: Option<String>,

    /// Видеофайл для `asciikino play <файл>`
    input: Option<std::path::PathBuf>,

    /// Целевая частота кадров
    #[arg(long, default_value_t = 60.0)]
    fps: f32,

    /// Скорость воспроизведения (1 = обычная)
    #[arg(long, default_value_t = 1.0)]
    speed: f32,

    /// Темп в ударах в минуту (по умолчанию у каждой сцены свой)
    #[arg(long)]
    bpm: Option<f32>,

    /// Начать с этой секунды
    #[arg(long, default_value_t = 0.0)]
    at: f32,

    /// Какими символами рисовать (по умолчанию: как задумано в сцене)
    #[arg(long, value_enum)]
    glyphs: Option<GlyphMode>,

    /// Не показывать строку статуса
    #[arg(long)]
    no_status: bool,

    /// HD: два цветных пикселя на символ (▀) вместо букв, деталей вдвое больше
    #[arg(long)]
    hd: bool,

    /// Бесконечно: без интро и финала через буквы, сцена просто живёт без начала и конца.
    /// Можно писать -r, -rf, --rf или --endless.
    #[arg(short = 'r', long = "endless", visible_alias = "rf", short_alias = 'f', action = clap::ArgAction::Count)]
    endless: u8,

    /// Буквы на чёрном фоне, без цветной подложки (как в оригинальных роликах)
    #[arg(long)]
    no_backdrop: bool,

    /// Записать сцену в mp4 (в HD-пикселях): --mp 30 запишет 30 секунд.
    /// Без числа запишет один полный круг сцены.
    #[arg(long, value_name = "СЕКУНДЫ", num_args = 0..=1, default_missing_value = "0")]
    mp: Option<f32>,

    /// Куда сохранить видео (по умолчанию <сцена>.mp4)
    #[arg(long, short = 'o', value_name = "ФАЙЛ")]
    out: Option<std::path::PathBuf>,

    /// Размер видео, например 1920x1080 или 1080x1920 для вертикального
    #[arg(long, value_name = "WxH", default_value = "1920x1080")]
    size: String,

    /// Напечатать один кадр (момент --at) размером COLSxROWS и выйти
    #[arg(long, value_name = "COLSxROWS")]
    snapshot: Option<String>,

    /// Замерить скорость: посчитать N кадров без вывода
    #[arg(long, value_name = "N")]
    bench: Option<usize>,
}

fn print_catalog() {
    println!("asciikino: процедурное ASCII-кино в терминале\n");
    println!("Сцены:");
    for s in scenes::CATALOG {
        println!("  {:<10} {}: {}", s.id, s.title, s.about);
    }
    println!(
        "  {:<10} ASCII-кинотеатр: любое видео в символах (нужен ffmpeg)",
        "play"
    );
    println!("\nЗапуск:  asciikino <сцена>         например: asciikino train");
    println!("Видео:   asciikino play <файл>    например: asciikino play clip.mp4");
    println!("Помощь:  asciikino --help");
}

fn parse_size(s: &str) -> Option<(usize, usize)> {
    let (c, r) = s.split_once(['x', 'х', '*'])?;
    let (c, r) = (c.trim().parse().ok()?, r.trim().parse().ok()?);
    (c > 0 && r > 0).then_some((c, r))
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let settings = Settings {
        fps: cli.fps,
        speed: cli.speed,
        bpm: cli.bpm,
        start: cli.at,
        status: !cli.no_status,
        hd: cli.hd,
        backdrop: !cli.no_backdrop,
        endless: cli.endless > 0,
    };

    let Some(id) = cli.scene.as_deref() else {
        // Без аргументов: интерактивное меню, а если вывод не в терминал, просто список.
        if std::io::stdout().is_terminal() {
            return report(menu::Menu::new(settings, cli.glyphs).run());
        }
        print_catalog();
        return ExitCode::SUCCESS;
    };
    if id == "list" {
        print_catalog();
        return ExitCode::SUCCESS;
    }
    let scene: Box<dyn scenes::Scene> = if id == "play" {
        let Some(path) = cli.input.as_deref() else {
            eprintln!("Укажи видеофайл: asciikino play <файл>");
            return ExitCode::FAILURE;
        };
        match scenes::video::Video::open(path) {
            Ok(v) => Box::new(v),
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::FAILURE;
            }
        }
    } else if let Some(entry) = scenes::find(id) {
        (entry.make)()
    } else {
        eprintln!("Нет сцены «{id}». Доступные сцены:");
        for s in scenes::CATALOG {
            eprintln!("  {:<10} {}", s.id, s.title);
        }
        eprintln!("  {:<10} ASCII-кинотеатр: asciikino play <файл>", "play");
        return ExitCode::FAILURE;
    };

    let mode = cli.glyphs.unwrap_or_else(|| scene.glyph_mode());
    let mut glyphs = Glyphs::new(mode, scene.source());
    glyphs.jitter = scene.jitter();
    glyphs.floor = scene.black_floor();
    glyphs.backdrop = !cli.no_backdrop;

    let result = if let Some(secs) = cli.mp {
        let Some(size) = parse_size(&cli.size).filter(|(w, h)| *w >= 64 && *h >= 64) else {
            eprintln!("Размер видео нужно указать как WxH, например 1920x1080");
            return ExitCode::FAILURE;
        };
        let seconds = if secs > 0.0 { secs } else { scene.duration() };
        let name = id.rsplit('/').next().unwrap_or(id);
        let out = cli
            .out
            .clone()
            .unwrap_or_else(|| std::path::PathBuf::from(format!("{name}.mp4")));
        eprintln!(
            "asciikino › {}: запись {seconds:.1} с в {}",
            scene.title(),
            out.display()
        );
        engine::record::record(
            scene,
            &glyphs,
            &engine::record::RecordSettings {
                out: &out,
                seconds,
                fps: cli.fps.clamp(1.0, 120.0),
                size,
                start: cli.at,
                bpm: cli.bpm,
                endless: cli.endless > 0,
            },
        )
    } else if let Some(n) = cli.bench {
        player::bench(scene, &glyphs, (216, 90), n.max(1), cli.hd);
        Ok(())
    } else if let Some(size) = cli.snapshot.as_deref() {
        let Some((cols, rows)) = parse_size(size) else {
            eprintln!("Размер нужно указать как COLSxROWS, например 160x50");
            return ExitCode::FAILURE;
        };
        player::snapshot(
            scene,
            &glyphs,
            (cols, rows),
            cli.at,
            cli.bpm,
            cli.hd,
            cli.endless > 0,
        )
    } else {
        player::play(scene, glyphs, &settings)
    };

    report(result)
}

fn report(result: std::io::Result<()>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Ошибка вывода в терминал: {e}");
            ExitCode::FAILURE
        }
    }
}
