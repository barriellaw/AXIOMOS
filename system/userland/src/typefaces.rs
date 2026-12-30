//! Font files: where they are, reading them within limits, and which one goes with a name. `system/font/truetype.rs` reads what is in them.
//! `docs/specs/30-text.md` has the rules.
use crate::truetype::{self, About, Size};
use std::{collections::{HashSet, VecDeque}, fs, io::Read, os::unix::{ffi::OsStrExt, fs::{FileExt, MetadataExt, OpenOptionsExt}}, path::{Path, PathBuf}, sync::{Arc, Mutex, MutexGuard, OnceLock, Weak, atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed}}};

/// A person's own come first.
const FOLDERS: [&str; 2] = ["/home/fonts", "/usr/share/fonts"];
const DEEP: usize = 4;
const ENTRIES: usize = 4096;
const FILES: usize = 1024;
/// How large one file may be, how many bytes of files a program keeps, and how many fonts.
const LARGEST: usize = 32 << 20;
const BYTES: usize = 64 << 20;
const FONTS: usize = 256;
/// Lines and letters of fonts from files are never higher.
pub const LINE: i64 = 600;
pub const LETTERS: i64 = 200;

static HELD: AtomicUsize = AtomicUsize::new(0);
static OPEN: AtomicUsize = AtomicUsize::new(0);
static NEXT: AtomicU32 = AtomicU32::new(1);
/// Neither this nor `File` takes a lock when it goes: that can happen anywhere, also under one.
struct Bytes(Vec<u8>, usize);
impl Drop for Bytes { fn drop(&mut self) { HELD.fetch_sub(self.1, Relaxed); } }
impl Bytes {
    /// Room for so many. If there is none, what is only kept in case it is asked for again goes.
    fn room(n: usize) -> Result<Bytes, String> {
        let take = || n <= LARGEST && HELD.fetch_update(Relaxed, Relaxed, |h| (h + n <= BYTES).then_some(h + n)).is_ok();
        if !take() { drop(std::mem::take(&mut *lock(&RECENT))); if !take() { return Err("it is too large, or too many are in use".into()); } }
        let mut b = Bytes(vec![], n);
        b.0.try_reserve_exact(n).map_err(|_| "there isn't enough memory")?;
        Ok(b)
    }
}
/// One font. `id` is never used twice, not even for the same file read again: letters that were drawn are kept by it. 0 is AXIOM's own lettering.
pub struct File { pub id: u32, pub about: Arc<About>, bytes: Option<Arc<Bytes>> }
impl Drop for File { fn drop(&mut self) { if self.bytes.is_some() { OPEN.fetch_sub(1, Relaxed); } } }
impl File {
    fn new(about: Arc<About>, bytes: Arc<Bytes>) -> Result<Arc<File>, String> {
        if OPEN.fetch_update(Relaxed, Relaxed, |n| (n < FONTS).then_some(n + 1)).is_err() { return Err("too many fonts are in use".into()); }
        Ok(Arc::new(File { id: NEXT.fetch_add(1, Relaxed), about, bytes: Some(bytes) }))
    }
    /// Only what the file says about itself, for lists. Has no letters.
    pub fn unread(about: Arc<About>) -> Arc<File> { Arc::new(File { id: u32::MAX, about, bytes: None }) }
    pub fn data(&self) -> &[u8] { self.bytes.as_ref().map_or(&[], |b| &b.0) }
    /// The number of a letter. 0: the file doesn't have it.
    pub fn number(&self, c: char) -> usize { self.about.number(self.data(), c) }
    /// How wide letters are on the whole, in units.
    pub fn average(&self) -> i64 { match self.about.of_os2(2) { a @ 1.. => a, _ => self.about.room(self.data(), self.number('x')).0 } }
    /// How large letters are drawn that are `letters` high and `wide` across on the whole, or 0 for what goes with the height.
    pub fn size(&self, letters: i32, wide: i32, bold: bool, lean: bool) -> Size {
        let up = letters as i64 * 64;
        let across = match self.average() { a @ 1.. if wide != 0 => (wide as i64 * 64 * self.about.unit / a).clamp(1, up * 4), _ => up };
        Size { up, across, lean, bold: if bold { (letters / 24).max(1) } else { 0 } }
    }
    /// How high a line is, and its letters, for a height as Windows programs ask for it: the line's, or below 0 the letters'.
    pub fn heights(&self, asked: i32) -> (i32, i32) {
        let (unit, (a, d)) = (self.about.unit, self.about.reach());
        let line = |letters: i64| (((a + d) * letters + unit / 2) / unit).max(1);
        // The largest that fit.
        let letters = |high: i64| { let l = ((high * unit + (a + d) / 2) / (a + d)).clamp(1, LETTERS); if l > 1 && line(l) > high { l - 1 } else { l } };
        let l = if asked < 0 { (asked.unsigned_abs() as i64).min(LETTERS) } else { letters(if asked == 0 { 20 } else { asked as i64 }.min(LINE)) };
        // The other way round first, so that whoever asks for a line gets that very line.
        if asked >= 0 && l > 1 && l < LETTERS { return (if asked == 0 { 20 } else { asked.min(LINE as i32) }, l as i32); }
        if line(l) <= LINE { (line(l) as i32, l as i32) } else { let l = letters(LINE); (line(l).min(LINE) as i32, l as i32) }
    }
    /// How far below the line's top letters stand.
    pub fn base(&self, letters: i32) -> i32 { ((self.about.reach().0 * letters as i64 + self.about.unit / 2) / self.about.unit).min(LINE) as i32 }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
fn say(p: &Path, why: &str) { if std::env::var_os("AXIOM_TRACE").is_some_and(|v| v != "calls") { eprintln!("[axiom] the font {} isn't used: {why}", p.display()); } }
/// Opens an ordinary file, and nothing that could keep a program waiting or never end.
fn open(p: &Path) -> Result<(fs::File, fs::Metadata), String> {
    let f = fs::OpenOptions::new().read(true).custom_flags(0o4000).open(p).map_err(|e| e.to_string())?;
    let m = f.metadata().map_err(|e| e.to_string())?;
    if !m.is_file() { return Err("it isn't an ordinary file".into()); }
    if m.len() > LARGEST as u64 { return Err("it is too large".into()); }
    Ok((f, m))
}
fn load(p: &Path) -> Result<Arc<Bytes>, String> {
    let (f, m) = open(p)?;
    let n = m.len() as usize;
    let mut b = Bytes::room(n)?;
    f.take(n as u64).read_to_end(&mut b.0).map_err(|e| e.to_string())?;
    if b.0.len() == n { Ok(Arc::new(b)) } else { Err("it is being changed".into()) }
}
fn describe(b: &[u8], n: usize) -> Result<About, &'static str> { truetype::describe(&|at, n| b.get(at..at.checked_add(n)?).map(|b| b.to_vec()), b.len(), n) }

/// A font in one of the two folders. Its file is only read when somebody wants it.
struct Found { path: PathBuf, n: usize, home: bool, about: Arc<About>, live: Mutex<Weak<File>> }
/// Those used last stay, because programs make the same font again and again.
static RECENT: Mutex<VecDeque<Arc<File>>> = Mutex::new(VecDeque::new());
impl Found {
    fn load(&self) -> Result<Arc<File>, String> {
        let live = lock(&self.live).upgrade();
        let f = match live {
            Some(f) => f,
            None => {
                let b = load(&self.path)?;
                if describe(&b.0, self.n).as_ref() != Ok(&*self.about) { return Err("it was changed since this program looked for fonts".into()); }
                let f = File::new(self.about.clone(), b)?;
                *lock(&self.live) = Arc::downgrade(&f);
                f
            }
        };
        let gone = { let mut r = lock(&RECENT); r.retain(|o| o.id != f.id); r.push_front(f.clone()); if r.len() > 4 { r.pop_back() } else { None } };
        drop(gone);
        Ok(f)
    }
}
/// Everything in the two folders. Looked for once in a program, when it first asks.
fn found() -> &'static [Found] {
    static ALL: OnceLock<Vec<Found>> = OnceLock::new();
    ALL.get_or_init(|| FOLDERS.iter().enumerate().flat_map(|(i, d)| look(Path::new(d), i == 0)).collect())
}
fn look(root: &Path, home: bool) -> Vec<Found> {
    let (mut folders, mut files, mut entries) = (vec![(root.to_path_buf(), 0)], vec![], 0);
    while let Some((d, deep)) = folders.pop() {
        let Ok(list) = fs::read_dir(&d) else { continue };
        for e in list.flatten() {
            entries += 1;
            if entries > ENTRIES { break; }
            let (name, Ok(kind)) = (e.file_name(), e.file_type()) else { continue };
            if name.as_bytes().starts_with(b".") { continue; }
            if kind.is_dir() { if deep < DEEP { folders.push((e.path(), deep + 1)); } } else if [&b".ttf"[..], b".ttc", b".otf"].iter().any(|x| name.as_bytes().to_ascii_lowercase().ends_with(x)) { files.push(e.path()); }
        }
    }
    files.sort();
    let (mut seen, mut all) = (HashSet::new(), vec![]);
    for path in files.into_iter().take(FILES) {
        let (f, m) = match open(&path) { Ok(f) => f, Err(e) => { say(&path, &e); continue; } };
        if !seen.insert((m.dev(), m.ino())) { continue; }
        let size = m.len() as usize;
        let read = |at: usize, n: usize| { if at.checked_add(n)? > size { return None; } let mut b = vec![0; n]; f.read_exact_at(&mut b, at as u64).ok()?; Some(b) };
        match truetype::fonts(&read) {
            Ok(k) => for n in 0..k { match truetype::describe(&read, size, n) { Ok(a) => all.push(Found { path: path.clone(), n, home, about: Arc::new(a), live: Mutex::default() }), Err(e) => say(&path, e) } },
            Err(e) => say(&path, e),
        }
    }
    all
}

