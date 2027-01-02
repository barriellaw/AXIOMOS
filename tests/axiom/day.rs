//! A day in Brave (46, stage 9): the real one, from its makers, used as a person would. All by hand, because it needs the Internet, 3 GB of room and this computer's `ffmpeg` and `pdftotext`:
//! `AXIOM_DAY=folder AXIOM_PICTURES=folder cargo test --test axiom day_ -- --ignored --nocapture --test-threads=1`. Brave is installed once, onto a save disk in `AXIOM_DAY`, and every test uses a copy.
//! Each prints a line, `DAY item | passed or failed | numbers`. What counts as passed is in the spec.
//! `day_long` takes eight hours and writes a line a minute into `long.tsv`, beside the pictures. `AXIOM_DAY_HOURS` and `AXIOM_DAY_ROUND`, in minutes instead of ten, make a short one to try it with: an hour is always six rounds.
use super::{get_brave::{installed, press, says, window, LINE, ROOMY}, *};

fn folder() -> PathBuf { let f = PathBuf::from(std::env::var_os("AXIOM_DAY").expect("AXIOM_DAY=folder says where Brave's disk is, or may go")); fs::create_dir_all(&f).unwrap(); f }
/// The keys for a text, on the keyboard from the USA.
fn keys_of(text: &str) -> String {
    text.chars().map(|c| match c {
        'a'..='z' | '0'..='9' => c.to_string(), 'A'..='Z' => format!("shift+{}", c.to_ascii_lowercase()),
        '/' => "slash".into(), '.' => "dot".into(), ':' => "shift+semicolon".into(), '-' => "minus".into(), '_' => "shift+minus".into(), '?' => "shift+slash".into(), '=' => "equal".into(), ' ' => "spc".into(),
        _ => panic!("no key for {c}"),
    }).collect::<Vec<_>>().join(" ")
}
/// The save disk with Brave on it, and Brave's version. Brave was open once for a while, so it has what it fetches at first.
fn prepared() -> (PathBuf, String) {
    let (data, note) = (folder().join("brave.data"), folder().join("brave.version"));
    if let Ok(v) = fs::read_to_string(&note) { return (data, v); }
    let _ = fs::remove_file(&data);
    axiom_host::new_save(&data, 2560 << 20).unwrap();
    let disk = temp("dayfirst.img");
    axiom_host::make_disk_with(&disk, &[], Default::default(), axiom_host::browser(false).unwrap()).unwrap();
    let mut d = desk_of(axiom_host::computer_on(axiom_host::Net::Open, &disk, Some(&data)).unwrap(), Some("yes"), "dayfirst", ROOMY);
    d.r.end = Instant::now() + Duration::from_secs(600);
    d.appears(1);
    says(&mut d, &["Brave is a web browser."]);
    press(&mut d, "Install");
    installed(&mut d);
    press(&mut d, "Open Brave");
    while !window(&mut d) { d.r.wait("Brave's window"); }
    d.r.pass(120_000, "nothing tells that Brave has fetched its lists");
    keep_picture(&mut d, "day-first");
    d.keys("alt+f4");
    while window(&mut d) { d.r.wait("Brave's window to go"); }
    d.r.pass(3000, "Brave writes down what it knows before it ends");
    d.menu(0);
    d.off("turning off with Brave installed");
    let _ = fs::remove_file(disk);
    let t = inside_with("dayversion", "cat /apps/brave/App\n", &[], Some(&data)).replace('\r', "");
    let v = t.lines().find_map(|l| l.strip_prefix("version ")).unwrap_or_else(|| panic!("no version in\n{t}")).to_string();
    fs::write(note, &v).unwrap();
    (data, v)
}

