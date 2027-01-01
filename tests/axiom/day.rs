//! A day in Brave (46, stage 9): the real one, from its makers, used as a person would. All by hand, because it needs the Internet, 3 GB of room and this computer's `ffmpeg` and `pdftotext`:
//! `AXIOM_DAY=folder AXIOM_PICTURES=folder cargo test --test axiom day_ -- --ignored --nocapture --test-threads=1`. Brave is installed once, onto a save disk in `AXIOM_DAY`, and every test uses a copy.
//! Each prints a line, `DAY item | passed or failed | numbers`. What counts as passed is in the spec.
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
struct Said { item: &'static str, version: String, numbers: Vec<String>, least: u64, passed: bool }
impl Drop for Said { fn drop(&mut self) { println!("DAY {} | {} | {}; at least {} MB free; Brave {}", self.item, if self.passed { "passed" } else { "failed" }, self.numbers.join(", "), self.least, self.version); } }
/// What `/proc` says of every page's process: its rights, its filter and its room for numbers, and that of the Terminal. Such a process is alone in a room inside the zygote's room.
const PROC: &str = r#"room() { busybox readlink /proc/$1/ns/pid; }
own=$(room self)
for p in /proc/[0-9]*; do n=${p#/proc/}; up=$(busybox sed -n 's/^PPid:.//p' $p/status 2> /dev/null); mine=$(room $n); above=$(room $up)
    busybox grep -q brave $p/cmdline 2> /dev/null && [ -n "$above" ] && [ "$mine" != "$own" ] && [ "$above" != "$own" ] && [ "$above" != "$mine" ] || continue
    echo page $(busybox sed -n 's/^CapEff:.//p;s/^Seccomp:.//p' $p/status) $mine $own >> /home/sandbox; done
"#;
struct Day { d: Option<Desk>, said: Said, data: PathBuf, disk: PathBuf }
/// AXIOM with Brave open, started from the menu. `files` are on the start-up disk, and what is in `/axiom/www` comes from a server on port 8000 too. Brave has said by then that its sandbox is on.
/// `then` is for a script that goes on in the Terminal after that; `through` waits for it.
fn day(item: &'static str, minutes: u64, files: Vec<(&str, Vec<u8>)>, then: &str, more: &[&str]) -> Option<Day> {
    if !ready() { return None; }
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
    let mut day = Day { d: Some(d), said: Said { item, version, numbers: vec![], least: u64::MAX, passed: false }, data, disk };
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
    /// Brave's title, without what it adds.
    fn title(&mut self) -> String { let all = self.d().r.windows().unwrap(); all.iter().rev().find(|w| w.contains(" program ")).and_then(|w| w.split('"').nth(1)).unwrap_or("").to_string() }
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
            if typed.elapsed() > Duration::from_secs(20) && self.shows("\"New Tab") { println!("  typed again: {address}"); self.d().keys("ctrl+l"); self.d().keys(&keys); typed = Instant::now(); }
            self.free();
            self.d().r.wait(title);
            std::thread::sleep(Duration::from_millis(100));
        }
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
        // The graphics process ends twice at the start, because there is no `libGL.so.1`, and Brave goes on without it.
        let bad: Vec<_> = log.lines().filter(|l| ["no memory left", "fault vec", "ended by its own filter", "panic"].iter().any(|w| l.contains(w))).collect();
        assert!(bad.is_empty(), "something ended: {bad:#?}");
        let t = inside_with(&format!("{}-after", self.said.item), &format!("cat /home/sandbox\n{script}"), &[], Some(&self.data)).replace('\r', "");
        has(&t, &["You are adequately sandboxed."]);
        let pages: Vec<Vec<&str>> = t.lines().filter_map(|l| l.strip_prefix("page ")).map(|l| l.split(' ').collect()).collect();
        assert!(!pages.is_empty() && pages.iter().all(|p| p.len() == 4 && p[0].chars().all(|c| c == '0') && p[1] == "2" && p[2] != p[3]), "a page's process isn't behind all of it: {pages:?}");
        t
    }
}
impl Drop for Day { fn drop(&mut self) {
    if let (true, Some(d), Ok(to)) = (std::thread::panicking(), &self.d, std::env::var("AXIOM_PICTURES")) { let _ = fs::write(format!("{to}/log.txt"), d.log()); }
    self.d = None; for f in [&self.data, &self.disk] { let _ = fs::remove_file(f); }
} }

