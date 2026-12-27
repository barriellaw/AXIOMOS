//! Opens installer packages (`.deb` so far): places what is in one, starts its program, and takes it out again.
//! The whole package is checked before the first file is placed, nothing that is there is ever written over, and a record
//! says what to take out. docs/specs/19-packages.md has the rules; `boxes.rs` and `squeeze.rs` read the formats.
mod boxes;
mod squeeze;
use boxes::*;
use std::{collections::{HashMap, HashSet}, fs, io::{self, Read, Write}, os::unix::{ffi::OsStrExt, fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt}, process::CommandExt}, path::{Path, PathBuf}, time::{Duration, SystemTime}};
use userland::syscall;

/// Where nothing from a package goes: AXIOM itself, what the kernel makes up, and the records.
const CLOSED: [&str; 4] = ["/axiom", "/proc", "/dev", "/var/lib/axiom"];
const RECORDS: &str = "/var/lib/axiom/packages";
const MB: u64 = 1 << 20;

macro_rules! say { ($($a:tt)*) => { { let _ = writeln!(io::stdout(), $($a)*); } } }

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let words: Vec<_> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    let words: Vec<&str> = words.iter().map(|w| w.as_str()).collect();
    let done = match words[..] {
        ["--list", _] => list(Path::new(&args[1])),
        ["--to", _, _] => Package::open(Path::new(&args[2])).and_then(|p| to(Path::new(&args[1]), &p)),
        ["--installed"] => inside().and_then(|_| installed()),
        ["--remove", name] => inside().and_then(|_| remove(name)),
        [file, ..] if !file.starts_with("--") => inside().and_then(|_| run(Path::new(&args[0]), &args[1..])),
        _ => Err("Use:\n  unpack FILE              put a .deb package's files in place and start its program\n  unpack --list FILE       show what is in it\n  unpack --to FOLDER FILE  only unpack it, into a folder\n  unpack --installed       name the packages whose files are in place\n  unpack --remove NAME     take one out again".into()),
    };
    if let Err(why) = done { eprintln!("{why}"); std::process::exit(1); }
}

struct Package { file: String, says: Control, data: Vec<u8>, ending: String }
/// The last part of a path, for messages.
fn short(p: &Path) -> String { p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().chars().filter(|c| !c.is_control()).collect() }
fn wrong(file: &str, b: Bad) -> String { match b { Bad::Damaged(w) => format!("{file} is damaged: {w}."), Bad::Unsafe(w) => format!("{file} isn't safe to unpack: {w}.") } }
impl Package {
    fn open(path: &Path) -> Result<Package, String> {
        let file = short(path);
        let b = fs::read(path).map_err(|e| format!("{file} can't be read: {e}."))?;
        let bad = |b| wrong(&file, b);
        let all = members(&b).map_err(bad)?;
        if !all.first().is_some_and(|m| m.0 == "debian-binary" && m.1.starts_with(b"2.")) { return Err(bad(Bad::Damaged("it isn't a .deb package of a kind AXIOM knows"))); }
        let find = |what: &str| all.iter().find_map(|(n, d)| n.strip_prefix(what).filter(|r| r.is_empty() || r.starts_with('.')).map(|r| (r, *d))).ok_or_else(|| bad(Bad::Damaged("a part of it is missing")));
        let (ending, about) = find("control.tar")?;
        let about = plain(&file, ending, about, 16 << 20)?.map_err(|w| bad(Bad::Damaged(w)))?;
        let about = tar(&about).map_err(bad)?;
        let says = about.iter().find_map(|e| match e.what { What::File(b) if e.path == "control" => Some(b), _ => None }).ok_or_else(|| bad(Bad::Damaged("a part of it is missing")))?;
        let says = control(says).map_err(bad)?;
        if !["amd64", "all"].contains(&says.made_for.as_str()) { return Err(format!("{file} was made for a different kind of processor ({}).", says.made_for)); }
        let (ending, data) = find("data.tar")?;
        Ok(Package { says, data: data.to_vec(), ending: ending.into(), file })
    }
    /// The archive inside, if it fits.
    fn tar(&self, room: &Room) -> Result<Vec<u8>, String> {
        if self.says.size > room.least() { return Err(room.short(&self.file, Some(self.says.size))); }
        plain(&self.file, &self.ending, &self.data, room.least() as usize)?.map_err(|w| if w == squeeze::BIG { room.short(&self.file, None) } else { wrong(&self.file, Bad::Damaged(w)) })
    }
}
/// The outer error is for a way of packing that AXIOM doesn't know, the inner one for what is wrong with the data.
fn plain(file: &str, ending: &str, b: &[u8], limit: usize) -> Result<Result<Vec<u8>, &'static str>, String> {
    Ok(match ending {
        "" => if b.len() > limit { Err(squeeze::BIG) } else { Ok(b.to_vec()) },
        ".gz" => squeeze::gunzip(b, limit),
        ".xz" => squeeze::unxz(b, limit),
        ".zst" => squeeze::unzstd(b, limit),
        _ => return Err(format!("{file} is packed in a way AXIOM can't open yet ({}).", ending.trim_start_matches('.'))),
    })
}

