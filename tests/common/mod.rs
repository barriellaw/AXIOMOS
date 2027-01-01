//! What the test files share: starting AXIOM, running scripts in it, and using its desktop.
#![allow(dead_code)] // each test file uses its own part of this
use axiom_host::line::{Line, Silence};
use std::{collections::{BTreeMap, BTreeSet}, fs, io::{BufRead, BufReader, Write}, os::unix::net::UnixStream, path::{Path, PathBuf}, process::{Child, Command, Stdio}, time::{Duration, Instant}};

pub mod signer;
pub mod tls;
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
/// Whether QEMU has a network of its own. Without one, AXIOM has none either.
pub fn online() -> bool { let ok = axiom_host::has_network(); if !ok { skip("This QEMU was built without its own network"); } ok }
/// Whether the virtual computer runs on this one's own processor. Without that it takes about eight times as long.
pub fn fast() -> bool { format!("{:?}", axiom_host::computer(Path::new("x")).unwrap()).contains("kvm") }
/// How long one start of AXIOM may take. Without KVM everything is many times slower.
pub fn limit() -> Duration {
    // `again.sh` keeps all processors busy when it is asked to, and says so.
    Duration::from_secs(if fast() { 50 } else { 400 }) * if std::env::var_os("AXIOM_BUSY").is_some() { 4 } else { 1 }
}
/// The same computer with its CD plugged in as a USB stick.
pub fn as_stick(made: &Command) -> Command {
    let args: Vec<String> = made.get_args().flat_map(|a| {
        let a = a.to_str().unwrap();
        if !a.starts_with("media=cdrom") { return vec![a.to_string()]; }
        [&a.replace("media=cdrom", "if=none,id=stick")[..], "-device", "qemu-xhci", "-device", "usb-storage,drive=stick,removable=on"].map(String::from).to_vec()
    }).collect();
    assert!(args.iter().any(|a| a.starts_with("usb-storage")), "{args:?}");
    let mut c = Command::new(made.get_program());
    c.args(args);
    c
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
    inside_with(name, script, extra, None)
}
/// The same with a save disk.
pub fn inside_with(name: &str, script: &str, extra: &[(&str, &Path)], data: Option<&Path>) -> String {
    let (text, done) = attempt(name, script, extra, data, limit());
    assert!(done, "AXIOM didn't finish: {name}\n--- AXIOM printed ---\n{text}");
    text
}
/// The same, but a script that never ends gives back what there was, and false.
pub fn attempt(name: &str, script: &str, extra: &[(&str, &Path)], data: Option<&Path>, time: Duration) -> (String, bool) { attempt_on(axiom_host::Net::Closed, name, script, extra, data, time) }
pub fn attempt_on(net: axiom_host::Net, name: &str, script: &str, extra: &[(&str, &Path)], data: Option<&Path>, time: Duration) -> (String, bool) { attempt_with(net, name, script, extra, data, time, &[]) }
/// The same, with more to say to QEMU.
pub fn attempt_with(net: axiom_host::Net, name: &str, script: &str, extra: &[(&str, &Path)], data: Option<&Path>, time: Duration, more: &[&str]) -> (String, bool) {
    let (disk, sc, out) = (temp(&format!("{name}.img")), temp(&format!("{name}.sh")), temp(&format!("{name}.txt")));
    axiom_host::make_disk(&disk, extra).unwrap();
    fs::write(&sc, script).unwrap();
    let mut c = axiom_host::scripted_on(net, &disk, &sc, data).unwrap().args(more).arg("-serial").arg(format!("file:{}", out.display())).stdin(Stdio::null()).spawn().unwrap();
    let done = ended(&mut c, time);
    let text = String::from_utf8_lossy(&fs::read(&out).unwrap()).replace('\r', "");
    for f in [disk, sc, out] { let _ = fs::remove_file(f); }
    let at = text.find("Starting AXIOM").unwrap_or_else(|| panic!("AXIOM didn't start:\n{text}"));
    missing(name, &text[at..]);
    (text[at..].to_string(), done)
}
pub fn has(text: &str, wanted: &[&str]) { for w in wanted { assert!(text.contains(w), "missing: {w}\n--- AXIOM printed ---\n{text}\n{}", axiom_host::symbol::explain(text)); } }

/// The virtual computer's remote control: mouse in, pictures out.
pub struct Remote {
    pub to: UnixStream, pub from: BufReader<UnixStream>, pub shot: PathBuf, pub end: Instant, pub line: Option<Line>,
    /// Sends what it is told to and asks nothing: for a test of what AXIOM makes of input while it is busy.
    pub blind: bool,
    /// How the titles of windows begin that never finish with their events, or print all the time. Nobody waits for them.
    pub but: Vec<String>,
    size: (i64, i64), pressed: Option<(Instant, u32, u32)>, /** The last click, and what was there before and after it. */ last: String,
    /** AXIOM may be gone after what is done next. */ pub ends: bool, /** What AXIOM had taken in when it was last asked, while nothing has been sent since. With a thousand programs a question takes it a third of a second. */ known: Option<Took>,
}
/// What AXIOM has taken in since it started.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Took { pub moves: u64, pub downs: u64, pub ups: u64, pub wheels: u64, pub keys: u64, pub lost: u64, pub x: i64, pub y: i64 }
fn took(l: &str) -> Option<Took> {
    let w: Vec<_> = l.split(' ').collect();
    let n = |i: usize| w.get(i)?.parse().ok();
    Some(Took { moves: n(1)?, downs: n(3)?, ups: n(5)?, wheels: n(7)?, keys: n(9)?, lost: n(11)?, x: w.get(13)?.parse().ok()?, y: w.get(14)?.parse().ok()? })
}
/// How long AXIOM may take over one thing before that is a failure.
pub fn patience() -> Duration { (limit() / 5).max(Duration::from_secs(10)) }
/// Two presses at one place within this time are a double click.
const DOUBLE: Duration = Duration::from_millis(460);
impl Remote {
    pub fn new(to: UnixStream, shot: PathBuf, end: Instant, line: Option<Line>) -> Remote {
        let mut r = Remote { from: BufReader::new(to.try_clone().unwrap()), to, shot, end, line, blind: false, but: vec![], size: (1280, 800), pressed: None, last: String::new(), ends: false, known: None };
        r.from.read_line(&mut String::new()).unwrap();
        r.say("{\"execute\":\"qmp_capabilities\"}");
        r
    }
    pub fn wait(&mut self, what: &str) { assert!(Instant::now() < self.end, "too slow: {what}"); std::thread::sleep(Duration::from_millis(30)); }
    /// Asks for something and gives back the answer.
    pub fn say(&mut self, m: &str) -> String {
        if m.contains("system_reset") { self.loads(); }
        // It may already have turned off; anything waiting for a picture then runs out of time.
        if writeln!(self.to, "{m}").is_err() { return String::new(); }
        loop { let mut l = String::new(); if self.from.read_line(&mut l).unwrap_or(0) == 0 || l.contains("\"return\"") { return l; } if l.contains("VM not running") { return String::new(); } assert!(!l.contains("\"error\""), "{l}"); }
    }
    fn send(&mut self, e: &str) { self.known = None; self.say(&format!("{{\"execute\":\"input-send-event\",\"arguments\":{{\"events\":[{e}]}}}}")); }
    /// Events that nobody waits for. AXIOM gets a moment for them.
    pub fn events(&mut self, e: &str) { self.send(e); std::thread::sleep(Duration::from_millis(50)); }

