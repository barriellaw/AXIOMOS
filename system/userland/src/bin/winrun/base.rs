//! Groundwork: raw memory, text in Windows' two encodings, paths, and the per-thread
//! block every Windows program expects to find through the GS register.
use std::{cell::Cell, io};
use userland::syscall;

pub unsafe fn rd<T: Copy>(a: usize) -> T { unsafe { (a as *const T).read_unaligned() } }
pub unsafe fn wr<T>(a: usize, v: T) { unsafe { (a as *mut T).write_unaligned(v) } }
/// Writes through a pointer the caller was allowed to leave empty.
pub unsafe fn give<T>(p: *mut T, v: T) { if !p.is_null() { unsafe { p.write_unaligned(v) } } }
pub unsafe fn mmap(a: usize, n: usize, prot: i32, flags: i32, fd: i32, off: usize) -> usize { let r = syscall(9, [a as u64, n as u64, prot as u64, flags as u64, fd as i64 as u64, off as u64]); if r < 0 && r > -4096 { usize::MAX } else { r as usize } }
pub unsafe fn mprotect(a: usize, n: usize, prot: i32) -> bool { syscall(10, [a as u64, n as u64, prot as u64, 0, 0, 0]) == 0 }

pub type W = *const u16;
pub type A = *const u8;
pub unsafe fn wlen(p: W) -> usize { let mut n = 0; while unsafe { *p.add(n) } != 0 { n += 1; } n }
pub unsafe fn alen(p: A) -> usize { let mut n = 0; while unsafe { *p.add(n) } != 0 { n += 1; } n }
pub unsafe fn wstr(p: W) -> String { if p.is_null() { return String::new(); } unsafe { String::from_utf16_lossy(std::slice::from_raw_parts(p, wlen(p))) } }
pub unsafe fn astr(p: A) -> String { if p.is_null() { return String::new(); } unsafe { String::from_utf8_lossy(std::slice::from_raw_parts(p, alen(p))).into_owned() } }
/// The name of a file, from a program. Half a letter, or bytes that are no letter, all look the same as text: a program would
/// open, or overwrite, another file than the one it named. So such a name is an error (84, which becomes Windows' 123, or 42 in C).
pub unsafe fn wname(p: W) -> io::Result<String> { if p.is_null() { return Ok(String::new()); } unsafe { String::from_utf16(std::slice::from_raw_parts(p, wlen(p))) }.map_err(|_| io::Error::from_raw_os_error(84)) }
pub unsafe fn aname(p: A) -> io::Result<String> { if p.is_null() { return Ok(String::new()); } unsafe { std::str::from_utf8(std::slice::from_raw_parts(p, alen(p))) }.map(String::from).map_err(|_| io::Error::from_raw_os_error(84)) }
pub unsafe fn wpath(p: W) -> io::Result<String> { unsafe { wname(p) }.map(|p| path_in(&p)) }
pub unsafe fn apath(p: A) -> io::Result<String> { unsafe { aname(p) }.map(|p| path_in(&p)) }
/// Goes on with a name, or answers `bad` and remembers why.
pub fn named<N, T>(n: io::Result<N>, bad: T, f: impl FnOnce(N) -> T) -> T { match n { Ok(n) => f(n), Err(e) => { set_error(win_error(&e)); bad } } }
pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
/// Copies text out the way most Windows calls do: returns the length, or the room needed.
pub unsafe fn out_w(s: &str, p: *mut u16, room: u32) -> u32 {
    let w = wide(s);
    if (room as usize) < w.len() || p.is_null() { return w.len() as u32; }
    unsafe { std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len()) };
    w.len() as u32 - 1
}
pub unsafe fn out_a(s: &str, p: *mut u8, room: u32) -> u32 {
    if room as usize <= s.len() || p.is_null() { return s.len() as u32 + 1; }
    unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), p, s.len()); *p.add(s.len()) = 0; }
    s.len() as u32
}

/// `C:\home\a.txt` to `/home/a.txt`. AXIOM's whole disk is drive C.
pub fn unix_path(w: &str) -> String {
    let w = w.strip_prefix("\\\\?\\").or(w.strip_prefix("\\\\.\\")).unwrap_or(w);
    match w.to_ascii_uppercase().as_str() { "NUL" => return "/dev/null".into(), "CON" | "CONIN$" | "CONOUT$" => return "/dev/tty".into(), _ => {} }
    let b = w.as_bytes();
    let w = if b.len() > 1 && b[1] == b':' && b[0].is_ascii_alphabetic() { let r = &w[2..]; if r.is_empty() { "/" } else { r } } else { w };
    w.replace('\\', "/")
}
pub fn windows_path(u: &str) -> String { if u.starts_with('/') { format!("C:{}", u.replace('/', "\\")) } else { u.replace('/', "\\") } }
/// Windows ignores capitals in file names; AXIOM's files don't.
pub fn real_case(p: &str) -> Option<String> {
    if std::fs::symlink_metadata(p).is_ok() { return Some(p.into()); }
    let mut at = if p.starts_with('/') { "/".to_string() } else { ".".to_string() };
    for part in p.split('/').filter(|x| !x.is_empty()) {
        let next = format!("{}/{part}", at.trim_end_matches('/'));
        if part == "." || part == ".." || std::fs::symlink_metadata(&next).is_ok() { at = next; continue; }
        let hit = std::fs::read_dir(&at).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).find(|n| n.to_lowercase() == part.to_lowercase())?;
        at = format!("{}/{hit}", at.trim_end_matches('/'));
    }
    Some(at)
}
/// A path from a program: existing files are found whatever their capitals.
pub fn path_in(w: &str) -> String {
    let u = unix_path(w);
    if let Some(p) = real_case(&u) { return p; }
    if let Some((d, n)) = u.rsplit_once('/') && !d.is_empty() && let Some(d) = real_case(d) { return format!("{d}/{n}"); }
    u
}
pub fn absolute(u: &str) -> String {
    let base = if u.starts_with('/') { String::new() } else { std::env::current_dir().unwrap_or_default().to_string_lossy().into_owned() };
    let mut v: Vec<&str> = Vec::new();
    for p in base.split('/').chain(u.split('/')) { match p { "" | "." => {} ".." => { v.pop(); } p => v.push(p) } }
    format!("/{}", v.join("/"))
}

