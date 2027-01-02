//! What the 32-bit Linux programs here share: how they begin, how they call the kernel, and printing. Nothing of it knows about AXIOM. They do without Rust's
//! standard library and a C library, because those begin with calls that AXIOM can't do for 32-bit programs yet (08, stage 2).
#![no_std]
use core::{arch::{asm, global_asm}, fmt::{self, Write}};

// The stack as the kernel made it goes to `start`, and its own stack is aligned as functions expect it.
global_asm!(".globl _start", "_start:", "xor ebp, ebp", "mov eax, esp", "and esp, -16", "sub esp, 12", "push eax", "call {start}", "ud2", start = sym start);
unsafe extern "Rust" { safe fn program(from: &Start) -> i32; }
unsafe extern "C" fn start(stack: *const u32) -> ! { let r = program(&Start(stack)); loop { call(252, [r as u32, 0, 0, 0, 0, 0]); } }
#[panic_handler]
fn panic(why: &core::panic::PanicInfo) -> ! { say(format_args!("{why}")); loop { call(252, [101, 0, 0, 0, 0, 0]); } }

/// The first stack: how many words, the words, 0, the variables, 0, pairs of a key and a value.
pub struct Start(pub *const u32);
impl Start {
    fn at(&self, i: usize) -> u32 { unsafe { *self.0.add(i) } }
    pub fn count(&self) -> usize { self.at(0) as usize }
    pub fn word(&self, i: usize) -> &'static str { text(self.at(1 + i)) }
    pub fn pairs(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        let mut i = self.count() + 2;
        while self.at(i) != 0 { i += 1; }
        (0..).map(move |n| (self.at(i + 1 + 2 * n), self.at(i + 2 + 2 * n))).take_while(|p| p.0 != 0)
    }
    pub fn value(&self, key: u32) -> Option<u32> { self.pairs().find(|p| p.0 == key).map(|p| p.1) }
}
pub fn text(at: u32) -> &'static str { unsafe { core::ffi::CStr::from_ptr(at as *const i8) }.to_str().unwrap_or("?") }

/// `esi` and `ebp` belong to the compiler, so they are changed by hand.
pub fn call(n: u32, a: [u32; 6]) -> i32 {
    let r;
    unsafe { asm!("push ebp", "push esi", "mov esi, [eax + 16]", "mov ebp, [eax + 24]", "mov eax, [eax]", "int 0x80", "pop esi", "pop ebp",
        inout("eax") [n, a[0], a[1], a[2], a[3], a[4], a[5]].as_ptr() => r, in("ebx") a[0], in("ecx") a[1], in("edx") a[2], in("edi") a[4]) }
    r
}
#[macro_export]
macro_rules! call { ($n:expr $(, $a:expr)*) => {{ let all = [$($a as u32),*]; let mut a = [0u32; 6]; a[..all.len()].copy_from_slice(&all); $crate::call($n, a) }} }

struct Line([u8; 1024], usize);
impl Write for Line {
    fn write_str(&mut self, s: &str) -> fmt::Result { for b in s.bytes() { if self.1 < self.0.len() { self.0[self.1] = b; self.1 += 1; } } Ok(()) }
}
/// One line, written at once.
pub fn say(what: fmt::Arguments) {
    let mut l = Line([0; 1024], 0);
    let _ = l.write_fmt(what);
    let _ = l.write_char('\n');
    call!(4, 1, l.0.as_ptr(), l.1);
}
#[macro_export]
macro_rules! say { ($($t:tt)*) => { $crate::say(format_args!($($t)*)) } }