/// Ten pages from the Internet and three to spare, for those that want to know first whether a person is there. Whether their pictures and letters are right only somebody who looks can say.
#[test]
#[ignore = "by hand: needs the Internet and AXIOM_DAY=folder"]
fn day_pages() {
    let Some(mut day) = day("pages", 25, vec![], "", &[]) else { return };
    let pages = [("en.wikipedia.org/wiki/Operating_system", "Operating system"), ("github.com/rust-lang/rust", "GitHub"), ("www.bbc.com/news", "BBC"), ("developer.mozilla.org", "MDN"), ("doc.rust-lang.org/book", "The Rust Programming Language"),
        ("www.openstreetmap.org", "OpenStreetMap"), ("archive.org", "Internet Archive"), ("news.ycombinator.com", "Hacker News"), ("duckduckgo.com/?q=weather", "DuckDuckGo"), ("www.youtube.com/watch?v=aqz-KE-bpKQ", "Big Buck Bunny"),
        ("www.rust-lang.org", "Rust Programming Language"), ("www.gutenberg.org", "Project Gutenberg"), ("www.kernel.org", "The Linux Kernel Archives")];
    let mut good = 0;
    for (n, (address, title)) in pages.iter().enumerate() {
        let took = day.tab(address, title, 60);
        day.d().r.pass(8000, "pictures come after the title");
        let name = format!("page-{:02}", n + 1);
        keep_picture(day.d(), &name);
        let before = day.d().r.picture();
        day.d().r.point(640, 500);
        for _ in 0..5 { day.d().r.button("wheel-down", true); day.d().r.button("wheel-down", false); }
        day.d().r.pass(3000, "the page moves, and draws what comes into sight");
        let after = day.d().r.picture();
        keep_picture(day.d(), &format!("{name}-down"));
        let moved = before.chunks_exact(3).zip(after.chunks_exact(3)).filter(|(a, b)| a != b).count();
        if took.is_some() && moved > 20_000 { good += 1; }
        let title = day.title();
        day.note(format!("{address}: {}, {moved} dots moved, \"{title}\"", took.map_or("no title".into(), |t| format!("{:.1} s", t.as_secs_f32()))));
        day.d().keys("ctrl+w");
    }
    day.over("");
    assert!(good >= 10, "only {good} pages came and moved");
    day.said.passed = true;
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
    assert!(day.tab("file:///axiom/film.html", "Film ready", 30).is_some(), "{}", day.title());
    day.d().r.click(640, 400, 1);
    let begun = Instant::now();
    let mut kept = false;
    while !day.shows("\"Film over") && begun.elapsed() < Duration::from_secs(180) {
        assert!(!day.shows("\"Film broken") && !day.shows("\"Film refused"), "{}", day.title());
        if !kept && begun.elapsed() > Duration::from_secs(20) { keep_picture(day.d(), "video"); kept = true; }
        day.free();
        day.d().r.pass(500, "the film runs");
    }
    let title = day.title();
    let begun_to_end = begun.elapsed().as_secs_f32();
    day.note(format!("{title} after {begun_to_end:.0} s"));
    day.over("");
    let all = heard(&file);
    let s = sounding(&all);
    let (long, tone) = (s.len() as f64 / 48000.0, hertz(s));
    day.note(format!("{long:.1} s of sound, {tone:.0} Hz"));
    let n: Vec<f64> = title.split(' ').filter_map(|w| w.parse().ok()).collect();
    assert!(begun_to_end <= 66.0, "{begun_to_end} s");
    assert!(title.starts_with("Film over") && n[2] > 1700.0 && n[1] <= n[2] / 10.0, "{title}");
    assert!(long >= 55.0 && (tone - 440.0).abs() < 9.0, "{long} s, {tone} Hz");
    day.said.passed = true;
}

