//! A 32-bit Linux program. What it says has to be the same on Linux and in AXIOM.
#![no_std]
#![no_main]
use linux32::{Start, call, say, text};

static WORDS: [u8; 32] = *b"read through ds, written with es";
static mut COPY: [u8; 32] = [0; 32];

#[unsafe(no_mangle)]
fn program(from: &Start) -> i32 {
    say!("Hello from a 32-bit Linux program!");
    for i in 1..from.count() { say!("word {i}: {}", from.word(i)); }
    say!("the stack begins at a multiple of 16: {}", from.0 as u32 % 16 == 0);
    say!("a part of the table is {:?} bytes, a page {:?}, a second {:?} ticks", from.value(4), from.value(6), from.value(17));
    say!("the processor is called {:?}", from.value(15).map(text));
    // Key 3 is where the table of its parts lies, key 5 how many there are, key 9 where it begins.
    let (table, parts) = (from.value(3).unwrap(), from.value(5).unwrap());
    let code = (0..parts).map(|i| unsafe { core::ptr::read((table + i * 32) as *const [u32; 8]) }).find(|p| p[0] == 1 && p[6] & 1 != 0).unwrap();
    let begin = from.value(9).unwrap();
    say!("it begins inside its code: {}", (code[2]..code[2] + code[5]).contains(&begin));
    say!("some chance to begin with: {}", unsafe { *(from.value(25).unwrap() as *const [u8; 16]) } != [0; 16]);
    // `movsb` reads through one selector and writes through another.
    unsafe { core::arch::asm!("xchg esi, eax", "rep movsb", "xchg esi, eax", inout("eax") WORDS.as_ptr() => _, inout("edi") &raw mut COPY => _, inout("ecx") 32 => _) }
    say!("{}", core::str::from_utf8(unsafe { &*(&raw const COPY) }).unwrap());

    let me = call!(20);
    say!("a number of its own: {}, and its thread has the same: {}", me > 0, call!(258, &raw mut COPY) == me);
    let mut b = [0u8; 1024];
    for (by, f) in [("open", call!(5, c"/proc/self/exe".as_ptr(), 0, 0)), ("openat", call!(295, -100i32, c"/proc/self/exe".as_ptr(), 0, 0))] {
        say!("{by}: {}, read {}, {:?}, close {}, again {}", f > 2, call!(3, f, b.as_mut_ptr(), 20), &b[..5], call!(6, f), call!(6, f));
    }
    say!("no such file: {}", call!(5, c"/nowhere/x".as_ptr(), 0, 0));
    let f = call!(5, c"/".as_ptr(), 0o200000, 0);
    say!("names in a folder: {}", call!(220, f, b.as_mut_ptr(), 1024) > 24);
    let (mut one, mut two) = ([0u8; 16], [0u8; 16]);
    say!("chance: {} {}, twice the same: {}", call!(355, one.as_mut_ptr(), 16, 0), call!(355, two.as_mut_ptr(), 16, 0), one == two);

    // More memory, all of it written and read, and less again.
    let old = call!(45, 0) as u32;
    let new = (old + 4095 & !4095) + (1 << 20);
    say!("a megabyte more: {}", call!(45, new) as u32 == new);
    let at = |i: u32| (new - (1 << 20) + i * 4096) as *mut u32;
    for i in 0..256 { unsafe { at(i).write_volatile(i * 7) } }
    say!("all there: {}", (0..256).all(|i| unsafe { at(i).read_volatile() } == i * 7));
    say!("only to be read: {}, writing into it: {}", call!(125, at(1), 4096, 1), call!(3, call!(5, c"/proc/self/exe".as_ptr(), 0, 0), at(1), 4));
    say!("given back: {}, using it: {}", call!(91, at(2), 4096), call!(4, 1, at(2), 4));
    say!("as before: {}", call!(45, old) as u32 == old);
    7
}