/// How much may be placed: what can be kept at the destination, less some for the person's own files, and what memory allows.
struct Room { kept: u64, memory: u64, /** Whether files there are still there after turning off. */ lasts: bool }
impl Room {
    fn at(p: &Path) -> Room {
        let (name, mut s) = ([p.as_os_str().as_bytes(), b"\0"].concat(), [0u64; 32]);
        let ok = syscall(137, [name.as_ptr() as u64, s.as_mut_ptr() as u64, 0, 0, 0, 0]) >= 0;
        let free = if ok { s[4].saturating_mul(s[1]) } else { 0 };
        let mut t = String::new();
        let _ = fs::File::open("/proc/meminfo").and_then(|mut f| f.read_to_string(&mut t));
        let memory = t.lines().find_map(|l| l.strip_prefix("MemAvailable:")?.trim().split(' ').next()?.parse::<u64>().ok()).unwrap_or(0) << 10;
        Room { kept: free - (free / 4).min(16 * MB), memory: memory / 2, lasts: s[0] != 0x0102_1994 }
    }
    fn least(&self) -> u64 { self.kept.min(self.memory) }
    fn short(&self, file: &str, needs: Option<u64>) -> String {
        let (needs, m) = (needs.map_or(format!("more than {} MB", self.least() / MB), |n| format!("{} MB", n.div_ceil(MB))), self.least() / MB);
        if self.lasts && self.kept <= self.memory { format!("{file} needs {needs}, and the save disk has room for {m} MB. Nothing was added.") } else { format!("{file} needs {needs}, and AXIOM has memory for {m} MB. Nothing was added.") }
    }
}

