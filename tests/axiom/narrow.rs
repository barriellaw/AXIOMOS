//! 32-bit programs and 32-bit code (spec 08).
use super::*;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};

unsafe extern "C" { fn syscall(n: i64, ...) -> i64; fn sigaction(n: i32, new: *const Act, old: *mut Act) -> i32; }
#[repr(C)]
struct Act { who: usize, mask: [u64; 16], flags: i32, own: usize }
macro_rules! call { ($n:expr $(, $a:expr)*) => { unsafe { syscall($n as i64 $(, $a as u64)*) } } }
fn hears(sig: i32, who: usize, flags: i32) { assert_eq!(unsafe { sigaction(sig, &Act { who, mask: [0; 16], flags: 4 | flags, own: 0 }, std::ptr::null_mut()) }, 0); }
/// Memory that 32-bit code can reach: the way back at 0x80, the code at 0x100, words at 0x800, and a stack that ends at 0xF000.
const LOW: u64 = 0x2000_0000;
const STACK: u64 = LOW + 0xF000;
fn put(at: u64, bytes: &[&[u8]]) { let b = bytes.concat(); unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), at as *mut u8, b.len()) } }
fn low(at: u64) -> [u8; 4] { (at as u32).to_le_bytes() }
/// Jumps into this 32-bit code and back out of it. Any 64-bit program can. What was in `eax` then.
fn narrow(code: &[&[u8]]) -> i32 {
    // mov rsp, [LOW + 0x800]; ret
    put(LOW + 0x80, &[&[0x48, 0x8B, 0x24, 0x25], &low(LOW + 0x800), &[0xC3]]);
    // ... jmp 0x33:LOW + 0x80
    put(LOW + 0x100, &[&code.concat(), &[0xEA], &low(LOW + 0x80), &[0x33, 0]]);
    let r: u64;
    unsafe { std::arch::asm!("push rbx", "push rbp", "lea rcx, [rip + 3f]", "push rcx", "mov [r8 + 0x800], rsp", "lea rcx, [r8 + 0x100]", "push 0x23", "push rcx", ".byte 0x48, 0xCB", "3:", "pop rbp", "pop rbx",
        inout("r8") LOW => _, out("rax") r, out("rcx") _, out("rdx") _, out("rsi") _, out("rdi") _, out("r9") _, out("r10") _, out("r11") _, out("r12") _, out("r13") _, out("r14") _, out("r15") _) };
    r as i32
}
/// How a child ends that does this. 200 when it doesn't end by itself or by this.
fn ends(f: impl FnOnce()) -> i32 {
    let p = call!(57);
    if p == 0 { call!(157, 4, 0, 0, 0, 0); f(); call!(231, 200); }
    let mut s = 0i32;
    assert_eq!(call!(61, p, &raw mut s, 0, 0), p);
    if s & 127 != 0 { s & 127 } else { s >> 8 }
}
static HEARD: AtomicU64 = AtomicU64::new(0);
/// Says at LOW + 0x900 that it ran, and keeps which code it interrupted. Its own address is above 4 GB.
extern "C" fn heard(_: i32, _: *const u32, c: *const u64) { HEARD.store(unsafe { *c.add(23) } & 0xFFFF, SeqCst); unsafe { *((LOW + 0x900) as *mut u32) = 1 }; }
static FORGED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Goes back to where nobody was. 7 when that was refused.
extern "C" fn forges(_: i32, _: *const u32, c: *mut u64) {
    unsafe {
        *c.add(21) = FORGED[0].load(SeqCst);
        *c.add(23) = *c.add(23) & !0xFFFF | FORGED[1].load(SeqCst);
        std::arch::asm!("mov rsp, {c}", "mov eax, 15", "syscall", "mov edi, 7", "cmp rax, -14", "je 3f", "mov edi, 8", "3:", "mov eax, 231", "syscall", "ud2", c = in(reg) c, options(noreturn))
    }
}
extern "C" fn writes(_: i32) { call!(1, HEARD.load(SeqCst), c"x".as_ptr(), 1); }
/// What a 64-bit program can do with 32-bit code and the older door. Every one of these goes through places where the processor would refuse the kernel's way
/// back, in the kernel. `attack` does it, and the emulated processors.
pub(super) fn doors() {
    assert_eq!(call!(9, LOW, 0x10000, 7, 0x32, -1i64, 0), LOW as i64);
    let me = call!(39) as i32;
    const GETPID: &[u8] = &[0xB8, 20, 0, 0, 0, 0xCD, 0x80];
    assert_eq!(narrow(&[GETPID]), me);
    // The instruction of 64-bit programs isn't there, whatever the processor has in its place, and whatever the stack is.
    for stack in [LOW + 0xF000, 0, 0x8000_0000, 0xFFFF_FFFF] { assert_eq!(ends(|| { narrow(&[&[0xBC], &low(stack), &[0xB8, 39, 0, 0, 0, 0x0F, 0x05]]); }), 4, "{stack:x}"); }
    assert!(matches!(ends(|| { narrow(&[&[0x0F, 0x34]]); }), 4 | 11));
    // Signals in 32-bit code, for a handler above 4 GB: by its own instruction, and by a clock in the middle of it.
    assert!(heard as *const () as u64 >> 32 != 0);
    for sig in [5, 14] { hears(sig, heard as *const () as usize, 0); }
    let stack: &[&[u8]] = &[&[0xBC], &low(STACK)];
    for _ in 0..3 { HEARD.store(0, SeqCst); assert_eq!((narrow(&[&stack.concat(), &[0xCC], GETPID]), HEARD.load(SeqCst)), (me, 0x23)); }
    // In a child, because it has one thread, and a clock's signal goes to any.
    assert_eq!(ends(|| for _ in 0..3 {
        (HEARD.store(0, SeqCst), put(LOW + 0x900, &[&[0; 4]]));
        call!(38, 0, [0u64, 0, 0, 20_000].as_ptr(), 0);
        // Gives itself `ds`, which Linux leaves empty in a 64-bit program, and waits until the word isn't 0.
        let r = narrow(&[&stack.concat(), &[0xBA, 0x2B, 0, 0, 0, 0x8E, 0xDA, 0x83, 0x3D], &low(LOW + 0x900), &[0, 0x74, 0xF7], GETPID]);
        if (r as i64, HEARD.load(SeqCst)) != (call!(39), 0x23) { call!(231, 1); }
    }), 200);
    // A handler that sends it back elsewhere: into the kernel's code, into 32-bit code above 4 GB, into no code at all.
    let forged = |rip: u64, cs: u64| ends(|| { (FORGED[0].store(rip, SeqCst), FORGED[1].store(cs, SeqCst)); hears(10, forges as *const () as usize, 0); call!(62, call!(39), 10); });
    put(LOW + 0x100, &[&[0xBB, 9, 0, 0, 0, 0xB8, 252, 0, 0, 0, 0xCD, 0x80]]);
    assert_eq!(forged(LOW + 0x100, 0x23), 9);
    let here = heard as *const () as u64;
    for (rip, cs) in [(here, 8), (here, 0x0B), (LOW + 0x100, 8), (here, 0x23), (1 << 32, 0x23), (here, 0), (here, 3), (here, 0x2B), (here, 0x1B), (here, 0x30), (here, 0x43), (here, 0x37), (1 << 47, 0x33), (u64::MAX, 0x33), (u64::MAX, 0x23)] { assert_eq!(forged(rip, cs), 7, "{rip:x} {cs:x}"); }
    // The last two bytes that 32-bit code can have. After them comes 0, and a call that is made again begins there once more.
    let last = 0xFFFF_F000u64;
    assert_eq!(call!(9, last, 4096, 7, 0x32, -1i64, 0), last as i64);
    put(last + 0xFFE, &[&[0xCD, 0x80]]);
    for sig in [5, 14] { hears(sig, 0, 0); }
    let go = |n: u8, b: u32, c: u64, d: u8| narrow(&[&stack.concat(), &[0xBB], &b.to_le_bytes(), &[0xB9], &low(c), &[0xBA, d, 0, 0, 0, 0xB8, n, 0, 0, 0, 0xB9 + 5], &low(last + 0xFFE), &[0xFF, 0xE6]]);
    assert_eq!(ends(|| { go(20, 0, 0, 0); }), 11);
    for again in [0, 0x1000_0000] {
        let mut p = [0i32; 2];
        assert_eq!(call!(22, p.as_mut_ptr()), 0);
        assert_eq!(ends(|| { HEARD.store(p[1] as u64, SeqCst); hears(14, writes as *const () as usize, again); call!(38, 0, [0u64, 0, 0, 20_000].as_ptr(), 0); go(3, p[0] as u32, LOW + 0x900, 1); }), 11);
        let mut left = 9i32;
        assert_eq!((call!(16, p[0], 0x541B, &raw mut left), left), (0, (again == 0) as i32), "{again:x}");
        for f in p { call!(3, f); }
    }
    call!(11, last, 4096);
    call!(11, LOW, 0x10000);
}
/// Not a test of its own: the next one runs it inside AXIOM.
#[test]
#[ignore = "runs inside AXIOM, started by other_processors_have_no_other_door"]
fn other_doors() { doors(); println!("every door held"); }
/// An AMD's `syscall` in 32-bit code goes into the kernel where an Intel's is refused, so this computer alone can't show that it is safe.
#[test]
fn other_processors_have_no_other_door() {
    if !ready() { return; }
    let files = [("/programs/doors", &*std::env::current_exe().unwrap())];
    for (name, change) in [("doors-max", [("kvm", "tcg"), ("host", "max")]), ("doors-amd", [("max", "qemu64,+smep"), ("host", "qemu64,+smep")])] {
        let (t, _) = changed_run(name, "/programs/doors --ignored --exact narrow::other_doors --nocapture\n/programs/hello-linux\n", &files, &change, &[], false, ("script finished", 1));
        has(&t, &["every door held", "Hello from a Linux program!"]);
    }
}