/// The line that says how it went, also when a test ends in the middle.
struct Said { item: &'static str, version: String, numbers: Vec<String>, least: u64, how: &'static str }
impl Drop for Said { fn drop(&mut self) { println!("DAY {} | {} | {}; at least {} MB free; Brave {}", self.item, self.how, self.numbers.join(", "), self.least, self.version); } }
/// What `/proc` says of every process of Brave's: its number, its parent, its rights, its filter, its room for numbers, and how Brave started it. A page's process is a copy of the zygote and has its line.
const PROC: &str = r#"echo >> /home/sandbox
for p in /proc/[0-9]*; do n=${p#/proc/}
    busybox grep -q brave $p/cmdline 2> /dev/null || continue
    kind=$(busybox tr '\0' '\n' < $p/cmdline | busybox grep -e '^--type=' -e '^--no-zygote-sandbox' | busybox tr '\n' ' ')
    echo brave $n $(busybox sed -n 's/^PPid:.//p;s/^CapEff:.//p;s/^Seccomp:.//p' $p/status) $(busybox readlink /proc/$n/ns/pid) $kind >> /home/sandbox; done
"#;
/// How many processes of pages there are, if all are behind everything: no rights, a filter, and a room that nobody else is in. The zygote and the one helper that makes the pages' processes for it are the only others with its line.
fn all_shut_in(t: &str) -> usize {
    let all: Vec<Vec<&str>> = t.lines().filter_map(|l| l.strip_prefix("brave ")).map(|l| l.split_whitespace().collect()).collect();
    let inner: Vec<_> = all.iter().filter(|p| p[5..] == ["--type=zygote"]).collect();
    let of = |n: &str| inner.iter().find(|p| p[0] == n);
    let first: Vec<_> = inner.iter().filter(|p| of(p[1]).is_none()).collect();
    assert_eq!(first.len(), 1, "one zygote was to be there: {all:#?}");
    let helpers: Vec<_> = inner.iter().filter(|p| p[1] == first[0][0]).collect();
    assert!(helpers.len() == 1 && helpers[0][4] == first[0][4], "one helper in the zygote's room was to be there: {all:#?}");
    let pages: Vec<_> = inner.iter().filter(|p| p[0] != first[0][0] && p[0] != helpers[0][0]).collect();
    for p in &pages { assert!(p[1] == helpers[0][0] && p[2].chars().all(|c| c == '0') && p[3] == "2" && all.iter().filter(|o| o[4] == p[4]).count() == 1, "{p:?} isn't behind all of it: {all:#?}"); }
    assert!(!pages.is_empty(), "no page has a process: {all:#?}");
    pages.len()
}
/// Needs no Brave: the list is one that AXIOM gave, with a page's process changed in one thing at a time.
#[test]
fn a_page_that_is_not_shut_in_is_noticed() {
    let list = |page: &str| format!("brave 12 0 0000000000000000 0 pid:[1]\nbrave 22 12 0000000000000000 0 pid:[1] --type=zygote --no-zygote-sandbox\nbrave 23 12 0000000000000000 0 pid:[2] --type=zygote\n\
        brave 25 23 0000000000200000 0 pid:[2] --type=zygote\nbrave 64 25 0000000000000000 2 pid:[3] --type=zygote\n{page}\n");
    let noticed = |page: &str| std::panic::catch_unwind(|| all_shut_in(&list(page))).is_err();
    assert_eq!(all_shut_in(&list("brave 93 25 0000000000000000 2 pid:[4] --type=zygote")), 2);
    for (page, what) in [("brave 93 25 0000000000000000 2 pid:[1] --type=zygote", "in the Terminal's room"), ("brave 93 25 0000000000000000 2 pid:[2] --type=zygote", "in the zygote's room"), ("brave 93 25 0000000000000000 2 pid:[3] --type=zygote", "in another page's room"),
        ("brave 93 25 0000000000000000 0 pid:[4] --type=zygote", "without a filter"), ("brave 93 25 0000000000200000 2 pid:[4] --type=zygote", "with a right"), ("brave 93 12 0000000000000000 2 pid:[4] --type=zygote", "not made by the helper")] {
        assert!(noticed(page), "a page's process {what}");
    }
}
/// By AXIOM's log. The graphics process ends twice at the start, because there is no `libGL.so.1`, in a way it chose itself, and Brave goes on without it.
fn nothing_ended(log: &str) {
    let bad: Vec<_> = log.lines().filter(|l| ["no memory left", "fault vec", "ended by its own filter", "ended by signal", "panic"].iter().any(|w| l.contains(w))).collect();
    assert!(bad.is_empty(), "something ended: {bad:#?}");
}
struct Day { d: Option<Desk>, said: Said, data: PathBuf, disk: PathBuf }
/// Stays on the fast cores of a processor that has slow ones too, with all that is started from here. AXIOM has one processor, and a film on a slow one is another measurement.
fn on_fast_cores() {
    let Ok(fast) = fs::read_to_string("/sys/devices/cpu_core/cpus") else { return };
    let o = Command::new("taskset").args(["-a", "-c", "-p", fast.trim(), &std::process::id().to_string()]).output().expect("taskset keeps this on the fast cores");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    println!("  on the processors {}", fast.trim());
}
/// AXIOM with Brave open, started from the menu. `files` are on the start-up disk, and what is in `/axiom/www` comes from a server on port 8000 too. Brave has said by then that its sandbox is on.
/// `then` is for a script that goes on in the Terminal after that; `through` waits for it.
fn day(item: &'static str, minutes: u64, files: Vec<(&str, Vec<u8>)>, then: &str, more: &[&str]) -> Option<Day> {
    if !ready() { return None; }
    if std::env::var_os("AXIOM_DAY_ANY_CORE").is_none() { on_fast_cores(); }
    let (first, version) = prepared();
    let (data, disk) = (temp(&format!("{item}.data")), temp(&format!("{item}.start")));
    assert!(Command::new("cp").arg("--sparse=always").args([&first, &data]).status().unwrap().success());
    let mut all: axiom_host::image::Files = files.into_iter().map(|(at, b)| (at.to_string(), b)).collect();
    // Nobody answers there, so no newer Brave is offered: every test has the same one.
    all.insert("/axiom/brave.address".into(), b"https://127.0.0.1:1/\n".to_vec());
    all.insert("/axiom/www/there".into(), b"yes\n".to_vec());
    all.insert("/axiom/d".into(), format!("busybox httpd -p 8000 -h /axiom/www\nuntil clip --paste 2> /dev/null | busybox grep -q sandboxed; do busybox sleep 0.5; done\nclip --paste > /home/sandbox\n{PROC}{then}").into_bytes());
    axiom_host::make_disk_with(&disk, &[], all, axiom_host::browser(false).unwrap()).unwrap();
    let memory = std::env::var("AXIOM_DAY_MEMORY").ok();
    let args: Vec<&str> = ROOMY.iter().copied().chain(memory.iter().flat_map(|m| ["-m", m.as_str()])).chain(more.iter().copied()).collect();
    let d = desk_of(axiom_host::computer_on(axiom_host::Net::Open, &disk, Some(&data)).unwrap(), Some("yes"), item, &args);
    let mut day = Day { d: Some(d), said: Said { item, version, numbers: vec![], least: u64::MAX, how: "failed" }, data, disk };
    let d = day.d();
    d.r.end = Instant::now() + Duration::from_secs(minutes * 60);
    d.appears(1);
    d.terminal(&keys_of("busybox sh /axiom/d"));
    d.menu(LINE);
    while !window(d) { d.r.wait("Brave's window"); }
    d.r.pass(6000, "Brave drops what is typed while its address bar isn't ready, and never says when it is");
    assert!(day.tab("brave://sandbox", "Sandbox Status", 30).is_some(), "Brave doesn't say how its sandbox is: {:?}", day.d().r.windows());
    day.d().r.pass(1000, "a script of the page writes its text");
    day.d().r.click(900, 600, 1);
    day.d().keys("ctrl+a ctrl+c");
    day.d().r.pass(1500, "the script in the Terminal takes the text");
    day.d().keys("ctrl+w");
    Some(day)
}
impl Day {
    fn d(&mut self) -> &mut Desk { self.d.as_mut().unwrap() }
    fn note(&mut self, n: String) { println!("  {}: {n}", self.said.item); self.said.numbers.push(n); }
    /// Free memory in MB.
    fn free(&mut self) -> u64 {
        let a = self.d().r.ask("memory").expect("AXIOM is gone");
        let n = a[0].split(' ').nth(1).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("{a:?}"));
        self.said.least = self.said.least.min(n);
        n
    }
    /// Brings Brave in front with a click on its title. Alt+Tab takes the window that lies lowest.
    fn forward(&mut self) {
        let w: Vec<u32> = self.d().r.until_line(|w| w.contains(" program "), "Brave's window").split(' ').filter_map(|n| n.parse().ok()).collect();
        self.d().r.click(w[1] + 160, w[2] - 17, 1);
        self.d().r.until_line(|w| w.contains(" front ") && w.contains(" program "), "Brave in front");
    }
    fn shows(&mut self, words: &str) -> bool { self.d().r.windows().unwrap().iter().any(|w| w.contains(words)) }
    /// Brave's title, with what it adds. Menus and hints are windows without one.
    fn title(&mut self) -> String { let all = self.d().r.windows().unwrap(); all.iter().rev().filter(|w| w.contains(" program ")).filter_map(|w| w.split('"').nth(1)).find(|t| !t.is_empty()).unwrap_or("").to_string() }
    /// Opens an address in a new tab, where Brave takes what is typed without asking a page first, and says how long it took until the title was there. An address is typed again only while the tab is still a new one.
    fn tab(&mut self, address: &str, title: &str, patience: u64) -> Option<Duration> {
        self.d().keys("ctrl+t");
        let asked = Instant::now();
        while !self.shows("\"New Tab") && asked.elapsed() < Duration::from_secs(10) { self.d().r.wait("a new tab"); }
        self.d().r.pass(700, "Brave never says when its address bar is ready");
        let keys = format!("{} ret", keys_of(address));
        self.d().keys(&keys);
        let (begun, mut typed) = (Instant::now(), Instant::now());
        loop {
            if self.shows(title) { return Some(begun.elapsed()); }
            if begun.elapsed() > Duration::from_secs(patience) { return None; }
            if typed.elapsed() > Duration::from_secs(20) && self.shows("\"New Tab") { println!("  typed again: {address}"); keep_picture(self.d(), "typed-again"); self.d().keys("ctrl+l"); self.d().keys(&keys); typed = Instant::now(); }
            self.free();
            self.d().r.wait(title);
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    /// Waits this long at most.
    fn within(&mut self, seconds: u64, is: impl Fn(&mut Day) -> bool) -> bool {
        let begun = Instant::now();
        loop { if is(self) { return true; } if begun.elapsed() > Duration::from_secs(seconds) { return false; } self.free(); std::thread::sleep(Duration::from_millis(100)); }
    }
    /// Opens a page and turns the wheel over it: how long its title took, and how many dots of the screen the wheel changed.
    fn visits(&mut self, address: &str, title: &str, name: &str) -> (Option<Duration>, usize) {
        let took = self.tab(address, title, 60);
        self.d().r.pass(8000, "pictures come after the title");
        if !name.is_empty() { keep_picture(self.d(), name); }
        self.d().r.point(640, 500);
        // A map that the site remembers from the last time may be as small as it gets, and only the other way is left. A page that hangs moves neither way.
        let mut moved = 0;
        for way in ["wheel-down", "wheel-up"] {
            let before = self.d().r.picture();
            for _ in 0..5 { self.d().r.button(way, true); self.d().r.button(way, false); }
            self.d().r.pass(3000, "the page moves, and draws what comes into sight");
            let after = self.d().r.picture();
            moved = before.chunks_exact(3).zip(after.chunks_exact(3)).filter(|(a, b)| a != b).count();
            if moved > 20_000 { break; }
        }
        if !name.is_empty() { keep_picture(self.d(), &format!("{name}-down")); }
        (took, moved)
    }
    /// Goes through the leaves with Ctrl+Tab, from the tab before the first: how long the slowest took to show its title and its colour, and which never did.
    fn goes_through(&mut self, leaves: usize) -> (Duration, Vec<String>) {
        // Or the pointer lies over the dot whose colour is looked at.
        self.d().r.point(900, 600);
        let (mut slowest, mut bad) = (Duration::ZERO, vec![]);
        for n in 1..=leaves {
            self.d().keys("ctrl+tab");
            let (begun, title) = (Instant::now(), format!("\"Leaf {n:02}"));
            loop {
                if self.shows(&title) && self.d().r.colour(640, 500).iter().zip(colour_of(n)).all(|(a, b)| a.abs_diff(b) < 4) { slowest = slowest.max(begun.elapsed()); break; }
                if begun.elapsed() > Duration::from_secs(20) { keep_picture(self.d(), &format!("tab-{n:02}")); let t = self.title(); bad.push(format!("{n}: {t}")); break; }
                self.free();
            }
        }
        (slowest, bad)
    }
    /// Plays the film to its end and says what its title was then, and how many seconds that took.
    fn plays(&mut self, name: &str) -> Result<(String, f32), String> {
        if self.tab("file:///axiom/film.html", "Film ready", 30).is_none() { return Err(format!("the film never came: {}", self.title())); }
        self.d().r.click(640, 400, 1);
        let (begun, mut kept) = (Instant::now(), name.is_empty());
        while !self.shows("\"Film over") {
            if self.shows("\"Film broken") || self.shows("\"Film refused") || begun.elapsed() > Duration::from_secs(180) { return Err(self.title()); }
            if !kept && begun.elapsed() > Duration::from_secs(20) { keep_picture(self.d(), name); kept = true; }
            self.free();
            self.d().r.pass(500, "the film runs");
        }
        let (title, took) = (self.title(), begun.elapsed().as_secs_f32());
        let n: Vec<f64> = title.split(' ').filter_map(|w| w.parse().ok()).collect();
        if took <= 66.0 && n[2] > 1700.0 && n[1] <= n[2] / 10.0 { Ok((title, took)) } else { Err(format!("{title} after {took} s")) }
    }
    /// Takes two lines from a page to Notes, adds a letter and brings them back into a page's field. The number makes them different each time.
    fn to_notes_and_back(&mut self, n: usize, pictures: bool) -> Result<String, String> {
        if self.tab(&format!("file:///axiom/line.html?{n}"), "\"Line", 30).is_none() { return Err(format!("the page with the lines never came: {}", self.title())); }
        self.d().r.pass(1000, "the page draws what is chosen");
        self.d().keys("ctrl+c");
        if !self.within(10, |d| d.shows("\"Line copied")) { return Err("the page was never asked for its text".into()); }
        if pictures { keep_picture(self.d(), "clipboard-page"); }
        self.d().keys("ctrl+w");
        self.d().menu(NOTES);
        let at: Vec<u32> = self.d().r.until_line(|w| w.contains(" front ") && !w.contains(" program "), "Notes in front").split(' ').filter_map(|n| n.parse().ok()).collect();
        // All of what it has is replaced. With a letter that only Notes has added it can't be the page's own text that arrives.
        self.d().keys("ctrl+a ctrl+v x");
        if pictures { keep_picture(self.d(), "clipboard-notes"); }
        self.d().keys("ctrl+a ctrl+c");
        // Saved with its button, or AXIOM asks about it.
        self.d().r.click(at[1] + at[3] - 52, at[2] + 18, 1);
        self.d().keys("alt+f4");
        self.forward();
        if self.tab("file:///axiom/field.html", "\"Field", 30).is_none() { return Err(format!("the page with the field never came: {}", self.title())); }
        self.d().r.click(640, 500, 1);
        self.d().keys("ctrl+v");
        let wanted: String = format!("Grüße für 5 €\nzweite Zeile {n}x").bytes().map(|b| format!("{b:02x}")).collect();
        let there = self.within(10, |d| d.title() == format!("Field {wanted} - Brave"));
        if pictures { keep_picture(self.d(), "clipboard-field"); }
        if there { Ok(self.title()) } else { Err(format!("wanted {wanted}, got {}", self.title())) }
    }
    /// Loads the large file. Brave asks where it may go, as it does everywhere.
    fn fetches(&mut self, name: &str) -> Result<(), String> {
        if self.tab("http://127.0.0.1:8000/large.bin", "wants to save", 30).is_none() { return Err(format!("Brave never asked where it may go: {:?}", self.d().r.windows())); }
        self.d().r.pass(2000, "GTK draws its box");
        if !name.is_empty() { keep_picture(self.d(), name); }
        self.d().keys("ret");
        if self.within(20, |d| !d.shows("wants to save")) { Ok(()) } else { Err("the box stays".into()) }
    }
    /// Prints a page into a file.
    fn prints(&mut self, pictures: bool) -> Result<(), String> {
        if self.tab("file:///axiom/violets.html", "\"Violets", 30).is_none() { return Err(format!("the page never came: {}", self.title())); }
        self.d().keys("ctrl+p");
        self.d().r.pass(8000, "Brave never says when it has drawn what it would print");
        if pictures { keep_picture(self.d(), "pdf-print"); }
        self.d().keys("ret");
        if !self.within(30, |d| d.shows("\"Save File")) { return Err(format!("no box for the file: {:?}", self.d().r.windows())); }
        self.d().r.pass(2000, "GTK draws its box");
        if pictures { keep_picture(self.d(), "pdf-box"); }
        self.d().keys("ret");
        if !self.within(30, |d| !d.shows("\"Save File")) { return Err("the box stays".into()); }
        self.d().r.pass(8000, "the file is written");
        Ok(())
    }
    /// Waits for the script in the Terminal. Its window is behind Brave's.
    fn through(&mut self, what: &str) { while !self.d().r.windows().unwrap().iter().any(|w| w.contains(" term ") && w.ends_with("\" waits")) { self.free(); self.d().r.wait(what); std::thread::sleep(Duration::from_millis(200)); } }
    /// Closes Brave, turns AXIOM off, starts it again with the same files and gives back what this script prints there. AXIOM may have closed nothing, and Brave has to have been in its sandbox.
    fn over(&mut self, script: &str) -> String {
        self.free();
        self.d().keys("alt+f4");
        self.d().r.pass(2000, "with several tabs Brave asks first");
        if window(self.d()) { keep_picture(self.d(), "closing"); self.d().keys("ret"); }
        while window(self.d()) { self.d().r.wait("Brave's window to go"); }
        self.d().r.pass(3000, "Brave writes down what it knows before it ends");
        assert!(!self.shows(" message "), "there is a message: {:?}", self.d().r.windows());
        let mut d = self.d.take().unwrap();
        d.menu(0);
        let log = d.off("turning off after Brave");
        if let Ok(to) = std::env::var("AXIOM_PICTURES") { fs::write(format!("{to}/log.txt"), &log).unwrap(); }
        nothing_ended(&log);
        let t = inside_with(&format!("{}-after", self.said.item), &format!("cat /home/sandbox\n{script}"), &[], Some(&self.data)).replace('\r', "");
        has(&t, &["You are adequately sandboxed."]);
        let pages = all_shut_in(&t);
        self.note(format!("{pages} processes of pages shut in"));
        t
    }
}
impl Drop for Day { fn drop(&mut self) {
    if let (true, Some(d), Ok(to)) = (std::thread::panicking(), &self.d, std::env::var("AXIOM_PICTURES")) { let _ = fs::write(format!("{to}/log.txt"), d.log()); }
    self.d = None; for f in [&self.data, &self.disk] { let _ = fs::remove_file(f); }
} }

/// The last three are to spare.
const PAGES: [(&str, &str); 13] = [("en.wikipedia.org/wiki/Operating_system", "Operating system"), ("github.com/rust-lang/rust", "GitHub"), ("www.bbc.com/news", "BBC"), ("developer.mozilla.org", "MDN"), ("doc.rust-lang.org/book", "The Rust Programming Language"),
    ("www.openstreetmap.org", "OpenStreetMap"), ("archive.org", "Internet Archive"), ("news.ycombinator.com", "Hacker News"), ("duckduckgo.com/?q=weather", "DuckDuckGo"), ("www.youtube.com/watch?v=aqz-KE-bpKQ", "Big Buck Bunny"),
    ("www.rust-lang.org", "Rust Programming Language"), ("www.gutenberg.org", "Project Gutenberg"), ("www.kernel.org", "The Linux Kernel Archives")];
/// Ten pages from the Internet and three to spare, for those that want to know first whether a person is there. Whether their pictures and letters are right only somebody who looks can say.
#[test]
#[ignore = "by hand: needs the Internet and AXIOM_DAY=folder"]
fn day_pages() {
    let Some(mut day) = day("pages", 25, vec![], "", &[]) else { return };
    let mut bad = vec![];
    for (n, (address, title)) in PAGES.iter().enumerate() {
        let (took, moved) = day.visits(address, title, &format!("page-{:02}", n + 1));
        if n < 10 && (took.is_none() || moved <= 20_000) { bad.push(address); }
        let title = day.title();
        day.note(format!("{address}: {}, {moved} dots moved, \"{title}\"", took.map_or("no title".into(), |t| format!("{:.1} s", t.as_secs_f32()))));
        day.d().keys("ctrl+w");
    }
    day.over("");
    // One to spare takes the place of a page that asks for a person. Only somebody who looks can say that this was it.
    assert!(bad.is_empty(), "these didn't come or didn't move: {bad:?}");
    day.said.how = "passed";
}

/// A minute of a film with a tone.
fn film() -> Vec<u8> {
    let at = folder().join("film.webm");
    if !at.exists() {
        let to = folder().join("film-made.webm");
        let o = Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=30:duration=60", "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000:duration=60", "-ac", "2",
            "-c:v", "libvpx-vp9", "-b:v", "2M", "-deadline", "realtime", "-cpu-used", "8", "-row-mt", "1", "-c:a", "libopus"]).arg(&to).output().expect("ffmpeg makes the film");
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        fs::rename(to, &at).unwrap();
    }
    fs::read(at).unwrap()
}
const FILM: &str = r#"<!doctype html><title>Film comes</title><style>* { margin: 0 } body { background: #000 } video { width: 100% }</style><video id=v src=film.webm></video><script>
const says = w => { const q = v.getVideoPlaybackQuality(); document.title = `Film ${w} at ${v.currentTime.toFixed(1)} lost ${q.droppedVideoFrames} of ${q.totalVideoFrames}` }
v.oncanplay = () => { if (v.paused && v.currentTime == 0) says("ready") }
v.onended = () => says("over")
v.onerror = () => { document.title = "Film broken: " + v.error.message }
document.onclick = () => v.play().catch(e => { document.title = "Film refused: " + e })
setInterval(() => { if (!v.paused) says("runs") }, 1000)
</script>"#;
#[test]
#[ignore = "by hand: needs the Internet, ffmpeg and AXIOM_DAY=folder"]
fn day_video() {
    if !loud() { return; }
    let (file, card) = wav("video");
    let card: Vec<&str> = card.iter().map(|a| a.as_str()).collect();
    let Some(mut day) = day("video", 10, vec![("/axiom/film.html", FILM.into()), ("/axiom/film.webm", film())], "", &card) else { return };
    let (title, took) = day.plays("video").unwrap();
    day.note(format!("{title} after {took:.0} s"));
    day.over("");
    let all = heard(&file);
    let s = sounding(&all);
    let (long, tone) = (s.len() as f64 / 48000.0, hertz(s));
    day.note(format!("{long:.1} s of sound, {tone:.0} Hz"));
    // Where it was quiet for 2 ms or more, and how long: a tone of 440 Hz never is.
    let (mut holes, mut quiet) = (vec![], 0);
    for (i, f) in s.iter().enumerate() { if f[0].unsigned_abs() <= 50 { quiet += 1; } else { if quiet >= 96 { holes.push(format!("{:.1} s: {} ms", i as f64 / 48000.0, quiet / 48)); } quiet = 0; } }
    day.note(format!("{} holes {holes:?}", holes.len()));
    assert!(long >= 55.0 && (tone - 440.0).abs() < 9.0, "{long} s, {tone} Hz");
    day.said.how = "passed";
}

