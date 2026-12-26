//! Starts AXIOM in a virtual computer, without a window, and uses it.
use std::{fs, io::{BufRead, BufReader, Write}, os::unix::net::UnixStream, path::{Path, PathBuf}, process::{Child, Command, Stdio}, time::{Duration, Instant}};

fn temp(name: &str) -> PathBuf { std::env::temp_dir().join(format!("axiom-test-{}-{name}", std::process::id())) }
/// Without the virtual computer installed there is nothing to test with.
fn ready() -> bool {
    let ok = Command::new("qemu-system-x86_64").arg("--version").output().is_ok() && axiom_host::computer(Path::new("x")).is_ok();
    if !ok { eprintln!("SKIPPED: QEMU or its firmware isn't installed"); }
    ok
}
/// Waits for the virtual computer to turn itself off.
fn finish(mut c: Child, what: &str) {
    let fast = format!("{:?}", axiom_host::computer(Path::new("x")).unwrap()).contains("kvm");
    let end = Instant::now() + Duration::from_secs(if fast { 50 } else { 400 });
    while c.try_wait().unwrap().is_none() {
        if Instant::now() > end { let _ = c.kill(); let _ = c.wait(); panic!("AXIOM didn't finish: {what}"); }
        std::thread::sleep(Duration::from_millis(20));
    }
}
/// Runs a script inside AXIOM and returns everything it printed.
fn inside(name: &str, script: &str, extra: &[(&str, &Path)]) -> String {
    let (disk, sc, out) = (temp(&format!("{name}.img")), temp(&format!("{name}.sh")), temp(&format!("{name}.txt")));
    axiom_host::make_disk(&disk, extra).unwrap();
    fs::write(&sc, script).unwrap();
    let c = axiom_host::computer(&disk).unwrap().args(["-display", "none", "-monitor", "none", "-no-reboot", "-serial"]).arg(format!("file:{}", out.display())).arg("-fw_cfg").arg(format!("name=opt/axiom/script,file={}", sc.display())).stdin(Stdio::null()).spawn().unwrap();
    finish(c, name);
    let text = String::from_utf8_lossy(&fs::read(&out).unwrap()).replace('\r', "");
    for f in [disk, sc, out] { let _ = fs::remove_file(f); }
    let at = text.find("Starting AXIOM").unwrap_or_else(|| panic!("AXIOM didn't start:\n{text}"));
    text[at..].to_string()
}
fn has(text: &str, wanted: &[&str]) { for w in wanted { assert!(text.contains(w), "missing: {w}\n--- AXIOM printed ---\n{text}"); } }

#[test]
fn linux_windows_and_dos_programs_run() {
    if !ready() { return; }
    // The same DOS program in the other form DOS knows: an .exe with a header in front.
    let com = fs::read(Path::new(axiom_host::SYSTEM).join("programs/hello-dos.com")).unwrap();
    let size = com.len() + 32;
    let head: [u16; 16] = [0x5A4D, (size % 512) as u16, size.div_ceil(512) as u16, 0, 2, 0x100, 0xFFFF, 0xFFF0, 0xFFFE, 0, 0x100, 0xFFF0, 0x1C, 0, 0, 0];
    let exe = temp("packed.exe");
    fs::write(&exe, head.iter().flat_map(|w| w.to_le_bytes()).chain(com).collect::<Vec<u8>>()).unwrap();
    let t = inside("run", "/programs/hello-linux\necho code $?\n/programs/hello-windows.exe one 'two words'\necho code $?\necho Ada | /programs/hello-dos.com\necho code $?\necho Grace | /programs/packed.exe\necho exe code $?\n", &[("/programs/packed.exe", &exe)]);
    let _ = fs::remove_file(exe);
    has(&t, &["Hello from a Linux program!", "Four threads added 1 to 1,000,000: 500000500000", "{\"one\": 1, \"three\": 3, \"two\": 2}", "code 0",
        "Hello from a Windows program!", "hello-windows.exe one \"two words\"", "Four threads added 0 to 999 and got 499500.", "A file gave back \"kept in a file\", and deleting it worked.", "The billionth second was 2001-09-09 01:46, weekday 0.", "code 7",
        "Hello from a DOS program!", "Nice to meet you, Ada.", "Adding up 1 to 100 gives 5050.", "code 3", "Nice to meet you, Grace.", "exe code 3", "script finished with 0"]);
}

