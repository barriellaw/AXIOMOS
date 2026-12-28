//! Runs 64-bit Windows programs: loads the .exe, connects the Windows functions it asks
//! for to AXIOM's own versions (written here from their public documentation), and starts it.
#![allow(clippy::missing_safety_doc)]
mod base;
mod crt;
mod extra;
mod fmt;
mod gui;
mod kernel;
mod net;
mod seh;
use base::*;
use std::{collections::HashMap, sync::{LazyLock, Mutex, OnceLock}};

pub static API: LazyLock<HashMap<&'static str, usize>> = LazyLock::new(|| [kernel::table(), crt::table(), gui::table(), seh::table(), extra::table(), net::table()].concat().into_iter().collect());
/// Libraries whose functions live in this program.
const BUILT_IN: &[&str] = &["kernel32", "kernelbase", "ntdll", "user32", "gdi32", "msvcrt", "ucrtbase", "vcruntime140", "vcruntime140_1", "advapi32", "shell32", "bcrypt", "bcryptprimitives", "userenv", "winmm", "psapi", "ole32", "comctl32", "shlwapi", "version", "secur32", "ws2_32", "wsock32", "crypt32", "iphlpapi", "powrprof", "comdlg32", "oleaut32", "rpcrt4", "wer", "dbghelp", "setupapi", "uxtheme", "dwmapi", "imm32"];

pub struct Module { pub base: usize, pub size: usize, pub name: String, pub path: String }
pub static MODULES: Mutex<Vec<Module>> = Mutex::new(Vec::new());
pub static EXE: OnceLock<(usize, String)> = OnceLock::new();
/// Start values of thread-local variables, one entry per module that has any.
pub struct Tls { pub data: usize, pub len: usize, pub zero: usize, pub callbacks: usize, pub base: usize }
pub static TLS: Mutex<Vec<Tls>> = Mutex::new(Vec::new());

fn known(dll: &str) -> Option<usize> { let d = stem(dll); if d.starts_with("api-ms-") || d.starts_with("ext-ms-") { return Some(900); } BUILT_IN.iter().position(|b| *b == d) }
fn stem(dll: &str) -> String { let l = dll.to_lowercase(); let l = l.rsplit(['\\', '/']).next().unwrap().to_string(); l.strip_suffix(".dll").map(String::from).unwrap_or(l) }

/// The address of a module, loading it if it's a file next to the program.
pub fn module(dll: &str, load: bool) -> usize {
    // Programs may bring their own copy of the C++ support library; that one fits them best.
    let own = stem(dll).starts_with("vcruntime") && EXE.get().is_some_and(|e| real_case(&format!("{}/{}.dll", e.1.rsplit_once('/').map_or(".", |d| d.0), stem(dll))).is_some());
    if let Some(i) = known(dll).filter(|_| !own) { return 0x7FFE_0000_0000 + (i << 16); }
    let want = stem(dll);
    if let Some(m) = MODULES.lock().unwrap().iter().find(|m| stem(&m.name) == want) { return m.base; }
    if !load { return 0; }
    let dir = EXE.get().map(|e| e.1.rsplit_once('/').map_or(".".into(), |d| d.0.to_string())).unwrap_or(".".into());
    for p in [unix_path(dll), format!("{dir}/{dll}"), format!("{dir}/{want}.dll")] {
        let Some(p) = real_case(&p) else { continue };
        if let Ok(b) = load_image(&p) {
            let entry = unsafe { rd::<u32>(b + pe(b) + 40) } as usize;
            if entry != 0 { let f: extern "win64" fn(usize, u32, usize) -> i32 = unsafe { std::mem::transmute(b + entry) }; f(b, 1, 0); }
            return b;
        }
    }
    0
}
pub fn pe(b: usize) -> usize { unsafe { rd::<u32>(b + 0x3C) as usize } }
fn directory(b: usize, n: usize) -> (usize, usize) { unsafe { let d = b + pe(b) + 24 + 112 + n * 8; (rd::<u32>(d) as usize, rd::<u32>(d + 4) as usize) } }

