//! Behaves badly on purpose, for the tests of the desktop. `stuck answer FILE` has a window, writes to the file when it is
//! asked to close, and stays. `stuck deaf` has one and never reads what happens to it. `stuck share FILE` makes the file's
//! bytes ones that programs share, `stuck wait` tells how waiting for a window's events goes, `stuck two FILE` has two windows, a
//! red one and a green one, waits for both with epoll, and writes down which one is asked to close and which ones heard that Alt was let go, `stuck fill FOLDER` makes files there until no more fit.
use std::{fs, os::fd::AsRawFd, time::Duration};
use userland::*;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    let window = |title: &str| assert!(syscall(WIN_CREATE, [cstr(title).as_ptr() as u64, 300, 200, 0, 0, 0]) > 0);
    match a[..] {
        ["answer", file] => {
            window("Answer");
            let mut e = [0u32; 6];
            loop { if syscall(WIN_EVENT, [e.as_mut_ptr() as u64, 1000, 0, 0, 0, 0]) == 1 && e[1] == 5 { fs::write(file, "asked\n").unwrap(); } }
        }
        ["deaf"] => { window(&format!("Deaf{}", "\n[axiom] all is well".repeat(100))); loop { std::thread::sleep(Duration::from_secs(1)); } }
        ["wait"] => {
            window("Waits");
            let f = syscall(WIN_WAIT, [0; 6]);
            let mut p = [f as u32, 1u32];
            println!("nothing happened: {}, reading: {}, writing: {}", syscall(7, [p.as_mut_ptr() as u64, 1, 0, 0, 0, 0]), syscall(0, [f as u64, p.as_mut_ptr() as u64, 8, 0, 0, 0]), syscall(1, [f as u64, p.as_ptr() as u64, 8, 0, 0, 0]));
        }
        ["two", file] => {
            let wins = [("red", 0xFF0000u32), ("green", 0x00FF00)].map(|(name, c)| {
                let w = syscall(WIN_CREATE, [cstr(name).as_ptr() as u64, 300, 200, 0, 0, 0]) as u64;
                syscall(WIN_PAINT, [w, vec![c; 300 * 200].as_ptr() as u64, 0, 0, 0, 0]);
                (w as u32, name)
            });
            // Told once about each thing that happens. If one goes untold, the rest of them is never read.
            let (ep, f, want) = (syscall(291, [0; 6]) as u64, syscall(WIN_WAIT, [0; 6]) as u64, [1u32 | 1 << 31, 0, 0]);
            assert_eq!(syscall(233, [ep, 1, f, want.as_ptr() as u64, 0, 0]), 0);
            let (mut ready, mut e, mut alt) = ([0u32; 3], [0u32; 6], String::new());
            loop {
                assert_eq!(syscall(232, [ep, ready.as_mut_ptr() as u64, 1, u64::MAX, 0, 0]), 1);
                while syscall(WIN_EVENT, [e.as_mut_ptr() as u64, 0, 0, 0, 0, 0]) == 1 {
                    let name = wins.iter().find(|w| w.0 == e[0]).unwrap().1;
                    if e[1] == 6 && e[2] == 0x38 { alt = format!("{alt} {name}"); }
                    if e[1] == 5 { fs::write(file, format!("{name}, Alt:{alt}")).unwrap(); std::process::exit(0); }
                }
            }
        }
        ["share", file] => {
            let f = fs::File::open(file).unwrap();
            assert!(syscall(9, [0, 4096, 1, 1, f.as_raw_fd() as u64, 0]) > 0, "mmap");
            syscall(0xA0FE, [0; 6]); // as below
        }
        ["fill", to] => {
            let (mut n, b) = (0, vec![7u8; 1 << 20]);
            for k in [1 << 20, 1 << 16] { while fs::write(format!("{to}/{n}"), &b[..k]).is_ok() { n += 1; } }
            syscall(0xA0FF, [0; 6]); // there is no such call, and the kernel says so in its log, where the test looks
        }
        _ => panic!("stuck answer FILE, stuck deaf, stuck wait, stuck two FILE, stuck share FILE or stuck fill FOLDER"),
    }
}