/// Unmodified programs from this computer have to print exactly what they print here.
#[test]
fn everyday_linux_programs_agree_with_this_computer() {
    if !ready() { return; }
    let bash = r#"a=(x y z); for i in "${!a[@]}"; do echo "$i=${a[i]}"; done; echo $((2**40)); printf "%05.2f\n" 3.14159; echo "${a[@]^^}"; while read x; do echo "got $x"; done < <(echo one; echo two)"#;
    let perl = r#"my %h=(a=>1,b=>2); print join(",", map {"$_=$h{$_}"} sort keys %h), "\n"; print 2**0.5, "\n"; print join(" ", sort { $a <=> $b } (10, 9, 100, 1)), "\n""#;
    let (mut script, mut extra, mut wanted) = (String::new(), vec![], vec![]);
    let quoted = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    for (from, at, flag, code) in [("/usr/bin/bash", "/programs/bash", "-c", bash), ("/usr/bin/perl", "/programs/perl", "-e", perl)] {
        if !Path::new(from).exists() { continue; }
        script += &format!("{at} {flag} {}\n", quoted(code));
        extra.push((at, Path::new(from)));
        wanted.push(Command::new(from).args([flag, code]).env("LC_ALL", "C").output().unwrap().stdout);
    }
    if let Some(b) = ["/usr/bin/busybox", "/bin/busybox"].into_iter().find(|b| Path::new(b).exists()) {
        for c in ["seq 1 100000 | md5sum", "seq 1 3000 | sort -r | gzip -c | gunzip -c | sha256sum", "awk 'BEGIN{for(i=0;i<5;i++)s+=i*1.5; print s}'"] {
            script += &format!("busybox sh -c {}\n", quoted(c));
            wanted.push(Command::new(b).args(["sh", "-c", c]).output().unwrap().stdout);
        }
    }
    let t = inside("agree", &script, &extra);
    for w in wanted { let w = String::from_utf8(w).unwrap(); assert!(!w.is_empty()); has(&t, &[&w]); }
}

