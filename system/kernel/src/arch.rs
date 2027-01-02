//! The processor: descriptor tables, traps, the system-call gate, the tick timer.
//!
//! The kernel runs with interrupts off everywhere except while idling, on one CPU. That
//! rule is what makes the plain `Global` cells below sound: nothing can run in between.
use core::{arch::{asm, global_asm}, cell::UnsafeCell};
use crate::{log, mem, signal::Told, task};

pub struct Global<T>(UnsafeCell<T>);
unsafe impl<T> Sync for Global<T> {}
impl<T> Global<T> {
    pub const fn new(v: T) -> Self { Self(UnsafeCell::new(v)) }
    /// Callers must not keep the reference across a task switch or a call that uses the
    /// same global again.
    #[allow(clippy::mut_from_ref)]
    pub fn get(&self) -> &mut T { unsafe { &mut *self.0.get() } }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Frame {
    pub r15: u64, pub r14: u64, pub r13: u64, pub r12: u64, pub rbp: u64, pub rbx: u64,
    pub r11: u64, pub r10: u64, pub r9: u64, pub r8: u64, pub rax: u64, pub rcx: u64,
    pub rdx: u64, pub rsi: u64, pub rdi: u64,
    pub vec: u64, pub err: u64,
    pub rip: u64, pub cs: u64, pub rflags: u64, pub rsp: u64, pub ss: u64,
}
impl Frame {
    /// Back by this much, to do an instruction once more. 32-bit addresses go round at 4 GB.
    pub fn back(&mut self, by: u64) { self.rip = self.rip.wrapping_sub(by); if self.cs == UCS32 { self.rip &= u32::MAX as u64; } }
}
/// What a program did that used an instruction which isn't there.
pub const NOT_HERE: &str = "used an instruction this computer doesn't have";
// The numbers that Linux has for them: Wine has those written into it. All three end in 3, the program's own rights.
/// 64-bit program code.
pub const UCS: u64 = 0x33;
/// 32-bit program code. Any program can jump into it.
pub const UCS32: u64 = 0x23;
/// A program's data, and its stack.
pub const UDS: u64 = 0x2b;

global_asm!(r#"
.macro PUSHALL
  push rdi; push rsi; push rdx; push rcx; push rax; push r8; push r9; push r10; push r11
  push rbx; push rbp; push r12; push r13; push r14; push r15
.endm
.altmacro
.macro ISR n
isr\n:
  .if (\n == 8) || (\n >= 10 && \n <= 14) || (\n == 17) || (\n == 21) || (\n == 29) || (\n == 30)
  .else
    push 0
  .endif
  push \n
  jmp trap_common
.endm
.set i, 0
.rept 33
  ISR %i
  .set i, i+1
.endr
  ISR 128
isr_ignore: iretq
trap_common:
  PUSHALL
  cld
  mov rdi, rsp
  call {trap}
.global trap_return
trap_return:
  pop r15; pop r14; pop r13; pop r12; pop rbp; pop rbx
  pop r11; pop r10; pop r9; pop r8; pop rax; pop rcx; pop rdx; pop rsi; pop rdi
  add rsp, 16
  iretq
# `syscall` from 32-bit code, on processors from AMD. Those of Intel don't have it there and say so with trap 6, and so it looks here,
# down to the place of the instruction.
.global syscall_narrow
syscall_narrow:
  mov [rip + USER_RSP], rsp
  mov rsp, [rip + KSTACK]
  sub rcx, 2
  push 0x2b
  push qword ptr [rip + USER_RSP]
  push r11
  push 0x23
  push rcx
  push 0
  push 6
  jmp trap_common
.global syscall_entry
syscall_entry:
  mov [rip + USER_RSP], rsp
  mov rsp, [rip + KSTACK]
  push 0x2b
  push qword ptr [rip + USER_RSP]
  push r11
  push 0x33
  push rcx
  push 0
  push 0x80
  PUSHALL
  cld
  mov rdi, rsp
  call {sys}
  jmp trap_return
.global first_turn
first_turn:
  mov rdi, rsp
  call {first}
  jmp trap_return
.global switch_stack
switch_stack:
  push rbp; push rbx; push r12; push r13; push r14; push r15
  mov [rdi], rsp
  mov rsp, rsi
  pop r15; pop r14; pop r13; pop r12; pop rbx; pop rbp
  ret
.section .rodata
.balign 8
.global isr_table
isr_table:
.macro ISRREF n
  .quad isr\n
.endm
.set i, 0
.rept 33
  ISRREF %i
  .set i, i+1
.endr
  .quad isr_ignore
  .quad isr128
.text
"#, trap = sym trap, sys = sym crate::sys::syscall, first = sym crate::sys::first);

unsafe extern "C" {
    pub fn trap_return();
    /// Where a new thread begins: what was sent to it meanwhile counts before its first step.
    pub fn first_turn();
    fn syscall_entry();
    fn syscall_narrow();
    pub fn switch_stack(save: *mut u64, to: u64);
    static isr_table: [u64; 35];
}
#[unsafe(no_mangle)] static mut USER_RSP: u64 = 0;
#[unsafe(no_mangle)] static mut KSTACK: u64 = 0;

#[repr(C, packed)]
struct Tss { _0: u32, rsp: [u64; 3], _1: u64, ist: [u64; 7], _2: u64, _3: u16, iomap: u16 }
static TSS: Global<Tss> = Global::new(Tss { _0: 0, rsp: [0; 3], _1: 0, ist: [0; 7], _2: 0, _3: 0, iomap: 104 });
/// The kernel's code and data, nothing, a program's 32-bit code, its data, its 64-bit code, nothing, the `TSS` in two, nothing twice, and three for 32-bit
/// programs' own threads (08, stage 2).
static GDT: Global<[u64; 15]> = Global::new([0, 0x00AF_9A00_0000_FFFF, 0x00CF_9200_0000_FFFF, 0,
    0x00CF_FA00_0000_FFFF, 0x00CF_F200_0000_FFFF, 0x00AF_FA00_0000_FFFF, 0, 0, 0, 0, 0, 0, 0, 0]);
static IDT: Global<[[u64; 2]; 256]> = Global::new([[0; 2]; 256]);
#[repr(align(16))] struct Stack(#[allow(dead_code)] [u8; 16384]);
static FAULT_STACK: Global<Stack> = Global::new(Stack([0; 16384]));

pub fn set_kernel_stack(top: u64) { unsafe { KSTACK = top; } TSS.get().rsp[0] = top; }

/// What a thread finds in the selectors, and where its own memory is. The last program may have left anything in them: 32-bit code can't do without `ds` and `es`,
/// and loading `fs` or `gs` takes the place of its base, so that comes after.
pub fn set_selectors(fs: u64, gs: u64) {
    unsafe { asm!("mov ds, {d:x}", "mov es, {d:x}", "mov fs, {n:x}", "mov gs, {n:x}", d = in(reg) UDS, n = in(reg) 0u64) }
    wrmsr(0xC000_0100, fs);
    wrmsr(0xC000_0101, gs);
}

/// Top of the current thread's kernel stack; 0 before there is one.
pub fn kernel_stack() -> u64 { unsafe { KSTACK } }

pub fn rdmsr(n: u32) -> u64 { let (a, d): (u32, u32); unsafe { asm!("rdmsr", in("ecx") n, out("eax") a, out("edx") d) }; (d as u64) << 32 | a as u64 }
pub fn wrmsr(n: u32, v: u64) { unsafe { asm!("wrmsr", in("ecx") n, in("eax") v as u32, in("edx") (v >> 32) as u32) } }
pub fn inb(p: u16) -> u8 { let v; unsafe { asm!("in al, dx", in("dx") p, out("al") v) }; v }
pub fn outb(p: u16, v: u8) { unsafe { asm!("out dx, al", in("dx") p, in("al") v) } }
pub fn outw(p: u16, v: u16) { unsafe { asm!("out dx, ax", in("dx") p, in("ax") v) } }
pub fn inw(p: u16) -> u16 { let v; unsafe { asm!("in ax, dx", in("dx") p, out("ax") v) }; v }
pub fn inl(p: u16) -> u32 { let v; unsafe { asm!("in eax, dx", in("dx") p, out("eax") v) }; v }
pub fn outl(p: u16, v: u32) { unsafe { asm!("out dx, eax", in("dx") p, in("eax") v) } }
pub fn rdtsc() -> u64 { unsafe { core::arch::x86_64::_rdtsc() } }
pub fn load_cr3(p: u64) { unsafe { asm!("mov cr3, {}", in(reg) p) } }
pub fn read_cr3() -> u64 { let v; unsafe { asm!("mov {}, cr3", out(reg) v) }; v }
pub fn read_cr2() -> u64 { let v; unsafe { asm!("mov {}, cr2", out(reg) v) }; v }
pub fn invlpg(a: u64) { unsafe { asm!("invlpg [{}]", in(reg) a) } }
/// Writes everything the processor holds back to memory. A reset throws away what is only in the processor.
pub fn wbinvd() { unsafe { asm!("wbinvd") } }
/// The same for a few bytes.
pub fn flush(at: *const u8, len: usize) {
    for line in (at as usize & !63..at as usize + len).step_by(64) { unsafe { asm!("clflush [{}]", in(reg) line) } }
    unsafe { asm!("mfence") }
}
pub fn halt_forever() -> ! { loop { unsafe { asm!("cli", "hlt") } } }
/// Restarts any x86 computer: with no table of traps, one trap leads to the next until the processor gives up.
pub fn triple_fault() -> ! {
    let none = [0u8; 10];
    unsafe { asm!("lidt [{}]", "int3", in(reg) &none, options(noreturn)) }
}
/// Sleep until the next tick. The only place interrupts are ever on inside the kernel.
pub fn idle() { unsafe { asm!("sti", "hlt", "cli") } }

static CLOCK: Global<(u64, u64, u64)> = Global::new((1, 0, 0)); // ticks per second, and the counter and the time when that was last set
pub fn now_ns() -> u64 { let (hz, t0, ns0) = *CLOCK.get(); ns0 + ((rdtsc() - t0) as u128 * 1_000_000_000 / hz as u128) as u64 }
pub fn rate() -> u64 { CLOCK.get().0 }
/// A better figure for the counter. The time goes on from where it was.
pub fn set_rate(hz: u64) { *CLOCK.get() = (hz.max(1), rdtsc(), now_ns()); }

pub fn init(tsc_hz: u64) {
    *CLOCK.get() = (tsc_hz.max(1), rdtsc(), 0);
    let tss = TSS.get();
    tss.ist[0] = FAULT_STACK.get() as *const _ as u64 + 16384;
    let t = tss as *const _ as u64;
    let g = GDT.get();
    g[8] = 103 | (t & 0xFF_FFFF) << 16 | 0x89 << 40 | (t >> 24 & 0xFF) << 56;
    g[9] = t >> 32;
    let idt = IDT.get();
    for (v, e) in idt.iter_mut().enumerate() {
        let h = unsafe { isr_table[match v { 0..33 => v, 0x80 => 34, _ => 33 }] };
        let ist = if v == 8 || v == 2 { 1 } else { 0 };
        let dpl = if matches!(v, 3 | 4 | 0x80) { 3 } else { 0 };
        *e = [h & 0xFFFF | 0x08 << 16 | ist << 32 | (0x8E | dpl << 5) << 40 | (h >> 16 & 0xFFFF) << 48, h >> 32];
    }
    // `lldt 0`: there is no table of a program's own. After the processor is turned on there is one, at address 0, where a program could put a gate into the kernel.
    unsafe {
        let gp: [u16; 5] = dtr(119, g.as_ptr() as u64);
        let ip: [u16; 5] = dtr(4095, idt.as_ptr() as u64);
        asm!("lgdt [{g}]", "lidt [{i}]", "push 0x08", "lea {t}, [rip + 2f]", "push {t}", "retfq", "2:",
            "mov ax, 0x10", "mov ds, ax", "mov es, ax", "mov ss, ax", "xor eax, eax", "mov fs, ax", "mov gs, ax",
            "mov ax, 0x40", "ltr ax", "xor eax, eax", "lldt ax", g = in(reg) &gp, i = in(reg) &ip, t = out(reg) _, out("rax") _);
        // Written whole, not patched over what the firmware left. SSE and FXSAVE on, XSAVE deliberately off, so that programs
        // stick to registers we save; SMEP on, which the loader has seen the processor has. UMIP where there is one: programs can't
        // ask then where the kernel's tables are.
        use core::arch::x86_64::{__cpuid, __cpuid_count};
        let umip = if __cpuid(0).eax >= 7 && __cpuid_count(7, 0).ecx & 1 << 2 != 0 { 1u64 << 11 } else { 0 };
        asm!("mov cr0, {a}", "mov cr4, {b}", a = in(reg) 0x8001_0033u64, b = in(reg) 0x10_0660u64 | umip);
    }
    let (cr0, cr4): (u64, u64);
    unsafe { asm!("mov {}, cr0", "mov {}, cr4", out(reg) cr0, out(reg) cr4) }
    log!("[axiom] processor: cr0 {cr0:#x} cr4 {cr4:#x}");
    wrmsr(0xC000_0080, rdmsr(0xC000_0080) | 1);
    wrmsr(0xC000_0081, 0x08 << 32 | 0x23 << 48);
    wrmsr(0xC000_0082, syscall_entry as *const () as u64);
    wrmsr(0xC000_0083, syscall_narrow as *const () as u64);
    // What is cleared on the way in. Without `NT` (0x4000) among it a program could set that, and the way back would be refused in the kernel.
    wrmsr(0xC000_0084, 0x44700);
    // `sysenter`, the older way in, leads nowhere: a program that tries it has done something impossible.
    wrmsr(0x174, 0);
    // The memory-type table as the processor starts with it, except that slot 4 is write-combining, for the screen.
    wrmsr(0x277, 0x0007_0401_0007_0406);
    outb(0x21, 0xFF);
    outb(0xA1, 0xFF);
    // Tick timer: measured against the clock, then set to 1000 per second.
    let base = rdmsr(0x1B);
    wrmsr(0x1B, base | 0x800);
    lapic(0x80, 0);
    lapic(0xF0, 0x1FF);
    lapic(0x3E0, 3);
    lapic(0x320, 1 << 16);
    lapic(0x380, u32::MAX);
    let t = now_ns();
    while now_ns() - t < 10_000_000 {}
    let per_ms = (u32::MAX - lapic_read(0x390)) / 10;
    lapic(0x320, 32 | 1 << 17);
    lapic(0x380, per_ms.max(100));
}
fn dtr(limit: u16, base: u64) -> [u16; 5] { [limit, base as u16, (base >> 16) as u16, (base >> 32) as u16, (base >> 48) as u16] }
fn lapic(reg: u32, v: u32) {
    let b = rdmsr(0x1B);
    if b & 0x400 != 0 { wrmsr(0x800 + (reg >> 4), v as u64) }
    else { unsafe { (mem::p2v(b & 0xF_FFFF_F000) as usize as *mut u32).byte_add(reg as usize).write_volatile(v) } }
}
fn lapic_read(reg: u32) -> u32 {
    let b = rdmsr(0x1B);
    if b & 0x400 != 0 { rdmsr(0x800 + (reg >> 4)) as u32 }
    else { unsafe { (mem::p2v(b & 0xF_FFFF_F000) as usize as *mut u32).byte_add(reg as usize).read_volatile() } }
}

extern "C" fn trap(f: &mut Frame) {
    let user = f.cs & 3 == 3;
    // 32-bit code can run to the very end of its 4 GB, and what comes after that is 0. The processors tried here say so themselves (this computer's, and QEMU's two). One that
    // doesn't would refuse the way back, in the kernel.
    if f.cs == UCS32 { f.rip &= u32::MAX as u64; }
    // `syscall_entry` writes the same number, but never comes here.
    if f.vec == 0x80 && user { return crate::sys32::syscall(f); }
    if f.vec == 32 {
        lapic(0xB0, 0);
        crate::random::moment();
        crate::ps2::poll();
        if user && task::slice_over() { task::yield_now(false); }
        if user { task::cur().space().borrow().show_time(); }
    } else if user {
        let why = if f.vec == 14 { mem::user_fault(read_cr2(), f.err & 2 != 0, f.err & 16 != 0) } else { mem::Fault::Refused };
        if why == mem::Fault::Ready { return; }
        if why == mem::Fault::NoMemory { task::no_memory(); return crate::sys::leave(f); }
        let (sig, what) = match f.vec {
            _ if why == mem::Fault::PastEnd => (7, "used memory past the end of the file it stands for"),
            _ if why == mem::Fault::Unreadable => (7, "needed a part of its file that couldn't be read from the disk"),
            0 | 16 | 19 => (8, "did an impossible calculation"),
            3 | 1 => (5, "hit a debugging stop"),
            6 => (4, NOT_HERE),
            14 => (11, "touched memory that isn't its own"),
            _ => (11, "did something it isn't allowed to"),
        };
        // What the program's own handler is told: where, or which instruction it was.
        let told = match f.vec {
            14 => Told { code: if why == mem::Fault::Nothing { 1 } else { 2 }, error: 0, at: read_cr2(), more: 0, by: 0 },
            0 => Told { code: 1, error: 0, at: f.rip, more: 0, by: 0 },
            16 | 19 => Told { code: task::cur().sum_trouble(f.vec == 19), error: 0, at: f.rip, more: 0, by: 0 },
            6 => Told { code: 2, error: 0, at: f.rip, more: 0, by: 0 },
            _ => Told::SYSTEM,
        };
        task::fault(f, sig, what, told);
    } else {
        let cr2 = read_cr2();
        panic!("trap {} err {:#x} at {:#x} addr {:#x} rsp {:#x}", f.vec, f.err, f.rip, cr2, f.rsp);
    }
    if user { crate::sys::leave(f); }
}
