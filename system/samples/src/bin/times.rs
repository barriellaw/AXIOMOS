//! Says what time it is in the ways Windows programs ask, for two moments of the year and for now. For the tests. With any word behind its name it says
//! only what time it is, waits until the hour changes, and says it again.
#![no_std]
#![no_main]
use core::{ffi::c_char, fmt::Write};
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetStdHandle(n: u32) -> usize;
    fn WriteFile(h: usize, p: *const u8, n: u32, done: *mut u32, o: usize) -> i32;
    fn ExitProcess(c: u32) -> !;
    fn Sleep(ms: u32);
    fn GetCommandLineA() -> *const u8;
    fn GetLocalTime(t: *mut [u16; 8]);
    fn GetSystemTimeAsFileTime(t: *mut u64);
    fn FileTimeToSystemTime(f: *const u64, t: *mut [u16; 8]) -> i32;
    fn SystemTimeToFileTime(t: *const [u16; 8], f: *mut u64) -> i32;
    fn FileTimeToLocalFileTime(a: *const u64, b: *mut u64) -> i32;
    fn SystemTimeToTzSpecificLocalTime(z: *const Zone, a: *const [u16; 8], b: *mut [u16; 8]) -> i32;
    fn GetTimeZoneInformation(z: *mut Zone) -> u32;
    fn GetDynamicTimeZoneInformation(z: *mut Dynamic) -> u32;
}
#[link(name = "msvcrt", kind = "raw-dylib")]
unsafe extern "C" {
    fn time(t: *mut i64) -> i64;
    fn localtime(t: *const i64) -> *const [i32; 9];
    fn gmtime(t: *const i64) -> *const [i32; 9];
    fn mktime(t: *mut [i32; 9]) -> i64;
    fn strftime(b: *mut u8, n: usize, f: *const c_char, t: *const [i32; 9]) -> usize;
}
#[link(name = "ucrtbase", kind = "raw-dylib")]
unsafe extern "C" { fn _tzset(); fn _get_timezone(p: *mut i32) -> i32; fn _get_daylight(p: *mut i32) -> i32; fn _get_dstbias(p: *mut i32) -> i32; }
#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
struct Zone { bias: i32, name: [u16; 32], from: [u16; 8], more: i32, summer: [u16; 32], summer_from: [u16; 8], summer_more: i32 }
#[repr(C)]
struct Dynamic { zone: Zone, key: [u16; 128], off: u8 }

/// What is said at once, so that several programs can speak at the same time.
struct Line([u8; 1024], usize);
impl Write for Line { fn write_str(&mut self, s: &str) -> core::fmt::Result { let b = s.as_bytes(); self.0.get_mut(self.1..self.1 + b.len()).ok_or(core::fmt::Error)?.copy_from_slice(b); self.1 += b.len(); Ok(()) } }
macro_rules! say { ($($a:tt)*) => {{ let mut l = Line([0; 1024], 0); let _ = writeln!(l, $($a)*); let mut n = 0; WriteFile(GetStdHandle(-11i32 as u32), l.0.as_ptr(), l.1 as u32, &mut n, 0); }} }
struct Text<'a>(&'a [u16]);
impl core::fmt::Display for Text<'_> { fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result { for c in self.0.iter().take_while(|c| **c != 0) { f.write_char(*c as u8 as char)?; } Ok(()) } }
/// As `date '+%Y-%m-%d %H:%M:%S %w %j'` says it.
struct Fields([i32; 9]);
impl core::fmt::Display for Fields { fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result { let t = self.0; write!(f, "{}-{:02}-{:02} {:02}:{:02}:{:02} {} {:03}", t[5] + 1900, t[4] + 1, t[3], t[2], t[1], t[0], t[6], t[7] + 1) } }

