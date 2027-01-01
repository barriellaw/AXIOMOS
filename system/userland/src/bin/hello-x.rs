//! A small X11 program that speaks the protocol without any library, for the tests. `hello-x` opens a blue window, says
//! `shown`, and says `closed` when it is closed. `hello-x --check` only sees whether the display server answers, and
//! `hello-x --garbage` sends it ten million random bytes. `hello-x --speed` says how long a large picture takes.
//! `--copy TEXT` copies and ends, `--paste` prints what is copied. `--forget TEXT` copies, says that it has nothing any more and stays, and `--silent`
//! copies and never says what: both then wait until AXIOM's clipboard is empty.
//! `--family` opens a window that a program started by one it starts tries to draw in and to read, as browsers do. Its number is in `/tmp/window` then, until
//! that file is gone, for `--stranger`, which tries the same, and `--liar`, whose name looks as if that one had started it.
//! `--asks NAME` opens a large window with that name and writes into `/home/NAME` what it hears. At O it asks for a file through `zenity`, at S the same through a shell, at D
//! twice at once, and at E it asks and ends a second and a half later. At M it takes memory until AXIOM closes it, and at Q it ends with an error of its own.
//! `--fits` opens a window larger than any screen here and writes into `/home/fits` each size it is told and each click. At S it asks for a small one, at L for one a little larger, at G for the large one again, and at K it
//! says that it needs 1000 by 750, and asks for more.
//! `--forward NAME MS` opens a window with that name and asks every so many milliseconds to lie above all others. With `box` behind it, it also asks for a file.
use std::{io::{ErrorKind, Read, Write}, os::unix::net::UnixStream, time::{Duration, Instant}};

const PLACE: &str = "/tmp/.X11-unix/X0";
const HELLO: [u8; 12] = [b'l', 0, 11, 0, 0, 0, 0, 0, 0, 0, 0, 0];
fn connect() -> UnixStream {
    // The server may have been started a moment ago.
    let start = Instant::now();
    loop { match UnixStream::connect(PLACE) { Ok(s) => return s, Err(e) if start.elapsed() > Duration::from_secs(20) => { eprintln!("hello-x: no display server: {e}"); std::process::exit(1) } Err(_) => std::thread::sleep(Duration::from_millis(50)) } }
}
fn u32at(b: &[u8], i: usize) -> u32 { u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) }
/// Says hello. Gives the first number for this program's own things, and the root window.
fn greet(s: &mut UnixStream) -> (u32, u32) {
    s.write_all(&HELLO).unwrap();
    let mut h = [0; 8];
    s.read_exact(&mut h).unwrap();
    let mut b = vec![0; u16::from_le_bytes([h[6], h[7]]) as usize * 4];
    s.read_exact(&mut b).unwrap();
    assert_eq!(h[0], 1, "refused: {}", String::from_utf8_lossy(&b));
    let vendor = (u16::from_le_bytes([b[16], b[17]]) as usize).next_multiple_of(4);
    (u32at(&b, 4), u32at(&b, 32 + vendor + b[21] as usize * 8))
}
fn request(op: u8, d: u8, words: &[u32], text: &[u8]) -> Vec<u8> {
    let mut v = vec![op, d, 0, 0];
    v.extend(words.iter().flat_map(|w| w.to_le_bytes()));
    v.extend(text);
    v.resize(v.len().next_multiple_of(4), 0);
    let n = (v.len() / 4) as u16;
    v[2..4].copy_from_slice(&n.to_le_bytes());
    v
}
fn heard(s: &mut UnixStream) -> [u8; 32] { let mut e = [0; 32]; if s.read_exact(&mut e).is_err() { eprintln!("hello-x: the display server closed the connection"); std::process::exit(1); } e }
fn atom(s: &mut UnixStream, name: &str) -> u32 { s.write_all(&request(16, 0, &[name.len() as u32], name.as_bytes())).unwrap(); u32at(&heard(s), 8) }