const MANY: usize = 50 << 20;
/// A file that can't be made smaller, and its SHA-256.
fn large() -> (Vec<u8>, String) {
    let mut b = vec![0; MANY];
    std::io::Read::read_exact(&mut fs::File::open("/dev/urandom").unwrap(), &mut b).unwrap();
    let sum = sha256(&b).iter().map(|b| format!("{b:02x}")).collect();
    (b, sum)
}
#[test]
#[ignore = "by hand: needs the Internet and AXIOM_DAY=folder"]
fn day_download() {
    let (b, sum) = large();
    let then = format!("until [ \"$(busybox stat -c %s /home/Downloads/large.bin 2> /dev/null)\" = {MANY} ]; do busybox sleep 0.5; done\n");
    let Some(mut day) = day("download", 8, vec![("/axiom/www/large.bin", b)], &then, &[]) else { return };
    let begun = Instant::now();
    day.fetches("download").unwrap();
    day.through("the download");
    day.note(format!("{:.1} s", begun.elapsed().as_secs_f32()));
    day.d().r.pass(3000, "Brave looks through what it has fetched");
    keep_picture(day.d(), "download-there");
    let t = day.over("busybox ls -l /home/Downloads\nbusybox sha256sum /home/Downloads/large.bin\n");
    assert!(t.contains(&sum), "{t}");
    day.said.how = "passed";
}

