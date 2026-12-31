//! Opens installer packages (`.deb` and `.rpm`): places what is in one, starts its program, and takes it out again. Starts AppImages from a folder that is gone afterwards.
//! The whole package is checked before the first file is placed, nothing that is there is ever written over, and a record
//! says what to take out. docs/specs/19-packages.md has the rules; `boxes.rs`, `squash.rs` and `squeeze.rs` read the formats.
mod boxes;
mod squash;
use userland::squeeze;
use boxes::*;
use std::{collections::{HashMap, HashSet}, fs, io::{self, IsTerminal, Read, Write}, os::{fd::AsRawFd, unix::{ffi::OsStrExt, fs::{DirBuilderExt, FileExt, MetadataExt, OpenOptionsExt, PermissionsExt}, process::{CommandExt, ExitStatusExt}}}, path::{Path, PathBuf}, sync::atomic::{AtomicI32, Ordering::SeqCst}, time::{Duration, SystemTime}};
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
        ["--to", _, _] => match program(Path::new(&args[2])) { Some(f) => to_folder(Path::new(&args[1]), Path::new(&args[2]), &f), None => Package::open(Path::new(&args[2])).and_then(|p| to(Path::new(&args[1]), &p)) },
        ["--installed"] => inside().and_then(|_| installed()),
        ["--remove", name] => inside().and_then(|_| remove(name)),
        [file, ..] if !file.starts_with("--") => inside().and_then(|_| match program(Path::new(&args[0])) { Some(f) => start(Path::new(&args[0]), &f, &args[1..]), None => run(Path::new(&args[0]), &args[1..]) }),
        _ => Err("Use:\n  unpack FILE              put a package's files in place and start its program, or start an AppImage\n  unpack --list FILE       show what is in it\n  unpack --to FOLDER FILE  only unpack it, into a folder\n  unpack --installed       name the packages whose files are in place\n  unpack --remove NAME     take one out again".into()),
    };
    if let Err(why) = done { eprintln!("{why}"); std::process::exit(1); }
}