/// What a program added itself: by a path and Windows' flags, or from its memory, under a number.
#[derive(PartialEq)] pub enum How { Path(String, u32), Memory(usize) }
struct Added { how: How, files: Vec<Arc<File>>, times: u32 }
static ADDED: Mutex<Vec<Added>> = Mutex::new(Vec::new());
fn take_in(how: How, b: Arc<Bytes>) -> Result<usize, String> {
    let all = truetype::fonts(&|at, n| b.0.get(at..at.checked_add(n)?).map(|b| b.to_vec()))?;
    let (mut files, mut why) = (vec![], String::new());
    for n in 0..all { match describe(&b.0, n).map_err(String::from).and_then(|a| File::new(Arc::new(a), b.clone())) { Ok(f) => files.push(f), Err(e) => why = e } }
    if files.is_empty() { return Err(why); }
    let n = files.len();
    lock(&ADDED).push(Added { how, files, times: 1 });
    Ok(n)
}
/// Adds the fonts in a file for this program alone. How many there are; 0: none that can be used.
pub fn add(path: &str, flags: u32) -> usize {
    let how = How::Path(path.into(), flags);
    if let Some(a) = lock(&ADDED).iter_mut().find(|a| a.how == how) { a.times = a.times.saturating_add(1); return a.files.len(); }
    load(Path::new(path)).and_then(|b| take_in(how, b)).unwrap_or_else(|e| { say(Path::new(path), &e); 0 })
}
/// The same with bytes, which are copied.
pub fn add_bytes(b: &[u8], number: usize) -> usize {
    Bytes::room(b.len()).and_then(|mut to| { to.0.extend_from_slice(b); take_in(How::Memory(number), Arc::new(to)) }).unwrap_or_else(|e| { say(Path::new("in its memory"), &e); 0 })
}
/// Whoever uses one goes on with it.
pub fn remove(how: &How) -> bool {
    let mut all = lock(&ADDED);
    let Some(i) = all.iter().position(|a| a.how == *how) else { return false };
    all[i].times -= 1;
    let gone = if all[i].times == 0 { Some(all.remove(i)) } else { None };
    drop(all);
    drop(gone);
    true
}

