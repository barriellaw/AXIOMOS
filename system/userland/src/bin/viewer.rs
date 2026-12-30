//! `viewer PATH`: shows a picture, and with the arrow keys the others in its folder. The desktop starts it for a double-click. One thread answers the window, the other reads
//! and never more than one picture at a time. docs/specs/35-app-kit.md says what a person may expect.
use std::{ffi::OsString, fs::{self, File}, io::Read, os::unix::{ffi::{OsStrExt, OsStringExt}, fs::OpenOptionsExt}, path::{Path, PathBuf}, sync::mpsc::{Receiver, Sender, channel}};
use userland::{SCREEN, kit::{self, Fit, Key, Seen, Ui}, picture::{self, Picture}, syscall};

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
fn work(asked: Receiver<Ask>, say: Sender<Said>) {
    for a in asked {
        let said = match a { Ask::Find(from, steps) => Said::Found(find(&from, steps)), Ask::Load(p) => Said::Loaded(load(&p)) };
        if say.send(said).is_err() { return; }
        kit::ring();
    }
}

enum Shows { Words(String), /** The one before, no larger than the window, while the next is read. */ Old(Picture), Picture(Picture, Seen) }
struct Viewer {
    ask: Sender<Ask>, said: Receiver<Said>, at: PathBuf, shows: Shows, title: String,
    /// The other thread is at work, and what the keys said meanwhile.
    busy: bool, steps: i32,
}
/// A name can be any bytes, and as long as it likes.
fn name(p: &Path) -> String {
    let s: Vec<char> = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().chars().filter(|c| !c.is_control()).collect();
    if s.len() > 60 { s[..57].iter().chain(&['.'; 3]).collect() } else { s.into_iter().collect() }
}
impl Viewer {
    fn go(&mut self) {
        if self.busy || self.steps == 0 { return; }
        self.busy = self.ask.send(Ask::Find(self.at.clone(), std::mem::take(&mut self.steps))).is_ok();
    }
    fn hear(&mut self, said: Said) {
        match said {
            Said::Found(Some(p)) => {
                self.at = p;
                self.title = format!("Opening {}...", name(&self.at));
                // Before the next one is read: there may not be memory for two.
                self.shows = match std::mem::replace(&mut self.shows, Shows::Words(self.title.clone())) { Shows::Picture(p, seen) => { drop(p); seen.last().map_or(Shows::Words(self.title.clone()), Shows::Old) } _ => Shows::Words(self.title.clone()) };
                let _ = self.ask.send(Ask::Load(self.at.clone()));
                return;
            }
            Said::Found(None) => {}
            // Also when they have gone on already: there may be no next one.
            Said::Loaded(Ok(p)) => { self.title = format!("{}  {} x {}{}", name(&self.at), p.w, p.h, if p.whole { "" } else { "  (incomplete)" }); self.shows = Shows::Picture(p, Seen::default()); }
            Said::Loaded(Err(why)) => { self.title = name(&self.at); eprintln!("{}: {why}", self.title); self.shows = Shows::Words(why); }
        }
        self.busy = false;
        self.go();
    }
    fn frame(&mut self, ui: &mut Ui) {
        while let Ok(s) = self.said.try_recv() { self.hear(s); }
        if ui.key(Key::Escape) { ui.close(); }
        for (key, by) in [(Key::Left, -1), (Key::Right, 1)] {
            // Whoever holds the key down sees each picture. Whoever presses it five times wants the fifth.
            if ui.key(key) && !(ui.again() && self.busy) { self.steps = (self.steps + by).clamp(-1000, 1000); self.go(); }
        }
        ui.title(&self.title);
        match &mut self.shows {
            Shows::Words(s) => { ui.fill(); ui.row(|ui| { ui.fill(); ui.label(s); ui.fill(); }); ui.fill(); }
            Shows::Old(p) => { ui.margin(0); ui.picture(p, Fit::Whole); }
            Shows::Picture(p, seen) => {
                // By the key's place too: French keyboards need Shift for numbers.
                if ui.key(Key::Place(0x0B)) || ui.key(Key::Char('0')) { seen.fit(); } else if ui.key(Key::Place(0x02)) || ui.key(Key::Char('1')) { seen.own_size(); }
                else if ui.key(Key::Char('+')) || ui.key(Key::Char('=')) { seen.zoom(1.25); } else if ui.key(Key::Char('-')) { seen.zoom(0.8); }
                ui.margin(0);
                ui.picture(p, Fit::Seen(seen));
            }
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
    let ((ask, asked), (say, said)) = (channel(), channel());
    let _ = ask.send(Ask::Load(at.clone()));
    if std::thread::Builder::new().spawn(move || work(asked, say)).is_err() { eprintln!("{}", picture::FULL); std::process::exit(1); }
    let title = format!("Opening {}...", name(&at));
    let mut v = Viewer { ask, said, at, shows: Shows::Words(title.clone()), title, busy: true, steps: 0 };
    kit::run(&v.title.clone(), w as u32, h as u32, |ui| v.frame(ui))
}