const LEAVES: usize = 30;
fn leaf(n: usize) -> Vec<u8> {
    let ([r, g, b], text) = (colour_of(n), "<p>A page has words, and people read them. ".repeat(200));
    format!("<!doctype html><title>Leaf {n:02}</title><style>body {{ margin: 0 }} div {{ height: 700px; background: rgb({r},{g},{b}) }}</style><div></div>{text}<script>const held = new Uint8Array(5 << 20).fill({n})</script>").into_bytes()
}
/// Different ones, and far enough from each other to be told apart.
fn colour_of(n: usize) -> [u8; 3] { [30 + (n % 5) as u8 * 50, 30 + (n / 5) as u8 * 35, 140] }
#[test]
#[ignore = "by hand: needs the Internet and AXIOM_DAY=folder"]
fn day_tabs() {
    let names: Vec<_> = (1..=LEAVES).map(|n| format!("/axiom/p/{n:02}.html")).collect();
    let files = names.iter().enumerate().map(|(i, at)| (at.as_str(), leaf(i + 1))).collect();
    let Some(mut day) = day("tabs", 20, files, "", &[]) else { return };
    let none = day.free();
    day.note(format!("{none} MB free without them"));
    for n in 1..=LEAVES {
        let took = day.tab(&format!("file:///axiom/p/{n:02}.html"), &format!("\"Leaf {n:02}"), 60);
        assert!(took.is_some(), "tab {n} never came: {:?}", day.d().r.windows());
        if n % 10 == 0 { let f = day.free(); day.note(format!("{f} MB with {n}")); }
    }
    keep_picture(day.d(), "tabs");
    // The first of all is the one that Brave opened itself.
    day.d().keys("ctrl+tab");
    day.d().r.pass(1000, "that page has no title that is known here");
    let (slowest, bad) = day.goes_through(LEAVES);
    day.note(format!("the slowest was there after {:.1} s", slowest.as_secs_f32()));
    if !bad.is_empty() { day.note(format!("not there: {bad:?}")); }
    day.over("");
    assert!(bad.is_empty(), "{bad:?}");
    day.said.how = "passed";
}

