//! 32-bit programs (spec 08). This computer's Linux runs them too, and both have to say the same.
use super::*;
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};

/// What a program says here, and how it ends.
fn here(program: &str, words: &[&str]) -> String {
    let o = Command::new(program).args(words).output().unwrap_or_else(|e| panic!("this computer's Linux doesn't run 32-bit programs: {e}"));
    format!("{}gave {}\n", String::from_utf8(o.stdout).unwrap(), o.status.code().unwrap())
}
#[test]
fn a_32_bit_linux_program_says_the_same_as_on_linux() {
    if !ready() { return; }
    let here = here(axiom_host::HELLO32, &["one", "two words"]);
    has(&here, &["read through ds, written with es\n", "gave 7\n"]);
    let t = inside("hello32", "echo start\n/programs/hello-linux32 one 'two words'\necho gave $?\n/programs/hello-linux\n", &[("/programs/hello-linux32", Path::new(axiom_host::HELLO32))]);
    has(&t, &[&format!("start\n{here}"), "Hello from a Linux program!"]);
}

unsafe extern "C" { fn syscall(n: i64, ...) -> i64; fn sigaction(n: i32, new: *const Act, old: *mut Act) -> i32; }
#[repr(C)]
struct Act { who: usize, mask: [u64; 16], flags: i32, own: usize }
macro_rules! call { ($n:expr $(, $a:expr)*) => {{ #[allow(unused_unsafe)] let r = unsafe { syscall($n as i64 $(, $a as u64)*) }; r }} }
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
    let files = [("/programs/doors", &*std::env::current_exe().unwrap()), ("/programs/hello-linux32", Path::new(axiom_host::HELLO32)), ("/programs/attack32", Path::new(axiom_host::ATTACK32))];
    for (name, change) in [("doors-max", [("kvm", "tcg"), ("max", "max"), ("host", "max")]), ("doors-amd", [("kvm", "tcg"), ("max", "qemu64,+smep"), ("host", "qemu64,+smep")])] {
        let (t, _) = changed_run(name, "echo start\n/programs/hello-linux32 one 'two words'\necho gave $?\n/programs/attack32 syscall\necho syscall gave $?\n/programs/attack32 sysenter\necho sysenter gave $?\n/programs/doors --ignored --exact narrow::other_doors --nocapture\n/programs/hello-linux\n", &files, &change, &[], false, ("script finished", 1));
        has(&t, &[&format!("start\n{}", here(axiom_host::HELLO32, &["one", "two words"])), "\nsyscall gave 132\n", "sysenter gave 132\n", "every door held", "Hello from a Linux program!"]);
    }
}
/// What a hostile 32-bit program gets. Its addresses and sizes are answered as on Linux.
#[test]
fn a_hostile_32_bit_program_gets_nowhere() {
    if !ready() { return; }
    let same = here(axiom_host::ATTACK32, &["places", "wide"]);
    has(&same, &["0xffffe000: write -14, read -14, open -14, folder -14, chance -14\n", "with upper halves\nwith upper halves: 18\n", "gave 0\n"]);
    let run = "/programs/attack32";
    let ending: String = ["syscall", "wide-syscall", "sysenter", "nowhere", "door", "tables", "selector", "gate"].iter().map(|w| format!("{run} {w}\necho {w} gave $?\n")).collect();
    let t = inside("attack32", &format!("echo start\n{run} places wide\necho gave $?\n{run} stack\n{run} numbers\n{run} numbers\n{ending}/programs/hello-linux\n"), &[("/programs/attack32", Path::new(axiom_host::ATTACK32))]);
    has(&t, &[&format!("start\n{same}"), "ff7fe000-ffffe000 rw-p 00000000 00:00 0 [stack]\n", "all refused: true\n", "\nsyscall gave 132\n", "wide-syscall gave 132\n", "nowhere gave 139\n", "door gave 139\n", "tables gave 139\n", "selector gave 139\n", "gate gave 139\n", "Hello from a Linux program!", "attack32 asked for unknown 32-bit system call 0\n"]);
    // An AMD doesn't know `sysenter` here; an Intel knows it and refuses.
    assert!(t.contains("sysenter gave 132\n") || t.contains("sysenter gave 139\n"), "sysenter wasn't refused:\n{t}");
    let said = t.matches("asked for unknown 32-bit system call").count();
    assert!((10..300).contains(&said), "a program can fill the log: {said}");
}
/// A 32-bit program file with these headers: what it is, its processor, where it begins, and for each part its kind, its place in the file, its address, and its size there and in memory.
fn file(kind: u8, processor: u8, entry: u32, parts: &[[u32; 5]], change: impl Fn(&mut Vec<u8>)) -> Vec<u8> {
    let mut b = vec![0u8; 4096];
    b[..7].copy_from_slice(b"\x7fELF\x01\x01\x01");
    (b[16], b[18], b[20], b[28], b[40], b[42], b[44]) = (kind, processor, 1, 52, 52, 32, parts.len() as u8);
    b[24..28].copy_from_slice(&entry.to_le_bytes());
    for (i, [ty, off, at, size, memory]) in parts.iter().enumerate() {
        for (j, w) in [*ty, *off, *at, *at, *size, *memory, 7, 4096].iter().enumerate() { let p = 52 + i * 32 + j * 4; b[p..p + 4].copy_from_slice(&w.to_le_bytes()); }
    }
    // Ends with the page that it runs in: call 0; pop ebx; shr ebx, 12; mov eax, 252; int 0x80.
    b[0x800..0x810].copy_from_slice(&[0xE8, 0, 0, 0, 0, 0x5B, 0xC1, 0xEB, 12, 0xB8, 252, 0, 0, 0, 0xCD, 0x80]);
    b[0xF00..0xF12].copy_from_slice(b"/lib/ld-linux.so.2");
    change(&mut b);
    b
}
/// A 64-bit one, that begins at 0x40_0800, with one more part and these bytes in it.
fn file64(part: [u64; 7], bytes: &[(usize, &[u8])]) -> Vec<u8> {
    let mut b = vec![0u8; 4096];
    b[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    (b[16], b[18], b[20], b[32], b[52], b[54], b[56]) = (2, 62, 1, 64, 64, 56, 2);
    b[24..32].copy_from_slice(&0x40_0800u64.to_le_bytes());
    for (i, w) in [[1u64 | 7 << 32, 0, 0x40_0000, 0x40_0000, 4096, 4096, 4096], part].concat().iter().enumerate() { b[64 + i * 8..72 + i * 8].copy_from_slice(&w.to_le_bytes()); }
    for (at, with) in bytes { b[*at..at + with.len()].copy_from_slice(with); }
    b
}
/// The processor has a second table for descriptors, the program's own. After it is turned on that lies at address 0 and counts as there, until the kernel
/// says that there is none. A program may put a part of itself at 0x1000: whatever it writes there would be descriptors, also one that leads into the kernel.
#[test]
fn a_program_has_no_table_of_its_own() {
    if !ready() { return; }
    // At 0x1C00 data for programs, and at 0x1C10 a gate: whoever calls it goes on as the kernel, at 0x40_0900.
    let table = [0x00CF_F300_0000_FFFFu64, 0, 0x0040_EC00_0008_0900, 0].map(u64::to_le_bytes).concat();
    let with = |code: &[u8]| file64([1 | 7 << 32, 0xC00, 0x1C00, 0x1C00, 32, 32, 4096], &[(0xC00, &table), (0x800, code), (0xA00, &[0, 0, 0, 0, 0x17, 0x1C])]);
    // mov eax, 0x1C07; mov ds, eax; or: call far [0x40_0A00]. Then: xor edi, edi; mov eax, 231; syscall.
    let end: &[u8] = &[0x31, 0xFF, 0xB8, 231, 0, 0, 0, 0x0F, 0x05];
    let files = [("data", with(&[&[0xB8, 0x07, 0x1C, 0, 0, 0x8E, 0xD8], end].concat())), ("gate", with(&[&[0xFF, 0x1C, 0x25, 0, 0x0A, 0x40, 0], end].concat()))].map(|(n, b)| { let p = temp(&format!("own-table-{n}")); fs::write(&p, b).unwrap(); (format!("/programs/{n}"), p) });
    let extra: Vec<(&str, &Path)> = files.iter().map(|(n, p)| (&n[..], p.as_path())).collect();
    let t = inside("own-table", "/programs/data\necho data gave $?\n/programs/gate\necho gate gave $?\n/programs/hello-linux\n", &extra);
    for (_, p) in &files { let _ = fs::remove_file(p); }
    has(&t, &["data gave 139\n", "gate gave 139\n", "Hello from a Linux program!"]);
}
#[test]
fn odd_32_bit_files_are_explained() {
    if !ready() { return; }
    let one = [1, 0, 0x40_0000, 4096, 4096];
    let (start, plain) = (0x40_0800, |_: &mut Vec<u8>| ());
    const DAMAGED: &str = "The file is incomplete or damaged.";
    const FOREIGN: &str = "It was made for a different kind of processor (such as ARM). Look for a version marked x86-64 or amd64.";
    // What they say or what they give, and the file.
    let all: Vec<(&str, &str, Vec<u8>)> = vec![
        ("good", "0", file(2, 3, start, &[one], plain)),
        ("moves", "85", file(3, 3, 0x800, &[[1, 0, 0, 4096, 4096]], plain)),
        ("dynamic", "It needs shared libraries for 32-bit programs, which AXIOM can't use yet.\ngave 126", file(2, 3, start, &[one, [3, 0xF00, 0x40_0F00, 19, 19]], plain)),
        ("image", "It was made for 32-bit computers. AXIOM opens 64-bit AppImages so far.", file(2, 3, start, &[one], |b| b[8..11].copy_from_slice(b"AI\x02"))),
        ("arm", FOREIGN, file(2, 40, start, &[one], plain)),
        ("x32", FOREIGN, file(2, 62, start, &[one], plain)),
        ("library", "This is a library that other programs use, not a program.", file(3, 3, 0, &[[1, 0, 0, 4096, 4096]], plain)),
        ("short", DAMAGED, file(2, 3, start, &[one], |b| b.truncate(60))),
        ("many", DAMAGED, file(2, 3, start, &[one], |b| b[44] = 200)),
        ("none", "126", file(2, 3, start, &[], plain)),
        ("width", DAMAGED, file(2, 3, start, &[one], |b| b[42] = 56)),
        ("headers", DAMAGED, file(2, 3, start, &[one], |b| b[28..32].fill(0xFF))),
        ("outside", DAMAGED, file(2, 3, start, &[[1, 0, 0x40_0000, 8192, 8192]], plain)),
        ("round", DAMAGED, file(2, 3, start, &[[1, 0xFFFF_F000, 0x40_0000, 4096, 4096]], plain)),
        ("shrinks", DAMAGED, file(2, 3, start, &[[1, 0, 0x40_0000, 4096, 100]], plain)),
        ("skewed", DAMAGED, file(2, 3, start, &[[1, 0, 0x40_0010, 100, 100]], plain)),
        ("top", DAMAGED, file(2, 3, start, &[one, [1, 0, 0xFFFF_D000, 0, 0x1000]], plain)),
        ("over", DAMAGED, file(2, 3, start, &[one, [1, 0, 0xFFFF_F000, 0, 0xFFFF_F000]], plain)),
        ("on-stack", "126", file(2, 3, start, &[one, [1, 0, 0xFFA0_0000, 0, 0x1000]], plain)),
        ("zero", "126", file(2, 3, 0x800, &[[1, 0, 0, 4096, 4096]], plain)),
        ("lost", "126", file(2, 3, 0xFFFF_F000, &[one], plain)),
        ("nowhere", "139", file(2, 3, 0x1000, &[one], plain)),
        ("stack", "139", file(2, 3, 0xFFFF_0000, &[one], plain)),
        ("mixed", "126", file64([3, 0xF00, 0x40_0F00, 0x40_0F00, 15, 15, 1], &[(0xF00, b"/programs/good")])), // A 64-bit program that names a 32-bit one as its loader.
        ("large", "0", file(2, 3, start, &[one, [1, 0, 0x50_0000, 0, 0xE000_0000]], plain)),
    ];
    let files: Vec<_> = all.iter().map(|(n, _, b)| { let p = temp(&format!("odd32-{n}")); fs::write(&p, b).unwrap(); (format!("/programs/{n}"), p) }).collect();
    let extra: Vec<(&str, &Path)> = files.iter().map(|(n, p)| (&n[..], p.as_path())).collect();
    let t = inside("odd32", &(all.iter().map(|(n, ..)| format!("echo = {n}\n/programs/{n}\necho gave $?\n")).collect::<String>() + "/programs/hello-linux\n"), &extra);
    for (_, p) in &files { let _ = fs::remove_file(p); }
    for (n, want, _) in &all {
        let said = t.split_once(&format!("= {n}\n")).unwrap_or_else(|| panic!("no {n}\n{t}")).1.split("\n= ").next().unwrap();
        if want.parse::<i32>().is_ok() { has(said, &[&format!("gave {want}")]); } else { has(said, &[want, "gave 126"]); }
    }
    has(&t, &["Hello from a Linux program!"]);
}

/// Not a test of its own: the next one runs it inside AXIOM. Each turn it throws away what is in `ds` and `es`, and looks for its own thread's memory.
#[test]
#[ignore = "runs inside AXIOM, started by programs_of_both_widths_take_turns"]
fn takes_turns() {
    thread_local! { static OWN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }
    let mut other = Command::new("/programs/attack32").arg("turns").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let (mut to, mut from) = (other.stdin.take().unwrap(), other.stdout.take().unwrap());
    for i in 0..1000u64 {
        OWN.set(i);
        unsafe { std::arch::asm!("mov ds, {n:x}", "mov es, {n:x}", n = in(reg) 0u64) };
        let mut b = [i as u8];
        to.write_all(&b).unwrap();
        from.read_exact(&mut b).unwrap();
        assert_eq!((b[0], OWN.get()), ((i as u8).wrapping_add(1), i));
    }
    drop(to);
    assert!(other.wait().unwrap().success());
    println!("a thousand turns");
}
#[test]
fn programs_of_both_widths_take_turns() {
    if !ready() { return; }
    let t = inside("turns", "/programs/turns --ignored --exact narrow::takes_turns --nocapture\n", &[("/programs/turns", &std::env::current_exe().unwrap()), ("/programs/attack32", Path::new(axiom_host::ATTACK32))]);
    has(&t, &["a thousand turns", "script finished with 0"]);
}