#[test]
fn trouble_is_explained_and_stays_contained() {
    if !ready() { return; }
    let write = |n: &str, b: &[u8]| { let p = temp(n); fs::write(&p, b).unwrap(); p };
    // The first bytes are enough to tell these kinds of files apart.
    let mut arm = vec![0u8; 128];
    arm[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    (arm[16], arm[18]) = (2, 0xB7);
    let mut mac = vec![0u8; 128];
    mac[..8].copy_from_slice(&[0xCF, 0xFA, 0xED, 0xFE, 7, 0, 0, 1]);
    let mut old = vec![0u8; 512];
    old[..2].copy_from_slice(b"MZ");
    old[0x80..0x86].copy_from_slice(b"PE\0\0\x4C\x01");
    (old[0x3C], old[0x94], old[0x98], old[0x99]) = (0x80, 0xE0, 0x0B, 1);
    // A Linux program whose only instruction is one that isn't allowed (ud2), and a DOS
    // program that divides by zero.
    let mut bad = vec![0u8; 0x80];
    bad[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    (bad[16], bad[18], bad[20], bad[24], bad[26], bad[32], bad[52], bad[54], bad[56]) = (2, 62, 1, 0x78, 0x40, 64, 64, 56, 1);
    (bad[64], bad[68], bad[82], bad[90], bad[96], bad[104], bad[113]) = (1, 5, 0x40, 0x40, 0x80, 0x80, 0x10);
    bad[0x78..0x7A].copy_from_slice(&[0x0F, 0x0B]);
    let files = [write("arm", &arm), write("mac", &mac), write("old", &old), write("bad", &bad), write("div", &[0x31, 0xDB, 0xF7, 0xF3])];
    let t = inside("trouble", "/programs/arm\n/programs/mac\n/programs/old.exe\n/programs/div.com\n/programs/nothing-here\n/programs/bad\necho bad gave $?\n/programs/hello-linux\n",
        &[("/programs/arm", &files[0]), ("/programs/mac", &files[1]), ("/programs/old.exe", &files[2]), ("/programs/bad", &files[3]), ("/programs/div.com", &files[4])]);
    for f in files { let _ = fs::remove_file(f); }
    has(&t, &["different kind of processor", "macOS programs are planned for a later version", "32-bit Windows", "divided by zero", "there's no program or command with that name", "AXIOM and your other programs are fine", "bad gave 132", "Hello from a Linux program!"]);
}

/// Not a test of its own: the next test runs this inside AXIOM. Every step hands AXIOM an address
/// or a size that reaches into, or wraps around to, the kernel's half of memory, or a file number
/// too large to be one.
#[test]
#[ignore = "runs inside AXIOM, started by a_hostile_program_cannot_reach_the_kernel"]
fn attack() {
    if !Path::new("/axiom/winrun").exists() { return; }
    unsafe extern "C" { fn syscall(n: i64, ...) -> i64; }
    macro_rules! call { ($n:expr $(, $a:expr)*) => { unsafe { syscall($n $(, $a as u64)*) } } }
    const KERNEL: u64 = 0xFFFF_FFFF_8000_0000;
    const NOWHERE: u64 = 1 << 60; // not an address at all; the processor itself objects
    // New processes that want their number written all over the kernel's own instructions.
    for at in (KERNEL..KERNEL + (1 << 20)).step_by(128) {
        let mut pid: i64 = 56;
        unsafe { std::arch::asm!("syscall", "test eax, eax", "jnz 2f", "mov eax, 60", "xor edi, edi", "syscall", "2:",
            inout("rax") pid, inout("rdi") 0x0100_4111u64 => _, in("rsi") 0u64, in("rdx") 0u64, in("r10") at, in("r8") 0u64, out("rcx") _, out("r11") _) };
        assert!(pid > 0);
        call!(61, pid, 0, 0, 0);
    }
    // A new process whose own data would be nowhere.
    let p = call!(56, 0x80011, 0, 0, 0, NOWHERE);
    if p == 0 { call!(60, 0); }
    assert!(p < 0);
    // A process that wants its signals delivered nowhere, and sends itself one.
    let p = call!(57);
    if p == 0 {
        let action = [NOWHERE, 0x0400_0000, 0, 0];
        call!(13, 10, action.as_ptr(), 0, 8);
        let me = call!(39);
        call!(62, me, 10);
        call!(60, 0);
    }
    let mut status = 0i32;
    call!(61, p, &raw mut status, 0, 0);
    assert_eq!(status & 127, 11);
    // Memory that grows by a size that wraps around, and a heap that ends inside the kernel.
    let page = || call!(9, 0, 8192, 3, 0x22, -1i64, 0);
    let m = page();
    assert!(call!(25, m, 4096, KERNEL, 1) < 0 && call!(25, m, KERNEL, 4096, 1) < 0);
    assert!((call!(12, KERNEL) as u64) < KERNEL);
    // A file written at a position that wraps around.
    let f = fs::File::create("/tmp/attack").unwrap();
    assert!(call!(18, std::os::fd::AsRawFd::as_raw_fd(&f), c"12345678".as_ptr(), 8, -1i64) < 0);
    // A file number with bits above the 32 that count. It means the same file as without them.
    let fd = std::os::fd::AsRawFd::as_raw_fd(&f) as u64;
    let far = fd | 1u64 << 32;
    for on in [0i64, 1] { assert_eq!(call!(72, far, 2, on), 0); assert_eq!((call!(72, fd, 1), call!(72, far, 1)), (on, on)); }
    assert!(call!(72, 1u64 << 32 | 1000, 1) < 0); // not open
    // Waiting for input into memory, and for room to send memory, that another thread gives back.
    for sending in [false, true] {
        let (mut from, mut to) = std::io::pipe().unwrap();
        let (m, fd) = (page(), if sending { std::os::fd::AsRawFd::as_raw_fd(&to) } else { std::os::fd::AsRawFd::as_raw_fd(&from) });
        if sending { call!(72, fd, 4, 0x800); while call!(1, fd, m, 4096) > 0 {} call!(72, fd, 4, 0); }
        let waiting = std::thread::spawn(move || call!(if sending { 1 } else { 0 }, fd, m, 4096));
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(call!(11, m, 8192), 0);
        if sending { std::io::Read::read_exact(&mut from, &mut [0; 8192]).unwrap(); } else { to.write_all(b"hello").unwrap(); }
        assert!(waiting.join().unwrap() < 0);
    }
    println!("every attack was refused");
}

#[test]
fn a_hostile_program_cannot_reach_the_kernel() {
    if !ready() { return; }
    // Two damaged programs: one so large that it would cover the kernel once moved into place,
    // and one whose first instruction is nowhere.
    let program = |kind: u8, entry: u64, parts: &[(u64, u64)]| {
        let mut b = vec![0u8; 4096];
        b[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        (b[16], b[18], b[20], b[32], b[52], b[54], b[56]) = (kind, 62, 1, 64, 64, 56, parts.len() as u8);
        b[24..32].copy_from_slice(&entry.to_le_bytes());
        for (i, (at, size)) in parts.iter().enumerate() {
            let p = 64 + i * 56;
            (b[p], b[p + 4]) = (1, 7);
            b[p + 16..p + 24].copy_from_slice(&at.to_le_bytes());
            b[p + 40..p + 48].copy_from_slice(&size.to_le_bytes());
        }
        b
    };
    let (wide, lost) = (temp("wide"), temp("lost"));
    fs::write(&wide, program(3, 0x100, &[(0, 4096), (0x7000_0000_0000, 4096)])).unwrap();
    fs::write(&lost, program(2, 1 << 60, &[(0x40_0000, 4096)])).unwrap();
    let t = inside("attack", "/programs/wide\necho wide gave $?\n/programs/lost\necho lost gave $?\n/programs/attack --ignored --exact attack --nocapture\n/programs/hello-linux\n",
        &[("/programs/wide", &wide), ("/programs/lost", &lost), ("/programs/attack", &std::env::current_exe().unwrap())]);
    for f in [wide, lost] { let _ = fs::remove_file(f); }
    has(&t, &["wide gave 126", "lost gave 126", "every attack was refused", "Hello from a Linux program"]);
}

/// The virtual computer's remote control: mouse in, pictures out.
struct Remote { to: UnixStream, from: BufReader<UnixStream>, shot: PathBuf, end: Instant }
impl Remote {
    fn wait(&self, what: &str) { assert!(Instant::now() < self.end, "too slow: {what}"); std::thread::sleep(Duration::from_millis(30)); }
    fn say(&mut self, m: &str) {
        // It may already have turned off; anything waiting for a picture then runs out of time.
        if writeln!(self.to, "{m}").is_err() { return; }
        loop { let mut l = String::new(); if self.from.read_line(&mut l).unwrap_or(0) == 0 || l.contains("\"return\"") { return; } assert!(!l.contains("\"error\""), "{l}"); }
    }
    fn events(&mut self, e: &str) { self.say(&format!("{{\"execute\":\"input-send-event\",\"arguments\":{{\"events\":[{e}]}}}}")); std::thread::sleep(Duration::from_millis(50)); }
    fn click(&mut self, x: u32, y: u32, times: u32) {
        self.events(&format!("{{\"type\":\"abs\",\"data\":{{\"axis\":\"x\",\"value\":{}}}}},{{\"type\":\"abs\",\"data\":{{\"axis\":\"y\",\"value\":{}}}}}", x * 32767 / 1279, y * 32767 / 799));
        for i in 0..times * 2 { self.events(&format!("{{\"type\":\"btn\",\"data\":{{\"down\":{},\"button\":\"left\"}}}}", i % 2 == 0)); }
    }
    /// The colour of one spot on the 1280 by 800 screen.
    fn colour(&mut self, x: usize, y: usize) -> [u8; 3] {
        let _ = fs::remove_file(&self.shot);
        self.say(&format!("{{\"execute\":\"screendump\",\"arguments\":{{\"filename\":\"{}\"}}}}", self.shot.display()));
        loop {
            let b = fs::read(&self.shot).unwrap_or_default();
            if b.len() > 1280 * 800 * 3 { let i = b.len() - 1280 * 800 * 3 + (y * 1280 + x) * 3; return [b[i], b[i + 1], b[i + 2]]; }
            self.wait("a picture of the screen");
        }
    }
}

/// Uses the desktop with the mouse: opens a Windows program, draws in it, turns AXIOM off.
#[test]
fn the_desktop_can_be_used_with_a_mouse() {
    if !ready() { return; }
    let (disk, sock, shot, out) = (temp("desk.img"), temp("desk.sock"), temp("desk.ppm"), temp("desk.txt"));
    // Only the built-in programs, so that everything is where this test expects it.
    let mut files = axiom_host::image::Files::new();
    axiom_host::image::add_tree(&mut files, Path::new(axiom_host::SYSTEM), "").unwrap();
    fs::write(&disk, axiom_host::image::build(&files).unwrap()).unwrap();
    let c = axiom_host::computer(&disk).unwrap().args(["-display", "none", "-monitor", "none", "-no-reboot", "-serial"]).arg(format!("file:{}", out.display())).arg("-qmp").arg(format!("unix:{},server=on,wait=off", sock.display())).stdin(Stdio::null()).spawn().unwrap();
    let end = Instant::now() + Duration::from_secs(40);
    let to = loop { if let Ok(s) = UnixStream::connect(&sock) { break s; } assert!(Instant::now() < end); std::thread::sleep(Duration::from_millis(30)); };
    let mut r = Remote { from: BufReader::new(to.try_clone().unwrap()), to, shot: shot.clone(), end };
    r.from.read_line(&mut String::new()).unwrap();
    r.say("{\"execute\":\"qmp_capabilities\"}");
    while !fs::read_to_string(&out).unwrap_or_default().contains("kernel ready") { r.wait("starting"); }
    // The blue menu button in the corner.
    while r.colour(14, 776)[2] < 200 { r.wait("the desktop"); }
    r.click(380, 210, 2); // clicker.exe, the first in the list
    while r.colour(600, 440) != [255; 3] { r.wait("the Windows program's window"); }
    r.click(600, 440, 1);
    while r.colour(606, 432) == [255; 3] { r.wait("a dot where the mouse clicked"); }
    r.click(58, 776, 1);
    std::thread::sleep(Duration::from_millis(200));
    r.click(75, 720, 1);
    finish(c, "turning off from the menu");
    let t = fs::read_to_string(&out).unwrap_or_default();
    assert!(!t.contains("panic") && !t.contains("crash"), "{t}");
    for f in [disk, sock, shot, out] { let _ = fs::remove_file(f); }
}