/// Whether this computer's `pdftotext` finds the page's words in a PDF on AXIOM's disk, and how large that is.
fn has_words(at: &str, data: &Path) -> u64 {
    let pdf = temp("day.pdf");
    fs::write(&pdf, kept("pdf-file", at, data)).unwrap();
    let o = Command::new("pdftotext").arg(&pdf).arg("-").output().expect("pdftotext reads it");
    // Where a line of the page ends is no fault.
    let text = String::from_utf8_lossy(&o.stdout).split_whitespace().collect::<Vec<_>>().join(" ");
    let size = fs::metadata(&pdf).unwrap().len();
    let _ = fs::remove_file(pdf);
    assert!(o.status.success() && text.contains(WORDS), "{text}\n{}", String::from_utf8_lossy(&o.stderr));
    size
}
const WORDS: &str = "Seventeen violets stand beside the harbour";
fn violets() -> Vec<u8> { format!("<!doctype html><title>Violets</title><h1>{WORDS}</h1>{}", "<p>More about them. ".repeat(100)).into_bytes() }
#[test]
#[ignore = "by hand: needs the Internet, pdftotext and AXIOM_DAY=folder"]
fn day_pdf() {
    let Some(mut day) = day("pdf", 8, vec![("/axiom/violets.html", violets())], "", &[]) else { return };
    day.prints(true).unwrap();
    let t = day.over("echo LIST\nbusybox find /home -name '*.pdf'\necho OVER\n");
    let at = part(&t, "LIST", "OVER").trim().to_string();
    assert!(at.ends_with(".pdf") && !at.contains('\n'), "one PDF was to be there: {at}");
    let size = has_words(&at, &day.data);
    day.note(format!("{at}, {size} bytes"));
    day.said.how = "passed";
}

