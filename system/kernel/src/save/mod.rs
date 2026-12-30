//! Keeps files between starts. The start-up disk is never written to: a second disk, the save
//! disk, holds a log of what became different, and it is put back on top at the next start.
//!
//! Changes are found by comparing the tree with what was last written, so every change to a file
//! has to go through `fs::Node`. Folders can be 2,000 deep, so nothing here may call itself once
//! per folder.
mod format;
use core::ops::Bound::{Excluded, Unbounded};
use alloc::{collections::{BTreeMap, BTreeSet}, format, string::String, vec::Vec};
use crate::{arch::{self, Global}, blk, desktop, fs::{self, Data, Kind, Node, NodeRef}, lazy, log, mem};
use format::*;

/// What tells one state of a file from another: its number, version, mode and time.
type State = (u64, u64, u32, u64);
type Tree = BTreeMap<String, State>;
/// `bad` are the files, by number and version, that are left out because the start-up disk can't be read there, and `warned` those the person knows of.
/// `base` is the tree as the start-up disk had it, `last` as it was last written.
struct Save { disk: usize, log: Log, base: Tree, last: Tree, stopped: Option<i32>, full: bool, told: bool, done: u64, seen: u64, quiet: u64, first: u64, bad: BTreeSet<(u64, u64)>, warned: BTreeSet<(u64, u64)> }
static SAVE: Global<Option<Save>> = Global::new(None);
/// A title and a text for the person, kept until there is a desktop to show it on.
static TELL: Global<Option<(&str, &str)>> = Global::new(None);

const NONE: (&str, &str) = ("Files won't be kept", "AXIOM was started without a save disk, so new and changed files will be lost when it is turned off.");
const FULL: (&str, &str) = ("The save disk is full", "There is no room left to keep new changes. Delete files you don't need; until then, new changes will be lost when AXIOM is turned off.");
const FAILED: (&str, &str) = ("Saving stopped working", "The save disk gave an error. Changes from now on will be lost when AXIOM is turned off.");
const LEFT: (&str, &str) = ("A file couldn't be saved", "A file that was moved or changed can't be read from the start-up disk. When AXIOM is turned off, it will be back where it was before. Everything else is saved.");
const LONG: (&str, &str) = ("A name is too long to be saved", "The names of a file and all the folders it is in are too long together. It will be gone when AXIOM is turned off. Everything else is saved. Give its folders shorter names to keep it.");
const NEEDED: (&str, &str) = ("Saving stopped working", "A part of the start-up disk that is needed for saving can't be read any more. What was saved before is safe, but new changes will be lost when AXIOM is turned off.");
const PARTLY: (&str, &str) = ("Some files weren't brought back", "The save disk couldn't be read completely. It won't be changed, so nothing more is lost, but new changes will be gone when AXIOM is turned off.");

/// `/axiom` is left out so that a damaged system file is whole again at the next start.
pub fn unsaved(path: &str) -> bool { ["/tmp", "/var/tmp", "/run", "/proc", "/dev", "/axiom"].iter().any(|u| path.strip_prefix(u).is_some_and(|r| r.is_empty() || r.starts_with('/'))) }
fn state(n: &Node) -> State { (n.ino, n.ver.get(), n.mode.get(), n.mtime.get()) }
fn tree(all: &[(String, NodeRef)]) -> Tree { all.iter().map(|(p, n)| (p.clone(), state(n))).collect() }

