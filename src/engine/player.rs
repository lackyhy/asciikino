//! Плеер: главный цикл «посчитать кадр → вывести → обработать клавиши».

use super::frame::Frame;
use super::glyphs::Glyphs;
use super::term::{Encoder, TerminalGuard};
use crate::scenes::{self, Ctx, Scene};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal;
use std::io::{self, Write};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Settings {
    pub fps: f32,
    pub speed: f32,
    pub bpm: Option<f32>,
    pub start: f32,
    pub status: bool,
    pub hd: bool,
    pub backdrop: bool,
    /// Бесконечный режим: без интро и финала, только непрерывное движение.
    pub endless: bool,
}

/// Сколько «шагов» в секунду течёт код в режиме `--glyphs source`.
const SOURCE_FLOW: f32 = 30.0;

/// Русское склонение: 1 глиф, 2 глифа, 5 глифов.
fn plural<'a>(n: usize, one: &'a str, few: &'a str, many: &'a str) -> &'a str {
    match (n % 10, n % 100) {
        (1, r) if r != 11 => one,
        (2..=4, r) if !(12..=14).contains(&r) => few,
        _ => many,
    }
}

fn mmss(t: f32) -> String {
    let s = t.max(0.0) as u32;
    format!("{:02}:{:02}", s / 60, s % 60)
}

fn status_line(
    scene: &dyn Scene,
    frame: &Frame,
    glyphs: &Glyphs,
    ctx: &Ctx,
    fps: f32,
    speed: f32,
    paused: bool,
) -> String {
    let mut parts = vec![
        format!(" asciikino › {}", scene.title()),
        if frame.hd {
            format!("{}×{} пикселей", frame.cols, frame.rows)
        } else {
            format!("{}×{} символов", frame.cols, frame.rows)
        },
        if frame.hd {
            "HD ▀".to_string()
        } else {
            format!(
                "{} {}",
                glyphs.count(),
                plural(glyphs.count(), "глиф", "глифа", "глифов")
            )
        },
        format!("{:.0} bpm", ctx.bpm),
        format!("{fps:.0} fps"),
        format!("{} / {}", mmss(ctx.t), mmss(scene.duration())),
    ];
    let caption = scene.caption(ctx);
    if !caption.is_empty() {
        parts.push(caption.to_string());
    }
    if (speed - 1.0).abs() > 1e-3 {
        parts.push(format!("×{speed:.2}"));
    }
    if paused {
        parts.push("⏸ пауза".into());
    }
    parts.push("␣ пауза · ←→ перемотка · +/- скорость · h HD · b фон · g глифы · q выход".into());
    let line = parts.join("  │  ");
    line.chars().take(frame.cols.saturating_sub(1)).collect()
}

/// Интерактивный показ сцены в терминале.
pub fn play(scene: Box<dyn Scene>, glyphs: Glyphs, cfg: &Settings) -> io::Result<()> {
    let _guard = TerminalGuard::enter()?;
    run(scene, glyphs, cfg)
}

