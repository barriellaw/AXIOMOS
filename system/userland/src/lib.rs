//! Shared by AXIOM's programs: talking to the kernel directly, and the console's modes.
extern crate alloc;
use std::arch::asm;

#[path = "../../font/draw.rs"]
pub mod draw;
#[path = "../../apps.rs"]
pub mod apps;
pub mod begin;
pub mod kit;
pub mod picture;
pub mod squeeze;
#[path = "../../font/truetype.rs"]
pub mod truetype;
pub mod text;
pub mod typefaces;
#[path = "../../keys.rs"]
pub mod keys;
#[path = "../../zone.rs"]
pub mod zone;

const PLACE: &str = "/etc/localtime";
/// The rules that clocks here follow, to be given to `zone`. Empty, which is UTC, when there are none. An error: they can't be read just now.
pub fn place() -> std::io::Result<Vec<u8>> {
    use std::{io::Read, os::unix::fs::OpenOptionsExt};
    // Without waiting: somebody may have put a pipe there.
    let f = match std::fs::OpenOptions::new().read(true).custom_flags(0o4000).open(PLACE) {
        // Nothing there, or a link that leads nowhere: UTC, as for other programs.
        Err(e) if matches!(e.raw_os_error(), Some(2 | 20 | 40)) => return Ok(vec![]),
        f => f?,
    };
    const MOST: u64 = 64 << 10;
    if !f.metadata()?.is_file() || f.metadata()?.len() > MOST { return Ok(vec![]); }
    let mut b = vec![];
    f.take(MOST).read_to_end(&mut b)?;
    Ok(b)
}
/// Which file `place` would read. Another answer means that clocks may follow other rules now.
pub fn place_seen() -> Option<[i64; 4]> { use std::os::unix::fs::MetadataExt; std::fs::metadata(PLACE).ok().map(|m| [m.ino() as i64, m.mtime(), m.mtime_nsec(), m.len() as i64]) }
/// The same for a program that asks often: it looks again after a second.
pub fn here() -> std::sync::Arc<Vec<u8>> {
    use std::{sync::{Arc, LazyLock, Mutex}, time::{Duration, Instant}};
    struct Here { asked: Option<Instant>, seen: Option<[i64; 4]>, rules: Arc<Vec<u8>> }
    static HERE: LazyLock<Mutex<Here>> = LazyLock::new(|| Mutex::new(Here { asked: None, seen: None, rules: Arc::default() }));
    let mut h = HERE.lock().unwrap();
    if h.asked.is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) {
        let seen = place_seen();
        if (h.asked.is_none() || seen != h.seen) && let Ok(b) = place() { (h.seen, h.rules) = (seen, b.into()); }
        h.asked = Some(Instant::now());
    }
    h.rules.clone()
}
/// How many seconds clocks here are ahead of UTC at a moment.
pub fn ahead(unix_seconds: i64) -> i64 { zone::offset(&here(), unix_seconds) as i64 }

pub fn syscall(n: u64, a: [u64; 6]) -> i64 {
    let r;
    unsafe { asm!("syscall", inlateout("rax") n as i64 => r, in("rdi") a[0], in("rsi") a[1], in("rdx") a[2], in("r10") a[3], in("r8") a[4], in("r9") a[5], lateout("rcx") _, lateout("r11") _) };
    r
}
pub const WIN_CREATE: u64 = 0xA000;
pub const WIN_SIZE: u64 = 0xA009;
pub const TIME_PAGE: u64 = 0xA00A;
pub const WIN_PAINT: u64 = 0xA001;
pub const WIN_EVENT: u64 = 0xA002;
pub const WIN_CLOSE: u64 = 0xA003;
pub const WIN_TITLE: u64 = 0xA004;
pub const EXPLAIN: u64 = 0xA005;
pub const POWER: u64 = 0xA006;
pub const MESSAGE: u64 = 0xA007;
pub const SCREEN: u64 = 0xA008;
pub const CLIP_SET: u64 = 0xA00B;
pub const CLIP_GET: u64 = 0xA00C;
pub const PICK_FILE: u64 = 0xA00D;
/// 0: read the settings again, now. 1: the number of the keyboard layout in use, a place in `keys::NAMES`.
pub const SETTINGS: u64 = 0xA00E;
/// Gives a file that can be read exactly when `WIN_EVENT` has something, to be waited for together with others.
pub const WIN_WAIT: u64 = 0xA00F;
/// For which program a window is that this one made (46).
pub const WIN_FOR: u64 = 0xA029;
/// Brings a window of this program to the front.
pub const WIN_RAISE: u64 = 0xA02A;

