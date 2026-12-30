//! Asks for fonts the way Windows programs do, and says what it hears and what is drawn. For the tests: `sizes.exe WHAT`.
#![no_std]
#![no_main]
use core::{fmt::{self, Write}, sync::atomic::{AtomicI32, AtomicUsize, Ordering::SeqCst}};
type W = *const u16;
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetStdHandle(n: u32) -> usize;
    fn WriteFile(h: usize, p: *const u8, n: u32, done: *mut u32, o: usize) -> i32;
    fn ExitProcess(c: u32) -> !;
    fn Sleep(ms: u32);
    fn SetCurrentDirectoryW(p: W) -> i32;
    fn CreateFileW(p: W, a: u32, s: u32, x: usize, d: u32, f: u32, t: usize) -> usize;
    fn ReadFile(h: usize, p: *mut u8, n: u32, done: *mut u32, o: usize) -> i32;
    fn GetCommandLineA() -> *const u8;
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
    fn SendMessageW(h: usize, m: u32, w: usize, l: isize) -> isize;
    fn GetWindowTextW(h: usize, p: *mut u16, n: i32) -> i32;
    fn SetFocus(h: usize) -> usize;
    fn GetFocus() -> usize;
    fn GetParent(h: usize) -> usize;
    fn BeginPaint(h: usize, p: *mut Paint) -> usize;
    fn EndPaint(h: usize, p: *const Paint) -> i32;
    fn DialogBoxIndirectParamW(m: usize, d: *const u16, p: usize, f: extern "system" fn(usize, u32, usize, isize) -> isize, l: isize) -> isize;
    fn CreateDialogIndirectParamW(m: usize, d: *const u16, p: usize, f: extern "system" fn(usize, u32, usize, isize) -> isize, l: isize) -> usize;
    fn DestroyWindow(h: usize) -> i32;
    fn EndDialog(h: usize, r: isize) -> i32;
    fn DrawTextW(d: usize, t: W, n: i32, r: *mut [i32; 4], f: u32) -> i32;
}
#[link(name = "gdi32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CreateCompatibleDC(d: usize) -> usize;
    fn CreateCompatibleBitmap(d: usize, w: i32, h: i32) -> usize;
    fn PatBlt(d: usize, x: i32, y: i32, w: i32, h: i32, r: u32) -> i32;
    fn GetPixel(d: usize, x: i32, y: i32) -> u32;
    fn GetStockObject(i: i32) -> usize;
    fn SelectObject(d: usize, o: usize) -> usize;
    fn DeleteObject(o: usize) -> i32;
    fn SaveDC(d: usize) -> i32;
    fn RestoreDC(d: usize, n: i32) -> i32;
    fn SetBkMode(d: usize, m: i32) -> i32;
    fn SetTextAlign(d: usize, a: u32) -> u32;
    fn TextOutW(d: usize, x: i32, y: i32, t: W, n: i32) -> i32;
    fn CreateFontW(h: i32, w: i32, e: i32, o: i32, b: i32, i: u32, u: u32, s: u32, c: u32, p: u32, q: u32, r: u32, f: u32, n: W) -> usize;
    fn CreateFontA(h: i32, w: i32, e: i32, o: i32, b: i32, i: u32, u: u32, s: u32, c: u32, p: u32, q: u32, r: u32, f: u32, n: *const u8) -> usize;
    fn CreateFontIndirectW(p: *const Asked) -> usize;
    fn CreateFontIndirectA(p: *const [u8; 60]) -> usize;
    fn GetObjectW(o: usize, n: i32, p: *mut Asked) -> i32;
    fn GetObjectA(o: usize, n: i32, p: *mut [u8; 60]) -> i32;
    fn GetTextMetricsW(d: usize, p: *mut [u32; 15]) -> i32;
    fn GetTextMetricsA(d: usize, p: *mut [u8; 56]) -> i32;
    fn GetTextExtentPoint32W(d: usize, t: W, n: i32, o: *mut [i32; 2]) -> i32;
    fn GetTextExtentPoint32A(d: usize, t: *const u8, n: i32, o: *mut [i32; 2]) -> i32;
    fn GetTextExtentExPointW(d: usize, t: W, n: i32, most: i32, fit: *mut i32, places: *mut i32, o: *mut [i32; 2]) -> i32;
    fn GetCharWidth32W(d: usize, a: u32, b: u32, to: *mut i32) -> i32;
    fn GetTextFaceW(d: usize, n: i32, to: *mut u16) -> i32;
    fn EnumFontFamiliesExW(d: usize, p: *const Asked, f: usize, l: isize, z: u32) -> i32;
    fn GetOutlineTextMetricsW(d: usize, n: u32, p: usize) -> u32;
    fn GetOutlineTextMetricsA(d: usize, n: u32, p: usize) -> u32;
    fn AddFontResourceW(p: W) -> i32;
    fn AddFontResourceExW(p: W, f: u32, r: usize) -> i32;
    fn RemoveFontResourceExW(p: W, f: u32, r: usize) -> i32;
    fn AddFontMemResourceEx(p: *const u8, n: u32, r: usize, count: *mut u32) -> usize;
    fn RemoveFontMemResourceEx(h: usize) -> i32;
    fn GetGlyphIndicesW(d: usize, t: W, n: i32, to: *mut u16, f: u32) -> u32;
    fn GetGlyphOutlineW(d: usize, c: u32, how: u32, m: *mut [i32; 5], n: u32, to: *mut u8, turn: *const [i32; 4]) -> u32;
    fn GetCharABCWidthsW(d: usize, a: u32, z: u32, to: *mut [i32; 3]) -> i32;
    fn GetFontData(d: usize, tag: u32, from: u32, to: *mut u8, n: u32) -> u32;
    fn GetFontUnicodeRanges(d: usize, to: *mut u32) -> u32;
    fn GetTextCharset(d: usize) -> i32;
    fn ExtTextOutW(d: usize, x: i32, y: i32, f: u32, r: *const [i32; 4], t: W, n: u32, g: *const i32) -> i32;
}
#[link(name = "comdlg32", kind = "raw-dylib")]
unsafe extern "system" {
    fn ChooseFontW(p: *mut Choose) -> i32;
    fn CommDlgExtendedError() -> u32;
}
#[link(name = "advapi32", kind = "raw-dylib")]
unsafe extern "system" { fn IsTextUnicode(p: *const u8, n: i32, asked: *mut i32) -> i32; }
#[repr(C)] struct Class { style: u32, proc: extern "system" fn(usize, u32, usize, isize) -> isize, extra: [i32; 2], instance: usize, icon: usize, cursor: usize, brush: usize, menu: usize, name: W }
#[repr(C)] #[derive(Default)] struct Msg { h: usize, m: u32, w: usize, l: isize, t: u32, p: [i32; 2], x: u32 }
#[repr(C)] #[derive(Default)] struct Paint { dc: usize, erase: i32, r: [i32; 4], a: i32, b: i32, c: [u64; 4] }
#[repr(C)] #[derive(Clone, Copy)] struct Asked { n: [i32; 5], b: [u8; 8], name: [u16; 32] }
#[repr(C)] struct Choose { size: u32, owner: usize, dc: usize, font: *mut Asked, points: i32, flags: u32, colour: u32, data: usize, hook: usize, template: usize, instance: usize, style: usize, kind: u16, none: u16, small: i32, large: i32 }

