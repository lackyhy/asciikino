//! Запись сцены в mp4 (флаг `--mp`).
//!
//! Сцена считается в HD-пикселях кадр за кадром быстрее реального времени и уходит
//! в ffmpeg сырыми RGB-кадрами. Каждый пиксель сцены увеличивается в `SCALE` раз
//! без сглаживания: получается чёткий пиксель-арт в нужном разрешении.

use super::frame::Frame;
use super::glyphs::Glyphs;
use super::term::{Cell, Composer, Rgb8};
use crate::scenes::{self, Ctx, Scene};
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

/// Во сколько раз пиксель сцены больше пикселя видео.
const SCALE: usize = 4;

pub struct RecordSettings<'a> {
    pub out: &'a Path,
    /// Длительность записи в секундах.
    pub seconds: f32,
    pub fps: f32,
    /// Размер видео в пикселях.
    pub size: (usize, usize),
    pub start: f32,
    pub bpm: Option<f32>,
    pub endless: bool,
}

/// Цвета двух пикселей клетки: верхний и нижний.
fn halves(c: &Cell) -> (Rgb8, Rgb8) {
    match (c.ch, c.bg) {
        ('▀', Some(bg)) => (c.fg, bg),
        // Надпись (вывеска) или буква при зуме: красим клетку цветом символа.
        (' ', Some(bg)) => (bg, bg),
        (' ', None) => ([0; 3], [0; 3]),
        _ => (c.fg, c.fg),
    }
}

pub fn record(mut scene: Box<dyn Scene>, glyphs: &Glyphs, cfg: &RecordSettings) -> io::Result<()> {
    let (w, h) = (
        cfg.size.0 / SCALE * SCALE,
        cfg.size.1 / (SCALE * 2) * SCALE * 2,
    );
    let (pw, ph) = (w / SCALE, h / SCALE);
    let frames = (cfg.seconds * cfg.fps).round().max(1.0) as usize;
    let mut child = Command::new("ffmpeg")
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-y"])
        .args(["-f", "rawvideo", "-pix_fmt", "rgb24"])
        .args(["-s", &format!("{pw}x{ph}"), "-r", &format!("{}", cfg.fps), "-i", "-"])
        .args(["-vf", &format!("scale={w}:{h}:flags=neighbor")])
        .args(["-c:v", "libx264", "-preset", "slow", "-crf", "16", "-pix_fmt", "yuv420p"])
        .args(["-movflags", "+faststart"])
        .arg(cfg.out)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|_| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "для записи нужен ffmpeg: brew install ffmpeg (macOS), sudo apt install ffmpeg (Linux)",
            )
        })?;
    let mut pipe = child
        .stdin
        .take()
        .expect("stdin запрошен через Stdio::piped");

    let mut frame = Frame::new(0, 0, true);
    frame.fit(pw, ph / 2, true);
    let mut composer = Composer::default();
    let mut cells = Vec::new();
    let mut rgb = vec![0u8; pw * ph * 3];
    let bpm = cfg.bpm.unwrap_or_else(|| scene.bpm());
    let duration = scene.duration();
    let started = Instant::now();
    let mut err = io::stderr();

    for i in 0..frames {
        let clock = cfg.start + i as f32 / cfg.fps;
        let t = clock.rem_euclid(duration);
        // Как в плеере: непрерывные часы только в бесконечном режиме.
        let ctx = Ctx {
            clock: if cfg.endless { clock } else { t },
            endless: cfg.endless,
            ..Ctx::at(t, bpm)
        };
        scene.render(&mut frame, &ctx);
        let cam = scenes::camera(scene.as_ref(), &ctx);
        composer.compose(&frame, glyphs, (clock * 30.0) as usize, cam, &mut cells);
        for (k, cell) in cells.iter().enumerate() {
            let (col, row) = (k % pw, k / pw);
            let (top, bottom) = halves(cell);
            let a = ((row * 2) * pw + col) * 3;
            let b = ((row * 2 + 1) * pw + col) * 3;
            rgb[a..a + 3].copy_from_slice(&top);
            rgb[b..b + 3].copy_from_slice(&bottom);
        }
        if pipe.write_all(&rgb).is_err() {
            break;
        }
        if i % 15 == 0 || i + 1 == frames {
            let done = (i + 1) as f32 / frames as f32;
            let el = started.elapsed().as_secs_f32();
            let left = el / done - el;
            let _ = write!(
                err,
                "\r  запись: {:>5.1}%  кадр {}/{}  осталось ~{:.0} с   ",
                done * 100.0,
                i + 1,
                frames,
                left
            );
        }
    }
    drop(pipe);
    let status = child.wait()?;
    let _ = writeln!(err);
    if !status.success() {
        return Err(io::Error::other("ffmpeg завершился с ошибкой"));
    }
    eprintln!(
        "  готово: {} ({}×{}, {:.1} с, {} fps) за {:.1} с",
        cfg.out.display(),
        w,
        h,
        frames as f32 / cfg.fps,
        cfg.fps,
        started.elapsed().as_secs_f32()
    );
    Ok(())
}
