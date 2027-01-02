//! A hostile 32-bit Linux program, for the tests. Each word says what it tries; some of them end it.
#![no_std]
#![no_main]
use core::arch::asm;
use linux32::{Start, call, say};

/// The numbers that AXIOM knows from a 32-bit program so far (08, stage 1). Every other one is 38.
const KNOWN: [u32; 14] = [1, 3, 4, 5, 6, 20, 45, 91, 125, 220, 252, 258, 295, 355];
/// Where the memory of a 32-bit program ends, as on Linux.
const TOP: u32 = 0xFFFF_E000;

#[unsafe(no_mangle)]
fn program(from: &Start) -> i32 {
    for i in 1..from.count() { match from.word(i) { "places" => places(), "stack" => stack(), "turns" => turns(), "numbers" => numbers(), "syscall" => syscall(), "sysenter" => sysenter(), "wide" => wide(), "wide-syscall" => wide_syscall(),
        "nowhere" => unsafe { (TOP as *mut u32).write_volatile(1) }, "door" => unsafe { asm!("out dx, al", in("dx") 0x64u16, in("al") 0xFEu8) }, "tables" => unsafe { asm!("lgdt [{}]", in(reg) &0u64) },
        "selector" => unsafe { asm!("mov ds, {:x}", in(reg) 0x10u32) }, "gate" => unsafe { asm!("int 0x20") }, w => panic!("{w}?") } }
    0
}
/// Addresses and sizes that aren't its own. Linux gives the same answers.
fn places() {
    let f = call!(5, c"/proc/self/exe".as_ptr(), 0, 0);
    let dir = call!(5, c"/".as_ptr(), 0o200000, 0);
    for at in [0u32, 1, TOP, TOP + 4096, u32::MAX - 7, u32::MAX, 0x8000_0000, 0xC000_0000] {
        say!("{at:#x}: write {}, read {}, open {}, folder {}, chance {}", call!(4, 1, at, 8), call!(3, f, at, 8), call!(5, at, 0, 0), call!(220, dir, at, 1024), call!(355, at, 8, 0));
    }
    // Half of it is its own.
    say!("across the end: write {}, read {}, chance {}", call!(4, 1, TOP - 4, 8), call!(3, f, TOP - 4, 8), call!(355, TOP - 4, 8, 0));
    let own = call!(45, 0) as u32;
    for to in [1u32, TOP, TOP - 4096, u32::MAX] { say!("more memory up to {to:#x} isn't there: {}", call!(45, to) as u32 == own); }
    for (at, len) in [(TOP, 4096u32), (TOP + 4096, 4096), (0xFFFF_F000, 8192), (TOP - 4096, 8192), (1, 4096)] { say!("{at:#x} and {len:#x}: let go {}", call!(91, at, len)); }
    for (at, len) in [(TOP, 4096u32), (TOP + 4096, 4096), (0x1000, 0xFFFF_F000), (1, 4096)] { say!("{at:#x} and {len:#x}: changed {}", call!(125, at, len, 7)); }
    say!("files: {} {}", call!(6, u32::MAX), call!(3, 1u32 << 31, own, 4));
}
/// Whether its stack is called that, and how much of everything there is.
fn stack() {
    let (f, mut b) = (call!(5, c"/proc/self/maps".as_ptr(), 0, 0), [0u8; 4096]);
    let n = call!(3, f, b.as_mut_ptr(), b.len()).max(0) as usize;
    for l in core::str::from_utf8(&b[..n]).unwrap_or("?").lines().filter(|l| l.ends_with("[stack]")) { say!("{l}"); }
}
/// Answers each byte with one of its own, and between the two it needs what every 32-bit program finds in `ds` and `es`.
fn turns() {
    let (from, mut to, mut b) = (*b"what ds and es are for", [0u8; 22], 0u8);
    while call!(3, 0, &raw mut b, 1) == 1 {
        to.fill(0);
        unsafe { asm!("push esi", "mov esi, eax", "rep movsb", "pop esi", in("eax") from.as_ptr(), inout("ecx") 22 => _, inout("edi") to.as_mut_ptr() => _) }
        b = if core::hint::black_box(to) == from { b.wrapping_add(1) } else { 0 };
        call!(4, 1, &raw const b, 1);
    }
}
/// Every number but those, among them AXIOM's own, and the 64-bit ones.
fn numbers() {
    let odd = (0..0x600).chain(0xA000..0xA020).chain([0x4000_0001, 0x8000_0000, u32::MAX]).filter(|n| !KNOWN.contains(n));
    say!("all refused: {}", odd.map(|n| call!(n, 1, 1, 1, 1, 1, 1)).all(|r| r == -38));
}
/// The instruction of 64-bit programs. An Intel processor refuses it here, and one from AMD goes where the kernel says.
fn syscall() { unsafe { asm!("mov eax, 39", "syscall", out("eax") _, out("ecx") _, out("edx") _) } say!("it came back"); }
fn sysenter() { unsafe { asm!("mov eax, 20", "sysenter", out("eax") _, out("ecx") _, out("edx") _) } say!("it came back"); }
/// Goes on as 64-bit code, where registers have upper halves, and makes a 32-bit call there: only the lower halves may count.
fn wide() {
    let r: i32;
    unsafe { asm!("push 0x33", ".byte 0x68", ".long 9f", "retf",
        // 64-bit code: shl rbx, 32; or rbx, 1; bts rcx, 63; bts rdx, 40; bts rax, 50; int 0x80. Then back: push 0x23; push 5f; retfq.
        "9:", ".byte 0x48,0x0F,0xBA,0xEB,0x20", ".byte 0x48,0x0F,0xBA,0xE9,0x3F", ".byte 0x48,0x0F,0xBA,0xEA,0x28", ".byte 0x48,0x0F,0xBA,0xE8,0x32", "int 0x80",
        ".byte 0x6A,0x23,0x68", ".long 5f", ".byte 0x48,0xCB", "5:",
        inout("eax") 4 => r, in("ebx") 1, in("ecx") b"with upper halves\n".as_ptr(), in("edx") 18) }
    say!("with upper halves: {r}");
}
/// The same, with the instruction that is right there. Linux does it, and the program ends with 9. In AXIOM this one is a 32-bit program all the same.
fn wide_syscall() {
    unsafe { asm!("push 0x33", ".byte 0x68", ".long 9f", "retf", "9:", "mov eax, 60", "mov edi, 9", ".byte 0x0F,0x05", "ud2", out("eax") _, out("ecx") _, out("edx") _, out("edi") _) }
}
