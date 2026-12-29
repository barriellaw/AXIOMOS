//! Uses the clipboard and text boxes the way Windows programs do, and says what came of it. For the tests: `pad.exe WHAT`.
#![no_std]
#![no_main]
use core::{fmt::{self, Write}, sync::atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst}};
type W = *const u16;
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetStdHandle(n: u32) -> usize;
    fn WriteFile(h: usize, p: *const u8, n: u32, done: *mut u32, o: usize) -> i32;
    fn ExitProcess(c: u32) -> !;
    fn GetCommandLineA() -> *const u8;
    fn GetLastError() -> u32;
    fn GlobalAlloc(f: u32, n: usize) -> usize;
    fn GlobalLock(h: usize) -> *mut u8;
    fn GlobalUnlock(h: usize) -> i32;
    fn CreateProcessA(n: usize, line: *mut u8, a: usize, b: usize, i: i32, f: u32, e: usize, d: usize, s: *const [u32; 26], p: *mut [usize; 3]) -> i32;
    fn WaitForSingleObject(h: usize, ms: u32) -> u32;
    fn Sleep(ms: u32);
}
#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn RegisterClassW(c: *const Class) -> u16;
    fn CreateWindowExW(x: u32, c: W, t: W, s: u32, a: i32, b: i32, w: i32, h: i32, p: usize, m: usize, i: usize, l: usize) -> usize;
    fn DefWindowProcW(h: usize, m: u32, w: usize, l: isize) -> isize;
    fn GetMessageW(m: *mut Msg, h: usize, a: u32, b: u32) -> i32;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn PostQuitMessage(c: i32);
    fn LoadAcceleratorsW(m: usize, n: usize) -> usize;
    fn GetAsyncKeyState(k: i32) -> i16;
    fn CreatePopupMenu() -> usize;
    fn AppendMenuW(m: usize, f: u32, id: usize, t: *const u16) -> i32;
    fn TrackPopupMenu(m: usize, f: u32, x: i32, y: i32, r: i32, h: usize, p: usize) -> i32;
    fn TranslateAcceleratorW(h: usize, t: usize, m: *const Msg) -> i32;
    fn SendMessageW(h: usize, m: u32, w: usize, l: isize) -> isize;
    fn SendMessageA(h: usize, m: u32, w: usize, l: isize) -> isize;
    fn GetWindowTextW(h: usize, p: *mut u16, n: i32) -> i32;
    fn SetWindowTextW(h: usize, t: W) -> i32;
    fn SetFocus(h: usize) -> usize;
    fn OpenClipboard(h: usize) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(f: u32, h: usize) -> usize;
    fn GetClipboardData(f: u32) -> usize;
    fn IsClipboardFormatAvailable(f: u32) -> i32;
    fn CountClipboardFormats() -> i32;
    fn EnumClipboardFormats(f: u32) -> u32;
    fn GetClipboardOwner() -> usize;
    fn RegisterClipboardFormatA(n: *const u8) -> u32;
    fn RegisterClipboardFormatW(n: W) -> u32;
}
#[link(name = "comdlg32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetOpenFileNameW(o: *mut [u64; 19]) -> i32;
    fn GetSaveFileNameW(o: *mut [u64; 19]) -> i32;
    fn GetOpenFileNameA(o: *mut [u64; 19]) -> i32;
    fn GetSaveFileNameA(o: *mut [u64; 19]) -> i32;
    fn CommDlgExtendedError() -> u32;
}
#[repr(C)]
struct Class { style: u32, proc: extern "system" fn(usize, u32, usize, isize) -> isize, extra: [i32; 2], instance: usize, icon: usize, cursor: usize, brush: usize, menu: usize, name: W }
#[repr(C)]
#[derive(Default)]
struct Msg { h: usize, m: u32, w: usize, l: isize, t: u32, p: [i32; 2], x: u32 }

