//! The calls of 32-bit programs: `int 0x80` with the numbers of Linux for the i386 (08). Any program can make them, a 64-bit one too. Nothing is done here:
//! each number stands for a call that `sys` has, and goes through the program's filters first as every other.
use crate::{arch::Frame, filter, sys::{self, Said}};

/// Only the lower halves of the registers belong to the call. In a 64-bit program the upper ones can hold anything.
pub fn syscall(f: &mut Frame) {
    let a = [f.rbx, f.rcx, f.rdx, f.rsi, f.rdi, f.rbp].map(|r| r as u32 as u64);
    let n = f.rax as u32;
    sys::made(f, Said { n: n as u64, processor: filter::OLDER }, same(n), a);
}
/// The 64-bit number of a call that means the same and whose structures look the same. One with a number that can be below 0 and isn't read as 32 bits, or
/// with an address inside a structure, doesn't belong here.
fn same(n: u32) -> Option<u64> {
    Some(match n {
        1 => 60,    // exit
        3 => 0,     // read
        4 => 1,     // write
        5 => 2,     // open
        6 => 3,     // close
        20 => 39,   // getpid
        45 => 12,   // brk
        91 => 11,   // munmap
        125 => 10,  // mprotect
        220 => 217, // getdents64
        252 => 231, // exit_group
        258 => 218, // set_tid_address
        295 => 257, // openat
        355 => 318, // getrandom
        _ => return None,
    })
}
