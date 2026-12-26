//! A real Windows program with a window: count clicks, and draw where you click.
#![no_std]
#![no_main]
use core::{fmt::{self, Write}, ptr::null_mut, sync::atomic::{AtomicI32, Ordering::Relaxed}};
type Proc = extern "system" fn(usize, u32, usize, isize) -> isize;
#[repr(C)] struct Class { style: u32, proc: Proc, extra: [i32; 2], instance: usize, icon: usize, cursor: usize, brush: usize, menu: usize, name: *const u8 }
#[repr(C)] #[derive(Default)] struct Msg { hwnd: usize, m: u32, w: usize, l: isize, t: u32, p: [i32; 2], x: u32 }
#[repr(C)] #[derive(Default)] struct Paint { dc: usize, erase: i32, r: [i32; 4], a: i32, b: i32, c: [u64; 4] }
#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn RegisterClassA(c: *const Class) -> u16;
    fn CreateWindowExA(ex: u32, class: *const u8, title: *const u8, style: u32, x: i32, y: i32, w: i32, h: i32, parent: usize, id: usize, inst: usize, p: usize) -> usize;
    fn GetMessageA(m: *mut Msg, h: usize, a: u32, b: u32) -> i32;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn DispatchMessageA(m: *const Msg) -> isize;
    fn DefWindowProcA(h: usize, m: u32, w: usize, l: isize) -> isize;
    fn PostQuitMessage(c: i32);
    fn BeginPaint(h: usize, p: *mut Paint) -> usize;
    fn EndPaint(h: usize, p: *const Paint) -> i32;
    fn InvalidateRect(h: usize, r: *const i32, erase: i32) -> i32;
}
#[link(name = "gdi32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CreateSolidBrush(c: u32) -> usize;
    fn SelectObject(dc: usize, o: usize) -> usize;
    fn DeleteObject(o: usize) -> i32;
    fn Ellipse(dc: usize, a: i32, b: i32, c: i32, d: i32) -> i32;
    fn TextOutA(dc: usize, x: i32, y: i32, s: *const u8, n: i32) -> i32;
    fn SetBkMode(dc: usize, m: i32) -> i32;
}
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" { fn ExitProcess(c: u32) -> !; }

static COUNT: AtomicI32 = AtomicI32::new(0);
static DOTS: [AtomicI32; 64] = [const { AtomicI32::new(-1) }; 64];
static USED: AtomicI32 = AtomicI32::new(0);
struct Line([u8; 64], usize);
impl Write for Line { fn write_str(&mut self, s: &str) -> fmt::Result { for b in s.bytes() { if self.1 < 64 { self.0[self.1] = b; self.1 += 1; } } Ok(()) } }

extern "system" fn proc(h: usize, m: u32, w: usize, l: isize) -> isize {
    unsafe {
        match m {
            0x111 => { if w & 0xFFFF == 1 { COUNT.fetch_add(1, Relaxed); } else { COUNT.store(0, Relaxed); USED.store(0, Relaxed); } InvalidateRect(h, null_mut(), 1); 0 }
            0x201 => { let i = USED.fetch_add(1, Relaxed) as usize % 64; DOTS[i].store(l as i32, Relaxed); InvalidateRect(h, null_mut(), 1); 0 }
            0xF => {
                let mut p = Paint::default();
                let dc = BeginPaint(h, &mut p);
                SetBkMode(dc, 1);
                for i in 0..USED.load(Relaxed).min(64) as usize {
                    let at = DOTS[i].load(Relaxed);
                    let (x, y) = (at as i16 as i32, at >> 16);
                    let brush = CreateSolidBrush([0x5A6BFF, 0x4CC38A, 0xE8A33D, 0xB45CD6][i % 4]);
                    let old = SelectObject(dc, brush);
                    Ellipse(dc, x - 14, y - 14, x + 14, y + 14);
                    SelectObject(dc, old);
                    DeleteObject(brush);
                }
                let mut s = Line([0; 64], 0);
                let _ = write!(s, "Button pressed {} times", COUNT.load(Relaxed));
                TextOutA(dc, 20, 66, s.0.as_ptr(), s.1 as i32);
                TextOutA(dc, 20, 92, b"Click anywhere below to draw a dot.".as_ptr(), 35);
                EndPaint(h, &p);
                0
            }
            2 => { PostQuitMessage(0); 0 }
            _ => DefWindowProcA(h, m, w, l),
        }
    }
}
#[unsafe(no_mangle)]
extern "system" fn start() -> ! {
    unsafe {
        let c = Class { style: 3, proc, extra: [0; 2], instance: 0, icon: 0, cursor: 0, brush: 6, menu: 0, name: c"Clicker".as_ptr() as _ };
        RegisterClassA(&c);
        let h = CreateWindowExA(0, c.name, c"Clicker (a Windows program)".as_ptr() as _, 0x10CF_0000, 260, 160, 420, 340, 0, 0, 0, 0);
        let button = |t: &core::ffi::CStr, x, id| CreateWindowExA(0, c"BUTTON".as_ptr() as _, t.as_ptr() as _, 0x5000_0000, x, 20, 110, 32, h, id, 0, 0);
        button(c"Press me", 20, 1);
        button(c"Start over", 145, 2);
        let mut m = Msg::default();
        while GetMessageA(&mut m, 0, 0, 0) > 0 { TranslateMessage(&m); DispatchMessageA(&m); }
        ExitProcess(0)
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { unsafe { ExitProcess(99) } }
/// The linker looks for this name when code uses decimal numbers.
#[unsafe(no_mangle)]
static _fltused: i32 = 0;