/// One thing to place. `twin` is an earlier file of this package that gets a second name.
struct Step<'a> { line: Line, mode: u32, time: u64, data: &'a [u8], twin: Option<String> }
struct Plan<'a> { steps: Vec<Step<'a>>, left: usize }
/// Checks everything and changes nothing.
fn plan<'a>(all: &[Entry<'a>], root: &Path) -> Result<Plan<'a>, Bad> {
    let root = root.canonicalize().map_err(|_| Bad::Damaged("its folder is gone"))?;
    let links: HashSet<&str> = all.iter().filter(|e| matches!(e.what, What::Link(_))).map(|e| e.path.as_str()).collect();
    let ups = |p: &str| p.match_indices('/').map(|m| m.0).collect::<Vec<_>>();
    // The real place of each folder, and the files this package has brought so far.
    let (mut real, mut files): (HashMap<String, PathBuf>, HashMap<&str, (&'a [u8], Option<String>)>) = ([(String::new(), root.clone())].into(), HashMap::new());
    let (mut steps, mut left, mut planned, mut text) = (Vec::new(), 0, HashSet::new(), 0);
    for e in all {
        // A few bytes of names can stand for a great many folders.
        if steps.len() > MANY || text > 32 * MB as usize { return Err(Bad::Unsafe(CROWD)); }
        for i in ups(&e.path).into_iter().chain(matches!(e.what, What::Folder).then_some(e.path.len())) {
            let (dir, whole) = (&e.path[..i], i == e.path.len());
            if links.contains(dir) { return Err(Bad::Unsafe(OUTSIDE)); }
            if real.contains_key(dir) { continue; }
            let (up, name) = dir.rsplit_once('/').unwrap_or(("", dir));
            let at = real[up].join(name);
            let there = fs::symlink_metadata(&at).is_ok();
            if there && !at.is_dir() { if whole { left += 1; } continue; }
            let at = if there { at.canonicalize().map_err(|_| Bad::Unsafe(OUTSIDE))? } else { at };
            if !at.starts_with(&root) { return Err(Bad::Unsafe(OUTSIDE)); }
            if !there && CLOSED.iter().any(|c| at.starts_with(c)) { return Err(Bad::Unsafe(OUTSIDE)); }
            if !there { let s = at.to_str().ok_or(Bad::Unsafe(UNSHOWN))?.to_string(); if !planned.insert(s.clone()) { return Err(Bad::Damaged(TWICE)); } text += s.len(); steps.push(Step { line: Line::Folder(s), mode: if whole { e.mode } else { 0o755 }, time: 0, data: &[], twin: None }); }
            real.insert(dir.into(), at);
        }
        if let What::Folder = e.what { continue; }
        let (up, name) = e.path.rsplit_once('/').unwrap_or(("", &e.path));
        // Something else stands where a folder should be: what would be in it can't be placed.
        let Some(up) = real.get(up) else { left += 1; continue };
        let at = up.join(name);
        if CLOSED.iter().any(|c| at.starts_with(c)) { return Err(Bad::Unsafe(OUTSIDE)); }
        let at = at.to_str().ok_or(Bad::Unsafe(UNSHOWN))?.to_string();
        if !planned.insert(at.clone()) { return Err(Bad::Damaged(TWICE)); }
        text += at.len();
        let free = fs::symlink_metadata(&at).is_err();
        let (line, data, twin) = match &e.what {
            What::Link(to) => (Line::Link(at, to.clone()), &[][..], None),
            What::File(d) => { files.entry(&e.path).or_insert((d, free.then(|| at.clone()))); (Line::File(at, d.len() as u64, squeeze::crc32(d)), *d, None) }
            What::Hard(to) => { let (d, twin) = files.get(to.as_str()).ok_or(Bad::Unsafe(OUTSIDE))?.clone(); (Line::File(at, d.len() as u64, squeeze::crc32(d)), d, twin) }
            What::Folder => continue,
        };
        if free { steps.push(Step { line, mode: e.mode, time: e.time, data, twin }); } else { left += 1; }
    }
    Ok(Plan { steps, left })
}
impl Plan<'_> {
    /// What the save disk will need, or a little more: whole 512 bytes for each name, a second name for the same file too.
    fn size(&self) -> u64 { self.steps.iter().map(|s| ((s.data.len() + 2 * s.line.path().len()) as u64).next_multiple_of(512) + 1024).sum() }
    fn files(&self) -> usize { self.steps.iter().filter(|s| !matches!(s.line, Line::Folder(_))).count() }
    /// Places it all, or nothing. Files are made ready in the folder `work`, as AXIOM can be turned off at any time, and then half a file
    /// would be kept under the name of a whole one.
    fn place(&self, work: &Path) -> Result<(), String> {
        let part = work.join(".part");
        for (i, s) in self.steps.iter().enumerate() {
            if let Err(e) = s.place(&part) {
                take_out(self.steps[..i].iter().map(|s| &s.line));
                return Err(format!("{} can't be added: {e}. Nothing was added.", s.line.path()));
            }
        }
        // A folder that nobody may write to gets what is in it first.
        for s in self.steps.iter().rev() { if let Line::Folder(p) = &s.line { let _ = fs::set_permissions(p, fs::Permissions::from_mode(s.mode & 0o777)); } }
        Ok(())
    }
}
impl Step<'_> {
    fn place(&self, part: &Path) -> io::Result<()> {
        match &self.line {
            // Writing the record may have made /var/lib since this was planned.
            Line::Folder(p) => fs::DirBuilder::new().mode(0o755).create(p).or_else(|e| if fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()) { Ok(()) } else { Err(e) }),
            Line::Link(p, to) => std::os::unix::fs::symlink(to, p),
            Line::File(p, ..) => {
                if let Some(t) = &self.twin { return fs::hard_link(t, p); }
                let _ = fs::remove_file(part);
                let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(part)?;
                let done = f.write_all(self.data).and_then(|_| f.set_permissions(fs::Permissions::from_mode(self.mode & 0o777))).and_then(|_| {
                    let _ = f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(self.time.min(u32::MAX as u64)));
                    settle(part, Path::new(p))
                });
                if done.is_err() { let _ = fs::remove_file(part); }
                done
            }
        }
    }
}
/// Gives a file its real name, unless something has that name.
fn settle(from: &Path, to: &Path) -> io::Result<()> {
    let [from, to] = [from, to].map(|p| [p.as_os_str().as_bytes(), b"\0"].concat());
    let here = -100i64 as u64;
    match syscall(316, [here, from.as_ptr() as u64, here, to.as_ptr() as u64, 1, 0]) { e if e < 0 => Err(io::Error::from_raw_os_error(-e as i32)), _ => Ok(()) }
}
/// Deletes what is still as it was placed, then the folders that are empty. Says how many went and how many stayed.
fn take_out<'a>(lines: impl Iterator<Item = &'a Line>) -> (usize, usize) {
    let (mut gone, mut stayed, mut folders) = (0, 0, Vec::new());
    for l in lines {
        let p = Path::new(l.path());
        let Ok(m) = fs::symlink_metadata(p) else { continue };
        // A folder on the way that has become a link leads to files of someone else.
        let direct = p.parent().is_some_and(|u| u.canonicalize().is_ok_and(|r| r == u));
        let same = direct && match l {
            Line::Folder(_) => { folders.push(p); continue; }
            Line::File(_, n, c) => m.is_file() && m.len() == *n && fs::read(p).is_ok_and(|b| squeeze::crc32(&b) == *c),
            Line::Link(_, to) => fs::read_link(p).is_ok_and(|t| t.as_os_str().as_bytes() == to.as_bytes()),
        };
        if same && fs::remove_file(p).is_ok() { gone += 1; } else { stayed += 1; }
    }
    folders.sort_by_key(|p| std::cmp::Reverse(p.as_os_str().len()));
    for p in folders { let _ = fs::remove_dir(p); }
    (gone, stayed)
}

