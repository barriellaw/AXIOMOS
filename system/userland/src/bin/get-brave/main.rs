//! `/axiom/get-brave`: fetches Brave from its makers and installs it, when a person clicks on `Install` (46). AXIOM may not pass Brave on, so nothing of it is on AXIOM's disk.
//! With `--start`, as the desktop calls it, it shows a window only when there is something to ask. With `--open` it starts Brave. `index.rs` reads what Brave's server says.
//! Whom it believes are files in `/axiom`, as for `fetch`: whoever can write there can change that, until 50 and 51 every program.
mod index;
use crypto::{Sum, signed::{Keys, signed}};
use index::{ABOUT, Brave, MB, MOST, PACKAGES, RELEASE, lacks, later, latest, mb, named};
use std::{fs::{self, File}, io::{self, Read}, os::unix::process::CommandExt, path::{Path, PathBuf}, process::{Command, Stdio}, sync::Mutex, thread, time::{Duration, Instant}};
use userland::{apps, begin::begin, kit::{self, Ui}, picture::png, squeeze, syscall};

const KEYS: &str = "/axiom/brave.keys";
const ADDRESS: &str = "/axiom/brave.address";
const APP: &str = "/apps/brave";
/// Nothing in `/tmp` is saved, so turning off in the middle leaves nothing.
const WORK: &str = "/tmp/get-brave";
/// There when a person said `Not now`.
const NO: &str = "/var/lib/axiom/get-brave";
const TERMS: &str = "https://brave.com/terms-of-use/";
const ODD: &str = "AXIOM can't read the list that Brave's server sent. Nothing was installed.";

/// What the window shows. `Work`: how much of it is done, and whether it may still be stopped.
enum Now { Ask { new: Option<Brave>, short: Option<String>, open: bool }, Work { what: String, done: (u64, u64), may_stop: bool, stop: bool }, Wrong(String), Ready(String) }
static NOW: Mutex<Now> = Mutex::new(Now::Wrong(String::new()));
fn show(n: Now) { *NOW.lock().unwrap() = n; kit::ring(); }
/// Says what is done now. An error, without words: the person wants to stop, and may until `last`.
fn say(what: &str, done: (u64, u64), last: bool) -> Result<(), String> {
    let mut n = NOW.lock().unwrap();
    if matches!(*n, Now::Work { stop: true, .. }) { return Err(String::new()); }
    *n = Now::Work { what: what.into(), done, may_stop: !last, stop: false };
    drop(n);
    kit::ring();
    Ok(())
}

/// The version that is installed: only if the menu shows it too.
fn installed() -> Option<String> {
    let b = fs::read(format!("{APP}/App")).ok()?;
    let a = apps::parse("brave", &b)?;
    Path::new(a.start).is_file().then(|| a.version.into())
}
/// Takes away versions that `App` doesn't name: AXIOM was turned off in the middle. What isn't called like a version isn't ours.
fn tidy() {
    let app = fs::read(format!("{APP}/App"));
    let keep = match &app { Ok(b) => match apps::parse("brave", b) { Some(a) => Some(a.version), None => return }, Err(e) if e.kind() == io::ErrorKind::NotFound => None, Err(_) => return };
    for e in fs::read_dir(APP).into_iter().flatten().flatten() {
        let name = e.file_name();
        if name.to_str().is_some_and(|n| index::is_version(n) && Some(n) != keep) && e.file_type().is_ok_and(|t| t.is_dir()) { let _ = fs::remove_dir_all(e.path()); }
    }
    if keep.is_none() { let _ = fs::remove_dir(APP); }
}
fn is_open() -> bool { fs::read_dir("/proc").into_iter().flatten().flatten().any(|e| fs::read_link(e.path().join("exe")).is_ok_and(|p| p.starts_with(APP))) }

/// How much can be kept where apps are, how much memory is free, and whether apps are still there after turning off.
fn room() -> (u64, u64, bool) {
    const IN_MEMORY: u64 = 0x0102_1994;
    let mut s = [0u64; 32];
    let ok = [c"/apps", c"/"].iter().any(|p| syscall(137, [p.as_ptr() as u64, s.as_mut_ptr() as u64, 0, 0, 0, 0]) >= 0);
    let t = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let free = t.lines().find_map(|l| l.strip_prefix("MemAvailable:")?.trim().split(' ').next()?.parse::<u64>().ok()).unwrap_or(0) << 10;
    (if ok { s[4].saturating_mul(s[1]) } else { 0 }, free, ok && s[0] != IN_MEMORY)
}
fn short(new: Option<&Brave>) -> Option<String> { let (kept, memory, lasts) = room(); lacks(new.map_or(ABOUT, |b| (b.package.size, b.takes)), kept, memory, lasts) }