/// The linker wants it where numbers with a point could occur.
#[unsafe(no_mangle)]
static _fltused: i32 = 0;
struct Out;
impl Write for Out { fn write_str(&mut self, s: &str) -> fmt::Result { unsafe { WriteFile(GetStdHandle(-11i32 as u32), s.as_ptr(), s.len() as u32, &mut 0, 0) }; Ok(()) } }
macro_rules! say { ($($t:tt)*) => { { let _ = writeln!(Out, $($t)*); } } }
struct Wide<'a>(&'a [u16]);
impl fmt::Display for Wide<'_> { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { for c in char::decode_utf16(self.0.iter().copied().take_while(|c| *c != 0)) { match c.unwrap_or('?') { '\r' => {} '\n' => f.write_str("<n>")?, c => f.write_char(c)? } } Ok(()) } }
/// A text as UTF-16 with a zero behind it, and its length without that.
fn wide(s: &str) -> ([u16; 128], i32) { let (mut t, mut n) = ([0; 128], 0); for (o, c) in t.iter_mut().zip(s.encode_utf16()) { *o = c; n += 1; } (t, n) }
unsafe fn out(d: usize, x: i32, y: i32, s: &str) { let (t, n) = wide(s); unsafe { TextOutW(d, x, y, t.as_ptr(), n) }; }
unsafe fn long(d: usize, s: &str) -> [i32; 2] { let (t, n) = wide(s); let mut o = [-1; 2]; unsafe { GetTextExtentPoint32W(d, t.as_ptr(), n, &mut o) }; o }
unsafe fn font(h: i32, w: i32, bold: i32, slanted: u32, pitch: u32, name: &str) -> usize { unsafe { CreateFontW(h, w, 0, 0, bold, slanted, 0, 0, 0, 0, 0, 0, pitch, wide(name).0.as_ptr()) } }

/// Somewhere to draw, all white, and what isn't white any more: left, top, right, bottom.
unsafe fn paper(w: i32, h: i32) -> usize { unsafe { let d = CreateCompatibleDC(0); SelectObject(d, CreateCompatibleBitmap(d, w, h)); PatBlt(d, 0, 0, w, h, 0xFF0062); d } }
unsafe fn ink(d: usize, w: i32, h: i32) -> [i32; 4] { let mut b = [w, h, -1, -1]; for y in 0..h { for x in 0..w { if unsafe { GetPixel(d, x, y) } != 0xFFFFFF { b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]; } } } b }