struct Out;
impl Write for Out { fn write_str(&mut self, s: &str) -> fmt::Result { unsafe { WriteFile(GetStdHandle(-11i32 as u32), s.as_ptr(), s.len() as u32, &mut 0, 0) }; Ok(()) } }
macro_rules! say { ($($t:tt)*) => { { let _ = writeln!(Out, $($t)*); } } }
/// A text from UTF-16, with its line ends to be seen.
struct Wide<'a>(&'a [u16]);
impl fmt::Display for Wide<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for c in char::decode_utf16(self.0.iter().copied().take_while(|c| *c != 0)) { match c.unwrap_or('?') { '\r' => f.write_str("<r>")?, '\n' => f.write_str("<n>")?, c => f.write_char(c)? } }
        Ok(())
    }
}
struct Bytes(*const u8);
impl fmt::Display for Bytes {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { let mut p = self.0; unsafe { while *p != 0 { match *p { b'\r' => f.write_str("<r>")?, b'\n' => f.write_str("<n>")?, b if b < 127 => f.write_char(b as char)?, b => write!(f, "<{b:x}>")? } p = p.add(1); } } Ok(()) }
}
/// A text as UTF-16, with a zero behind it.
struct Text([u16; 128]);
fn wide(s: &str) -> Text { let mut t = [0; 128]; for (o, c) in t.iter_mut().zip(s.encode_utf16()) { *o = c; } Text(t) }

/// Memory with these bytes and nothing behind them.
unsafe fn memory(b: &[u8]) -> usize { unsafe { let h = GlobalAlloc(2, b.len()); let p = GlobalLock(h); for (i, b) in b.iter().enumerate() { p.add(i).write(*b); } GlobalUnlock(h); h } }
unsafe fn units(u: &[u16]) -> usize { unsafe { memory(core::slice::from_raw_parts(u.as_ptr() as *const u8, u.len() * 2)) } }
/// What is on the clipboard, looked at as a program would that wants to paste it.
fn shows(what: &str) {
    unsafe {
        let open = OpenClipboard(0);
        let h = GetClipboardData(13);
        if h == 0 { say!("{what}: nothing"); } else { say!("{what}: {}", Wide(core::slice::from_raw_parts(GlobalLock(h) as *const u16, 100))); GlobalUnlock(h); }
        if open != 0 { CloseClipboard(); }
    }
}
fn clipboard() {
    unsafe {
        shows("found");
        OpenClipboard(0);
        let (a, b, c) = (GetClipboardData(1), GetClipboardData(13), GetClipboardData(13));
        say!("bytes: {}", Bytes(GlobalLock(a)));
        say!("the same again: {}", b == c && a != b);
        say!("there: {} {} {} {}", IsClipboardFormatAvailable(13), IsClipboardFormatAvailable(1), IsClipboardFormatAvailable(7), IsClipboardFormatAvailable(2));
        let own = RegisterClipboardFormatA(c"Pad's own".as_ptr() as _);
        say!("a name has one number: {}", own >= 0xC000 && own == RegisterClipboardFormatW(wide("PAD'S OWN").0.as_ptr()) && own != RegisterClipboardFormatA(c"Another".as_ptr() as _));
        // The last letter is half of one, and there is no zero at the end.
        EmptyClipboard();
        say!("emptied: {}", GetClipboardData(13));
        let h = units(&[b'o' as u16, 13, 10, 0x4E16, 0xD83D]);
        say!("set: {}", SetClipboardData(13, h) == h);
        // The poorer form after it changes nothing.
        SetClipboardData(1, memory(b"o ??\0"));
        SetClipboardData(own, memory(b"mine"));
        let (mut f, mut n) = (0, 0);
        loop { f = EnumClipboardFormats(f); if f == 0 { break; } n += 1; if f == own { say!("own is number {n} of {}", CountClipboardFormats()); } }
        CloseClipboard();
        say!("closed twice: {} {}", CloseClipboard(), GetLastError());
        shows("mine");
        say!("own: {}", IsClipboardFormatAvailable(own));
        // Another program copies something, while this one still reads what was there.
        OpenClipboard(0);
        let held = GlobalLock(GetClipboardData(1));
        let mut line = [0u8; 200];
        let mut p = GetCommandLineA();
        let mut i = 0;
        while *p != 0 && i < 190 { line[i] = *p; p = p.add(1); i += 1; }
        line[i - 1] = b'o';
        let (mut s, mut made) = ([0u32; 26], [0usize; 3]);
        s[0] = 104;
        CreateProcessA(0, line.as_mut_ptr(), 0, 0, 1, 0, 0, 0, &s, &mut made);
        WaitForSingleObject(made[0], 10000);
        say!("own after another: {}", IsClipboardFormatAvailable(own));
        // Whatever was let go is given out again first.
        for n in 1..200 { let p = GlobalLock(GlobalAlloc(2, n)); for i in 0..n { p.add(i).write(b'z'); } }
        say!("still readable: {}", *held == b'o' && *held.add(1) == 13 && *held.add(2) == 10);
        CloseClipboard();
        shows("another's");
        // Too much is refused, and what was there stays. So it does when the program empties it first.
        OpenClipboard(0);
        EmptyClipboard();
        let big = GlobalAlloc(0x42, 3 << 20);
        let p = GlobalLock(big);
        for i in 0..(2 << 20) { p.add(i).write(b'x'); }
        say!("too much: {}", SetClipboardData(1, big));
        CloseClipboard();
        shows("still");
        OpenClipboard(0);
        EmptyClipboard();
        CloseClipboard();
        shows("in the end");
        say!("without opening: {} {}", SetClipboardData(1, memory(b"no\0")), GetLastError());
    }
}
fn put(s: &[u8]) { unsafe { OpenClipboard(0); EmptyClipboard(); SetClipboardData(1, memory(s)); CloseClipboard(); } }