/// `data` says where in `whole` the packed files are: a second copy of a large package wouldn't fit in memory. `read` knows the archive in them.
struct Package { file: String, says: Control, whole: Vec<u8>, data: std::ops::Range<usize>, ending: String, read: for<'a> fn(&'a [u8]) -> Result<Vec<Entry<'a>>, Bad> }
const RPM: [u8; 4] = [0xED, 0xAB, 0xEE, 0xDB];
/// The last part of a path, for messages.
fn short(p: &Path) -> String { p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().chars().filter(|c| !c.is_control()).collect() }
fn wrong(file: &str, b: Bad) -> String { match b { Bad::Damaged(w) => format!("{file} is damaged: {w}."), Bad::Unsafe(w) => format!("{file} isn't safe to unpack: {w}."), Bad::Unknown(w) => unknown(file, w) } }
fn unknown(file: &str, way: &str) -> String { format!("{file} is packed in a way AXIOM can't open yet ({way}).") }
impl Package {
    fn open(path: &Path) -> Result<Package, String> {
        let file = short(path);
        let unread = |e| format!("{file} can't be read: {e}.");
        let (needs, free) = (fs::metadata(path).map_err(unread)?.len(), (2 * Room::at(Path::new("/")).memory).saturating_sub(64 * MB));
        if needs > free { return Err(format!("{file} needs {} MB, and AXIOM has memory for {} MB. Nothing was added.", needs.div_ceil(MB), free / MB)); }
        let b = fs::read(path).map_err(unread)?;
        let bad = |b| wrong(&file, b);
        // Where a part of the file is in it.
        let within = |d: &[u8]| { let at = d.as_ptr() as usize - b.as_ptr() as usize; at..at + d.len() };
        let other = |what: &str, name: &str| Err(format!("{file} was made for a different {what} ({name})."));
        if b.starts_with(&RPM) {
            let r = rpm(&b).map_err(bad)?;
            if r.source { return Err(format!("{file} holds a program's source text, not the program. Look for the same name without .src.")); }
            if r.system != "linux" { return other("system", &r.system); }
            if !["x86_64", "noarch"].contains(&r.says.made_for.as_str()) { return other("kind of processor", &r.says.made_for); }
            if r.sum.is_some_and(|s| s != crypto::sum(&[r.packed]).iter().map(|b| format!("{b:02x}")).collect::<String>()) { return Err(bad(Bad::Damaged("its checksum doesn't fit"))); }
            let (data, ending, says) = (within(r.packed), r.ending, r.says);
            return Ok(Package { says, data, ending, file, whole: b, read: cpio });
        }
        let all = members(&b).map_err(bad)?;
        if !all.first().is_some_and(|m| m.0 == "debian-binary" && m.1.starts_with(b"2.")) { return Err(bad(Bad::Damaged("it isn't a .deb package of a kind AXIOM knows"))); }
        let find = |what: &str| all.iter().find_map(|(n, d)| n.strip_prefix(what).filter(|r| r.is_empty() || r.starts_with('.')).map(|r| (r, *d))).ok_or_else(|| bad(Bad::Damaged("a part of it is missing")));
        let (ending, about) = find("control.tar")?;
        let about = plain(&file, ending, about, 16 << 20)?.map_err(|w| bad(Bad::of(w)))?;
        let about = tar(&about).map_err(bad)?;
        let says = about.iter().find_map(|e| match e.what { What::File(b) if e.path == "control" => Some(b), _ => None }).ok_or_else(|| bad(Bad::Damaged("a part of it is missing")))?;
        let says = control(says).map_err(bad)?;
        if !["amd64", "all"].contains(&says.made_for.as_str()) { return other("kind of processor", &says.made_for); }
        let (ending, data) = find("data.tar")?;
        let (data, ending) = (within(data), ending.to_string());
        drop(all);
        Ok(Package { says, data, ending, file, whole: b, read: tar })
    }
    /// The archive inside, if it fits.
    fn unpacked(&self, room: &Room) -> Result<Vec<u8>, String> {
        if self.says.size > room.least() { return Err(room.short(&self.file, Some(self.says.size))); }
        plain(&self.file, &self.ending, &self.whole[self.data.clone()], room.least() as usize)?.map_err(|w| if w == squeeze::BIG { room.short(&self.file, None) } else { wrong(&self.file, Bad::of(w)) })
    }
}
/// The outer error is for a way of packing that AXIOM doesn't know, the inner one for what is wrong with the data.
fn plain(file: &str, ending: &str, b: &[u8], limit: usize) -> Result<Result<Vec<u8>, &'static str>, String> {
    Ok(match ending {
        "" => if b.len() > limit { Err(squeeze::BIG) } else { Ok(b.to_vec()) },
        ".gz" => squeeze::gunzip(b, limit),
        ".xz" => squeeze::unxz(b, limit, |b| crypto::sum(&[b])),
        ".zst" => squeeze::unzstd(b, limit),
        _ => return Err(unknown(file, ending.trim_start_matches('.'))),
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
/// `shared` is what is there already because another package brought the same.
struct Plan<'a> { steps: Vec<Step<'a>>, left: usize, shared: Vec<Line> }
/// Checks everything and changes nothing. `others` is what other packages brought.
fn plan<'a>(all: &[Entry<'a>], root: &Path, others: &HashSet<String>) -> Result<Plan<'a>, Bad> {
    let root = root.canonicalize().map_err(|_| Bad::Damaged("its folder is gone"))?;
    let links: HashSet<&str> = all.iter().filter(|e| matches!(e.what, What::Link(_))).map(|e| e.path.as_str()).collect();
    let ups = |p: &str| p.match_indices('/').map(|m| m.0).collect::<Vec<_>>();
    // The real place of each folder, and the files this package has brought so far.
    let (mut real, mut files): (HashMap<String, PathBuf>, HashMap<&str, (&'a [u8], u32, Option<String>)>) = ([(String::new(), root.clone())].into(), HashMap::new());
    let (mut steps, mut left, mut planned, mut text, mut shared) = (Vec::new(), 0, HashMap::<String, Option<&str>>::new(), 0, Vec::new());
    // The real path can be longer than the one in the package, through a link that is there.
    let most = root.as_os_str().len() + LENGTH;
    let written = |p: &Path| p.to_str().ok_or(Bad::Unsafe(UNSHOWN)).and_then(|s| if s.len() > most { Err(Bad::Unsafe(LONG)) } else { Ok(s.to_string()) });
    for e in all {
        // A few bytes of names can stand for a great many folders.
        if steps.len() > MANY || text > 32 * MB as usize { return Err(Bad::Unsafe(CROWD)); }
        for i in ups(&e.path).into_iter().chain(matches!(e.what, What::Folder).then_some(e.path.len())) {
            let (dir, whole) = (&e.path[..i], i == e.path.len());
            if links.contains(dir) { return Err(Bad::Unsafe(OUTSIDE)); }
            if real.contains_key(dir) { continue; }
            let (up, name) = dir.rsplit_once('/').unwrap_or(("", dir));
            // Something else stands where a folder should be, here or further up.
            let Some(at) = real.get(up).map(|u| u.join(name)) else { if whole { left += 1; } continue };
            let there = fs::symlink_metadata(&at);
            if there.is_ok() && !at.is_dir() { if whole { left += 1; } continue; }
            let (link, there) = (there.as_ref().is_ok_and(|m| m.is_symlink()), there.is_ok());
            let at = if link { at.canonicalize().map_err(|_| Bad::Unsafe(OUTSIDE))? } else { at };
            if !at.starts_with(&root) { return Err(Bad::Unsafe(OUTSIDE)); }
            if !there && CLOSED.iter().any(|c| at.starts_with(c)) { return Err(Bad::Unsafe(OUTSIDE)); }
            if there && !others.is_empty() { let l = Line::Folder(written(&at)?); if others.contains(l.path()) { shared.push(l); } }
            if !there {
                let s = written(&at)?;
                match planned.insert(s.clone(), None) {
                    // The same folder by another name, as /usr/lib64 leads to /usr/lib.
                    Some(None) => { real.insert(dir.into(), at); continue; }
                    Some(Some(p)) => return Err(if p == dir { Bad::Damaged(TWICE) } else { Bad::Unsafe(MEET) }),
                    None => {}
                }
                text += s.len();
                steps.push(Step { line: Line::Folder(s), mode: if whole { e.mode } else { 0o755 }, time: 0, data: &[], twin: None });
            }
            real.insert(dir.into(), at);
        }
        if let What::Folder = e.what { continue; }
        let (up, name) = e.path.rsplit_once('/').unwrap_or(("", &e.path));
        // Something else stands where a folder should be: what would be in it can't be placed.
        let Some(up) = real.get(up) else { left += 1; continue };
        let at = up.join(name);
        if CLOSED.iter().any(|c| at.starts_with(c)) { return Err(Bad::Unsafe(OUTSIDE)); }
        let at = written(&at)?;
        if let Some(p) = planned.insert(at.clone(), Some(&e.path)) { return Err(if p.is_none_or(|p| p == e.path) { Bad::Damaged(TWICE) } else { Bad::Unsafe(MEET) }); }
        text += at.len();
        let free = fs::symlink_metadata(&at).is_err();
        let (line, data, twin) = match &e.what {
            What::Link(to) => (Line::Link(at, to.clone()), &[][..], None),
            What::File(d) => { let c = squeeze::crc32(d); files.entry(&e.path).or_insert((d, c, free.then(|| at.clone()))); (Line::File(at, d.len() as u64, c), *d, None) }
            What::Hard(to) => { let (d, c, twin) = files.get(to.as_str()).ok_or(Bad::Unsafe(OUTSIDE))?.clone(); (Line::File(at, d.len() as u64, c), d, twin) }
            What::Folder => continue,
        };
        if free { steps.push(Step { line, mode: e.mode, time: e.time, data, twin }); } else { left += 1; if others.contains(line.path()) && unchanged(&line) { shared.push(line); } }
    }
    Ok(Plan { steps, left, shared })
}
impl Plan<'_> {
    /// What the save disk will need, or a little more: whole 512 bytes for each name, a second name for the same file too.
    fn size(&self) -> u64 { self.steps.iter().map(|s| ((s.data.len() + 2 * s.line.path().len()) as u64).next_multiple_of(512) + 1024).sum() }
    fn files(&self) -> usize { self.steps.iter().filter(|s| !matches!(s.line, Line::Folder(_))).count() }
    /// Places it all, or nothing. Files are made ready as `part`, a name that nothing has, as AXIOM can be turned off at any time, and then
    /// half a file would be kept under the name of a whole one.
    fn place(&self, part: &Path) -> Result<(), String> {
        for (i, s) in self.steps.iter().enumerate() {
            if let Err(e) = s.place(part) {
                take_out(self.steps[..i].iter().map(|s| &s.line), &HashSet::new());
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
/// Whether something is there and still as a package brought it.
fn unchanged(l: &Line) -> bool {
    let p = Path::new(l.path());
    match l {
        Line::Folder(_) => fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()),
        Line::File(_, n, c) => fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && m.len() == *n) && fs::read(p).is_ok_and(|b| squeeze::crc32(&b) == *c),
        Line::Link(_, to) => fs::read_link(p).is_ok_and(|t| t.as_os_str().as_bytes() == to.as_bytes()),
    }
}
/// Whether no folder on the way to this is a link. Remembers each, as looking up a deep path is slow.
fn direct<'a>(p: &'a Path, known: &mut HashMap<&'a Path, bool>) -> bool {
    let up: Vec<&Path> = p.ancestors().skip(1).take_while(|u| !known.contains_key(u)).collect();
    let mut ok = up.last().map_or(p.parent(), |u| u.parent()).is_none_or(|u| known[u]);
    for u in up.into_iter().rev() { ok = ok && fs::symlink_metadata(u).is_ok_and(|m| m.is_dir()); known.insert(u, ok); }
    ok
}
/// How many files went, how many stayed because they were changed, and how many because another package has them too.
struct Out { gone: usize, stayed: usize, needed: usize }
/// Deletes what is still as it was placed and what no other package brought, then the folders that are empty.
fn take_out<'a>(lines: impl Iterator<Item = &'a Line>, others: &HashSet<String>) -> Out {
    let (mut gone, mut stayed, mut needed, mut folders, mut known) = (0, 0, 0, Vec::new(), HashMap::new());
    for l in lines {
        let p = Path::new(l.path());
        if fs::symlink_metadata(p).is_err() { continue; }
        let folder = matches!(l, Line::Folder(_));
        if others.contains(l.path()) { if !folder { needed += 1; } continue; }
        // A folder on the way that has become a link leads to files of someone else.
        let same = direct(p, &mut known) && unchanged(l);
        if folder { if same { folders.push(p); } continue; }
        if same && fs::remove_file(p).is_ok() { gone += 1; } else { stayed += 1; }
    }
    folders.sort_by_key(|p| std::cmp::Reverse(p.as_os_str().len()));
    for p in folders { let _ = fs::remove_dir(p); }
    Out { gone, stayed, needed }
}

