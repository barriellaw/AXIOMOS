//! Copies a file onto itself by every name it has, and says after each try how much is left of it. For the tests.
#![no_std]
#![no_main]
use core::fmt::{self, Write};
type W = *const u16;
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetStdHandle(n: u32) -> usize;
    fn WriteFile(h: usize, p: *const u8, n: u32, done: *mut u32, o: usize) -> i32;
    fn ExitProcess(c: u32) -> !;
    fn SetLastError(e: u32);
    fn GetLastError() -> u32;
    fn CopyFileW(a: W, b: W, new: i32) -> i32;
    fn CopyFileA(a: *const u8, b: *const u8, new: i32) -> i32;
    fn FormatMessageA(f: u32, s: usize, n: u32, l: u32, b: *mut u8, room: u32, a: usize) -> u32;
    fn GetFileAttributesExW(p: W, l: u32, o: *mut u32) -> i32;
}
struct Out;
impl Write for Out { fn write_str(&mut self, t: &str) -> fmt::Result { let mut n = 0; unsafe { WriteFile(GetStdHandle(-11i32 as u32), t.as_ptr(), t.len() as u32, &mut n, 0) }; Ok(()) } }
fn wide(s: &str) -> [u16; 40] { let mut o = [0; 40]; for (o, c) in o.iter_mut().zip(s.encode_utf16()) { *o = c; } o }
fn tell(what: &str, f: impl FnOnce() -> i32) {
    let mut o = [0u32; 9];
    let (yes, e) = unsafe { SetLastError(0); (f(), GetLastError()) };
    let there = unsafe { GetFileAttributesExW(wide("C:\\tmp\\c\\self").as_ptr(), 0, o.as_mut_ptr()) };
    let _ = writeln!(Out, "{what}: {} {e}, {} bytes left", if yes != 0 { "yes" } else { "no" }, if there != 0 { o[8] } else { 0 });
}
#[unsafe(no_mangle)]
extern "system" fn start() -> ! {
    let copy = |a: &str, b: &str, new| unsafe { CopyFileW(wide(a).as_ptr(), wide(b).as_ptr(), new) };
    let own = "C:\\tmp\\c\\self";
    tell("the same name", || copy(own, own, 0));
    tell("other capitals", || copy(own, "C:\\TMP\\c\\SELF", 0));
    tell("another way there", || copy(own, "C:\\tmp\\c\\..\\c\\self", 0));
    tell("onto a link", || copy(own, "C:\\tmp\\c\\soft", 0));
    tell("from a link", || copy("C:\\tmp\\c\\soft", own, 0));
    tell("a second name", || copy(own, "C:\\tmp\\c\\hard", 0));
    tell("in bytes", || unsafe { CopyFileA(c"C:\\tmp\\c\\self".as_ptr().cast(), c"C:\\tmp\\c\\Self".as_ptr().cast(), 0) });
    tell("only if new", || copy(own, own, 1));
    tell("one that is missing", || copy("C:\\tmp\\c\\none", "C:\\tmp\\c\\none", 0));
    tell("over another", || copy(own, "C:\\tmp\\c\\other", 0));
    let mut b = [0u8; 200];
    let n = unsafe { FormatMessageA(0x1200, 0, 32, 0, b.as_mut_ptr(), 200, 0) } as usize;
    let _ = writeln!(Out, "32 means: {}", core::str::from_utf8(&b[..n.min(200)]).unwrap_or("no text").trim());
    unsafe { ExitProcess(0) }
}
/// Linking asks for this mark of programs that use fractions, which Windows' C library would have.
#[unsafe(no_mangle)]
static _fltused: i32 = 0;
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { unsafe { ExitProcess(99) } }