#[test]
#[ignore = "by hand: needs the Internet and AXIOM_DAY=folder"]
fn day_download() {
    const MANY: usize = 50 << 20;
    let mut b = vec![0; MANY];
    std::io::Read::read_exact(&mut fs::File::open("/dev/urandom").unwrap(), &mut b).unwrap();
    let sum: String = sha256(&b).iter().map(|b| format!("{b:02x}")).collect();
    let then = format!("until [ \"$(busybox stat -c %s /home/Downloads/large.bin 2> /dev/null)\" = {MANY} ]; do busybox sleep 0.5; done\n");
    let Some(mut day) = day("download", 8, vec![("/axiom/www/large.bin", b)], &then, &[]) else { return };
    let begun = Instant::now();
    // Brave asks where it may go, as it does everywhere.
    assert!(day.tab("http://127.0.0.1:8000/large.bin", "wants to save", 30).is_some(), "{:?}", day.d().r.windows());
    day.d().r.pass(2000, "GTK draws its box");
    keep_picture(day.d(), "download");
    day.d().keys("ret");
    day.through("the download");
    day.note(format!("{:.1} s", begun.elapsed().as_secs_f32()));
    day.d().r.pass(3000, "Brave looks through what it has fetched");
    keep_picture(day.d(), "download-there");
    let t = day.over("busybox ls -l /home/Downloads\nbusybox sha256sum /home/Downloads/large.bin\n");
    assert!(t.contains(&sum), "{t}");
    day.said.passed = true;
}

const LEAVES: usize = 30;
/// Different ones, and far enough from each other to be told apart.
fn colour_of(n: usize) -> [u8; 3] { [30 + (n % 5) as u8 * 50, 30 + (n / 5) as u8 * 35, 140] }
#[test]
#[ignore = "by hand: needs the Internet and AXIOM_DAY=folder"]
fn day_tabs() {
    let (names, text) = ((1..=LEAVES).map(|n| format!("/axiom/p/{n:02}.html")).collect::<Vec<_>>(), "<p>A page has words, and people read them. ".repeat(200));
    let files = names.iter().enumerate().map(|(i, at)| {
        let [r, g, b] = colour_of(i + 1);
        (at.as_str(), format!("<!doctype html><title>Leaf {:02}</title><style>body {{ margin: 0 }} div {{ height: 700px; background: rgb({r},{g},{b}) }}</style><div></div>{text}<script>const held = new Uint8Array(5 << 20).fill({i} + 1)</script>", i + 1).into_bytes())
    }).collect();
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
    let (mut slowest, mut bad) = (Duration::ZERO, vec![]);
    for n in 1..=LEAVES {
        day.d().keys("ctrl+tab");
        let (begun, title) = (Instant::now(), format!("\"Leaf {n:02}"));
        loop {
            if day.shows(&title) && day.d().r.colour(640, 500).iter().zip(colour_of(n)).all(|(a, b)| a.abs_diff(b) < 4) { slowest = slowest.max(begun.elapsed()); break; }
            if begun.elapsed() > Duration::from_secs(20) { keep_picture(day.d(), &format!("tab-{n:02}")); let t = day.title(); bad.push(format!("{n}: {t}")); break; }
            day.free();
        }
    }
    day.note(format!("the slowest was there after {:.1} s", slowest.as_secs_f32()));
    if !bad.is_empty() { day.note(format!("not there: {bad:?}")); }
    day.over("");
    assert!(bad.is_empty(), "{bad:?}");
    day.said.passed = true;
}