fn main() {
    let a = std::env::args().nth(1).unwrap_or_default();
    if a == "--liar" {
        let family = std::fs::read_to_string("/tmp/window").unwrap().split(' ').nth(1).unwrap().to_string();
        let name = std::ffi::CString::new(format!("a) S {family} (")).unwrap();
        assert!(name.as_bytes().len() < 16);
        userland::syscall(157, [15, name.as_ptr() as u64, 0, 0, 0, 0]);
    }
    // Without a window.
    if a == "--falls" { unsafe { std::ptr::null_mut::<u8>().write_volatile(1) } }
    let mut s = connect();
    if a == "--garbage" { return garbage(); }
    let (base, root) = greet(&mut s);
    if a == "--check" { s.write_all(&request(43, 0, &[], &[])).unwrap(); assert_eq!(heard(&mut s)[0], 1); println!("server alive"); return; }
    if a == "--key" {
        // The first sign on the key beside the L, before any key was typed.
        s.write_all(&request(101, 0, &[47 | 1 << 8], &[])).unwrap();
        let mut signs = vec![0; u32at(&heard(&mut s), 4) as usize * 4];
        s.read_exact(&mut signs).unwrap();
        return println!("beside the L: {:x}", u32at(&signs, 0));
    }
    let (window, gc) = (base + 1, base + 2);
    if matches!(&a[..], "--copy" | "--forget" | "--silent") { return copy(&mut s, window, root, &a, &std::env::args().nth(2).unwrap_or_default()); }
    if a == "--paste" { return paste(&mut s, window, root); }
    if a == "--family" { return family(&mut s, window, root); }
    if a == "--stranger" || a == "--liar" { return helps(&mut s, base, root, &a[2..], std::fs::read_to_string("/tmp/window").unwrap().split(' ').next().unwrap().parse().unwrap()); }
    if a == "--child" { return helps(&mut s, base, root, &a[2..], std::env::args().nth(2).unwrap().parse().unwrap()); }
    if a == "--asks" { return asks(&mut s, window, root); }
    if a == "--fits" { return fits(&mut s, window, root); }
    if a == "--forward" { return forward(&mut s, window, root); }
    if a == "--speed" { return speed(&mut s, window, gc, root); }
    let (protocols, delete) = (atom(&mut s, "WM_PROTOCOLS"), atom(&mut s, "WM_DELETE_WINDOW"));
    // 300 by 200, white until it is drawn on, and it wants to know when it can be seen.
    s.write_all(&request(1, 0, &[window, root, 0, 200 << 16 | 300, 1 << 16, 0, 2 | 1 << 11, 0xFFFFFF, 1 << 15], &[])).unwrap();
    s.write_all(&request(18, 0, &[window, 39, 31, 8, 5], b"Hello")).unwrap();
    s.write_all(&request(18, 0, &[window, protocols, 4, 32, 1, delete], &[])).unwrap();
    s.write_all(&request(55, 0, &[gc, window, 4, 0x2060C0], &[])).unwrap();
    s.write_all(&request(8, 0, &[window], &[])).unwrap();
    let mut shown = false;
    loop {
        let e = heard(&mut s);
        match e[0] & 127 {
            0 => { eprintln!("hello-x: error {} for request {}", e[1], e[10]); std::process::exit(1); }
            12 => { s.write_all(&request(70, 0, &[window, gc, 0, 200 << 16 | 300], &[])).unwrap(); if !std::mem::replace(&mut shown, true) { println!("shown"); } }
            33 if u32at(&e, 8) == protocols && u32at(&e, 12) == delete => { println!("closed"); return; }
            _ => {}
        }
    }
}