/// The folder for one try. Whatever comes of it, it goes away. Only one `get-brave` works at a time, so what is there is left over.
struct Work;
impl Work {
    fn new() -> Result<Work, String> { let _ = fs::remove_dir_all(WORK); fs::create_dir(WORK).map(|_| Work).map_err(|e| format!("There is no place for what is fetched: {e}. Nothing was installed.")) }
    fn at(&self, name: &str) -> PathBuf { Path::new(WORK).join(name) }
}
impl Drop for Work { fn drop(&mut self) { let _ = fs::remove_dir_all(WORK); } }

/// One of AXIOM's own programs, that ends with this one. `look` is asked again and again meanwhile, and its error ends it.
fn run(program: &str, args: &[&Path], mut look: impl FnMut() -> Result<(), String>) -> Result<(), String> {
    let mut c = Command::new(program);
    if program == UNPACK { c.arg("--to"); }
    c.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    const END_WITH_ME: [u64; 6] = [1, 9, 0, 0, 0, 0];
    unsafe { c.pre_exec(|| { syscall(157, END_WITH_ME); Ok(()) }); }
    let mut c = c.spawn().map_err(|e| format!("{program} couldn't be started: {e}. Nothing was installed."))?;
    loop {
        let over = c.try_wait().map_err(|e| e.to_string())?;
        if let Some(how) = over {
            let mut why = String::new();
            let _ = c.stderr.take().map(|s| s.take(4096).read_to_string(&mut why));
            return if how.success() { Ok(()) } else if why.trim().is_empty() { Err(format!("{program} stopped. Nothing was installed.")) } else { Err(why.trim().into()) };
        }
        if let Err(why) = look() { let _ = c.kill(); let _ = c.wait(); return Err(why); }
        thread::sleep(Duration::from_millis(200));
    }
}
const FETCH: &str = "/axiom/fetch";
const UNPACK: &str = "/axiom/unpack";
/// `most`: a server may send without end.
fn fetch(from: &str, to: &Path, most: u64, mut look: impl FnMut(u64) -> Result<(), String>) -> Result<(), String> {
    let (part, much) = (to.with_added_extension("part"), || Err("Brave's server sent more than it said. Nothing was installed.".to_string()));
    run(FETCH, &[Path::new(from), to], || { let n = fs::metadata(&part).map_or(0, |m| m.len()); if n > most { much() } else { look(n) } })?;
    if fs::metadata(to).is_ok_and(|m| m.len() <= most) { Ok(()) } else { much() }
}
fn is(file: &Path, what: &index::Named) -> bool {
    let sum = || -> io::Result<_> { let (mut f, mut b, mut s) = (File::open(file)?, vec![0; 1 << 20], Sum::new()); loop { match f.read(&mut b)? { 0 => return Ok(s.end()), n => s.add(&b[..n]) } } };
    fs::metadata(file).is_ok_and(|m| m.len() == what.size) && sum().is_ok_and(|s| s == what.sum)
}
fn address() -> Result<String, String> {
    let a = fs::read_to_string(ADDRESS).unwrap_or_default().trim().to_string();
    if a.starts_with("https://") && a.ends_with('/') { Ok(a) } else { Err("The address of Brave's server is missing on this disk. Nothing was installed.".into()) }
}
/// The newest Brave that its makers signed for.
fn newest(w: &Work, mut look: impl FnMut() -> Result<(), String>) -> Result<Brave, String> {
    let (from, list, packages) = (address()?, w.at("InRelease"), w.at("Packages.gz"));
    let keys = fs::read(KEYS).ok().and_then(|b| Keys::read(&b)).ok_or("Brave's keys are missing or damaged on this disk. Nothing was installed.")?;
    fetch(&format!("{from}{RELEASE}"), &list, MOST[0], |_| look())?;
    let text = fs::read(&list).ok().and_then(|b| signed(&b, &keys)).ok_or("What Brave's server sent isn't signed by Brave. Nothing was installed.")?;
    let named = named(&text, PACKAGES, MOST[1]).ok_or(ODD)?;
    fetch(&format!("{from}dists/stable/{PACKAGES}"), &packages, MOST[1], |_| look())?;
    if !is(&packages, &named) { return Err("The list that Brave's server sent isn't the one that Brave signed. Nothing was installed. Try again in a few minutes: it may just be changing.".into()); }
    let b = fs::read(&packages).ok().and_then(|b| squeeze::gunzip(&b, MOST[2] as usize).ok()).ok_or(ODD)?;
    latest(&String::from_utf8_lossy(&b)).ok_or_else(|| ODD.into())
}

