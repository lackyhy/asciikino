//! Главное меню: логотип, список сцен и живое превью выбранной.
//!
//! ```text
//!   █▀█ █▀ █▀▀ █ █ █▄▀ █ █▄ █ █▀█   ← логотип из блоков с тенью и переливом цвета
//!   процедурное ASCII-кино в терминале
//!
//!   ▶ 1  Ночной поезд     ╭──────────── превью ────────────╮
//!     2  Слияние дыр      │   сцена играет вживую          │
//!     3  Сверхновая       ╰────────────────────────────────╯
//!     4  Глаз             Ночной поезд
//!     6  Видео…           описание, длительность, темп
//!
//!   ↑↓ выбор · Enter смотреть · h превью · q выход
//! ```

use crate::engine::frame::Frame;
use crate::engine::glyphs::{GlyphMode, Glyphs};
use crate::engine::math::{Rgb, clamp01, hash2, mix};
use crate::engine::player::{self, Settings};
use crate::engine::term::{self, Cell, Composer, TerminalGuard};
use crate::scenes::{self, CATALOG, Ctx, Scene, SceneEntry};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal;
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const LOGO: &str = "asciikino";
const FG: [u8; 3] = [196, 190, 220];
const DIM: [u8; 3] = [118, 112, 150];
const ACCENT: [u8; 3] = [255, 212, 150];
const BORDER: [u8; 3] = [92, 82, 140];
const ERROR: [u8; 3] = [255, 110, 110];
const SELECT_BG: [u8; 3] = [40, 33, 64];

#[derive(Clone, Copy)]
enum Item {
    Scene(&'static SceneEntry),
    Video,
}

impl Item {
    fn title(&self) -> &'static str {
        match self {
            Item::Scene(e) => e.title,
            Item::Video => "Видео…",
        }
    }

    fn about(&self) -> &'static str {
        match self {
            Item::Scene(e) => e.about,
            Item::Video => {
                "ASCII-кинотеатр: любое видео в символах или в HD. Нажми Enter, вставь путь \
                 или просто перетащи файл в окно терминала. Нужен ffmpeg."
            }
        }
    }
}

/// Экран из клеток, на котором рисуется меню.
struct Screen {
    cols: usize,
    rows: usize,
    cells: Vec<Cell>,
}

impl Screen {
    fn new(cols: usize, rows: usize) -> Self {
        Self {
            cols,
            rows,
            cells: vec![Cell::BLANK; cols * rows],
        }
    }

    fn set(&mut self, x: usize, y: usize, cell: Cell) {
        if x < self.cols && y < self.rows {
            self.cells[y * self.cols + x] = cell;
        }
    }

    fn text(&mut self, x: usize, y: usize, s: &str, fg: [u8; 3], bold: bool) -> usize {
        let mut n = 0;
        for (i, ch) in s.chars().enumerate() {
            let at = x + i;
            if at >= self.cols {
                break;
            }
            let bg = self.cells.get(y * self.cols + at).and_then(|c| c.bg);
            self.set(at, y, Cell { ch, fg, bg, bold });
            n += 1;
        }
        n
    }

    fn fill_bg(&mut self, x: usize, y: usize, w: usize, bg: [u8; 3]) {
        for i in x..(x + w).min(self.cols) {
            if let Some(c) = self.cells.get_mut(y * self.cols + i) {
                c.bg = Some(bg);
            }
        }
    }

    /// Рамка со скруглёнными углами и заголовком.
    fn frame_box(&mut self, x: usize, y: usize, w: usize, h: usize, title: &str) {
        if w < 2 || h < 2 {
            return;
        }
        let line = |ch| Cell::glyph(ch, BORDER);
        for i in 1..w - 1 {
            self.set(x + i, y, line('─'));
            self.set(x + i, y + h - 1, line('─'));
        }
        for j in 1..h - 1 {
            self.set(x, y + j, line('│'));
            self.set(x + w - 1, y + j, line('│'));
        }
        self.set(x, y, line('╭'));
        self.set(x + w - 1, y, line('╮'));
        self.set(x, y + h - 1, line('╰'));
        self.set(x + w - 1, y + h - 1, line('╯'));
        if !title.is_empty() && w > title.chars().count() + 4 {
            let tx = x + (w - title.chars().count() - 2) / 2;
            self.text(tx, y, &format!(" {title} "), DIM, false);
        }
    }

