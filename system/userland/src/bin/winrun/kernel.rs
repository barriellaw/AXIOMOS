//! AXIOM's versions of the Windows system functions (kernel32, ntdll, advapi32 and friends).
use crate::{EXE, MODULES, api, base::*, crt, fmt, function, module, net, pe, tls_callbacks};
use std::{collections::HashMap, fs::{self, File, OpenOptions}, io::{self, Write}, os::{fd::{AsRawFd, FromRawFd}, unix::{fs::MetadataExt, process::{CommandExt, ExitStatusExt}}},
    sync::{Arc, Condvar, LazyLock, Mutex, atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicUsize, Ordering::SeqCst}}, time::{Duration, Instant}};
use userland::{console_mode, console_size, raw_console, set_console, syscall};

// ---- things a program holds by handle ----
/// Finished work waiting to be picked up: a key, an address and a size.
type Done = (usize, usize, u32);
pub enum Obj {
    File { f: File, path: String, overlapped: bool },
    Find(Mutex<Vec<(String, fs::Metadata)>>),
    Event { on: AtomicBool, manual: bool },
    Mutex(Mutex<(u32, u32)>),
    Semaphore(Mutex<(i32, i32)>),
    Timer(Mutex<Option<Instant>>),
    Port(Mutex<std::collections::VecDeque<Done>>),
    Thread { code: Arc<Mutex<Option<u32>>>, id: AtomicU32 },
    Process { child: Mutex<std::process::Child>, code: Mutex<Option<u32>>, id: u32 },
    Map { f: Option<File>, size: usize },
}
type H = usize;
static HANDLES: LazyLock<Mutex<(usize, HashMap<H, Arc<Obj>>)>> = LazyLock::new(|| Mutex::new((0x40, HashMap::new())));
const BAD: H = usize::MAX;
const ME: H = usize::MAX; // "this process"
const MY_THREAD: H = usize::MAX - 1;
fn add(o: Obj) -> H { add_arc(Arc::new(o)) }
fn add_arc(o: Arc<Obj>) -> H { let mut h = HANDLES.lock().unwrap(); h.0 += 4; let n = h.0; h.1.insert(n, o); n }
pub fn obj(h: H) -> Option<Arc<Obj>> { let r = HANDLES.lock().unwrap().1.get(&h).cloned(); if r.is_none() { set_error(6); } r }
pub fn fd(h: H) -> Option<i32> { match &*obj(h)? { Obj::File { f, .. } => Some(f.as_raw_fd()), _ => { set_error(6); None } } }
pub fn handle_for_fd(n: i32) -> H { add(Obj::File { f: unsafe { File::from_raw_fd(n) }, path: String::new(), overlapped: false }) }
/// Works on the file behind a descriptor without taking ownership of it.
fn borrow(n: i32) -> std::mem::ManuallyDrop<File> { std::mem::ManuallyDrop::new(unsafe { File::from_raw_fd(n) }) }
static STD: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];

/// Everyone waiting for anything waits here; every change wakes them to look again.
static CHANGED: (Mutex<()>, Condvar) = (Mutex::new(()), Condvar::new());
pub fn changed() { let _g = CHANGED.0.lock().unwrap(); CHANGED.1.notify_all(); }
fn take(o: &Obj, peek: bool) -> bool {
    match o {
        Obj::Event { on, manual } => if *manual || peek { on.load(SeqCst) } else { on.swap(false, SeqCst) },
        Obj::Mutex(m) => { let me = tid(); let mut m = m.lock().unwrap(); if m.0 == 0 || m.0 == me { if !peek { *m = (me, m.1 + 1); } true } else { false } }
        Obj::Port(q) => !q.lock().unwrap().is_empty(),
        Obj::Semaphore(s) => { let mut s = s.lock().unwrap(); if s.0 > 0 { if !peek { s.0 -= 1; } true } else { false } }
        Obj::Timer(t) => t.lock().unwrap().is_some_and(|t| Instant::now() >= t),
        Obj::Thread { code, .. } => code.lock().unwrap().is_some(),
        Obj::Process { child, code, .. } => { let mut c = code.lock().unwrap(); if c.is_none() && let Ok(Some(s)) = child.lock().unwrap().try_wait() { *c = Some(s.code().unwrap_or(128 + s.signal().unwrap_or(0)) as u32); } c.is_some() }
        _ => true,
    }
}
fn tid() -> u32 { unsafe { rd::<u32>(teb() + 0x48) } }
fn wait(hs: &[H], all: bool, ms: u32) -> u32 {
    let mut objs = Vec::new();
    for h in hs { if *h >= MY_THREAD { return 258; } match obj(*h) { Some(o) => objs.push(o), None => return u32::MAX } }
    let end = (ms != u32::MAX).then(|| Instant::now() + Duration::from_millis(ms as u64));
    // Children and timers announce nothing, so those are looked at every few moments.
    let poll = objs.iter().any(|o| matches!(**o, Obj::Process { .. } | Obj::Timer(_)));
    let mut g = CHANGED.0.lock().unwrap();
    let mut answered = false;
    loop {
        // Sockets announce nothing either, but it can be seen when they have news.
        let sockets = net::watched(&objs);
        // An answer that isn't news comes at once, and would come again and again.
        // Whoever has to do something about it needs the lock.
        if sockets && !net::look() && answered { drop(g); std::thread::sleep(Duration::from_millis(1)); g = CHANGED.0.lock().unwrap(); }
        if all { if objs.iter().all(|o| take(o, true)) { for o in &objs { take(o, false); } return 0; } }
        else if let Some(i) = objs.iter().position(|o| take(o, false)) { return i as u32; }
        let left = end.map(|e| e.saturating_duration_since(Instant::now()));
        if left == Some(Duration::ZERO) { return 258; }
        if sockets {
            drop(g);
            answered = net::doze(left.unwrap_or(Duration::MAX).min(Duration::from_millis(3)));
            g = CHANGED.0.lock().unwrap();
            continue;
        }
        let nap = if poll { Some(left.unwrap_or(Duration::MAX).min(Duration::from_millis(3))) } else { left };
        g = match nap { Some(d) => CHANGED.1.wait_timeout(g, d).unwrap().0, None => CHANGED.1.wait(g).unwrap() };
    }
}

// ---- start-up ----
static LINE: std::sync::OnceLock<(Vec<u8>, Vec<u16>)> = std::sync::OnceLock::new();
static IMAGE: AtomicUsize = AtomicUsize::new(0);
pub fn image() -> usize { IMAGE.load(SeqCst) }
pub fn set_image(b: usize) { IMAGE.store(b, SeqCst); unsafe { wr(peb() + 0x10, b) } }
pub static ARGS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
pub fn start(args: &[String]) {
    // A page at a fixed address where Windows keeps the time and its version.
    unsafe {
        const PAGE: usize = 0x7FFE_0000;
        if mmap(PAGE, 4096, 3, 0x10_0022, -1, 0) == PAGE {
            (wr(PAGE + 4, 0x0FA0_0000u32), wr(PAGE + 0x260, 19045u32), wr(PAGE + 0x26C, [10u32, 0]));
            for (i, c) in wide("C:\\Windows").iter().enumerate() { wr(PAGE + 0x30 + i * 2, *c); }
            syscall(userland::TIME_PAGE, [0; 6]);
        }
    }
    // Windows passes one long line, so words are quoted by its rules.
    let quote = |a: &str| {
        if !a.is_empty() && !a.contains([' ', '\t', '"']) { return a.to_string(); }
        let (mut o, mut b) = ("\"".to_string(), 0);
        for c in a.chars() { if c == '\\' { b += 1; } else { if c == '"' { o.extend(std::iter::repeat_n('\\', b + 1)); } b = 0; } o.push(c); }
        o.extend(std::iter::repeat_n('\\', b));
        o + "\""
    };
    let mut v = vec![windows_path(&args[0])];
    v.extend(args[1..].iter().cloned());
    let l = v.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" ");
    let _ = LINE.set((l.bytes().chain([0]).collect(), wide(&l)));
    let _ = ARGS.set(v);
    for (i, s) in STD.iter().enumerate() { s.store(handle_for_fd(i as i32), SeqCst); }
}
pub fn split_line(l: &str) -> Vec<String> {
    let c: Vec<char> = l.chars().collect();
    let (mut v, mut i) = (Vec::new(), 0);
    loop {
        while i < c.len() && (c[i] == ' ' || c[i] == '\t') { i += 1; }
        if i >= c.len() { return v; }
        let (mut s, mut q) = (String::new(), false);
        while i < c.len() && (q || (c[i] != ' ' && c[i] != '\t')) {
            let mut b = 0;
            while i < c.len() && c[i] == '\\' { b += 1; i += 1; }
            if i < c.len() && c[i] == '"' { s.extend(std::iter::repeat_n('\\', b / 2)); if b % 2 == 1 { s.push('"'); } else { q = !q; } i += 1; }
            else { s.extend(std::iter::repeat_n('\\', b)); if b == 0 { s.push(c[i]); i += 1; } }
        }
        v.push(s);
    }
}
/// The folders in PATH. One whose name is no text would lead to another folder, so it is left out, and only it.
fn path_folders() -> Vec<String> { std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).filter_map(|p| p.into_os_string().into_string().ok()).collect() }
/// A value that is no text gets U+FFFD in it. It must not count as missing: a program would take `%PLACE%\old` for another folder.
pub fn environment() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::env::vars_os().map(|(k, x)| if k == "PATH" { ("PATH".into(), path_folders().iter().map(|p| windows_path(p)).collect::<Vec<_>>().join(";")) } else { (k.to_string_lossy().into_owned(), x.to_string_lossy().into_owned()) }).collect();
    let home = windows_path(&std::env::var_os("HOME").map_or("/home".into(), |h| h.to_string_lossy().into_owned()));
    for (k, x) in [("USERPROFILE", home.as_str()), ("APPDATA", home.as_str()), ("LOCALAPPDATA", home.as_str()), ("TEMP", "C:\\tmp"), ("TMP", "C:\\tmp"), ("SystemRoot", "C:\\Windows"), ("windir", "C:\\Windows"), ("SystemDrive", "C:"), ("OS", "Windows_NT"), ("PATHEXT", ".COM;.EXE"), ("USERNAME", "axiom"), ("COMPUTERNAME", "AXIOM"), ("NUMBER_OF_PROCESSORS", "1"), ("PROCESSOR_ARCHITECTURE", "AMD64")] {
        if !v.iter().any(|(n, _)| n.eq_ignore_ascii_case(k)) { v.push((k.into(), x.into())); }
    }
    v
}
fn variable(n: &str) -> Option<String> { environment().into_iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|x| x.1) }

// ---- memory: every block remembers its size just before it ----
pub unsafe fn alloc(n: usize, zero: bool) -> usize {
    let Some(t) = n.checked_add(16) else { return 0 };
    unsafe { let p = if zero { libc::calloc(1, t) } else { libc::malloc(t) } as usize; if p == 0 { return 0; } wr(p, n); p + 16 }
}
pub unsafe fn size_of_block(p: usize) -> usize { if p == 0 { 0 } else { unsafe { rd(p - 16) } } }
pub unsafe fn release(p: usize) { if p != 0 { unsafe { libc::free((p - 16) as _) } } }
pub unsafe fn resize(p: usize, n: usize, zero: bool) -> usize {
    if p == 0 { return unsafe { alloc(n, zero) }; }
    unsafe {
        let old = size_of_block(p);
        let q = libc::realloc((p - 16) as _, n + 16) as usize;
        if q == 0 { return 0; }
        if zero && n > old { std::ptr::write_bytes((q + 16 + old) as *mut u8, 0, n - old); }
        wr(q, n);
        q + 16
    }
}
static REGIONS: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());
fn protection(p: u32) -> i32 { match p & 0xFF { 1 => 0, 2 => 1, 4 | 8 => 3, 0x10 => 4, 0x20 => 5, _ => 7 } }
/// The kernel's own list of what is where: start, end, access.
fn maps() -> Vec<(usize, usize, u32)> {
    fs::read_to_string("/proc/self/maps").unwrap_or_default().lines().filter_map(|l| {
        let (r, x) = l.split_once(' ')?;
        let (a, b) = r.split_once('-')?;
        Some((usize::from_str_radix(a, 16).ok()?, usize::from_str_radix(b, 16).ok()?, match &x[..3] { "---" => 1, "r--" => 2, "rw-" => 4, "r-x" => 0x20, "--x" => 0x10, _ => 0x40 }))
    }).collect()
}

