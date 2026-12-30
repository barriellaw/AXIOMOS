//! `viewer PATH`: shows a picture, and with the arrow keys the others in its folder. The desktop starts it for a double-click. One thread answers the window, the other reads
//! and never more than one picture at a time. docs/specs/35-app-kit.md says what a person may expect.
use std::{ffi::OsString, fs::{self, File}, io::{Read, Write}, os::{fd::AsRawFd, unix::{ffi::{OsStrExt, OsStringExt}, fs::OpenOptionsExt}}, path::{Path, PathBuf}, sync::mpsc::{Receiver, Sender, channel}};
use userland::{SCREEN, WIN_CREATE, WIN_EVENT, WIN_PAINT, WIN_TITLE, WIN_WAIT, cstr, picture::{self, Picture, show::{self, View}}, syscall, text::{self, Look, Which}};

/// The desktop's own colours.
const PANEL: u32 = 0x151C2F;
const TEXT: u32 = 0xE9EDF8;
const LOOK: Look = Look { line: 20, letters: 0, wide: 0, bold: false, slanted: false, fixed: false, file: 0 };
/// The largest file that is read, and the memory that is left to others.
const MOST: u64 = 128 << 20;
const REST: u64 = 32 << 20;
/// So much of a file says how large the window has to be.
const HEAD: u64 = 256 << 10;

enum Ask { /** So many pictures after this one, or before it. */ Find(PathBuf, i32), Load(PathBuf) }
enum Said { Found(Option<PathBuf>), Loaded(Result<Picture, String>) }

/// Only an ordinary file, and without waiting: a pipe would wait for ever, and opening a device can do something.
fn open(p: &Path) -> Result<(File, u64), String> {
    let why = |e: std::io::Error| match e.kind() { std::io::ErrorKind::NotFound => "There is no such file.".to_string(), _ => "This file can't be read.".into() };
    let ordinary = |m: fs::Metadata| if m.is_file() { Ok(m.len()) } else { Err(picture::OTHER.to_string()) };
    ordinary(fs::metadata(p).map_err(why)?)?;
    let f = fs::OpenOptions::new().read(true).custom_flags(0o4000).open(p).map_err(why)?;
    let n = ordinary(f.metadata().map_err(why)?)?;
    Ok((f, n))
}
fn first(p: &Path, n: u64) -> Option<Vec<u8>> { let mut b = vec![]; open(p).ok()?.0.take(n).read_to_end(&mut b).ok()?; Some(b) }
/// Memory that nobody uses, less what others should keep.
fn room() -> u64 {
    let t = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    (t.lines().find_map(|l| l.strip_prefix("MemAvailable:")?.trim().split(' ').next()?.parse::<u64>().ok()).unwrap_or(0) << 10).saturating_sub(REST)
}
fn load(p: &Path) -> Result<Picture, String> {
    let (f, n) = open(p)?;
    if n > MOST { return Err(picture::BIG.into()); }
    if n > room() { return Err(picture::FULL.into()); }
    let mut b = Vec::with_capacity(n as usize);
    // It may have grown since.
    f.take(MOST).read_to_end(&mut b).map_err(|_| "This file can't be read.")?;
    picture::read(&b, room() as usize)
}
/// Files' order: capitals don't matter, unless nothing else differs.
fn order(name: &[u8]) -> (Vec<u8>, Vec<u8>) { (name.to_ascii_lowercase(), name.to_vec()) }
/// The folder is read anew each time: files come and go. Where there are fewer than asked for, the last one.
fn find(from: &Path, steps: i32) -> Option<PathBuf> {
    let folder = from.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let here = order(from.file_name()?.as_bytes());
    let mut names: Vec<_> = fs::read_dir(folder).ok()?.flatten().map(|e| order(e.file_name().as_bytes())).filter(|n| if steps > 0 { *n > here } else { *n < here }).collect();
    names.sort();
    if steps < 0 { names.reverse(); }
    names.into_iter().map(|n| folder.join(OsString::from_vec(n.1))).filter(|p| first(p, 28).is_some_and(|b| picture::kind(&b).is_some())).take(steps.unsigned_abs() as usize).last()
}
fn work(asked: Receiver<Ask>, say: Sender<Said>, mut bell: impl Write) {
    for a in asked {
        let said = match a { Ask::Find(from, steps) => Said::Found(find(&from, steps)), Ask::Load(p) => Said::Loaded(load(&p)) };
        if say.send(said).is_err() || bell.write_all(&[0]).is_err() { return; }
    }
}

