//! Gives Windows' functions names with half a letter in them. For the tests: two such names look alike once they are text, so a
//! function that takes them opens, or overwrites, another file. Each has to say no, and why.
#![no_std]
#![no_main]
use core::{fmt::{self, Write}, ptr::{null, null_mut}};
type W = *const u16;
type A = *const u8;
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetStdHandle(n: u32) -> usize;
    fn WriteFile(h: usize, p: A, n: u32, done: *mut u32, o: usize) -> i32;
    fn ExitProcess(c: u32) -> !;
    fn SetLastError(e: u32);
    fn GetLastError() -> u32;
    fn CloseHandle(h: usize) -> i32;
    fn CreateFileW(n: W, a: u32, s: u32, x: usize, how: u32, f: u32, t: usize) -> usize;
    fn CreateFileA(n: A, a: u32, s: u32, x: usize, how: u32, f: u32, t: usize) -> usize;
    fn GetFileAttributesW(p: W) -> u32;
    fn GetFileAttributesA(p: A) -> u32;
    fn GetFileAttributesExW(p: W, l: u32, o: *mut u8) -> i32;
    fn SetFileAttributesW(p: W, a: u32) -> i32;
    fn DeleteFileW(p: W) -> i32;
    fn DeleteFileA(p: A) -> i32;
    fn CreateDirectoryW(p: W, s: usize) -> i32;
    fn CreateDirectoryA(p: A, s: usize) -> i32;
    fn RemoveDirectoryW(p: W) -> i32;
    fn RemoveDirectoryA(p: A) -> i32;
    fn SetCurrentDirectoryW(p: W) -> i32;
    fn SetCurrentDirectoryA(p: A) -> i32;
    fn MoveFileExW(a: W, b: W, f: u32) -> i32;
    fn MoveFileExA(a: A, b: A, f: u32) -> i32;
    fn MoveFileW(a: W, b: W) -> i32;
    fn MoveFileA(a: A, b: A) -> i32;
    fn CopyFileW(a: W, b: W, new: i32) -> i32;
    fn CopyFileA(a: A, b: A, new: i32) -> i32;
    fn FindFirstFileW(p: W, o: *mut u8) -> usize;
    fn FindFirstFileA(p: A, o: *mut u8) -> usize;
    fn FindFirstFileExW(p: W, l: u32, o: *mut u8, s: u32, x: usize, f: u32) -> usize;
    fn FindFirstFileExA(p: A, l: u32, o: *mut u8, s: u32, x: usize, f: u32) -> usize;
    fn GetFullPathNameW(p: W, n: u32, b: *mut u16, f: usize) -> u32;
    fn GetFullPathNameA(p: A, n: u32, b: *mut u8, f: usize) -> u32;
    fn GetLongPathNameW(p: W, b: *mut u16, n: u32) -> u32;
    fn GetShortPathNameW(p: W, b: *mut u16, n: u32) -> u32;
    fn GetTempFileNameW(d: W, p: W, u: u32, b: *mut u16) -> u32;
    fn SearchPathW(p: W, f: W, e: W, n: u32, b: *mut u16, l: usize) -> u32;
    fn FindNextFileW(h: usize, o: *mut u8) -> i32;
    fn GetEnvironmentVariableW(n: W, b: *mut u16, l: u32) -> u32;
    fn CreateProcessW(a: W, l: W, x: usize, y: usize, i: i32, f: u32, e: usize, d: W, si: *const u8, pi: *mut u8) -> i32;
    fn CreateProcessA(a: A, l: A, x: usize, y: usize, i: i32, f: u32, e: usize, d: A, si: *const u8, pi: *mut u8) -> i32;
}
#[link(name = "shlwapi", kind = "raw-dylib")]
unsafe extern "system" {
    fn PathCombineW(o: *mut u16, d: W, f: W) -> *mut u16;
    fn PathFileExistsW(p: W) -> i32;
}
#[link(name = "msvcrt", kind = "raw-dylib")]
unsafe extern "C" {
    fn _errno() -> *mut i32;
    fn fopen(n: A, m: A) -> usize;
    fn fclose(f: usize) -> i32;
    fn fopen_s(f: *mut usize, n: A, m: A) -> i32;
    fn _fsopen(n: A, m: A, share: i32) -> usize;
    fn _wfopen(n: W, m: W) -> usize;
    fn _wfopen_s(f: *mut usize, n: W, m: W) -> i32;
    fn _open(n: A, f: i32, mode: i32) -> i32;
    fn _wopen(n: W, f: i32, mode: i32) -> i32;
    fn _sopen_s(d: *mut i32, n: A, f: i32, share: i32, mode: i32) -> i32;
    fn _stat64(p: A, o: *mut u8) -> i32;
    fn _access(p: A, m: i32) -> i32;
    fn remove(p: A) -> i32;
    fn _unlink(p: A) -> i32;
    fn rename(a: A, b: A) -> i32;
    fn _mkdir(p: A) -> i32;
    fn _chdir(p: A) -> i32;
    fn _fullpath(b: *mut u8, p: A, n: usize) -> usize;
    fn _findfirst64i32(p: A, o: *mut u8) -> usize;
    fn _wsplitpath(p: W, d: *mut u16, r: *mut u16, n: *mut u16, e: *mut u16);
}
struct Out;
impl Write for Out { fn write_str(&mut self, t: &str) -> fmt::Result { let mut n = 0; unsafe { WriteFile(GetStdHandle(-11i32 as u32), t.as_ptr(), t.len() as u32, &mut n, 0) }; Ok(()) } }
/// What Windows' own functions leave behind, and what those of the C library do.
fn win(name: &str, f: impl FnOnce() -> bool) { unsafe { SetLastError(0); let yes = f(); let e = GetLastError(); let _ = writeln!(Out, "{name}: {}", if yes { "yes" } else { ["no, 0", "no, 123", "no, 206", "no, 2", "no, another"][match e { 0 => 0, 123 => 1, 206 => 2, 2 => 3, _ => 4 }] }); } }
fn c(name: &str, f: impl FnOnce() -> bool) { unsafe { *_errno() = 0; let yes = f(); let e = *_errno(); let _ = writeln!(Out, "{name}: {} {e}", if yes { "yes" } else { "no" }); } }
fn text<const N: usize>(parts: &[&[u16]]) -> [u16; N] { let mut o = [0; N]; for (o, c) in o.iter_mut().zip(parts.iter().copied().flatten()) { *o = *c; } o }
fn wide<const N: usize>(s: &str) -> [u16; N] { let mut o = [0; N]; for (o, c) in o.iter_mut().zip(s.encode_utf16()) { *o = c; } o }
const NONE: usize = usize::MAX;