#[test]
#[ignore = "by hand: needs the Internet, pdftotext and AXIOM_DAY=folder"]
fn day_pdf() {
    const WORDS: &str = "Seventeen violets stand beside the harbour";
    let page = format!("<!doctype html><title>Violets</title><h1>{WORDS}</h1>{}", "<p>More about them. ".repeat(100));
    let Some(mut day) = day("pdf", 8, vec![("/axiom/violets.html", page.into_bytes())], "", &[]) else { return };
    assert!(day.tab("file:///axiom/violets.html", "\"Violets", 30).is_some(), "{}", day.title());
    day.d().keys("ctrl+p");
    day.d().r.pass(8000, "Brave never says when it has drawn what it would print");
    keep_picture(day.d(), "pdf-print");
    let windows = day.d().r.windows().unwrap().len();
    day.d().keys("ret");
    while day.d().r.windows().unwrap().len() <= windows { day.d().r.wait("the box for the file"); }
    day.d().r.pass(2000, "GTK draws its box");
    keep_picture(day.d(), "pdf-box");
    day.d().keys("ret");
    while day.d().r.windows().unwrap().len() > windows { day.d().r.wait("the box to go"); }
    day.d().r.pass(8000, "the file is written");
    let t = day.over("echo LIST\nbusybox find /home -name '*.pdf'\necho OVER\n");
    let at = part(&t, "LIST", "OVER").trim().to_string();
    assert!(at.ends_with(".pdf") && !at.contains('\n'), "one PDF was to be there: {at}");
    let pdf = temp("day.pdf");
    fs::write(&pdf, kept("pdf-file", &at, &day.data)).unwrap();
    let o = Command::new("pdftotext").arg(&pdf).arg("-").output().expect("pdftotext reads it");
    // Where a line of the page ends is no fault.
    let text = String::from_utf8_lossy(&o.stdout).split_whitespace().collect::<Vec<_>>().join(" ");
    let size = fs::metadata(&pdf).unwrap().len();
    let _ = fs::remove_file(pdf);
    day.note(format!("{at}, {size} bytes"));
    assert!(o.status.success() && text.contains(WORDS), "{text}\n{}", String::from_utf8_lossy(&o.stderr));
    day.said.passed = true;
}

#[test]
#[ignore = "by hand: needs the Internet and AXIOM_DAY=folder"]
fn day_clipboard() {
    const LINE_PAGE: &str = "<!doctype html><meta charset=utf-8><title>Line</title><style>pre { font-size: 40px }</style><pre id=p>Grüße für 5 €\nzweite Zeile</pre><script>onload = () => getSelection().selectAllChildren(p); document.oncopy = () => { document.title = 'Line copied' }</script>";
    const FIELD: &str = "<!doctype html><meta charset=utf-8><title>Field</title><style>* { margin: 0 } textarea { width: 100vw; height: 100vh; font-size: 40px }</style><textarea id=t></textarea><script>t.oninput = () => { document.title = 'Field ' + [...new TextEncoder().encode(t.value)].map(b => b.toString(16).padStart(2, '0')).join('') }</script>";
    let Some(mut day) = day("clipboard", 8, vec![("/axiom/line.html", LINE_PAGE.into()), ("/axiom/field.html", FIELD.into())], "", &[]) else { return };
    assert!(day.tab("file:///axiom/line.html", "\"Line", 30).is_some());
    day.d().r.pass(1000, "the page draws what is chosen");
    day.d().keys("ctrl+c");
    while !day.shows("\"Line copied") { day.d().r.wait("the page to be asked for its text"); }
    keep_picture(day.d(), "clipboard-page");
    day.d().menu(NOTES);
    day.d().r.until_line(|w| w.contains(" front ") && !w.contains(" program "), "Notes in front");
    day.d().keys("ctrl+v x");
    keep_picture(day.d(), "clipboard-notes");
    // With a letter that only Notes has added it can't be the page's own text that arrives.
    day.d().keys("ctrl+a ctrl+c");
    // Or AXIOM asks about it before it turns off. The button is where Notes has it in a window of the size it opens with.
    day.d().r.click(952, 229, 1);
    day.forward();
    assert!(day.tab("file:///axiom/field.html", "\"Field", 30).is_some());
    day.d().r.click(640, 500, 1);
    day.d().keys("ctrl+v");
    let wanted: String = "Grüße für 5 €\nzweite Zeilex".bytes().map(|b| format!("{b:02x}")).collect();
    let begun = Instant::now();
    while !day.shows("\"Field ") && begun.elapsed() < Duration::from_secs(10) { day.d().r.wait("the text in the field"); }
    while day.title().split(' ').nth(1).is_none_or(|t| t.len() < 4) && begun.elapsed() < Duration::from_secs(10) { day.d().r.wait("the text in the field"); }
    keep_picture(day.d(), "clipboard-field");
    let title = day.title();
    day.note(title.clone());
    assert!(title.contains(&wanted), "wanted {wanted}");
    day.over("");
    day.said.passed = true;
}