/// Has the desktop tell the person.
fn note(what: (&'static str, &'static str)) { log!("[axiom] {}", what.0.to_lowercase()); *TELL.get() = Some(what); }
/// Everything that is saved, folders before what is in them.
fn walk() -> Vec<(String, NodeRef)> {
    static SKIPPED: Global<bool> = Global::new(false);
    let (mut all, mut i) = (Vec::new(), 0);
    let mut at = Some((String::new(), fs::root()));
    while let Some((path, node)) = at {
        for (name, n) in node.list() {
            let p = format!("{path}/{name}");
            if unsaved(&p) { continue; }
            let kind = match &*n.kind.borrow() { Kind::File(_) => FILE, Kind::Dir(_) => FOLDER, Kind::Link(_) => LINK, Kind::Dev(_) | Kind::Sock(_) | Kind::Fifo(_) | Kind::Map(..) | Kind::Leads(..) => continue };
            if !allowed(kind, p.len() as u64, if kind == FOLDER { 0 } else { n.len() }) {
                if !core::mem::replace(SKIPPED.get(), true) { note(LONG); }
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
        let kind = match &*n.kind.borrow() { Kind::File(_) => FILE, Kind::Dir(_) => FOLDER, Kind::Link(_) => LINK, Kind::Dev(_) | Kind::Sock(_) | Kind::Fifo(_) | Kind::Map(..) | Kind::Leads(..) => continue };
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
    // One form for each name, whoever wrote this disk.
    let one = |s: &str| crate::name::kept(&crate::name::raw(s));
    let path = fs::normalize("/", &one(&path));
    if path == "/" || unsaved(&path) { return; }
    let (up, name) = fs::split(&path);
    let kind = match e.kind {
        FILE => Kind::File(Data::Own(e.data)),
        LINK => { let Ok(to) = String::from_utf8(e.data) else { return }; Kind::Link(one(&to)) }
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
    let mut s = Save { disk, log: f.log, base, last: tree(&walk()), stopped: None, full: false, told: false, done: now, seen: now, quiet: 0, first: 0, bad: BTreeSet::new(), warned: BTreeSet::new() };
    if !f.whole || blk::locked(disk) { s.stop(30, PARTLY); }
    *SAVE.get() = Some(s);
}

impl Save {
    fn tell(&mut self, what: (&'static str, &'static str)) { note(what); self.told = true; }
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
    /// `now` as it can be saved: files in `bad` stay as they were in `was`, with the folders they were in.
    fn without_bad(&self, all: &[(String, NodeRef)], now: &Tree, was: &Tree) -> Tree {
        let bad = |s: &State| self.bad.iter().any(|b| b.0 == s.0);
        let mut can: Tree = now.iter().filter(|(_, s)| !self.bad.contains(&(s.0, s.1))).map(|(p, s)| (p.clone(), *s)).collect();
        for (path, s) in was.iter().filter(|(_, s)| bad(s)) {
            // Where something else has its name now, or is in the way, that is what gets saved.
            if can.contains_key(path) { continue; }
            let (mut up, mut add) = (fs::split(path).0, alloc::vec![(path.clone(), *s)]);
            while up != "/" && !can.contains_key(up) { if let Some(s) = was.get(up) { add.push((up.into(), *s)); } up = fs::split(up).0; }
            if up == "/" || all.iter().any(|(p, n)| p == up && n.is_dir()) || was.get(up).is_some_and(|s| can.get(up) == Some(s)) { can.extend(add); }
        }
        // What a file that is left out has taken the place of stays as well.
        for (p, s) in now.iter().filter(|(_, s)| self.bad.contains(&(s.0, s.1))) { if let Some(old) = was.get(p).filter(|o| *o != s) { can.entry(p.clone()).or_insert(*old); } }
        can
    }
    fn save(&mut self) -> Result<(), i32> {
        if let Some(e) = self.stopped { return Err(e); }
        (self.done, self.first) = (fs::changes(), 0);
        let all = walk();
        let now = tree(&all);
        // What was deleted, or has new contents, is no trouble any more.
        self.bad.retain(|b| now.values().any(|s| (s.0, s.1) == *b));
        // Each round leaves out one more file, so this ends.
        loop {
            match self.batch(&all, &now) {
                Ok(None) => break,
                Ok(Some(file)) => { self.bad.insert(file); }
                Err(e) => return Err(e),
            }
        }
        if !self.bad.is_subset(&self.warned) { let told = self.told; self.tell(LEFT); (self.told, self.warned) = (told, self.bad.clone()); }
        Ok(())
    }
    /// Writes one batch. When a file can't be read, says which: what was written until then doesn't count, and the next batch goes over it.
    fn batch(&mut self, all: &[(String, NodeRef)], now: &Tree) -> Result<Option<(u64, u64)>, i32> {
        let mut can = self.without_bad(all, now, &self.last);
        // What is kept as it was isn't in `now` that way, and there is nothing to write for it.
        let new = |can: &Tree, was: &Tree| -> Vec<&(String, NodeRef)> { all.iter().filter(|(p, n)| can.get(p) == Some(&state(n)) && was.get(p) != Some(&state(n))).collect() };
        let (mut old, mut fresh) = (gone(&self.last, &can), new(&can, &self.last));
        // Nothing is waiting to be saved, so the next time the disk is full is news again.
        if old.is_empty() && fresh.is_empty() { (self.full, self.told) = (false, false); return Ok(None); }
        let mut log = self.log;
        let compact = sectors(&old, &fresh) > log.room();
        if compact {
            // A whole new copy goes to the other half. This one counts until the header changes. What can't be written now and isn't on
            // the start-up disk that way is only here, and would be lost.
            if can.iter().any(|(p, s)| (now.get(p) != Some(s) || self.bad.contains(&(s.0, s.1))) && self.base.get(p) != Some(s)) { self.stop(5, NEEDED); return Err(5); }
            can = self.without_bad(all, now, &self.base);
            (old, fresh, log) = (gone(&self.base, &can), new(&can, &self.base), Log::new(log.head.next()));
            if sectors(&old, &fresh) > log.room() {
                if !self.full { self.full = true; self.tell(FULL); }
                return Err(28);
            }
        }
        let disk = self.disk;
        let mut unread = None;
        let written = (|| -> Result<Log, i32> {
            let mut w = Writer::new(log, |at, b: &[u8]| blk::write(disk, at, b));
            for p in old { w.add(GONE, 0, 0, p.as_bytes(), &[])?; }
            for (p, n) in fresh {
                let (mode, time, p) = (n.mode.get(), n.mtime.get() / 1_000_000_000, p.as_bytes());
                // Adding up a large file takes long, too.
                let heard = |_: &&[u8]| crate::snd::poll();
                match &*n.kind.borrow() {
                    // A start-up file with a new name or mode is saved whole.
                    Kind::File(Data::Later(l)) => w.add_from(FILE, mode, time, p, l.len, |at, b| lazy::read(*l, at, b).map(|_| ()).inspect_err(|_| unread = Some((n.ino, n.ver.get()))))?,
                    Kind::File(Data::Shared(s)) => w.add_pieces(FILE, mode, time, p, s.len(), s.pieces().inspect(heard))?,
                    Kind::File(d) => { let b = d.bytes()?; w.add_pieces(FILE, mode, time, p, b.len() as u64, b.chunks(1 << 20).inspect(heard))? }
                    Kind::Link(to) => w.add(LINK, mode, time, p, to.as_bytes())?,
                    _ => w.add(FOLDER, mode, time, p, &[])?,
                }
            }
            let end = w.finish()?;
            blk::flush(disk)?;
            if compact { blk::write(disk, end.head.sector(), &end.head.bytes())?; blk::flush(disk)?; }
            Ok(end)
        })();
        match written {
            Ok(end) => { if compact { log!("[axiom] save disk: made compact, {} KB used", end.at / 2); } (self.log, self.last, self.full, self.told) = (end, can, false, false); Ok(None) }
            Err(_) if unread.is_some() => Ok(unread),
            Err(_) => { self.stop(5, FAILED); Err(5) }
        }
    }
}

/// Writes out every change and has the disk keep it. Never call this from the panic handler: the
/// tree may be half changed. Without a save disk there is nothing to do.
pub fn now() -> Result<(), i32> { SAVE.get().as_mut().map_or(Ok(()), |s| s.save()) }
/// Before turning off from the menu. False: something won't be kept and the person hasn't been told
/// yet, so AXIOM stays on to say it.
pub fn may_stop() -> bool {
    let Some(s) = SAVE.get() else { return true };
    let (told, warned) = (s.told, s.warned.clone());
    // The last chance for what couldn't be read before.
    s.bad.clear();
    (s.save().is_ok() || told) && s.bad.is_subset(&warned)
}
/// Whether this file isn't one of those that are left out.
pub fn kept(n: &Node) -> bool { SAVE.get().as_ref().is_none_or(|s| !s.bad.contains(&(n.ino, n.ver.get()))) }
/// How many bytes more can be kept at this path, and how many in all. `None` where nothing is kept.
pub fn space(path: &str) -> Option<(u64, u64)> { SAVE.get().as_ref().filter(|s| s.stopped.is_none() && !unsaved(path)).map(|s| s.space()) }
/// For /proc/mounts: whether files are being kept.
pub fn working() -> bool { SAVE.get().as_ref().is_some_and(|s| s.stopped.is_none()) }

/// Whether what is changed now is still there after turning off.
pub fn keeps() -> bool { SAVE.get().as_ref().is_some_and(|s| s.stopped.is_none() && !s.full) }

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