// ---- files ----
fn file_time(s: i64, ns: i64) -> u64 { ((s + 11_644_473_600) * 10_000_000 + ns / 100) as u64 }
pub fn now() -> u64 { let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap(); file_time(t.as_secs() as i64, t.subsec_nanos() as i64) }
fn attributes(m: &fs::Metadata) -> u32 { if m.is_dir() { 0x10 } else if m.file_type().is_symlink() { 0x400 } else { 0x80 } }
fn open(path: &str, access: u32, how: u32, flags: u32) -> H {
    let p = path_in(path);
    let write = access & 0x4000_0002 != 0 || access & 0x1000_0000 != 0;
    let append = access & 4 != 0 && access & 0x4000_0002 == 0;
    let there = fs::metadata(&p);
    if there.is_err() && let Err(e) = fs::metadata(p.rsplit_once('/').map_or(".", |d| if d.0.is_empty() { "/" } else { d.0 })) { set_error(if e.raw_os_error() == Some(36) { 206 } else { 3 }); return BAD; }
    if there.as_ref().is_ok_and(|m| m.is_dir()) && flags & 0x0200_0000 == 0 { set_error(5); return BAD; }
    let mut o = OpenOptions::new();
    o.read(access & 0x9000_0000 != 0 || !(write || append)).write(write).append(append);
    let empty = |o: &mut OpenOptions| if !write { o.read(true).write(true); };
    match how { 1 => { empty(&mut o); o.create_new(true); } 2 => { empty(&mut o); o.create(true).truncate(true); } 4 => { if there.is_err() { empty(&mut o); o.create(true); } } 5 => { empty(&mut o); o.truncate(true); } _ => {} }
    match o.open(&p) {
        Ok(f) => { set_error(if there.is_ok() && matches!(how, 2 | 4) { 183 } else { 0 }); add(Obj::File { f, path: absolute(&p), overlapped: flags & 0x4000_0000 != 0 }) }
        Err(e) => { set_error(if how == 1 && e.raw_os_error() == Some(17) { 80 } else { win_error(&e) }); BAD }
    }
}
/// For reading lines from the console. There Control+Z means the end of what is typed, as in Windows; elsewhere it stops the program.
pub fn asking<T>(d: i32, f: impl FnOnce() -> T) -> T {
    let Some(old) = console_mode().filter(|m| d == 0 && m.l & 3 == 3 && ASKING.load(SeqCst).is_null()) else { return f() };
    static ONCE: std::sync::Once = std::sync::Once::new();
    // Also when the program ends meanwhile, by itself or by Control+C.
    ONCE.call_once(|| unsafe { atexit(put_back); for s in [1, 2, 3, 15] { let was = signal(s, put_back_and_end as *const () as usize); if was != 0 { signal(s, was); } } });
    let mut t = old;
    (t.cc[10], t.cc[4]) = (0, 26);
    ASKING.store(Box::into_raw(Box::new(old)), SeqCst);
    set_console(&t);
    let r = f();
    let kept = ASKING.swap(std::ptr::null_mut(), SeqCst);
    restore(kept);
    if !kept.is_null() { drop(unsafe { Box::from_raw(kept) }); }
    r
}
/// How the console was before `asking` changed it.
static ASKING: AtomicPtr<userland::Termios> = AtomicPtr::new(std::ptr::null_mut());
unsafe extern "C" { fn atexit(f: extern "C" fn()) -> i32; fn signal(n: i32, f: usize) -> usize; fn raise(n: i32) -> i32; }
/// Whoever isn't in front leaves the terminal to the one who is. Runs in signal handlers too, so it neither takes memory nor gives any back.
fn restore(old: *mut userland::Termios) {
    let mut front = 0i32;
    if old.is_null() || syscall(16, [0, 0x540F, &raw mut front as u64, 0, 0, 0]) == 0 && front != syscall(111, [0; 6]) as i32 { return; }
    set_console(unsafe { &*old });
}
extern "C" fn put_back() { restore(ASKING.swap(std::ptr::null_mut(), SeqCst)); }
extern "C" fn put_back_and_end(s: i32) { put_back(); unsafe { signal(s, 0); raise(s); } }
unsafe fn read(h: H, b: *mut u8, n: u32, got: *mut u32, ov: usize) -> i32 {
    unsafe {
        give(got, 0);
        let Some(d) = fd(h) else { return 0 };
        let r = if ov != 0 && fs_seekable(d) { syscall(17, [d as u64, b as u64, n as u64, rd::<u64>(ov + 16), 0, 0]) } else { asking(d, || retry(|| syscall(0, [d as u64, b as u64, n as u64, 0, 0, 0]))) };
        done(r, got, ov, n)
    }
}
unsafe fn write(h: H, b: *const u8, n: u32, got: *mut u32, ov: usize) -> i32 {
    unsafe {
        give(got, 0);
        let Some(d) = fd(h) else { return 0 };
        let r = if ov != 0 && fs_seekable(d) { syscall(18, [d as u64, b as u64, n as u64, rd::<u64>(ov + 16), 0, 0]) } else { retry(|| syscall(1, [d as u64, b as u64, n as u64, 0, 0, 0])) };
        done(r, got, ov, 0)
    }
}
fn retry(f: impl Fn() -> i64) -> i64 { loop { let r = f(); if r != -4 { return r; } } }
fn fs_seekable(d: i32) -> bool { syscall(8, [d as u64, 0, 1, 0, 0, 0]) >= 0 }
unsafe fn done(r: i64, got: *mut u32, ov: usize, wanted: u32) -> i32 {
    unsafe {
        if r < 0 { set_error(win_error(&std::io::Error::from_raw_os_error(-r as i32))); return 0; }
        give(got, r as u32);
        if ov != 0 { wr(ov, 0usize); wr(ov + 8, r as usize); if rd::<usize>(ov + 24) != 0 { SetEvent(rd::<usize>(ov + 24) & !1); } if r == 0 && wanted > 0 { set_error(38); return 0; } }
        1
    }
}
unsafe fn find_data(p: usize, name: &str, m: &fs::Metadata, wide_text: bool) {
    unsafe {
        std::ptr::write_bytes(p as *mut u8, 0, if wide_text { 592 } else { 320 });
        let t = file_time(m.mtime(), m.mtime_nsec());
        (wr(p, attributes(m)), wr(p + 4, t), wr(p + 12, t), wr(p + 20, t), wr(p + 28, (m.len() >> 32) as u32), wr(p + 32, m.len() as u32));
        if wide_text { out_w(name, (p + 44) as _, 260); } else { out_a(name, (p + 44) as _, 260); }
    }
}
fn like(p: &[char], s: &[char]) -> bool {
    match p.first() { None => s.is_empty(), Some('*') => (0..=s.len()).any(|k| like(&p[1..], &s[k..])), Some('?') => !s.is_empty() && like(&p[1..], &s[1..]), Some(c) => s.first().is_some_and(|d| d.to_lowercase().eq(c.to_lowercase())) && like(&p[1..], &s[1..]) }
}
unsafe fn find_first(pat: &str, out: usize, w: bool) -> H {
    let u = unix_path(pat);
    let (d, p) = u.rsplit_once('/').map_or((".", u.as_str()), |(d, p)| (if d.is_empty() { "/" } else { d }, p));
    let Some(dir) = real_case(d) else { set_error(3); return BAD };
    let p: Vec<char> = if p == "*.*" { vec!['*'] } else { p.chars().collect() };
    let mut v: Vec<(String, fs::Metadata)> = Vec::new();
    let Ok(l) = userland::listed(&dir) else { set_error(3); return BAD };
    if absolute(&dir) != "/" { for n in [".", ".."] { if like(&p, &n.chars().collect::<Vec<_>>()) && let Ok(m) = fs::metadata(&dir) { v.push((n.into(), m)); } } }
    for (n, e) in l { if like(&p, &n.chars().collect::<Vec<_>>()) && let Ok(m) = e.metadata() { v.push((n, m)); } }
    if v.is_empty() { set_error(2); return BAD; }
    v.reverse();
    let (n, m) = v.pop().unwrap();
    unsafe { find_data(out, &n, &m, w) };
    add(Obj::Find(Mutex::new(v)))
}
unsafe fn find_next(h: H, out: usize, w: bool) -> i32 {
    let Some(o) = obj(h) else { return 0 };
    let Obj::Find(v) = &*o else { return 0 };
    match v.lock().unwrap().pop() { Some((n, m)) => { unsafe { find_data(out, &n, &m, w) }; 1 } None => { set_error(18); 0 } }
}
fn look(p: io::Result<String>) -> u32 { named(p.and_then(fs::metadata), u32::MAX, |m| attributes(&m)) }
/// Gives a file another name. Only with `over` may it take the place of another.
pub fn moved(a: io::Result<String>, b: io::Result<String>, over: bool) -> io::Result<()> {
    let (a, b) = (a?, b?);
    fs::symlink_metadata(&a)?;
    if !over && fs::metadata(&b).is_ok() { return Err(io::Error::from_raw_os_error(17)); }
    fs::rename(a, b)
}
fn copied(a: io::Result<String>, b: io::Result<String>, new: bool) -> i32 {
    named(a.and_then(|a| Ok((a, b?))), 0, |(a, b)| { if new && fs::metadata(&b).is_ok() { set_error(80); return 0; } if userland::same_file(&a, &b) { set_error(32); return 0; } ok(fs::copy(a, b)) })
}
fn message_text(n: u32) -> &'static str {
    match n { 0 => "The operation completed successfully.", 2 => "The system cannot find the file specified.", 3 => "The system cannot find the path specified.", 5 => "Access is denied.", 6 => "The handle is invalid.", 8 => "Not enough memory.", 32 => "The process cannot access the file because it is being used by another process.", 87 => "The parameter is incorrect.", 109 => "The pipe has been ended.", 112 => "There is not enough space on the disk.", 126 => "The specified module could not be found.", 127 => "The specified procedure could not be found.", 183 | 80 => "The file already exists.", 193 => "It is not a valid program.", _ => "The operation failed." }
}
unsafe fn create_process(app: &str, line: &str, flags: u32, env: Option<Vec<(String, String)>>, dir: &str, si: usize, pi: usize) -> i32 {
    let args = split_line(line);
    let name = if app.is_empty() { args.first().cloned().unwrap_or_default() } else { app.into() };
    let mut tries = vec![unix_path(&name), unix_path(&name) + ".exe"];
    if app.is_empty() && !name.contains(['\\', '/']) { for d in path_folders() { tries.push(format!("{d}/{name}")); tries.push(format!("{d}/{name}.exe")); } }
    let Some(p) = tries.iter().filter_map(|t| real_case(t)).find(|p| fs::metadata(p).is_ok_and(|m| m.is_file())) else { set_error(2); return 0 };
    let mut c = std::process::Command::new(absolute(&p));
    c.args(args.iter().skip(1));
    if !dir.is_empty() { c.current_dir(path_in(dir)); }
    if let Some(e) = env { c.env_clear().envs(e.into_iter().filter(|(k, _)| !k.is_empty()).map(|(k, v)| if k.eq_ignore_ascii_case("PATH") { ("PATH".into(), v.split(';').map(unix_path).collect::<Vec<_>>().join(":")) } else { (k, v) })); }
    unsafe {
        let mut keys = console_mode().is_some();
        if rd::<u32>(si + 60) & 0x100 != 0 {
            let dup = |o: usize| fd(rd::<usize>(si + o)).and_then(|d| borrow(d).try_clone().ok());
            if let Some(f) = dup(80) { keys = std::io::IsTerminal::is_terminal(&f); c.stdin(f); }
            if let Some(f) = dup(88) { c.stdout(f); }
            if let Some(f) = dup(96) { c.stderr(f); }
        }
        // In Windows a new group may read from the console all the same. Here it would be stopped for that.
        if flags & 0x200 != 0 && !keys { c.process_group(0); }
        match c.spawn() {
            Ok(k) => { let id = k.id(); let h = Arc::new(Obj::Process { child: Mutex::new(k), code: Mutex::new(None), id }); wr(pi, [add_arc(h.clone()), add_arc(h)]); wr(pi + 16, [id, id]); 1 }
            Err(e) => { if let Some(w) = userland::explain(&absolute(&p)) { eprintln!("{name}: {w}"); } set_error(if e.raw_os_error() == Some(8) { 193 } else { win_error(&e) }); 0 }
        }
    }
}
unsafe fn env_block(p: usize, w: bool) -> Option<Vec<(String, String)>> {
    if p == 0 { return None; }
    let (mut v, mut p) = (Vec::new(), p);
    loop {
        let s = unsafe { if w { wstr(p as W) } else { astr(p as A) } };
        if s.is_empty() { return Some(v); }
        p += unsafe { if w { wlen(p as W) * 2 + 2 } else { alen(p as A) + 1 } };
        let (k, x) = s.get(1..).and_then(|r| r.find('=')).map_or((s.as_str(), ""), |i| (&s[..i + 1], &s[i + 2..]));
        v.push((k.into(), x.into()));
    }
}