    fn blit(&mut self, x: usize, y: usize, w: usize, cells: &[Cell]) {
        for (i, c) in cells.iter().enumerate() {
            self.set(x + i % w, y + i / w, *c);
        }
    }
}

/// Перенос текста по словам в строки ширины `w`.
fn wrap(s: &str, w: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let need = cur.chars().count() + word.chars().count() + usize::from(!cur.is_empty());
        if need > w && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Цвет логотипа: перелив фиолетовый → розовый → янтарный, медленно бежит.
fn logo_color(u: f32, t: f32) -> [u8; 3] {
    let k = clamp01(0.5 + 0.5 * ((u * 2.2 - t * 0.6) * std::f32::consts::PI).sin());
    let a = Rgb::hex(150, 120, 235);
    let b = Rgb::hex(240, 120, 175);
    let c = Rgb::hex(255, 205, 120);
    let col = if k < 0.5 {
        mix(a, b, k * 2.0)
    } else {
        mix(b, c, k * 2.0 - 1.0)
    };
    let q = |v: f32| (clamp01(v) * 255.0) as u8;
    [q(col.r), q(col.g), q(col.b)]
}

/// Буквы логотипа: крупные блоки `█` с тенью из рамочных символов.
const LOGO_LETTERS: [(char, [&str; 6]); 6] = [
    (
        'A',
        [
            " █████╗ ",
            "██╔══██╗",
            "███████║",
            "██╔══██║",
            "██║  ██║",
            "╚═╝  ╚═╝",
        ],
    ),
    (
        'S',
        [
            "███████╗",
            "██╔════╝",
            "███████╗",
            "╚════██║",
            "███████║",
            "╚══════╝",
        ],
    ),
    (
        'C',
        [
            " ██████╗",
            "██╔════╝",
            "██║     ",
            "██║     ",
            "╚██████╗",
            " ╚═════╝",
        ],
    ),
    (
        'I',
        [
            "██╗", //
            "██║",
            "██║",
            "██║",
            "██║",
            "╚═╝",
        ],
    ),
    (
        'K',
        [
            "██╗  ██╗",
            "██║ ██╔╝",
            "█████╔╝ ",
            "██╔═██╗ ",
            "██║  ██╗",
            "╚═╝  ╚═╝",
        ],
    ),
    (
        'N',
        [
            "███╗   ██╗",
            "████╗  ██║",
            "██╔██╗ ██║",
            "██║╚██╗██║",
            "██║ ╚████║",
            "╚═╝  ╚═══╝",
        ],
    ),
];

const LOGO_O: [&str; 6] = [
    " ██████╗ ",
    "██╔═══██╗",
    "██║   ██║",
    "██║   ██║",
    "╚██████╔╝",
    " ╚═════╝ ",
];

/// Строки логотипа «ASCIIKINO», собранные из букв.
fn logo_rows() -> [String; 6] {
    let glyph = |c: char| -> [&str; 6] {
        if c == 'O' {
            return LOGO_O;
        }
        LOGO_LETTERS
            .iter()
            .find(|(l, _)| *l == c)
            .map_or([""; 6], |(_, rows)| *rows)
    };
    let mut rows: [String; 6] = Default::default();
    for c in LOGO.to_uppercase().chars() {
        for (i, row) in glyph(c).iter().enumerate() {
            rows[i].push_str(row);
        }
    }
    rows
}

/// Логотип: блоки светятся переливом, тень приглушённая. Возвращает высоту в строках.
fn draw_logo(s: &mut Screen, y: usize, t: f32) -> usize {
    let rows = logo_rows();
    let w = rows[0].chars().count();
    let x0 = s.cols.saturating_sub(w) / 2;
    for (dy, row) in rows.iter().enumerate() {
        for (dx, ch) in row.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            let u = dx as f32 / w as f32 + dy as f32 * 0.01;
            let mut fg = logo_color(u, t);
            if ch != '█' {
                // Тень: тот же цвет, но тёмный.
                fg = fg.map(|v| (v as f32 * 0.38) as u8);
            }
            s.set(
                x0 + dx,
                y + dy,
                Cell {
                    ch,
                    fg,
                    bg: None,
                    bold: ch == '█',
                },
            );
        }
    }
    rows.len()
}