fn forward(s: &mut UnixStream, window: u32, root: u32) {
    let (name, every) = (std::env::args().nth(2).unwrap(), std::env::args().nth(3).unwrap().parse().unwrap());
    s.write_all(&request(1, 0, &[window, root, 0, 200 << 16 | 300, 1 << 16, 0, 2, 0x204080], &[])).unwrap();
    s.write_all(&request(18, 0, &[window, 39, 31, 8, name.len() as u32], name.as_bytes())).unwrap();
    s.write_all(&request(8, 0, &[window], &[])).unwrap();
    s.set_read_timeout(Some(Duration::from_millis(every))).unwrap();
    let mut asks = std::env::args().nth(4).is_some();
    loop {
        // What it hears is of no use here, but has to be taken. 0: the server is gone.
        match s.read(&mut [0; 4096]) { Ok(0) => return, Ok(_) => continue, Err(_) => s.write_all(&request(12, 0, &[window, 1 << 6, 0], &[])).unwrap() }
        // Only now is its window there for sure, to which the box belongs.
        if std::mem::take(&mut asks) { std::process::Command::new("/axiom/file-box").arg("--file-selection").spawn().unwrap(); }
    }
}
fn fits(s: &mut UnixStream, window: u32, root: u32) {
    let out = std::fs::OpenOptions::new().append(true).create(true).open("/home/fits").unwrap();
    let say = |t: String| (&out).write_all(t.as_bytes()).unwrap();
    // Keys, buttons, and what becomes of the window.
    s.write_all(&request(1, 0, &[window, root, 0, 1000 << 16 | 1500, 1 << 16, 0, 2 | 1 << 11, 0x204080, 5 | 1 << 17], &[])).unwrap();
    s.write_all(&request(18, 0, &[window, 39, 31, 8, 4], b"fits")).unwrap();
    s.write_all(&request(8, 0, &[window], &[])).unwrap();
    let size = |w: u32, h: u32| request(12, 0, &[window, 12, w, h], &[]);
    loop {
        let e = heard(s);
        match e[0] & 127 {
            2 => match e[1] {
                39 => s.write_all(&size(300, 200)).unwrap(),
                42 => s.write_all(&size(1500, 1000)).unwrap(),
                46 => s.write_all(&size(340, 240)).unwrap(),
                45 => {
                    let mut hints = vec![window, 40, 41, 32, 18, 16, 0, 0, 0, 0, 1000, 750];
                    hints.resize(5 + 18, 0);
                    s.write_all(&request(18, 0, &hints, &[])).unwrap();
                    s.write_all(&size(1100, 900)).unwrap();
                }
                _ => {}
            },
            4 => say(format!("click {} {}\n", u32at(&e, 24) & 0xFFFF, u32at(&e, 24) >> 16)),
            22 => say(format!("size {} {}\n", u32at(&e, 20) & 0xFFFF, u32at(&e, 20) >> 16)),
            0 => { say(format!("error {} for request {}\n", e[1], e[10])); std::process::exit(1) }
            _ => {}
        }
    }
}
fn asks(s: &mut UnixStream, window: u32, root: u32) {
    let name = std::env::args().nth(2).unwrap();
    let out = std::fs::OpenOptions::new().append(true).create(true).open(format!("/home/{name}")).unwrap();
    let (protocols, delete) = (atom(s, "WM_PROTOCOLS"), atom(s, "WM_DELETE_WINDOW"));
    // Keys, buttons, the wheel and the pointer.
    s.write_all(&request(1, 0, &[window, root, 0, 600 << 16 | 900, 1 << 16, 0, 2 | 1 << 11, 0x204080, 5 | 1 << 6], &[])).unwrap();
    s.write_all(&request(18, 0, &[window, 39, 31, 8, name.len() as u32], name.as_bytes())).unwrap();
    s.write_all(&request(18, 0, &[window, protocols, 4, 32, 1, delete], &[])).unwrap();
    s.write_all(&request(8, 0, &[window], &[])).unwrap();
    let start = |program: &str, args: &[&str]| std::process::Command::new(program).args(args).stdout(out.try_clone().unwrap()).stderr(out.try_clone().unwrap()).spawn().unwrap();
    let zenity = || start("zenity", &["--file-selection", "--filename=/home/d/letter.txt"]);
    let say = |t: String| (&out).write_all(t.as_bytes()).unwrap();
    loop {
        let e = heard(s);
        match e[0] & 127 {
            2 => match e[1] {
                32 => { let mut c = zenity(); std::thread::spawn(move || c.wait()); }
                39 => { let mut c = start("busybox", &["sh", "-c", "zenity --file-selection; echo and its shell"]); std::thread::spawn(move || c.wait()); }
                // Both at once: one of them has to be told that there is a box already.
                40 => { let (mut a, mut b) = (zenity(), zenity()); let out = out.try_clone().unwrap(); std::thread::spawn(move || { let mut codes = [a.wait(), b.wait()].map(|s| s.unwrap().code().unwrap()); codes.sort(); (&out).write_all(format!("two boxes: {codes:?}\n").as_bytes()).unwrap(); }); }
                26 => { zenity(); std::thread::sleep(Duration::from_millis(1500)); std::process::exit(0); }
                58 => loop { std::mem::forget(std::hint::black_box(vec![1u8; 1 << 20])); },
                24 => std::process::exit(3),
                // F, with time to go to another window before it happens.
                41 => { std::thread::spawn(|| { std::thread::sleep(Duration::from_millis(2500)); unsafe { std::ptr::null_mut::<u8>().write_volatile(1) } }); }
                // N: an app goes on while its box is there, and may open another window.
                57 => {
                    let mut c = zenity(); std::thread::spawn(move || c.wait());
                    std::thread::sleep(Duration::from_millis(1500));
                    s.write_all(&request(1, 0, &[window + 9, root, 0, 200 << 16 | 300, 1 << 16, 0, 2, 0x802040], &[])).unwrap();
                    s.write_all(&request(18, 0, &[window + 9, 39, 31, 8, 3], b"new")).unwrap();
                    s.write_all(&request(8, 0, &[window + 9], &[])).unwrap();
                }
                // T: a program that becomes `zenity`. G: one that was gone before it could ask.
                28 => { let mut c = start("busybox", &["sh", "-c", "exec zenity --file-selection"]); std::thread::spawn(move || c.wait()); }
                42 => { start("busybox", &["sh", "-c", "(sleep 1; exec zenity --file-selection) &"]).wait().unwrap(); }
                // C: another one with a window of its own. W: a program that opens one while its box is there, and asks again.
                54 => { let mut c = start(&std::env::args().next().unwrap(), &["--asks", "child"]); std::thread::spawn(move || c.wait()); }
                25 => { let mut c = start("/t/waits", &["pick", "0", "/home", "", "", "0", "window"]); std::thread::spawn(move || c.wait()); }
                // R: whoever is left alone comes to this program, but was started by none that is still there.
                27 => { userland::syscall(157, [36, 1, 0, 0, 0, 0]); start("busybox", &["sh", "-c", "(sleep 1; busybox sh -c 'zenity --file-selection; echo left alone') &"]).wait().unwrap(); }
                k => say(format!("key {k}\n")),
            },
            4 => say(format!("button {}\n", e[1])),
            6 => say("moved\n".into()),
            33 if u32at(&e, 8) == protocols && u32at(&e, 12) == delete => say("asked to close\n".into()),
            _ => {}
        }
    }
}
fn family(s: &mut UnixStream, window: u32, root: u32) {
    s.write_all(&request(1, 0, &[window, root, 0, 50 << 16 | 50, 1 << 16, 0, 0], &[])).unwrap();
    s.write_all(&request(43, 0, &[], &[])).unwrap();
    heard(s);
    let me = std::env::args().next().unwrap();
    // The shell has something to do afterwards, so it doesn't become the program itself.
    std::process::Command::new("/bin/sh").arg("-c").arg(format!("{me} --child {window}; echo and its shell")).status().unwrap();
    std::fs::write("/tmp/window.new", format!("{window} {}", std::process::id())).unwrap();
    std::fs::rename("/tmp/window.new", "/tmp/window").unwrap();
    while std::fs::exists("/tmp/window").unwrap() { std::thread::sleep(Duration::from_millis(20)); }
}
/// The errors that drawing in a window and reading from it get, 0 for none.
fn helps(s: &mut UnixStream, base: u32, root: u32, who: &str, window: u32) {
    let (own, gc) = (base + 1, base + 2);
    s.write_all(&request(1, 0, &[own, root, 0, 50 << 16 | 50, 1 << 16, 0, 0], &[])).unwrap();
    s.write_all(&request(55, 0, &[gc, own, 0], &[])).unwrap();
    let mut tried = |r: Vec<u8>| {
        s.write_all(&r).unwrap();
        s.write_all(&request(43, 0, &[], &[])).unwrap();
        let mut wrong = 0;
        // The question's answer says no kind of picture, and one of a picture does.
        loop { let e = heard(s); let mut more = vec![0; if e[0] == 1 { u32at(&e, 4) as usize * 4 } else { 0 }]; s.read_exact(&mut more).unwrap(); match e[0] { 0 => wrong = e[1], 1 if more.is_empty() => return wrong, _ => {} } }
    };
    println!("{who}: draws {}, reads {}", tried(request(70, 0, &[window, gc, 0, 5 << 16 | 5], &[])), tried(request(73, 2, &[window, 0, 5 << 16 | 5, !0], &[])));
}
fn copy(s: &mut UnixStream, window: u32, root: u32, how: &str, text: &str) {
    let [clip, targets, utf8] = ["CLIPBOARD", "TARGETS", "UTF8_STRING"].map(|n| atom(s, n));
    s.write_all(&request(1, 0, &[window, root, 0, 10 << 16 | 10, 1 << 16, 0, 0], &[])).unwrap();
    s.write_all(&request(22, 0, &[window, clip, 0], &[])).unwrap();
    while how != "--silent" {
        let e = heard(s);
        if e[0] & 127 != 30 { eprintln!("hello-x: heard {} instead of a question", e[0]); std::process::exit(1); }
        let [time, _, asks, name, form, place] = [4, 8, 12, 16, 20, 24].map(|i| u32at(&e, i));
        if form == targets { s.write_all(&request(18, 0, &[asks, place, 4, 32, 1, utf8], &[])).unwrap(); }
        if form == utf8 { s.write_all(&request(18, 0, &[asks, place, utf8, 8, text.len() as u32], text.as_bytes())).unwrap(); }
        s.write_all(&request(25, 0, &[asks, 0, 31, time, asks, name, form, if form == targets || form == utf8 { place } else { 0 }, 0, 0], &[])).unwrap();
        if form == utf8 { break; }
    }
    // The answer to this comes when all that was heard.
    let there = |s: &mut UnixStream| { s.write_all(&request(43, 0, &[], &[])).unwrap(); while heard(s)[0] != 1 {} };
    there(s);
    if how == "--copy" { return println!("copied"); }
    if how == "--forget" { s.write_all(&request(22, 0, &[0, clip, 0], &[])).unwrap(); there(s); }
    // From here on nothing happens that the server could wake up for.
    let start = Instant::now();
    println!("first: {}", userland::clip_get().unwrap().0);
    while !userland::clip_get().unwrap().0.is_empty() { if start.elapsed() > Duration::from_secs(20) { return println!("still there"); } std::thread::sleep(Duration::from_millis(50)); }
    println!("gone after {} s", start.elapsed().as_secs());
}
fn paste(s: &mut UnixStream, window: u32, root: u32) {
    let [clip, utf8, place] = ["CLIPBOARD", "UTF8_STRING", "PLACE"].map(|n| atom(s, n));
    s.write_all(&request(1, 0, &[window, root, 0, 10 << 16 | 10, 1 << 16, 0, 0], &[])).unwrap();
    s.write_all(&request(24, 0, &[window, clip, utf8, place, 0], &[])).unwrap();
    let e = heard(s);
    if e[0] & 127 != 31 || u32at(&e, 20) != place { return println!("nothing to paste"); }
    s.write_all(&request(20, 0, &[window, place, 0, 0, 1 << 20], &[])).unwrap();
    let h = heard(s);
    let mut b = vec![0; u32at(&h, 4) as usize * 4];
    s.read_exact(&mut b).unwrap();
    println!("pasted: {}", String::from_utf8_lossy(&b[..u32at(&h, 16) as usize]));
}