/// How many fonts there are for an alphabet, and whether each says that it is for it and has the bit for western Europe.
extern "system" fn letters_for(a: *const Asked, m: *const [u32; 25], _: u32, l: isize) -> i32 { unsafe { if (*a).b[3] as isize == l && (*m)[23] & 1 == 1 { SEEN.fetch_add(1, SeqCst); } else { SEEN.fetch_add(100, SeqCst); } } 1 }
static SEEN: AtomicI32 = AtomicI32::new(0);
/// Told about each font there is. Makes one of them and measures with it, as programs do.
extern "system" fn told(a: *const Asked, m: *const [u32; 15], kind: u32, l: isize) -> i32 {
    unsafe {
        let (a, m) = (*a, *m);
        let d = CreateCompatibleDC(0);
        SelectObject(d, CreateFontIndirectW(&a));
        say!("there is {} kind {kind} high {} and {} wide {}", Wide(&a.name), a.n[0], m[0], long(d, "ii")[0]);
        SEEN.fetch_add(1, SeqCst);
        l as i32
    }
}
fn hears() {
    unsafe {
        let d = CreateCompatibleDC(0);
        let first = SelectObject(d, GetStockObject(17));
        say!("at first {}", first == GetStockObject(17));
        for (what, f) in [("default", GetStockObject(17)), ("stock fixed", GetStockObject(16)), ("-11", font(-11, 0, 400, 0, 0, "Tahoma")), ("32", font(32, 0, 400, 0, 0, "")), ("-48 bold", font(-48, 0, 700, 0, 0, "Arial")), ("slanted", font(-16, 0, 400, 1, 0, "Arial")),
            ("fixed", font(-16, 0, 400, 0, 1, "")), ("by name", font(20, 0, 400, 0, 0, "COURIER new")), ("wide", font(20, 16, 400, 0, 0, "")), ("nothing asked", font(0, 0, 0, 0, 0, "")), ("least", font(i32::MIN, i32::MIN, i32::MIN, 0, 0, "")), ("most", font(i32::MAX, 0, i32::MAX, 0, 0, "")), ("tiny", font(1, 1, 0, 0, 0, ""))] {
            SelectObject(d, f);
            let (mut m, mut face, mut one) = ([0u32; 15], [0u16; 32], [-1i32; 3]);
            GetTextMetricsW(d, &mut m);
            GetTextFaceW(d, 32, face.as_mut_ptr());
            GetCharWidth32W(d, 'A' as u32, 'C' as u32, one.as_mut_ptr());
            say!("{what}: {} {:?} pitch {:x} text {:?} letters {one:?}", Wide(&face), &m[..8], m[13] >> 24, long(d, "Größe Ж世 W"));
        }
        // What was asked for comes back, also in single bytes, and a name without an end does no harm.
        let mut a = Asked { n: [-13, 0, 450, 0, 700], b: [1, 1, 0, 1, 2, 3, 4, 0x22], name: [b'x' as u16; 32] };
        let f = CreateFontIndirectW(&a);
        let mut b = Asked { n: [0; 5], b: [0; 8], name: [9; 32] };
        say!("again {} {} {:?} {:?} {}", GetObjectW(f, 0, core::ptr::null_mut()), GetObjectW(f, 92, &mut b), b.n, b.b, b.name[..31] == [b'x' as u16; 31] && b.name[31] == 0);
        a.name = wide("Größe").0[..32].try_into().unwrap();
        let mut c = [7u8; 60];
        let n = GetObjectA(CreateFontIndirectW(&a), 60, &mut c);
        GetObjectW(CreateFontIndirectA(&c), 92, &mut b);
        say!("in bytes {n} {:?} {}", &c[..4], Wide(&b.name));
        let mut few = [7u8; 60];
        say!("a part {} {}", GetObjectA(f, 4, &mut few), few[4]);
        GetObjectW(CreateFontA(-20, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, c"Consolas".as_ptr() as _), 92, &mut b);
        say!("made in bytes {} {}", b.n[0], Wide(&b.name));
        say!("no name {}", CreateFontW(-20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, core::ptr::null()) != 0);
        // It stays when it is deleted, and nothing is no font.
        let big = font(100, 0, 400, 0, 0, "");
        SelectObject(d, big);
        say!("nothing {} and {}", SelectObject(d, 0), SelectObject(d, 0x7777_7777));
        DeleteObject(big);
        say!("deleted {} {}", long(d, "x")[1], SelectObject(d, big));
        let (one, two) = (SaveDC(d), { SelectObject(d, font(50, 0, 400, 0, 0, "")); SaveDC(d) });
        SelectObject(d, font(60, 0, 400, 0, 0, ""));
        let now = long(d, "x")[1];
        let back = [RestoreDC(d, -1), long(d, "x")[1], RestoreDC(d, 1), long(d, "x")[1], RestoreDC(d, -1), RestoreDC(d, 5), RestoreDC(d, i32::MIN)];
        say!("saved {one} {two}: {now} {back:?}");
        say!("deep {}", (0..100).filter(|_| SaveDC(d) > 0).count());
        // How much of a text has room. The third letter takes two units.
        SelectObject(d, GetStockObject(17));
        let (t, n) = wide("ab\u{1F600}cd");
        let (mut fit, mut at, mut size) = (-1, [-1i32; 6], [0; 2]);
        let all = { GetTextExtentExPointW(d, t.as_ptr(), n, 0, core::ptr::null_mut(), at.as_mut_ptr(), &mut size); at };
        at = [-1; 6];
        let r = GetTextExtentExPointW(d, t.as_ptr(), n, all[3], &mut fit, at.as_mut_ptr(), &mut size);
        say!("places {all:?}, {fit} fit {at:?} {size:?} {r}");
        say!("one dot less {} {fit}", GetTextExtentExPointW(d, t.as_ptr(), n, all[3] - 1, &mut fit, core::ptr::null_mut(), &mut size));
        let mut o = [5; 2];
        let mut single = [0u8; 56];
        say!("absurd {} {} {} {} {} {o:?}", GetTextExtentPoint32W(d, t.as_ptr(), -1, &mut o), GetTextExtentPoint32A(d, core::ptr::null(), 5, &mut o), GetCharWidth32W(d, 9, 8, at.as_mut_ptr()), GetCharWidth32W(d, 0, u32::MAX, at.as_mut_ptr()), GetOutlineTextMetricsW(d, 0, 0));
        say!("empty {} {o:?}, in bytes {} {o:?}", GetTextExtentPoint32W(d, t.as_ptr(), 0, &mut o), GetTextMetricsA(d, &mut single));
        say!("single {:?} {:?}", &single[44..48], &single[48..53]);
        let mut none = Asked { n: [0; 5], b: [0; 8], name: [0; 32] };
        say!("listed {} {}", EnumFontFamiliesExW(d, &none, told as *const () as usize, 7, 0), SEEN.swap(0, SeqCst));
        say!("until told to stop {} {}", EnumFontFamiliesExW(d, core::ptr::null(), told as *const () as usize, 0, 0), SEEN.swap(0, SeqCst));
        none.name[..5].copy_from_slice(&wide("Arial").0[..5]);
        say!("not there {} {}", EnumFontFamiliesExW(d, &none, told as *const () as usize, 7, 0), SEEN.load(SeqCst));
    }
}
/// What is drawn, told by where the ink is.
fn draws() {
    unsafe {
        for (what, f, align, x, y) in [("plain", font(-32, 0, 400, 0, 0, ""), 0, 20, 10), ("bold", font(-32, 0, 700, 0, 0, ""), 0, 20, 10), ("slanted", font(-32, 0, 400, 1, 0, ""), 0, 20, 10), ("fixed", font(40, 0, 400, 0, 1, ""), 0, 20, 10), ("narrow", font(40, 8, 400, 0, 0, ""), 0, 20, 10),
            ("baseline", font(-32, 0, 400, 0, 0, ""), 24, 20, 40), ("bottom", font(-32, 0, 400, 0, 0, ""), 8, 20, 50), ("right", font(-32, 0, 400, 0, 0, ""), 2, 150, 10), ("half outside", font(-32, 0, 400, 0, 0, ""), 0, -10, -10), ("far away", font(-32, 0, 400, 0, 0, ""), 0, i32::MAX, i32::MIN)] {
            let d = paper(200, 60);
            SelectObject(d, f);
            SetBkMode(d, 1);
            SetTextAlign(d, align);
            out(d, x, y, "Hgj");
            say!("{what}: {:?}", ink(d, 200, 60));
        }
        // Lines under a text and through it, seen beside a blank.
        for (what, u, s) in [("under", 1, 0), ("through", 0, 1)] {
            let d = paper(200, 60);
            SelectObject(d, CreateFontW(48, 0, 0, 0, 400, 0, u, s, 0, 0, 0, 0, 0, core::ptr::null()));
            SetBkMode(d, 1);
            out(d, 10, 5, "   ");
            say!("{what}: {:?} of {}", ink(d, 200, 60), long(d, "   ")[0]);
        }
        let d = paper(200, 60);
        SelectObject(d, font(-32, 0, 400, 0, 0, ""));
        let mut r = [0, 0, 100, 500];
        let (t, n) = wide("one two three");
        say!("in lines {} {r:?}", DrawTextW(d, t.as_ptr(), n, &mut r, 0x410));
    }
}
/// Many sizes and widths, each with many letters. Kept all, they would take 600 MB.
fn many() {
    unsafe {
        let d = paper(300, 200);
        for i in 0..2000 {
            let f = font(6 + i % 195, 1 + i / 195 * 30, 400 + i % 2 * 300, 0, 0, "");
            SelectObject(d, f);
            out(d, 0, 0, "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz");
            SelectObject(d, GetStockObject(17));
            DeleteObject(f);
        }
        say!("many: done");
    }
}

