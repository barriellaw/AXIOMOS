//! Asks Windows for random numbers in the ways programs do, also where there is no memory for them. For the tests: a program that hears
//! "yes" believes that its key was made.
#![no_std]
#![no_main]
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetStdHandle(n: u32) -> usize;
    fn WriteFile(h: usize, p: *const u8, n: u32, done: *mut u32, o: usize) -> i32;
    fn ExitProcess(c: u32) -> !;
}
#[link(name = "bcrypt", kind = "raw-dylib")]
unsafe extern "system" { fn BCryptGenRandom(h: usize, b: *mut u8, n: u32, f: u32) -> i32; }
#[link(name = "bcryptprimitives", kind = "raw-dylib")]
unsafe extern "system" { fn ProcessPrng(b: *mut u8, n: usize) -> i32; }
#[link(name = "advapi32", kind = "raw-dylib")]
unsafe extern "system" { fn SystemFunction036(b: *mut u8, n: u32) -> u8; }
#[link(name = "msvcrt", kind = "raw-dylib")]
unsafe extern "C" { fn rand_s(p: *mut u32) -> i32; }

#[unsafe(no_mangle)]
extern "system" fn start() -> ! {
    unsafe {
        let say = |t: &str| { let mut n = 0; WriteFile(GetStdHandle(-11i32 as u32), t.as_ptr(), t.len() as u32, &mut n, 0); };
        let (mut b, mut n) = ([[0u8; 16]; 3], 0u32);
        let all = BCryptGenRandom(0, b[0].as_mut_ptr(), 16, 2) == 0 && ProcessPrng(b[1].as_mut_ptr(), 16) != 0 && SystemFunction036(b[2].as_mut_ptr(), 16) != 0 && rand_s(&mut n) == 0;
        say(if all && b[0] != [0; 16] && b[0] != b[1] && b[1] != b[2] { "random numbers: they came\n" } else { "random numbers: they didn't come\n" });
        let nowhere = 1usize << 60;
        for (name, yes) in [("BCryptGenRandom", BCryptGenRandom(0, nowhere as *mut u8, 16, 2) == 0), ("ProcessPrng", ProcessPrng(nowhere as *mut u8, 16) != 0),
            ("SystemFunction036", SystemFunction036(nowhere as *mut u8, 16) != 0), ("rand_s", rand_s(nowhere as *mut u32) == 0)] {
            say(name);
            say(if yes { " said yes without giving any\n" } else { " said no\n" });
        }
        ExitProcess(0)
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { unsafe { ExitProcess(99) } }
