//! Compares the DOS side's processor with the real one: random numbers go through the
//! same instructions on both, and the answers and flags have to match.
#[path = "../system/userland/src/bin/dosrun/cpu.rs"]
#[allow(dead_code)]
mod cpu;
use cpu::*;
use std::arch::asm;

const ALL: u16 = 0x8D5; // carry, parity, adjust, zero, sign, overflow
fn modelled(m: &mut Cpu, code: &[u8], a: u16, b: u16, c: u16, d: u16, f: u16) -> (u16, u16, u16) {
    m.mem[0x100..0x100 + code.len()].copy_from_slice(code);
    m.ip = 0x100;
    (m.r[AX], m.r[BX], m.r[CX], m.r[DX], m.f) = (a, b, c, d, f | 0xF202);
    assert!(matches!(m.step(), Stop::None), "{code:x?} wasn't understood");
    assert_eq!(m.ip as usize, 0x100 + code.len(), "{code:x?} has the wrong length");
    (m.r[AX], m.r[DX], m.f & ALL)
}
macro_rules! real { ($op:literal, $a:expr, $b:expr, $c:expr, $d:expr, $f:expr) => {{
    let (mut a, mut d, mut f) = ($a as u64, $d as u64, $f as u64 | 0x202);
    unsafe { asm!("xchg rbx, {b}", "push {f}", "popfq", $op, "pushfq", "pop {f}", "xchg rbx, {b}", b = inout(reg) $b as u64 => _, f = inout(reg) f, inout("rax") a, inout("rdx") d, in("rcx") $c as u64) };
    (a as u16, d as u16, f as u16 & ALL)
}} }

#[test]
fn answers_match_the_real_processor() {
    let mut cpu = Cpu::new();
    let mut seed = 0x1234_5678_9ABC_DEFFu64;
    let mut next = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; let v = seed >> 20; if v & 7 == 0 { [0u16, 1, 0x7F, 0x80, 0xFF, 0x7FFF, 0x8000, 0xFFFF][(v >> 8) as usize & 7] } else { (v >> 16) as u16 } };
    for _ in 0..20_000 {
        let (a, b, c, d, f) = (next(), next(), next() & 0xFF1F, next(), next() & ALL);
        // Flags the processor's manual leaves undefined are masked out.
        macro_rules! same { ($op:literal, $code:expr, $mask:expr) => {{ let (m, r) = (modelled(&mut cpu, &$code, a, b, c, d, f), real!($op, a, b, c, d, f)); assert_eq!((m.0, m.1, m.2 & $mask), (r.0, r.1, r.2 & $mask), "{} ax={a:x} bx={b:x} cx={c:x} dx={d:x} flags={f:x}", $op); }} }
        same!("add ax, bx", [0x01, 0xD8], ALL); same!("add al, bl", [0x00, 0xD8], ALL);
        same!("adc ax, bx", [0x11, 0xD8], ALL); same!("adc al, bl", [0x10, 0xD8], ALL);
        same!("sub ax, bx", [0x29, 0xD8], ALL); same!("sbb ax, bx", [0x19, 0xD8], ALL); same!("sbb al, bl", [0x18, 0xD8], ALL);
        same!("cmp ax, bx", [0x39, 0xD8], ALL); same!("neg ax", [0xF7, 0xD8], ALL); same!("inc ax", [0x40], ALL); same!("dec ax", [0x48], ALL);
        same!("and ax, bx", [0x21, 0xD8], ALL & !16); same!("or ax, bx", [0x09, 0xD8], ALL & !16); same!("xor al, bl", [0x30, 0xD8], ALL & !16);
        same!("mul bx", [0xF7, 0xE3], 0x801); same!("imul bx", [0xF7, 0xEB], 0x801); same!("mul bl", [0xF6, 0xE3], 0x801); same!("imul bl", [0xF6, 0xEB], 0x801);
        let n = c as u32 & 31;
        let shift = if n == 0 { ALL } else if n == 1 { ALL & !16 } else { ALL & !0x810 };
        let edge = if n >= 16 { shift & !1 } else { shift };
        same!("shl ax, cl", [0xD3, 0xE0], edge); same!("shr ax, cl", [0xD3, 0xE8], edge); same!("sar ax, cl", [0xD3, 0xF8], shift);
        same!("rol ax, cl", [0xD3, 0xC0], shift | 16); same!("ror ax, cl", [0xD3, 0xC8], shift | 16); same!("rcl ax, cl", [0xD3, 0xD0], shift | 16); same!("rcr ax, cl", [0xD3, 0xD8], shift | 16);
        same!("rol al, cl", [0xD2, 0xC0], shift | 16); same!("rcr al, cl", [0xD2, 0xD8], shift | 16);
        same!("cbw", [0x98], ALL); same!("cwd", [0x99], ALL);
        if b > d { same!("div bx", [0xF7, 0xF3], 0); }
        if b as u8 > (a >> 8) as u8 { same!("div bl", [0xF6, 0xF3], 0); }
        let (n, by) = (((d as u32) << 16 | a as u32) as i32 as i64, b as i16 as i64);
        if by != 0 && (n / by) as i16 as i64 == n / by { same!("idiv bx", [0xF7, 0xFB], 0); }
    }
}
