//! The C runtime Windows programs share (msvcrt, ucrtbase, vcruntime140).
use crate::{api, base::*, die, fmt, kernel::{self, alloc, release, resize, size_of_block}, variadic};
use std::{collections::HashMap, io::{Read, Write}, os::fd::FromRawFd, sync::{LazyLock, Mutex, atomic::{AtomicI32, AtomicUsize, Ordering::SeqCst}}};
use userland::{raw_console, set_console, syscall};

// ---- streams: programs hold the address of a 48-byte block; the state is kept here ----
struct Stream { fd: i32, out: Vec<u8>, inp: Vec<u8>, at: usize, eof: bool, err: bool, text: bool, line: bool }
#[repr(C, align(16))] struct Blocks([[u8; 48]; 3]);
static STD: Blocks = Blocks([[0; 48]; 3]);
static STREAMS: LazyLock<Mutex<HashMap<usize, Stream>>> = LazyLock::new(|| Mutex::new((0..3).map(|i| (std_stream(i), stream(i as i32, true, kernel::table as *const () as usize != 0 && tty(i as i32)))).collect()));
fn std_stream(i: usize) -> usize { &STD.0[i] as *const _ as usize }
fn tty(fd: i32) -> bool { let mut t = [0u8; 64]; syscall(16, [fd as u64, 0x5401, t.as_mut_ptr() as u64, 0, 0, 0]) == 0 }
fn stream(fd: i32, text: bool, line: bool) -> Stream { Stream { fd, out: vec![], inp: vec![], at: 0, eof: false, err: false, text, line } }
impl Stream {
    fn flush(&mut self) { let b = std::mem::take(&mut self.out); if put(self.fd, &b) < 0 { self.err = true; } }
    fn write(&mut self, b: &[u8]) {
        // Text streams store line ends the Windows way in files, but consoles don't need it.
        if self.text && self.fd > 2 { for c in b { if *c == b'\n' { self.out.push(b'\r'); } self.out.push(*c); } } else { self.out.extend_from_slice(b); }
        if self.fd == 2 || self.out.len() > 8192 || self.line && b.contains(&b'\n') { self.flush(); }
    }
    fn get(&mut self) -> Option<u8> {
        loop {
            if self.at >= self.inp.len() {
                if self.eof { return None; }
                self.inp.resize(4096, 0);
                let n = super::kernel::asking(self.fd, || loop { let n = syscall(0, [self.fd as u64, self.inp.as_mut_ptr() as u64, 4096, 0, 0, 0]); if n != -4 { break n; } });
                self.inp.truncate(n.max(0) as usize);
                self.at = 0;
                if n <= 0 { self.eof = n == 0; self.err |= n < 0; return None; }
            }
            let c = self.inp[self.at];
            self.at += 1;
            if !(self.text && c == b'\r') { return Some(c); }
        }
    }
    fn unget(&mut self, c: u8) { if self.at > 0 { self.at -= 1; self.inp[self.at] = c; } else { self.inp.insert(0, c); } self.eof = false; }
}
fn put(fd: i32, mut b: &[u8]) -> i32 { while !b.is_empty() { let r = syscall(1, [fd as u64, b.as_ptr() as u64, b.len() as u64, 0, 0, 0]); if r == -4 { continue; } if r < 0 { return -1; } b = &b[r as usize..]; } 0 }
fn on<T>(f: usize, bad: T, g: impl FnOnce(&mut Stream) -> T) -> T { match STREAMS.lock().unwrap().get_mut(&f) { Some(s) => g(s), None => bad } }
pub fn flush_all() { for s in STREAMS.lock().unwrap().values_mut() { s.flush(); } }
unsafe fn open(name: std::io::Result<String>, mode: &str) -> usize {
    let mut o = std::fs::OpenOptions::new();
    let plus = mode.contains('+');
    match mode.chars().next() { Some('r') => { o.read(true).write(plus); } Some('w') => { o.write(true).create(true).truncate(true).read(plus); } Some('a') => { o.append(true).create(true).read(plus); } _ => return 0 }
    match name.and_then(|n| o.open(path_in(&n))) {
        Ok(f) => { let fd = std::os::fd::IntoRawFd::into_raw_fd(f); unsafe { let p = alloc(48, true); STREAMS.lock().unwrap().insert(p, stream(fd, !mode.contains('b'), false)); p } }
        Err(e) => { set_errno(e.raw_os_error().unwrap_or(22)); 0 }
    }
}
thread_local! { static ERRNO: std::cell::UnsafeCell<i32> = const { std::cell::UnsafeCell::new(0) }; }
/// The two systems number the first 34 errors alike. Of the others only these ever come from Linux here.
/// Takes Linux's number. Windows' C library has no "not a folder" and no "is a folder" for a path: it says "not there" and "not allowed".
pub fn set_errno(e: i32) { let e = match e { 20 => 2, 21 => 13, 35 => 36, 36 => 38, 37 => 39, 38 => 40, 39 => 41, 84 => 42, e => e }; ERRNO.with(|p| unsafe { *p.get() = e }) }

/// Goes on with a name, or answers `bad` and remembers why, for C.
pub fn given<N, T>(n: std::io::Result<N>, bad: T, f: impl FnOnce(N) -> T) -> T { match n { Ok(n) => f(n), Err(e) => { set_errno(e.raw_os_error().unwrap_or(22)); bad } } }
/// 0, or -1 and why. The Windows functions below C's leave an error of their own behind as well.
fn did<T>(r: std::io::Result<T>) -> i32 { if let Err(e) = &r { set_errno(e.raw_os_error().unwrap_or(22)); } ok(r) - 1 }

static ATEXIT: Mutex<Vec<usize>> = Mutex::new(Vec::new());
fn at_exit() { loop { let f = ATEXIT.lock().unwrap().pop(); match f { Some(f) => { let f: extern "win64" fn() = unsafe { std::mem::transmute(f) }; f(); } None => break } } }
fn quit(c: i32) -> ! { at_exit(); flush_all(); std::process::exit(c) }
/// Argument and environment lists, narrow and wide, built once.
struct Lists { argc: i32, argv: usize, wargv: usize, env: usize, wenv: usize }
static LISTS: LazyLock<Lists> = LazyLock::new(|| unsafe {
    let list = |v: &[String], w: bool| { let p = alloc((v.len() + 1) * 8, true); for (i, s) in v.iter().enumerate() { let b: Vec<u8> = if w { wide(s).iter().flat_map(|c| c.to_le_bytes()).collect() } else { s.bytes().chain([0]).collect() }; let q = alloc(b.len(), false); std::ptr::copy_nonoverlapping(b.as_ptr(), q as *mut u8, b.len()); wr(p + i * 8, q); } p };
    let a = kernel::ARGS.get().unwrap();
    let e: Vec<String> = kernel::environment().iter().map(|(k, v)| format!("{k}={v}")).collect();
    Lists { argc: a.len() as i32, argv: list(a, false), wargv: list(a, true), env: list(&e, false), wenv: list(&e, true) }
});
static CELLS: [AtomicUsize; 12] = [const { AtomicUsize::new(0) }; 12];
fn cell(i: usize, v: usize) -> usize { CELLS[i].store(v, SeqCst); &CELLS[i] as *const _ as usize }
static FMODE: AtomicI32 = AtomicI32::new(0);
static COMMODE: AtomicI32 = AtomicI32::new(0);