/// Главный цикл показа. Терминал уже должен быть в полноэкранном режиме
/// (так его можно вызывать и из меню). Возвращается по `q` / `Esc`.
pub fn run(mut scene: Box<dyn Scene>, mut glyphs: Glyphs, cfg: &Settings) -> io::Result<()> {
    glyphs.jitter = scene.jitter();
    glyphs.floor = scene.black_floor();
    glyphs.backdrop = cfg.backdrop;
    let mut out = io::BufWriter::with_capacity(1 << 20, io::stdout().lock());
    let mut enc = Encoder::new();
    let mut frame = Frame::new(0, 0, cfg.hd);
    let mut hd = cfg.hd;

    let duration = scene.duration();
    let mut bpm = cfg.bpm.unwrap_or_else(|| scene.bpm());
    let mut t = cfg.start.rem_euclid(duration);
    // Непрерывные часы для бесконечного режима: не сбрасываются на новом круге.
    let mut clock = cfg.start;
    let mut speed = cfg.speed;
    let mut paused = false;
    let mut show_status = cfg.status;
    let target = Duration::from_secs_f32(1.0 / cfg.fps.max(1.0));
    let mut fps = cfg.fps;
    let mut last = Instant::now();
    // Расписание кадров: каждый следующий ровно через `target` после предыдущего,
    // а не «через target после того, как проснулись». Так опоздания таймера не копятся.
    let mut deadline = Instant::now();

    loop {
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32();
        last = now;
        if dt > 0.0 {
            fps = fps * 0.9 + (1.0 / dt) * 0.1;
        }
        if !paused {
            t = (t + dt * speed).rem_euclid(duration);
            clock += dt * speed;
        }

        let (cols, rows) = terminal::size()?;
        let rows = rows as usize - usize::from(show_status && rows > 1);
        frame.fit(cols as usize, rows, hd);

        let ctx = Ctx {
            t,
            bpm,
            clock: if cfg.endless { clock } else { t },
            endless: cfg.endless,
        };
        scene.render(&mut frame, &ctx);
        let status = show_status
            .then(|| status_line(scene.as_ref(), &frame, &glyphs, &ctx, fps, speed, paused));
        let tick = (ctx.clock * SOURCE_FLOW) as usize;
        let zoom = scenes::camera(scene.as_ref(), &ctx);
        enc.draw(&mut out, &frame, &glyphs, tick, zoom, status.as_deref())?;

        // Ждём до следующего кадра, заодно слушая клавиатуру.
        deadline += target;
        if deadline < Instant::now() {
            // Не успели (медленный терминал): не пытаемся догонять пачкой кадров.
            deadline = Instant::now();
        }
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if !event::poll(left)? {
                break;
            }
            match event::read()? {
                Event::Key(k) if k.kind != KeyEventKind::Release => match k.code {
                    KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                    KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                        return Ok(());
                    }
                    KeyCode::Char(' ') => paused = !paused,
                    KeyCode::Left => {
                        t = (t - 2.0).rem_euclid(duration);
                        clock -= 2.0;
                    }
                    KeyCode::Right => {
                        t = (t + 2.0).rem_euclid(duration);
                        clock += 2.0;
                    }
                    KeyCode::Char('+') | KeyCode::Char('=') => speed = (speed * 1.25).min(8.0),
                    KeyCode::Char('-') => speed = (speed / 1.25).max(0.125),
                    KeyCode::Char('0') => speed = 1.0,
                    KeyCode::Up => bpm = (bpm + 5.0).min(240.0),
                    KeyCode::Down => bpm = (bpm - 5.0).max(30.0),
                    KeyCode::Char('g') => glyphs.toggle(),
                    KeyCode::Char('h') => hd = !hd,
                    KeyCode::Char('b') => glyphs.backdrop = !glyphs.backdrop,
                    KeyCode::Char('s') => show_status = !show_status,
                    _ => {}
                },
                Event::Resize(..) => break,
                _ => {}
            }
        }
    }
}

/// Напечатать один кадр в обычный stdout (без полноэкранного режима) и выйти.
/// Удобно для скриншотов в README и для проверки сцены.
pub fn snapshot(
    mut scene: Box<dyn Scene>,
    glyphs: &Glyphs,
    (cols, rows): (usize, usize),
    t: f32,
    bpm: Option<f32>,
    hd: bool,
    endless: bool,
) -> io::Result<()> {
    let mut frame = Frame::new(0, 0, hd);
    frame.fit(cols, rows, hd);
    let bpm = bpm.unwrap_or_else(|| scene.bpm());
    let ctx = Ctx {
        endless,
        clock: t,
        ..Ctx::at(t.rem_euclid(scene.duration()), bpm)
    };
    scene.render(&mut frame, &ctx);
    let mut out = io::stdout().lock();
    let mut enc = Encoder::new();
    let zoom = scenes::camera(scene.as_ref(), &ctx);
    enc.draw(
        &mut out,
        &frame,
        glyphs,
        (ctx.t * SOURCE_FLOW) as usize,
        zoom,
        None,
    )?;
    out.write_all(b"\x1b[0m\n")?;
    Ok(())
}

/// Замер скорости: посчитать и закодировать `frames` кадров сцены без вывода.
pub fn bench(
    mut scene: Box<dyn Scene>,
    glyphs: &Glyphs,
    (cols, rows): (usize, usize),
    frames: usize,
    hd: bool,
) {
    let mut frame = Frame::new(0, 0, hd);
    frame.fit(cols, rows, hd);
    let mut enc = Encoder::new();
    let mut sink = io::sink();
    let bpm = scene.bpm();
    let duration = scene.duration();
    let start = Instant::now();
    for i in 0..frames {
        let t = (i as f32 / 60.0).rem_euclid(duration);
        let ctx = Ctx::at(t, bpm);
        scene.render(&mut frame, &ctx);
        let zoom = scenes::camera(scene.as_ref(), &ctx);
        enc.draw(&mut sink, &frame, glyphs, i, zoom, None).ok();
    }
    let secs = start.elapsed().as_secs_f64();
    println!(
        "{} кадров {}×{}{} за {:.2} с → {:.0} кадров/с ({:.2} мс на кадр)",
        frames,
        cols,
        rows,
        if hd { " HD" } else { "" },
        secs,
        frames as f64 / secs,
        secs * 1000.0 / frames as f64
    );
}