struct Preview {
    scene: Box<dyn Scene>,
    glyphs: Glyphs,
    start: f32,
}

pub struct Menu {
    cfg: Settings,
    glyph_override: Option<GlyphMode>,
    items: Vec<Item>,
    selected: usize,
    preview: Option<Preview>,
    t: f32,
    hd: bool,
    composer: Composer,
    frame: Frame,
    cells: Vec<Cell>,
    /// Ввод пути к видео: `Some(текст)`, пока пользователь печатает.
    input: Option<String>,
    message: Option<String>,
}

enum Action {
    None,
    Quit,
    Launch(Box<dyn Scene>),
}

impl Menu {
    pub fn new(cfg: Settings, glyph_override: Option<GlyphMode>) -> Self {
        let mut items: Vec<Item> = CATALOG.iter().map(Item::Scene).collect();
        items.push(Item::Video);
        let mut menu = Self {
            // Превью маленькое, в HD оно читается лучше; сама сцена запускается как задано флагами.
            hd: true,
            cfg,
            glyph_override,
            items,
            selected: 0,
            preview: None,
            t: 0.0,
            composer: Composer::default(),
            frame: Frame::new(0, 0, false),
            cells: Vec::new(),
            input: None,
            message: None,
        };
        menu.select(0);
        menu
    }

    fn glyphs_for(&self, scene: &dyn Scene) -> Glyphs {
        let mode = self.glyph_override.unwrap_or_else(|| scene.glyph_mode());
        let mut g = Glyphs::new(mode, scene.source());
        g.jitter = scene.jitter();
        g.floor = scene.black_floor();
        g.backdrop = self.cfg.backdrop;
        g
    }

    fn select(&mut self, i: usize) {
        self.selected = i.min(self.items.len() - 1);
        self.t = 0.0;
        self.message = None;
        self.preview = match self.items[self.selected] {
            Item::Scene(e) => {
                let scene = (e.make)();
                Some(Preview {
                    glyphs: self.glyphs_for(scene.as_ref()),
                    scene,
                    start: e.preview,
                })
            }
            Item::Video => None,
        };
    }