fn is(what: &str, h: usize) {
    let mut t = [0u16; 200];
    let (mut a, mut b) = (0u32, 0u32);
    unsafe { GetWindowTextW(h, t.as_mut_ptr(), 200); SendMessageW(h, 0xB0, &raw mut a as usize, &raw mut b as isize); }
    say!("{what}: {} [{a} {b}]", Wide(&t));
}
fn boxes() {
    unsafe {
        let edit = |style: u32, t: &str| CreateWindowExW(0, wide("EDIT").0.as_ptr(), wide(t).0.as_ptr(), 0x1000_0000 | style, 0, 0, 300, 100, 0, 0, 0, 0);
        let send = |h: usize, m: u32, w: usize, l: isize| SendMessageW(h, m, w, l);
        let h = edit(4, "a\u{1F600}b\r\nsecond\r\nthird");
        is("new", h);
        send(h, 0xB1, 0, -1);
        is("all", h);
        say!("lines: {} begin at {} {} {}, and {} {} {} are in", send(h, 0xBA, 0, 0), send(h, 0xBB, 1, 0), send(h, 0xBB, 2, 0), send(h, 0xBB, 3, 0), send(h, 0xC9, 5, 0), send(h, 0xC9, 13, 0), send(h, 0xC9, 14, 0));
        send(h, 0xB1, 12, 6);
        is("backwards", h);
        send(h, 0x301, 0, 0);
        shows("copied");
        send(h, 0xB1, usize::MAX, 0);
        is("none", h);
        send(h, 0x301, 0, 0);
        send(h, 0x300, 0, 0);
        shows("after none");
        send(h, 0xB1, 6, 12);
        send(h, 0xC2, 1, wide("X\r\nY").0.as_ptr() as isize);
        is("replaced", h);
        SendMessageA(h, 0xC2, 1, c"\u{e9}!".as_ptr() as isize);
        is("and in bytes", h);
        send(h, 0xB1, 0, 3);
        send(h, 0x300, 0, 0);
        is("cut", h);
        shows("which was");
        send(h, 0xB1, 100, 100);
        send(h, 0x302, 0, 0);
        is("pasted", h);
        send(h, 0xB1, 0, 3);
        send(h, 0x303, 0, 0);
        is("cleared", h);
        shows("and still");
        send(h, 0xB1, 0, 1);
        send(h, 0x102, b'Q' as usize, 1);
        send(h, 0x102, 0x16, 1);
        send(h, 0x100, b'V' as usize, 1);
        is("typed", h);
        send(h, 0xB1, 0, 3);
        send(h, 0x102, 8, 1);
        is("erased", h);
        say!("undo: {}", send(h, 0xC6, 0, 0));
        // One that only shows a text gives it, and keeps it.
        let r = edit(0x804, "read me");
        send(r, 0xB1, 0, 4);
        for m in [0x300, 0x302, 0x303] { send(r, m, 0, 0); }
        is("only shows", r);
        shows("but gives");
        // One for passwords gives nothing.
        let p = edit(0x20, "secret");
        send(p, 0xB1, 0, -1);
        send(p, 0x301, 0, 0);
        send(p, 0x300, 0, 0);
        is("secret", p);
        shows("no secret");
        put(b"one\r\ntwo\0");
        send(p, 0x302, 0, 0);
        is("one line", p);
        let m = edit(4, "");
        put(b"one\ntwo\r\n\0 more");
        send(m, 0x302, 0, 0);
        is("two lines", m);
    }
}

