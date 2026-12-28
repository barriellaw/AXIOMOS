//! A real Windows console program: it only knows Windows calls, nothing about AXIOM.
#![no_std]
#![no_main]
use core::{fmt::{self, Write}, sync::atomic::{AtomicU32, Ordering::Relaxed}};
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetStdHandle(n: u32) -> usize;
    fn WriteFile(h: usize, p: *const u8, n: u32, done: *mut u32, o: usize) -> i32;
    fn ReadFile(h: usize, p: *mut u8, n: u32, done: *mut u32, o: usize) -> i32;
    fn CreateFileW(n: *const u16, access: u32, share: u32, sec: usize, how: u32, attr: u32, t: usize) -> usize;
    fn DeleteFileW(n: *const u16) -> i32;
    fn CloseHandle(h: usize) -> i32;
    fn GetCommandLineW() -> *const u16;
    fn CreateThread(s: usize, stack: usize, f: extern "system" fn(usize) -> u32, a: usize, flags: u32, id: *mut u32) -> usize;
    fn WaitForMultipleObjects(n: u32, h: *const usize, all: i32, ms: u32) -> u32;
    fn GetLastError() -> u32;
    fn FileTimeToSystemTime(f: *const u64, t: *mut [u16; 8]) -> i32;
    fn ExitProcess(c: u32) -> !;
}
struct Out;
impl Write for Out { fn write_str(&mut self, s: &str) -> fmt::Result { let mut n = 0; unsafe { WriteFile(GetStdHandle(-11i32 as u32), s.as_ptr(), s.len() as u32, &mut n, 0) }; Ok(()) } }
static SUM: AtomicU32 = AtomicU32::new(0);
extern "system" fn work(k: usize) -> u32 { for i in 0..1000 { if i % 4 == k as u32 { SUM.fetch_add(i, Relaxed); } } 0 }

#[unsafe(no_mangle)]
extern "system" fn start() -> ! {
    let mut o = Out;
    let _ = writeln!(o, "Hello from a Windows program!");
    unsafe {
        let mut p = GetCommandLineW();
        let _ = write!(o, "I was started as: ");
        let mut last = 0;
        while *p != 0 { last = last << 8 | *p as u64 & 255; let _ = o.write_char(char::from_u32(*p as u32).unwrap_or('?')); p = p.add(1); }
        // What is typed, until Control+Z.
        if last & 0xFF_FFFF_FFFF == u64::from_be_bytes(*b"\0\0\0reads") {
            let (mut b, mut n) = ([0u8; 64], 0);
            while ReadFile(GetStdHandle(-10i32 as u32), b.as_mut_ptr(), 64, &mut n, 0) != 0 && n > 0 { let _ = write!(o, "\nread {n}"); }
            let _ = writeln!(o, "\nthe end of what was typed");
            ExitProcess(3)
        }
        let mut h = [0usize; 4];
        for (k, h) in h.iter_mut().enumerate() { *h = CreateThread(0, 0, work, k, 0, core::ptr::null_mut()); }
        WaitForMultipleObjects(4, h.as_ptr(), 1, u32::MAX);
        let _ = writeln!(o, "\nFour threads added 0 to 999 and got {}.", SUM.load(Relaxed));
        let mut name = [0u16; 32];
        for (a, b) in name.iter_mut().zip(b"C:\\tmp\\from-windows.txt") { *a = *b as u16; }
        let f = CreateFileW(name.as_ptr(), 0x4000_0000, 0, 0, 2, 0x80, 0);
        let mut n = 0;
        WriteFile(f, b"kept in a file".as_ptr(), 14, &mut n, 0);
        CloseHandle(f);
        let f = CreateFileW(name.as_ptr(), 0x8000_0000, 1, 0, 3, 0x80, 0);
        let mut b = [0u8; 64];
        ReadFile(f, b.as_mut_ptr(), 64, &mut n, 0);
        CloseHandle(f);
        DeleteFileW(name.as_ptr());
        let gone = CreateFileW(name.as_ptr(), 0x8000_0000, 1, 0, 3, 0x80, 0) == usize::MAX && GetLastError() == 2;
        let _ = writeln!(o, "A file gave back \"{}\", and deleting it {}.", core::str::from_utf8(&b[..n as usize]).unwrap_or("?"), if gone { "worked" } else { "failed" });
        // One billion seconds after 1970 was a Sunday in September 2001.
        let mut t = [0u16; 8];
        FileTimeToSystemTime(&((11_644_473_600 + 1_000_000_000) * 10_000_000), &mut t);
        let _ = writeln!(o, "The billionth second was {}-{:02}-{:02} {:02}:{:02}, weekday {}.", t[0], t[1], t[3], t[4], t[5], t[2]);
        ExitProcess(7)
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { unsafe { ExitProcess(99) } }
/// The linker looks for this name when code uses decimal numbers.
#[unsafe(no_mangle)]
static _fltused: i32 = 0;