/// Writes formatted text into a caller's buffer; returns the full length.
unsafe fn fit(s: &str, b: *mut u8, n: usize) -> i32 { unsafe { if !b.is_null() && n > 0 { let k = s.len().min(n - 1); std::ptr::copy_nonoverlapping(s.as_ptr(), b, k); *b.add(k) = 0; } } s.len() as i32 }
unsafe fn fit_w(s: &str, b: *mut u16, n: usize) -> i32 { let w: Vec<u16> = s.encode_utf16().collect(); unsafe { if !b.is_null() && n > 0 { let k = w.len().min(n - 1); std::ptr::copy_nonoverlapping(w.as_ptr(), b, k); *b.add(k) = 0; } } w.len() as i32 }
fn say(f: usize, s: &str) -> i32 { on(f, -1, |t| { t.write(s.as_bytes()); s.len() as i32 }) }
extern "win64" fn printf_(a: *const u64) -> i32 { unsafe { say(std_stream(1), &fmt::format_a(*a as A, a.add(1))) } }
extern "win64" fn wprintf_(a: *const u64) -> i32 { unsafe { say(std_stream(1), &fmt::format_w(*a as W, a.add(1))) } }
extern "win64" fn fprintf_(a: *const u64) -> i32 { unsafe { say(*a as usize, &fmt::format_a(*a.add(1) as A, a.add(2))) } }
extern "win64" fn fwprintf_(a: *const u64) -> i32 { unsafe { say(*a as usize, &fmt::format_w(*a.add(1) as W, a.add(2))) } }
extern "win64" fn sprintf_(a: *const u64) -> i32 { unsafe { fit(&fmt::format_a(*a.add(1) as A, a.add(2)), *a as _, usize::MAX) } }
extern "win64" fn snprintf_(a: *const u64) -> i32 { unsafe { fit(&fmt::format_a(*a.add(2) as A, a.add(3)), *a as _, *a.add(1) as usize) } }
extern "win64" fn sprintf_s_(a: *const u64) -> i32 { snprintf_(a) }
extern "win64" fn wsprintf_w_(a: *const u64) -> i32 { unsafe { fit_w(&fmt::format_w(*a.add(1) as W, a.add(2)), *a as _, 1025) } }
extern "win64" fn snwprintf_(a: *const u64) -> i32 { unsafe { fit_w(&fmt::format_w(*a.add(2) as W, a.add(3)), *a as _, *a.add(1) as usize) } }
extern "win64" fn sscanf_(a: *const u64) -> i32 { unsafe { scan(&astr(*a as A), &astr(*a.add(1) as A), a.add(2)) } }
extern "win64" fn scanf_(a: *const u64) -> i32 { unsafe { let mut l = String::new(); while l.trim().is_empty() { let mut b = vec![]; let more = on(std_stream(0), false, |s| { while let Some(c) = s.get() { b.push(c); if c == b'\n' { return true; } } !b.is_empty() }); if !more { return -1; } l = String::from_utf8_lossy(&b).into_owned(); } scan(&l, &astr(*a as A), a.add(1)) } }
extern "win64" fn open_(a: *const u64) -> i32 { unsafe { open_fd(aname(*a as A), *a.add(1) as i32) } }
extern "win64" fn wopen_(a: *const u64) -> i32 { unsafe { open_fd(wname(*a as W), *a.add(1) as i32) } }
variadic!(v_printf => printf_); variadic!(v_wprintf => wprintf_); variadic!(v_fprintf => fprintf_); variadic!(v_fwprintf => fwprintf_);
variadic!(v_sprintf => sprintf_); variadic!(v_snprintf => snprintf_); variadic!(v_sprintf_s => sprintf_s_); variadic!(v_wsprintf_w => wsprintf_w_);
variadic!(v_snwprintf => snwprintf_); variadic!(v_sscanf => sscanf_); variadic!(v_scanf => scanf_); variadic!(v_open => open_); variadic!(v_wopen => wopen_);