#[unsafe(no_mangle)]
extern "system" fn start() -> ! {
    unsafe {
        let (keep, keep_a) = (wide::<40>("C:\\tmp\\w\\keep"), c"C:\\tmp\\w\\keep".as_ptr() as A);
        let half = |c: u16| text::<40>(&[&wide::<9>("C:\\tmp\\w\\"), &[b'a' as u16, c]]);
        let (one, two) = (half(0xD800), half(0xDC01));
        let (p, q) = (one.as_ptr(), two.as_ptr());
        let bad = c"C:\\tmp\\w\\a\xFF".as_ptr() as A;
        let (mut b, mut o) = ([0u16; 300], [0u8; 700]);
        let (b, o) = (b.as_mut_ptr(), o.as_mut_ptr());
        let made = |h: usize| { if h != NONE { CloseHandle(h); } h != NONE };
        let opened = |f: usize| { if f != 0 { fclose(f); } f != 0 };
        // Values that aren't text either. One that counts as empty turns `%PLACE%\old` into another folder.
        for n in ["PLACE\0", "HOME\0", "USERPROFILE\0", "PATH\0"] {
            let l = GetEnvironmentVariableW(wide::<20>(n).as_ptr(), b, 300) as usize;
            let _ = write!(Out, "{} ", n.trim_end_matches('\0'));
            for x in core::slice::from_raw_parts(b, l.min(300)) { let _ = if (32..127).contains(x) { Out.write_char(*x as u8 as char) } else { write!(Out, "<{x:x}>") }; }
            let _ = writeln!(Out);
        }
        win("found by PATH", || CreateProcessW(null(), wide::<20>("true").as_ptr(), 0, 0, 0, 0, 0, null(), [0u8; 200].as_ptr(), [0u8; 24].as_mut_ptr()) != 0);
        // A file whose name is no text is shown with a sign for it. If another has that very sign, a program would open the wrong one.
        for (what, n) in [("alone", "C:\\tmp\\alone*\0"), ("twins", "C:\\tmp\\twins*\0")] {
            let (h, mut k) = (FindFirstFileW(wide::<20>(n).as_ptr(), o), 0);
            if h != NONE { k = 1; while FindNextFileW(h, o) != 0 { k += 1; } }
            let _ = writeln!(Out, "{what}: {k}, the last has {} bytes", (o as *const u32).add(8).read_unaligned());
        }
        // The way Rust's own library opens a file.
        win("full and create one", || GetFullPathNameW(p, 300, b, 0) != 0 && made(CreateFileW(b, 0x4000_0000, 0, 0, 2, 0, 0)));
        win("full and create two", || GetFullPathNameW(q, 300, b, 0) != 0 && made(CreateFileW(b, 0x4000_0000, 0, 0, 2, 0, 0)));
        win("CreateFileW", || made(CreateFileW(p, 0x4000_0000, 0, 0, 2, 0, 0)));
        win("CreateFileA", || made(CreateFileA(bad, 0x4000_0000, 0, 0, 2, 0, 0)));
        win("CreateDirectoryW", || CreateDirectoryW(p, 0) != 0);
        win("CreateDirectoryA", || CreateDirectoryA(bad, 0) != 0);
        win("CopyFileW to", || CopyFileW(keep.as_ptr(), p, 0) != 0);
        win("CopyFileW from", || CopyFileW(p, keep.as_ptr(), 0) != 0);
        win("CopyFileA to", || CopyFileA(keep_a, bad, 0) != 0);
        win("MoveFileExW to", || MoveFileExW(keep.as_ptr(), p, 1) != 0);
        win("MoveFileExW from", || MoveFileExW(p, keep.as_ptr(), 1) != 0);
        win("MoveFileExA to", || MoveFileExA(keep_a, bad, 1) != 0);
        win("MoveFileW to", || MoveFileW(keep.as_ptr(), p) != 0);
        win("MoveFileA to", || MoveFileA(keep_a, bad) != 0);
        win("GetFileAttributesW", || GetFileAttributesW(p) != u32::MAX);
        win("GetFileAttributesA", || GetFileAttributesA(bad) != u32::MAX);
        win("GetFileAttributesExW", || GetFileAttributesExW(p, 0, o) != 0);
        win("SetFileAttributesW", || SetFileAttributesW(p, 0x80) != 0);
        win("DeleteFileW", || DeleteFileW(p) != 0);
        win("DeleteFileA", || DeleteFileA(bad) != 0);
        win("RemoveDirectoryW", || RemoveDirectoryW(p) != 0);
        win("RemoveDirectoryA", || RemoveDirectoryA(bad) != 0);
        win("SetCurrentDirectoryW", || SetCurrentDirectoryW(p) != 0);
        // The way there is text, the folder isn't: from then on every whole path the program is told would lead to another one.
        win("SetCurrentDirectoryW by a link", || SetCurrentDirectoryW(wide::<20>("C:\\tmp\\plain").as_ptr()) != 0);
        win("SetCurrentDirectoryA", || SetCurrentDirectoryA(bad) != 0);
        win("FindFirstFileW", || FindFirstFileW(p, o) != NONE);
        win("FindFirstFileA", || FindFirstFileA(bad, o) != NONE);
        win("FindFirstFileExW", || FindFirstFileExW(p, 0, o, 0, 0, 0) != NONE);
        win("FindFirstFileExA", || FindFirstFileExA(bad, 0, o, 0, 0, 0) != NONE);
        win("GetFullPathNameW", || GetFullPathNameW(p, 300, b, 0) != 0);
        win("GetFullPathNameA", || GetFullPathNameA(bad, 300, b as *mut u8, 0) != 0);
        win("GetLongPathNameW", || GetLongPathNameW(p, b, 300) != 0);
        win("GetShortPathNameW", || GetShortPathNameW(p, b, 300) != 0);
        win("GetTempFileNameW folder", || GetTempFileNameW(p, keep.as_ptr(), 7, b) != 0);
        win("GetTempFileNameW start", || GetTempFileNameW(wide::<9>("C:\\tmp\\w").as_ptr(), [0xD800u16, 0].as_ptr(), 0, b) != 0);
        win("SearchPathW", || SearchPathW(null(), [b'a' as u16, 0xD800, 0].as_ptr(), null(), 300, b, 0) != 0);
        win("PathCombineW", || !PathCombineW(b, keep.as_ptr(), [0xD800u16, 0].as_ptr()).is_null());
        win("PathFileExistsW", || PathFileExistsW(p) != 0);
        let mut si = [0u8; 104];
        si[0] = 104;
        let mut pi = [0u8; 24];
        let pi = pi.as_mut_ptr();
        win("CreateProcessW", || CreateProcessW(p, null(), 0, 0, 0, 0, 0, null(), si.as_ptr(), pi) != 0);
        win("CreateProcessW line", || CreateProcessW(null(), p, 0, 0, 0, 0, 0, null(), si.as_ptr(), pi) != 0);
        win("CreateProcessA", || CreateProcessA(bad, null(), 0, 0, 0, 0, 0, null(), si.as_ptr(), pi) != 0);

        let (r, w) = (c"r".as_ptr() as A, c"w".as_ptr() as A);
        c("fopen", || opened(fopen(bad, w)));
        c("fopen_s", || { let mut f = 0; fopen_s(&mut f, bad, w) == 0 && opened(f) });
        c("_fsopen", || opened(_fsopen(bad, w, 0x40)));
        c("_wfopen", || opened(_wfopen(p, wide::<2>("w").as_ptr())));
        c("_wfopen_s", || { let mut f = 0; _wfopen_s(&mut f, p, wide::<2>("w").as_ptr()) == 0 && opened(f) });
        c("_open", || _open(bad, 0x101, 0x180) >= 0);
        c("_wopen", || _wopen(p, 0x101, 0x180) >= 0);
        c("_sopen_s", || { let mut d = 0; _sopen_s(&mut d, bad, 0x101, 0x40, 0x180) == 0 });
        c("_stat64", || _stat64(bad, o) == 0);
        c("_access", || _access(bad, 0) == 0);
        c("rename", || rename(keep_a, bad) == 0);
        c("_mkdir", || _mkdir(bad) == 0);
        c("_chdir by a link", || _chdir(c"C:\\tmp\\plain".as_ptr() as A) == 0);
        c("_chdir", || _chdir(bad) == 0);
        c("remove", || remove(bad) == 0);
        c("_unlink", || _unlink(bad) == 0);
        c("_fullpath", || _fullpath(b as *mut u8, bad, 300) != 0);
        c("_findfirst64i32", || _findfirst64i32(bad, o) != NONE);
        c("_wsplitpath", || { *b = 1; _wsplitpath(p, null_mut(), null_mut(), b, null_mut()); *b != 0 });

        // Names that are too long, and one that is there already.
        let mut long = [b'n' as u16; 310];
        for (o, c) in long.iter_mut().zip(wide::<9>("C:\\tmp\\w\\")) { *o = c; }
        long[309] = 0;
        let mut long_a = [0u8; 310];
        for (o, c) in long_a.iter_mut().zip(long) { *o = c as u8; }
        win("long CreateFileW", || made(CreateFileW(long.as_ptr(), 0x4000_0000, 0, 0, 2, 0, 0)));
        win("long DeleteFileW", || DeleteFileW(long.as_ptr()) != 0);
        win("long MoveFileW", || MoveFileW(keep.as_ptr(), long.as_ptr()) != 0);
        c("long fopen", || opened(fopen(long_a.as_ptr(), w)));
        c("long remove", || remove(long_a.as_ptr()) == 0);
        c("missing remove", || remove(c"C:\\tmp\\w\\missing".as_ptr() as A) == 0);
        c("in a file _access", || _access(c"C:\\tmp\\w\\keep\\x".as_ptr() as A, 0) == 0);
        c("a folder remove", || remove(c"C:\\tmp\\w".as_ptr() as A) == 0);
        c("missing _findfirst64i32", || _findfirst64i32(c"C:\\tmp\\w\\missing".as_ptr() as A, o) != NONE);
        c("_mkdir there", || _mkdir(c"C:\\tmp\\w".as_ptr() as A) == 0);
        c("rename there", || rename(c"C:\\tmp\\hosts".as_ptr() as A, keep_a) == 0);

        // Whole letters go on working, also those that are two halves here.
        let good = wide::<40>("C:\\tmp\\w\\Źdźbło😀");
        win("good CreateFileW", || made(CreateFileW(good.as_ptr(), 0x4000_0000, 0, 0, 2, 0, 0)));
        win("good GetFullPathNameW", || GetFullPathNameW(good.as_ptr(), 300, b, 0) == 17);
        c("good fopen", || opened(fopen("C:\\tmp\\w\\Źdźbło😀\0".as_ptr(), r)));
        c("good remove", || remove("C:\\tmp\\w\\Źdźbło😀\0".as_ptr()) == 0);
        ExitProcess(0)
    }
}
/// Linking asks for this mark of programs that use fractions, which Windows' C library would have.
#[unsafe(no_mangle)]
static _fltused: i32 = 0;
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { unsafe { ExitProcess(99) } }
