//! Asks Windows for memory when there is a limit on it. For the tests: an address that can't be written is worse than none.
#![no_std]
#![no_main]
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetStdHandle(n: u32) -> usize;
    fn WriteFile(h: usize, p: *const u8, n: u32, done: *mut u32, o: usize) -> i32;
    fn ExitProcess(c: u32) -> !;
    fn GetLastError() -> u32;
    fn VirtualAlloc(a: usize, n: usize, t: u32, p: u32) -> usize;
    fn VirtualFree(a: usize, n: usize, t: u32) -> i32;
}

#[unsafe(no_mangle)]
extern "system" fn start() -> ! {
    unsafe {
        let say = |t: &str| { let mut n = 0; WriteFile(GetStdHandle(-11i32 as u32), t.as_ptr(), t.len() as u32, &mut n, 0); };
        const MB: usize = 1 << 20;
        let tell = |name: &str, a: usize| {
            say(name);
            if a == 0 { say(if GetLastError() == 8 { ": no, not enough memory\n" } else { ": no, for another reason\n" }); return; }
            (a as *mut u8).write_volatile(1);
            say(": yes, and it can be written\n");
        };
        let kept = VirtualAlloc(0, 300 * MB, 0x2000, 4);
        say(if kept != 0 { "300 MB set aside: yes\n" } else { "300 MB set aside: no\n" });
        tell("4 MB of it", VirtualAlloc(kept, 4 * MB, 0x1000, 4));
        tell("200 MB of it", VirtualAlloc(kept + 8 * MB, 200 * MB, 0x1000, 4));
        tell("200 MB at once", VirtualAlloc(0, 200 * MB, 0x3000, 4));
        tell("more than there can be", VirtualAlloc(0, usize::MAX, 0x3000, 4));
        tell("a little less", VirtualAlloc(0, usize::MAX - 4094, 0x3000, 4));
        let new = VirtualAlloc(0, 8 * MB, 0x3000, 4);
        tell("8 MB at once", new);
        say(if VirtualFree(new, 0, 0x8000) != 0 { "given back\n" } else { "not given back\n" });
        ExitProcess(0)
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { unsafe { ExitProcess(99) } }