thread_local! { static TEB: Cell<usize> = const { Cell::new(0) }; }
static PEB: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
pub fn peb() -> usize {
    *PEB.get_or_init(|| unsafe {
        let p = mmap(0, 0x4000, 3, 0x22, -1, 0);
        // Loader lists: present and empty, linked to themselves.
        let ldr = p + 0x1000;
        wr(p + 0x18, ldr);
        wr(ldr, 0x58u32);
        for o in [0x10, 0x20, 0x30] { wr(ldr + o, ldr + o); wr(ldr + o + 8, ldr + o); }
        wr(p + 0x20, p + 0x2000);
        (wr(p + 0x118, 10u32), wr(p + 0x11C, 0u32), wr(p + 0x120, 19045u16), wr(p + 0xB8, 1u32));
        p
    })
}
pub fn teb() -> usize { TEB.with(|t| t.get()) }
pub fn thread_block() {
    unsafe {
        let t = mmap(0, 0x4000, 3, 0x22, -1, 0);
        let here = &t as *const _ as usize;
        (wr(t, usize::MAX), wr(t + 8, (here + 0x10000) & !0xFFFF), wr(t + 0x10, here.saturating_sub(4 << 20) & !0xFFFF), wr(t + 0x30, t));
        (wr(t + 0x40, std::process::id() as usize), wr(t + 0x48, syscall(186, [0; 6]) as usize), wr(t + 0x60, peb()));
        TEB.with(|c| c.set(t));
        syscall(158, [0x1001, t as u64, 0, 0, 0, 0]);
    }
    refresh_tls();
}
/// Gives this thread its own copy of every module's thread-local variables.
pub fn refresh_tls() {
    let t = teb();
    let all = crate::TLS.lock().unwrap();
    unsafe {
        let old = rd::<usize>(t + 0x58);
        let have = if old == 0 { 0 } else { rd::<usize>(old - 16) };
        if have >= all.len() && old != 0 { return; }
        let v = libc::calloc(1, 16 + (all.len() + 64) * 8) as usize + 16;
        wr(v - 16, all.len());
        for (i, m) in all.iter().enumerate() {
            let a = if i < have { rd::<usize>(old + i * 8) } else {
                let a = libc::calloc(1, m.len + m.zero + 64) as usize;
                let a = (a + 63) & !63;
                std::ptr::copy_nonoverlapping(m.data as *const u8, a as *mut u8, m.len);
                a
            };
            wr(v + i * 8, a);
        }
        wr(t + 0x58, v);
    }
}
pub fn set_error(e: u32) { unsafe { wr(teb() + 0x68, e) } }
pub fn last_error() -> u32 { unsafe { rd(teb() + 0x68) } }
pub fn win_error(e: &std::io::Error) -> u32 {
    match e.raw_os_error().unwrap_or(0) { 0 => 87, 1 | 13 | 21 => 5, 2 => 2, 20 => 3, 17 => 183, 39 => 145, 28 => 112, 12 => 8, 22 => 87, 9 => 6, 32 => 109, 24 => 4, 11 => 232, 18 => 17, 36 => 206, 84 => 123, _ => 31 }
}
/// Remembers the error of a failed file operation; says whether it worked.
pub fn ok<T>(r: std::io::Result<T>) -> i32 { match r { Ok(_) => 1, Err(e) => { set_error(win_error(&e)); 0 } } }

pub mod libc {
    unsafe extern "C" {
        pub fn malloc(n: usize) -> *mut u8;
        pub fn calloc(n: usize, m: usize) -> *mut u8;
        pub fn free(p: *mut u8);
        pub fn realloc(p: *mut u8, n: usize) -> *mut u8;
        pub fn strtod(s: *const u8, e: *mut *mut u8) -> f64;
        pub fn strtoull(s: *const u8, e: *mut *mut u8, b: i32) -> u64;
        pub fn strtoll(s: *const u8, e: *mut *mut u8, b: i32) -> i64;
    }
}
/// Defines Windows functions and lists them by name.
#[macro_export]
macro_rules! api {
    ($($(#[$m:meta])* $n:ident($($a:ident: $t:ty),* $(,)?) $(-> $r:ty)? { $($b:tt)* })*) => {
        $($(#[$m])* #[allow(non_snake_case, unused_variables, unused_unsafe, clippy::too_many_arguments)] pub unsafe extern "win64" fn $n($($a: $t),*) $(-> $r)? { unsafe { $($b)* } })*
        pub fn table() -> Vec<(&'static str, usize)> { let mut v = vec![$((stringify!($n), $n as *const () as usize)),*]; v.extend(more()); v }
    };
}
/// Functions taking a variable number of values: gathers them in memory, in order, and
/// passes the address on.
#[macro_export]
macro_rules! variadic {
    ($n:ident => $f:path) => {
        #[unsafe(naked)] #[allow(non_snake_case)] pub unsafe extern "win64" fn $n() {
            core::arch::naked_asm!("mov [rsp+8], rcx", "mov [rsp+16], rdx", "mov [rsp+24], r8", "mov [rsp+32], r9", "lea rcx, [rsp+8]", "sub rsp, 40", "call {f}", "add rsp, 40", "ret", f = sym $f)
        }
    };
}
