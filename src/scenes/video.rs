//! ASCII-кинотеатр: любое видео в символах.
//!
//! Кадры достаёт `ffmpeg` (запускается фоном и отдаёт сырые RGB-кадры через pipe),
//! размер ролика узнаёт `ffprobe`. Видео притворяется обычной сценой, поэтому
//! работают пауза, перемотка, скорость, HD-режим и глифы исходного кода.

use super::{Ctx, Scene};
use crate::engine::frame::{Frame, Shade};
use crate::engine::math::Rgb;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};

/// Частота, с которой ffmpeg отдаёт кадры. Плеер рисует 60 fps и просто
/// показывает последний полученный кадр.
const DECODE_FPS: f32 = 30.0;
/// Сколько кадров можно «догнать» чтением за один показ; если отстали сильнее,
/// проще перезапустить декодер с нужной секунды.
const MAX_CATCH_UP: usize = 6;

const NO_FFMPEG: &str = "Для видео нужен ffmpeg (вместе с ffprobe).\n\
    Установи его и попробуй снова:\n  \
    macOS:   brew install ffmpeg\n  \
    Linux:   sudo apt install ffmpeg\n  \
    Windows: winget install ffmpeg";

/// Запущенный ffmpeg, который отдаёт кадры размером `w × h`.
struct Decoder {
    child: Child,
    out: ChildStdout,
    w: usize,
    h: usize,
    /// Время кадра, который будет прочитан следующим.
    next_t: f32,
}