struct Viewer {
    win: u64, w: i32, h: i32, px: Vec<u32>, ask: Sender<Ask>,
    at: PathBuf, picture: Option<(Picture, View)>,
    /// The other thread is at work, and what the keys said meanwhile.
    busy: bool, steps: i32,
    /// Where the mouse was when it last moved with the button down, how far it went since the window was drawn, and whether all has to be drawn.
    held: Option<(i32, i32)>, by: (i32, i32), all: bool,
    down: Vec<u32>,
}
impl Viewer {
    /// A name can be any bytes, and as long as it likes.
    fn name(&self) -> String {
        let s: Vec<char> = self.at.file_name().unwrap_or(self.at.as_os_str()).to_string_lossy().chars().filter(|c| !c.is_control()).collect();
        if s.len() > 60 { s[..57].iter().chain(&['.'; 3]).collect() } else { s.into_iter().collect() }
    }
    fn title(&self, t: &str) { syscall(WIN_TITLE, [self.win, cstr(t).as_ptr() as u64, 0, 0, 0, 0]); }
    fn paint(&self) { syscall(WIN_PAINT, [self.win, self.px.as_ptr() as u64, 0, 0, 0, 0]); }
    /// A sentence in the middle, in as many lines as it takes.
    fn says(&mut self, s: &str) {
        self.px.fill(PANEL);
        let mut lines = vec![String::new()];
        for word in s.split(' ') {
            let last = lines.last_mut().unwrap();
            let longer = if last.is_empty() { word.to_string() } else { format!("{last} {word}") };
            if last.is_empty() || text::width(&LOOK, None, &longer) <= self.w - 32 { *last = longer; } else { lines.push(word.into()); }
        }
        let mut y = (self.h - lines.len() as i32 * LOOK.line) / 2;
        for l in lines {
            let mut x = ((self.w - text::width(&LOOK, None, &l)) / 2).max(16);
            for c in l.chars() {
                let g = text::letter(&LOOK, None, Which::Char(c));
                for (i, a) in g.dots.iter().enumerate() {
                    let (dx, dy) = (x + g.left + i as i32 % g.w, y + g.top + i as i32 / g.w);
                    if *a == 0 || !(0..self.w).contains(&dx) || !(0..self.h).contains(&dy) { continue; }
                    let (o, a) = (&mut self.px[(dy * self.w + dx) as usize], *a as u32);
                    *o = [16, 8, 0].iter().fold(0, |c, s| c | ((TEXT >> s & 255) * a + (*o >> s & 255) * (255 - a) + 127) / 255 << s);
                }
                x += g.advance;
            }
            y += LOOK.line;
        }
        self.paint();
    }
    fn draw(&mut self) {
        let (all, by) = (std::mem::take(&mut self.all), std::mem::take(&mut self.by));
        let Some((p, v)) = &self.picture else { return };
        if all { show::draw(p, v, [0, 0, self.w, self.h], PANEL, &mut self.px); } else if by != (0, 0) { show::moved(p, v, by, PANEL, &mut self.px); } else { return }
        self.paint();
    }
    fn go(&mut self) {
        if self.busy || self.steps == 0 { return; }
        self.busy = self.ask.send(Ask::Find(self.at.clone(), std::mem::take(&mut self.steps))).is_ok();
    }
    fn hear(&mut self, said: Said) {
        match said {
            Said::Found(Some(p)) => {
                // Before the next one is read: there may not be memory for two.
                self.picture = None;
                self.at = p;
                self.title(&format!("Opening {}...", self.name()));
                let _ = self.ask.send(Ask::Load(self.at.clone()));
                return;
            }
            Said::Found(None) => {}
            // They have gone on already.
            Said::Loaded(Ok(_)) if self.steps != 0 => {}
            Said::Loaded(Ok(p)) => {
                let (title, v) = (format!("{}  {} x {}{}", self.name(), p.w, p.h, if p.whole { "" } else { "  (incomplete)" }), View::new(self.w, self.h, &p));
                (self.picture, self.all) = (Some((p, v)), true);
                // First what it shows, and then what it says.
                self.draw();
                self.title(&title);
            }
            Said::Loaded(Err(why)) => {
                eprintln!("{}: {why}", self.name());
                self.says(&why);
                self.title(&self.name());
            }
        }
        self.busy = false;
        self.go();
    }
    fn key(&mut self, code: u32, c: char) {
        let again = self.down.contains(&code);
        if !again { self.down.push(code); }
        match (code, c) {
            (0x01, _) => std::process::exit(0),
            // Whoever holds the key down sees each picture. Whoever presses it five times wants the fifth.
            (0xCB | 0xCD, _) => { if !(again && self.busy) { self.steps = (self.steps + if code == 0xCD { 1 } else { -1 }).clamp(-1000, 1000); } self.go(); }
            _ => {
                let Some((_, v)) = &mut self.picture else { return };
                // By the key's place too: French keyboards need Shift for numbers.
                match (code, c) { (0x0B, _) | (_, '0') => v.fit(), (0x02, _) | (_, '1') => v.to(1.0), (_, '+' | '=') => v.zoom(1.25), (_, '-') => v.zoom(0.8), _ => return }
                self.all = true;
            }
        }
    }
    fn event(&mut self, e: [u32; 6]) {
        let at = (e[2] as i32, e[3] as i32);
        match e[1] {
            1 => self.key(e[2], char::from_u32(e[3]).unwrap_or('\0')),
            6 => self.down.retain(|k| *k != e[2]),
            3 if e[4] == 1 => self.held = Some(at),
            2 => if let (Some(from), Some((_, v))) = (&mut self.held, &mut self.picture) {
                let (dx, dy) = v.drag(at.0 - from.0, at.1 - from.1);
                *from = at;
                self.by = (self.by.0 + dx, self.by.1 + dy);
            },
            4 => self.held = None,
            5 => std::process::exit(0),
            7 => if let Some((_, v)) = &mut self.picture { v.zoom(1.25f64.powi(-(e[2] as i32).clamp(-20, 20))); self.all = true; },
            _ => {}
        }
    }
}
fn main() {
    // Words with two dashes are kept free for later.
    let Some(at) = std::env::args_os().skip(1).find(|a| !a.as_bytes().starts_with(b"--")).map(PathBuf::from) else { eprintln!("Say which picture: viewer cat.png"); std::process::exit(1) };
    let screen = syscall(SCREEN, [0; 6]);
    let (most_w, most_h) = (((screen >> 32) as i32 - 40).max(320), ((screen & 0xFFFF_FFFF) as i32 - 120).max(240));
    let (w, h) = first(&at, HEAD).and_then(|b| picture::size(&b)).map_or((640, 480), |(w, h)| {
        // As large as the picture will be, or half the window would be empty.
        let by = (most_w as f64 / w as f64).min(most_h as f64 / h as f64).min(1.0);
        (((w as f64 * by).round() as i32).clamp(320, most_w), ((h as f64 * by).round() as i32).clamp(240, most_h))
    });
    let (ask, asked) = channel();
    let (say, said) = channel();
    let mut v = Viewer { win: 0, w, h, px: vec![PANEL; (w * h) as usize], ask, at, picture: None, busy: true, steps: 0, held: None, by: (0, 0), all: false, down: vec![] };
    let win = syscall(WIN_CREATE, [cstr(&v.name()).as_ptr() as u64, w as u64, h as u64, 0, 0, 0]);
    let windows = syscall(WIN_WAIT, [0; 6]);
    let (Ok((mut heard, bell)), true, true) = (std::io::pipe(), win > 0, windows >= 0) else { eprintln!("There can't be another window now. Close something and try again."); std::process::exit(1) };
    v.win = win as u64;
    v.says(&format!("Opening {}...", v.name()));
    if std::thread::Builder::new().spawn(move || work(asked, say, bell)).is_err() { eprintln!("{}", picture::FULL); std::process::exit(1); }
    let _ = v.ask.send(Ask::Load(v.at.clone()));
    loop {
        // Two of the kernel's `pollfd`: the number, and what is waited for (1: something to read).
        let mut wait = [windows as u32 as u64 | 1 << 32, heard.as_raw_fd() as u32 as u64 | 1 << 32];
        syscall(7, [wait.as_mut_ptr() as u64, 2, u64::MAX, 0, 0, 0]);
        // All that waits is heard before anything is drawn or begun.
        let mut e = [0u32; 6];
        while syscall(WIN_EVENT, [e.as_mut_ptr() as u64, 0, 0, 0, 0, 0]) == 1 { v.event(e); }
        if wait[1] >> 48 != 0 && matches!(heard.read(&mut [0]), Ok(1)) && let Ok(s) = said.recv() { v.hear(s); }
        v.draw();
    }
}
