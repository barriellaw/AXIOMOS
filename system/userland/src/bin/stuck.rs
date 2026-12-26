//! Behaves badly on purpose, for the tests of the desktop. `stuck answer FILE` has a window, writes to the file when it is
//! asked to close, and stays. `stuck deaf` has one and never reads what happens to it. `stuck share FILE` makes the file's
//! bytes ones that programs share, `stuck fill FOLDER` makes files there until no more fit.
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
        _ => panic!("stuck answer FILE, stuck deaf, stuck share FILE or stuck fill FOLDER"),
    }
}