const LINES: &str = "<!doctype html><meta charset=utf-8><title>Line</title><style>pre { font-size: 40px }</style><pre id=p>Grüße für 5 €\nzweite Zeile </pre><script>p.append(location.search.slice(1)); onload = () => getSelection().selectAllChildren(p); document.oncopy = () => { document.title = 'Line copied' }</script>";
const FIELD: &str = "<!doctype html><meta charset=utf-8><title>Field</title><style>* { margin: 0 } textarea { width: 100vw; height: 100vh; font-size: 40px }</style><textarea id=t></textarea><script>t.oninput = () => { document.title = 'Field ' + [...new TextEncoder().encode(t.value)].map(b => b.toString(16).padStart(2, '0')).join('') }</script>";
#[test]
#[ignore = "by hand: needs the Internet and AXIOM_DAY=folder"]
fn day_clipboard() {
    let Some(mut day) = day("clipboard", 8, vec![("/axiom/line.html", LINES.into()), ("/axiom/field.html", FIELD.into())], "", &[]) else { return };
    let title = day.to_notes_and_back(1, true).unwrap();
    day.note(title);
    day.over("");
    day.said.how = "passed";
}

/// A page that says in its title that it was clicked, and then what the script in the Terminal has counted: the KB in `/home` and in `/var/tmp`, the programs, and the bytes of the download and of the PDF.
const CLICK: &str = "<!doctype html><title>Click 0</title><body style='height: 100vh; margin: 0; background: #246'><script>let n = 0; onpointerdown = async () => { const m = ++n; document.title = 'Click ' + m; let t = 'nothing'; try { t = (await (await fetch('state', { cache: 'no-store' })).text()).trim() } catch (e) {} if (m == n) document.title = `Click ${m} is ${t}` }</script>";
struct Minute { at: f64, free: u64, home: u64, tmp: u64, click: f64 }
fn median(mut v: Vec<f64>) -> f64 { v.sort_by(f64::total_cmp); v[v.len() / 2] }
impl Day {
    /// Back to the page that is clicked, the last of the tabs that stay.
    fn home(&mut self) -> bool {
        for n in 0..5 {
            // A second Ctrl+W before the first was heard would close this page too.
            if self.within(if n == 0 { 1 } else { 5 }, |d| d.title().starts_with("Click")) { return true; }
            if n > 1 { self.d().keys("esc"); }
            let leaf = self.title().starts_with("Leaf");
            self.d().keys(if leaf { "ctrl+9" } else { "ctrl+w" });
        }
        false
    }
    /// A click on that page, and what the page says then.
    fn clicks(&mut self, n: usize) -> (f64, Vec<u64>) {
        self.d().r.point(640, 500);
        let (begun, title) = (Instant::now(), format!("\"Click {n}"));
        self.d().r.button("left", true);
        while !self.shows(&title) { assert!(begun.elapsed() < Duration::from_secs(60), "the page didn't hear click {n}: {}", self.title()); }
        let took = begun.elapsed().as_secs_f64();
        self.d().r.button("left", false);
        assert!(self.within(20, |d| d.title().contains(" is ")), "the page never heard what there is: {}", self.title());
        let title = self.title();
        let said: Vec<u64> = title.split(" is ").nth(1).unwrap().split(' ').map_while(|n| n.parse().ok()).collect();
        assert_eq!(said.len(), 5, "{title}");
        (took, said)
    }
}
#[test]
#[ignore = "by hand: takes 8 hours and needs the Internet, ffmpeg, pdftotext and AXIOM_DAY=folder"]
fn day_long() {
    use std::io::Write;
    const ROUNDS: usize = 6;
    let of = |name: &str, usual: u64| std::env::var(name).map_or(usual, |n| n.parse().unwrap());
    let (hours, round) = (of("AXIOM_DAY_HOURS", 8) as usize, of("AXIOM_DAY_ROUND", 10));
    let (b, sum) = large();
    // What is older than five rounds goes before the hour's next download and PDF come.
    let then = format!(r#"busybox mkdir -p /tmp/s
busybox cp /axiom/click.html /tmp/s/index.html
busybox httpd -p 8001 -h /tmp/s
( while :; do
    busybox find /home/Downloads -type f -mmin +{} -exec busybox rm -f {{}} ';' 2> /dev/null
    size() {{ busybox stat -c %s "$1" 2> /dev/null || echo 0; }}
    set -- $(busybox du -sk /home) $(busybox du -sk /var/tmp)
    echo $1 $3 $(busybox ls -d /proc/[0-9]* | busybox wc -l) $(size /home/Downloads/large.bin) $(size /home/Downloads/Violets.pdf) > /tmp/s/new
    busybox mv /tmp/s/new /tmp/s/state
    busybox sleep 15
done ) > /dev/null 2>&1 &
"#, 5 * round);
    let names: Vec<_> = (1..=8).map(|n| format!("/axiom/p/{n:02}.html")).collect();
    let mut files: Vec<(&str, Vec<u8>)> = names.iter().enumerate().map(|(i, at)| (at.as_str(), leaf(i + 1))).collect();
    files.extend([("/axiom/www/large.bin", b), ("/axiom/click.html", CLICK.into()), ("/axiom/film.html", FILM.into()), ("/axiom/film.webm", film()), ("/axiom/line.html", LINES.into()), ("/axiom/field.html", FIELD.into()), ("/axiom/violets.html", violets())]);
    // The sound goes nowhere, at the speed at which it would be heard.
    let card = axiom_host::sound("none");
    let card: Vec<&str> = if axiom_host::has_sound() { card.iter().map(|a| a.as_str()).collect() } else { vec![] };
    let Some(mut day) = day("long", 20, files, &then, &card) else { return };
    // With the one that Brave opened itself these are ten.
    for n in 1..=8 { assert!(day.tab(&format!("file:///axiom/p/{n:02}.html"), &format!("\"Leaf {n:02}"), 60).is_some(), "{}", day.title()); }
    assert!(day.tab("http://127.0.0.1:8001/", "\"Click 0", 60).is_some(), "{}", day.title());
    day.d().r.pass(3000, "Brave leaves out a click on a page that it hasn't drawn yet");
    let mut table = fs::File::create(std::env::var_os("AXIOM_PICTURES").map_or_else(folder, PathBuf::from).join("long.tsv")).unwrap();
    writeln!(table, "seconds\tfree MB\thome KB\tvar-tmp KB\tprograms\tclick ms").unwrap();
    let (begun, mut all, mut failed) = (Instant::now(), Vec::<Minute>::new(), std::collections::BTreeMap::<&str, (u32, u32, u32)>::new());
    let mut minute = |day: &mut Day, all: &mut Vec<Minute>| -> Vec<u64> {
        // Long enough for all of one item. Whoever waits longer hangs, and the test says so.
        day.d().r.end = Instant::now() + Duration::from_secs(600);
        assert!(day.home(), "the page to click never came back: {:?}", day.d().r.windows());
        let (click, said) = day.clicks(all.len() + 1);
        let free = day.free();
        let m = Minute { at: begun.elapsed().as_secs_f64(), free, home: said[0], tmp: said[1], click };
        writeln!(table, "{:.0}\t{free}\t{}\t{}\t{}\t{:.0}", m.at, m.home, m.tmp, said[2], click * 1000.0).unwrap();
        all.push(m);
        nothing_ended(&day.d().log());
        said
    };
    for turn in 0..hours * ROUNDS {
        let hourly = turn % ROUNDS == ROUNDS - 1;
        for item in ["page", "leaf", "film", "notes", "download", "pdf"] {
            if matches!(item, "download" | "pdf") && !hourly { continue; }
            let said = minute(&mut day, &mut all);
            let (address, title) = PAGES[turn % 10];
            let how = match item {
                "page" => match day.visits(address, title, "") { (Some(t), moved) if moved > 20_000 => Ok(format!("{address} {:.1} s", t.as_secs_f32())), (t, moved) => Err(format!("{address} {t:?}, {moved} dots moved")) },
                "leaf" => day.tab("file:///axiom/violets.html", "\"Violets", 30).map(|t| format!("{:.1} s", t.as_secs_f32())).ok_or_else(|| day.title()),
                "film" => day.plays("").map(|(t, s)| format!("{t} after {s:.0} s")),
                "notes" => day.to_notes_and_back(turn + 1, false),
                "download" if said[3] != 0 => Err(format!("the one before is still there: {} bytes", said[3])),
                "pdf" if said[4] != 0 => Err(format!("the one before is still there: {} bytes", said[4])),
                "download" => day.fetches("").and_then(|_| {
                    for _ in 0..8 { day.d().r.pass(8000, "the script counts only now and then"); if minute(&mut day, &mut all)[3] == MANY as u64 { return Ok("50 MB".into()); } }
                    Err("it isn't there".into())
                }),
                _ => day.prints(false).and_then(|_| {
                    for _ in 0..4 { day.d().r.pass(8000, "the script counts only now and then"); let n = minute(&mut day, &mut all)[4]; if n > 1000 { return Ok(format!("{n} bytes")); } }
                    Err("it isn't there".into())
                }),
            };
            println!("  {:6.0} s, turn {turn}, {item}: {how:?}", begun.elapsed().as_secs_f32());
            let f = failed.entry(item).or_default();
            f.0 += 1;
            if how.is_ok() { f.2 = 0; } else { (f.1, f.2) = (f.1 + 1, f.2 + 1); keep_picture(day.d(), &format!("long-{turn:02}-{item}")); }
            assert!(f.2 < 2, "{item} failed twice in a row: {how:?}");
        }
        if hourly {
            minute(&mut day, &mut all);
            keep_picture(day.d(), &format!("long-hour-{}", turn / ROUNDS + 1));
            // The tabs that nobody looked at are still there, and no more: behind the last one is the page that is clicked.
            day.d().keys("ctrl+tab");
            day.d().r.pass(1000, "Brave's own first page has no title that is known here");
            let (slowest, bad) = day.goes_through(8);
            day.d().keys("ctrl+tab");
            assert!(bad.is_empty() && day.within(5, |d| d.title().starts_with("Click")), "not all tabs are still there: {bad:?}, {}", day.title());
            println!("  {:6.0} s, turn {turn}, the tabs: the slowest after {:.1} s", begun.elapsed().as_secs_f32(), slowest.as_secs_f32());
        }
        let end = Duration::from_secs(round * 60 * (turn as u64 + 1));
        while begun.elapsed() < end {
            minute(&mut day, &mut all);
            std::thread::sleep(end.saturating_sub(begun.elapsed()).min(Duration::from_secs(60)));
        }
    }
    minute(&mut day, &mut all);
    for (item, (times, bad, _)) in &failed { day.note(format!("{item} {} of {times}", times - bad)); }
    let hour = |n: usize, of: fn(&Minute) -> f64| { let long = (round * 60) as f64 * ROUNDS as f64; median(all.iter().filter(|m| (m.at / long) as usize == n).map(of).collect()) };
    let (free, files, click) = (|m: &Minute| m.free as f64, |m: &Minute| (m.home + m.tmp) as f64 / 1024.0, |m: &Minute| m.click);
    for n in 0..hours { day.note(format!("hour {}: {:.0} MB free, {:.0} MB of files, a click {:.0} ms", n + 1, hour(n, free), hour(n, files), hour(n, click) * 1000.0)); }
    let slowest = all.iter().map(|m| m.click).fold(0.0, f64::max);
    day.note(format!("the slowest click {slowest:.1} s"));
    day.d().r.end = Instant::now() + Duration::from_secs(600);
    let t = day.over("busybox sha256sum /home/Downloads/large.bin\n");
    assert!(t.contains(&sum), "{t}");
    has_words("/home/Downloads/Violets.pdf", &day.data);
    assert!(slowest <= 10.0 && hour(hours - 1, click) <= 2.0 * hour(0, click), "clicks became slow");
    if hours > 2 {
        let (then, now) = (hour(1, free), hour(hours - 1, free));
        assert!(now >= 0.9 * then, "less and less memory is free: {then:.0} MB in the second hour, {now:.0} in the last, and the files grew by {:.0}", hour(hours - 1, files) - hour(1, files));
        // Files that were needed once may stay. What they grow by in the last three hours says whether it ends.
        assert!(hour(hours - 1, files) - hour(hours - 3, files) <= 0.1 * then, "the files grow without end");
    }
    // Fewer hours can't say whether something grows.
    day.said.how = if hours >= 8 && round >= 10 { "passed" } else { "tried" };
}