/// The box for a file, with a suggestion, a folder to start in, and `txt` for a name without an ending. `room`: how long the answer may be.
fn chooses(what: &str, ask: unsafe extern "system" fn(*mut [u64; 19]) -> i32, bytes: bool, name: &str, room: usize) {
    unsafe {
        let (mut wide_name, mut name_only, mut b, mut b_only) = (wide(name).0, [0u16; 40], [0u8; 128], [0u8; 40]);
        for (o, c) in b.iter_mut().zip(name.bytes()) { *o = c; }
        let (folder, title, ending) = (wide("C:\\home\\d"), wide("Pad's box"), wide("txt"));
        let mut o = [0u64; 19];
        o[0] = 152;
        (o[7], o[9]) = (room as u64, 40);
        (o[6], o[8], o[10], o[11], o[13]) = if bytes { (b.as_mut_ptr() as u64, b_only.as_mut_ptr() as u64, c"C:\\home\\d".as_ptr() as u64, c"Pad's box".as_ptr() as u64, c"txt".as_ptr() as u64) }
            else { (wide_name.as_mut_ptr() as u64, name_only.as_mut_ptr() as u64, folder.0.as_ptr() as u64, title.0.as_ptr() as u64, ending.0.as_ptr() as u64) };
        let r = ask(&mut o);
        let (at, end, e) = (o[12] >> 32 & 0xFFFF, o[12] >> 48, CommDlgExtendedError());
        if r == 0 { say!("{what}: 0 error {e:x} needs {}", if e != 0x3003 { 0 } else if bytes { b[0] as u16 | (b[1] as u16) << 8 } else { wide_name[0] }); }
        else if bytes { say!("{what}: {} {} at {at} {end}, {e:x}", Bytes(b.as_ptr()), Bytes(b_only.as_ptr())); } else { say!("{what}: {} {} at {at} {end}, {e:x}", Wide(&wide_name), Wide(&name_only)); }
    }
}