/// Finds a function by name or `#number`.
pub fn function(m: usize, name: &str) -> usize {
    if m >= 0x7FFE_0000_0000 {
        // A number means something else in every library.
        let is = |d: &str| known(d).is_some_and(|i| m == 0x7FFE_0000_0000 + (i << 16));
        let list = if is("wsock32") { [net::OLDER, net::NUMBERS].concat() } else if is("ws2_32") { net::NUMBERS.to_vec() } else { vec![] };
        let name = name.strip_prefix('#').and_then(|n| list.iter().find(|x| Ok(x.0) == n.parse())).map_or(name, |x| x.1);
        return API.get(name).copied().unwrap_or(0);
    }
    let (e, size) = directory(m, 0);
    if e == 0 { return 0; }
    unsafe {
        let x = m + e;
        let (base, n, names) = (rd::<u32>(x + 16), rd::<u32>(x + 20), rd::<u32>(x + 24));
        let (f, nm, ord) = (m + rd::<u32>(x + 28) as usize, m + rd::<u32>(x + 32) as usize, m + rd::<u32>(x + 36) as usize);
        let i = if let Some(o) = name.strip_prefix('#') { o.parse::<u32>().unwrap_or(0).wrapping_sub(base) }
            else { match (0..names as usize).find(|i| astr((m + rd::<u32>(nm + i * 4) as usize) as _) == name) { Some(i) => rd::<u16>(ord + i * 2) as u32, None => return 0 } };
        if i >= n { return 0; }
        let a = rd::<u32>(f + i as usize * 4) as usize;
        if a >= e && a < e + size { // forwarded to another library
            let t = astr((m + a) as _);
            let (d, n) = t.rsplit_once('.').unwrap_or(("", ""));
            return function(module(d, true), n);
        }
        if a == 0 { 0 } else { m + a }
    }
}

/// A function to call, or a stand-in when AXIOM doesn't have it.
pub fn link(dll: &str, fun: &str) -> usize { let m = module(dll, true); let a = if m == 0 { 0 } else { function(m, fun) }; if a == 0 { stand_in(format!("{fun} (from {dll})")) } else { a } }
static MISSING: Mutex<Vec<String>> = Mutex::new(Vec::new());
unsafe extern "win64" fn missing(i: usize) -> ! {
    let what = MISSING.lock().unwrap()[i].clone();
    let exe = EXE.get().map(|e| e.1.rsplit('/').next().unwrap().to_string()).unwrap_or_default();
    die(&format!("{exe} needs the Windows function {what}, which AXIOM doesn't have yet."))
}
/// A stand-in that explains itself if the program ever calls it. Many programs list
/// functions they never use, so a missing one only matters when it's needed.
fn stand_in(what: String) -> usize {
    static ROOM: Mutex<(usize, usize)> = Mutex::new((0, 0));
    let mut m = MISSING.lock().unwrap();
    let mut r = ROOM.lock().unwrap();
    if r.1 < 32 { *r = (unsafe { mmap(0, 65536, 7, 0x22, -1, 0) }, 65536); }
    let p = r.0;
    *r = (p + 32, r.1 - 32);
    let mut c = vec![0x48u8, 0xB9];
    c.extend((m.len() as u64).to_le_bytes());
    c.extend([0x48, 0xB8]);
    c.extend((missing as *const () as u64).to_le_bytes());
    c.extend([0xFF, 0xE0]);
    unsafe { std::ptr::copy_nonoverlapping(c.as_ptr(), p as *mut u8, c.len()) };
    m.push(what);
    p
}
pub fn die(why: &str) -> ! {
    use std::io::Write;
    let _ = std::io::stdout().flush();
    eprintln!("{why}");
    std::process::exit(120)
}