/// Which of these fonts goes best with a name: by the family's name, then by the full one; in a family by slant, then by weight.
fn pick<'a>(all: impl Iterator<Item = &'a About> + Clone, name: &str, weight: i32, slanted: bool) -> Option<usize> {
    [false, true].into_iter().find_map(|full| all.clone().enumerate().filter(|(_, a)| if full { &a.fulls } else { &a.families }.iter().any(|n| n == name)).min_by_key(|(i, a)| (a.slanted != slanted, a.weight.abs_diff(weight), *i)).map(|(i, _)| i))
}
/// The font that a program means. None: no file has that name, or none that can be read.
pub fn find(name: &str, weight: i32, slanted: bool) -> Option<Arc<File>> {
    // Letters for upright columns are the ordinary ones.
    let name = truetype::key(name.strip_prefix('@').unwrap_or(name));
    if name.is_empty() { return None; }
    let own: Vec<Arc<File>> = lock(&ADDED).iter().flat_map(|a| a.files.iter().cloned()).collect();
    if let Some(i) = pick(own.iter().map(|f| &*f.about), &name, weight, slanted) { return Some(own[i].clone()); }
    for home in [true, false] {
        let mut all: Vec<&Found> = found().iter().filter(|f| f.home == home).collect();
        while let Some(i) = pick(all.iter().map(|f| &*f.about), &name, weight, slanted) {
            match all.remove(i) { f => match f.load() { Ok(f) => return Some(f), Err(e) => say(&f.path, &e) } }
        }
    }
    None
}
/// All fonts that a program may be told of, its own first.
pub fn list() -> Vec<Arc<About>> {
    let own: Vec<_> = lock(&ADDED).iter().filter(|a| matches!(a.how, How::Path(_, flags) if flags & 0x20 == 0)).flat_map(|a| a.files.iter().map(|f| f.about.clone())).collect();
    own.into_iter().chain(found().iter().map(|f| f.about.clone())).collect()
}