/// One character of UTF-8, as its size and its value. The errors are those `mbrtowc` has: -1 for wrong, -2 for not all there.
unsafe fn one_char(s: A, n: usize) -> Result<(usize, char), usize> {
    let b = unsafe { std::slice::from_raw_parts(s, n.min(4)) };
    let k = match b.first() { None => return Err(usize::MAX - 1), Some(0..0x80) => 1, Some(0xC2..0xE0) => 2, Some(0xE0..0xF0) => 3, Some(0xF0..0xF5) => 4, _ => return Err(usize::MAX) };
    match std::str::from_utf8(&b[..k.min(b.len())]) { Ok(t) => Ok((k, t.chars().next().unwrap())), Err(e) if b.len() < k && e.error_len().is_none() => Err(usize::MAX - 1), Err(_) => Err(usize::MAX) }
}
/// Copies text for the functions that check the room: 34 if there is too little, or as much as fits when `n` allows that.
unsafe fn checked<T: Copy>(got: *mut usize, d: *mut T, room: usize, mut t: Vec<T>, n: usize) -> i32 {
    unsafe {
        let end = t.pop().unwrap();
        if n != usize::MAX { t.truncate(n); }
        if d.is_null() { give(got, t.len() + 1); return 0; }
        if room == 0 { return 22; }
        let all = t.len() < room;
        if !all && n != usize::MAX { *d = end; give(got, 0); return 34; }
        t.truncate(room - 1);
        std::ptr::copy_nonoverlapping(t.as_ptr(), d, t.len());
        *d.add(t.len()) = end;
        give(got, t.len() + 1);
        if all { 0 } else { 80 }
    }
}
/// What `_stat64` tells about a file.
unsafe fn about(m: std::io::Result<std::fs::Metadata>, p: usize) -> i32 {
    use std::os::unix::fs::MetadataExt;
    let m = match m { Ok(m) => m, Err(e) => { set_errno(e.raw_os_error().unwrap_or(2)); return -1 } };
    let kind = match m.mode() >> 12 { 4 => 0x4000 | 0o111, 2 => 0x2000, 1 => 0x1000, _ => 0x8000 };
    unsafe {
        std::ptr::write_bytes(p as *mut u8, 0, 56);
        (wr(p + 6, (kind | m.mode() & 0o700 | (m.mode() & 0o700) >> 3 | (m.mode() & 0o700) >> 6) as u16), wr(p + 8, 1u16), wr(p + 24, m.len()));
        (wr(p + 32, m.atime()), wr(p + 40, m.mtime()), wr(p + 48, m.ctime()));
    }
    0
}
/// What the C library's search tells about a file, from what Windows' own search says.
unsafe fn found(h: usize, w: usize, p: usize) {
    unsafe {
        let t = |o: usize| rd::<u64>(w + o) as i64 / 10_000_000 - 11_644_473_600;
        (wr(p, rd::<u32>(w) & !0x80), wr(p + 8, t(4)), wr(p + 16, t(12)), wr(p + 24, t(20)), wr(p + 32, rd::<u32>(w + 32)));
        std::ptr::copy_nonoverlapping((w + 44) as *const u8, (p + 36) as *mut u8, 260);
    }
}
fn open_fd(p: std::io::Result<String>, f: i32) -> i32 {
    let l = f as u32 & 3 | if f & 8 != 0 { 0o2000 } else { 0 } | if f & 0x100 != 0 { 0o100 } else { 0 } | if f & 0x200 != 0 { 0o1000 } else { 0 } | if f & 0x400 != 0 { 0o200 } else { 0 };
    given(p, -1, |p| {
        let p = userland::cstr(&path_in(&p));
        let r = syscall(2, [p.as_ptr() as u64, l as u64, 0o666, 0, 0, 0]);
        if r < 0 { set_errno(-r as i32); -1 } else { r as i32 }
    })
}
/// The common scanf conversions: %d %i %u %x %f %s %c with sizes and widths.
unsafe fn scan(s: &str, f: &str, mut va: *const u64) -> i32 {
    let (b, f) = (s.as_bytes(), f.as_bytes());
    let (mut i, mut k, mut n) = (0, 0, 0);
    while k < f.len() {
        if f[k].is_ascii_whitespace() { while i < b.len() && b[i].is_ascii_whitespace() { i += 1; } k += 1; continue; }
        if f[k] != b'%' { if b.get(i) != Some(&f[k]) { return n; } i += 1; k += 1; continue; }
        k += 1;
        let skip = f.get(k) == Some(&b'*');
        if skip { k += 1; }
        let mut w = 0;
        while k < f.len() && f[k].is_ascii_digit() { w = w * 10 + (f[k] - 48) as usize; k += 1; }
        if w == 0 { w = usize::MAX; }
        let mut size = 4;
        while k < f.len() && b"hlLIz64".contains(&f[k]) { if f[k] == b'l' { size = if size == 4 { 5 } else { 8 }; } else if f[k] == b'h' { size /= 2; } else { size = 8; } k += 1; }
        let c = *f.get(k).unwrap_or(&0);
        k += 1;
        if c != b'c' { while i < b.len() && b[i].is_ascii_whitespace() { i += 1; } }
        if i >= b.len() { return if n == 0 { -1 } else { n }; }
        let st = i;
        let end = |i: usize| i < b.len() && i - st < w;
        let mut to = || unsafe { let p = *va; va = va.add(1); p as usize };
        unsafe { match c {
            b'd' | b'i' | b'u' | b'x' | b'X' => {
                let hex = matches!(c, b'x' | b'X');
                if end(i) && matches!(b[i], b'-' | b'+') { i += 1; }
                if hex && b[i..].starts_with(b"0x") { i += 2; }
                let d = i;
                while end(i) && if hex { b[i].is_ascii_hexdigit() } else { b[i].is_ascii_digit() } { i += 1; }
                if i == d { return n; }
                let v = i64::from_str_radix(&s[d..i], if hex { 16 } else { 10 }).unwrap_or(0);
                let v = if b[st] == b'-' { -v } else { v };
                if !skip { let p = to(); match size { 1 => wr(p, v as u8), 2 => wr(p, v as u16), 8 => wr(p, v), _ => wr(p, v as i32) } n += 1; }
            }
            b'f' | b'g' | b'e' => {
                while end(i) && (b[i].is_ascii_digit() || b"+-.eE".contains(&b[i])) { i += 1; }
                let Ok(v) = s[st..i].parse::<f64>() else { return n };
                if !skip { let p = to(); if size == 4 { wr(p, v as f32) } else { wr(p, v) } n += 1; }
            }
            b's' => { while end(i) && !b[i].is_ascii_whitespace() { i += 1; } if !skip { fit(&s[st..i], to() as _, usize::MAX); n += 1; } }
            b'c' => { let m = if w == usize::MAX { 1 } else { w }; let e = (i + m).min(b.len()); if !skip { std::ptr::copy_nonoverlapping(b[i..e].as_ptr(), to() as *mut u8, e - i); n += 1; } i = e; }
            _ => return n,
        } }
    }
    n
}
fn compare(a: &[u8], b: &[u8], fold: bool) -> i32 { let g = |v: &[u8]| if fold { v.to_ascii_lowercase() } else { v.to_vec() }; g(a).cmp(&g(b)) as i32 }
unsafe fn upto<'a>(p: A, n: usize) -> &'a [u8] { unsafe { let mut k = 0; while k < n && *p.add(k) != 0 { k += 1; } std::slice::from_raw_parts(p, k) } }
unsafe fn upto_w<'a>(p: W, n: usize) -> &'a [u16] { unsafe { let mut k = 0; while k < n && *p.add(k) != 0 { k += 1; } std::slice::from_raw_parts(p, k) } }
unsafe fn sort(p: *mut u8, n: usize, w: usize, f: usize) {
    if n < 2 || w == 0 { return; }
    let f: extern "win64" fn(*const u8, *const u8) -> i32 = unsafe { std::mem::transmute(f) };
    let all = unsafe { std::slice::from_raw_parts_mut(p, n * w) };
    let copy = all.to_vec();
    let mut order: Vec<usize> = (0..n).collect();
    // A comparison that contradicts itself must not bring the program down.
    fn merge(v: &mut Vec<usize>, less: &mut dyn FnMut(usize, usize) -> bool) { if v.len() < 2 { return; } let mut r = v.split_off(v.len() / 2); merge(v, less); merge(&mut r, less); let (l, mut o) = (std::mem::take(v), Vec::new()); let (mut i, mut j) = (0, 0); while i < l.len() && j < r.len() { if less(r[j], l[i]) { o.push(r[j]); j += 1; } else { o.push(l[i]); i += 1; } } o.extend(&l[i..]); o.extend(&r[j..]); *v = o; }
    merge(&mut order, &mut |a, b| f(copy[a * w..].as_ptr(), copy[b * w..].as_ptr()) < 0);
    for (to, from) in order.into_iter().enumerate() { all[to * w..(to + 1) * w].copy_from_slice(&copy[from * w..(from + 1) * w]); }
}
static LCONV: LazyLock<usize> = LazyLock::new(|| unsafe { let p = alloc(160, true); let dot = c".".as_ptr() as usize; let none = c"".as_ptr() as usize; wr(p, dot); for i in 1..10 { wr(p + i * 8, none); } p });
fn civil(t: i64) -> [i32; 9] {
    let (days, s) = (t.div_euclid(86400), t.rem_euclid(86400) as i32);
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let yday = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][m as usize - 1] + (doy - (153 * mp + 2) / 5) as i32 + (leap && m > 2) as i32;
    [s % 60, s / 60 % 60, s / 3600, (doy - (153 * mp + 2) / 5 + 1) as i32, m as i32 - 1, y as i32 - 1900, (days + 4).rem_euclid(7) as i32, yday, 0]
}
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
thread_local! { static SCRATCH: usize = unsafe { alloc(256, true) }; static TOKEN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

api! {
    // Memory
    malloc(n: usize) -> usize { alloc(n, false) }
    calloc(n: usize, m: usize) -> usize { match n.checked_mul(m) { Some(t) => alloc(t, true), None => 0 } }
    realloc(p: usize, n: usize) -> usize { if n == 0 && p != 0 { release(p); return 0; } resize(p, n, false) }
    free(p: usize) { release(p) }
    _msize(p: usize) -> usize { size_of_block(p) }
    _aligned_malloc(n: usize, a: usize) -> usize { let a = a.max(16); let p = libc::malloc(n + a + 16) as usize; let q = (p + 16 + a - 1) & !(a - 1); wr(q - 8, p); q }
    _aligned_free(p: usize) { if p != 0 { libc::free(rd::<usize>(p - 8) as _) } }
    memcpy(d: *mut u8, s: *const u8, n: usize) -> *mut u8 { std::ptr::copy(s, d, n); d }
    memmove(d: *mut u8, s: *const u8, n: usize) -> *mut u8 { std::ptr::copy(s, d, n); d }
    memcpy_s(d: *mut u8, m: usize, s: *const u8, n: usize) -> i32 { if n > m { return 34; } std::ptr::copy(s, d, n); 0 }
    memset(d: *mut u8, c: i32, n: usize) -> *mut u8 { std::ptr::write_bytes(d, c as u8, n); d }
    memcmp(a: *const u8, b: *const u8, n: usize) -> i32 { compare(std::slice::from_raw_parts(a, n), std::slice::from_raw_parts(b, n), false) }
    memchr(a: *const u8, c: i32, n: usize) -> usize { std::slice::from_raw_parts(a, n).iter().position(|x| *x == c as u8).map_or(0, |i| a as usize + i) }

    // Text
    strlen(s: A) -> usize { alen(s) }
    strnlen(s: A, n: usize) -> usize { upto(s, n).len() }
    wcslen(s: W) -> usize { wlen(s) }
    wcsnlen(s: W, n: usize) -> usize { upto_w(s, n).len() }
    strcpy(d: *mut u8, s: A) -> *mut u8 { std::ptr::copy(s, d, alen(s) + 1); d }
    strncpy(d: *mut u8, s: A, n: usize) -> *mut u8 { let t = upto(s, n); std::ptr::copy(t.as_ptr(), d, t.len()); std::ptr::write_bytes(d.add(t.len()), 0, n - t.len()); d }
    strcpy_s(d: *mut u8, n: usize, s: A) -> i32 { let l = alen(s) + 1; if l > n { if n > 0 { *d = 0; } return 34; } std::ptr::copy(s, d, l); 0 }
    strncpy_s(d: *mut u8, n: usize, s: A, c: usize) -> i32 { let t = upto(s, c); if t.len() >= n { *d = 0; return 34; } std::ptr::copy(t.as_ptr(), d, t.len()); *d.add(t.len()) = 0; 0 }
    strcat(d: *mut u8, s: A) -> *mut u8 { std::ptr::copy(s, d.add(alen(d)), alen(s) + 1); d }
    strcat_s(d: *mut u8, n: usize, s: A) -> i32 { if alen(d) + alen(s) >= n { return 34; } strcat(d, s); 0 }
    strncat(d: *mut u8, s: A, n: usize) -> *mut u8 { let t = upto(s, n); let e = d.add(alen(d)); std::ptr::copy(t.as_ptr(), e, t.len()); *e.add(t.len()) = 0; d }
    wcscpy(d: *mut u16, s: W) -> *mut u16 { std::ptr::copy(s, d, wlen(s) + 1); d }
    wcscpy_s(d: *mut u16, n: usize, s: W) -> i32 { let l = wlen(s) + 1; if l > n { return 34; } std::ptr::copy(s, d, l); 0 }
    wcsncpy(d: *mut u16, s: W, n: usize) -> *mut u16 { let t = upto_w(s, n); std::ptr::copy(t.as_ptr(), d, t.len()); std::ptr::write_bytes(d.add(t.len()), 0, n - t.len()); d }
    wcscat(d: *mut u16, s: W) -> *mut u16 { std::ptr::copy(s, d.add(wlen(d)), wlen(s) + 1); d }
    strcmp(a: A, b: A) -> i32 { compare(upto(a, usize::MAX), upto(b, usize::MAX), false) }
    strncmp(a: A, b: A, n: usize) -> i32 { compare(upto(a, n), upto(b, n), false) }
    strcoll(a: A, b: A) -> i32 { strcmp(a, b) }
    _stricmp(a: A, b: A) -> i32 { compare(upto(a, usize::MAX), upto(b, usize::MAX), true) }
    _strnicmp(a: A, b: A, n: usize) -> i32 { compare(upto(a, n), upto(b, n), true) }
    wcscmp(a: W, b: W) -> i32 { upto_w(a, usize::MAX).cmp(upto_w(b, usize::MAX)) as i32 }
    wcsncmp(a: W, b: W, n: usize) -> i32 { upto_w(a, n).cmp(upto_w(b, n)) as i32 }
    _wcsicmp(a: W, b: W) -> i32 { wstr(a).to_lowercase().cmp(&wstr(b).to_lowercase()) as i32 }
    _wcsnicmp(a: W, b: W, n: usize) -> i32 { let g = |p| String::from_utf16_lossy(upto_w(p, n)).to_lowercase(); g(a).cmp(&g(b)) as i32 }
    strchr(s: A, c: i32) -> usize { let l = alen(s); std::slice::from_raw_parts(s, l + 1).iter().position(|x| *x == c as u8).map_or(0, |i| s as usize + i) }
    strrchr(s: A, c: i32) -> usize { let l = alen(s); std::slice::from_raw_parts(s, l + 1).iter().rposition(|x| *x == c as u8).map_or(0, |i| s as usize + i) }
    wcschr(s: W, c: u16) -> usize { let l = wlen(s); std::slice::from_raw_parts(s, l + 1).iter().position(|x| *x == c).map_or(0, |i| s as usize + i * 2) }
    wcsrchr(s: W, c: u16) -> usize { let l = wlen(s); std::slice::from_raw_parts(s, l + 1).iter().rposition(|x| *x == c).map_or(0, |i| s as usize + i * 2) }
    strstr(a: A, b: A) -> usize { let (x, y) = (upto(a, usize::MAX), upto(b, usize::MAX)); if y.is_empty() { return a as usize; } x.windows(y.len()).position(|w| w == y).map_or(0, |i| a as usize + i) }
    wcsstr(a: W, b: W) -> usize { let (x, y) = (upto_w(a, usize::MAX), upto_w(b, usize::MAX)); if y.is_empty() { return a as usize; } x.windows(y.len()).position(|w| w == y).map_or(0, |i| a as usize + i * 2) }
    strspn(a: A, b: A) -> usize { let y = upto(b, usize::MAX); upto(a, usize::MAX).iter().take_while(|c| y.contains(c)).count() }
    strcspn(a: A, b: A) -> usize { let y = upto(b, usize::MAX); upto(a, usize::MAX).iter().take_while(|c| !y.contains(c)).count() }
    strpbrk(a: A, b: A) -> usize { let n = strcspn(a, b); if *a.add(n) == 0 { 0 } else { a as usize + n } }
    strtok(s: *mut u8, d: A) -> usize { let p = if s.is_null() { TOKEN.with(|t| t.get()) } else { s as usize }; if p == 0 { return 0; } let p = p + strspn(p as A, d); if rd::<u8>(p) == 0 { TOKEN.with(|t| t.set(0)); return 0; } let e = p + strcspn(p as A, d); TOKEN.with(|t| t.set(if rd::<u8>(e) == 0 { 0 } else { wr(e, 0u8); e + 1 })); p }
    strtok_s(s: *mut u8, d: A, c: *mut usize) -> usize { let p = if s.is_null() { *c } else { s as usize }; if p == 0 { return 0; } let p = p + strspn(p as A, d); if rd::<u8>(p) == 0 { *c = 0; return 0; } let e = p + strcspn(p as A, d); *c = if rd::<u8>(e) == 0 { 0 } else { wr(e, 0u8); e + 1 }; p }
    _strdup(s: A) -> usize { let l = alen(s) + 1; let p = alloc(l, false); std::ptr::copy_nonoverlapping(s, p as *mut u8, l); p }
    _wcsdup(s: W) -> usize { let l = wlen(s) + 1; let p = alloc(l * 2, false); std::ptr::copy_nonoverlapping(s, p as *mut u16, l); p }
    _strlwr(s: *mut u8) -> *mut u8 { std::slice::from_raw_parts_mut(s, alen(s)).make_ascii_lowercase(); s }
    _strupr(s: *mut u8) -> *mut u8 { std::slice::from_raw_parts_mut(s, alen(s)).make_ascii_uppercase(); s }
    strerror_s(b: *mut u8, n: usize, e: i32) -> i32 { if b.is_null() || n == 0 { return 22; } fit(&astr(strerror(e) as A), b, n); 0 }
    strerror(n: i32) -> usize { let n = match n { 36 => 35, 38 => 36, 39 => 37, 40 => 38, 41 => 39, 42 => 84, n => n }; let s = std::io::Error::from_raw_os_error(n).to_string(); SCRATCH.with(|p| { fit(s.split(" (os").next().unwrap(), *p as _, 256); *p }) }
    toupper(c: i32) -> i32 { if (97..=122).contains(&c) { c - 32 } else { c } }
    tolower(c: i32) -> i32 { if (65..=90).contains(&c) { c + 32 } else { c } }
    towupper(c: u16) -> u16 { char::from_u32(c as u32).and_then(|c| c.to_uppercase().next()).map_or(c, |c| c as u32 as u16) }
    towlower(c: u16) -> u16 { char::from_u32(c as u32).and_then(|c| c.to_lowercase().next()).map_or(c, |c| c as u32 as u16) }
    isalpha(c: i32) -> i32 { (c as u8).is_ascii_alphabetic() as i32 }
    isdigit(c: i32) -> i32 { (c as u8).is_ascii_digit() as i32 }
    isalnum(c: i32) -> i32 { (c as u8).is_ascii_alphanumeric() as i32 }
    isspace(c: i32) -> i32 { matches!(c, 9..=13 | 32) as i32 }
    isupper(c: i32) -> i32 { (c as u8).is_ascii_uppercase() as i32 }
    islower(c: i32) -> i32 { (c as u8).is_ascii_lowercase() as i32 }
    ispunct(c: i32) -> i32 { (c as u8).is_ascii_punctuation() as i32 }
    isxdigit(c: i32) -> i32 { (c as u8).is_ascii_hexdigit() as i32 }
    isprint(c: i32) -> i32 { (32..127).contains(&c) as i32 }
    iscntrl(c: i32) -> i32 { (c as u8).is_ascii_control() as i32 }
    iswspace(c: u16) -> i32 { char::from_u32(c as u32).is_some_and(|c| c.is_whitespace()) as i32 }
    iswdigit(c: u16) -> i32 { (48..58).contains(&c) as i32 }
    iswalpha(c: u16) -> i32 { char::from_u32(c as u32).is_some_and(|c| c.is_alphabetic()) as i32 }
    iswalnum(c: u16) -> i32 { char::from_u32(c as u32).is_some_and(|c| c.is_alphanumeric()) as i32 }

    // Numbers
    atoi(s: A) -> i32 { libc::strtoll(s, std::ptr::null_mut(), 10) as i32 }
    atol(s: A) -> i32 { libc::strtoll(s, std::ptr::null_mut(), 10) as i32 }
    _atoi64(s: A) -> i64 { libc::strtoll(s, std::ptr::null_mut(), 10) }
    atoll(s: A) -> i64 { libc::strtoll(s, std::ptr::null_mut(), 10) }
    atof(s: A) -> f64 { libc::strtod(s, std::ptr::null_mut()) }
    strtod(s: A, e: *mut *mut u8) -> f64 { libc::strtod(s, e) }
    strtof(s: A, e: *mut *mut u8) -> f32 { libc::strtod(s, e) as f32 }
    strtol(s: A, e: *mut *mut u8, b: i32) -> i32 { libc::strtoll(s, e, b).clamp(i32::MIN as i64, i32::MAX as i64) as i32 }
    strtoul(s: A, e: *mut *mut u8, b: i32) -> u32 { libc::strtoull(s, e, b).min(u32::MAX as u64) as u32 }
    strtoll(s: A, e: *mut *mut u8, b: i32) -> i64 { libc::strtoll(s, e, b) }
    _strtoi64(s: A, e: *mut *mut u8, b: i32) -> i64 { libc::strtoll(s, e, b) }
    strtoull(s: A, e: *mut *mut u8, b: i32) -> u64 { libc::strtoull(s, e, b) }
    _strtoui64(s: A, e: *mut *mut u8, b: i32) -> u64 { libc::strtoull(s, e, b) }
    _wtoi(s: W) -> i32 { let c = userland::cstr(&wstr(s)); libc::strtoll(c.as_ptr(), std::ptr::null_mut(), 10) as i32 }
    _itoa(v: i32, b: *mut u8, r: i32) -> *mut u8 { let s = match r { 16 => format!("{v:x}"), 2 => format!("{v:b}"), 8 => format!("{v:o}"), _ => v.to_string() }; fit(&s, b, usize::MAX); b }
    abs(v: i32) -> i32 { v.wrapping_abs() }
    labs(v: i32) -> i32 { v.wrapping_abs() }
    rand() -> i32 { let s = CELLS[11].load(SeqCst).wrapping_mul(214_013).wrapping_add(2_531_011) & 0xFFFF_FFFF; CELLS[11].store(s, SeqCst); (s >> 16 & 0x7FFF) as i32 }
    srand(s: u32) { CELLS[11].store(s as usize, SeqCst) }
    rand_s(p: *mut u32) -> i32 { if kernel::ProcessPrng(p as *mut u8, 4) != 0 { 0 } else { 22 } }
    _byteswap_ushort(n: u16) -> u16 { n.swap_bytes() }
    _byteswap_ulong(n: u32) -> u32 { n.swap_bytes() }
    qsort(p: *mut u8, n: usize, w: usize, f: usize) { sort(p, n, w, f) }
    bsearch(k: *const u8, p: *const u8, n: usize, w: usize, f: usize) -> usize { let f: extern "win64" fn(*const u8, *const u8) -> i32 = std::mem::transmute(f); let (mut lo, mut hi) = (0, n); while lo < hi { let m = (lo + hi) / 2; let q = p.add(m * w); match f(k, q) { 0 => return q as usize, c if c < 0 => hi = m, _ => lo = m + 1 } } 0 }
    sin(x: f64) -> f64 { x.sin() }
    cos(x: f64) -> f64 { x.cos() }
    tan(x: f64) -> f64 { x.tan() }
    asin(x: f64) -> f64 { x.asin() }
    acos(x: f64) -> f64 { x.acos() }
    atan(x: f64) -> f64 { x.atan() }
    atan2(y: f64, x: f64) -> f64 { y.atan2(x) }
    sinh(x: f64) -> f64 { x.sinh() }
    cosh(x: f64) -> f64 { x.cosh() }
    tanh(x: f64) -> f64 { x.tanh() }
    exp(x: f64) -> f64 { x.exp() }
    log(x: f64) -> f64 { x.ln() }
    log10(x: f64) -> f64 { x.log10() }
    log2(x: f64) -> f64 { x.log2() }
    pow(x: f64, y: f64) -> f64 { x.powf(y) }
    sqrt(x: f64) -> f64 { x.sqrt() }
    cbrt(x: f64) -> f64 { x.cbrt() }
    hypot(x: f64, y: f64) -> f64 { x.hypot(y) }
    fabs(x: f64) -> f64 { x.abs() }
    floor(x: f64) -> f64 { x.floor() }
    ceil(x: f64) -> f64 { x.ceil() }
    round(x: f64) -> f64 { x.round() }
    trunc(x: f64) -> f64 { x.trunc() }
    fmod(x: f64, y: f64) -> f64 { x % y }
    modf(x: f64, i: *mut f64) -> f64 { *i = x.trunc(); x - x.trunc() }
    ldexp(x: f64, e: i32) -> f64 { x * 2f64.powi(e) }
    frexp(x: f64, e: *mut i32) -> f64 { if x == 0.0 || !x.is_finite() { *e = 0; return x; } let k = x.abs().log2().floor() as i32 + 1; let m = x / 2f64.powi(k); if m.abs() >= 1.0 { *e = k + 1; m / 2.0 } else { *e = k; m } }
    sinf(x: f32) -> f32 { x.sin() }
    cosf(x: f32) -> f32 { x.cos() }
    tanf(x: f32) -> f32 { x.tan() }
    atan2f(y: f32, x: f32) -> f32 { y.atan2(x) }
    expf(x: f32) -> f32 { x.exp() }
    logf(x: f32) -> f32 { x.ln() }
    powf(x: f32, y: f32) -> f32 { x.powf(y) }
    sqrtf(x: f32) -> f32 { x.sqrt() }
    floorf(x: f32) -> f32 { x.floor() }
    ceilf(x: f32) -> f32 { x.ceil() }
    fmodf(x: f32, y: f32) -> f32 { x % y }
    _isnan(x: f64) -> i32 { x.is_nan() as i32 }
    _finite(x: f64) -> i32 { x.is_finite() as i32 }
    _dclass(x: f64) -> i16 { if x.is_nan() { 2 } else if x.is_infinite() { 1 } else if x == 0.0 { 0 } else if x.is_subnormal() { -2 } else { -1 } }

    // Streams
    __acrt_iob_func(i: u32) -> usize { std_stream(i as usize) }
    __iob_func() -> usize { std_stream(0) }
    fopen(n: A, m: A) -> usize { open(aname(n), &astr(m)) }
    _wfopen(n: W, m: W) -> usize { open(wname(n), &wstr(m)) }
    _fsopen(n: A, m: A, share: i32) -> usize { open(aname(n), &astr(m)) }
    freopen_s(o: *mut usize, n: A, m: A, f: usize) -> i32 {
        // The stream stays the same and gets another file.
        let new = open(aname(n), &astr(m));
        if new == 0 { *o = 0; return *_errno(); }
        let s = STREAMS.lock().unwrap().remove(&new).unwrap();
        release(new);
        *o = f;
        let old = on(f, -1, |t| { t.flush(); let old = t.fd; (t.fd, t.text, t.inp, t.at, t.eof, t.err) = (s.fd, s.text, vec![], 0, false, false); old });
        // The first three keep their numbers, because other programs are started with them.
        if (0..3).contains(&old) { syscall(33, [s.fd as u64, old as u64, 0, 0, 0, 0]); syscall(3, [s.fd as u64, 0, 0, 0, 0, 0]); on(f, (), |t| t.fd = old); } else if old >= 0 { syscall(3, [old as u64, 0, 0, 0, 0, 0]); }
        0
    }
    _fdopen(d: i32, m: A) -> usize { if syscall(72, [d as u64, 1, 0, 0, 0, 0]) < 0 { set_errno(9); return 0; } let p = alloc(48, true); STREAMS.lock().unwrap().insert(p, stream(d, !astr(m).contains('b'), false)); p }
    _sopen_s(d: *mut i32, n: A, f: i32, share: i32, mode: i32) -> i32 { *d = open_fd(aname(n), f); if *d < 0 { *_errno() } else { 0 } }
    _chsize_s(d: i32, n: i64) -> i32 { let r = syscall(77, [d as u64, n as u64, 0, 0, 0, 0]); if r < 0 { set_errno(-r as i32); -r as i32 } else { 0 } }
    _stat64(p: A, o: usize) -> i32 { about(apath(p).and_then(std::fs::metadata), o) }
    _fstat64(d: i32, o: usize) -> i32 { about(std::mem::ManuallyDrop::new(std::fs::File::from_raw_fd(if d < 0 { set_errno(9); return -1 } else { d })).metadata(), o) }
    _fullpath(b: *mut u8, p: A, n: usize) -> usize { given(aname(p), 0, |p| { let s = windows_path(&absolute(&unix_path(&p))); let (b, n) = if b.is_null() { (alloc(s.len() + 1, true) as *mut u8, s.len() + 1) } else { (b, n) }; if s.len() >= n { set_errno(34); return 0; } fit(&s, b, n); b as usize }) }
    _findfirst64i32(p: A, o: usize) -> usize { let mut w = [0u64; 40]; let h = kernel::FindFirstFileA(p, w.as_mut_ptr() as usize); if h == usize::MAX { set_errno(if last_error() == 123 { 84 } else { 2 }); } else { found(h, w.as_ptr() as usize, o); } h }
    _findnext64i32(h: usize, o: usize) -> i32 { let mut w = [0u64; 40]; if kernel::FindNextFileA(h, w.as_mut_ptr() as usize) == 0 { set_errno(2); return -1; } found(h, w.as_ptr() as usize, o); 0 }
    _findclose(h: usize) -> i32 { kernel::FindClose(h) - 1 }
    fopen_s(f: *mut usize, n: A, m: A) -> i32 { *f = open(aname(n), &astr(m)); if *f == 0 { *_errno() } else { 0 } }
    _wfopen_s(f: *mut usize, n: W, m: W) -> i32 { *f = open(wname(n), &wstr(m)); if *f == 0 { *_errno() } else { 0 } }
    fclose(f: usize) -> i32 { let Some(mut s) = STREAMS.lock().unwrap().remove(&f) else { return -1 }; s.flush(); if s.fd > 2 { drop(std::fs::File::from_raw_fd(s.fd)); release(f); } 0 }
    fflush(f: usize) -> i32 { if f == 0 { flush_all(); 0 } else { on(f, -1, |s| { s.flush(); 0 }) } }
    fwrite(b: *const u8, w: usize, n: usize, f: usize) -> usize { if w == 0 { return 0; } on(f, 0, |s| { s.write(std::slice::from_raw_parts(b, w * n)); n }) }
    fread(b: *mut u8, w: usize, n: usize, f: usize) -> usize { if w == 0 { return 0; } on(f, 0, |s| { let mut k = 0; while k < w * n { match s.get() { Some(c) => { *b.add(k) = c; k += 1; } None => break } } k / w }) }
    fgetc(f: usize) -> i32 { on(f, -1, |s| s.get().map_or(-1, |c| c as i32)) }
    getc(f: usize) -> i32 { fgetc(f) }
    getchar() -> i32 { fflush(std_stream(1)); fgetc(std_stream(0)) }
    ungetc(c: i32, f: usize) -> i32 { on(f, -1, |s| { s.unget(c as u8); c }) }
    fgets(b: *mut u8, n: i32, f: usize) -> *mut u8 { if f == std_stream(0) { fflush(std_stream(1)); } on(f, std::ptr::null_mut(), |s| { let mut k = 0; while k + 1 < n as usize { match s.get() { Some(c) => { *b.add(k) = c; k += 1; if c == b'\n' { break; } } None => break } } if k == 0 { return std::ptr::null_mut(); } *b.add(k) = 0; b }) }
    fputc(c: i32, f: usize) -> i32 { on(f, -1, |s| { s.write(&[c as u8]); c & 255 }) }
    putc(c: i32, f: usize) -> i32 { fputc(c, f) }
    putchar(c: i32) -> i32 { fputc(c, std_stream(1)) }
    fputs(t: A, f: usize) -> i32 { on(f, -1, |s| { s.write(upto(t, usize::MAX)); 0 }) }
    fputws(t: W, f: usize) -> i32 { say(f, &wstr(t)) }
    puts(t: A) -> i32 { on(std_stream(1), -1, |s| { s.write(&[upto(t, usize::MAX), b"\n"].concat()); 0 }) }
    _putws(t: W) -> i32 { say(std_stream(1), &(wstr(t) + "\n")) }
    perror(t: A) { let e = astr(strerror(*_errno()) as A); say(std_stream(2), &format!("{}: {e}\n", astr(t))); }
    feof(f: usize) -> i32 { on(f, 0, |s| (s.eof && s.at >= s.inp.len()) as i32) }
    ferror(f: usize) -> i32 { on(f, 0, |s| s.err as i32) }
    clearerr(f: usize) { on(f, (), |s| { s.err = false; s.eof = false; }) }
    fseek(f: usize, o: i32, h: i32) -> i32 { _fseeki64(f, o as i64, h) }
    _fseeki64(f: usize, o: i64, h: i32) -> i32 { on(f, -1, |s| { s.flush(); let o = if h == 1 { o - (s.inp.len() - s.at) as i64 } else { o }; s.inp.clear(); s.at = 0; s.eof = false; if syscall(8, [s.fd as u64, o as u64, h as u64, 0, 0, 0]) < 0 { -1 } else { 0 } }) }
    ftell(f: usize) -> i32 { _ftelli64(f) as i32 }
    _ftelli64(f: usize) -> i64 { on(f, -1, |s| { s.flush(); let p = syscall(8, [s.fd as u64, 0, 1, 0, 0, 0]); if p < 0 { -1 } else { p - (s.inp.len() - s.at) as i64 } }) }
    rewind(f: usize) { _fseeki64(f, 0, 0); }
    setvbuf(f: usize, b: usize, m: i32, n: usize) -> i32 { if m == 4 { on(f, (), |s| { s.flush(); s.line = true; }); } 0 }
    setbuf(f: usize, b: usize) {}
    _fileno(f: usize) -> i32 { on(f, -1, |s| s.fd) }
    _isatty(d: i32) -> i32 { tty(d) as i32 }
    _setmode(d: i32, m: i32) -> i32 { for s in STREAMS.lock().unwrap().values_mut() { if s.fd == d { s.text = m & 0x8000 == 0; } } 0x4000 }
    _get_osfhandle(d: i32) -> usize { if (0..3).contains(&d) { kernel::GetStdHandle(-10 - d) } else { kernel::handle_for_fd(d) } }
    _open_osfhandle(h: usize, f: i32) -> i32 { kernel::fd(h).unwrap_or(-1) }
    _close(d: i32) -> i32 { syscall(3, [d as u64, 0, 0, 0, 0, 0]) as i32 }
    _read(d: i32, b: *mut u8, n: u32) -> i32 { super::kernel::asking(d, || syscall(0, [d as u64, b as u64, n as u64, 0, 0, 0])).max(-1) as i32 }
    _write(d: i32, b: *const u8, n: u32) -> i32 { flush_all(); syscall(1, [d as u64, b as u64, n as u64, 0, 0, 0]).max(-1) as i32 }
    _lseek(d: i32, o: i32, h: i32) -> i32 { syscall(8, [d as u64, o as i64 as u64, h as u64, 0, 0, 0]).max(-1) as i32 }
    _lseeki64(d: i32, o: i64, h: i32) -> i64 { syscall(8, [d as u64, o as u64, h as u64, 0, 0, 0]).max(-1) }
    _access(p: A, m: i32) -> i32 { did(apath(p).and_then(std::fs::metadata)) }
    remove(p: A) -> i32 { did(apath(p).and_then(std::fs::remove_file)) }
    _unlink(p: A) -> i32 { remove(p) }
    rename(a: A, b: A) -> i32 { did(kernel::moved(apath(a), apath(b), false)) }
    _mkdir(p: A) -> i32 { did(apath(p).and_then(std::fs::create_dir)) }
    _getcwd(b: *mut u8, n: i32) -> usize { let s = windows_path(&absolute(".")); let b = if b.is_null() { alloc(s.len() + 1, true) as *mut u8 } else { b }; fit(&s, b, usize::MAX); b as usize }
    _chdir(p: A) -> i32 { did(apath(p).and_then(userland::enter)) }
    system(c: A) -> i32 { if c.is_null() { return 1; } flush_all(); let s = match aname(c) { Ok(s) => s, Err(_) => { set_errno(84); return -1 } }; if s.trim() == "cls" { print!("\x1b[H\x1b[2J"); let _ = std::io::stdout().flush(); return 0; } if s.trim() == "pause" { print!("Press any key to continue . . . "); let _ = std::io::stdout().flush(); _getch(); println!(); return 0; } std::process::Command::new("/axiom/shell").args(["-c", &s]).status().ok().and_then(|s| s.code()).unwrap_or(-1) }
    _getch() -> i32 { flush_all(); let old = raw_console(false); let mut b = [0u8]; let n = std::io::stdin().read(&mut b); if let Some(o) = old { set_console(&o); } if matches!(n, Ok(1)) { b[0] as i32 } else { -1 } }
    _getche() -> i32 { let c = _getch(); putchar(c); c }
    _kbhit() -> i32 { let old = raw_console(false); let mut n = 0u32; syscall(16, [0, 0x541B, &mut n as *mut _ as u64, 0, 0, 0]); if let Some(o) = old { set_console(&o); } (n > 0) as i32 }
    vprintf(f: A, v: *const u64) -> i32 { say(std_stream(1), &fmt::format_a(f, v)) }
    vfprintf(s: usize, f: A, v: *const u64) -> i32 { say(s, &fmt::format_a(f, v)) }
    vsprintf(b: *mut u8, f: A, v: *const u64) -> i32 { fit(&fmt::format_a(f, v), b, usize::MAX) }
    vsnprintf(b: *mut u8, n: usize, f: A, v: *const u64) -> i32 { fit(&fmt::format_a(f, v), b, n) }
    _vsnprintf(b: *mut u8, n: usize, f: A, v: *const u64) -> i32 { let s = fmt::format_a(f, v); let r = fit(&s, b, n); if s.len() > n { -1 } else { r } }
    _vsnwprintf(b: *mut u16, n: usize, f: W, v: *const u64) -> i32 { fit_w(&fmt::format_w(f, v), b, n) }
    __stdio_common_vfprintf(o: u64, s: usize, f: A, l: usize, v: *const u64) -> i32 { say(s, &fmt::format_a(f, v)) }
    __stdio_common_vfwprintf(o: u64, s: usize, f: W, l: usize, v: *const u64) -> i32 { say(s, &fmt::format_w(f, v)) }
    __stdio_common_vfprintf_s(o: u64, s: usize, f: A, l: usize, v: *const u64) -> i32 { say(s, &fmt::format_a(f, v)) }
    __stdio_common_vsprintf(o: u64, b: *mut u8, n: usize, f: A, l: usize, v: *const u64) -> i32 { fit(&fmt::format_a(f, v), b, n) }
    __stdio_common_vsprintf_s(o: u64, b: *mut u8, n: usize, f: A, l: usize, v: *const u64) -> i32 { fit(&fmt::format_a(f, v), b, n) }
    __stdio_common_vsnprintf_s(o: u64, b: *mut u8, n: usize, c: usize, f: A, l: usize, v: *const u64) -> i32 { fit(&fmt::format_a(f, v), b, n.min(c.saturating_add(1))) }
    __stdio_common_vswprintf(o: u64, b: *mut u16, n: usize, f: W, l: usize, v: *const u64) -> i32 { fit_w(&fmt::format_w(f, v), b, n) }
    __stdio_common_vswprintf_s(o: u64, b: *mut u16, n: usize, f: W, l: usize, v: *const u64) -> i32 { fit_w(&fmt::format_w(f, v), b, n) }
    __stdio_common_vsscanf(o: u64, b: A, n: usize, f: A, l: usize, v: *const u64) -> i32 { scan(&String::from_utf8_lossy(upto(b, n)), &astr(f), v) }

    // Starting and stopping
    __getmainargs(c: *mut i32, a: *mut usize, e: *mut usize, w: i32, s: usize) -> i32 { *c = LISTS.argc; *a = LISTS.argv; *e = LISTS.env; 0 }
    __wgetmainargs(c: *mut i32, a: *mut usize, e: *mut usize, w: i32, s: usize) -> i32 { *c = LISTS.argc; *a = LISTS.wargv; *e = LISTS.wenv; 0 }
    __p___argc() -> usize { cell(0, LISTS.argc as usize) }
    __p___argv() -> usize { cell(1, LISTS.argv) }
    __p___wargv() -> usize { cell(2, LISTS.wargv) }
    __p__environ() -> usize { cell(3, LISTS.env) }
    __p__fmode() -> usize { &FMODE as *const _ as usize }
    __p__commode() -> usize { &COMMODE as *const _ as usize }
    __p__acmdln() -> usize { cell(4, kernel::GetCommandLineA() as usize) }
    _get_initial_narrow_environment() -> usize { LISTS.env }
    _get_initial_wide_environment() -> usize { LISTS.wenv }
    _get_narrow_winmain_command_line() -> A { let p = kernel::GetCommandLineA(); let s = astr(p); let n = if let Some(r) = s.strip_prefix('"') { r.find('"').map_or(s.len(), |i| i + 2) } else { s.find(' ').unwrap_or(s.len()) }; let n = n + s[n..].len() - s[n..].trim_start().len(); p.add(n) }
    _get_wide_winmain_command_line() -> W { let p = kernel::GetCommandLineW(); let s = wstr(p); let n = if let Some(r) = s.strip_prefix('"') { r.find('"').map_or(s.len(), |i| i + 2) } else { s.find(' ').unwrap_or(s.len()) }; let n = n + s[n..].len() - s[n..].trim_start().len(); p.add(s[..n].encode_utf16().count()) }
    _initterm(a: usize, b: usize) { let mut p = a; while p < b { let f = rd::<usize>(p); if f != 0 { let f: extern "win64" fn() = std::mem::transmute(f); f(); } p += 8; } }
    _initterm_e(a: usize, b: usize) -> i32 { let mut p = a; while p < b { let f = rd::<usize>(p); if f != 0 { let f: extern "win64" fn() -> i32 = std::mem::transmute(f); let r = f(); if r != 0 { return r; } } p += 8; } 0 }
    _onexit(f: usize) -> usize { ATEXIT.lock().unwrap().push(f); f }
    __dllonexit(f: usize, a: usize, b: usize) -> usize { ATEXIT.lock().unwrap().push(f); f }
    atexit(f: usize) -> i32 { ATEXIT.lock().unwrap().push(f); 0 }
    _crt_atexit(f: usize) -> i32 { ATEXIT.lock().unwrap().push(f); 0 }
    _register_onexit_function(t: usize, f: usize) -> i32 { ATEXIT.lock().unwrap().push(f); 0 }
    exit(c: i32) { quit(c) }
    _exit(c: i32) { flush_all(); std::process::exit(c) }
    _Exit(c: i32) { flush_all(); std::process::exit(c) }
    _cexit() { at_exit(); flush_all() }
    _c_exit() {}
    abort() { flush_all(); die("The program stopped itself because something went wrong inside it.") }
    terminate() { abort() }
    _amsg_exit(c: i32) { die(&format!("The program's runtime reported error {c}.")) }
    _invalid_parameter_noinfo() {}
    _invalid_parameter_noinfo_noreturn() { abort() }
    _purecall() -> i32 { abort(); 0 }
    _assert(m: A, f: A, l: u32) { flush_all(); die(&format!("The program's own check failed: {} ({}, line {l})", astr(m), astr(f))) }
    _wassert(m: W, f: W, l: u32) { flush_all(); die(&format!("The program's own check failed: {} ({}, line {l})", wstr(m), wstr(f))) }
    __CxxFrameHandler3(a: usize, b: usize, c: usize, d: usize) -> i32 { 1 }
    __CxxFrameHandler4(a: usize, b: usize, c: usize, d: usize) -> i32 { 1 }
    _seh_filter_exe(c: u32, p: usize) -> i32 { 1 }
    _seh_filter_dll(c: u32, p: usize) -> i32 { 1 }
    _XcptFilter(c: u32, p: usize) -> i32 { 1 }
    __current_exception() -> usize { cell(5, 0) }
    __current_exception_context() -> usize { cell(6, 0) }
    signal(n: i32, f: usize) -> usize { 0 }
    _errno() -> *mut i32 { ERRNO.with(|p| p.get()) }
    __doserrno() -> *mut i32 { ERRNO.with(|p| p.get()) }
    _beginthreadex(s: usize, n: u32, f: usize, a: usize, fl: u32, id: *mut u32) -> usize { let (h, i) = kernel::thread(f, a, n as usize, fl & 4 != 0); give(id, i); h }
    _beginthread(f: usize, n: u32, a: usize) -> usize { kernel::thread(f, a, n as usize, false).0 }
    _endthreadex(c: u32) { kernel::end_thread(c) }
    getenv(n: A) -> usize { static KEPT: LazyLock<Mutex<HashMap<String, usize>>> = LazyLock::new(Default::default); let k = astr(n); let Some(v) = kernel::environment().into_iter().find(|(x, _)| x.eq_ignore_ascii_case(&k)).map(|x| x.1) else { return 0 }; let mut m = KEPT.lock().unwrap(); if let Some(p) = m.get(&k) && astr(*p as A) == v { return *p; } let p = alloc(v.len() + 1, true); fit(&v, p as _, usize::MAX); m.insert(k, p); p }
    _putenv(s: A) -> i32 { let s = astr(s); if let Some((k, v)) = s.split_once('=') { if v.is_empty() { std::env::remove_var(k) } else { std::env::set_var(k, v) } } 0 }
    localeconv() -> usize { *LCONV }
    setlocale(c: i32, l: A) -> A { c"C".as_ptr() as A }
    ___lc_codepage_func() -> u32 { 65001 }
    ___mb_cur_max_func() -> i32 { 1 }
    mbstowcs_s(got: *mut usize, d: *mut u16, room: usize, s: A, n: usize) -> i32 { checked(got, d, room, wide(&astr(s)), n) }
    wcstombs_s(got: *mut usize, d: *mut u8, room: usize, s: W, n: usize) -> i32 { checked(got, d, room, userland::cstr(&wstr(s)), n) }
    mbrtowc(d: *mut u16, s: A, n: usize, state: usize) -> usize {
        // The state holds the first bytes of a character that wasn't all there the last time: how many, and which.
        let (mut b, had) = if state == 0 { ([0u8; 8], 0) } else { ([0; 8], (rd::<u32>(state + 4) as usize).min(3)) };
        if s.is_null() { if state != 0 { wr(state, 0u64); } return 0; }
        if had > 0 { b[..had].copy_from_slice(&rd::<[u8; 4]>(state)[..had]); }
        let k = n.min(4);
        std::ptr::copy_nonoverlapping(s, b.as_mut_ptr().add(had), k);
        let r = one_char(b.as_ptr(), had + k);
        if state != 0 { if r == Err(usize::MAX - 1) { (wr(state, rd::<u32>(b.as_ptr() as usize)), wr(state + 4, (had + k) as u32)); } else { wr(state, 0u64); } }
        match r { Ok((k, c)) => { give(d, u16::try_from(c as u32).unwrap_or(0xFFFD)); if c == '\0' { 0 } else { k - had } } Err(e) => { if e == usize::MAX { set_errno(42); } e } }
    }
    mbrlen(s: A, n: usize, state: usize) -> usize { mbrtowc(std::ptr::null_mut(), s, n, state) }
    wcrtomb(d: *mut u8, c: u16, state: usize) -> usize { if d.is_null() { return 1; } match char::from_u32(c as u32) { Some(c) => { let mut b = [0; 4]; let t = c.encode_utf8(&mut b); std::ptr::copy_nonoverlapping(t.as_ptr(), d, t.len()); t.len() } None => { set_errno(42); usize::MAX } } }
    mbstowcs(d: *mut u16, s: A, n: usize) -> usize { let w = wide(&astr(s)); if d.is_null() { return w.len() - 1; } let k = w.len().min(n); std::ptr::copy_nonoverlapping(w.as_ptr(), d, k); k.min(w.len() - 1) }
    wcstombs(d: *mut u8, s: W, n: usize) -> usize { let b = userland::cstr(&wstr(s)); if d.is_null() { return b.len() - 1; } let k = b.len().min(n); std::ptr::copy_nonoverlapping(b.as_ptr(), d, k); k.min(b.len() - 1) }

    // Time
    time(p: *mut i64) -> i64 { let mut t = 0i64; syscall(201, [&mut t as *mut _ as u64, 0, 0, 0, 0, 0]); give(p, t); t }
    _time64(p: *mut i64) -> i64 { time(p) }
    clock() -> i32 { static T0: LazyLock<std::time::Instant> = LazyLock::new(std::time::Instant::now); T0.elapsed().as_millis() as i32 }
    difftime(a: i64, b: i64) -> f64 { (a - b) as f64 }
    _difftime64(a: i64, b: i64) -> f64 { (a - b) as f64 }
    localtime(t: *const i64) -> usize { SCRATCH.with(|p| { wr(*p, civil(*t)); *p }) }
    gmtime(t: *const i64) -> usize { localtime(t) }
    _localtime64(t: *const i64) -> usize { localtime(t) }
    _gmtime64(t: *const i64) -> usize { localtime(t) }
    _localtime64_s(o: usize, t: *const i64) -> i32 { wr(o, civil(*t)); 0 }
    _gmtime64_s(o: usize, t: *const i64) -> i32 { wr(o, civil(*t)); 0 }
    asctime(p: *const [i32; 9]) -> usize { let t = *p; SCRATCH.with(|b| { let s = format!("{} {} {:2} {:02}:{:02}:{:02} {}\n", &DAYS[t[6] as usize % 7][..3], &MONTHS[t[4] as usize % 12][..3], t[3], t[2], t[1], t[0], t[5] + 1900); fit(&s, (*b + 64) as _, 64); *b + 64 }) }
    ctime(t: *const i64) -> usize { asctime(localtime(t) as _) }
    strftime(b: *mut u8, n: usize, f: A, p: *const [i32; 9]) -> usize {
        let t = *p;
        let mut o = String::new();
        let mut f = std::collections::VecDeque::from_iter(astr(f).chars());
        while let Some(c) = f.pop_front() {
            if c != '%' { o.push(c); continue; }
            let mut k = f.pop_front().unwrap_or('%');
            if k == '#' { k = f.pop_front().unwrap_or('%'); }
            let sub = match k { 'D' => "%m/%d/%y", 'F' => "%Y-%m-%d", 'T' | 'X' => "%H:%M:%S", 'R' => "%H:%M", 'x' => "%m/%d/%y", 'c' => "%a %b %d %H:%M:%S %Y", _ => "" };
            for c in sub.chars().rev() { f.push_front(c); }
            let day = DAYS[t[6] as usize % 7]; let mon = MONTHS[t[4] as usize % 12];
            o += &match k { 'Y' => (t[5] + 1900).to_string(), 'y' => format!("{:02}", t[5] % 100), 'm' => format!("{:02}", t[4] + 1), 'd' => format!("{:02}", t[3]), 'H' => format!("{:02}", t[2]), 'I' => format!("{:02}", (t[2] + 11) % 12 + 1), 'M' => format!("{:02}", t[1]), 'S' => format!("{:02}", t[0]), 'p' => if t[2] < 12 { "AM" } else { "PM" }.into(), 'A' => day.into(), 'a' => day[..3].into(), 'B' => mon.into(), 'b' => mon[..3].into(), 'j' => format!("{:03}", t[7] + 1), 'Z' | 'z' => "UTC".into(), '%' => "%".into(), _ => String::new() };
        }
        if o.len() >= n { 0 } else { fit(&o, b, n); o.len() }
    }
    mktime(p: *mut [i32; 9]) -> i64 { let t = *p; let (y, m) = (t[5] as i64 + 1900 - (t[4] < 2) as i64, (t[4] as i64 + 10) % 12); (y * 365 + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (m * 306 + 5) / 10 + t[3] as i64 - 1 - 719_468) * 86400 + t[2] as i64 * 3600 + t[1] as i64 * 60 + t[0] as i64 }
    _mktime64(p: *mut [i32; 9]) -> i64 { mktime(p) }
    _splitpath(p: A, d: *mut u8, r: *mut u8, n: *mut u8, e: *mut u8) { let s = given(aname(p), String::new(), |p| p); let (dr, rest) = if s.as_bytes().get(1) == Some(&b':') { s.split_at(2) } else { ("", s.as_str()) }; let i = rest.rfind(['\\', '/']).map_or(0, |i| i + 1); let f = &rest[i..]; let j = f.rfind('.').unwrap_or(f.len()); for (o, t) in [(d, dr), (r, &rest[..i]), (n, &f[..j]), (e, &f[j..])] { if !o.is_null() { fit(t, o, usize::MAX); } } }
    _makepath(o: *mut u8, d: A, r: A, n: A, e: A) { let of = |p| aname(p); let (d, mut r, n, e) = given(of(d).and_then(|d| Ok((d, of(r)?, of(n)?, of(e)?))), Default::default(), |a| a); if !r.is_empty() && !r.ends_with(['\\', '/']) { r.push('\\'); } let d = if d.is_empty() || d.ends_with(':') { d } else { d + ":" }; let e = if e.is_empty() || e.starts_with('.') { e } else { format!(".{e}") }; fit(&format!("{d}{r}{n}{e}"), o, usize::MAX); }
}
extern "win64" fn nothing() -> i32 { 0 }
fn more() -> Vec<(&'static str, usize)> {
    let a = |f: *const ()| f as usize;
    let mut v = vec![("printf", a(v_printf as _)), ("wprintf", a(v_wprintf as _)), ("fprintf", a(v_fprintf as _)), ("fwprintf", a(v_fwprintf as _)), ("sprintf", a(v_sprintf as _)), ("snprintf", a(v_snprintf as _)), ("_snprintf", a(v_snprintf as _)),
        ("sprintf_s", a(v_sprintf_s as _)), ("wsprintfA", a(v_sprintf as _)), ("wsprintfW", a(v_wsprintf_w as _)), ("_snwprintf", a(v_snwprintf as _)), ("sscanf", a(v_sscanf as _)), ("scanf", a(v_scanf as _)), ("_open", a(v_open as _)), ("_wopen", a(v_wopen as _)), ("_get_errno", 0)];
    v.pop();
    for n in ["_set_app_type", "__set_app_type", "__setusermatherr", "_configure_narrow_argv", "_configure_wide_argv", "_initialize_narrow_environment", "_initialize_wide_environment", "_initialize_onexit_table", "_register_thread_local_exe_atexit_callback", "_set_fmode", "_set_new_mode", "_set_new_handler", "_configthreadlocale", "_controlfp", "_controlfp_s", "_control87", "_lock", "_unlock", "_lock_file", "_unlock_file", "_fpreset", "_set_invalid_parameter_handler", "_CrtSetReportMode", "_CrtDbgReport", "_tzset", "_set_abort_behavior", "_set_error_mode", "__std_exception_destroy", "__vcrt_InitializeCriticalSectionEx", "fegetround", "fesetround"] { v.push((n, a(nothing as _))); }
    // Not functions but variables: programs read these addresses directly.
    unsafe { v.extend([("_acmdln", __p__acmdln()), ("_wcmdln", cell(7, kernel::GetCommandLineW() as usize)), ("_fmode", __p__fmode()), ("_commode", __p__commode()), ("__initenv", __p__environ()), ("_environ", __p__environ()), ("__winitenv", cell(8, LISTS.wenv)), ("__argc", __p___argc()), ("__argv", __p___argv()), ("__wargv", __p___wargv()), ("_iob", std_stream(0)), ("_HUGE", cell(9, f64::INFINITY.to_bits() as usize)), ("__lconv_init", a(nothing as _))]); }
    v
}