/// All of it, from the first question to the last file. Without words: the person stopped it.
fn get() -> Result<String, String> {
    say("Asking Brave's server", (0, 1), false)?;
    let (w, had) = (Work::new()?, installed());
    let new = newest(&w, || say("Asking Brave's server", (0, 1), false))?;
    let v = &new.version;
    if had.as_ref().is_some_and(|h| !later(v, h)) { return Err("There is no newer Brave than yours.".into()); }
    if let Some(why) = short(Some(&new)) { return Err(why); }
    let (package, size) = (w.at("brave.deb"), new.package.size);
    fetch(&format!("{}{}", address()?, new.at), &package, size, |n| say(&format!("Downloading Brave {v}: {} of {} MB", n / MB, mb(size)), (n, size), false))?;
    say("Checking that it is what Brave made", (1, 1), false)?;
    if !is(&package, &new.package) { return Err("What came isn't the package that Brave signed for. Nothing was installed.".into()); }
    say(&format!("Installing Brave {v}. This takes about half a minute and can't be stopped."), (1, 1), true)?;
    let out = w.at("out");
    fs::create_dir(&out).map_err(|e| format!("Brave can't be unpacked: {e}. Nothing was installed."))?;
    run(UNPACK, &[&out, &package], || Ok(()))?;
    let _ = fs::remove_file(&package);
    place(&out.join("opt/brave.com/brave"), v, had.as_deref())?;
    Ok(new.version)
}
/// Puts an unpacked Brave where the menu finds it. `App` comes last: without it, or while it names the old version, the new one doesn't count.
fn place(from: &Path, v: &str, had: Option<&str>) -> Result<(), String> {
    let [app, icon, home] = ["App", "Icon", v].map(|n| Path::new(APP).join(n));
    let says = format!("name Brave\nversion {v}\nstart {APP}/{v}/brave\nperson yes\nopens http https html pdf\n");
    if !fs::symlink_metadata(from.join("brave")).is_ok_and(|m| m.is_file()) || apps::parse("brave", says.as_bytes()).is_none() { return Err("This package of Brave is made in a way that AXIOM doesn't know. Nothing was installed.".into()); }
    let before = [&app, &icon].map(|p| fs::read(p).ok());
    let put = |p: &Path, b: &[u8]| { let new = p.with_added_extension("new"); fs::write(&new, b).and_then(|_| fs::rename(&new, p)).inspect_err(|_| { let _ = fs::remove_file(&new); }) };
    let all = || -> io::Result<()> {
        fs::create_dir_all(APP)?;
        if home.symlink_metadata().is_ok() { fs::remove_dir_all(&home)?; }
        fs::rename(from, &home)?;
        // The menu does without one.
        if let Some(p) = fs::read(home.join("product_logo_24.png")).ok().and_then(|b| png::read(&b, MB as usize).ok()).filter(|p| (p.w as usize, p.h as usize) == (apps::SIDE, apps::SIDE)) { put(&icon, &p.px.iter().flat_map(|d| d.to_le_bytes()).collect::<Vec<_>>())?; }
        put(&app, says.as_bytes())?;
        // Waits until all of it is on the save disk.
        File::open(&app)?.sync_all()
    };
    if let Err(e) = all() {
        for (p, b) in [&app, &icon].into_iter().zip(before) { let _ = match b { Some(b) => put(p, &b), None => fs::remove_file(p) }; }
        let _ = fs::remove_dir_all(&home);
        let _ = fs::remove_dir(APP);
        return Err(format!("Brave couldn't be saved: {e}. Nothing was installed."));
    }
    // One that is open still reads its files. Then the next start takes them away.
    if let Some(h) = had && h != v && !is_open() { let _ = fs::remove_dir_all(Path::new(APP).join(h)); }
    Ok(())
}