/// A picture of 1024 by 768, again and again. The second question is answered only once the first picture was handed on.
fn speed(s: &mut UnixStream, window: u32, gc: u32, root: u32) {
    let ask = |s: &mut UnixStream| { s.write_all(&request(43, 0, &[], &[])).unwrap(); while heard(s)[0] != 1 {} };
    s.write_all(&request(1, 0, &[window, root, 0, 768 << 16 | 1024, 1 << 16, 0, 0], &[])).unwrap();
    s.write_all(&request(55, 0, &[gc, window, 0], &[])).unwrap();
    s.write_all(&request(8, 0, &[window], &[])).unwrap();
    ask(s);
    let mut times = vec![];
    for i in 0..30u8 {
        let strips: Vec<u8> = (0..24).flat_map(|y| request(72, 2, &[window, gc, 32 << 16 | 1024, (y * 32) << 16, 24 << 8], &vec![i * 8; 1024 * 32 * 4])).collect();
        let start = Instant::now();
        s.write_all(&strips).unwrap();
        ask(s);
        ask(s);
        times.push(start.elapsed());
    }
    times.sort();
    println!("a picture of 1024 by 768: {:?} as a rule, {:?} at most", times[15], times[29]);
}

fn garbage() {
    let (mut x, mut left, mut turn, mut answers) = (0x9E37_79B9_7F4A_7C15u64, 10_000_000usize, 0u32, vec![0; 1 << 16]);
    while left > 0 {
        let mut s = connect();
        // Every other time it is let in first, so that the bytes are taken for requests.
        if turn % 2 == 1 { greet(&mut s); }
        turn += 1;
        s.set_nonblocking(true).unwrap();
        let mut most = 1_000_000.min(left);
        'one: while most > 0 {
            let mut b: Vec<u8> = (0..512).flat_map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x.to_le_bytes() }).take(most).collect();
            // And of those, every other time they are requests of XInput with nonsense in them, which chance alone hardly makes.
            if turn % 4 == 0 { for r in b.chunks_exact_mut(64) { (r[0], r[1], r[2], r[3]) = (129, r[1] % 64, 16, 0); } }
            let (mut at, mut stuck) = (0, 0);
            while at < b.len() {
                match s.write(&b[at..]) {
                    Ok(n) => { (at, stuck) = (at + n, 0); (left, most) = (left - n, most - n); }
                    // It may be waiting for its answers to be read.
                    Err(e) if e.kind() == ErrorKind::WouldBlock && stuck < 2000 => { stuck += 1; match s.read(&mut answers) { Ok(0) => break 'one, Ok(_) => stuck = 0, Err(_) => std::thread::sleep(Duration::from_millis(1)) } }
                    Err(_) => break 'one,
                }
            }
        }
    }
    println!("sent after {turn} connections");
}
