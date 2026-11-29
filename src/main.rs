//! asciikino: процедурное ASCII-кино в терминале.

mod engine;
mod scenes;

use clap::Parser;
use engine::glyphs::{GlyphMode, Glyphs};
use engine::player::{self, Settings};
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
                  g        глифы: лестница плотности ↔ исходный код сцены\n  \
                  s        показать / скрыть строку статуса\n  \
                  q Esc    выход"
)]
struct Cli {
    /// Сцена для показа (список: `asciikino list`)
    scene: Option<String>,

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

    /// Какими символами рисовать
    #[arg(long, value_enum, default_value_t = GlyphMode::Ramp)]
    glyphs: GlyphMode,

    /// Не показывать строку статуса
    #[arg(long)]
    no_status: bool,

    /// HD: два цветных пикселя на символ (▀) вместо букв, деталей вдвое больше
    #[arg(long)]
    hd: bool,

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
    println!("\nЗапуск:  asciikino <сцена>      например: asciikino train");
    println!("Помощь:  asciikino --help");
}

fn parse_size(s: &str) -> Option<(usize, usize)> {
    let (c, r) = s.split_once(['x', 'х', '*'])?;
    let (c, r) = (c.trim().parse().ok()?, r.trim().parse().ok()?);
    (c > 0 && r > 0).then_some((c, r))
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let Some(id) = cli.scene.as_deref().filter(|s| *s != "list") else {
        print_catalog();
        return ExitCode::SUCCESS;
    };
    let Some(entry) = scenes::find(id) else {
        eprintln!("Нет сцены «{id}». Доступные сцены:");
        for s in scenes::CATALOG {
            eprintln!("  {:<10} {}", s.id, s.title);
        }
        return ExitCode::FAILURE;
    };

    let scene = (entry.make)();
    let mut glyphs = Glyphs::new(cli.glyphs, scene.source());
    glyphs.jitter = scene.jitter();

    let result = if let Some(n) = cli.bench {
        player::bench(scene, &glyphs, (216, 90), n.max(1), cli.hd);
        Ok(())
    } else if let Some(size) = cli.snapshot.as_deref() {
        let Some((cols, rows)) = parse_size(size) else {
            eprintln!("Размер нужно указать как COLSxROWS, например 160x50");
            return ExitCode::FAILURE;
        };
        player::snapshot(scene, &glyphs, cols, rows, cli.at, cli.bpm, cli.hd)
    } else {
        player::play(
            scene,
            glyphs,
            Settings {
                fps: cli.fps,
                speed: cli.speed,
                bpm: cli.bpm,
                start: cli.at,
                status: !cli.no_status,
                hd: cli.hd,
            },
        )
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Ошибка вывода в терминал: {e}");
            ExitCode::FAILURE
        }
    }
}