const JANUARY: i64 = 1_768_480_496;
const JULY: i64 = 1_784_118_896;
const BEFORE: i64 = 11_644_473_600;
/// Hour and minute, asked in four ways that have to agree: Windows itself, C, a file's time, and the page that the system keeps. The page may take a minute to
/// follow another zone.
unsafe fn now(when: &str) -> u16 {
    unsafe {
        let page = |at: usize| ((0x7FFE_0000 + at) as *const i64).read_volatile();
        for tried in 0.. {
            let (mut w, mut f, mut l, mut s) = ([0u16; 8], 0u64, 0u64, [0u16; 8]);
            GetLocalTime(&mut w);
            let t = time(core::ptr::null_mut());
            let c = *localtime(&t);
            GetSystemTimeAsFileTime(&mut f);
            FileTimeToLocalFileTime(&f, &mut l);
            FileTimeToSystemTime(&l, &mut s);
            let p = (page(0x14) - page(0x20)) / 600_000_000;
            // The minute may have changed while it asked.
            if tried < 400 && (p / 60 % 24 != w[4] as i64 || p % 60 != w[5] as i64 || s[5] != w[5] || c[1] != w[5] as i32) { Sleep(200); continue; }
            say!("windows {when} {:02}:{:02} {:02}:{:02} {:02}:{:02} {:02}:{:02}", w[4], w[5], c[2], c[1], s[4], s[5], p / 60 % 24, p % 60);
            return w[4];
        }
        0
    }
}
#[unsafe(no_mangle)]
extern "system" fn start() -> ! {
    unsafe {
        let mut words = GetCommandLineA();
        while *words != 0 { words = words.add(1); }
        if *words.sub(1) == b'+' {
            let was = now("first");
            loop { let mut w = [0u16; 8]; GetLocalTime(&mut w); if w[4] != was { break; } Sleep(100); }
            now("then");
            ExitProcess(0)
        }
        _tzset();
        let mut z = core::mem::zeroed::<Zone>();
        let mut d = core::mem::zeroed::<Dynamic>();
        d.off = 7;
        let (a, b) = (GetTimeZoneInformation(&mut z), GetDynamicTimeZoneInformation(&mut d));
        say!("zone {a} {} {} {} {} {} {:?} {:?} {}", z.bias, z.more, z.summer_more, Text(&z.name), Text(&z.summer), z.from, z.summer_from, if a == b && d.zone == z && d.off == 0 { "same" } else { "differs" });
        let mut c = [7i32; 3];
        _get_timezone(&mut c[0]); _get_daylight(&mut c[1]); _get_dstbias(&mut c[2]);
        say!("c {} {} {}", c[0], c[1], c[2]);
        for (name, t) in [("january", JANUARY), ("july", JULY)] {
            let (l, g) = (*localtime(&t), *gmtime(&t));
            let mut text = [0u8; 64];
            let n = strftime(text.as_mut_ptr(), 64, c"%z %Z".as_ptr(), &l);
            say!("{name} local {} {} {}", Fields(l), l[8], core::str::from_utf8_unchecked(&text[..n]));
            say!("{name} utc {} {}", Fields(g), g[8]);
            // Only the date and the time are needed; the rest is filled in.
            let mut m = l;
            (m[6], m[7], m[8]) = (99, 999, -1);
            say!("{name} back {} {}", mktime(&mut m) - t, m == l);
            let (f, mut s, mut again, mut there, mut own) = (((t + BEFORE) * 10_000_000 + 1_230_000) as u64, [0u16; 8], 0u64, [0u16; 8], [0u16; 8]);
            FileTimeToSystemTime(&f, &mut s);
            let ok = SystemTimeToFileTime(&s, &mut again);
            say!("{name} file {ok} {}", again as i64 - f as i64);
            let ok = SystemTimeToTzSpecificLocalTime(core::ptr::null(), &s, &mut there) + SystemTimeToTzSpecificLocalTime(&z, &s, &mut own);
            let as_c = |w: [u16; 8]| w[4] as i32 == l[2] && w[5] as i32 == l[1] && w[3] as i32 == l[3] && w[2] as i32 == l[6] && w[7] == 123;
            say!("{name} there {ok} {} {}", as_c(there), as_c(own));
        }
        // An hour that comes twice in Lisbon, asked for without a word about summer and with one, and a day that isn't in the month.
        let twice = |summer: i32| mktime(&mut [0, 30, 1, 25, 9, 126, 0, 0, summer]);
        let mut odd = [0, 0, 12, 32, 12, 125, 0, 0, -1];
        mktime(&mut odd);
        say!("twice {} {} odd {}", twice(-1), twice(0), Fields(odd));
        // Noon in January and in July, by standard and by summer time.
        let noon = |month: i32, summer: i32| mktime(&mut [0, 0, 12, 15, month, 126, 0, 0, summer]);
        say!("by the other clock {} {} {} {}", noon(0, 0) - noon(0, -1), noon(0, 1) - noon(0, -1), noon(6, 0) - noon(6, -1), noon(6, 1) - noon(6, -1));
        let mut empty = 7u64;
        say!("empty {} {}", FileTimeToLocalFileTime(&0, &mut empty), empty as i64 / 10_000_000);
        // Every sixth hour of the year in the zone as Windows describes it, and by its own rules.
        let mut wrong = 0;
        for n in 0..1460 {
            let f = ((1_767_225_600 + n * 21_600 + BEFORE) * 10_000_000) as u64;
            let (mut s, mut a, mut b) = ([0u16; 8], [0u16; 8], [0u16; 8]);
            FileTimeToSystemTime(&f, &mut s);
            SystemTimeToTzSpecificLocalTime(core::ptr::null(), &s, &mut a);
            SystemTimeToTzSpecificLocalTime(&z, &s, &mut b);
            wrong += (a != b) as i32;
        }
        say!("year {wrong}");
        let mut f = 7u64;
        say!("no day {} {}", SystemTimeToFileTime(&[2026, 2, 0, 30, 0, 0, 0, 0], &mut f), f);
        // A zone that a program made up, and one that makes no sense.
        let mut o = [0u16; 8];
        let at = [2026, 7, 0, 1, 12, 0, 0, 0];
        for (name, month) in [("made up", 4), ("nonsense", 40)] {
            let z = Zone { bias: 300, more: 0, summer_more: -60, from: [0, 11, 0, 1, 2, 0, 0, 0], summer_from: [0, month, 0, 1, 2, 0, 0, 0], ..z };
            let ok = SystemTimeToTzSpecificLocalTime(&z, &at, &mut o);
            say!("{name} {ok} {}", o[4]);
        }
        ExitProcess(0)
    }
}
/// The linker asks for it because printing numbers could mean broken ones.
#[unsafe(no_mangle)]
static _fltused: i32 = 0;
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { unsafe { ExitProcess(99) } }