static EDIT: AtomicUsize = AtomicUsize::new(0);
extern "system" fn proc(h: usize, m: u32, w: usize, l: isize) -> isize {
    unsafe {
        match m {
            0xF => {
                let mut p = Paint::default();
                let d = BeginPaint(h, &mut p);
                SetBkMode(d, 1);
                for (f, y, t) in [(font(-11, 0, 400, 0, 0, ""), 6, "Kleine Größe 8"), (font(-24, 0, 700, 0, 0, ""), 26, "Bold Жук"), (font(-24, 0, 400, 1, 0, ""), 60, "Slanted Ñandú"), (font(-20, 0, 400, 0, 1, ""), 96, "Equal ┌─┐ il"), (font(-48, 0, 400, 0, 0, ""), 124, "Large äß")] {
                    let old = SelectObject(d, f);
                    out(d, 10, y, t);
                    // Goes on where the measured width says that the text ends.
                    out(d, 10 + long(d, t)[0], y, "é!");
                    SelectObject(d, old);
                    DeleteObject(f);
                }
                EndPaint(h, &p);
                0
            }
            2 => {
                let e = EDIT.load(SeqCst);
                let (mut t, mut a, mut b) = ([0u16; 128], 0u32, 0u32);
                GetWindowTextW(e, t.as_mut_ptr(), 128);
                SendMessageW(e, 0xB0, &raw mut a as usize, &raw mut b as isize);
                say!("the box: {} [{a} {b}]", Wide(&t));
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}
/// A window with a text box that has the focus.
unsafe fn typing() -> usize {
    unsafe {
        let name = wide("plain").0;
        RegisterClassW(&Class { style: 0, proc: quiet, extra: [0; 2], instance: 0, icon: 0, cursor: 0, brush: 6, menu: 0, name: name.as_ptr() });
        let h = CreateWindowExW(0, name.as_ptr(), wide("Behind").0.as_ptr(), 0x10CF0000, 0, 0, 200, 100, 0, 0, 0, 0);
        let e = CreateWindowExW(0, wide("EDIT").0.as_ptr(), wide("").0.as_ptr(), 0x50800000, 0, 0, 100, 30, h, 2, 0, 0);
        SetFocus(e);
        e
    }
}
extern "system" fn quiet(h: usize, m: u32, w: usize, l: isize) -> isize { unsafe { DefWindowProcW(h, m, w, l) } }
fn window() {
    unsafe {
        let name = wide("sizes").0;
        RegisterClassW(&Class { style: 0, proc, extra: [0; 2], instance: 0, icon: 0, cursor: 0, brush: 6, menu: 0, name: name.as_ptr() });
        let h = CreateWindowExW(0, name.as_ptr(), wide("Sizes").0.as_ptr(), 0x10CF0000, 100, 100, 500, 440, 0, 0, 0, 0);
        let e = CreateWindowExW(0, wide("EDIT").0.as_ptr(), wide("Ägypt 1\r\nfjord\r\nMilli\r\nvier\r\nfive").0.as_ptr(), 0x50800004, 10, 200, 460, 190, h, 2, 0, 0);
        EDIT.store(e, SeqCst);
        let f = font(-48, 0, 400, 0, 0, "");
        SendMessageW(e, 0x30, f, 1);
        say!("kept {}", SendMessageW(e, 0x31, 0, 0) == f as isize);
        DeleteObject(f);
        SetFocus(e);
        let mut m = Msg::default();
        while GetMessageW(&mut m, 0, 0, 0) > 0 { TranslateMessage(&m); DispatchMessageW(&m); }
    }
}
/// The box to choose a font, as Notepad opens it, and with every wish.
fn asks() {
    unsafe {
        let edit = typing();
        let mut a = Asked { n: [-14, 0, 0, 0, 700], b: [0; 8], name: wide("Tahoma").0[..32].try_into().unwrap() };
        for (what, flags, small, large) in [("first", 0x41, 0, 0), ("second", 0x2141, 10, 20), ("third", 0x4041, 0, 0), ("fourth", 0x41, 0, 0), ("fifth", 0x141, 0, 0), ("sixth", 0x2041, 130, 150)] {
            let mut c = Choose { size: 104, owner: 0, dc: 0, font: &mut a, points: -1, flags, colour: 0, data: 0, hook: 0, template: 0, instance: 0, style: 0, kind: 0, none: 0, small, large };
            // A line of 32 is no whole number of points.
            if what == "fifth" { a = Asked { n: [32, 0, 0, 0, 400], b: [0; 8], name: [0; 32] }; }
            let r = ChooseFontW(&mut c);
            say!("{what}: {r} error {:x} points {} kind {:x} {:?} {:?} {}", CommDlgExtendedError(), c.points, c.kind, a.n, a.b, Wide(&a.name));
        }
        let mut c = Choose { size: 100, owner: 0, dc: 0, font: &mut a, points: -1, flags: 0x2000, colour: 0, data: 0, hook: 0, template: 0, instance: 0, style: 0, kind: 0, none: 0, small: 20, large: 10 };
        let r = ChooseFontW(&mut c);
        let e = CommDlgExtendedError();
        c.size = 104;
        say!("wrong: {r} {e:x} {} {:x}", ChooseFontW(&mut c), CommDlgExtendedError());
        say!("back {}", GetFocus() == edit);
    }
}
/// A dialog that a program ends itself: at once, or when Enter is pressed.
extern "system" fn ends(h: usize, m: u32, w: usize, l: isize) -> isize { unsafe { if m == 0x110 && l != 0 { EndDialog(h, l); } if m == 0x111 { EndDialog(h, 40 + w as isize); } } (m == 0x111) as isize }
fn dialogs() {
    // Style, size and place, then no menu and no class, and the title.
    #[repr(align(4))] struct Plan([u16; 16]);
    let p = Plan([0, 0x90C0, 0, 0, 0, 0, 0, 100, 50, 0, 0, b'W' as u16, b'a' as u16, b'i' as u16, b't' as u16, 0]);
    let e = unsafe { typing() };
    unsafe { say!("dialogs: {} {} and back {}", DialogBoxIndirectParamW(0, p.0.as_ptr(), 0, ends, 7), DialogBoxIndirectParamW(0, p.0.as_ptr(), 0, ends, 0), GetFocus() == e); }
    // One that doesn't hold the program up leaves the keys where they are, also when it goes.
    unsafe { let h = CreateDialogIndirectParamW(0, p.0.as_ptr(), 0, ends, 0); let there = GetFocus() == e; DestroyWindow(h); say!("beside: {} {there} {}", h != 0, GetFocus() == e); }
    // Two groups of choices side by side: the first of each says that it begins one.
    unsafe {
        let c = [0x2_0000, 0, 0x2_0000, 0].map(|g| CreateWindowExW(0, wide("BUTTON").0.as_ptr(), wide("").0.as_ptr(), 0x5000_0009 | g, 0, 0, 9, 9, GetParent(e), 9, 0, 0));
        for i in [0, 1, 3, 2] { SendMessageW(c[i], 0xF5, 0, 0); }
        say!("choices: {:?}", c.map(|c| SendMessageW(c, 0xF0, 0, 0)));
    }
    // The font of a control: none is the default one.
    unsafe { let f = font(40, 0, 400, 0, 0, ""); SendMessageW(e, 0x30, f, 0); let one = SendMessageW(e, 0x31, 0, 0) as usize == f; SendMessageW(e, 0x30, 0, 0); say!("fonts: {one} {}", SendMessageW(e, 0x31, 0, 0)); }
}
/// Two text boxes, and a program that is busy after the first key: what comes meanwhile waits, a Tab that goes to the other box and a letter for it.
fn slow() {
    unsafe {
        let one = typing();
        let two = CreateWindowExW(0, wide("EDIT").0.as_ptr(), wide("").0.as_ptr(), 0x50800000, 0, 40, 100, 30, GetParent(one), 3, 0, 0);
        let mut m = Msg::default();
        while GetMessageW(&mut m, 0, 0, 0) > 0 && (m.m, m.w) != (0x100, 27) {
            if (m.m, m.w) == (0x100, 0x51) { Sleep(2000); }
            if (m.m, m.w) == (0x100, 9) { SetFocus(two); }
            TranslateMessage(&m);
            // A box takes no Tab.
            if (m.m, m.w) != (0x102, 9) { DispatchMessageW(&m); }
        }
        for e in [one, two] { let mut t = [0u16; 32]; GetWindowTextW(e, t.as_mut_ptr(), 32); say!("typed [{}]", Wide(&t)); }
    }
}
/// What a program is told about bytes that may be UTF-16. Notepad asks for 0x288: a mark, a mark the wrong way round, an odd length.
fn guesses() {
    let two: [u8; 12] = *b"h\0i\0 \0y\0o\0u\0";
    for (what, b, asked) in [("plain", &b"some text\r\n!"[..], 0x288), ("mark", b"\xFF\xFEh\0i\0", 0x288), ("turned", b"\xFE\xFF\0h\0i", 0x288), ("odd", b"hello", 0x288), ("utf-8", "Größe 世界".as_bytes(), 0x288), ("two bytes", &two, 2), ("nothing", b"", 0x288)] {
        let mut a = asked;
        let r = unsafe { IsTextUnicode(b.as_ptr(), b.len() as i32, &mut a) };
        say!("{what}: {r} {a:x} and {}", unsafe { IsTextUnicode(b.as_ptr(), b.len() as i32, core::ptr::null_mut()) });
    }
    let mut a = 0x288;
    say!("absurd: {} {a:x} {}", unsafe { IsTextUnicode(core::ptr::null(), 9, &mut a) }, unsafe { IsTextUnicode(two.as_ptr(), -1, core::ptr::null_mut()) });
}
const MADE: &str = "\\t\\made.ttf";
static mut FILE: [u8; 65536] = [0; 65536];
/// Not on the stack: more than 4 KB there would need Microsoft's C library.
static mut ANSWER: [u8; 4000] = [0; 4000];
/// What a program hears and sees of a font that it adds itself: 1,000 units high, asked for 100 dots high.
fn adds() {
    unsafe {
        let p = wide(MADE).0;
        let face = |d| { let mut t = [0u16; 32]; let n = GetTextFaceW(d, 32, t.as_mut_ptr()); (n, t) };
        say!("added {} {}", AddFontResourceExW(p.as_ptr(), 0x10, 0), AddFontResourceExW(p.as_ptr(), 0x10, 0));
        let d = paper(300, 140);
        SetBkMode(d, 1);
        let clean = || { PatBlt(d, 0, 0, 300, 140, 0xFF0062); };
        SelectObject(d, font(-100, 0, 400, 0, 0, "made UP"));
        let mut m = [0u32; 15];
        GetTextMetricsW(d, &mut m);
        say!("face {} {} metrics {:?} {:x?} long {:?}", face(d).0, Wide(&face(d).1), &m[..11], &m[11..], long(d, "ABC"));
        let mut abc = [[0; 3]; 5];
        say!("abc {} {abc:?}", { GetCharABCWidthsW(d, 'A' as u32, 'E' as u32, abc.as_mut_ptr()) });
        let (t, n) = wide("A?B\u{1F600}");
        let mut g = [7u16; 6];
        let mut q = [[0; 3]; 1];
        GetCharABCWidthsW(d, 'Q' as u32, 'Q' as u32, q.as_mut_ptr());
        let mut o = [0i32; 5];
        GetGlyphOutlineW(d, 'Q' as u32, 0, &mut o, 0, core::ptr::null_mut(), &[65536, 0, 0, 65536]);
        clean();
        out(d, 20, 10, "Q");
        let i = ink(d, 300, 140);
        say!("lent {} {} {}", q[0].iter().sum::<i32>() == long(d, "Q")[0], q[0][..2] == [i[0] - 20, i[2] + 1 - i[0]], o == [i[2] + 1 - i[0], i[3] + 1 - i[1], i[0] - 20, 90 - i[1], long(d, "Q")[0]]);
        say!("numbers {} {g:?}", GetGlyphIndicesW(d, t.as_ptr(), n, g.as_mut_ptr(), 0));
        say!("marked {} {g:x?}", { GetGlyphIndicesW(d, t.as_ptr(), n, g.as_mut_ptr(), 1) });
        for (what, s) in [("A", "A"), ("face", "\u{1F600}"), ("missing", "Q")] { clean(); out(d, 20, 10, s); say!("drawn {what} {:?} hole {}", ink(d, 300, 140), GetPixel(d, 50, 55) == 0xFFFFFF); }
        clean();
        say!("by number {} {:?}", ExtTextOutW(d, 20, 10, 0x10, core::ptr::null(), [1u16].as_ptr(), 1, core::ptr::null()), ink(d, 300, 140));
        clean();
        say!("apart {} {:?}", ExtTextOutW(d, 20, 10, 0, core::ptr::null(), wide("AA").0.as_ptr(), 2, [100, 100].as_ptr()), ink(d, 300, 140));
        clean();
        SetTextAlign(d, 2);
        say!("to the right {} {:?}", ExtTextOutW(d, 250, 10, 0, core::ptr::null(), wide("AA").0.as_ptr(), 2, [100, 100].as_ptr()), ink(d, 300, 140));
        SetTextAlign(d, 0);
        clean();
        ExtTextOutW(d, 20, 10, 4, &[30, 25, 60, 70], wide("AA").0.as_ptr(), 2, core::ptr::null());
        say!("cut off {:?}", ink(d, 300, 140));
        for (what, f) in [("bold", font(-100, 0, 700, 0, 0, "Made Up")), ("slanted", font(-100, 0, 400, 1, 0, "Made Up")), ("wide", font(-100, 100, 400, 0, 0, "Made Up")), ("line", font(50, 0, 400, 0, 0, "Made Up"))] {
            clean();
            SelectObject(d, f);
            GetTextMetricsW(d, &mut m);
            out(d, 20, 10, "A");
            say!("{what} {:?} weight {} slant {} high {} long {}", ink(d, 300, 140), m[7], m[13] & 0xFF, m[0], long(d, "A")[0]);
            say!("{what} lent {}", long(d, "Q")[0]);
        }
        SelectObject(d, font(-100, 0, 400, 0, 0, "Made Up"));
        let b = &mut *(&raw mut ANSWER);
        say!("measures {} {o:?}", { GetGlyphOutlineW(d, 'A' as u32, 0, &mut o, 0, core::ptr::null_mut(), &[65536, 0, 0, 65536]) });
        for (what, how) in [("bits", 1), ("greys", 6), ("outline", 2)] {
            b.fill(0);
            let n = GetGlyphOutlineW(d, 1, how | 0x80, &mut o, 0, core::ptr::null_mut(), &[65536, 0, 0, 65536]);
            let k = GetGlyphOutlineW(d, 1, how | 0x80, &mut o, 4000, b.as_mut_ptr(), &[65536, 0, 0, 65536]);
            say!("{what} {} {} {}", n as i32, k as i32, if how == 1 { b.iter().map(|b| b.count_ones()).sum::<u32>() } else { b.iter().map(|b| *b as u32).sum() });
        }
        b.fill(0);
        GetGlyphOutlineW(d, 1, 0x81, &mut o, 4000, b.as_mut_ptr(), &[65536, 0, 0, 65536]);
        say!("first row {:x?}, turned {}, a blank {} {o:?}", &b[..8], GetGlyphOutlineW(d, 1, 0x80, &mut o, 0, core::ptr::null_mut(), &[0, 65536, -65536, 0]) as i32, { GetGlyphOutlineW(d, ' ' as u32, 0, &mut o, 0, core::ptr::null_mut(), &[65536, 0, 0, 65536]) });
        say!("no matrix {}", GetGlyphOutlineW(d, 65, 0, &mut o, 0, core::ptr::null_mut(), core::ptr::null()) as i32);
        for (what, all) in [("wide", true), ("single", false)] {
            b.fill(0);
            let ask = |n, p| if all { GetOutlineTextMetricsW(d, n, p) } else { GetOutlineTextMetricsA(d, n, p) };
            let (n, few) = (ask(0, 0), ask(100, b.as_mut_ptr() as usize));
            b.fill(0xAA);
            let plain = ask(232, b.as_mut_ptr() as usize);
            say!("only the numbers {plain} {} {:?} {}", b[0], &b[200..232] == &[0; 32], b[232]);
            let k = ask(4000, b.as_mut_ptr() as usize);
            let at = if all { 0 } else { 4 };
            let number = |o: usize| (b.as_ptr().add(o) as *const i32).read_unaligned();
            say!("outline {what} {n} {few} {k} unit {} up {} down {} box {:?}", number(96 - at), number(100 - at), number(104 - at), [120, 124, 128, 132].map(|o| number(o - at)));
            for i in 0..4 { let p = b.as_ptr().add(number(200 + i * 8) as usize); let mut t = [0u16; 32]; for (k, t) in t.iter_mut().enumerate() { *t = if all { (p as W).add(k).read_unaligned() } else { *p.add(k) as u16 }; if *t == 0 { break; } } say!(" name {}", Wide(&t)); }
        }
        let head = u32::from_le_bytes(*b"head");
        let mut r = [0u32; 32];
        say!("data {} {} {} {}", GetFontData(d, 0, 0, core::ptr::null_mut(), 0), GetFontData(d, head, 50, b.as_mut_ptr(), 100), GetFontData(d, head, 55, b.as_mut_ptr(), 100) as i32, GetFontData(d, u32::from_le_bytes(*b"nope"), 0, b.as_mut_ptr(), 100) as i32);
        say!("ends {} {}", GetFontData(d, head, 0, b.as_mut_ptr(), 0), GetFontData(d, head, 54, b.as_mut_ptr(), 100) as i32);
        say!("ranges {} {} {:x?}", GetFontUnicodeRanges(d, core::ptr::null_mut()), GetFontUnicodeRanges(d, r.as_mut_ptr()), &r[..8]);
        // It goes with the second removal, and whoever uses it goes on.
        let found = || { let d = CreateCompatibleDC(0); SelectObject(d, font(-100, 0, 400, 0, 0, "Made Up")); face(d).1[0] == 'M' as u16 };
        say!("other flags {} removed {} {} {} {} {} {}", RemoveFontResourceExW(p.as_ptr(), 0, 0), RemoveFontResourceExW(p.as_ptr(), 0x10, 0), found(), RemoveFontResourceExW(p.as_ptr(), 0x10, 0), found(), RemoveFontResourceExW(p.as_ptr(), 0x10, 0), Wide(&face(d).1));
        clean();
        out(d, 20, 10, "A");
        say!("still {:?}", ink(d, 300, 140));
        // With 0x20 a program wants it for itself alone: it is found, but not listed.
        for f in [0x10, 0x30] {
            AddFontResourceExW(p.as_ptr(), f, 0);
            SEEN.store(0, SeqCst);
            EnumFontFamiliesExW(d, &Asked { n: [0; 5], b: [0; 8], name: wide("Made Up").0[..32].try_into().unwrap() }, told as *const () as usize, 1, 0);
            say!("with {f:x} found {} listed {} removed {}", found(), SEEN.load(SeqCst), RemoveFontResourceExW(p.as_ptr(), f, 0));
        }
        // The same name in another folder is another file, and one file is the same by any of its names.
        SetCurrentDirectoryW(wide("\\t").0.as_ptr());
        let one = AddFontResourceW(wide("made.ttf").0.as_ptr());
        SetCurrentDirectoryW(wide("\\").0.as_ptr());
        say!("folders {one} {} {} {}", AddFontResourceW(wide("made.ttf").0.as_ptr()), RemoveFontResourceExW(p.as_ptr(), 0, 0), found());
        // From memory, which the program may use for something else afterwards.
        let mut n = 0;
        let f = &mut *(&raw mut FILE);
        ReadFile(CreateFileW(p.as_ptr(), 0x80000000, 1, 0, 3, 0, 0), f.as_mut_ptr(), 65536, &mut n, 0);
        let mut k = 9;
        let h = AddFontMemResourceEx(f.as_ptr(), n, 0, &mut k);
        f.fill(0);
        SelectObject(d, font(-100, 0, 400, 0, 0, "Made Up"));
        clean();
        out(d, 20, 10, "A");
        DeleteObject(h);
        say!("memory {} {k} {:?} {}", h != 0, ink(d, 300, 140), found());
        SEEN.store(0, SeqCst);
        EnumFontFamiliesExW(d, &Asked { n: [0; 5], b: [0; 8], name: [0; 32] }, told as *const () as usize, 1, 0);
        say!("listed {} removed {} {} {}", SEEN.load(SeqCst), RemoveFontMemResourceEx(h), found(), RemoveFontMemResourceEx(h));
        say!("nonsense {} {k}", AddFontMemResourceEx(f.as_ptr(), 5000, 0, &mut k));
        // AXIOM's own letters are no file.
        SelectObject(d, GetStockObject(17));
        say!("own {} {} {} {} {} {}", GetCharABCWidthsW(d, 65, 65, abc.as_mut_ptr()), GetOutlineTextMetricsW(d, 0, 0), GetGlyphOutlineW(d, 65, 0, &mut o, 0, core::ptr::null_mut(), core::ptr::null()) as i32, GetFontData(d, 0, 0, core::ptr::null_mut(), 0) as i32, GetGlyphIndicesW(d, wide("A\u{E000}").0.as_ptr(), 2, g.as_mut_ptr(), 1), g[0]);
        say!("own numbers {:x?}", &g[..2]);
        clean();
        ExtTextOutW(d, 20, 10, 0x10, core::ptr::null(), g.as_ptr(), 1, core::ptr::null());
        let a = ink(d, 300, 140);
        clean();
        out(d, 20, 10, "A");
        say!("own by number {}", a == ink(d, 300, 140) && a[2] > 0);
    }
}
/// The box when there are fonts in files.
fn picks() {
    unsafe {
        typing();
        let mut a = Asked { n: [-100, 0, 0, 0, 400], b: [0; 8], name: wide("made up").0[..32].try_into().unwrap() };
        for (what, flags) in [("first", 0x41), ("second", 0x41), ("third", 0x4041), ("fourth", 0x41), ("fifth", 0x41)] {
            let mut c = Choose { size: 104, owner: 0, dc: 0, font: &mut a, points: -1, flags, colour: 0, data: 0, hook: 0, template: 0, instance: 0, style: 0, kind: 0, none: 0, small: 0, large: 0 };
            let r = ChooseFontW(&mut c);
            say!("{what}: {r} points {} kind {:x} {:?} {:?} {}", c.points, c.kind, a.n, a.b, Wide(&a.name));
        }
    }
}
/// Things that aren't fonts, and then the ones in the folders.
fn odd() {
    unsafe {
        for p in ["\\dev\\zero", "\\t\\pipe", "\\t", "\\t\\bad.ttf", "\\t\\sizes.exe", "\\t\\none.ttf", "", "\\t\\made.ttf|\\t\\made.ttf"] { say!("odd {p}: {}", AddFontResourceW(wide(p).0.as_ptr())); }
        say!("odd null: {}", AddFontResourceW(core::ptr::null()));
        let d = paper(200, 140);
        for name in ["", "Made Up", "Other Größe"] { say!("list {name}"); SEEN.store(0, SeqCst); EnumFontFamiliesExW(d, &Asked { n: [0; 5], b: [0; 8], name: wide(name).0[..32].try_into().unwrap() }, told as *const () as usize, 1, 0); say!("so many {}", SEEN.load(SeqCst)); }
        for set in [0, 204, 161, 2, 128] {
            SEEN.store(0, SeqCst);
            EnumFontFamiliesExW(d, &Asked { n: [0; 5], b: [0, 0, 0, set, 0, 0, 0, 0], name: [0; 32] }, letters_for as *const () as usize, set as isize, 0);
            say!("letters {set}: {}", SEEN.load(SeqCst));
        }
        // Its lines are 1,117 units high. The letters are the largest that fit.
        for h in [20, 10, 16] { SelectObject(d, font(h, 0, 400, 1, 0, "Other Größe")); let mut m = [0u32; 15]; GetTextMetricsW(d, &mut m); say!("fits {h}: {} letters {} charset {}", m[0], m[0] - m[3], GetTextCharset(d)); }
        // Two fonts in one file.
        let (all, mut k) = (AddFontResourceW(wide("\\t\\two.ttc").0.as_ptr()), 0);
        for name in ["Erste", "Zweite"] { SelectObject(d, font(20, 0, 400, 0, 0, name)); k += (GetFontData(d, 0, 0, core::ptr::null_mut(), 0) < GetFontData(d, u32::from_le_bytes(*b"ttcf"), 0, core::ptr::null_mut(), 0)) as i32; }
        say!("two in one {all} {k}");
        for (what, w, i, name) in [("regular", 400, 0, "Made Up"), ("bold", 700, 0, "MADE UP"), ("nearly", 500, 0, "@Made Up"), ("full", 400, 0, "Made Up Bold"), ("slanted", 400, 1, "Other Größe"), ("none", 400, 0, "Nobody"), ("mono", 400, 0, "AXIOM Mono")] {
            SelectObject(d, font(-100, 0, w, i, 0, name));
            let (mut m, mut t) = ([0u32; 15], [0u16; 32]);
            GetTextMetricsW(d, &mut m);
            GetTextFaceW(d, 32, t.as_mut_ptr());
            say!("which {what}: {} weight {} slant {} A {}", Wide(&t), m[7], m[13] & 0xFF, long(d, "A")[0]);
            PatBlt(d, 0, 0, 200, 140, 0xFF0062);
            SetBkMode(d, 1);
            out(d, 20, 10, "A");
            say!("drawn {what} {:?}", ink(d, 200, 140));
        }
    }
}
/// Adds, uses and removes one 2,000 times. Kept all, that would be too much. Then more than a program may have.
fn often() {
    unsafe {
        let p = wide(MADE).0;
        let d = paper(300, 140);
        let first = GetStockObject(17);
        let mut good = 0;
        for i in 0..2000 {
            let n = AddFontResourceW(p.as_ptr());
            let f = font(-20 - i % 80, 0, 400, 0, 0, "Made Up");
            SelectObject(d, f);
            out(d, 0, 0, "ABCDE");
            good += (n == 1 && long(d, "A")[0] < 80 && RemoveFontResourceExW(p.as_ptr(), 0, 0) == 1) as i32;
            SelectObject(d, first);
            DeleteObject(f);
        }
        let mut n = 0;
        let f = &mut *(&raw mut FILE);
        ReadFile(CreateFileW(p.as_ptr(), 0x80000000, 1, 0, 3, 0, 0), f.as_mut_ptr(), 65536, &mut n, 0);
        let mut k = 0;
        while k < 1000 && AddFontMemResourceEx(f.as_ptr(), n, 0, &mut 0) != 0 { k += 1; }
        say!("often {good}, at most {k}, then {}", AddFontResourceW(p.as_ptr()));
    }
}
#[unsafe(no_mangle)]
extern "system" fn start() -> ! {
    unsafe {
        let mut p = GetCommandLineA();
        while *p != 0 { p = p.add(1); }
        match *p.sub(1) { b'h' => hears(), b'd' => draws(), b'm' => many(), b'w' => window(), b'c' => asks(), b'e' => dialogs(), b'k' => slow(), b'g' => guesses(), b'a' => adds(), b'o' => odd(), b't' => often(), b'p' => picks(), _ => say!("sizes.exe h|d|m|w|c|e|k|g|a|o|t|p") }
        ExitProcess(0)
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { unsafe { ExitProcess(101) } }