    /// Lets time pass, for what neither AXIOM nor its screen can tell.
    pub fn pass(&mut self, ms: u64, _why: &str) { std::thread::sleep(Duration::from_millis(ms)); }

    // ---- What AXIOM says itself (101) ----

    /// Waits until the AXIOM that has just started can be asked.
    pub fn begun(&mut self) {
        let Some(l) = &mut self.line else { return };
        l.begun(self.end.saturating_duration_since(Instant::now())).unwrap_or_else(|e| panic!("AXIOM never said that it can be asked: {e:?}"));
        let s = self.ask("screen").expect("AXIOM is gone");
        let mut n = s[0].split(' ').map_while(|n| n.parse().ok());
        self.size = (n.next().unwrap(), n.next().unwrap());
        (self.pressed, self.known, self.ends) = (None, None, false);
    }
    /// AXIOM's loader has its turn: what would be asked now counts as typed there.
    pub fn loads(&mut self) { self.known = None; if let Some(l) = &mut self.line { l.restarts(); } }
    /// None: it can't be asked, because it isn't there yet, has turned off or starts anew.
    pub fn ask(&mut self, what: &str) -> Option<Vec<String>> {
        if self.blind { return None; }
        let l = self.line.as_mut().filter(|l| l.up())?;
        match l.ask(what, patience()) {
            Ok(a) => Some(a),
            Err(Silence::Slow) => panic!("AXIOM doesn't answer ({what}). {}", self.last),
            Err(_) => None,
        }
    }
    pub fn took(&mut self) -> Option<Took> { let a = self.ask("took")?; Some(took(&a[0]).unwrap_or_else(|| panic!("that makes no sense: {a:?}"))) }
    /// Waits until AXIOM has taken something in. False: it can't be asked any more.
    fn until(&mut self, what: &str, ok: impl Fn(&Took) -> bool) -> bool {
        let end = Instant::now() + patience();
        loop {
            let Some(t) = self.took() else { return false };
            if ok(&t) { self.known = Some(t); return true; }
            assert!(Instant::now() < end, "{what} never reached AXIOM (took: {t:?}). {}", self.last);
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    /// Sends events, and waits until AXIOM has taken them. Without a line there is only time to go by.
    fn give(&mut self, e: &str, what: &str, ok: impl Fn(&Took, &Took) -> bool) {
        let Some(old) = self.before() else { return self.events(e) };
        self.send(e);
        self.until(what, |t| ok(&old, t));
    }
    fn before(&mut self) -> Option<Took> { if !self.can() { return None; } match self.known { None => self.took(), k => k } }
    /// What is on the screen: a line for each window, from the back to the front, and one for the open menu.
    pub fn windows(&mut self) -> Option<Vec<String>> { self.ask("windows") }
    /// Waits until AXIOM is through with what came in. Some: what it isn't through with.
    pub fn settled(&mut self) -> Option<String> {
        let mut but = self.left_out()?;
        let a = loop {
            let a = self.ask(&if but.is_empty() { "settled".to_string() } else { format!("settled but {}", but.join(" ")) })?;
            // One of them may have opened since it was looked who they are.
            let now = self.left_out()?;
            if a[0] == "yes" || now == but { break a; }
            but = now;
        };
        if a[0] == "yes" { return None; }
        // It answers no more questions soon, and the firmware would take them for keys.
        if a[0].contains("AXIOM is turning off") { if let Some(l) = &mut self.line { l.restarts(); } return None; }
        Some(a[0].clone())
    }
    fn left_out(&mut self) -> Option<Vec<String>> {
        if self.but.is_empty() { return Some(vec![]); }
        Some(self.windows()?.iter().filter(|w| self.but.iter().any(|b| w.contains(&format!("\"{b}")))).map(|w| w.split(' ').next().unwrap().to_string()).collect())
    }
    /// The same, and it has to be so.
    pub fn settle(&mut self, what: &str) {
        let (end, could) = (Instant::now() + patience(), self.can());
        // AXIOM gives up after five seconds, whatever kind of computer it runs on.
        while let Some(no) = self.settled() { assert!(Instant::now() < end, "AXIOM took {what}, and then: {no}\n{}", self.state()); }
        assert!(!could || self.can() || self.ends, "AXIOM was gone after {what}. {}", self.last);
    }
    /// AXIOM was told to turn off, and has a reason to stay on. After it once said that it is turning off nobody asks it any more: this waits until that is over, and asks again.
    pub fn stays(&mut self) {
        if let Some(l) = &mut self.line { l.stays(); }
        while self.ask("settled").is_some_and(|a| a[0].contains("AXIOM is turning off")) { self.wait("AXIOM to stay on"); }
    }
    /// AXIOM can be asked now, as far as is known.
    fn can(&self) -> bool { !self.blind && self.line.as_ref().is_some_and(|l| l.up()) }
    /// Waits for a window whose title begins like this, and gives its line.
    pub fn until_window(&mut self, title: &str) -> String { let t = format!("\"{title}"); self.until_line(|w| w.contains(&t), &format!("the window {title}")) }
    /// Waits until whoever has the Terminal in front wants to read and there is nothing: what was typed before is done.
    pub fn until_waits(&mut self) { self.until_line(|w| w.contains(" front ") && w.ends_with("\" waits"), "a Terminal in front, in which something waits for keys"); }
    pub fn until_line(&mut self, is: impl Fn(&str) -> bool, what: &str) -> String {
        loop {
            let all = self.windows().unwrap_or_else(|| panic!("AXIOM is gone, or can't be asked: {what}"));
            if let Some(w) = all.iter().rev().find(|w| is(w)) { return w.clone(); }
            if Instant::now() > self.end { panic!("too slow: {what}\n{}", self.state()); }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    /// For whoever has to find out why a test failed. Never fails itself.
    pub fn state(&mut self) -> String {
        let mut out = if self.last.is_empty() { String::new() } else { format!("{}\n", self.last) };
        let Some(l) = self.line.as_mut().filter(|l| l.up()) else { return out + "AXIOM can't be asked what it shows" };
        for q in ["took", "windows", "settled"] { match l.ask(q, Duration::from_secs(10)) { Ok(a) => out += &format!("{q}: {}\n", a.join("\n    ")), Err(e) => { out += &format!("{q}: no answer ({e:?})\n"); break; } } }
        out
    }

    // ---- What a person does ----

    pub fn point(&mut self, x: u32, y: u32) {
        let (rx, ry) = (x * 32767 / 1279, y * 32767 / 799);
        let at = |r: u32, n: i64| (r as i64 * n / 32767).min(n - 1);
        let (px, py) = (at(rx, self.size.0), at(ry, self.size.1));
        self.give(&format!("{{\"type\":\"abs\",\"data\":{{\"axis\":\"x\",\"value\":{rx}}}}},{{\"type\":\"abs\",\"data\":{{\"axis\":\"y\",\"value\":{ry}}}}}"),
            &format!("the pointer's way to {x}, {y}"), |_, t| (t.x - px).abs() <= 1 && (t.y - py).abs() <= 1);
    }
    fn press_of(which: &str, down: bool) -> String { format!("{{\"type\":\"btn\",\"data\":{{\"down\":{down},\"button\":\"{which}\"}}}}") }
    pub fn button(&mut self, which: &str, down: bool) {
        let e = Self::press_of(which, down);
        // The wheel is a button only to QEMU, and one that nobody lets go of.
        if which.starts_with("wheel") { return if down { self.give(&e, "the wheel", |old, t| t.wheels > old.wheels) } else { self.send(&e) }; }
        self.give(&e, if down { "the click" } else { "letting go of the button" }, |old, t| if down { t.downs > old.downs } else { t.ups > old.ups });
    }
    pub fn key(&mut self, k: &str, down: bool) {
        self.give(&Self::key_of(k, down), &format!("the key {k}"), |old, t| t.keys > old.keys);
    }
    fn key_of(k: &str, down: bool) -> String { format!("{{\"type\":\"key\",\"data\":{{\"down\":{down},\"key\":{{\"type\":\"qcode\",\"data\":\"{k}\"}}}}}}") }
    /// A key, maybe with others held down, like `ctrl+c`. They go out together: the keyboard's own queue has room for that many and not for a whole line.
    pub fn stroke(&mut self, k: &str) {
        let all: Vec<_> = k.split('+').collect();
        let all: Vec<_> = all.iter().map(|k| Self::key_of(k, true)).chain(all.iter().rev().map(|k| Self::key_of(k, false))).collect();
        let Some(old) = self.before() else { for e in &all { self.events(e); } return };
        for e in &all { self.send(e); }
        self.until(&format!("the key {k}"), |t| t.keys >= old.keys + all.len() as u64);
    }
    /// After the last of some keys.
    pub fn typed(&mut self, what: &str) { self.settle(&format!("the keys {what}")); }
    /// `times` in a row at one place. Afterwards AXIOM is through with it, but maybe not a program that has a display server or `winrun` in between.
    pub fn click(&mut self, x: u32, y: u32, times: u32) { self.clicks(x, y, times, times > 1); }
    /// As short as a finger's: let go without waiting until the press was taken. Programs made with egui, such as the ArtCraft launcher, take none for a click that lasted longer than 0.8 seconds,
    /// on Linux too, and on a busy computer that wait alone can take as long.
    pub fn tap(&mut self, x: u32, y: u32) { self.clicks(x, y, 1, true); }
    /// One after which AXIOM may be gone at once. The button is let go without waiting for the press.
    pub fn last_click(&mut self, x: u32, y: u32) { self.ends = true; self.clicks(x, y, 1, true); self.ends = !self.can(); }
    fn clicks(&mut self, x: u32, y: u32, times: u32, at_once: bool) {
        let old = self.windows();
        self.point(x, y);
        // A person who clicks twice slowly doesn't mean a double click. Without its sleeps the test would make one.
        if old.is_some() && let Some((at, px, py)) = self.pressed && px.abs_diff(x) < 12 && py.abs_diff(y) < 12 { std::thread::sleep((at + DOUBLE).saturating_duration_since(Instant::now())); }
        match self.took() {
            Some(t) if at_once => {
                // One command each: QEMU tells only how the buttons are at the end of one.
                for i in 0..times * 2 { self.send(&Self::press_of("left", i % 2 == 0)); }
                self.until("the click", |n| n.downs >= t.downs + times as u64 && n.ups >= t.ups + times as u64);
            }
            _ => for i in 0..times * 2 { self.button("left", i % 2 == 0); },
        }
        self.pressed = Some((Instant::now(), x, y));
        let Some(old) = old else { return };
        self.last = format!("The last click, at {x}, {y}, was taken. Before it there was:\n    {}", old.join("\n    "));
        self.settle(&format!("the click at {x}, {y}"));
        if let Some(new) = self.windows() { self.last += &format!("\nand after it{}", if new == old { " the same".to_string() } else { format!(":\n    {}", new.join("\n    ")) }); }
    }
    /// From one spot to another with the button down, and `rest` there before it is let go.
    pub fn drag(&mut self, from: (u32, u32), to: (u32, u32), rest: Duration) {
        self.point(from.0, from.1);
        self.button("left", true);
        self.point((from.0 + to.0) / 2, (from.1 + to.1) / 2);
        self.point(to.0, to.1);
        std::thread::sleep(rest);
        self.button("left", false);
        self.pressed = Some((Instant::now(), to.0, to.1));
        self.settle("letting go of the button");
    }
    /// The colour of one spot on the 1280 by 800 screen.
    pub fn colour(&mut self, x: usize, y: usize) -> [u8; 3] { let i = (y * 1280 + x) * 3; let p = self.picture(); [p[i], p[i + 1], p[i + 2]] }
    /// Waits for a colour and says where it is first, from the top.
    pub fn find(&mut self, c: [u8; 3]) -> (usize, usize) {
        loop { if let Some(i) = self.picture().chunks(3).position(|p| p == c) { return (i % 1280, i / 1280); } self.wait(&format!("the colour {c:?}")); }
    }
    /// The whole screen, three bytes for each spot. A smaller one lies in the corner of a black one of the usual size.
    pub fn picture(&mut self) -> Vec<u8> {
        let _ = fs::remove_file(&self.shot);
        self.say(&format!("{{\"execute\":\"screendump\",\"arguments\":{{\"filename\":\"{}\"}}}}", self.shot.display()));
        loop {
            let b = fs::read(&self.shot).unwrap_or_default();
            let mut head = b.splitn(4, |b| *b == b'\n');
            let size = head.nth(1).and_then(|s| std::str::from_utf8(s).ok()?.split_once(' ')).and_then(|(w, h)| Some((w.parse::<usize>().ok()?, h.parse::<usize>().ok()?)));
            if let (Some((w, h)), Some(dots)) = (size, head.nth(1)) && dots.len() == w * h * 3 {
                if (w, h) == (1280, 800) { return dots.to_vec(); }
                let mut all = vec![0; 1280 * 800 * 3];
                for y in 0..h.min(800) { let n = w.min(1280) * 3; all[y * 1280 * 3..][..n].copy_from_slice(&dots[y * w * 3..][..n]); }
                return all;
            }
            self.wait("a picture of the screen");
        }
    }
}

// ---- Outside programs: ones that weren't written for AXIOM and aren't part of it ----

/// What a `.expect` file says. docs/BUILD_AND_TEST.md describes the lines.
#[derive(Debug, PartialEq)]
pub struct Expect { pub from: Option<PathBuf>, pub args: Vec<String>, pub stdin: Option<String>, pub exit: i32, pub contains: Vec<String>, pub lacks: Vec<String>, pub same: bool, pub needs: Option<u32> }
/// Reads one. `name` only appears in the complaint about a line that makes no sense.
pub fn expect(name: &str, text: &str) -> Result<Expect, String> {
    let mut e = Expect { from: None, args: vec![], stdin: None, exit: 0, contains: vec![], lacks: vec![], same: false, needs: None };
    for (n, l) in text.lines().enumerate() {
        if l.trim().is_empty() || l.starts_with('#') { continue; }
        let bad = |why: &str| format!("{name} line {}: {why}: {l}", n + 1);
        let (key, v) = l.split_once(':').ok_or(bad("there's no name with a colon"))?;
        let v = v.trim();
        match key {
            "from" => e.from = Some(v.into()),
            "args" => e.args = words(v).ok_or(bad("a quote was never closed"))?,
            "stdin" => e.stdin = Some(v.into()),
            "exit" => e.exit = v.parse().map_err(|_| bad("that isn't a number"))?,
            "contains" => e.contains.push(v.into()),
            "lacks" => e.lacks.push(v.into()),
            "same-as-here" => e.same = match v { "yes" => true, "no" => false, _ => return Err(bad("it has to be yes or no")) },
            "needs" => e.needs = Some(v.parse().map_err(|_| bad("that isn't a spec's number"))?),
            _ => return Err(bad("there's no such line")),
        }
    }
    Ok(e)
}
/// Splits at spaces; double quotes keep words together.
fn words(s: &str) -> Option<Vec<String>> {
    let (mut out, mut word, mut quoted) = (vec![], None::<String>, false);
    for c in s.chars() {
        match c {
            '"' => { quoted = !quoted; word.get_or_insert_default(); }
            ' ' if !quoted => out.extend(word.take()),
            c => word.get_or_insert_default().push(c),
        }
    }
    out.extend(word);
    (!quoted).then_some(out)
}
pub fn quoted(s: &str) -> String { format!("'{}'", s.replace('\'', "'\\''")) }

/// The part of a script that runs one program from its own folder. What it prints goes to files
/// first: a script's output is a terminal, and many programs print differently on one.
pub fn outside_script(name: &str, at: &str, e: &Expect) -> String {
    let (dir, args) = (at.rsplit_once('/').unwrap().0, e.args.iter().map(|a| format!(" {}", quoted(a))).collect::<String>());
    let feed = e.stdin.as_ref().map_or(String::new(), |s| format!("echo {} | ", quoted(s)));
    let empty = if e.stdin.is_some() { "" } else { " < /dev/null" };
    format!("echo {}\ncd {}\n{feed}{}{args}{empty} > /tmp/out 2> /tmp/err\necho \"@@exit $?\"\ncat /tmp/out\necho @@errors\ncat /tmp/err\necho @@end\ncd /\n", quoted(&format!("@@start {name}")), quoted(dir), quoted(at))
}
/// Reads one program's part of what AXIOM printed. `here` is what it prints on this computer.
pub fn judge(name: &str, text: &str, e: &Expect, here: Option<&str>) -> Result<(), String> {
    let Some((_, t)) = text.split_once(&format!("@@start {name}\n")) else { return Err("not reached, because AXIOM stopped at an earlier program".into()) };
    let Some((before, t)) = t.split_once("@@exit ") else { return Err(format!("started and never finished. AXIOM printed:\n{t}")) };
    let parts = t.split_once('\n').and_then(|(code, t)| { let (out, t) = t.split_once("@@errors\n")?; Some((code, out, t.split_once("@@end\n")?.0)) });
    let Some((code, out, err)) = parts else { return Err("AXIOM stopped while printing its output".into()) };
    let all = format!("{before}{out}{err}");
    let why = if code != e.exit.to_string() { format!("exit code {code}, not {}", e.exit) }
        else if let Some(w) = e.contains.iter().find(|w| !all.contains(*w)) { format!("missing: {w}") }
        else if let Some(w) = e.lacks.iter().find(|w| all.contains(*w)) { format!("printed: {w}") }
        else if here.is_some_and(|h| h != out) { format!("this computer prints:\n{}", here.unwrap()) }
        else { return Ok(()) };
    Err(format!("{why}\n--- it printed ---\n{all}"))
}
/// Runs every program of one kind that has a `.expect` file, all in one start of AXIOM.
pub fn outside(kind: &str) {
    if !ready() { return; }
    let root = Path::new(axiom_host::ROOT);
    let mut found: Vec<PathBuf> = [root.join("tests/outside").join(kind), root.join("programs/outside").join(kind)].iter().filter_map(|d| fs::read_dir(d).ok()).flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|x| x == "expect")).collect();
    found.sort_by_key(|p| p.file_name().map(|n| n.to_owned()));
    if found.is_empty() { eprintln!("SKIPPED: no outside {kind} programs"); return; }
    let (mut run, mut extra, mut script, mut wrong) = (vec![], vec![], String::new(), 0);
    if matches!(kind, "windows" | "cxx") { script += "export AXIOM_TRACE=1\n"; }
    for f in &found {
        let name = f.file_stem().unwrap().to_string_lossy().into_owned();
        let e = match expect(&f.display().to_string(), &fs::read_to_string(f).unwrap()) { Ok(e) => e, Err(why) => { eprintln!("FAILED: {name}: {why}"); wrong += 1; continue; } };
        if let Some(n) = e.needs && !built(n) { eprintln!("SKIPPED: {name} (needs spec {n:02}, which isn't built)"); continue; }
        let program = e.from.clone().unwrap_or(f.with_extension(""));
        if !program.is_file() { eprintln!("SKIPPED: {name} ({} isn't on this computer)", program.display()); continue; }
        // A folder each, so that the files one program brings can't replace another's.
        let dir = format!("/programs/outside/{kind}/{name}");
        let at = format!("{dir}/{}", program.file_name().unwrap().to_string_lossy());
        script += &outside_script(&name, &at, &e);
        if f.with_extension("files").is_dir() { extra.push((dir, f.with_extension("files"))); }
        extra.push((at, program.clone()));
        run.push((name, program, e));
    }
    if !run.is_empty() {
        let extra: Vec<(&str, &Path)> = extra.iter().map(|(a, p)| (a.as_str(), p.as_path())).collect();
        let (text, _) = attempt(&format!("outside-{kind}"), &script, &extra, None, limit() + limit() / 5 * run.len() as u32);
        for (name, program, e) in &run {
            let here = e.same.then(|| here(program, e));
            match judge(name, &text, e, here.as_deref()) { Ok(()) => eprintln!("ran: {name}"), Err(why) => { eprintln!("FAILED: {name}: {why}"); wrong += 1; } }
        }
    }
    assert!(wrong == 0, "{wrong} outside {kind} program(s) failed; each is explained above");
}
/// What the program prints on this computer.
fn here(program: &Path, e: &Expect) -> String {
    let mut c = Command::new(program).args(&e.args).env("LC_ALL", "C").current_dir(std::env::temp_dir()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    // It may end without reading what it's given.
    let mut to = c.stdin.take().unwrap();
    if let Some(s) = &e.stdin { let _ = writeln!(to, "{s}"); }
    drop(to);
    String::from_utf8_lossy(&c.wait_with_output().unwrap().stdout).replace('\r', "")
}
fn built(spec: u32) -> bool {
    fs::read_dir(Path::new(axiom_host::ROOT).join("docs/specs")).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().starts_with(&format!("{spec:02}-")))
        .any(|f| fs::read_to_string(f.path()).unwrap().contains("**Status:** Built"))
}

// ---- The report: what programs asked for and AXIOM doesn't have ----

/// Kind of thing, the thing, and who asked for it.
pub type Found = BTreeSet<[String; 3]>;
const UNKNOWN: &str = "Linux system calls AXIOM doesn't know";
const REFUSED: &str = "Linux system calls AXIOM knows and refuses";
const PRETENDED: &str = "Linux system calls AXIOM says yes to without doing them";
/// Picks the lines about missing things out of what AXIOM printed.
pub fn asked_for(text: &str) -> Found {
    let names: BTreeMap<u64, &str> = include_str!("calls.txt").lines().filter_map(|l| { let (n, name) = l.split_once(' ')?; Some((n.parse().ok()?, name)) }).collect();
    let call = |n: &str| n.trim().parse().map_or(n.to_string(), |n: u64| format!("{n:>3} {}", names.get(&n).unwrap_or(&"(no such call in Linux)")));
    let (mut found, mut program) = (Found::new(), "a program".to_string());
    for l in text.lines() {
        let mut add = |kind: &str, what: String, who: &str| { found.insert([kind.into(), what, who.into()]); };
        // The kernel's own lines can follow text that didn't end its line.
        let kernel = l.split_once("[axiom] ").map(|(_, k)| k);
        if let Some(n) = l.strip_prefix("@@start ") { program = n.into(); }
        else if l == "@@end" { program = "a program".into(); }
        else if let Some((who, n)) = kernel.and_then(|k| k.split_once(" asked for unknown system call ")) { add(UNKNOWN, call(n), who); }
        else if let Some((who, n)) = kernel.and_then(|k| k.split_once(" was refused system call ")) { add(REFUSED, call(n), who); }
        else if let Some((who, n)) = kernel.and_then(|k| k.strip_suffix(", which does nothing")?.split_once(" was told yes to system call ")) { add(PRETENDED, call(n), who); }
        else if let Some((who, n)) = kernel.and_then(|k| k.split_once(" asked for unknown 32-bit system call ")) { add("32-bit Linux system calls", n.into(), who); }
        else if let Some((who, what)) = l.split_once(" needs the Windows function ") { add("Windows functions", what.split(", which AXIOM").next().unwrap().into(), who); }
        else if let Some(what) = l.strip_prefix("[asked for ").and_then(|l| l.strip_suffix(", not there]")) { add("Windows functions looked up while running", what.into(), &program); }
        else if let Some(what) = l.strip_prefix('[').and_then(|l| l.strip_suffix(", not there]")) { add("Other", what.into(), &program); }
        else if l.starts_with("xserver: ") && l.ends_with("isn't there yet") { add("Other", l.into(), &program); }
    }
    found
}
pub fn report(found: &Found) -> String {
    let mut kinds: BTreeMap<&str, BTreeMap<&str, Vec<&str>>> = BTreeMap::new();
    for [kind, what, who] in found { kinds.entry(kind).or_default().entry(what).or_default().push(who); }
    let mut out = String::from("AXIOM was asked for these and doesn't have them:\n");
    for (kind, all) in kinds {
        out += &format!("\n  {kind}\n");
        for (what, who) in all { out += &format!("    {what:<40} asked by: {}\n", who.join(", ")); }
    }
    out
}
/// Keeps what one test found, in place of what it found last time, and rebuilds the summary of
/// all tests. One file per test, because test files are separate processes that don't share memory.
fn missing(name: &str, text: &str) {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = Path::new(axiom_host::ROOT).join("target/axiom-missing");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(name), asked_for(text).iter().map(|f| f.join("\t") + "\n").collect::<String>()).unwrap();
    let all: Found = fs::read_dir(&dir).unwrap().flatten().filter_map(|f| fs::read_to_string(f.path()).ok()).flat_map(|t| t.lines().filter_map(|l| l.split('\t').map(String::from).collect::<Vec<_>>().try_into().ok()).collect::<Vec<_>>()).collect();
    fs::write(dir.with_extension("txt"), report(&all)).unwrap();
}

// ---- Packages made here, without any tool, so that they can also be made wrong ----

/// Kind as `tar` writes it, name, mode, where a link leads, contents.
pub type Piece<'a> = (u8, &'a str, u32, &'a str, &'a [u8]);
pub fn tar_of(all: &[Piece]) -> Vec<u8> {
    let mut t = vec![];
    for &(kind, mut name, mode, to, data) in all {
        // A name that doesn't fit goes in front, in an entry of its own.
        if name.len() > 100 { t.extend(&tar_of(&[(b'L', "long", 0, "", name.as_bytes())])[..512 + name.len().next_multiple_of(512)]); name = "long"; }
        let mut h = [0u8; 512];
        let mut put = |at: usize, s: &[u8]| h[at..at + s.len()].copy_from_slice(s);
        (put(0, name.as_bytes()), put(100, format!("{mode:07o}").as_bytes()), put(124, format!("{:011o}", data.len()).as_bytes()), put(136, b"07346545000"), put(148, b"        "), put(156, &[kind]), put(157, to.as_bytes()), put(257, b"ustar  "));
        let sum: u32 = h.iter().map(|b| *b as u32).sum();
        h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        t.extend(h);
        t.extend(data);
        t.resize(t.len().next_multiple_of(512), 0);
    }
    t.resize(t.len() + 1024, 0);
    t
}
/// A PNG with see-through dots, `0xAARRGGBB`, without packing it.
pub fn png(w: usize, h: usize, dot: impl Fn(usize, usize) -> u32) -> Vec<u8> {
    let raw: Vec<u8> = (0..h).flat_map(|y| std::iter::once(0).chain((0..w).flat_map(|x| dot(x, y).rotate_left(8).to_be_bytes()).collect::<Vec<_>>())).collect();
    let mut z = vec![0x78, 1];
    let all: Vec<&[u8]> = raw.chunks(0xFFFF).collect();
    for (i, c) in all.iter().enumerate() { z.push((i + 1 == all.len()) as u8); z.extend((c.len() as u16).to_le_bytes()); z.extend((!(c.len() as u16)).to_le_bytes()); z.extend(*c); }
    let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), c| { let a = (a + *c as u32) % 65521; (a, (a + b) % 65521) });
    z.extend((b << 16 | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1A\n".to_vec();
    let crc = |b: &[u8]| !b.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
    let head = [&(w as u32).to_be_bytes()[..], &(h as u32).to_be_bytes(), &[8, 6, 0, 0, 0]].concat();
    for (kind, data) in [(b"IHDR", &head), (b"IDAT", &z), (b"IEND", &vec![])] { let all = [&kind[..], data].concat(); out.extend((data.len() as u32).to_be_bytes()); out.extend(&all); out.extend(crc(&all).to_be_bytes()); }
    out
}
/// gzip that packs nothing.
pub fn gz(b: &[u8]) -> Vec<u8> {
    let mut out = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 255];
    let n = b.len().div_ceil(65535).max(1);
    for i in 0..n { let c = &b[i * 65535..b.len().min((i + 1) * 65535)]; out.push((i + 1 == n) as u8); out.extend((c.len() as u16).to_le_bytes()); out.extend((!(c.len() as u16)).to_le_bytes()); out.extend(c); }
    let crc = !b.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
    out.extend(crc.to_le_bytes());
    out.extend((b.len() as u32).to_le_bytes());
    out
}
/// `n` zeros packed as small as gzip can.
pub fn bomb(n: usize) -> Vec<u8> {
    let mut out = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 255];
    let (mut hold, mut have) = (0u64, 0);
    // The last block, with the usual codes: a zero (00110000), then over and over "the last byte 258 times" (11000101, 00000).
    let mut put = |v: u64, bits: u32| { hold |= v << have; have += bits; while have >= 8 { out.push(hold as u8); hold >>= 8; have -= 8; } };
    (put(0b011, 3), put(0b00001100, 8));
    for _ in 0..n / 258 { put(0b10100011, 13); }
    put(0, 14);
    out.extend([0; 8]);
    out
}
pub fn deb_of(control: &str, data: &[u8], ending: &str) -> Vec<u8> {
    let mut d = b"!<arch>\n".to_vec();
    for (name, b) in [("debian-binary", b"2.0\n".to_vec()), ("control.tar.gz", gz(&tar_of(&[(b'0', "./control", 0o644, "", control.as_bytes())]))), (&format!("data.tar{ending}"), data.to_vec())] {
        d.extend(format!("{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n", 0, 0, 0, 100644, b.len()).bytes());
        d.extend(&b);
        if b.len() % 2 == 1 { d.push(b'\n'); }
    }
    d
}
/// A `cpio` archive as `rpm` packs it: of several names for one file only the last has the data.
pub fn cpio_of(all: &[Piece]) -> Vec<u8> {
    let mut t = vec![];
    let mut put = |name: &str, f: [usize; 5], data: &[u8]| {
        let [number, mode, names, time, size] = f;
        t.extend(format!("070701{number:08x}{mode:08x}{:08x}{:08x}{names:08x}{time:08x}{size:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{name}\0", 0, 0, 8, 1, 0, 0, name.len() + 1, 0).bytes());
        t.resize(t.len().next_multiple_of(4), 0);
        t.extend(data);
        t.resize(t.len().next_multiple_of(4), 0);
    };
    let first = |p: &Piece| if p.0 == b'1' { p.3.to_string() } else { p.1.to_string() };
    for (i, p) in all.iter().enumerate() {
        let same: Vec<usize> = (0..all.len()).filter(|k| matches!(all[*k].0, b'0' | b'1') && first(&all[*k]) == first(p)).collect();
        let (kind, names, data) = match p.0 {
            b'5' => (0o040000, 2, &b""[..]),
            b'2' => (0o120000, 1, p.3.as_bytes()),
            b'3' => (0o020000, 1, &b""[..]),
            _ => (0o100000, same.len(), if same.last() == Some(&i) { all[same[0]].4 } else { b"" }),
        };
        put(p.1, [same.first().map_or(i, |s| *s) + 1, kind | p.2 as usize, names, 1_000_000_000, data.len()], data);
    }
    put("TRAILER!!!", [0, 0, 1, 0, 0], b"");
    t
}
/// One of an `.rpm`'s headers. Kind 4 is numbers, 6 a text, 8 several.
pub fn rpm_header(tags: &[(u32, u32, &[&str])]) -> Vec<u8> {
    let (mut list, mut data) = (vec![], vec![]);
    for (tag, kind, all) in tags {
        if *kind == 4 { data.resize(data.len().next_multiple_of(4), 0); }
        for n in [*tag, *kind, data.len() as u32, all.len() as u32] { list.extend(n.to_be_bytes()); }
        for s in *all { if *kind == 4 { data.extend(s.parse::<u32>().unwrap().to_be_bytes()); } else { data.extend(s.bytes()); data.push(0); } }
    }
    [&[0x8E, 0xAD, 0xE8, 1, 0, 0, 0, 0][..], &(tags.len() as u32).to_be_bytes(), &(data.len() as u32).to_be_bytes(), &list, &data].concat()
}
/// An `.rpm` with these tags. The header in front, a signature, uses the same numbers for other things.
pub fn rpm_of(tags: &[(u32, u32, &[&str])], payload: &[u8]) -> Vec<u8> {
    let mut f = vec![0xED, 0xAB, 0xEE, 0xDB, 3, 0, 0, 0, 0, 1];
    f.resize(96, 0);
    f.extend(rpm_header(&[(1000, 4, &["77"]), (1004, 6, &["x"])]));
    f.resize(f.len().next_multiple_of(8), 0);
    [f, rpm_header(tags), payload.to_vec()].concat()
}
pub fn rpm(name: &str, version: &str, all: &[Piece]) -> Vec<u8> {
    rpm_of(&[(1000, 6, &[name]), (1001, 6, &[version]), (1002, 6, &["1"]), (1021, 6, &["linux"]), (1022, 6, &["x86_64"]), (1047, 8, &[name, "libown.so.1()(64bit)"]), (1049, 8, &["/bin/sh", "rpmlib(CompressedFileNames)", "config(x)", "(a if b)", "libown.so.1()(64bit)", "libc.so.6()(64bit)", "libc.so.6(GLIBC_2.34)(64bit)", "libone"]), (1125, 6, &["gzip"])], &gz(&cpio_of(all)))
}
/// What lies in the only folder of a made-up AppImage. `Raw` is an inode as it stands, `Again` a second name for an earlier one.
pub enum Thing<'a> { File(u16, &'a [u8]), Link(&'a str), Raw(Vec<u8>), Again(usize) }
/// The size of a block in `squash_of`.
pub const BLOCK: usize = 4096;
pub fn inode(kind: u16, mode: u16, rest: &[&[u8]]) -> Vec<u8> { [&kind.to_le_bytes()[..], &mode.to_le_bytes(), &[0; 4], &1_000_000_000u32.to_le_bytes(), &1u32.to_le_bytes(), &rest.concat()].concat() }
pub fn words32(all: &[u32]) -> Vec<u8> { all.iter().flat_map(|n| n.to_le_bytes()).collect() }
/// A SquashFS file system with one folder, nothing packed, and all inodes in one block. The names are given in the order they are to have.
pub fn squash_of(all: &[(&str, Thing)]) -> Vec<u8> {
    let (mut data, mut inodes, mut at, mut list) = (vec![], vec![], vec![], words32(&[all.len() as u32 - 1, 0, 1]));
    for (name, what) in all {
        if let Thing::Again(i) = what { at.push(at[*i]); } else { at.push(inodes.len()); }
        match what {
            Thing::File(mode, b) => { inodes.extend(inode(2, *mode, &[&words32(&[96 + data.len() as u32, u32::MAX, 0, b.len() as u32]), &words32(&b.chunks(BLOCK).map(|c| c.len() as u32 | 1 << 24).collect::<Vec<_>>())])); data.extend(*b); }
            Thing::Link(to) => inodes.extend(inode(3, 0o777, &[&words32(&[1, to.len() as u32]), to.as_bytes()])),
            Thing::Raw(b) => inodes.extend(b),
            Thing::Again(_) => {}
        }
        for n in [*at.last().unwrap() as u16, 0, 2, name.len() as u16 - 1] { list.extend(n.to_le_bytes()); }
        list.extend(name.bytes());
    }
    let root = inodes.len() as u64;
    inodes.extend(inode(1, 0o755, &[&words32(&[0, 2]), &(list.len() as u16 + 3).to_le_bytes(), &[0; 2], &words32(&[1])]));
    assert!(inodes.len() <= 8192 && list.len() <= 8192);
    let table = |b: &[u8]| [&(b.len() as u16 | 0x8000).to_le_bytes()[..], b].concat();
    let first = 96 + data.len() as u64;
    let second = first + 2 + inodes.len() as u64;
    let used = second + 2 + list.len() as u64;
    let mut head = [b"hsqs".to_vec(), words32(&[all.len() as u32 + 1, 0, BLOCK as u32, 0])].concat();
    for n in [1u16, 12, 0, 0, 4, 0] { head.extend(n.to_le_bytes()); }
    for n in [root, used, u64::MAX, u64::MAX, first, second, u64::MAX, u64::MAX] { head.extend(n.to_le_bytes()); }
    [head, data, table(&inodes), table(&list)].concat()
}
/// An AppImage with this file system: the smallest ELF file, with the mark, and with nothing in it that could be started.
pub fn app_image(fs: &[u8]) -> Vec<u8> {
    let mut e = vec![0; 128];
    e[..11].copy_from_slice(b"\x7fELF\x02\x01\x01\0AI\x02");
    (e[16], e[18], e[40], e[52], e[58], e[60]) = (2, 62, 64, 64, 64, 1);
    e.extend(fs);
    e
}
/// SHA-256, for what tools here pack with one. AXIOM's own is in `system/crypto`, which this crate doesn't use.
pub fn sha256(b: &[u8]) -> [u8; 32] {
    // The first 32 bits behind the point of the square and cube roots of the first primes.
    let root = |p: u64, cube: bool| { let (mut lo, mut hi) = (0u128, 1u128 << 36); while hi - lo > 1 { let m = (lo + hi) / 2; if if cube { m * m * m <= (p as u128) << 96 } else { m * m <= (p as u128) << 64 } { lo = m } else { hi = m } } lo as u32 };
    let primes: Vec<u64> = (2..312).filter(|n| (2..*n).all(|d| n % d != 0)).collect();
    let k: Vec<u32> = primes.iter().map(|p| root(*p, true)).collect();
    let mut h: Vec<u32> = primes[..8].iter().map(|p| root(*p, false)).collect();
    let mut m = b.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 { m.push(0); }
    m.extend((b.len() as u64 * 8).to_be_bytes());
    for c in m.chunks(64) {
        let mut w: Vec<u32> = c.chunks(4).map(|x| u32::from_be_bytes(x.try_into().unwrap())).collect();
        for i in 16..64 { let (a, b) = (w[i - 15], w[i - 2]); w.push(w[i - 16].wrapping_add(a.rotate_right(7) ^ a.rotate_right(18) ^ a >> 3).wrapping_add(w[i - 7]).wrapping_add(b.rotate_right(17) ^ b.rotate_right(19) ^ b >> 10)); }
        let mut v = h.clone();
        for i in 0..64 {
            let (a, e) = (v[0], v[4]);
            let x = v[7].wrapping_add(e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25)).wrapping_add(e & v[5] ^ !e & v[6]).wrapping_add(k[i]).wrapping_add(w[i]);
            let y = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22)).wrapping_add(a & v[1] ^ a & v[2] ^ v[1] & v[2]);
            v.rotate_right(1);
            (v[4], v[0]) = (v[4].wrapping_add(x), x.wrapping_add(y));
        }
        for i in 0..8 { h[i] = h[i].wrapping_add(v[i]); }
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect::<Vec<_>>().try_into().unwrap()
}
pub fn deb(name: &str, version: &str, all: &[Piece]) -> Vec<u8> { deb_of(&format!("Package: {name}\nVersion: {version}\nArchitecture: amd64\nDepends: libc6 (>= 2.35), libone | libtwo\n"), &gz(&tar_of(all)), ".gz") }