/// "1 file added", "2 files added".
fn files(n: usize) -> String { format!("{n} file{}", if n == 1 { "" } else { "s" }) }
fn were(n: usize) -> &'static str { if n == 1 { "was" } else { "were" } }
/// On another Linux this would put files among the system's own, which has its own way to keep track of them.
fn inside() -> Result<(), String> { if Path::new("/axiom/unpack").exists() { Ok(()) } else { Err("This works only inside AXIOM. Elsewhere, use --list or --to.".into()) } }

/// Until this is let go of, nobody else places or takes out packages. The second of two waits, and then finds the first one's work.
fn alone() -> Result<fs::File, String> {
    let cant = |e| format!("Another package can't be waited for: {e}.");
    let f = fs::File::open("/axiom/unpack").map_err(cant)?;
    let mut tries = 0;
    while f.try_lock().is_err() {
        tries += 1;
        if tries == 20 { eprintln!("Waiting until another package is done."); f.lock().map_err(cant)?; break; }
        std::thread::sleep(Duration::from_millis(50));
    }
    // Left when AXIOM was turned off while a file was being made.
    let _ = fs::remove_file(part());
    Ok(f)
}
fn part() -> PathBuf { Path::new(RECORDS).join(".part") }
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
fn names() -> Vec<String> { fs::read_dir(RECORDS).into_iter().flatten().flatten().filter_map(|f| Some(f.file_name().to_str()?.strip_suffix(".files")?.to_string())).filter(|n| named(n)).collect() }
/// Every path that other packages brought. What two of them brought goes with the last one.
fn others(name: &str) -> HashSet<String> { names().iter().filter(|n| *n != name).filter_map(|n| recorded(n).ok()?).flat_map(|r| r.lines).map(|l| l.path().to_string()).collect() }
fn installed() -> Result<(), String> {
    let mut all = names();
    all.sort();
    if all.is_empty() { say!("No packages have been added."); }
    for n in all { match recorded(&n) { Ok(Some(r)) if r.finished => say!("{n} {}", r.version), Ok(_) => say!("{n} (only partly in place)"), Err(why) => say!("{why}") } }
    Ok(())
}
fn remove(name: &str) -> Result<(), String> {
    let _alone = alone()?;
    let mut r = recorded(name)?.ok_or_else(|| format!("There's no package called {} here.", name.chars().filter(|c| !c.is_control()).collect::<String>()))?;
    // From here on only a part of it is there, whatever happens. When memory is too full to say so, taking out is what helps.
    r.finished = false;
    let _ = keep(&r);
    let Out { gone, stayed, needed } = take_out(r.lines.iter(), &others(name));
    fs::remove_file(record_of(name)).map_err(|e| format!("The list of what {name} brought can't be deleted: {e}."))?;
    say!("{name}: {} removed.", files(gone));
    if stayed > 0 { say!("{stayed} {} changed since and {} left.", were(stayed), were(stayed)); }
    if needed > 0 { say!("{needed} {} still needed by another package and {} left.", if needed == 1 { "is" } else { "are" }, were(needed)); }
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
            let others = others(name);
            if let Some(r) = half { take_out(r.lines.iter(), &others); }
            place(&p, &others)?
        }
    };
    drop(alone);
    let (found, main) = programs(&r);
    match main.as_slice().first().map_or(&found[..], std::slice::from_ref) {
        [one] => {
            // Asked first, because `exec` hands what the kernel refuses to the shell, which would read a program as a script.
            if let Some(why) = userland::explain(&one.1) { return Err(format!("{}: {why}", one.0)); }
            if wrapped(Path::new(&one.1)) { return Err(format!("{}: {WRAPPED}", one.0)); }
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
fn place(p: &Package, others: &HashSet<String>) -> Result<Record, String> {
    let (name, version, root) = (&p.says.name, &p.says.version, Path::new("/"));
    let room = Room::at(root);
    let t = p.unpacked(&room)?;
    let plan = (p.read)(&t).and_then(|t| plan(&t, root, others)).map_err(|b| wrong(&p.file, b))?;
    let mut r = Record { name: name.clone(), version: version.clone(), finished: false, lines: plan.steps.iter().map(|s| &s.line).chain(&plan.shared).cloned().collect() };
    // What can't be read back could never be taken out.
    if Record::read(&r.write()).as_ref() != Some(&r) { return Err(wrong(&p.file, Bad::Unsafe(UNSHOWN))); }
    let size = plan.size() + r.write().len() as u64 + 1024;
    if size > room.least() { return Err(room.short(&p.file, Some(size))); }
    let failed = |e| format!("The list of what {name} brings can't be written: {e}. Nothing was added.");
    keep(&r).map_err(failed)?;
    plan.place(&part()).inspect_err(|_| { let _ = fs::remove_file(record_of(name)); })?;
    r.finished = true;
    keep(&r).map_err(|e| { take_out(r.lines.iter(), others); let _ = fs::remove_file(record_of(name)); failed(e) })?;
    say!("{name} {version}: {} added.", files(plan.files()));
    if plan.left > 0 { say!("{} {} already here and {} left alone.", plan.left, were(plan.left), were(plan.left)); }
    say!("To take it out again: unpack --remove {name}");
    if !room.lasts { say!("It will be gone when AXIOM is turned off."); }
    if !p.says.needs.is_empty() { 
        let (n, more) = (&p.says.needs, p.says.needs.len().saturating_sub(30));
        say!("It may also need: {}{}.", n[..n.len() - more].join(", "), if more > 0 { format!(" and {more} more") } else { String::new() });
    }
    Ok(r)
}
const WRAPPED: &str = "it is another package, not a program.";
/// Whether starting this would open a package again. One that holds itself would do that for ever.
fn wrapped(p: &Path) -> bool {
    let mut p = p.to_path_buf();
    // A script's program may be a script too. The kernel gives up after a few.
    for _ in 0..8 {
        if p.canonicalize().is_ok_and(|p| p == Path::new("/axiom/unpack")) { return true; }
        let mut b = Vec::new();
        if !fs::metadata(&p).is_ok_and(|m| m.is_file()) || fs::File::open(&p).and_then(|f| f.take(4096).read_to_end(&mut b)).is_err() { return false; }
        if b.starts_with(b"!<arch>\ndebian") || b.starts_with(&RPM) || b.starts_with(b"\x7fELF") && b.get(8..10) == Some(b"AI") { return true; }
        let Some(l) = b.strip_prefix(b"#!") else { return false };
        let l = l.split(|c| *c == b'\n').next().unwrap_or(&[]).trim_ascii();
        p = PathBuf::from(std::ffi::OsStr::from_bytes(l.split(|c| c.is_ascii_whitespace()).next().unwrap_or(&[])));
    }
    false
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

/// An AppImage is a program. Packages aren't.
fn program(p: &Path) -> Option<fs::File> {
    if !fs::metadata(p).is_ok_and(|m| m.is_file()) { return None; }
    let (f, mut b) = (fs::File::open(p).ok()?, [0; 4]);
    f.read_exact_at(&mut b, 0).ok().filter(|_| b == *b"\x7fELF").map(|_| f)
}
/// What is behind the program. With `most` 0 it can only be listed.
fn image<'a>(file: &str, read: &'a squash::Read<'a>, len: u64, most: u64) -> Result<squash::Image<'a>, String> {
    let bad = |b| wrong(file, b);
    let (mut mark, mut there) = ([0; 10], [0; 4]);
    if read(0, &mut mark) && mark[4] == 1 { return Err(format!("{file}: It was made for 32-bit computers. AXIOM runs 64-bit Linux programs so far.")); }
    // Some tools blank the mark out, but whoever has it is an AppImage.
    let (at, marked) = (squash::behind(read, len), mark[8..] == *b"AI");
    if !marked && !at.as_ref().is_ok_and(|at| read(*at, &mut there) && there == *b"hsqs") { return Err(format!("There's nothing to unpack in {file}: it's a program, not an AppImage.")); }
    let at = at.map_err(bad)?;
    squash::Image::open(read, at, len, most, |b| crypto::sum(&[b])).map_err(bad)
}
/// Unpacks an AppImage into a folder that has nothing in it, one block at a time. Says how many files there are. An error without words: a person ended it.
fn spread(file: &str, f: &fs::File, folder: &Path, room: &Room) -> Result<usize, String> {
    let ended = |why| if ASKED.load(SeqCst) != 0 { String::new() } else { why };
    let read = |at: u64, b: &mut [u8]| ASKED.load(SeqCst) == 0 && f.read_exact_at(b, at).is_ok();
    let mut i = image(file, &read, f.metadata().map_or(0, |m| m.len()), room.least()).map_err(ended)?;
    // The save disk keeps each file once. In memory the kernel copies it to make it longer.
    if i.peak > room.memory { return Err(Room { kept: room.memory, lasts: false, ..*room }.short(file, Some(i.peak))); }
    if i.size > room.kept { return Err(Room { memory: u64::MAX, ..*room }.short(file, Some(i.size))); }
    let (all, mut made) = (std::mem::take(&mut i.all), Vec::new());
    if let Err(why) = fill(file, &mut i, &all, folder, &mut made) {
        // Only what was made here: somebody may have put something of their own beside it.
        for t in made.into_iter().rev() { let p = folder.join(&t.path); let _ = if let squash::Kind::Folder = t.what { fs::remove_dir(p) } else { fs::remove_file(p) }; }
        return Err(ended(why));
    }
    Ok(all.iter().filter(|t| !matches!(t.what, squash::Kind::Folder)).count())
}
/// `made` gets what is there afterwards, also when it fails.
fn fill<'a>(file: &str, i: &mut squash::Image, all: &'a [squash::Thing], folder: &Path, made: &mut Vec<&'a squash::Thing>) -> Result<(), String> {
    let failed = |t: &squash::Thing, e: io::Error| format!("{} can't be added: {}. Nothing was kept.", t.path, if matches!(e.raw_os_error(), Some(12 | 28)) { "there isn't enough room for it".into() } else { e.to_string() });
    let at = |t: &squash::Thing| folder.join(&t.path);
    let go_on = || if ASKED.load(SeqCst) == 0 { Ok(()) } else { Err(String::new()) };
    let mut files = Vec::new();
    for t in all { match &t.what { squash::Kind::Folder => { go_on()?; fs::DirBuilder::new().mode(0o700).create(at(t)).map_err(|e| failed(t, e))?; made.push(t); } squash::Kind::File(f) => files.push((t, f)), _ => {} } }
    files.sort_by_key(|f| i.order(f.1));
    for (t, f) in files {
        go_on()?;
        let mut out = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(at(t)).map_err(|e| failed(t, e))?;
        made.push(t);
        // All its room at once, or the kernel would copy it again and again. It gives a third of what is free in one step, so a large one takes two.
        out.set_len(f.size).or_else(|_| out.set_len(f.size / 2).and_then(|_| out.set_len(f.size))).map_err(|e| failed(t, e))?;
        let mut trouble = None;
        let whole = i.write(f, &mut |b| { if go_on().is_err() { return false; } out.write_all(b).map_err(|e| trouble = Some(e)).is_ok() }).map_err(|b| wrong(file, b))?;
        if let Some(e) = trouble { return Err(failed(t, e)); }
        if !whole { return Err(String::new()); }
        out.set_permissions(fs::Permissions::from_mode(t.mode)).map_err(|e| failed(t, e))?;
        let _ = out.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(t.time));
    }
    // Links last: nothing is written through one.
    for t in all {
        match &t.what { squash::Kind::Hard(n) => fs::hard_link(at(&all[*n]), at(t)), squash::Kind::Link(to) => std::os::unix::fs::symlink(to, at(t)), _ => continue }.map_err(|e| failed(t, e))?;
        made.push(t);
        go_on()?;
    }
    // Whoever unpacked a folder has to be able to delete it again.
    for t in all.iter().rev() { if let squash::Kind::Folder = t.what { let _ = fs::set_permissions(at(t), fs::Permissions::from_mode(t.mode | 0o700)); } }
    go_on()
}
fn to_folder(folder: &Path, path: &Path, f: &fs::File) -> Result<(), String> {
    let (file, cant) = (short(path), |e| format!("{} can't be used: {e}.", folder.display()));
    fs::create_dir_all(folder).map_err(cant)?;
    if fs::read_dir(folder).map_err(cant)?.next().is_some() { return Err(format!("{} isn't empty. An AppImage is unpacked only into a new folder or an empty one.", folder.display())); }
    let room = Room::at(folder);
    // Nothing but a block of it is in memory besides the files.
    let room = Room { memory: free(&room), ..room };
    let n = spread(&file, f, folder, &room)?;
    say!("{file}: {} added to {}.", files(n), folder.display());
    Ok(())
}
/// The memory there is, less some for all else.
fn free(r: &Room) -> u64 { (2 * r.memory).saturating_sub(64 * MB) }

unsafe extern "C" { fn signal(n: i32, h: usize) -> usize; }
/// What a signal asked for, and the program it is handed on to.
static ASKED: AtomicI32 = AtomicI32::new(0);
static CHILD: AtomicI32 = AtomicI32::new(0);
extern "C" fn asked(n: i32) { ASKED.store(n, SeqCst); let c = CHILD.load(SeqCst); if n == 15 && c > 0 { syscall(62, [c as u64, 15, 0, 0, 0, 0]); } }

/// What ends the program from the terminal must not end this before the folder is gone. What was to be ignored still is, for the program too.
fn listen() { for n in [1, 2, 3, 15] { unsafe { if signal(n, asked as *const () as usize) == 1 { signal(n, 1); } } } }

const APPS: &str = ".appimage-";
/// The lock of such a folder, if nobody uses it any more. Not that of a link that has taken its place.
fn unused(p: &Path) -> Option<fs::File> { fs::OpenOptions::new().read(true).custom_flags(0o600000).open(p).ok().filter(|f| f.try_lock().is_ok()) }
/// Deletes a folder with all that is in it. The library keeps a file open for each folder on the way down, and a program may have made more of them than it
/// may open: then those further down are moved up first.
fn clear(folder: &Path) {
    if fs::remove_dir_all(folder).is_ok() { return; }
    let (inside, mut n) = (|p: &Path| fs::read_dir(p).into_iter().flatten().flatten().map(|e| (e.path(), e.file_type().is_ok_and(|t| t.is_dir()))).collect::<Vec<_>>(), 0);
    loop {
        let mut gone = false;
        for (d, _) in inside(folder).into_iter().filter(|e| e.1) {
            let _ = fs::set_permissions(&d, fs::Permissions::from_mode(0o700));
            for (p, is_folder) in inside(&d) { n += 1; let _ = if is_folder { fs::rename(p, folder.join(format!(".{}-{n}", std::process::id()))) } else { fs::remove_file(p) }; }
            gone |= fs::remove_dir(d).is_ok();
        }
        if !gone { break; }
    }
    let _ = fs::remove_dir_all(folder);
}
/// A new folder in memory, and its lock, which the program inherits. As long as somebody has that, nobody deletes the folder.
fn place_for(file: &str) -> Result<(PathBuf, fs::File), String> {
    let _alone = alone()?;
    // Not before: whoever only waits can be ended as any program.
    listen();
    let cant = |e| format!("There's no place to unpack {file} in: {e}.");
    // Those of programs that were ended together with the `unpack` that waited for them, as when a window is closed.
    for e in fs::read_dir("/tmp").map_err(cant)?.flatten() {
        if !e.file_name().as_bytes().starts_with(APPS.as_bytes()) || !e.file_type().is_ok_and(|t| t.is_dir()) { continue; }
        if let Some(_lock) = unused(&e.path()) { clear(&e.path()); }
    }
    let name: String = file.chars().filter(|c| c.is_ascii_alphanumeric() || "+-._".contains(*c)).take(50).collect();
    for n in 0..10_000 {
        let p = PathBuf::from(format!("/tmp/{APPS}{name}-{n}"));
        match fs::DirBuilder::new().mode(0o700).create(&p) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            r => r.map_err(cant)?,
        }
        let f = fs::File::open(&p).map_err(cant)?;
        f.lock().map_err(cant)?;
        // Not closed when a program starts.
        syscall(72, [f.as_raw_fd() as u64, 2, 0, 0, 0, 0]);
        return Ok((p, f));
    }
    Err(cant(io::ErrorKind::AlreadyExists.into()))
}
/// Launchers throw away what their apps print. Then the reason comes in a window, or a person clicks and nothing happens.
fn tell(file: &str, why: String) -> String {
    if !why.is_empty() && !io::stderr().is_terminal() { let _ = userland::tell(file, &why); }
    why
}
/// Unpacks an AppImage, runs it, waits, and cleans up. Ends as the program did.
fn start(path: &Path, f: &fs::File, args: &[std::ffi::OsString]) -> Result<(), String> {
    let file = short(path);
    if let Some(o) = args.first().map(|a| a.to_string_lossy()).filter(|a| a.starts_with("--appimage-")) { return Err(format!("Only the AppImage's own starter knows {}. To unpack it: unpack --to FOLDER {file}", o.chars().filter(|c| !c.is_control()).collect::<String>())); }
    let own = path.canonicalize().map_err(|e| tell(&file, format!("{file} can't be read: {e}.")))?;
    let (folder, lock) = place_for(&file).map_err(|why| tell(&file, why))?;
    let code = started(path, &file, f, &folder, &own, args);
    // Once the lock is gone, the same AppImage may start, clear this away and make a folder of the same name. That one isn't this.
    let own = lock.metadata().map(|m| m.ino()).ok();
    drop(lock);
    // A program that goes on after its starter still needs its files: the next AppImage deletes them. One that is just ending gets a moment.
    for _ in 0..10 {
        if let Some(l) = unused(&folder) {
            // While this lock is held nobody else deletes the folder, so the name stays with it.
            if own.is_some() && l.metadata().map(|m| m.ino()).ok() == own && fs::symlink_metadata(&folder).map(|m| m.ino()).ok() == own { clear(&folder); }
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    std::process::exit(code.unwrap_or_else(|why| { if why.is_empty() { 128 + ASKED.load(SeqCst) } else { eprintln!("{}", tell(&file, why)); 1 } }))
}
/// The program's exit code. An error without words: a person ended it while it was being unpacked.
fn started(path: &Path, file: &str, f: &fs::File, folder: &Path, own: &Path, args: &[std::ffi::OsString]) -> Result<i32, String> {
    let most = free(&Room::at(folder));
    spread(file, f, folder, &Room { kept: most, memory: most, lasts: false }).map_err(|w| w.replace("Nothing was added", "It wasn't started"))?;
    let run = folder.join("AppRun");
    if !run.canonicalize().is_ok_and(|r| r.starts_with(folder) && r.is_file()) { return Err(wrong(file, Bad::Damaged("its starter is missing"))); }
    if let Some(why) = userland::explain(run.as_os_str().as_bytes()) { return Err(format!("{file}: {why}")); }
    if wrapped(&run) { return Err(format!("{file}: {WRAPPED}")); }
    if ASKED.load(SeqCst) != 0 { return Err(String::new()); }
    let here = std::env::current_dir().unwrap_or_else(|_| "/".into());
    let mut c = std::process::Command::new(&run).args(args).env("APPIMAGE", own).env("APPDIR", folder).env("ARGV0", path).env("OWD", here).spawn().map_err(|e| format!("{file} can't be started: {e}."))?;
    CHILD.store(c.id() as i32, SeqCst);
    // One that came just before.
    let n = ASKED.load(SeqCst);
    if n != 0 { syscall(62, [c.id() as u64, n as u64, 0, 0, 0, 0]); }
    let s = c.wait().map_err(|e| format!("{file} can't be waited for: {e}."))?;
    // Its number may be somebody else's from now on.
    CHILD.store(0, SeqCst);
    Ok(s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0)))
}

