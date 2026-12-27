//! Keeps files between starts. The start-up disk is never written to: a second disk, the save
//! disk, holds a log of what became different, and it is put back on top at the next start.
//!
//! Changes are found by comparing the tree with what was last written, so every change to a file
//! has to go through `fs::Node`. Folders can be 2,000 deep, so nothing here may call itself once
//! per folder.
mod format;
use core::ops::Bound::{Excluded, Unbounded};
use alloc::{collections::{BTreeMap, BTreeSet}, format, string::String, vec::Vec};
use crate::{arch::{self, Global}, blk, desktop, fs::{self, Data, Kind, Node, NodeRef}, log, mem};
use format::*;

/// What tells one state of a file from another: its number, version, mode and time.
type State = (u64, u64, u32, u64);
type Tree = BTreeMap<String, State>;
/// `base` is the tree as the start-up disk had it, `last` as it was last written.
struct Save { disk: usize, log: Log, base: Tree, last: Tree, stopped: Option<i32>, full: bool, told: bool, done: u64, seen: u64, quiet: u64, first: u64 }
static SAVE: Global<Option<Save>> = Global::new(None);
/// A title and a text for the person, kept until there is a desktop to show it on.
static TELL: Global<Option<(&str, &str)>> = Global::new(None);

const NONE: (&str, &str) = ("Files won't be kept", "AXIOM was started without a save disk, so new and changed files will be lost when it is turned off.");
const FULL: (&str, &str) = ("The save disk is full", "There is no room left to keep new changes. Delete files you don't need; until then, new changes will be lost when AXIOM is turned off.");
const FAILED: (&str, &str) = ("Saving stopped working", "The save disk gave an error. Changes from now on will be lost when AXIOM is turned off.");
const LEFT: (&str, &str) = ("A file couldn't be saved", "A changed file couldn't be read, or there isn't enough memory for it, so its change will be lost when AXIOM is turned off. Everything else is saved.");
const PARTLY: (&str, &str) = ("Some files weren't brought back", "The save disk couldn't be read completely. It won't be changed, so nothing more is lost, but new changes will be gone when AXIOM is turned off.");

/// `/axiom` is left out so that a damaged system file is whole again at the next start.
pub fn unsaved(path: &str) -> bool { ["/tmp", "/var/tmp", "/proc", "/dev", "/axiom"].iter().any(|u| path.strip_prefix(u).is_some_and(|r| r.is_empty() || r.starts_with('/'))) }
fn state(n: &Node) -> State { (n.ino, n.ver.get(), n.mode.get(), n.mtime.get()) }
fn tree(all: &[(String, NodeRef)]) -> Tree { all.iter().map(|(p, n)| (p.clone(), state(n))).collect() }

/// Everything that is saved, folders before what is in them.
fn walk() -> Vec<(String, NodeRef)> {
    static SKIPPED: Global<bool> = Global::new(false);
    let (mut all, mut i) = (Vec::new(), 0);
    let mut at = Some((String::new(), fs::root()));
    while let Some((path, node)) = at {
        for (name, n) in node.list() {
            let p = format!("{path}/{name}");
            if unsaved(&p) { continue; }
            let kind = match &*n.kind.borrow() { Kind::File(_) => FILE, Kind::Dir(_) => FOLDER, Kind::Link(_) => LINK, Kind::Dev(_) | Kind::Sock(_) | Kind::Fifo(_) => continue };
            if !allowed(kind, p.len() as u64, if kind == FOLDER { 0 } else { n.len() }) {
                if !core::mem::replace(SKIPPED.get(), true) { log!("[axiom] a file or folder isn't saved, because its name with all its folders is too long"); }
                continue;
            }
            all.push((p, n));
        }
        at = all.get(i).cloned();
        i += 1;
    }
    all
}
/// Shows everything that `walk` gives, but keeps only the way to where it is: any program can ask for this, and can have made a great many files.
fn each(mut f: impl FnMut(&str, &Node)) {
    let (mut path, mut way) = (String::new(), alloc::vec![(fs::root(), 0, None::<String>)]);
    while let Some((node, len, last)) = way.last_mut() {
        path.truncate(*len);
        let next = match (&*node.kind.borrow(), &*last) {
            (Kind::Dir(m), None) => m.iter().next().map(|(k, n)| (k.clone(), n.clone())),
            (Kind::Dir(m), Some(l)) => m.range::<str, _>((Excluded(l.as_str()), Unbounded)).next().map(|(k, n)| (k.clone(), n.clone())),
            _ => None,
        };
        let Some((name, n)) = next else { way.pop(); continue };
        (path.push('/'), path.push_str(&name));
        *last = Some(name);
        let kind = match &*n.kind.borrow() { Kind::File(_) => FILE, Kind::Dir(_) => FOLDER, Kind::Link(_) => LINK, Kind::Dev(_) | Kind::Sock(_) | Kind::Fifo(_) => continue };
        if unsaved(&path) || !allowed(kind, path.len() as u64, if kind == FOLDER { 0 } else { n.len() }) { continue; }
        f(&path, &n);
        if kind == FOLDER { way.push((n, path.len(), None)); }
    }
}
/// The names in `was` that no longer exist. What was inside a folder that is gone goes with it.
fn gone<'a>(was: &'a Tree, now: &Tree) -> Vec<&'a String> {
    was.keys().filter(|p| !now.contains_key(*p)).filter(|p| { let up = fs::split(p).0; up == "/" || now.contains_key(up) }).collect()
}

