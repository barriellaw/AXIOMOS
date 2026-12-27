//! A real Windows program that writes in several alphabets: as its title, in a label, in a field and by itself.
#![no_std]
#![no_main]
type Proc = extern "system" fn(usize, u32, usize, isize) -> isize;
#[repr(C)] struct Class { style: u32, proc: Proc, extra: [i32; 2], instance: usize, icon: usize, cursor: usize, brush: usize, menu: usize, name: *const u16 }
#[repr(C)] #[derive(Default)] struct Msg { hwnd: usize, m: u32, w: usize, l: isize, t: u32, p: [i32; 2], x: u32 }
#[repr(C)] #[derive(Default)] struct Paint { dc: usize, erase: i32, r: [i32; 4], a: i32, b: i32, c: [u64; 4] }
#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn RegisterClassW(c: *const Class) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: usize, id: usize, inst: usize, p: usize) -> usize;
    fn GetMessageW(m: *mut Msg, h: usize, a: u32, b: u32) -> i32;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn DefWindowProcW(h: usize, m: u32, w: usize, l: isize) -> isize;
    fn PostQuitMessage(c: i32);
    fn SetFocus(h: usize) -> usize;
    fn BeginPaint(h: usize, p: *mut Paint) -> usize;
    fn EndPaint(h: usize, p: *const Paint) -> i32;
}
#[link(name = "gdi32", kind = "raw-dylib")]
unsafe extern "system" {
    fn TextOutW(dc: usize, x: i32, y: i32, s: *const u16, n: i32) -> i32;
    fn GetTextExtentPoint32W(dc: usize, s: *const u16, n: i32, size: *mut [i32; 2]) -> i32;
    fn SetBkMode(dc: usize, m: i32) -> i32;
}
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" { fn ExitProcess(c: u32) -> !; }

/// Text as Windows wants it, with a 0 at its end, and its length without that.
fn wide(s: &str) -> ([u16; 64], i32) {
    let (mut b, mut n) = ([0; 64], 0);
    for c in s.encode_utf16() { if n < 63 { b[n] = c; n += 1; } }
    (b, n as i32)
}
extern "system" fn proc(h: usize, m: u32, w: usize, l: isize) -> isize {
    unsafe {
        match m {
            0xF => {
                let mut p = Paint::default();
                let dc = BeginPaint(h, &mut p);
                SetBkMode(dc, 1);
                let (s, n) = wide("Żółć Ελλάδα Привет ┌─┐ 世");
                TextOutW(dc, 20, 20, s.as_ptr(), n);
                // Goes on where the measured width says that the text ends.
                let mut size = [0; 2];
                GetTextExtentPoint32W(dc, s.as_ptr(), n, &mut size);
                TextOutW(dc, 20 + size[0], 20, wide("é!").0.as_ptr(), 2);
                EndPaint(h, &p);
                0
            }
            2 => { PostQuitMessage(0); 0 }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}
#[unsafe(no_mangle)]
extern "system" fn start() -> ! {
    unsafe {
        let name = wide("letters");
        let c = Class { style: 0, proc, extra: [0; 2], instance: 0, icon: 0, cursor: 0, brush: 6, menu: 0, name: name.0.as_ptr() };
        RegisterClassW(&c);
        let h = CreateWindowExW(0, name.0.as_ptr(), wide("Ĝis Αθήνα Львів").0.as_ptr(), 0x10CF0000, 100, 100, 460, 240, 0, 0, 0, 0);
        CreateWindowExW(0, wide("STATIC").0.as_ptr(), wide("Größe Ωμέγα Мир").0.as_ptr(), 0x50000000, 20, 60, 300, 24, h, 1, 0, 0);
        let e = CreateWindowExW(0, wide("EDIT").0.as_ptr(), wide("Dvořák Ήλιος Ёж").0.as_ptr(), 0x50800000, 20, 100, 300, 28, h, 2, 0, 0);
        SetFocus(e);
        let mut m = Msg::default();
        while GetMessageW(&mut m, 0, 0, 0) > 0 { TranslateMessage(&m); DispatchMessageW(&m); }
        ExitProcess(0)
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { unsafe { ExitProcess(101) } }