    /// Показывать меню, пока пользователь не выйдет.
    pub fn run(mut self) -> io::Result<()> {
        let _guard = TerminalGuard::enter()?;
        let mut out = io::BufWriter::with_capacity(1 << 20, io::stdout().lock());
        let target = Duration::from_secs_f32(1.0 / self.cfg.fps.clamp(10.0, 60.0));
        let mut buf = Vec::with_capacity(1 << 20);
        let mut last = Instant::now();
        let mut deadline = Instant::now();
        loop {
            let now = Instant::now();
            self.t += now.duration_since(last).as_secs_f32();
            last = now;

            let (cols, rows) = terminal::size()?;
            let screen = self.draw(cols as usize, rows as usize);
            buf.clear();
            buf.extend_from_slice(b"\x1b[?2026h");
            term::emit(&mut buf, &screen.cells, screen.cols, screen.rows);
            buf.extend_from_slice(b"\x1b[?2026l");
            out.write_all(&buf)?;
            out.flush()?;

            deadline += target;
            if deadline < Instant::now() {
                deadline = Instant::now();
            }
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                if !event::poll(left)? {
                    break;
                }
                match self.handle(event::read()?) {
                    Action::None => {}
                    Action::Quit => return Ok(()),
                    Action::Launch(scene) => {
                        let glyphs = self.glyphs_for(scene.as_ref());
                        player::run(scene, glyphs, &self.cfg)?;
                        // Вернулись из сцены: начинаем превью заново.
                        crossterm::execute!(
                            io::stdout(),
                            terminal::Clear(terminal::ClearType::All)
                        )?;
                        self.t = 0.0;
                        last = Instant::now();
                        deadline = Instant::now();
                        break;
                    }
                }
            }
        }
    }

    fn handle(&mut self, ev: Event) -> Action {
        let Event::Key(k) = ev else {
            return Action::None;
        };
        if k.kind == KeyEventKind::Release {
            return Action::None;
        }
        if k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL) {
            return Action::Quit;
        }
        // Режим ввода пути к видео.
        if let Some(text) = &mut self.input {
            match k.code {
                KeyCode::Esc => self.input = None,
                KeyCode::Enter => {
                    let path = clean_path(text);
                    self.input = None;
                    return match scenes::video::Video::open(&path) {
                        Ok(v) => Action::Launch(Box::new(v)),
                        Err(e) => {
                            self.message = Some(e.lines().next().unwrap_or_default().to_string());
                            Action::None
                        }
                    };
                }
                KeyCode::Backspace => {
                    text.pop();
                }
                KeyCode::Char(c) => text.push(c),
                _ => {}
            }
            return Action::None;
        }
        let n = self.items.len();
        match k.code {
            KeyCode::Char('q') | KeyCode::Esc => return Action::Quit,
            KeyCode::Up | KeyCode::Char('k') => self.select((self.selected + n - 1) % n),
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => {
                self.select((self.selected + 1) % n)
            }
            KeyCode::Char('h') => self.hd = !self.hd,
            KeyCode::Char(c @ '1'..='9') => {
                let i = c as usize - '1' as usize;
                if i < n {
                    self.select(i);
                    return self.launch();
                }
            }
            KeyCode::Enter | KeyCode::Right | KeyCode::Char(' ') => return self.launch(),
            _ => {}
        }
        Action::None
    }

    fn launch(&mut self) -> Action {
        match self.items[self.selected] {
            Item::Scene(e) => Action::Launch((e.make)()),
            Item::Video => {
                self.input = Some(String::new());
                self.message = None;
                Action::None
            }
        }
    }

    fn draw(&mut self, cols: usize, rows: usize) -> Screen {
        let mut s = Screen::new(cols, rows);
        if cols < 30 || rows < 10 {
            s.text(0, 0, "asciikino: окно слишком маленькое", FG, true);
            s.text(0, 1, "увеличь терминал или нажми q", DIM, false);
            return s;
        }

        // Шапка.
        let big = cols >= 70 && rows >= 26;
        let mut y = 1;
        if big {
            y += draw_logo(&mut s, y, self.t);
            let sub = "процедурное ASCII-кино в терминале";
            s.text((cols - sub.chars().count()) / 2, y, sub, DIM, false);
            y += 2;
        } else {
            s.text(2, 0, "asciikino", ACCENT, true);
            s.text(12, 0, "· процедурное ASCII-кино в терминале", DIM, false);
            y = 2;
        }
        let footer = rows - 1;
        let body_h = footer.saturating_sub(y + 1);

        // Список слева.
        let list_w = if cols >= 90 { 26 } else { 22 };
        // Если пунктов много, а окно низкое, идём через строку не всегда, а по одной.
        let gap = if y + 1 + self.items.len() * 2 <= footer {
            2
        } else {
            1
        };
        // Прокрутка: если все пункты не влезают, показываем окно вокруг выбранного,
        // а сверху и снизу стрелки, что есть ещё.
        let room = footer.saturating_sub(y + 1).max(1);
        let visible = (room / gap).max(1);
        let first = if self.items.len() <= visible {
            0
        } else {
            self.selected
                .saturating_sub(visible / 2)
                .min(self.items.len() - visible)
        };
        if first > 0 {
            s.text(4, y, "▲ ещё", DIM, false);
        }
        if first + visible < self.items.len() {
            s.text(4, footer - 1, "▼ ещё", DIM, false);
        }
        for (i, item) in self.items.iter().enumerate().skip(first).take(visible) {
            let iy = y + 1 + (i - first) * gap;
            if iy >= footer - usize::from(first + visible < self.items.len()) {
                break;
            }
            let sel = i == self.selected;
            if sel {
                s.fill_bg(1, iy, list_w, SELECT_BG);
                s.text(2, iy, "▶", ACCENT, true);
            }
            s.text(
                4,
                iy,
                &format!("{}", i + 1),
                if sel { ACCENT } else { DIM },
                sel,
            );
            s.text(7, iy, item.title(), if sel { ACCENT } else { FG }, sel);
        }

        // Превью справа, под ним описание.
        let px = list_w + 3;
        let pw = cols.saturating_sub(px + 2);
        let desc_h = 3;
        let ph = body_h.saturating_sub(desc_h);
        let item = self.items[self.selected];
        if pw >= 12 && ph >= 5 {
            let title = if self.hd {
                "превью · HD"
            } else {
                "превью"
            };
            s.frame_box(px, y, pw, ph, title);
            let (iw, ih) = (pw - 2, ph - 2);
            self.draw_preview(&mut s, (px + 1, y + 1), (iw, ih));
            self.draw_about(&mut s, px + 1, y + ph, pw - 2, item);
        } else {
            self.draw_about(&mut s, 2, y + 2 + self.items.len() * gap, cols - 4, item);
        }

        // Подвал: ввод пути, ошибка или подсказка по клавишам.
        if let Some(text) = &self.input {
            let prompt = "Путь к видео (можно перетащить файл): ";
            let n = s.text(1, footer, prompt, ACCENT, true);
            let room = cols.saturating_sub(n + 3);
            let shown: String = text
                .chars()
                .rev()
                .take(room)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            let m = s.text(1 + n, footer, &shown, FG, false);
            s.set(1 + n + m, footer, Cell::glyph('▏', ACCENT));
        } else if let Some(msg) = &self.message {
            s.text(1, footer, msg, ERROR, true);
        } else {
            let keys = format!(
                "↑↓ выбор · 1–{} сразу · Enter смотреть · h превью HD · q выход · в сцене q назад",
                self.items.len().min(9)
            );
            s.text(1, footer, &keys, DIM, false);
        }
        s
    }

    fn draw_preview(&mut self, s: &mut Screen, (x, y): (usize, usize), (w, h): (usize, usize)) {
        match &mut self.preview {
            Some(p) => {
                self.frame.fit(w, h, self.hd);
                let duration = p.scene.duration();
                let ctx = Ctx {
                    clock: p.start + self.t,
                    endless: self.cfg.endless,
                    ..Ctx::at((p.start + self.t).rem_euclid(duration), p.scene.bpm())
                };
                p.scene.render(&mut self.frame, &ctx);
                let zoom = scenes::camera(p.scene.as_ref(), &ctx);
                let tick = (ctx.t * 30.0) as usize;
                self.composer
                    .compose(&self.frame, &p.glyphs, tick, zoom, &mut self.cells);
                s.blit(x, y, w, &self.cells);
            }
            None => {
                // Видео: «телевизионный шум» и подсказка посередине.
                let frame_no = (self.t * 24.0) as i32;
                for j in 0..h {
                    for i in 0..w {
                        let n = hash2(i as i32 * 31 + frame_no * 7919, j as i32 * 17 - frame_no);
                        let v = (40.0 + 110.0 * n) as u8;
                        let ch = b" .:-=+*#%@"[(n * 9.99) as usize] as char;
                        s.set(
                            x + i,
                            y + j,
                            Cell::glyph(ch, [v, v, (v as f32 * 1.1).min(255.0) as u8]),
                        );
                    }
                }
                let lines = ["▶  Нажми Enter", "и перетащи видеофайл в окно"];
                for (k, line) in lines.iter().enumerate() {
                    let lw = line.chars().count() + 4;
                    let lx = x + w.saturating_sub(lw) / 2;
                    let ly = y + h / 2 - 1 + k;
                    s.fill_bg(lx, ly, lw, [16, 14, 26]);
                    s.text(lx + 2, ly, line, if k == 0 { ACCENT } else { FG }, k == 0);
                }
            }
        }
    }

    fn draw_about(&self, s: &mut Screen, x: usize, y: usize, w: usize, item: Item) {
        s.text(x, y, item.title(), ACCENT, true);
        let meta = match (&self.preview, item) {
            (Some(p), Item::Scene(_)) => {
                let glyphs = match p.glyphs.mode {
                    GlyphMode::Ramp => "буквы по яркости",
                    GlyphMode::Source => "символы своего кода",
                };
                format!(
                    "  ·  {:.0} с  ·  {:.0} bpm  ·  {glyphs}",
                    p.scene.duration(),
                    p.scene.bpm()
                )
            }
            _ => "  ·  нужен ffmpeg".to_string(),
        };
        let tw = item.title().chars().count();
        s.text(x + tw, y, &meta, DIM, false);
        for (k, line) in wrap(item.about(), w).into_iter().take(2).enumerate() {
            s.text(x, y + 1 + k, &line, FG, false);
        }
    }
}

