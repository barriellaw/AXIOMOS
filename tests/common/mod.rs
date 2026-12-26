//! What the test files share: starting AXIOM, running scripts in it, and using its desktop.
#![allow(dead_code)] // each test file uses its own part of this
use std::{fs, io::{BufRead, BufReader, Write}, os::unix::net::UnixStream, path::{Path, PathBuf}, process::{Child, Command, Stdio}, time::{Duration, Instant}};

pub fn temp(name: &str) -> PathBuf { std::env::temp_dir().join(format!("axiom-test-{}-{name}", std::process::id())) }
/// Something a test needs is missing. Fine at home; with AXIOM_NO_SKIP=1 nothing may go unchecked.
pub fn skip(why: &str) {
    if std::env::var("AXIOM_NO_SKIP").is_ok_and(|v| v == "1") { panic!("{why} and AXIOM_NO_SKIP is set"); }
    eprintln!("SKIPPED: {why}");
}
/// Without the virtual computer installed there is nothing to test with.
pub fn ready() -> bool {
    let ok = Command::new("qemu-system-x86_64").arg("--version").output().is_ok() && axiom_host::computer(Path::new("x")).is_ok();
    if !ok { skip("QEMU or OVMF is missing"); }
    ok
}
/// How long one start of AXIOM may take. Without KVM everything is many times slower.
pub fn limit() -> Duration {
    let fast = format!("{:?}", axiom_host::computer(Path::new("x")).unwrap()).contains("kvm");
    Duration::from_secs(if fast { 50 } else { 400 })
}
/// Waits for the virtual computer to turn itself off. False: it was still going and was stopped.
pub fn ended(c: &mut Child, time: Duration) -> bool {
    let end = Instant::now() + time;
    while c.try_wait().unwrap().is_none() {
        if Instant::now() > end { let _ = c.kill(); let _ = c.wait(); return false; }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}
pub fn finish(mut c: Child, what: &str, time: Duration, out: &Path) {
    if !ended(&mut c, time) { panic!("AXIOM didn't finish: {what}\n--- AXIOM printed ---\n{}", String::from_utf8_lossy(&fs::read(out).unwrap_or_default())); }
}
/// Runs a script inside AXIOM and returns everything it printed.
pub fn inside(name: &str, script: &str, extra: &[(&str, &Path)]) -> String {
    let (text, done) = attempt(name, script, extra, limit());
    assert!(done, "AXIOM didn't finish: {name}\n--- AXIOM printed ---\n{text}");
    text
}
/// The same, but a script that never ends gives back what there was, and false.
pub fn attempt(name: &str, script: &str, extra: &[(&str, &Path)], time: Duration) -> (String, bool) {
    let (disk, sc, out) = (temp(&format!("{name}.img")), temp(&format!("{name}.sh")), temp(&format!("{name}.txt")));
    axiom_host::make_disk(&disk, extra).unwrap();
    fs::write(&sc, script).unwrap();
    let mut c = axiom_host::scripted(&disk, &sc).unwrap().arg("-serial").arg(format!("file:{}", out.display())).stdin(Stdio::null()).spawn().unwrap();
    let done = ended(&mut c, time);
    let text = String::from_utf8_lossy(&fs::read(&out).unwrap()).replace('\r', "");
    for f in [disk, sc, out] { let _ = fs::remove_file(f); }
    let at = text.find("Starting AXIOM").unwrap_or_else(|| panic!("AXIOM didn't start:\n{text}"));
    (text[at..].to_string(), done)
}
pub fn has(text: &str, wanted: &[&str]) { for w in wanted { assert!(text.contains(w), "missing: {w}\n--- AXIOM printed ---\n{text}"); } }

/// The virtual computer's remote control: mouse in, pictures out.
pub struct Remote { pub to: UnixStream, pub from: BufReader<UnixStream>, pub shot: PathBuf, pub end: Instant }
impl Remote {
    pub fn wait(&self, what: &str) { assert!(Instant::now() < self.end, "too slow: {what}"); std::thread::sleep(Duration::from_millis(30)); }
    pub fn say(&mut self, m: &str) {
        // It may already have turned off; anything waiting for a picture then runs out of time.
        if writeln!(self.to, "{m}").is_err() { return; }
        loop { let mut l = String::new(); if self.from.read_line(&mut l).unwrap_or(0) == 0 || l.contains("\"return\"") { return; } assert!(!l.contains("\"error\""), "{l}"); }
    }
    pub fn events(&mut self, e: &str) { self.say(&format!("{{\"execute\":\"input-send-event\",\"arguments\":{{\"events\":[{e}]}}}}")); std::thread::sleep(Duration::from_millis(50)); }
    pub fn click(&mut self, x: u32, y: u32, times: u32) {
        self.events(&format!("{{\"type\":\"abs\",\"data\":{{\"axis\":\"x\",\"value\":{}}}}},{{\"type\":\"abs\",\"data\":{{\"axis\":\"y\",\"value\":{}}}}}", x * 32767 / 1279, y * 32767 / 799));
        for i in 0..times * 2 { self.events(&format!("{{\"type\":\"btn\",\"data\":{{\"down\":{},\"button\":\"left\"}}}}", i % 2 == 0)); }
    }
    /// The colour of one spot on the 1280 by 800 screen.
    pub fn colour(&mut self, x: usize, y: usize) -> [u8; 3] {
        let _ = fs::remove_file(&self.shot);
        self.say(&format!("{{\"execute\":\"screendump\",\"arguments\":{{\"filename\":\"{}\"}}}}", self.shot.display()));
        loop {
            let b = fs::read(&self.shot).unwrap_or_default();
            if b.len() > 1280 * 800 * 3 { let i = b.len() - 1280 * 800 * 3 + (y * 1280 + x) * 3; return [b[i], b[i + 1], b[i + 2]]; }
            self.wait("a picture of the screen");
        }
    }
}