/// What these take in a log.
fn sectors(old: &[&String], new: &[&(String, NodeRef)]) -> u64 { old.iter().map(|p| size(p.len() as u64, 0)).sum::<u64>() + new.iter().map(|(p, n)| size(p.len() as u64, n.len())).sum::<u64>() + 1 }

fn put_back(e: Entry) {
    let Ok(path) = String::from_utf8(e.path) else { return };
    let path = fs::normalize("/", &path);
    if path == "/" || unsaved(&path) { return; }
    let (up, name) = fs::split(&path);
    let kind = match e.kind {
        FILE => Kind::File(Data::Own(e.data)),
        LINK => { let Ok(to) = String::from_utf8(e.data) else { return }; Kind::Link(to) }
        FOLDER => Kind::Dir(BTreeMap::new()),
        _ => { if let Some(n) = fs::mkdirs(up).take(name) { drop(n); } return; }
    };
    let up = fs::mkdirs(up);
    let old = up.get(name);
    let n = match &old { Some(o) if e.kind == FOLDER && o.is_dir() => o.clone(), _ => { let n = Node::new(kind, 0); up.take(name); up.insert(name, n.clone()); if let Some(o) = old { drop(o); } n } };
    n.mode.set(e.mode);
    n.mtime.set(e.mtime.saturating_mul(1_000_000_000)); // a damaged disk can say anything
    n.ctime.set(n.mtime.get());
}

/// Finds the save disk and puts back what is on it. The tree must be as the start-up disk has it.
pub fn init() {
    let mut own = None;
    for d in 0..blk::disks() {
        let mut first = [0; 2 * SECTOR];
        match blk::read(d, 0, &mut first).ok().and_then(|_| Header::newest(&first)) {
            Some(h) => { own = Some((d, h)); break; }
            None if !blk::locked(d) => log!("[axiom] disk {d} isn't a save disk and is left alone"),
            None => {}
        }
    }
    let Some((disk, head)) = own else { log!("[axiom] no save disk: files won't be kept"); *TELL.get() = Some(NONE); return };
    let base = tree(&walk());
    let f = replay(head, blk::sectors(disk), |at, b| blk::read(disk, at, b), || mem::usage().0 / 3, |batch| for e in batch { put_back(e); });
    log!("[axiom] save disk: {} saves put back, {} of {} KB used", f.batches, f.log.at / 2, head.half / 2);
    let now = fs::changes();
    let mut s = Save { disk, log: f.log, base, last: tree(&walk()), stopped: None, full: false, told: false, done: now, seen: now, quiet: 0, first: 0 };
    if !f.whole || blk::locked(disk) { s.stop(30, PARTLY); }
    *SAVE.get() = Some(s);
}

impl Save {
    fn tell(&mut self, what: (&'static str, &'static str)) { log!("[axiom] {}", what.0.to_lowercase()); *TELL.get() = Some(what); self.told = true; }
    fn stop(&mut self, e: i32, what: (&'static str, &'static str)) { self.stopped = Some(e); self.tell(what); }