/// Путь из ввода: перетаскивание файла в терминал добавляет кавычки
/// или экранирует пробелы, это всё убираем.
fn clean_path(raw: &str) -> PathBuf {
    let t = raw.trim();
    let t = t
        .strip_prefix('\'')
        .and_then(|v| v.strip_suffix('\''))
        .or_else(|| t.strip_prefix('"').and_then(|v| v.strip_suffix('"')))
        .unwrap_or(t);
    let mut out = String::with_capacity(t.len());
    let mut chars = t.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(n) = chars.next() {
                out.push(n);
            }
        } else {
            out.push(c);
        }
    }
    if let Some(rest) = out.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragged_paths_are_cleaned() {
        assert_eq!(clean_path("'/a b/c.mp4' "), PathBuf::from("/a b/c.mp4"));
        assert_eq!(clean_path("/a\\ b/c.mp4"), PathBuf::from("/a b/c.mp4"));
        assert_eq!(clean_path("\"/x.mp4\""), PathBuf::from("/x.mp4"));
    }

    #[test]
    fn wrap_respects_width() {
        let lines = wrap("раз два три четыре пять шесть", 10);
        assert!(lines.iter().all(|l| l.chars().count() <= 10));
        assert_eq!(lines.join(" "), "раз два три четыре пять шесть");
    }

    #[test]
    fn logo_rows_have_equal_width() {
        let rows = logo_rows();
        let w = rows[0].chars().count();
        assert_eq!(w, 60);
        assert!(rows.iter().all(|r| r.chars().count() == w));
        for r in &rows {
            println!("{r}");
        }
    }

    #[test]
    fn menu_draws_at_many_sizes() {
        let mut m = Menu::new(
            Settings {
                fps: 60.0,
                speed: 1.0,
                bpm: None,
                start: 0.0,
                status: true,
                hd: false,
                backdrop: true,
                endless: false,
            },
            None,
        );
        for (c, r) in [(20, 8), (60, 20), (120, 30), (216, 90)] {
            for i in 0..m.items.len() {
                m.select(i);
                let s = m.draw(c, r);
                assert_eq!(s.cells.len(), c * r);
            }
        }
    }
}
