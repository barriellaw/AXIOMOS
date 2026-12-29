//! A service for the tests, which does what its first word says, well or badly. Also the clients that ask services, politely or not.
use std::{fs, io::{Read, Write}, net::Shutdown, os::{fd::FromRawFd, unix::net::{UnixListener, UnixStream}}, process::{Command, exit}, thread::sleep, time::Duration};
use userland::syscall;

fn call(n: u64, a: &[u64]) -> i64 { let mut all = [0; 6]; all[..a.len()].copy_from_slice(a); syscall(n, all) }
fn stay() -> ! { loop { sleep(Duration::from_secs(1000)); } }
/// How often this was asked for the same file before.
fn before(file: &str) -> usize {
    let n = fs::read(file).map_or(0, |b| b.len());
    fs::OpenOptions::new().create(true).append(true).open(file).unwrap().write_all(b"x").unwrap();
    n
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(|a| &a[..]).collect();
    match words[..] {
        ["fails", n, file] => { let k = before(file); if k < n.parse().unwrap() { println!("try {k}"); exit(1); } println!("it stays now"); stay() }
        ["ends", n] => exit(n.parse().unwrap()),
        ["stays"] => stay(),
        // A system call that there isn't: the kernel's log says so, which can be seen from outside.
        ["calls", n] => { call(n.parse().unwrap(), &[]); }
        // Takes all the memory there is, again and again. In between it leaves room to start a program and stops every one it can: a service that was
        // only just started is still a copy of the watcher then, and stays one. Reading into memory brings it in, or says that there is none.
        ["hogs"] => {
            let total = fs::read_to_string("/proc/meminfo").unwrap().split_whitespace().nth(1).unwrap().parse::<u64>().unwrap() << 10;
            let (all, near) = ([total, 24 << 20].map(|n| (call(9, &[0, n, 3, 0x4022, u64::MAX, 0]) as u64, n)), 24 << 20);
            let zero = call(2, &[c"/dev/zero".as_ptr() as u64, 0]) as u64;
            for a in (0..all[1].1).step_by(2 << 20) { call(0, &[zero, all[1].0 + a, 1]); }
            for round in 0u64.. {
                // Not the first time: what this needs of its own must be there before.
                for (at, n) in all { if round == 0 { break; } let mut done = 0; for size in [1 << 20, 4096] { while done + size <= n && call(0, &[zero, at + done, size]) == size as i64 { done += size; } } }
                if round == 1 { call(1, &[4, c"ready\n".as_ptr() as u64, 6]); }
                if round == 30 { call(998, &[]); }
                sleep(Duration::from_millis(60));
                call(28, &[all[1].0, near, 4]);
                let start = std::time::Instant::now();
                while start.elapsed() < Duration::from_millis(60) { call(62, &[u64::MAX, 19]); }
            }
        }
        // Leaves 20 MB for some seconds: the kernel can still add a program to its list then, and finds no room for what is in it. The watcher is ended at
        // the start of that. Nothing here asks for memory after it was filled.
        ["starves", secs] => {
            let free = || { let mut b = [0u64; 14]; call(99, &[b.as_mut_ptr() as u64]); (b[4], b[5]) };
            let watcher = fs::read_dir("/proc").unwrap().flatten().filter_map(|e| e.file_name().into_string().ok()).find(|n| fs::read(format!("/proc/{n}/cmdline")).is_ok_and(|c| c.starts_with(b"/axiom/services\0watch"))).unwrap().parse::<u64>().unwrap();
            let secs: u64 = secs.parse().unwrap();
            let (total, near) = (free().0, 64 << 20);
            let (all, close, zero) = (call(9, &[0, total, 3, 0x4022, u64::MAX, 0]) as u64, call(9, &[0, near, 3, 0x4022, u64::MAX, 0]) as u64, call(2, &[c"/dev/zero".as_ptr() as u64, 0]) as u64);
            for a in (0..near).step_by(2 << 20) { call(0, &[zero, close + a, 1]); }
            let (mut far, mut done) = (0, 0);
            while free().1 > 27 << 20 && call(0, &[zero, all + far, 1 << 20]) > 0 { far += 1 << 20; }
            let mut keep = || while free().1 > 20 << 20 && done < near { call(0, &[zero, close + done, 4096]); done += 4096; };
            keep();
            call(997, &[]);
            call(62, &[watcher, 9]);
            let start = std::time::Instant::now();
            while start.elapsed() < Duration::from_secs(secs) { keep(); sleep(Duration::from_millis(2)); }
            call(996, &[]);
        }
        // Signal 15 does nothing to it.
        ["deaf"] => { let ignore = [1u64, 0, 0, 0]; call(13, &[15, ignore.as_ptr() as u64, 0, 8]); println!("deaf"); stay() }
        // The first time it leaves a child behind, which goes on.
        ["child", file] => { if before(file) == 0 { Command::new(std::env::current_exe().unwrap()).args(["stays", "left-behind"]).spawn().unwrap(); exit(1); } stay() }
        ["stays", _] => stay(),
        // Programs whose command line has these words in it: how many there are, or signal 9 or 15 for them.
        [what @ ("counts" | "kills" | "stops"), words] => {
            let own = std::process::id().to_string();
            let found: Vec<u64> = fs::read_dir("/proc").unwrap().flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| *n != own)
                .filter(|n| fs::read(format!("/proc/{n}/cmdline")).is_ok_and(|c| String::from_utf8_lossy(&c).replace('\0', " ").contains(words))).filter_map(|n| n.parse().ok()).collect();
            if what != "counts" { for p in &found { call(62, &[*p, if what == "kills" { 9 } else { 15 }]); } }
            println!("{}", found.len());
        }
        ["slow", ms] => { sleep(Duration::from_millis(ms.parse().unwrap())); let mut f = unsafe { fs::File::from_raw_fd(4) }; f.write_all(b"ready\n").unwrap(); println!("ready now"); stay() }
        ["answers"] => {
            let l = unsafe { UnixListener::from_raw_fd(3) };
            let own = std::env::var("LISTEN_PID") == Ok(std::process::id().to_string());
            for c in l.incoming() { let _ = writeln!(c.unwrap(), "hello from {}, {} {own}", std::env::var("LISTEN_FDNAMES").unwrap(), std::env::var("LISTEN_FDS").unwrap()); }
        }
        ["looks"] => {
            let mut mask = 9u64;
            call(14, &[0, 0, &raw mut mask as u64, 8]);
            let how = |n: u64| { let mut a = [9u64; 4]; call(13, &[n, 0, a.as_mut_ptr() as u64, 8]); a[0] };
            // Rust ignores signal 13 before this runs, so what it was is asked in a program that doesn't.
            println!("terminal {}, mask {mask:x}, signal 15: {}, files {} {}", call(2, &[c"/dev/tty".as_ptr() as u64, 2]), how(15), call(72, &[3, 1]), call(72, &[4, 1]));
            println!("session {}, group {}", call(124, &[0]) == call(39, &[]), call(111, &[]) == call(39, &[]));
            println!("in {}", std::env::current_dir().unwrap().display());
            let mut env: Vec<String> = std::env::vars().map(|(k, v)| format!("{k}={v}")).collect();
            env.sort();
            println!("knows {}", env.join(" "));
            eprintln!("\x1b[31mred\x1b[0m");
            stay()
        }
        // In the watcher's place: does what a file says instead.
        ["watch", ..] => match fs::read_to_string("/t/watch").unwrap_or_default().trim() { "deaf" => { let ignore = [1u64, 0, 0, 0]; call(13, &[15, ignore.as_ptr() as u64, 0, 8]); stay() } _ => exit(3) },
        // Writes a file when it is asked to end.
        ["lastword", file, kb] => {
            let (mask, mut b) = (1u64 << 14, [0u8; 128]);
            call(14, &[0, &raw const mask as u64, 0, 8]);
            let f = call(289, &[u64::MAX, &raw const mask as u64, 8, 0]);
            call(0, &[f as u64, b.as_mut_ptr() as u64, 128]);
            fs::write(file, vec![b'w'; kb.parse::<usize>().unwrap() << 10]).unwrap();
        }
        ["fills", kb] => { for i in 0..kb.parse::<usize>().unwrap() { println!("{i:01023}"); } stay() }
        ["chatters"] => loop { println!("{}", "on and on ".repeat(100)); },
        ["asks", path, ref what @ ..] => {
            let mut s = UnixStream::connect(path).unwrap();
            for w in what.iter() { writeln!(s, "{w}").unwrap(); }
            let mut t = String::new();
            s.read_to_string(&mut t).unwrap();
            print!("{t}");
        }
        ["floods", path] => { let mut s = UnixStream::connect(path).unwrap(); let r = (0..1000).try_for_each(|_| s.write_all(&[b'x'; 1000])); let mut t = String::new(); let _ = (s.shutdown(Shutdown::Write), s.read_to_string(&mut t)); println!("flood: {} {t:?}", r.is_ok()); }
        // A hundred who say nothing, and one who asks and never reads. They stay.
        ["crowds", path] => { let mut a = vec![]; for _ in 0..100 { if let Ok(s) = UnixStream::connect(path) { a.push(s); } } if let Ok(mut s) = UnixStream::connect(path) { let _ = s.write_all(b"list\n"); a.push(s); } std::thread::sleep(std::time::Duration::from_millis(400));
            let gone = a.iter().filter(|s| { let _ = s.set_nonblocking(true); matches!((&**s).read(&mut [0; 4096]), Ok(0)) }).count();
            println!("{} came, most were let go: {}", a.len(), gone >= 80);
            stay()
        }
        _ => { eprintln!("serves: what?"); exit(2) }
    }
}