/// How many threads the program has started that are still there. AXIOM's own, such as the one that plays a sound, don't count.
static THREADS: AtomicU32 = AtomicU32::new(0);
/// Starts a thread that runs a Windows function.
pub fn thread(f: usize, arg: usize, stack: usize, suspended: bool) -> (H, u32) { begin(f, arg, stack, suspended, true) }
/// The same for a thread that is AXIOM's: the program doesn't wait for it when its first one leaves.
pub fn own_thread(f: usize, arg: usize) -> H { begin(f, arg, 0, false, false).0 }
fn begin(f: usize, arg: usize, stack: usize, suspended: bool, counts: bool) -> (H, u32) {
    let code = Arc::new(Mutex::new(None));
    let o = Arc::new(Obj::Thread { code: code.clone(), id: AtomicU32::new(0) });
    let (tx, rx) = std::sync::mpsc::channel();
    // Before it is there: the first thread may be leaving.
    if counts { THREADS.fetch_add(1, SeqCst); }
    let r = std::thread::Builder::new().stack_size(stack.max(1 << 20) + (256 << 10)).spawn(move || {
        thread_block();
        let _ = tx.send(tid());
        DONE.with(|d| *d.borrow_mut() = Some((code, counts)));
        tls_callbacks(2);
        let f: extern "win64" fn(usize) -> u32 = unsafe { std::mem::transmute(f) };
        let r = f(arg);
        end_thread(r)
    });
    let _ = suspended;
    if r.is_err() { if counts { THREADS.fetch_sub(1, SeqCst); } set_error(8); return (0, 0); }
    let id = rx.recv().unwrap_or(0);
    if let Obj::Thread { id: i, .. } = &*o { i.store(id, SeqCst); }
    (add_arc(o), id)
}
type Code = Arc<Mutex<Option<u32>>>;
thread_local! { static DONE: std::cell::RefCell<Option<(Code, bool)>> = const { std::cell::RefCell::new(None) }; }
pub fn end_thread(r: u32) -> ! {
    tls_callbacks(3);
    fls_cleanup();
    if let Some((c, counts)) = DONE.with(|d| d.borrow_mut().take()) { *c.lock().unwrap() = Some(r); changed(); if counts { THREADS.fetch_sub(1, SeqCst); } loop { syscall(60, [0; 6]); } }
    // The first thread leaving ends the program once the others are done.
    loop { if THREADS.load(SeqCst) == 0 { std::process::exit(r as i32); } std::thread::sleep(Duration::from_millis(5)); }
}

// ---- thread-local slots ----
static SLOTS: LazyLock<Mutex<Vec<(bool, usize)>>> = LazyLock::new(|| Mutex::new(vec![(true, 0)])); // slot 0 stays unused: some programs take 0 for "none"
// in use, clean-up function
fn slot_new(f: usize) -> u32 { let mut s = SLOTS.lock().unwrap(); let i = s.iter().position(|x| !x.0).unwrap_or(s.len()); if i >= 1088 { set_error(259); return u32::MAX; } if i == s.len() { s.push((true, f)); } else { s[i] = (true, f); } i as u32 }
/// The first 64 live where Windows keeps them, because compiled code reads them there.
fn slot(i: u32) -> usize { if i < 64 { teb() + 0x1480 + i as usize * 8 } else { teb() + 0x1800 + (i as usize - 64) * 8 } }
fn fls_cleanup() { let l: Vec<(usize, usize)> = SLOTS.lock().unwrap().iter().enumerate().filter(|(_, s)| s.0 && s.1 != 0).map(|(i, s)| (i, s.1)).collect(); for (i, f) in l { unsafe { let v = rd::<usize>(slot(i as u32)); if v != 0 { wr(slot(i as u32), 0usize); let f: extern "win64" fn(usize) = std::mem::transmute(f); f(v); } } } }

// ---- small locks living in the program's own memory ----
fn futex(a: usize, op: u64, v: u32, t: Option<Duration>) -> i64 { let ts = t.map(|t| [t.as_secs(), t.subsec_nanos() as u64]); syscall(202, [a as u64, op | 128, v as u64, ts.as_ref().map_or(0, |t| t.as_ptr() as u64), 0, 0]) }
unsafe fn atom<'a>(a: usize) -> &'a AtomicU32 { unsafe { &*(a as *const AtomicU32) } }
unsafe fn lock(a: usize) { unsafe { let v = atom(a); if v.compare_exchange(0, 1, SeqCst, SeqCst).is_ok() { return; } while v.swap(2, SeqCst) != 0 { futex(a, 0, 2, None); } } }
unsafe fn unlock(a: usize) { unsafe { if atom(a).swap(0, SeqCst) == 2 { futex(a, 1, 1, None); } } }
unsafe fn cs_enter(c: usize) { unsafe { let me = tid(); if atom(c + 16).load(SeqCst) == me { wr(c + 12, rd::<u32>(c + 12) + 1); return; } lock(c + 8); atom(c + 16).store(me, SeqCst); wr(c + 12, 1u32); } }
unsafe fn cs_leave(c: usize) { unsafe { let n = rd::<u32>(c + 12).wrapping_sub(1); wr(c + 12, n); if n == 0 { atom(c + 16).store(0, SeqCst); unlock(c + 8); } } }
// Reader/writer lock: number of readers, or all ones for a writer.
unsafe fn srw(l: usize, write: bool, wait: bool) -> bool {
    loop {
        let v = unsafe { atom(l) };
        let n = v.load(SeqCst);
        let free = if write { n == 0 } else { n != u32::MAX };
        if free { if v.compare_exchange(n, if write { u32::MAX } else { n + 1 }, SeqCst, SeqCst).is_ok() { return true; } continue; }
        if !wait { return false; }
        futex(l, 0, n, None);
    }
}
unsafe fn srw_free(l: usize, write: bool) { unsafe { if write { atom(l).store(0, SeqCst); futex(l, 1, i32::MAX as u32, None); } else if atom(l).fetch_sub(1, SeqCst) == 1 { futex(l, 1, i32::MAX as u32, None); } } }
fn millis(ms: u32) -> Option<Duration> { (ms != u32::MAX).then(|| Duration::from_millis(ms as u64)) }

// ---- console ----
static ATTR: AtomicU32 = AtomicU32::new(7);
fn colour(a: u32) -> String { let c = |n: u32| [0, 4, 2, 6, 1, 5, 3, 7][n as usize & 7]; if a == 7 { return "\x1b[0m".into(); } format!("\x1b[0;{};{}m", c(a) + if a & 8 != 0 { 90 } else { 30 }, if a & 0xF0 == 0 { 49 } else { c(a >> 4) + if a & 0x80 != 0 { 100 } else { 40 } }) }
fn out(s: &str) { let mut o = std::io::stdout().lock(); let _ = o.write_all(s.as_bytes()); let _ = o.flush(); }
fn is_console(h: H) -> bool { fd(h).is_some_and(|d| { let mut t = [0u8; 64]; syscall(16, [d as u64, 0x5401, t.as_mut_ptr() as u64, 0, 0, 0]) == 0 }) }

fn exe_dir() -> String { EXE.get().map_or("/".into(), |e| e.1.rsplit_once('/').map_or("/".into(), |d| d.0.to_string())) }
pub fn module_path(m: H) -> String { if m == 0 || m == image() { return EXE.get().map_or(String::new(), |e| windows_path(&e.1)); } MODULES.lock().unwrap().iter().find(|x| x.base == m).map(|x| windows_path(&x.path)).unwrap_or("C:\\Windows\\System32\\kernel32.dll".into()) }
/// The text for FormatMessage: from the caller, the program's own table or the system,
/// with %1, %2... filled in.
unsafe fn message_for(f: u32, s: usize, n: u32, a: usize, wide_text: bool) -> Option<String> {
    unsafe {
        let own = || { let p = crate::gui::res::LoadResource(0, crate::gui::res::FindResourceW(s, 1, 11)); if p == 0 { return None; } for i in 0..rd::<u32>(p) as usize { let [lo, hi, o]: [u32; 3] = rd(p + 4 + i * 12); if n >= lo && n <= hi { let mut q = p + o as usize; for _ in lo..n { q += rd::<u16>(q) as usize; } return Some(if rd::<u16>(q + 2) & 1 != 0 { wstr((q + 4) as W) } else { astr((q + 4) as A) }); } } None };
        let t = if f & 0x400 != 0 { if wide_text { wstr(s as W) } else { astr(s as A) } } else { match if f & 0x800 != 0 { own() } else { None } { Some(t) => t, None if f & 0x1000 != 0 => format!("{}\r\n", message_text(n)), None => return None } };
        if f & 0x200 != 0 { return Some(t); }
        let args = if a == 0 { 0 } else if f & 0x2000 != 0 { a } else { rd::<usize>(a) };
        let c: Vec<char> = t.chars().collect();
        let (mut o, mut i) = (String::new(), 0);
        while i < c.len() {
            if c[i] != '%' || i + 1 >= c.len() { o.push(c[i]); i += 1; continue; }
            i += 2;
            match c[i - 1] {
                '0' => break,
                'n' => o += "\r\n",
                d @ '1'..='9' => {
                    let mut k = d as usize - 48;
                    if i < c.len() && c[i].is_ascii_digit() { k = k * 10 + c[i] as usize - 48; i += 1; }
                    let mut spec = "s".to_string();
                    if c.get(i) == Some(&'!') && let Some(e) = c[i + 1..].iter().position(|x| *x == '!') { spec = c[i + 1..i + 1 + e].iter().collect(); i += e + 2; }
                    if args == 0 { o += &format!("%{k}"); } else { let f: Vec<u32> = format!("%{spec}").chars().map(|c| c as u32).collect(); o += &fmt::format(&f, (args + (k - 1) * 8) as *const u64, wide_text); }
                }
                x => o.push(x),
            }
        }
        Some(o)
    }
}
unsafe fn known_function(m: H, n: A) -> usize {
    let name = if (n as usize) < 65536 { format!("#{}", n as usize) } else { unsafe { astr(n) } };
    let a = function(if m == 0 { image() } else { m }, &name);
    if a == 0 { if crate::traced() { eprintln!("[asked for {name}, not there]"); } set_error(127); }
    a
}
pub fn date(t: u64) -> [u16; 8] {
    let ms = t / 10_000;
    let days = (ms / 86_400_000) as i64;
    let z = days + 584_694; // days since 0000-03-01
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    [y as u16, m as u16, ((days + 1) % 7) as u16, (doy - (153 * mp + 2) / 5 + 1) as u16, (ms / 3_600_000 % 24) as u16, (ms / 60_000 % 60) as u16, (ms / 1000 % 60) as u16, (ms % 1000) as u16]
}
pub static FILTER: AtomicUsize = AtomicUsize::new(0);
pub fn new_port() -> H { add(Obj::Port(Default::default())) }
pub fn port_put(h: H, d: Done) -> bool { let Some(o) = obj(h) else { return false }; let Obj::Port(q) = &*o else { return false }; q.lock().unwrap().push_back(d); changed(); true }
pub fn port_take(h: H, ms: u32) -> Option<Done> {
    let o = obj(h)?;
    let Obj::Port(q) = &*o else { set_error(6); return None };
    loop {
        if let Some(d) = q.lock().unwrap().pop_front() { return Some(d); }
        if wait(&[h], false, ms) != 0 { set_error(258); return None; }
    }
}
extern "win64" fn one() -> i32 { 1 }
extern "win64" fn zero() -> i32 { 0 }
extern "win64" fn unsupported() -> i32 { set_error(120); 0 }