fn work() {
    show(Now::Work { what: "Asking Brave's server".into(), done: (0, 1), may_stop: true, stop: false });
    thread::spawn(|| {
        let r = get();
        show(match r { Ok(v) => Now::Ready(v), Err(why) if why.is_empty() => ask(None), Err(why) => { eprintln!("{why}"); Now::Wrong(why) } });
    });
}
fn ask(new: Option<Brave>) -> Now { let short = short(new.as_ref()); Now::Ask { new, short, open: false } }
/// The words, and below them the buttons. What a button does comes after the lock is given back.
fn window(ui: &mut Ui, old: bool, lasts: bool) {
    enum Do { Nothing, Work, Close, No, Open }
    let mut does = Do::Nothing;
    let closing = ui.on_close();
    let gone = |ui: &mut Ui| if !lasts { ui.label("This AXIOM has no save disk, so Brave will be gone when it is turned off."); };
    match &mut *NOW.lock().unwrap() {
        Now::Ask { new, short, open } => {
            let (size, takes) = new.as_ref().map_or(ABOUT, |b| (b.package.size, b.takes));
            ui.heading(if old { "There is a new Brave" } else { "Get Brave" });
            ui.label(if old { "Brave Software has made a newer version of your web browser." } else { "Brave is a web browser. AXIOM has none of its own, but it can get this one for you, straight from its makers at brave.com." });
            ui.label(&format!("{}Download: about {} MB. Installed: about {} MB.", new.as_ref().map_or(String::new(), |b| format!("Version {}. ", b.version)), mb(size), mb(takes)));
            ui.label(&format!("Whoever installs it accepts Brave's terms: {TERMS}"));
            gone(ui);
            if let Some(why) = short { ui.label(why); } else if *open { ui.label("Brave is open. Close it first, then click on Update."); }
            ui.fill();
            ui.row(|ui| {
                ui.fill();
                if short.is_some() { if ui.button("Close") { does = Do::Close; } return; }
                if ui.button("Not now") { does = Do::No; }
                if ui.button(if old { "Update" } else { "Install" }) { *open = is_open(); if !*open { does = Do::Work; } }
            });
            if closing { does = Do::Close; }
        }
        Now::Work { what, done, may_stop, stop } => {
            ui.heading(if old { "Updating Brave" } else { "Getting Brave" });
            ui.label(what);
            ui.bar(done.0, done.1);
            ui.fill();
            // While it can't be stopped there is no button, and the window stays.
            if *may_stop { ui.row(|ui| { ui.fill(); if ui.button("Cancel") { *stop = true; } }); }
            // `fetch` ends with this program, and the rest lies in `/tmp`.
            if closing && *may_stop { let _ = fs::remove_dir_all(WORK); does = Do::Close; }
        }
        Now::Wrong(why) => {
            ui.heading("That didn't work");
            ui.label(why);
            ui.fill();
            ui.row(|ui| { ui.fill(); if ui.button("Close") { does = Do::Close; } if ui.button("Try again") { does = Do::Work; } });
            if closing { does = Do::Close; }
        }
        Now::Ready(v) => {
            ui.heading("Brave is ready");
            ui.label(&format!("Brave {v} is in the menu now. Links to websites and PDF files open in it too."));
            gone(ui);
            ui.fill();
            ui.row(|ui| { ui.fill(); if ui.button("Close") { does = Do::Close; } if ui.button("Open Brave") { does = Do::Open; } });
            if closing { does = Do::Close; }
        }
    }
    match does {
        Do::Nothing => return,
        Do::Work => return work(),
        // An update is offered again at the next start: an old browser isn't safe.
        Do::No if !old => if let Err(e) = Path::new(NO).parent().map_or(Ok(()), fs::create_dir_all).and_then(|_| fs::write(NO, "not now\n")) { eprintln!("{NO}: {e}"); },
        // Another run of this, with one thread only, because it makes a copy of itself.
        Do::Open => if let Err(e) = Command::new("/axiom/get-brave").arg("--open").stdin(Stdio::null()).status() { userland::message("Brave", &format!("Brave couldn't be started: {e}")); },
        Do::Close | Do::No => {}
    }
    ui.close();
}
/// Asks Brave's server once there is Internet, and says nothing when there is none.
fn newer(than: &str) -> Option<Brave> {
    for wait in [5, 30, 120, 600] {
        thread::sleep(Duration::from_secs(wait));
        if let Ok(b) = Work::new().and_then(|w| newest(&w, || Ok(()))) { return Some(b).filter(|b| later(&b.version, than)); }
    }
    None
}
fn open() -> ! {
    let Some(v) = installed() else { userland::message("Brave", "Brave isn't installed."); std::process::exit(1) };
    let start = format!("{APP}/{v}/brave");
    if let Err(e) = begin(&[start.clone().into_bytes()], true) { userland::message("Brave", &format!("Brave couldn't be started: {}", userland::explain(&start).unwrap_or_else(|| io::Error::from_raw_os_error(e).to_string()))); std::process::exit(1) }
    std::process::exit(0)
}
fn main() {
    let first = match std::env::args().nth(1).as_deref() { Some("--open") => open(), Some("--start") => true, None => false, Some(_) => { eprintln!("get-brave shows a window in which Brave can be installed. It has no options."); std::process::exit(2) } };
    // One at a time. Another may just be finding out that it has nothing to ask.
    let lock = File::create("/tmp/get-brave.lock").unwrap_or_else(|e| { eprintln!("Brave can't be installed now: {e}"); std::process::exit(1) });
    let since = Instant::now();
    while lock.try_lock().is_err() { if first || since.elapsed() > Duration::from_secs(3) { std::process::exit(0); } thread::sleep(Duration::from_millis(100)); }
    tidy();
    let (had, lasts) = (installed(), room().2);
    let new = match &had { Some(v) if first => match newer(v) { Some(b) => Some(b), None => return }, _ => None };
    if first && had.is_none() && (Path::new(NO).exists() || !lasts || short(None).is_some()) { return; }
    *NOW.lock().unwrap() = ask(new);
    kit::run("Get Brave", 520, 330, |ui| window(ui, had.is_some(), lasts))
}