/// "1 file added", "2 files added".
fn files(n: usize) -> String { format!("{n} file{}", if n == 1 { "" } else { "s" }) }
fn were(n: usize) -> &'static str { if n == 1 { "was" } else { "were" } }
/// On another Linux this would put files among the system's own, which has its own way to keep track of them.
fn inside() -> Result<(), String> { if Path::new("/axiom/unpack").exists() { Ok(()) } else { Err("This works only inside AXIOM. Elsewhere, use --list or --to.".into()) } }

/// Until this is let go of, nobody else places or takes out packages. The second of two waits, and then finds the first one's work.
fn alone() -> Result<fs::File, String> { fs::File::open("/axiom/unpack").and_then(|f| f.lock().map(|_| f)).map_err(|e| format!("Another package can't be waited for: {e}.")) }
fn record_of(name: &str) -> PathBuf { Path::new(RECORDS).join(format!("{name}.files")) }
/// What a package brought. `None` when it isn't here.
fn recorded(name: &str) -> Result<Option<Record>, String> {
    if !named(name) { return Ok(None); }
    let damaged = || format!("The list of what {name} brought is damaged, so nothing was changed.");
    match fs::read(record_of(name)) {
        Ok(b) => Record::read(&b).filter(|r| r.name == name).map(Some).ok_or_else(damaged),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(damaged()),
    }
}
/// All of it or none: the new list takes the old one's name when it is complete.
fn keep(r: &Record) -> io::Result<()> {
    fs::create_dir_all(RECORDS)?;
    let new = Path::new(RECORDS).join(".new");
    fs::write(&new, r.write())?;
    fs::rename(new, record_of(&r.name))
}
fn installed() -> Result<(), String> {
    let mut all: Vec<String> = fs::read_dir(RECORDS).into_iter().flatten().flatten().filter_map(|f| Some(f.file_name().to_str()?.strip_suffix(".files")?.to_string())).filter(|n| named(n)).collect();
    all.sort();
    if all.is_empty() { say!("No packages have been added."); }
    for n in all { match recorded(&n) { Ok(Some(r)) if r.finished => say!("{n} {}", r.version), Ok(_) => say!("{n} (only partly in place)"), Err(why) => say!("{why}") } }
    Ok(())
}
fn remove(name: &str) -> Result<(), String> {
    let _alone = alone()?;
    let r = recorded(name)?.ok_or_else(|| format!("There's no package called {} here.", name.chars().filter(|c| !c.is_control()).collect::<String>()))?;
    let (gone, stayed) = take_out(r.lines.iter());
    fs::remove_file(record_of(name)).map_err(|e| format!("The list of what {name} brought can't be deleted: {e}."))?;
    say!("{name}: {} removed.", files(gone));
    if stayed > 0 { say!("{stayed} {} changed since and {} left.", were(stayed), were(stayed)); }
    Ok(())
}
/// Puts a package in place unless it is there already, and starts its program.
fn run(path: &Path, args: &[std::ffi::OsString]) -> Result<(), String> {
    let p = Package::open(path)?;
    let (name, version) = (&p.says.name, &p.says.version);
    let alone = alone()?;
    let r = match recorded(name)? {
        Some(r) if r.finished && r.version == *version => r,
        Some(r) if r.finished => return Err(format!("{name} {} is already here. To take it out first: unpack --remove {name}", r.version)),
        half => {
            // AXIOM was turned off while it was being placed.
            if let Some(r) = half { take_out(r.lines.iter()); }
            place(&p)?
        }
    };
    drop(alone);
    let (found, main) = programs(&r);
    match main.as_slice().first().map_or(&found[..], std::slice::from_ref) {
        [one] => {
            // Asked first, because `exec` hands what the kernel refuses to the shell, which would read a program as a script.
            if let Some(why) = userland::explain(&one.1) { return Err(format!("{}: {why}", one.0)); }
            Err(format!("{} can't be started: {}.", one.0, std::process::Command::new(&one.1).args(args).exec()))
        }
        [] if r.lines.iter().any(|l| fs::symlink_metadata(l.path()).is_err()) => Err(format!("Some of its files are gone. To start afresh: unpack --remove {name}, then open the package again.")),
        [] => { say!("It brought no programs, only files other programs use."); Ok(()) }
        all => {
            let more = if all.len() > 20 { format!(" and {} more", all.len() - 20) } else { String::new() };
            say!("It brought these programs: {}{more}. Run one by typing its name.", all.iter().take(20).map(|a| a.0.as_str()).collect::<Vec<_>>().join(", "));
            Ok(())
        }
    }
}
fn place(p: &Package) -> Result<Record, String> {
    let (name, version, root) = (&p.says.name, &p.says.version, Path::new("/"));
    let room = Room::at(root);
    let t = p.tar(&room)?;
    let plan = tar(&t).and_then(|t| plan(&t, root)).map_err(|b| wrong(&p.file, b))?;
    let mut r = Record { name: name.clone(), version: version.clone(), finished: false, lines: plan.steps.iter().map(|s| s.line.clone()).collect() };
    let size = plan.size() + r.write().len() as u64 + 1024;
    if size > room.least() { return Err(room.short(&p.file, Some(size))); }
    let failed = |e| format!("The list of what {name} brings can't be written: {e}. Nothing was added.");
    keep(&r).map_err(failed)?;
    plan.place(Path::new(RECORDS)).inspect_err(|_| { let _ = fs::remove_file(record_of(name)); })?;
    r.finished = true;
    keep(&r).map_err(|e| { take_out(r.lines.iter()); let _ = fs::remove_file(record_of(name)); failed(e) })?;
    say!("{name} {version}: {} added.", files(plan.files()));
    if plan.left > 0 { say!("{} {} already here and {} left alone.", plan.left, were(plan.left), were(plan.left)); }
    say!("To take it out again: unpack --remove {name}");
    if !room.lasts { say!("It will be gone when AXIOM is turned off."); }
    if !p.says.needs.is_empty() { say!("It may also need: {}.", p.says.needs.join(", ")); }
    Ok(r)
}
/// What to call a program, and where it is.
type Program = (String, String);
/// The programs a package brought, each file once, whatever its names. Then the one that its `.desktop` files name, if they agree.
fn programs(r: &Record) -> (Vec<Program>, Option<Program>) {
    const FOLDERS: [&str; 4] = ["/bin", "/usr/bin", "/usr/local/bin", "/usr/games"];
    let brought: HashSet<&str> = r.lines.iter().filter(|l| matches!(l, Line::File(..))).map(|l| l.path()).collect();
    // Only what the package brought itself: a link can lead to a file without an end.
    let own = |at: &str| Path::new(at).canonicalize().ok().filter(|r| r.to_str().is_some_and(|r| brought.contains(r)));
    let (mut seen, mut all) = (HashSet::new(), Vec::<Program>::new());
    let mut add = |at: &str| -> Option<u64> {
        let m = own(at)?.metadata().ok().filter(|m| m.is_file() && m.mode() & 0o111 != 0)?;
        if !seen.insert(m.ino()) { return Some(m.ino()); }
        let (up, name) = at.rsplit_once('/').unwrap_or(("", at));
        all.push((if FOLDERS.contains(&up) { name } else { at }.to_string(), at.to_string()));
        Some(m.ino())
    };
    for l in r.lines.iter().filter(|l| !matches!(l, Line::Folder(_))) { if l.path().rsplit_once('/').is_some_and(|p| FOLDERS.contains(&p.0)) { add(l.path()); } }
    let mut named = HashMap::new();
    for l in &r.lines {
        if !(l.path().starts_with("/usr/share/applications/") && l.path().ends_with(".desktop")) { continue; }
        let mut b = Vec::new();
        let Some(f) = own(l.path()).and_then(|p| fs::File::open(p).ok()) else { continue };
        if f.take(64 << 10).read_to_end(&mut b).is_err() { continue; }
        let Some(word) = starter(&b) else { continue };
        let at = if word.contains('/') { Some(word).filter(|w| w.starts_with('/')) } else { FOLDERS.iter().map(|f| format!("{f}/{word}")).find(|p| own(p).is_some()) };
        if let Some((n, at)) = at.and_then(|at| Some((add(&at)?, at))) { named.entry(n).or_insert((short(Path::new(&at)), at)); }
    }
    let main = if named.len() == 1 { named.into_values().next() } else { None };
    (all, main)
}