fn load_image(file: impl AsRef<std::path::Path>) -> Result<usize, String> {
    let f = std::fs::read(&file).map_err(|e| e.to_string())?;
    let path = file.as_ref().to_string_lossy();
    let g = |o: usize, n: usize| f.get(o..o + n).map(|s| s.iter().rev().fold(0u64, |v, c| v << 8 | *c as u64) as usize).ok_or("The file is incomplete or damaged.".to_string());
    let p = g(0x3C, 4)?;
    if f.get(p..p + 4) != Some(b"PE\0\0") || g(p + 4, 2)? != 0x8664 { return Err("It isn't a 64-bit Windows program.".into()); }
    let (sections, opt) = (g(p + 6, 2)?, g(p + 20, 2)?);
    let (want, size, head) = (g(p + 48, 8)?, g(p + 80, 4)?, g(p + 84, 4)?);
    if size == 0 || size > 1 << 31 { return Err("The file is damaged.".into()); }
    let movable = g(p + 22, 2)? & 1 == 0;
    let mut b = unsafe { mmap(want, size, 3, 0x100022, -1, 0) };
    if b != want { if !movable { return Err("The memory it needs is taken.".into()); } b = unsafe { mmap(0, size, 3, 0x22, -1, 0) }; if b as isize == -1 { return Err("There isn't enough free memory.".into()); } }
    let put = |at: usize, d: &[u8]| { if at + d.len() <= size { unsafe { std::ptr::copy_nonoverlapping(d.as_ptr(), (b + at) as *mut u8, d.len()) } } };
    put(0, &f[..head.min(f.len())]);
    let sec = |i: usize| p + 24 + opt + i * 40;
    for i in 0..sections {
        let (vs, va, n, o) = (g(sec(i) + 8, 4)?, g(sec(i) + 12, 4)?, g(sec(i) + 16, 4)?, g(sec(i) + 20, 4)?);
        let n = if vs == 0 { n } else { n.min((vs + 4095) & !4095) };
        if o < f.len() { put(va, &f[o..(o + n).min(f.len())]); }
    }
    unsafe {
        let (r, len) = directory(b, 5);
        if b != want && len > 0 {
            let (mut a, end) = (b + r, b + r + len);
            while a < end {
                let (page, n) = (rd::<u32>(a) as usize, rd::<u32>(a + 4) as usize);
                if n < 8 { break; }
                for k in 0..(n - 8) / 2 { let e = rd::<u16>(a + 8 + k * 2) as usize; if e >> 12 == 10 { let x = b + page + (e & 4095); wr(x, rd::<usize>(x).wrapping_add(b).wrapping_sub(want)); } }
                a += n;
            }
        }
        let name = path.rsplit('/').next().unwrap().to_string();
        MODULES.lock().unwrap().push(Module { base: b, size, name, path: path.into() });
        // Ordinary imports, then the ones meant to be connected on first use (done now).
        for (dir, step) in [(1, 20), (13, 32)] {
            let (i, len) = directory(b, dir);
            if len == 0 { continue; }
            let mut d = b + i;
            loop {
                let (names, dll, slots) = if dir == 1 { (rd::<u32>(d), rd::<u32>(d + 12), rd::<u32>(d + 16)) } else { (rd::<u32>(d + 16), rd::<u32>(d + 4), rd::<u32>(d + 12)) };
                if dll == 0 { break; }
                let dll = astr((b + dll as usize) as _);
                let m = module(&dll, true);
                let mut k = 0;
                loop {
                    let e = rd::<usize>(b + if names != 0 { names } else { slots } as usize + k * 8);
                    if e == 0 { break; }
                    let fun = if e >> 63 != 0 { format!("#{}", e & 0xFFFF) } else { astr((b + e + 2) as _) };
                    let mut a = if m == 0 { 0 } else { function(m, &fun) };
                    if a == 0 { a = stand_in(format!("{fun} (from {dll})")); }
                    wr(b + slots as usize + k * 8, a);
                    k += 1;
                }
                d += step;
            }
        }
        let (t, len) = directory(b, 9);
        if len > 0 {
            let mut all = TLS.lock().unwrap();
            let d: [usize; 4] = rd(b + t);
            wr(d[2], all.len() as u32);
            all.push(Tls { data: d[0], len: d[1] - d[0], zero: rd::<u32>(b + t + 32) as usize, callbacks: d[3], base: b });
        }
        for i in 0..sections {
            let (vs, va, fl) = (g(sec(i) + 8, 4)?, g(sec(i) + 12, 4)?, g(sec(i) + 36, 4)?);
            let prot = if fl >> 30 & 1 != 0 { 1 } else { 0 } | if fl >> 31 & 1 != 0 { 2 } else { 0 } | if fl >> 29 & 1 != 0 { 4 } else { 0 };
            if va % 4096 == 0 && vs > 0 { mprotect(b + va, (vs + 4095) & !4095, prot); }
        }
    }
    Ok(b)
}
pub fn tls_callbacks(why: u32) {
    let list: Vec<(usize, usize)> = TLS.lock().unwrap().iter().map(|t| (t.callbacks, t.base)).collect();
    for (mut c, b) in list { unsafe { while c != 0 && rd::<usize>(c) != 0 { let f: extern "win64" fn(usize, u32, usize) = std::mem::transmute(rd::<usize>(c)); f(b, why, 0); c += 8; } } }
}

/// Whether to say on the error output what a program looked for and didn't find. `calls` only asks the kernel for
/// a trace in its log, which leaves what the program prints alone.
pub fn traced() -> bool { std::env::var_os("AXIOM_TRACE").is_some_and(|v| v != "calls") }
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let Some(file) = args.first() else { die("Which Windows program should run?") };
    let full = std::fs::canonicalize(file).unwrap_or(file.into());
    // The program sees its own name and what follows it as text, whatever they are.
    let args: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    let path = &args[0];
    let _ = EXE.set((0, full.to_string_lossy().into_owned()));
    kernel::start(&args);
    thread_block();
    let b = load_image(&full).unwrap_or_else(|e| die(&format!("{path}: {e}")));
    kernel::set_image(b);
    refresh_tls();
    tls_callbacks(1);
    let entry = unsafe { rd::<u32>(b + pe(b) + 40) } as usize;
    let f: extern "win64" fn(usize) -> u32 = unsafe { std::mem::transmute(b + entry) };
    let code = f(peb());
    crt::flush_all();
    std::process::exit(code as i32)
}