pub fn cstr(s: impl AsRef<[u8]>) -> Vec<u8> { s.as_ref().iter().copied().filter(|b| *b != 0).chain([0]).collect() }
/// What a translator was started with: its program and the words for it. Those programs know names only as text. Bytes that are none would
/// all look the same to them, and so would two files: the second would be written over the first. So they get none, not in the folder they start in either.
pub fn words(kind: &str) -> Result<Vec<String>, String> {
    let all: Vec<_> = std::env::args_os().skip(1).collect();
    let whole = all.first().and_then(|p| std::fs::canonicalize(p).ok());
    let places = [whole.map(Into::into), std::env::current_dir().ok().map(Into::into)];
    if let Some(odd) = places[..1].iter().flatten().chain(&all).chain(places[1..].iter().flatten()).find(|a: &&std::ffi::OsString| a.to_str().is_none()) {
        return Err(format!("{}: part of this isn't text, so a {kind} program could take it for another file. Give it another name first.", odd.to_string_lossy()));
    }
    Ok(all.into_iter().filter_map(|a| a.into_string().ok()).collect())
}
/// Goes into a folder for such a program. The way there may be text and the folder not: every whole path it is told from then on would lead elsewhere.
pub fn enter(p: impl AsRef<std::path::Path>) -> std::io::Result<()> {
    let p = std::fs::canonicalize(p)?;
    if p.to_str().is_none() { return Err(std::io::Error::from_raw_os_error(84)); }
    std::env::set_current_dir(p)
}
/// A folder as such a program sees it: a name that is no text gets U+FFFD in it, and there is no file to open under that. If another file really is called
/// so, whatever its capitals, only that one is shown. Otherwise the program would delete it, or write over it, and mean the first.
pub fn listed(d: impl AsRef<std::path::Path>) -> std::io::Result<Vec<(String, std::fs::DirEntry)>> {
    let all: Vec<_> = std::fs::read_dir(d)?.flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e)).collect();
    let text = |e: &std::fs::DirEntry| e.file_name().to_str().is_some();
    let real: std::collections::HashSet<String> = all.iter().filter(|(n, e)| n.contains('\u{FFFD}') && text(e)).map(|(n, _)| n.to_lowercase()).collect();
    Ok(all.into_iter().filter(|(n, e)| text(e) || !real.contains(&n.to_lowercase())).collect())
}
/// Whether two names lead to one file: spelled in two ways, or one of them a link. `fs::copy` empties the place it writes to before it reads, so ask this first.
pub fn same_file(a: impl AsRef<std::path::Path>, b: impl AsRef<std::path::Path>) -> bool {
    use std::os::unix::fs::MetadataExt;
    let of = |p: &std::path::Path| std::fs::metadata(p).ok().filter(|m| m.is_file()).map(|m| (m.dev(), m.ino()));
    of(a.as_ref()).is_some_and(|x| of(b.as_ref()) == Some(x))
}
/// Makes this program, and whatever it becomes, somebody who isn't the administrator: user 1000 in a user room of its own (46). That protects nothing, and goes with 50. In a room like this already, there is nothing to do.
pub fn become_person() -> std::io::Result<()> {
    const NEW_USERS: u64 = 0x1000_0000;
    if syscall(102, [0; 6]) != 0 { return Ok(()); }
    let r = syscall(272, [NEW_USERS, 0, 0, 0, 0, 0]);
    if r < 0 { return Err(std::io::Error::from_raw_os_error(-r as i32)); }
    // In this order: the group's name is taken only from someone who can't change groups any more.
    for (file, text) in [("setgroups", "deny"), ("gid_map", "1000 0 1"), ("uid_map", "1000 0 1")] { std::fs::write(std::path::Path::new("/proc/self").join(file), text)?; }
    Ok(())
}
/// Why AXIOM can't run a file, or nothing if it can.
pub fn explain(path: impl AsRef<[u8]>) -> Option<String> {
    let (p, mut b) = ([path.as_ref(), &[0]].concat(), vec![0u8; 600]);
    let n = syscall(EXPLAIN, [p.as_ptr() as u64, b.as_mut_ptr() as u64, 600, 0, 0, 0]);
    (n > 0).then(|| String::from_utf8_lossy(&b[..n as usize]).into_owned())
}
/// Puts a text on the clipboard that all programs share, and says how often that changed by then. After an error the old one is still there.
pub fn clip_set(text: &str) -> std::io::Result<u64> {
    match syscall(CLIP_SET, [text.as_ptr() as u64, text.len() as u64, 0, 0, 0, 0]) { n if n < 0 => Err(std::io::Error::from_raw_os_error(-n as i32)), n => Ok(n as u64) }
}
/// What is on the clipboard, and the same count.
pub fn clip_get() -> std::io::Result<(String, u64)> {
    let (mut b, mut count) = (Vec::new(), 0u64);
    // Another program may copy something longer in between.
    loop {
        let n = syscall(CLIP_GET, [b.as_mut_ptr() as u64, b.len() as u64, &mut count as *mut u64 as u64, 0, 0, 0]);
        if n < 0 { return Err(std::io::Error::from_raw_os_error(-n as i32)); }
        let whole = n as usize <= b.len();
        b.resize(n as usize, 0);
        if whole { return Ok((String::from_utf8_lossy(&b).into_owned(), count)); }
    }
}
/// Lets the person choose a file to open, or a place to save, and waits for that. None: they don't want to. `loose`: capitals in a name don't matter.
/// `ending`: what a new name without one gets. Whether a file may be replaced was asked already.
pub fn pick_file(save: bool, title: impl AsRef<[u8]>, folder: impl AsRef<[u8]>, name: impl AsRef<[u8]>, ending: impl AsRef<[u8]>, loose: bool) -> std::io::Result<Option<std::path::PathBuf>> {
    let (words, mut b) = ([title.as_ref(), folder.as_ref(), name.as_ref(), ending.as_ref()].map(cstr), vec![0u8; 4096]);
    let at = |i: usize| if words[i].len() > 1 { words[i].as_ptr() as u64 } else { 0 };
    let ask = [at(0), at(1), at(2), at(3), loose as u64, 0];
    match syscall(PICK_FILE, [save as u64, ask.as_ptr() as u64, b.as_mut_ptr() as u64, b.len() as u64, 0, 0]) {
        n if n < 0 => Err(std::io::Error::from_raw_os_error(-n as i32)),
        0 => Ok(None),
        n => { b.truncate(n as usize); Ok(Some(<std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(b).into())) }
    }
}
/// Shows a message, and doesn't wait until somebody has read it.
pub fn tell(title: impl AsRef<[u8]>, text: impl AsRef<[u8]>) -> std::io::Result<()> {
    match syscall(MESSAGE, [cstr(title).as_ptr() as u64, cstr(text).as_ptr() as u64, 0, 0, 0, 0]) { 0 => Ok(()), n => Err(std::io::Error::from_raw_os_error(-n as i32)) }
}
pub fn message(title: &str, text: &str) -> bool { tell(title, text).is_ok() }

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Termios { pub i: u32, pub o: u32, pub c: u32, pub l: u32, pub line: u8, pub cc: [u8; 19] }
pub fn console_mode() -> Option<Termios> { let mut t = Termios::default(); (syscall(16, [0, 0x5401, &mut t as *mut _ as u64, 0, 0, 0]) == 0).then_some(t) }
pub fn set_console(t: &Termios) { syscall(16, [0, 0x5402, t as *const _ as u64, 0, 0, 0]); }
/// Keys arrive one at a time, unechoed. Returns the previous mode.
pub fn raw_console(signals: bool) -> Option<Termios> {
    let old = console_mode()?;
    let mut t = old;
    t.l &= !(2 | 8 | if signals { 0 } else { 1 });
    t.i &= !0x100;
    t.cc[6] = 1;
    t.cc[5] = 0;
    set_console(&t);
    Some(old)
}
pub fn console_size() -> (u16, u16) { let mut w = [0u16; 4]; if syscall(16, [1, 0x5413, w.as_mut_ptr() as u64, 0, 0, 0]) == 0 && w[1] > 0 { (w[1], w[0]) } else { (80, 25) } }