impl Decoder {
    fn start(path: &Path, at: f32, w: usize, h: usize, crop: Option<&str>) -> io::Result<Self> {
        // Обрезаем чёрные поля, уменьшаем с усреднением (чётче, чем по ближайшему пикселю)
        // и чуть подтягиваем резкость: в маленькой сетке детали иначе тонут.
        let crop = crop.map(|c| format!("crop={c},")).unwrap_or_default();
        let filter =
            format!("{crop}fps={DECODE_FPS},scale={w}:{h}:flags=area,unsharp=3:3:0.6,format=rgb24");
        let mut child = Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-ss", &format!("{at:.3}"), "-i"])
            .arg(path)
            .args([
                "-an", "-sn", "-vf", &filter, "-f", "rawvideo", "-pix_fmt", "rgb24", "-",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let out = child
            .stdout
            .take()
            .expect("stdout запрошен через Stdio::piped");
        Ok(Self {
            child,
            out,
            w,
            h,
            next_t: at,
        })
    }

    /// Прочитать следующий кадр. `false`: видео закончилось.
    fn read(&mut self, buf: &mut Vec<u8>) -> bool {
        buf.resize(self.w * self.h * 3, 0);
        let ok = self.out.read_exact(buf).is_ok();
        self.next_t += 1.0 / DECODE_FPS;
        ok
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct Video {
    path: PathBuf,
    /// Обрезка чёрных полей для ffmpeg (`w:h:x:y`), если они есть.
    crop: Option<String>,
    title: &'static str,
    duration: f32,
    aspect: f32,
    dec: Option<Decoder>,
    /// Последний полученный кадр (RGB) и его размер.
    pixels: Vec<u8>,
    size: (usize, usize),
}

impl Video {
    /// Открыть файл: проверить, что он есть, и узнать размер и длительность через ffprobe.
    pub fn open(path: &Path) -> Result<Self, String> {
        if !path.is_file() {
            return Err(format!("Файл не найден: {}", path.display()));
        }
        let probe = Command::new("ffprobe")
            .args(["-v", "error", "-select_streams", "v:0"])
            .args(["-show_entries", "stream=width,height:format=duration"])
            .args(["-of", "default=noprint_wrappers=1"])
            .arg(path)
            .output()
            .map_err(|_| NO_FFMPEG.to_string())?;
        let text = String::from_utf8_lossy(&probe.stdout);
        let field = |name: &str| -> Option<f32> {
            text.lines()
                .find_map(|l| l.strip_prefix(name)?.strip_prefix('='))
                .and_then(|v| v.trim().parse().ok())
        };
        let (Some(w), Some(h)) = (field("width"), field("height")) else {
            return Err(format!("В файле нет видеодорожки: {}", path.display()));
        };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let duration = field("duration").filter(|d| *d > 0.1).unwrap_or(60.0);
        let crop = detect_crop(path, duration, (w, h));
        let crop_size = crop.as_deref().and_then(|c| {
            let mut it = c.split(':').map(|v| v.parse::<f32>().ok());
            Some((it.next()??, it.next()??))
        });
        Ok(Self {
            path: path.to_path_buf(),
            // Название живёт всю программу, утечка одной строки здесь честнее, чем 'static-костыли.
            title: Box::leak(format!("Видео: {name}").into_boxed_str()),
            duration,
            aspect: crop_size.map_or(w / h, |(cw, ch)| cw / ch),
            crop,
            dec: None,
            pixels: Vec::new(),
            size: (0, 0),
        })
    }

    /// Размер картинки в клетках кадра, чтобы влезла целиком с сохранением пропорций.
    fn fit(&self, frame: &Frame) -> (usize, usize) {
        let (cols, rows) = (frame.cols as f32, frame.rows as f32);
        // Во сколько раз клетка кадра выше, чем шире.
        let cell = cols / (rows * frame.aspect());
        let (w, h) = if self.aspect > frame.aspect() {
            (cols, cols / (self.aspect * cell))
        } else {
            (rows * cell * self.aspect, rows)
        };
        ((w.round() as usize).max(1), (h.round() as usize).max(1))
    }
}

/// Найти чёрные поля (letterbox): ffmpeg смотрит несколько кадров из середины ролика.
/// Возвращает обрезку `w:h:x:y`, только если поля действительно заметные.
fn detect_crop(path: &Path, duration: f32, (w, h): (f32, f32)) -> Option<String> {
    let at = (duration * 0.3).min(5.0);
    let out = Command::new("ffmpeg")
        .args(["-nostdin", "-hide_banner", "-ss", &format!("{at:.2}"), "-i"])
        .arg(path)
        .args([
            "-an",
            "-frames:v",
            "24",
            "-vf",
            "cropdetect=limit=24:round=2:reset=0",
            "-f",
            "null",
            "-",
        ])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let log = String::from_utf8_lossy(&out.stderr);
    let crop = log
        .rsplit("crop=")
        .next()?
        .split_whitespace()
        .next()?
        .to_string();
    let nums: Vec<f32> = crop.split(':').filter_map(|v| v.parse().ok()).collect();
    let [cw, ch, ..] = nums[..] else { return None };
    // Меньше 3% по каждой стороне не трогаем: это не поля, а тёмный край кадра.
    (cw > 16.0 && ch > 16.0 && (cw < w * 0.97 || ch < h * 0.97)).then_some(crop)
}

impl Scene for Video {
    fn title(&self) -> &'static str {
        self.title
    }

    fn duration(&self) -> f32 {
        self.duration
    }

    fn bpm(&self) -> f32 {
        120.0
    }

    fn source(&self) -> &'static str {
        include_str!("video.rs")
    }

    fn jitter(&self) -> f32 {
        0.12
    }

    fn render(&mut self, frame: &mut Frame, ctx: &Ctx) {
        let size = self.fit(frame);
        let frame_dt = 1.0 / DECODE_FPS;

        // Нужен новый декодер: первый показ, другой размер окна, перемотка или повтор с начала.
        let restart = match &self.dec {
            None => true,
            Some(d) => {
                (d.w, d.h) != size
                    || ctx.t < d.next_t - 2.0 * frame_dt
                    || ctx.t > d.next_t + MAX_CATCH_UP as f32 * frame_dt
            }
        };
        if restart {
            self.dec = Decoder::start(&self.path, ctx.t, size.0, size.1, self.crop.as_deref()).ok();
        }
        if let Some(dec) = &mut self.dec {
            while dec.next_t <= ctx.t + 1e-3 || self.size != size {
                if !dec.read(&mut self.pixels) {
                    self.dec = None;
                    break;
                }
                self.size = size;
            }
        }

        // Картинка по центру, по краям чёрные поля.
        let (w, h) = self.size;
        let ox = (frame.cols.saturating_sub(w)) / 2;
        let oy = (frame.rows.saturating_sub(h)) / 2;
        let cols = frame.cols;
        for (i, cell) in frame.cells.iter_mut().enumerate() {
            let (c, r) = (i % cols, i / cols);
            let inside = c >= ox && r >= oy && c - ox < w && r - oy < h;
            *cell = if inside && self.pixels.len() >= w * h * 3 {
                let j = ((r - oy) * w + (c - ox)) * 3;
                let px = &self.pixels[j..j + 3];
                Shade::color(Rgb::hex(px[0], px[1], px[2]))
            } else {
                Shade::color(Rgb::BLACK)
            };
        }
    }
}