static EDIT: AtomicUsize = AtomicUsize::new(0);
static CHANGES: AtomicU32 = AtomicU32::new(0);
extern "system" fn proc(h: usize, m: u32, w: usize, l: isize) -> isize {
    unsafe {
        let edit = EDIT.load(SeqCst);
        match m {
            0x111 if w == 0x1_0000 | 5 => { SendMessageW(edit, 0x302, 0, 0); 0 }
            // Says that there is a text, and has it only when somebody asks. Then it is busy for a while, and the keys pressed meanwhile wait.
            0x111 if w == 0x1_0000 | 6 => { OpenClipboard(h); EmptyClipboard(); SetClipboardData(13, 0); CloseClipboard(); say!("owner: {}", GetClipboardOwner() == h); Sleep(1500); 0 }
            0x111 if w == 0x1_0000 | 7 => { chooses("open", GetOpenFileNameW, false, "", 128); 0 }
            0x111 if w == 0x1_0000 | 8 => { chooses("save", GetSaveFileNameW, false, "Letter", 128); 0 }
            0x111 if w == 0x1_0000 | 9 => { chooses("in bytes", GetSaveFileNameA, true, "C:\\home\\d\\sub\\new.c", 128); chooses("too long", GetOpenFileNameA, true, "", 10); chooses("too long", GetOpenFileNameW, false, "", 10); chooses("pattern", GetSaveFileNameW, false, "*.txt", 128); 0 }
            0x111 if matches!(w, 0x1_000A..=0x1_000C) => { say!("command {}", w & 0xFFFF); 0 }
            0x305 => { SetClipboardData(w as u32, units(&wide("made later").0)); 0 }
            0x111 if w >> 16 == 0x300 => { CHANGES.fetch_add(1, SeqCst); 0 }
            0x10 => { is("the box", edit); say!("changes: {}", CHANGES.load(SeqCst)); DefWindowProcW(h, m, w, l) }
            2 => { PostQuitMessage(0); 0 }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}
/// `keys`: says every key as it comes, down or up by its number and what it types, and at F12 which are down. At F11 it opens a menu.
fn window(keys: bool) {
    unsafe {
        let name = wide("Pad");
        RegisterClassW(&Class { style: 3, proc, extra: [0; 2], instance: 0, icon: 0, cursor: 0, brush: 6, menu: 0, name: name.0.as_ptr() });
        let h = CreateWindowExW(0, name.0.as_ptr(), wide("Pad (a Windows program)").0.as_ptr(), 0x10CF_0000, 260, 160, 420, 300, 0, 0, 0, 0);
        let edit = CreateWindowExW(0, wide("EDIT").0.as_ptr(), wide("some words here\r\nand a line").0.as_ptr(), 0x5000_0004, 10, 10, 380, 160, h, 7, 0, 0);
        CreateWindowExW(0, wide("EDIT").0.as_ptr(), wide("hidden").0.as_ptr(), 0x5000_0020, 10, 190, 200, 28, h, 8, 0, 0);
        EDIT.store(edit, SeqCst);
        SetFocus(edit);
        let short = LoadAcceleratorsW(0, 1);
        let mut m = Msg::default();
        while GetMessageW(&mut m, 0, 0, 0) > 0 {
            if keys && let Some(what) = match m.m { 0x100 => Some("down"), 0x101 => Some("up"), 0x102 => Some("types"), _ => None } {
                say!("{what} {:x}", m.w);
                if (m.m, m.w) == (0x100, 0x7B) { for k in (1..255).filter(|k| *k != 0x7B && GetAsyncKeyState(*k) < 0) { say!("held {k:x}"); } }
            }
            if keys && (m.m, m.w) == (0x100, 0x7A) {
                let menu = CreatePopupMenu();
                AppendMenuW(menu, 0, 20, wide("One").0.as_ptr());
                say!("chosen {}", TrackPopupMenu(menu, 0x100, 20, 20, 0, h, 0));
            }
            if TranslateAcceleratorW(h, short, &m) == 0 { TranslateMessage(&m); DispatchMessageW(&m); }
        }
    }
}
#[unsafe(no_mangle)]
extern "system" fn start() -> ! {
    unsafe {
        let (mut p, mut last) = (GetCommandLineA(), 0u8);
        while *p != 0 { last = *p; p = p.add(1); }
        match last { b'c' => clipboard(), b'e' => boxes(), b'w' => window(false), b'k' => window(true), b'o' => put(b"from another\0"), b'f' => chooses("nobody there", GetOpenFileNameW, false, "", 128), _ => { SetWindowTextW(0, wide("").0.as_ptr()); } }
        ExitProcess(0)
    }
}
/// The linker asks for this name as soon as `core` could print a number with a point in it.
#[unsafe(no_mangle)]
static _fltused: i32 = 0;
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { unsafe { ExitProcess(99) } }