    /// What a whole new copy could still take, and could take in all, in bytes.
    fn space(&self) -> (u64, u64) {
        let (log, mut used, mut there) = (Log::new(self.log.head.next()), 1, BTreeSet::new());
        each(|p, n| {
            let was = self.base.get_key_value(p);
            if let Some((p, _)) = was { there.insert(p.as_str()); }
            if was.is_none_or(|(_, s)| *s != state(n)) { used += size(p.len() as u64, n.len()); }
        });
        // As in `gone`: what was inside a folder that is gone goes with it.
        used += self.base.keys().filter(|p| { let up = fs::split(p).0; !there.contains(p.as_str()) && (up == "/" || there.contains(up)) }).map(|p| size(p.len() as u64, 0)).sum::<u64>();
        (log.room().saturating_sub(used) * SECTOR as u64, log.room() * SECTOR as u64)
    }
    fn save(&mut self) -> Result<(), i32> {
        if let Some(e) = self.stopped { return Err(e); }
        (self.done, self.first) = (fs::changes(), 0);
        let all = walk();
        let mut now = tree(&all);
        let new = |was: &Tree| -> Vec<&(String, NodeRef)> { all.iter().filter(|(p, n)| was.get(p) != Some(&state(n))).collect() };
        let (mut old, mut fresh) = (gone(&self.last, &now), new(&self.last));
        // Nothing is waiting to be saved, so the next time the disk is full is news again.
        if old.is_empty() && fresh.is_empty() { (self.full, self.told) = (false, false); return Ok(()); }
        let mut log = self.log;
        let compact = sectors(&old, &fresh) > log.room();
        if compact {
            // A whole new copy goes to the other half. This one counts until the header changes.
            (old, fresh, log) = (gone(&self.base, &now), new(&self.base), Log::new(log.head.next()));
            if sectors(&old, &fresh) > log.room() {
                if !self.full { self.full = true; self.tell(FULL); }
                return Err(28);
            }
        }
        let disk = self.disk;
        let mut left = Vec::new();
        let written = (|| -> Result<Log, i32> {
            let mut w = Writer::new(log, |at, b: &[u8]| blk::write(disk, at, b));
            for p in old { w.add(GONE, 0, 0, p.as_bytes(), &[])?; }
            for (p, n) in fresh {
                // A start-up file with a new mode is saved whole. What is wrong with it must not keep the others from being saved.
                let whole = match &*n.kind.borrow() { Kind::File(d @ Data::Later(_)) => match d.bytes() { Ok(b) => Some(b.into_owned()), Err(_) => { left.push(p.clone()); continue; } }, _ => None };
                if let Some(b) = whole { w.add(FILE, n.mode.get(), n.mtime.get() / 1_000_000_000, p.as_bytes(), &b)?; continue; }
                let (mode, time, p) = (n.mode.get(), n.mtime.get() / 1_000_000_000, p.as_bytes());
                match &*n.kind.borrow() { Kind::File(Data::Shared(s)) => w.add_pieces(FILE, mode, time, p, s.len(), s.pieces())?, Kind::File(d) => w.add(FILE, mode, time, p, &d.bytes()?)?, Kind::Link(to) => w.add(LINK, mode, time, p, to.as_bytes())?, _ => w.add(FOLDER, mode, time, p, &[])? }
            }
            let end = w.finish()?;
            blk::flush(disk)?;
            if compact { blk::write(disk, end.head.sector(), &end.head.bytes())?; blk::flush(disk)?; }
            Ok(end)
        })();
        match written {
            Ok(end) => {
                // On the save disk they are still as they were.
                let was = if compact { &self.base } else { &self.last };
                for p in &left { match was.get(p) { Some(s) => { now.insert(p.clone(), *s); } None => { now.remove(p); } } }
                if compact { log!("[axiom] save disk: made compact, {} KB used", end.at / 2); } (self.log, self.last, self.full, self.told) = (end, now, false, self.told && !left.is_empty());
                if left.is_empty() { return Ok(()); }
                if !self.told { self.tell(LEFT); }
                Err(5)
            }
            Err(_) => { self.stop(5, FAILED); Err(5) }
        }
    }
}

/// Writes out every change and has the disk keep it. Never call this from the panic handler: the
/// tree may be half changed. Without a save disk there is nothing to do.
pub fn now() -> Result<(), i32> { SAVE.get().as_mut().map_or(Ok(()), |s| s.save()) }
/// Before turning off from the menu. False: something won't be kept and the person hasn't been told
/// yet, so AXIOM stays on to say it.
pub fn may_stop() -> bool { let told = SAVE.get().as_ref().is_none_or(|s| s.told); now().is_ok() || told }
/// How many bytes more can be kept at this path, and how many in all. `None` where nothing is kept.
pub fn space(path: &str) -> Option<(u64, u64)> { SAVE.get().as_ref().filter(|s| s.stopped.is_none() && !unsaved(path)).map(|s| s.space()) }
/// For /proc/mounts: whether files are being kept.
pub fn working() -> bool { SAVE.get().as_ref().is_some_and(|s| s.stopped.is_none()) }

/// Called all the time from the main loop. A file is saved whole, so one that keeps growing waits
/// until it has been quiet for 2 seconds, or for 30 at most.
pub fn tick() {
    if let Some((title, text)) = TELL.get().take() && !*crate::SCRIPTED.get() { desktop::message(title, text); }
    let Some(s) = SAVE.get() else { return };
    let (now, count) = (arch::now_ns(), fs::changes());
    if s.stopped.is_some() || count == s.done { return; }
    if s.first == 0 { s.first = now; }
    if count != s.seen { (s.seen, s.quiet) = (count, now); }
    if now - s.quiet > 2_000_000_000 || now - s.first > 30_000_000_000 { let _ = s.save(); }
}
