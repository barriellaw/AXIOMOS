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
        ["deaf"] => { window("Deaf"); loop { std::thread::sleep(Duration::from_secs(1)); } }
        ["share", file] => {
            let f = fs::OpenOptions::new().read(true).write(true).open(file).unwrap();
            assert!(syscall(9, [0, 4096, 3, 1, f.as_raw_fd() as u64, 0]) > 0, "mmap");
            println!("shared");
        }
        ["fill", to] => {
            let (mut n, b) = (0, vec![7u8; 1 << 20]);
            for k in [1 << 20, 1 << 16] { while fs::write(format!("{to}/{n}"), &b[..k]).is_ok() { n += 1; } }
            message("Stuck", "filled");
        }
        _ => panic!("stuck answer FILE, stuck deaf, stuck share FILE or stuck fill FOLDER"),
    }
}