fn list(path: &Path) -> Result<(), String> {
    if let Some(f) = program(path) {
        let read = |at: u64, b: &mut [u8]| f.read_exact_at(b, at).is_ok();
        let i = image(&short(path), &read, f.metadata().map_or(0, |m| m.len()), 0)?;
        let mut out = io::BufWriter::new(io::stdout());
        for t in &i.all { let _ = match &t.what { squash::Kind::Folder => writeln!(out, "{}/", t.path), squash::Kind::File(_) => writeln!(out, "{}", t.path), squash::Kind::Link(to) => writeln!(out, "{} -> {to}", t.path), squash::Kind::Hard(n) => writeln!(out, "{} -> {}", t.path, i.all[*n].path) }; }
        return Ok(());
    }
    let p = Package::open(path)?;
    // Nothing is placed, so only memory counts.
    let memory = Room::at(Path::new("/")).memory;
    let t = p.unpacked(&Room { kept: memory, memory, lasts: false })?;
    let mut out = io::BufWriter::new(io::stdout());
    for e in (p.read)(&t).map_err(|b| wrong(&p.file, b))? {
        let _ = match &e.what { What::Folder => writeln!(out, "{}/", e.path), What::File(_) => writeln!(out, "{}", e.path), What::Link(to) | What::Hard(to) => writeln!(out, "{} -> {to}", e.path) };
    }
    Ok(())
}
fn to(folder: &Path, p: &Package) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|e| format!("{} can't be used: {e}.", folder.display()))?;
    let room = Room::at(folder);
    let t = p.unpacked(&room)?;
    let plan = (p.read)(&t).and_then(|t| plan(&t, folder, &HashSet::new())).map_err(|b| wrong(&p.file, b))?;
    if plan.size() > room.kept { return Err(room.short(&p.file, Some(plan.size()))); }
    // Nothing that is there, and nothing that the package brings, has this name.
    let root = folder.canonicalize().map_err(|e| format!("{} can't be used: {e}.", folder.display()))?;
    let taken: HashSet<&str> = plan.steps.iter().map(|s| s.line.path()).collect();
    let part = (0..).map(|i| root.join(format!(".part{i}"))).find(|p| fs::symlink_metadata(p).is_err() && !p.to_str().is_some_and(|p| taken.contains(p)));
    plan.place(&part.unwrap_or_default())?;
    say!("{} {}: {} added to {}.", p.says.name, p.says.version, files(plan.files()), folder.display());
    if plan.left > 0 { say!("{} {} already there and {} left alone.", plan.left, were(plan.left), were(plan.left)); }
    Ok(())
}