api! {
    GetLastError() -> u32 { last_error() }
    SetLastError(e: u32) { set_error(e) }
    RtlNtStatusToDosError(s: u32) -> u32 { match s { 0 => 0, 0xC000_0011 => 38, 0xC000_0008 => 6, 0xC000_0022 => 5, 0xC000_014B => 109, 0x103 => 997, _ => 317 } }
    ExitProcess(c: u32) { crt::flush_all(); std::process::exit(c as i32) }
    TerminateProcess(h: H, c: u32) -> i32 { if h == ME { ExitProcess(c); } if let Some(o) = obj(h) && let Obj::Process { child, .. } = &*o { return ok(child.lock().unwrap().kill()); } 0 }
    GetCurrentProcess() -> H { ME }
    GetCurrentThread() -> H { MY_THREAD }
    GetCurrentProcessId() -> u32 { std::process::id() }
    GetCurrentThreadId() -> u32 { tid() }
    GetProcessId(h: H) -> u32 { if h == ME { return std::process::id(); } match obj(h).as_deref() { Some(Obj::Process { id, .. }) => *id, _ => 0 } }
    GetThreadId(h: H) -> u32 { if h == MY_THREAD { return tid(); } match obj(h).as_deref() { Some(Obj::Thread { id, .. }) => id.load(SeqCst), _ => 0 } }
    CloseHandle(h: H) -> i32 { if h >= MY_THREAD { return 1; } let o = HANDLES.lock().unwrap().1.remove(&h); if o.is_none() { set_error(6); return 0; } 1 }
    DuplicateHandle(p: H, h: H, q: H, to: *mut H, a: u32, i: i32, o: u32) -> i32 {
        if h == MY_THREAD { give(to, add(Obj::Thread { code: Arc::default(), id: AtomicU32::new(tid()) })); return 1; }
        let Some(x) = obj(h) else { return 0 };
        give(to, match &*x { Obj::File { f, path, overlapped } => match f.try_clone() { Ok(f) => add(Obj::File { f, path: path.clone(), overlapped: *overlapped }), Err(_) => return 0 }, _ => add_arc(x) });
        if o & 1 != 0 { CloseHandle(h); }
        1
    }
    CompareObjectHandles(a: H, b: H) -> i32 { (a == b) as i32 }
    SetHandleInformation(h: H, m: u32, f: u32) -> i32 { 1 }
    GetHandleInformation(h: H, f: *mut u32) -> i32 { give(f, 0); 1 }

    // Program and modules
    GetCommandLineA() -> A { LINE.get().unwrap().0.as_ptr() }
    GetCommandLineW() -> W { LINE.get().unwrap().1.as_ptr() }
    CommandLineToArgvW(l: W, n: *mut i32) -> usize {
        let v = split_line(&wstr(l));
        let total: usize = v.iter().map(|s| wide(s).len() * 2).sum();
        let p = alloc((v.len() + 1) * 8 + total, true);
        let mut at = p + (v.len() + 1) * 8;
        for (i, s) in v.iter().enumerate() { let w = wide(s); wr(p + i * 8, at); std::ptr::copy_nonoverlapping(w.as_ptr(), at as *mut u16, w.len()); at += w.len() * 2; }
        give(n, v.len() as i32);
        p
    }
    GetModuleHandleW(n: W) -> H { if n.is_null() { return image(); } let m = module(&wstr(n), false); if m == 0 { set_error(126); } m }
    GetModuleHandleA(n: A) -> H { if n.is_null() { return image(); } let m = module(&astr(n), false); if m == 0 { set_error(126); } m }
    GetModuleHandleExW(f: u32, n: W, o: *mut H) -> i32 {
        let m = if f & 4 != 0 { let a = n as usize; MODULES.lock().unwrap().iter().find(|m| a >= m.base && a < m.base + m.size).map_or(0, |m| m.base) } else { GetModuleHandleW(n) };
        give(o, m); (m != 0) as i32
    }
    GetModuleFileNameW(m: H, b: *mut u16, n: u32) -> u32 { out_w(&module_path(m), b, n) }
    GetModuleFileNameA(m: H, b: *mut u8, n: u32) -> u32 { out_a(&module_path(m), b, n) }
    LoadLibraryW(n: W) -> H { named(wname(n), 0, |n| { let m = module(&n, true); if m == 0 { set_error(126); } m }) }
    LoadLibraryA(n: A) -> H { named(aname(n), 0, |n| { let m = module(&n, true); if m == 0 { set_error(126); } m }) }
    LoadLibraryExW(n: W, h: H, f: u32) -> H { LoadLibraryW(n) }
    LoadLibraryExA(n: A, h: H, f: u32) -> H { LoadLibraryA(n) }
    FreeLibrary(m: H) -> i32 { 1 }
    DisableThreadLibraryCalls(m: H) -> i32 { 1 }
    GetProcAddress(m: H, n: A) -> usize { known_function(m, n) }
    GetStartupInfoW(p: usize) { std::ptr::write_bytes(p as *mut u8, 0, 104); wr(p, 104u32); }
    GetStartupInfoA(p: usize) { std::ptr::write_bytes(p as *mut u8, 0, 104); wr(p, 104u32); }

    // Environment
    GetEnvironmentVariableW(n: W, b: *mut u16, l: u32) -> u32 { match variable(&wstr(n)) { Some(v) => { if v.is_empty() { set_error(0); } out_w(&v, b, l) } None => { set_error(203); 0 } } }
    GetEnvironmentVariableA(n: A, b: *mut u8, l: u32) -> u32 { match variable(&astr(n)) { Some(v) => { if v.is_empty() { set_error(0); } out_a(&v, b, l) } None => { set_error(203); 0 } } }
    SetEnvironmentVariableW(n: W, v: W) -> i32 { let n = wstr(n); if n.is_empty() || n.contains('=') { set_error(87); return 0; } let v2 = wstr(v); if v.is_null() { std::env::remove_var(&n) } else if n.eq_ignore_ascii_case("PATH") { std::env::set_var("PATH", v2.split(';').map(unix_path).collect::<Vec<_>>().join(":")) } else { std::env::set_var(&n, v2) } 1 }
    SetEnvironmentVariableA(n: A, v: A) -> i32 { let n = wide(&astr(n)); let w = wide(&astr(v)); SetEnvironmentVariableW(n.as_ptr(), if v.is_null() { std::ptr::null() } else { w.as_ptr() }) }
    GetEnvironmentStringsW() -> usize { let mut e: Vec<u16> = environment().iter().flat_map(|(k, v)| wide(&format!("{k}={v}"))).collect(); e.push(0); let p = alloc(e.len() * 2, false); std::ptr::copy_nonoverlapping(e.as_ptr(), p as *mut u16, e.len()); p }
    FreeEnvironmentStringsW(p: usize) -> i32 { release(p); 1 }
    ExpandEnvironmentStringsW(s: W, b: *mut u16, n: u32) -> u32 {
        let s = wstr(s);
        let mut o = String::new();
        let mut r = s.as_str();
        while let Some(i) = r.find('%') { o += &r[..i]; let t = &r[i + 1..]; match t.find('%').and_then(|j| variable(&t[..j]).map(|v| (j, v))) { Some((j, v)) => { o += &v; r = &t[j + 1..]; } None => { o.push('%'); r = t; } } }
        o += r;
        let k = out_w(&o, b, n); if k as usize == wide(&o).len() { k } else { k + 1 }
    }
    GetCurrentDirectoryW(n: u32, b: *mut u16) -> u32 { out_w(&windows_path(&absolute(".")), b, n) }
    GetCurrentDirectoryA(n: u32, b: *mut u8) -> u32 { out_a(&windows_path(&absolute(".")), b, n) }
    SetCurrentDirectoryW(p: W) -> i32 { ok(wpath(p).and_then(userland::enter)) }
    SetCurrentDirectoryA(p: A) -> i32 { ok(apath(p).and_then(userland::enter)) }
    GetSystemDirectoryW(b: *mut u16, n: u32) -> u32 { out_w("C:\\Windows\\System32", b, n) }
    GetWindowsDirectoryW(b: *mut u16, n: u32) -> u32 { out_w("C:\\Windows", b, n) }
    GetTempPathW(n: u32, b: *mut u16) -> u32 { out_w("C:\\tmp\\", b, n) }
    GetTempPathA(n: u32, b: *mut u8) -> u32 { out_a("C:\\tmp\\", b, n) }
    GetTempPath2W(n: u32, b: *mut u16) -> u32 { out_w("C:\\tmp\\", b, n) }
    GetTempFileNameW(d: W, p: W, u: u32, b: *mut u16) -> u32 {
        static N: AtomicU32 = AtomicU32::new(1);
        let n = if u != 0 { u } else { std::process::id() * 64 + N.fetch_add(1, SeqCst) };
        named(wname(d).and_then(|d| Ok((d, wname(p)?))), 0, |(d, p)| {
            let s = format!("{}\\{}{:X}.tmp", d.trim_end_matches('\\'), p.chars().take(3).collect::<String>(), n & 0xFFFF);
            if u == 0 && ok(File::create(path_in(&s))) == 0 { return 0; }
            out_w(&s, b, 260); n & 0xFFFF
        })
    }
    GetUserProfileDirectoryW(t: H, b: *mut u16, n: *mut u32) -> i32 { let h = variable("USERPROFILE").unwrap_or_default(); let r = out_w(&h, b, *n); let need = wide(&h).len() as u32; let fits = r < need; *n = need; if !fits { set_error(122); } fits as i32 }
    GetComputerNameExW(k: u32, b: *mut u16, n: *mut u32) -> i32 { let r = out_w("AXIOM", b, *n); if r == 6 { *n = 6; set_error(234); return 0; } *n = r; 1 }
    GetComputerNameW(b: *mut u16, n: *mut u32) -> i32 { GetComputerNameExW(0, b, n) }
    GetUserNameW(b: *mut u16, n: *mut u32) -> i32 { let r = out_w("axiom", b, *n); *n = 6; (r == 5) as i32 }
    GetUserNameA(b: *mut u8, n: *mut u32) -> i32 { let r = out_a("axiom", b, *n); *n = 6; (r == 5) as i32 }

    // Memory
    GetProcessHeap() -> H { 0x10000 }
    HeapCreate(o: u32, a: usize, b: usize) -> H { 0x20000 }
    HeapDestroy(h: H) -> i32 { 1 }
    HeapAlloc(h: H, f: u32, n: usize) -> usize { alloc(n, f & 8 != 0) }
    HeapReAlloc(h: H, f: u32, p: usize, n: usize) -> usize { if f & 0x10 != 0 { return if n <= size_of_block(p) { p } else { 0 }; } resize(p, n, f & 8 != 0) }
    HeapFree(h: H, f: u32, p: usize) -> i32 { release(p); 1 }
    HeapSize(h: H, f: u32, p: usize) -> usize { size_of_block(p) }
    HeapValidate(h: H, f: u32, p: usize) -> i32 { 1 }
    GlobalAlloc(f: u32, n: usize) -> usize { alloc(n, f & 0x40 != 0) }
    GlobalReAlloc(p: usize, n: usize, f: u32) -> usize { resize(p, n, f & 0x40 != 0) }
    GlobalFree(p: usize) -> usize { release(p); 0 }
    GlobalLock(p: usize) -> usize { p }
    GlobalUnlock(p: usize) -> i32 { 1 }
    GlobalSize(p: usize) -> usize { size_of_block(p) }
    LocalAlloc(f: u32, n: usize) -> usize { alloc(n, f & 0x40 != 0) }
    LocalReAlloc(p: usize, n: usize, f: u32) -> usize { resize(p, n, f & 0x40 != 0) }
    LocalFree(p: usize) -> usize { release(p); 0 }
    VirtualAlloc(a: usize, n: usize, t: u32, p: u32) -> usize {
        if n == 0 { set_error(87); return 0; }
        // More than there are addresses. Rounded up, it would become nothing.
        if n > 1 << 47 || a > 1 << 47 { set_error(if a > 1 << 47 { 487 } else { 8 }); return 0; }
        let prot = if t & 0x1000 != 0 { protection(p) } else { 0 };
        let (at, len) = (a & !4095, ((a & 4095) + n + 4095) & !4095);
        if a != 0 && REGIONS.lock().unwrap().iter().any(|r| at >= r.0 && at + len <= r.0 + r.1) { return if t & 0x1000 == 0 || mprotect(at, len, prot) { at } else { set_error(8); 0 }; }
        // Windows hands out addresses on 64 KB boundaries; some programs depend on it.
        let r = if a != 0 { mmap(at & !0xFFFF, len + (at & 0xFFFF), prot, 0x100022, -1, 0) } else {
            let big = mmap(0, len + 0x10000, 0, 0x22, -1, 0);
            if big == usize::MAX { big } else {
                let s = (big + 0xFFFF) & !0xFFFF;
                if s > big { syscall(11, [big as u64, (s - big) as u64, 0, 0, 0, 0]); }
                syscall(11, [(s + len) as u64, (big + 0x10000 - s) as u64, 0, 0, 0, 0]);
                if prot == 0 || mprotect(s, len, prot) { s } else { syscall(11, [s as u64, len as u64, 0, 0, 0, 0]); usize::MAX }
            }
        };
        if r == usize::MAX { set_error(8); return 0; }
        REGIONS.lock().unwrap().push((r, len + if a != 0 { at & 0xFFFF } else { 0 }));
        if a != 0 { at } else { r }
    }
    VirtualFree(a: usize, n: usize, t: u32) -> i32 {
        let mut r = REGIONS.lock().unwrap();
        if t & 0x8000 != 0 { let Some(i) = r.iter().position(|r| r.0 == a) else { set_error(487); return 0 }; let (a, n) = r.swap_remove(i); syscall(11, [a as u64, n as u64, 0, 0, 0, 0]); }
        else { let len = if n == 0 { r.iter().find(|r| r.0 == a).map_or(0, |r| r.1) } else { (n + 4095) & !4095 }; syscall(28, [a as u64 & !4095, len as u64, 4, 0, 0, 0]); mprotect(a & !4095, len, 0); }
        1
    }
    VirtualProtect(a: usize, n: usize, p: u32, old: *mut u32) -> i32 {
        let was = maps().iter().find(|m| a >= m.0 && a < m.1).map_or(4, |m| m.2);
        if !mprotect(a & !4095, ((a & 4095) + n + 4095) & !4095, protection(p)) { set_error(487); return 0; }
        give(old, was); 1
    }
    VirtualQuery(a: usize, o: usize, n: usize) -> usize {
        if n < 48 { return 0; }
        let all = maps();
        let m = all.iter().find(|m| a >= m.0 && a < m.1);
        let page = a & !4095;
        let (base, end, state, prot) = match m { Some(m) => (m.0, m.1, 0x1000u32, m.2), None => (0, all.iter().map(|m| m.0).filter(|s| *s > a).min().unwrap_or(0x7FFF_FFFF_0000), 0x10000, 1) };
        let whole = MODULES.lock().unwrap().iter().find(|m| a >= m.base && a < m.base + m.size).map(|m| m.base);
        (wr(o, page), wr(o + 8, whole.unwrap_or(base)), wr(o + 16, prot as u64), wr(o + 24, end - page), wr(o + 32, state), wr(o + 36, prot), wr(o + 40, if whole.is_some() { 0x100_0000u32 } else { 0x20000 }));
        48
    }
    FlushInstructionCache(h: H, a: usize, n: usize) -> i32 { 1 }
    GetSystemInfo(p: usize) { std::ptr::write_bytes(p as *mut u8, 0, 48); (wr(p, 9u16), wr(p + 4, 4096u32), wr(p + 8, 0x10000usize), wr(p + 16, 0x7FFF_FFFE_FFFFusize), wr(p + 24, 1usize), wr(p + 32, 1u32), wr(p + 36, 8664u32), wr(p + 40, 0x10000u32), wr(p + 44, 6u16)); }
    GetNativeSystemInfo(p: usize) { GetSystemInfo(p) }
    GlobalMemoryStatusEx(p: usize) -> i32 { let mut s = [0u64; 14]; syscall(99, [s.as_mut_ptr() as u64, 0, 0, 0, 0, 0]); let (t, f) = (s[4], s[5]); wr(p + 4, ((t - f) * 100 / t.max(1)) as u32); for (i, v) in [t, f, t, f, 1 << 47, 1 << 47, 0].iter().enumerate() { wr(p + 8 + i * 8, *v); } 1 }
    IsBadReadPtr(p: usize, n: usize) -> i32 { (p < 4096) as i32 }

    // Files
    CreateFileW(n: W, a: u32, s: u32, x: usize, how: u32, f: u32, t: H) -> H { named(wname(n), BAD, |n| open(&n, a, how, f)) }
    CreateFileA(n: A, a: u32, s: u32, x: usize, how: u32, f: u32, t: H) -> H { named(aname(n), BAD, |n| open(&n, a, how, f)) }
    ReadFile(h: H, b: *mut u8, n: u32, got: *mut u32, ov: usize) -> i32 { read(h, b, n, got, ov) }
    WriteFile(h: H, b: *const u8, n: u32, got: *mut u32, ov: usize) -> i32 { write(h, b, n, got, ov) }
    ReadFileEx(h: H, b: *mut u8, n: u32, ov: usize, f: usize) -> i32 { let mut g = 0; let r = read(h, b, n, &mut g, ov); let e = if r == 0 { last_error() } else { 0 }; let f: extern "win64" fn(u32, u32, usize) = std::mem::transmute(f); f(e, g, ov); 1 }
    WriteFileEx(h: H, b: *const u8, n: u32, ov: usize, f: usize) -> i32 { let mut g = 0; let r = write(h, b, n, &mut g, ov); let e = if r == 0 { last_error() } else { 0 }; let f: extern "win64" fn(u32, u32, usize) = std::mem::transmute(f); f(e, g, ov); 1 }
    NtReadFile(h: H, e: H, f: usize, c: usize, io: usize, b: *mut u8, n: u32, off: *const u64, k: usize) -> u32 {
        let Some(d) = fd(h) else { return 0xC000_0008 };
        let r = if !off.is_null() && fs_seekable(d) { syscall(17, [d as u64, b as u64, n as u64, *off, 0, 0]) } else { asking(d, || retry(|| syscall(0, [d as u64, b as u64, n as u64, 0, 0, 0]))) };
        let s = if r < 0 { 0xC000_0185 } else if r == 0 && n > 0 { 0xC000_0011u32 } else { 0 };
        wr(io, s as usize); wr(io + 8, r.max(0) as usize); s
    }
    NtWriteFile(h: H, e: H, f: usize, c: usize, io: usize, b: *const u8, n: u32, off: *const u64, k: usize) -> u32 {
        let Some(d) = fd(h) else { return 0xC000_0008 };
        let r = if !off.is_null() && *off < 1 << 62 && fs_seekable(d) { syscall(18, [d as u64, b as u64, n as u64, *off, 0, 0]) } else { retry(|| syscall(1, [d as u64, b as u64, n as u64, 0, 0, 0])) };
        let s = if r == -32 { 0xC000_014B } else if r < 0 { 0xC000_0185u32 } else { 0 };
        wr(io, s as usize); wr(io + 8, r.max(0) as usize); s
    }
    FlushFileBuffers(h: H) -> i32 { 1 }
    SetFilePointerEx(h: H, d: i64, o: *mut i64, how: u32) -> i32 { let Some(f) = fd(h) else { return 0 }; let r = syscall(8, [f as u64, d as u64, how as u64, 0, 0, 0]); if r < 0 { set_error(if r == -22 { 131 } else { 1 }); return 0; } give(o, r); 1 }
    SetFilePointer(h: H, d: i32, hi: *mut i32, how: u32) -> u32 { let v = if hi.is_null() { d as i64 } else { (*hi as i64) << 32 | d as u32 as i64 }; let mut o = 0; if SetFilePointerEx(h, v, &mut o, how) == 0 { return u32::MAX; } if !hi.is_null() { *hi = (o >> 32) as i32; } set_error(0); o as u32 }
    SetEndOfFile(h: H) -> i32 { let Some(f) = fd(h) else { return 0 }; let p = syscall(8, [f as u64, 0, 1, 0, 0, 0]); ok(borrow(f).set_len(p.max(0) as u64)) }
    GetFileSizeEx(h: H, o: *mut i64) -> i32 { let Some(f) = fd(h) else { return 0 }; match borrow(f).metadata() { Ok(m) => { give(o, m.len() as i64); 1 } Err(_) => 0 } }
    GetFileSize(h: H, hi: *mut u32) -> u32 { let mut n = 0; if GetFileSizeEx(h, &mut n) == 0 { return u32::MAX; } give(hi, (n >> 32) as u32); set_error(0); n as u32 }
    GetFileType(h: H) -> u32 { let Some(f) = fd(h) else { return 0 }; set_error(0); match borrow(f).metadata().map(|m| m.mode() >> 12 & 15) { Ok(2) => 2, Ok(1 | 12) => 3, Ok(_) => 1, Err(_) => 0 } }
    GetFileInformationByHandle(h: H, p: usize) -> i32 {
        let Some(f) = fd(h) else { return 0 };
        let Ok(m) = borrow(f).metadata() else { set_error(6); return 0 };
        let t = file_time(m.mtime(), m.mtime_nsec());
        (wr(p, attributes(&m)), wr(p + 4, t), wr(p + 12, t), wr(p + 20, t), wr(p + 28, m.dev() as u32), wr(p + 32, (m.len() >> 32) as u32), wr(p + 36, m.len() as u32), wr(p + 40, 1u32), wr(p + 44, (m.ino() >> 32) as u32), wr(p + 48, m.ino() as u32)); 1
    }
    GetFileInformationByHandleEx(h: H, c: u32, p: usize, n: u32) -> i32 {
        // Folder listings: everything on the first call, then "no more files".
        if matches!(c, 10 | 11 | 14 | 15) {
            let Some(o) = obj(h) else { return 0 };
            let Obj::File { path, .. } = &*o else { set_error(6); return 0 };
            static SEEN: LazyLock<Mutex<HashMap<H, usize>>> = LazyLock::new(Default::default);
            let mut seen = SEEN.lock().unwrap();
            let from = if matches!(c, 11 | 15) { 0 } else { seen.get(&h).copied().unwrap_or(0) };
            let mut v: Vec<(String, fs::Metadata)> = [".", ".."].iter().filter_map(|x| Some((x.to_string(), fs::metadata(format!("{path}/{x}")).ok()?))).collect();
            let mut rest: Vec<_> = userland::listed(path).into_iter().flatten().filter_map(|(n, e)| Some((n, e.metadata().ok()?))).collect();
            rest.sort_by(|a, b| a.0.cmp(&b.0));
            v.extend(rest);
            let head = if c <= 11 { 104 } else { 68 };
            let (mut at, mut last, mut k) = (0usize, usize::MAX, from);
            while let Some((name, m)) = v.get(k) {
                let w: Vec<u16> = name.encode_utf16().collect();
                if at + head + w.len() * 2 > n as usize { break; }
                let q = p + at;
                std::ptr::write_bytes(q as *mut u8, 0, head);
                let t = file_time(m.mtime(), m.mtime_nsec());
                (wr(q + 8, [t, t, t, t]), wr(q + 40, [m.len(), m.len()]), wr(q + 56, attributes(m)), wr(q + 60, w.len() as u32 * 2));
                if c <= 11 { wr(q + 96, m.ino()); }
                std::ptr::copy_nonoverlapping(w.as_ptr() as *const u8, (q + head) as *mut u8, w.len() * 2);
                if last != usize::MAX { wr(p + last, (at - last) as u32); }
                last = at;
                at = (at + head + w.len() * 2 + 7) & !7;
                k += 1;
            }
            if k == from { seen.remove(&h); set_error(if from < v.len() { 122 } else { 18 }); return 0; }
            seen.insert(h, k);
            return 1;
        }
        let Some(o) = obj(h) else { return 0 };
        let Obj::File { f, path, .. } = &*o else { return 0 };
        let Ok(m) = f.metadata() else { return 0 };
        let t = file_time(m.mtime(), m.mtime_nsec());
        match c {
            0 => { for i in 0..4 { wr(p + i * 8, t); } wr(p + 32, attributes(&m)); }
            1 => { (wr(p, m.len()), wr(p + 8, m.len()), wr(p + 16, 1u32), wr(p + 20, 0u8), wr(p + 21, m.is_dir() as u8)); }
            2 => { let w: Vec<u16> = windows_path(path)[path.len().min(2)..].encode_utf16().collect(); if n < 4 + w.len() as u32 * 2 { set_error(234); return 0; } wr(p, w.len() as u32 * 2); std::ptr::copy_nonoverlapping(w.as_ptr(), (p + 4) as *mut u16, w.len()); }
            9 => wr(p, [attributes(&m), 0]),
            _ => { set_error(87); return 0; }
        }
        1
    }
    SetFileInformationByHandle(h: H, c: u32, p: usize, n: u32) -> i32 { match c { 6 | 5 => { let Some(f) = fd(h) else { return 0 }; ok(borrow(f).set_len(rd(p))) } 4 | 21 => { let Some(o) = obj(h) else { return 0 }; let Obj::File { path, .. } = &*o else { return 0 }; ok(fs::remove_file(path).or_else(|_| fs::remove_dir(path))) } 0 => 1, _ => { set_error(87); 0 } } }
    GetFinalPathNameByHandleW(h: H, b: *mut u16, n: u32, f: u32) -> u32 { match obj(h).as_deref() { Some(Obj::File { path, .. }) if !path.is_empty() => out_w(&format!("\\\\?\\{}", windows_path(path)), b, n), _ => { set_error(6); 0 } } }
    GetFinalPathNameByHandleA(h: H, b: *mut u8, n: u32, f: u32) -> u32 { match obj(h).as_deref() { Some(Obj::File { path, .. }) if !path.is_empty() => out_a(&format!("\\\\?\\{}", windows_path(path)), b, n), _ => { set_error(6); 0 } } }
    GetFileTime(h: H, a: *mut u64, b: *mut u64, c: *mut u64) -> i32 { let Some(f) = fd(h) else { return 0 }; let Ok(m) = borrow(f).metadata() else { return 0 }; let t = file_time(m.mtime(), m.mtime_nsec()); give(a, t); give(b, t); give(c, t); 1 }
    SetFileTime(h: H, a: usize, b: usize, c: usize) -> i32 { 1 }
    GetFileAttributesW(p: W) -> u32 { look(wpath(p)) }
    GetFileAttributesA(p: A) -> u32 { look(apath(p)) }
    GetFileAttributesExW(p: W, l: u32, o: usize) -> i32 { match wpath(p).and_then(fs::metadata) { Ok(m) => { let t = file_time(m.mtime(), m.mtime_nsec()); (wr(o, attributes(&m)), wr(o + 4, t), wr(o + 12, t), wr(o + 20, t), wr(o + 28, (m.len() >> 32) as u32), wr(o + 32, m.len() as u32)); 1 } Err(e) => { set_error(win_error(&e)); 0 } } }
    SetFileAttributesW(p: W, a: u32) -> i32 { ok(wpath(p).and_then(fs::metadata)) }
    DeleteFileW(p: W) -> i32 { ok(wpath(p).and_then(fs::remove_file)) }
    DeleteFileA(p: A) -> i32 { ok(apath(p).and_then(fs::remove_file)) }
    CreateDirectoryW(p: W, s: usize) -> i32 { ok(wpath(p).and_then(fs::create_dir)) }
    CreateDirectoryA(p: A, s: usize) -> i32 { ok(apath(p).and_then(fs::create_dir)) }
    RemoveDirectoryW(p: W) -> i32 { ok(wpath(p).and_then(fs::remove_dir)) }
    RemoveDirectoryA(p: A) -> i32 { ok(apath(p).and_then(fs::remove_dir)) }
    MoveFileExW(a: W, b: W, f: u32) -> i32 { ok(moved(wpath(a), wpath(b), f & 1 != 0)) }
    MoveFileExA(a: A, b: A, f: u32) -> i32 { ok(moved(apath(a), apath(b), f & 1 != 0)) }
    MoveFileW(a: W, b: W) -> i32 { MoveFileExW(a, b, 0) }
    MoveFileA(a: A, b: A) -> i32 { MoveFileExA(a, b, 0) }
    CopyFileW(a: W, b: W, new: i32) -> i32 { copied(wpath(a), wpath(b), new != 0) }
    CopyFileA(a: A, b: A, new: i32) -> i32 { copied(apath(a), apath(b), new != 0) }
    FindFirstFileW(p: W, o: usize) -> H { named(wname(p), BAD, |p| find_first(&p, o, true)) }
    FindFirstFileA(p: A, o: usize) -> H { named(aname(p), BAD, |p| find_first(&p, o, false)) }
    FindFirstFileExW(p: W, l: u32, o: usize, s: u32, x: usize, f: u32) -> H { FindFirstFileW(p, o) }
    FindFirstFileExA(p: A, l: u32, o: usize, s: u32, x: usize, f: u32) -> H { FindFirstFileA(p, o) }
    FindNextFileW(h: H, o: usize) -> i32 { find_next(h, o, true) }
    FindNextFileA(h: H, o: usize) -> i32 { find_next(h, o, false) }
    FindClose(h: H) -> i32 { CloseHandle(h) }
    GetFullPathNameW(p: W, n: u32, b: *mut u16, f: *mut usize) -> u32 { named(wname(p), 0, |p| { let s = windows_path(&absolute(&unix_path(&p))); let r = out_w(&s, b, n); if !f.is_null() && r < n { *f = s.rfind('\\').map_or(0, |i| b as usize + s[..i + 1].encode_utf16().count() * 2); } r }) }
    GetFullPathNameA(p: A, n: u32, b: *mut u8, f: *mut usize) -> u32 { named(aname(p), 0, |p| { let s = windows_path(&absolute(&unix_path(&p))); let r = out_a(&s, b, n); if !f.is_null() && r < n { *f = s.rfind('\\').map_or(0, |i| b as usize + i + 1); } r }) }
    GetLongPathNameW(p: W, b: *mut u16, n: u32) -> u32 { named(wname(p), 0, |p| out_w(&p, b, n)) }
    GetShortPathNameW(p: W, b: *mut u16, n: u32) -> u32 { GetLongPathNameW(p, b, n) }
    GetDriveTypeW(p: W) -> u32 { if wstr(p).to_uppercase().starts_with('C') || p.is_null() { 3 } else { 1 } }
    GetDriveTypeA(p: A) -> u32 { if astr(p).to_uppercase().starts_with('C') || p.is_null() { 3 } else { 1 } }
    GetLogicalDrives() -> u32 { 4 }
    GetVolumeInformationByHandleW(h: H, n: *mut u16, l: u32, s: *mut u32, c: *mut u32, f: *mut u32, t: *mut u16, tl: u32) -> i32 { GetVolumeInformationW(std::ptr::null(), n, l, s, c, f, t, tl) }
    GetVolumeInformationW(r: W, n: *mut u16, l: u32, s: *mut u32, c: *mut u32, f: *mut u32, t: *mut u16, tl: u32) -> i32 { if !n.is_null() { out_w("AXIOM", n, l); } give(s, 0xA210_2026); give(c, 255); give(f, 6); if !t.is_null() { out_w("NTFS", t, tl); } 1 }
    GetDiskFreeSpaceExW(p: W, a: *mut u64, t: *mut u64, f: *mut u64) -> i32 { let mut s = [0u64; 14]; syscall(99, [s.as_mut_ptr() as u64, 0, 0, 0, 0, 0]); give(a, s[5]); give(t, s[4]); give(f, s[5]); 1 }
    CreateFileMappingW(h: H, s: usize, p: u32, hi: u32, lo: u32, n: W) -> H {
        let size = (hi as usize) << 32 | lo as usize;
        if h == BAD { return add(Obj::Map { f: None, size }); }
        let Some(d) = fd(h) else { return 0 };
        let Ok(f) = borrow(d).try_clone() else { return 0 };
        let len = f.metadata().map_or(0, |m| m.len()) as usize;
        if len == 0 && size == 0 { set_error(1006); return 0; }
        set_error(0);
        add(Obj::Map { size: if size == 0 { len } else { size }, f: Some(f) })
    }
    CreateFileMappingA(h: H, s: usize, p: u32, hi: u32, lo: u32, n: A) -> H { CreateFileMappingW(h, s, p, hi, lo, std::ptr::null()) }
    MapViewOfFile(h: H, a: u32, hi: u32, lo: u32, n: usize) -> usize {
        let Some(o) = obj(h) else { return 0 };
        let Obj::Map { f, size, .. } = &*o else { set_error(6); return 0 };
        let off = (hi as usize) << 32 | lo as usize;
        let n = if n == 0 { size.saturating_sub(off) } else { n };
        let write = a & 2 != 0 && a & 1 == 0;
        let r = match f { Some(f) if write => { let _ = f; set_error(50); return 0 } Some(f) => mmap(0, n, if a & 1 != 0 { 3 } else { 1 }, 2, f.as_raw_fd(), off), None => mmap(0, n, 3, 0x22, -1, 0) };
        if r == usize::MAX { set_error(8); return 0; }
        REGIONS.lock().unwrap().push((r, (n + 4095) & !4095));
        r
    }
    MapViewOfFileEx(h: H, a: u32, hi: u32, lo: u32, n: usize, at: usize) -> usize { MapViewOfFile(h, a, hi, lo, n) }
    UnmapViewOfFile(a: usize) -> i32 { VirtualFree(a, 0, 0x8000) }
    FlushViewOfFile(a: usize, n: usize) -> i32 { 1 }
    CreatePipe(r: *mut H, w: *mut H, s: usize, n: u32) -> i32 { let mut f = [0i32; 2]; if syscall(293, [f.as_mut_ptr() as u64, 0o2000000, 0, 0, 0, 0]) < 0 { return 0; } *r = handle_for_fd(f[0]); *w = handle_for_fd(f[1]); 1 }
    PeekNamedPipe(h: H, b: usize, n: u32, r: *mut u32, a: *mut u32, l: *mut u32) -> i32 { let Some(d) = fd(h) else { return 0 }; let mut k = 0u32; if syscall(16, [d as u64, 0x541B, &mut k as *mut _ as u64, 0, 0, 0]) < 0 { set_error(109); return 0; } give(r, 0); give(a, k); give(l, 0); 1 }

    // Console
    GetStdHandle(n: i32) -> H { match n { -12..=-10 => STD[(-10 - n) as usize].load(SeqCst), _ => BAD } }
    SetStdHandle(n: i32, h: H) -> i32 { if let -12..=-10 = n { STD[(-10 - n) as usize].store(h, SeqCst); } 1 }
    GetConsoleMode(h: H, m: *mut u32) -> i32 { if !is_console(h) { set_error(6); return 0; } let input = h == STD[0].load(SeqCst); let l = console_mode().map_or(11, |t| t.l); give(m, if input { 0x1F0 | if l & 1 != 0 { 1 } else { 0 } | if l & 2 != 0 { 2 } else { 0 } | if l & 8 != 0 { 4 } else { 0 } } else { 7 }); 1 }
    SetConsoleMode(h: H, m: u32) -> i32 {
        if !is_console(h) { set_error(6); return 0; }
        if h == STD[0].load(SeqCst) && let Some(mut t) = console_mode() { t.l = t.l & !11 | m & 1 | m & 2 | (m & 4) << 1; t.i = t.i & !0x100 | if m & 2 != 0 { 0x100 } else { 0 }; (t.cc[5], t.cc[6]) = (0, 1); set_console(&t); }
        1
    }
    GetConsoleCP() -> u32 { 65001 }
    GetConsoleOutputCP() -> u32 { 65001 }
    WriteConsoleW(h: H, b: W, n: u32, w: *mut u32, r: usize) -> i32 { let s = String::from_utf16_lossy(std::slice::from_raw_parts(b, n as usize)); let mut g = 0; let k = write(h, s.as_ptr(), s.len() as u32, &mut g, 0); give(w, n); k }
    WriteConsoleA(h: H, b: A, n: u32, w: *mut u32, r: usize) -> i32 { write(h, b, n, w, 0) }
    ReadConsoleW(h: H, b: *mut u16, n: u32, got: *mut u32, c: usize) -> i32 {
        // One character can be several bytes; the rest of a long line waits for the next read.
        static LEFT: Mutex<Vec<u16>> = Mutex::new(Vec::new());
        let mut left = LEFT.lock().unwrap();
        if left.is_empty() {
            let mut buf = vec![0u8; 4096];
            let mut g = 0;
            if read(h, buf.as_mut_ptr(), 4096, &mut g, 0) == 0 { return 0; }
            let s = String::from_utf8_lossy(&buf[..g as usize]).replace('\n', "\r\n");
            left.extend(s.encode_utf16());
        }
        let k = left.len().min(n as usize);
        for (i, v) in left.drain(..k).enumerate() { *b.add(i) = v; }
        give(got, k as u32); 1
    }
    ReadConsoleA(h: H, b: *mut u8, n: u32, got: *mut u32, c: usize) -> i32 { read(h, b, n, got, 0) }
    ReadConsoleInputW(h: H, p: usize, n: u32, got: *mut u32) -> i32 { let old = raw_console(true); let mut b = 0u8; let mut g = 0; let r = read(h, &mut b, 1, &mut g, 0); if let Some(o) = old { set_console(&o); } if r == 0 || g == 0 { return 0; } std::ptr::write_bytes(p as *mut u8, 0, 20); (wr(p, 1u16), wr(p + 4, 1u32), wr(p + 8, 1u16), wr(p + 10, b.to_ascii_uppercase() as u16), wr(p + 14, b as u16)); give(got, 1); 1 }
    GetNumberOfConsoleInputEvents(h: H, n: *mut u32) -> i32 { let mut k = 0u32; syscall(16, [0, 0x541B, &mut k as *mut _ as u64, 0, 0, 0]); give(n, k); 1 }
    FlushConsoleInputBuffer(h: H) -> i32 { 1 }
    GetConsoleScreenBufferInfo(h: H, p: usize) -> i32 { if !is_console(h) { set_error(6); return 0; } let (c, r) = console_size(); wr(p, [c, r, 0, 0, ATTR.load(SeqCst) as u16, 0, 0, c - 1, r - 1, c, r]); 1 }
    SetConsoleTextAttribute(h: H, a: u16) -> i32 { ATTR.store(a as u32, SeqCst); if is_console(h) { out(&colour(a as u32)); } 1 }
    SetConsoleCursorPosition(h: H, p: u32) -> i32 { out(&format!("\x1b[{};{}H", (p >> 16) + 1, (p & 0xFFFF) + 1)); 1 }
    FillConsoleOutputCharacterA(h: H, c: u8, n: u32, p: u32, w: *mut u32) -> i32 { let k = (n as usize).min(20000); out(&format!("\x1b7\x1b[{};{}H{}\x1b8", (p >> 16) + 1, (p & 0xFFFF) + 1, (c as char).to_string().repeat(k))); give(w, n); 1 }
    FillConsoleOutputCharacterW(h: H, c: u16, n: u32, p: u32, w: *mut u32) -> i32 { FillConsoleOutputCharacterA(h, c as u8, n, p, w) }
    FillConsoleOutputAttribute(h: H, a: u16, n: u32, p: u32, w: *mut u32) -> i32 { give(w, n); 1 }
    GetConsoleCursorInfo(h: H, p: usize) -> i32 { wr(p, [25u32, 1]); 1 }
    SetConsoleCursorInfo(h: H, p: usize) -> i32 { out(if rd::<u32>(p + 4) != 0 { "\x1b[?25h" } else { "\x1b[?25l" }); 1 }
    SetConsoleTitleW(t: W) -> i32 { out(&format!("\x1b]0;{}\x07", wstr(t))); 1 }
    SetConsoleTitleA(t: A) -> i32 { out(&format!("\x1b]0;{}\x07", astr(t))); 1 }
    GenerateConsoleCtrlEvent(e: u32, g: u32) -> i32 { if syscall(62, [-(g as i64) as u64, 2, 0, 0, 0, 0]) < 0 { syscall(62, [g as u64, 2, 0, 0, 0, 0]); } 1 }

    // Processes, threads and waiting
    CreateProcessW(a: W, l: W, x: usize, y: usize, i: i32, f: u32, e: usize, d: W, si: usize, pi: usize) -> i32 { named(wname(a).and_then(|a| Ok((a, wname(l)?, wname(d)?))), 0, |(a, l, d)| create_process(&a, &l, f, env_block(e, f & 0x400 != 0), &d, si, pi)) }
    CreateProcessA(a: A, l: A, x: usize, y: usize, i: i32, f: u32, e: usize, d: A, si: usize, pi: usize) -> i32 { named(aname(a).and_then(|a| Ok((a, aname(l)?, aname(d)?))), 0, |(a, l, d)| create_process(&a, &l, f, env_block(e, f & 0x400 != 0), &d, si, pi)) }
    GetExitCodeProcess(h: H, c: *mut u32) -> i32 { let Some(o) = obj(h) else { return 0 }; take(&o, true); if let Obj::Process { code, .. } = &*o { give(c, code.lock().unwrap().unwrap_or(259)); return 1; } 0 }
    InitializeProcThreadAttributeList(p: usize, n: u32, f: u32, s: *mut usize) -> i32 { if p == 0 { give(s, 64); set_error(122); return 0; } 1 }
    CreateThread(s: usize, n: usize, f: usize, a: usize, fl: u32, id: *mut u32) -> H { let (h, i) = thread(f, a, n, fl & 4 != 0); give(id, i); h }
    ExitThread(c: u32) { end_thread(c) }
    GetExitCodeThread(h: H, c: *mut u32) -> i32 { match obj(h).as_deref() { Some(Obj::Thread { code, .. }) => { give(c, code.lock().unwrap().unwrap_or(259)); 1 } _ => 0 } }
    SwitchToThread() -> i32 { std::thread::yield_now(); 1 }
    Sleep(ms: u32) { if ms == 0 { std::thread::yield_now() } else if ms == u32::MAX { loop { std::thread::park(); } } else { std::thread::sleep(Duration::from_millis(ms as u64)) } }
    SleepEx(ms: u32, a: i32) -> u32 { if a != 0 { return 0xC0; } Sleep(ms); 0 }
    WaitForSingleObject(h: H, ms: u32) -> u32 { wait(&[h], false, ms) }
    WaitForSingleObjectEx(h: H, ms: u32, a: i32) -> u32 { wait(&[h], false, ms) }
    WaitForMultipleObjects(n: u32, h: *const H, all: i32, ms: u32) -> u32 { wait(std::slice::from_raw_parts(h, n as usize), all != 0, ms) }
    WaitForMultipleObjectsEx(n: u32, h: *const H, all: i32, ms: u32, a: i32) -> u32 { wait(std::slice::from_raw_parts(h, n as usize), all != 0, ms) }
    CreateEventW(s: usize, m: i32, i: i32, n: W) -> H { set_error(0); add(Obj::Event { on: AtomicBool::new(i != 0), manual: m != 0 }) }
    CreateEventA(s: usize, m: i32, i: i32, n: A) -> H { set_error(0); add(Obj::Event { on: AtomicBool::new(i != 0), manual: m != 0 }) }
    CreateEventExW(s: usize, n: W, f: u32, a: u32) -> H { add(Obj::Event { on: AtomicBool::new(f & 2 != 0), manual: f & 1 != 0 }) }
    SetEvent(h: H) -> i32 { match obj(h).as_deref() { Some(Obj::Event { on, .. }) => { on.store(true, SeqCst); changed(); 1 } _ => 0 } }
    ResetEvent(h: H) -> i32 { match obj(h).as_deref() { Some(Obj::Event { on, .. }) => { on.store(false, SeqCst); 1 } _ => 0 } }
    CreateMutexW(s: usize, i: i32, n: W) -> H { set_error(0); add(Obj::Mutex(Mutex::new(if i != 0 { (tid(), 1) } else { (0, 0) }))) }
    CreateMutexA(s: usize, i: i32, n: A) -> H { CreateMutexW(s, i, std::ptr::null()) }
    ReleaseMutex(h: H) -> i32 { match obj(h).as_deref() { Some(Obj::Mutex(m)) => { let mut m = m.lock().unwrap(); if m.0 != tid() { set_error(288); return 0; } m.1 -= 1; if m.1 == 0 { m.0 = 0; } drop(m); changed(); 1 } _ => 0 } }
    CreateSemaphoreW(s: usize, i: i32, m: i32, n: W) -> H { add(Obj::Semaphore(Mutex::new((i, m)))) }
    CreateSemaphoreA(s: usize, i: i32, m: i32, n: A) -> H { add(Obj::Semaphore(Mutex::new((i, m)))) }
    ReleaseSemaphore(h: H, n: i32, p: *mut i32) -> i32 { match obj(h).as_deref() { Some(Obj::Semaphore(s)) => { let mut s = s.lock().unwrap(); if s.0 + n > s.1 { set_error(298); return 0; } give(p, s.0); s.0 += n; drop(s); changed(); 1 } _ => 0 } }
    CreateWaitableTimerExW(s: usize, n: W, f: u32, a: u32) -> H { add(Obj::Timer(Mutex::new(None))) }
    SetWaitableTimer(h: H, d: *const i64, p: i32, f: usize, a: usize, r: i32) -> i32 { match obj(h).as_deref() { Some(Obj::Timer(t)) => { let v = *d; let in100 = if v < 0 { -v as u64 } else { (v as u64).saturating_sub(now()) }; *t.lock().unwrap() = Some(Instant::now() + Duration::from_nanos(in100 * 100)); 1 } _ => 0 } }
    CancelWaitableTimer(h: H) -> i32 { match obj(h).as_deref() { Some(Obj::Timer(t)) => { *t.lock().unwrap() = None; 1 } _ => 0 } }
    InitializeCriticalSection(c: usize) { std::ptr::write_bytes(c as *mut u8, 0, 40); }
    InitializeCriticalSectionAndSpinCount(c: usize, n: u32) -> i32 { std::ptr::write_bytes(c as *mut u8, 0, 40); 1 }
    InitializeCriticalSectionEx(c: usize, n: u32, f: u32) -> i32 { std::ptr::write_bytes(c as *mut u8, 0, 40); 1 }
    EnterCriticalSection(c: usize) { cs_enter(c) }
    LeaveCriticalSection(c: usize) { cs_leave(c) }
    TryEnterCriticalSection(c: usize) -> i32 { if atom(c + 16).load(SeqCst) == tid() || atom(c + 8).compare_exchange(0, 1, SeqCst, SeqCst).is_ok() { atom(c + 16).store(tid(), SeqCst); wr(c + 12, rd::<u32>(c + 12) + 1); return 1; } 0 }
    AcquireSRWLockExclusive(l: usize) { srw(l, true, true); }
    AcquireSRWLockShared(l: usize) { srw(l, false, true); }
    TryAcquireSRWLockExclusive(l: usize) -> u8 { srw(l, true, false) as u8 }
    TryAcquireSRWLockShared(l: usize) -> u8 { srw(l, false, false) as u8 }
    ReleaseSRWLockExclusive(l: usize) { srw_free(l, true) }
    ReleaseSRWLockShared(l: usize) { srw_free(l, false) }
    SleepConditionVariableCS(v: usize, c: usize, ms: u32) -> i32 { let n = atom(v).load(SeqCst); cs_leave(c); let r = futex(v, 0, n, millis(ms)); cs_enter(c); if r == -110 { set_error(1460); 0 } else { 1 } }
    SleepConditionVariableSRW(v: usize, l: usize, ms: u32, f: u32) -> i32 { let n = atom(v).load(SeqCst); srw_free(l, f == 0); let r = futex(v, 0, n, millis(ms)); srw(l, f == 0, true); if r == -110 { set_error(1460); 0 } else { 1 } }
    WakeConditionVariable(v: usize) { atom(v).fetch_add(1, SeqCst); futex(v, 1, 1, None); }
    WakeAllConditionVariable(v: usize) { atom(v).fetch_add(1, SeqCst); futex(v, 1, i32::MAX as u32, None); }
    WaitOnAddress(a: usize, c: usize, n: usize, ms: u32) -> i32 {
        // The kernel compares four bytes; for other sizes compare here and wait on the first four.
        let same = || std::slice::from_raw_parts(a as *const u8, n) == std::slice::from_raw_parts(c as *const u8, n);
        let w = a & !3;
        let v = atom(w).load(SeqCst);
        if !same() { return 1; }
        if futex(w, 0, v, millis(ms)) == -110 { set_error(1460); return 0; }
        1
    }
    WakeByAddressSingle(a: usize) { futex(a & !3, 1, 1, None); }
    WakeByAddressAll(a: usize) { futex(a & !3, 1, i32::MAX as u32, None); }
    InitializeSRWLock(l: usize) { wr(l, 0usize) }
    InitializeConditionVariable(l: usize) { wr(l, 0usize) }
    InitOnceBeginInitialize(o: usize, f: u32, p: *mut i32, c: *mut usize) -> i32 { let v = atom(o); if f & 1 != 0 { let done = v.load(SeqCst) == 2; give(p, !done as i32); return done as i32; } loop { match v.compare_exchange(0, 1, SeqCst, SeqCst) { Ok(_) => { give(p, 1); return 1; } Err(2) => { give(p, 0); return 1; } Err(_) => { futex(o, 0, 1, None); } } } }
    InitOnceComplete(o: usize, f: u32, c: usize) -> i32 { atom(o).store(if f & 4 != 0 { 0 } else { 2 }, SeqCst); futex(o, 1, i32::MAX as u32, None); 1 }
    InitOnceExecuteOnce(o: usize, f: usize, a: usize, c: *mut usize) -> i32 { let mut p = 0; InitOnceBeginInitialize(o, 0, &mut p, std::ptr::null_mut()); if p != 0 { let f: extern "win64" fn(usize, usize, *mut usize) -> i32 = std::mem::transmute(f); let r = f(o, a, c); InitOnceComplete(o, if r == 0 { 4 } else { 0 }, 0); return r; } 1 }
    TlsAlloc() -> u32 { slot_new(0) }
    TlsFree(i: u32) -> i32 { if let Some(s) = SLOTS.lock().unwrap().get_mut(i as usize) { *s = (false, 0); } wr(slot(i), 0usize); 1 }
    TlsGetValue(i: u32) -> usize { set_error(0); if i >= 1088 { set_error(87); return 0; } rd(slot(i)) }
    TlsSetValue(i: u32, v: usize) -> i32 { if i >= 1088 { set_error(87); return 0; } wr(slot(i), v); 1 }
    FlsAlloc(f: usize) -> u32 { slot_new(f) }
    FlsFree(i: u32) -> i32 { TlsFree(i) }
    FlsGetValue(i: u32) -> usize { TlsGetValue(i) }
    FlsSetValue(i: u32, v: usize) -> i32 { TlsSetValue(i, v) }
    InitializeSListHead(p: usize) { wr(p, [0u64; 2]); }

    // Time
    QueryPerformanceCounter(p: *mut u64) -> i32 { let mut t = [0u64; 2]; syscall(228, [1, t.as_mut_ptr() as u64, 0, 0, 0, 0]); *p = t[0] * 10_000_000 + t[1] / 100; 1 }
    QueryPerformanceFrequency(p: *mut u64) -> i32 { *p = 10_000_000; 1 }
    GetTickCount64() -> u64 { let mut n = 0; QueryPerformanceCounter(&mut n); n / 10_000 }
    GetTickCount() -> u32 { GetTickCount64() as u32 }
    timeGetTime() -> u32 { GetTickCount64() as u32 }
    GetSystemTimeAsFileTime(p: *mut u64) { p.write_unaligned(now()) }
    GetSystemTimePreciseAsFileTime(p: *mut u64) { p.write_unaligned(now()) }
    GetSystemTime(p: usize) { wr(p, date(now())) }
    FileTimeToSystemTime(f: *const u64, p: usize) -> i32 { wr(p, date(f.read_unaligned())); 1 }
    GetProcessTimes(h: H, a: *mut u64, b: *mut u64, c: *mut u64, d: *mut u64) -> i32 { let mut t = [0u64; 2]; syscall(228, [2, t.as_mut_ptr() as u64, 0, 0, 0, 0]); give(a, now()); give(b, 0); give(c, 0); give(d, t[0] * 10_000_000 + t[1] / 100); 1 }

    // Text
    MultiByteToWideChar(cp: u32, f: u32, s: A, n: i32, o: *mut u16, m: i32) -> i32 {
        let b = std::slice::from_raw_parts(s, if n < 0 { alen(s) + 1 } else { n as usize });
        if cp == 65001 && f & 8 != 0 && std::str::from_utf8(b).is_err() { set_error(1113); return 0; }
        let w: Vec<u16> = String::from_utf8_lossy(b).encode_utf16().collect();
        if m == 0 { return w.len() as i32; }
        if (m as usize) < w.len() { set_error(122); return 0; }
        std::ptr::copy_nonoverlapping(w.as_ptr(), o, w.len()); w.len() as i32
    }
    WideCharToMultiByte(cp: u32, f: u32, s: W, n: i32, o: *mut u8, m: i32, d: usize, u: *mut i32) -> i32 {
        give(u, 0);
        let b = String::from_utf16_lossy(std::slice::from_raw_parts(s, if n < 0 { wlen(s) + 1 } else { n as usize }));
        if m == 0 { return b.len() as i32; }
        if (m as usize) < b.len() { set_error(122); return 0; }
        std::ptr::copy_nonoverlapping(b.as_ptr(), o, b.len()); b.len() as i32
    }
    GetACP() -> u32 { 65001 }
    GetOEMCP() -> u32 { 65001 }
    IsValidCodePage(c: u32) -> i32 { matches!(c, 65001 | 1252 | 437) as i32 }
    GetCPInfo(c: u32, p: usize) -> i32 { std::ptr::write_bytes(p as *mut u8, 0, 20); (wr(p, if c == 65001 { 4u32 } else { 1 }), wr(p + 4, b'?')); 1 }
    GetStringTypeW(t: u32, s: W, n: i32, o: *mut u16) -> i32 {
        for i in 0..if n < 0 { wlen(s) + 1 } else { n as usize } {
            let c = char::from_u32(*s.add(i) as u32).unwrap_or('\0');
            let bit = |b: bool, v: u16| if b { v } else { 0 };
            *o.add(i) = if t == 1 { bit(c.is_uppercase(), 1) | bit(c.is_lowercase(), 2) | bit(c.is_numeric(), 4) | bit(c.is_whitespace(), 8) | bit(c.is_ascii_punctuation(), 16) | bit(c.is_control(), 32) | bit(c == ' ' || c == '\t', 64) | bit(c.is_ascii_hexdigit(), 128) | bit(c.is_alphabetic(), 0x100) } else { 0 };
        }
        1
    }
    LCMapStringW(l: u32, f: u32, s: W, n: i32, o: *mut u16, m: i32) -> i32 {
        let k = if n < 0 { wlen(s) + 1 } else { n as usize };
        if m == 0 { return k as i32; }
        for i in 0..k.min(m as usize) { let c = *s.add(i); let ch = char::from_u32(c as u32); *o.add(i) = match ch { Some(x) if f & 0x200 != 0 => x.to_uppercase().next().unwrap() as u32 as u16, Some(x) if f & 0x100 != 0 => x.to_lowercase().next().unwrap() as u32 as u16, _ => c }; }
        k as i32
    }
    LCMapStringEx(l: W, f: u32, s: W, n: i32, o: *mut u16, m: i32, a: usize, b: usize, c: usize) -> i32 { LCMapStringW(0, f, s, n, o, m) }
    CompareStringW(l: u32, f: u32, a: W, n: i32, b: W, m: i32) -> i32 { let g = |p: W, n: i32| { let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, if n < 0 { wlen(p) } else { n as usize })); if f & 1 != 0 { s.to_lowercase() } else { s } }; g(a, n).cmp(&g(b, m)) as i32 + 2 }
    CompareStringOrdinal(a: W, n: i32, b: W, m: i32, i: i32) -> i32 { let g = |p: W, n: i32| { let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, if n < 0 { wlen(p) } else { n as usize })); if i != 0 { s.to_uppercase() } else { s } }; g(a, n).cmp(&g(b, m)) as i32 + 2 }
    GetUserDefaultLCID() -> u32 { 0x409 }
    GetUserDefaultLangID() -> u16 { 0x409 }
    GetLocaleInfoEx(l: W, t: u32, b: *mut u16, n: i32) -> i32 { let k = out_w("en-US", b, n as u32) as i32; if n == 0 { k } else { k + 1 } }
    GetUserDefaultLocaleName(b: *mut u16, n: i32) -> i32 { out_w("en-US", b, n as u32) as i32 + 1 }
    lstrlenW(s: W) -> i32 { if s.is_null() { 0 } else { wlen(s) as i32 } }
    lstrlenA(s: A) -> i32 { if s.is_null() { 0 } else { alen(s) as i32 } }
    lstrcpyW(d: *mut u16, s: W) -> *mut u16 { std::ptr::copy(s, d, wlen(s) + 1); d }
    lstrcpyA(d: *mut u8, s: A) -> *mut u8 { std::ptr::copy(s, d, alen(s) + 1); d }
    lstrcatA(d: *mut u8, s: A) -> *mut u8 { std::ptr::copy(s, d.add(alen(d)), alen(s) + 1); d }
    lstrcatW(d: *mut u16, s: W) -> *mut u16 { std::ptr::copy(s, d.add(wlen(d)), wlen(s) + 1); d }
    lstrcmpA(a: A, b: A) -> i32 { astr(a).cmp(&astr(b)) as i32 }
    lstrcmpiA(a: A, b: A) -> i32 { astr(a).to_lowercase().cmp(&astr(b).to_lowercase()) as i32 }
    lstrcmpW(a: W, b: W) -> i32 { wstr(a).cmp(&wstr(b)) as i32 }
    lstrcmpiW(a: W, b: W) -> i32 { wstr(a).to_lowercase().cmp(&wstr(b).to_lowercase()) as i32 }
    FormatMessageW(f: u32, s: usize, n: u32, l: u32, b: *mut u16, m: u32, a: usize) -> u32 {
        let Some(t) = message_for(f, s, n, a, true) else { set_error(317); return 0 };
        if f & 0x100 != 0 { let w = wide(&t); let p = alloc(w.len() * 2, false); std::ptr::copy_nonoverlapping(w.as_ptr(), p as *mut u16, w.len()); wr(b as usize, p); return w.len() as u32 - 1; }
        let k = out_w(&t, b, m); if k == wide(&t).len() as u32 { set_error(122); 0 } else { k }
    }
    FormatMessageA(f: u32, s: usize, n: u32, l: u32, b: *mut u8, m: u32, a: usize) -> u32 {
        let Some(t) = message_for(f, s, n, a, false) else { set_error(317); return 0 };
        if f & 0x100 != 0 { let p = alloc(t.len() + 1, true); std::ptr::copy_nonoverlapping(t.as_ptr(), p as *mut u8, t.len()); wr(b as usize, p); return t.len() as u32; }
        let k = out_a(&t, b, m); if k == t.len() as u32 + 1 { set_error(122); 0 } else { k }
    }
    ResolveDelayLoadedAPI(b: usize, d: usize, hook: usize, sys: usize, slot: *mut usize, f: u32) -> usize {
        let i = (slot as usize - b - rd::<u32>(d + 12) as usize) / 8;
        let e = rd::<usize>(b + rd::<u32>(d + 16) as usize + i * 8);
        let a = crate::link(&astr((b + rd::<u32>(d + 4) as usize) as A), &if e >> 63 != 0 { format!("#{}", e & 0xFFFF) } else { astr((b + e + 2) as A) });
        slot.write_unaligned(a);
        a
    }
    OutputDebugStringA(s: A) {}
    OutputDebugStringW(s: W) {}

    // Errors inside the program
    SetUnhandledExceptionFilter(f: usize) -> usize { FILTER.swap(f, SeqCst) }
    UnhandledExceptionFilter(p: usize) -> i32 { 1 }
    AddVectoredExceptionHandler(f: u32, h: usize) -> usize { h.max(1) }
    RemoveVectoredExceptionHandler(h: usize) -> u32 { 1 }
    RtlLookupFunctionEntry(pc: usize, b: *mut usize, h: usize) -> usize {
        let Some((m, _)) = MODULES.lock().unwrap().iter().find(|m| pc >= m.base && pc < m.base + m.size).map(|m| (m.base, 0)) else { return 0 };
        give(b, m);
        let d = m + pe(m) + 24 + 112 + 24;
        let (t, n) = (m + rd::<u32>(d) as usize, rd::<u32>(d + 4) as usize / 12);
        let (mut lo, mut hi) = (0, n);
        while lo < hi { let k = (lo + hi) / 2; let [s, e]: [u32; 2] = rd(t + k * 12); if pc - m < s as usize { hi = k; } else if pc - m >= e as usize { lo = k + 1; } else { return t + k * 12; } }
        0
    }
    RtlPcToFileHeader(pc: usize, b: *mut usize) -> usize { let m = MODULES.lock().unwrap().iter().find(|m| pc >= m.base && pc < m.base + m.size).map_or(0, |m| m.base); give(b, m); m }
    IsDebuggerPresent() -> i32 { 0 }
    IsProcessorFeaturePresent(f: u32) -> i32 { matches!(f, 2 | 3 | 6 | 8 | 9 | 10 | 12 | 13) as i32 }
    EncodePointer(p: usize) -> usize { p }
    DecodePointer(p: usize) -> usize { p }
    GetVersion() -> u32 { 0x4A65_000A }
    GetVersionExW(p: usize) -> i32 { (wr(p + 4, 10u32), wr(p + 8, 0u32), wr(p + 12, 19045u32), wr(p + 16, 2u32)); 1 }
    GetVersionExA(p: usize) -> i32 { GetVersionExW(p) }
    RtlGetVersion(p: usize) -> u32 { GetVersionExW(p); 0 }
    VerSetConditionMask(m: u64, t: u32, c: u8) -> u64 { m | 1 }

    // Randomness, registry (empty), system odds and ends
    ProcessPrng(b: *mut u8, n: usize) -> i32 { let mut k = 0; while k < n { let r = syscall(318, [b.add(k) as u64, (n - k) as u64, 0, 0, 0, 0]); if r == -4 { continue; } if r <= 0 { return 0; } k += r as usize; } 1 }
    BCryptGenRandom(h: H, b: *mut u8, n: u32, f: u32) -> u32 { if ProcessPrng(b, n as usize) != 0 { 0 } else { 0xC000_0001 } }
    SystemFunction036(b: *mut u8, n: u32) -> u8 { ProcessPrng(b, n as usize) as u8 }
    CryptGenRandom(h: H, n: u32, b: *mut u8) -> i32 { ProcessPrng(b, n as usize) }
    CryptAcquireContextA(h: *mut H, a: usize, b: usize, t: u32, f: u32) -> i32 { give(h, 1); 1 }
    CryptAcquireContextW(h: *mut H, a: usize, b: usize, t: u32, f: u32) -> i32 { give(h, 1); 1 }
    RegOpenKeyExW(k: H, s: W, o: u32, a: u32, r: *mut H) -> u32 { give(r, 0); 2 }
    RegOpenKeyExA(k: H, s: A, o: u32, a: u32, r: *mut H) -> u32 { give(r, 0); 2 }
    RegQueryValueExW(k: H, n: W, r: usize, t: usize, d: usize, l: usize) -> u32 { 2 }
    RegQueryValueExA(k: H, n: A, r: usize, t: usize, d: usize, l: usize) -> u32 { 2 }
    RegCreateKeyExW(k: H, s: W, r: u32, c: usize, o: u32, a: u32, x: usize, h: usize, d: usize) -> u32 { 5 }
    RegSetValueExW(k: H, n: W, r: u32, t: u32, d: usize, l: u32) -> u32 { 5 }
    RegCloseKey(k: H) -> u32 { 0 }
    GetProcessAffinityMask(h: H, a: *mut usize, b: *mut usize) -> i32 { give(a, 1); give(b, 1); 1 }
    GetPriorityClass(h: H) -> u32 { 32 }
    K32GetProcessMemoryInfo(h: H, p: usize, n: u32) -> i32 { std::ptr::write_bytes(p as *mut u8, 0, n as usize); wr(p, n); 1 }
    FindResourceW(m: H, n: W, t: W) -> usize { set_error(1812); 0 }
    FindResourceA(m: H, n: A, t: A) -> usize { set_error(1812); 0 }
    SearchPathW(p: W, f: W, e: W, n: u32, b: *mut u16, l: usize) -> u32 { let Ok((f, x)) = wname(f).and_then(|f| Ok((f, wname(e)?))) else { set_error(123); return 0 }; for d in [exe_dir(), absolute(".")].into_iter().chain(std::env::var("PATH").unwrap_or_default().split(':').map(String::from)) { for f in [f.clone(), format!("{f}{x}")] { if let Some(r) = real_case(&format!("{d}/{f}")) && fs::metadata(&r).is_ok_and(|m| m.is_file()) { return out_w(&windows_path(&absolute(&r)), b, n); } } } set_error(2); 0 }
}
/// Functions that only need to say yes, or no, or nothing.
fn more() -> Vec<(&'static str, usize)> {
    let mut v = Vec::new();
    for n in ["SetConsoleCtrlHandler", "SetConsoleCP", "SetConsoleOutputCP", "DeleteProcThreadAttributeList", "UpdateProcThreadAttribute", "SetThreadStackGuarantee", "DeleteCriticalSection", "ResumeThread", "SetThreadPriority", "SetPriorityClass", "SetProcessAffinityMask", "SetThreadAffinityMask", "HeapSetInformation", "SetErrorMode", "SetProcessShutdownParameters", "timeBeginPeriod", "timeEndPeriod", "VirtualLock", "VirtualUnlock", "SetSearchPathMode", "SetDllDirectoryW", "SetDefaultDllDirectories", "IsValidLocale", "RtlAddFunctionTable", "RtlDeleteFunctionTable", "CryptReleaseContext", "SetFileCompletionNotificationModes", "VerifyVersionInfoW"] { v.push((n, one as *const () as usize)); }
    for n in ["GetConsoleWindow", "GetThreadPriority", "SetThreadExecutionState", "CoInitialize", "CoInitializeEx", "CoUninitialize", "OleInitialize", "IsWow64Process", "GetThreadLocale", "InterlockedFlushSList", "SetThreadDescription", "AttachConsole", "AllocConsole", "FreeConsole", "InitCommonControls", "GetProcessHeaps", "QueueUserAPC"] { v.push((n, zero as *const () as usize)); }
    for n in ["OpenProcess", "OpenProcessToken", "CreateNamedPipeW", "ConnectNamedPipe", "DeviceIoControl", "CreateHardLinkW", "CreateSymbolicLinkW", "LockFileEx", "UnlockFileEx", "CreateToolhelp32Snapshot", "GetLogicalProcessorInformation", "GetLogicalProcessorInformationEx", "ReadProcessMemory", "WriteProcessMemory", "CancelIo", "CancelIoEx", "GetOverlappedResult", "GetTokenInformation", "LookupPrivilegeValueW", "AdjustTokenPrivileges", "LoadResource", "LockResource", "SizeofResource"] { v.push((n, unsupported as *const () as usize)); }
    let _ = fmt::format_a;
    v
}