fn list(path: &Path) -> Result<(), String> {
    let p = Package::open(path)?;
    // Nothing is placed, so only memory counts.
    let memory = Room::at(Path::new("/")).memory;
    let t = p.tar(&Room { kept: memory, memory, lasts: false })?;
    let mut out = io::BufWriter::new(io::stdout());
    for e in tar(&t).map_err(|b| wrong(&p.file, b))? {
        let _ = match &e.what { What::Folder => writeln!(out, "{}/", e.path), What::File(_) => writeln!(out, "{}", e.path), What::Link(to) | What::Hard(to) => writeln!(out, "{} -> {to}", e.path) };
    }
    Ok(())
}
fn to(folder: &Path, p: &Package) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|e| format!("{} can't be used: {e}.", folder.display()))?;
    let room = Room::at(folder);
    let t = p.tar(&room)?;
    let plan = tar(&t).and_then(|t| plan(&t, folder)).map_err(|b| wrong(&p.file, b))?;
    if plan.size() > room.kept { return Err(room.short(&p.file, Some(plan.size()))); }
    plan.place(folder)?;
    say!("{} {}: {} added to {}.", p.says.name, p.says.version, files(plan.files()), folder.display());
    if plan.left > 0 { say!("{} {} already there and {} left alone.", plan.left, were(plan.left), were(plan.left)); }
    Ok(())
}
