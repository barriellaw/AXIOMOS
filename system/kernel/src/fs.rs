//! Files. The start-up disk's files are read when they are needed (`lazy`) or were all read by the loader, and new or
//! changed files are kept by `save`, which finds them by the versions and the count here.
use alloc::{boxed::Box, borrow::{Cow, ToOwned}, collections::{BTreeMap, VecDeque}, format, rc::{Rc, Weak}, string::{String, ToString}, vec::Vec};
use core::{cell::{Cell, RefCell}, cmp::Ordering};
use crate::{arch::{self, Global}, lazy::{self, Later}, lock::{Locks, Owner}, mem, name, random, rooms::{self, Numbers, Rights, Users, Who}, sock::Sock, task, tty::{Pty, Screen, Tty, PIECE}, wait::{self, Epoll, Timer}};

#[derive(Clone, Copy, PartialEq)]
pub enum Dev { Null, Zero, Random, Full, Tty, /** Makes a voice. */ Dsp, /** Makes a pseudo-terminal, */ Ptmx, /** and this is the other end of one. */ Pts(u32) }
pub enum Data { Disk(&'static [u8]), /** Still on the start-up disk. */ Later(Later), Own(Vec<u8>), /** Once a file is this, it stays this. */ Shared(Pages) }
pub enum Kind { File(Data), Dir(BTreeMap<String, NodeRef>), Link(String), Dev(Dev), /** The name of a socket, which may be closed. */ Sock(Weak<Sock>), Fifo(Rc<Pipe>), /** One of the files by which a user room gets its names. */ Map(Rc<Users>, u8), /** A link whose text leads nowhere: what it leads to is here. */ Leads(String, NodeRef) }
pub struct Node { pub ino: u64, pub ver: Cell<u64>, pub mode: Cell<u32>, /** In nanoseconds. The save disk keeps whole seconds. */ pub mtime: Cell<u64>, /** When anything about it last changed, which programs can't choose. Not on the save disk. */ pub ctime: Cell<u64>, /** How many names lead to it. */ pub links: Cell<u32>, /** Nothing for nearly every file. */ locks: RefCell<Option<Box<Locks>>>, pub kind: RefCell<Kind> }
pub type NodeRef = Rc<Node>;
static NEXT_INO: Global<u64> = Global::new(1);
static ROOT: Global<Option<NodeRef>> = Global::new(None);
static CHANGES: Global<u64> = Global::new(0);
static EPOCH: Global<u64> = Global::new(0);
pub fn unix_ns() -> u64 { *EPOCH.get() * 1_000_000_000 + arch::now_ns() }

/// Goes up with every change to any file or folder.
pub fn changes() -> u64 { *CHANGES.get() }
fn changed() { *CHANGES.get() += 1; }

/// A file's bytes in whole pages, by page number, so that programs can have the same pages in their memory.
/// A page that is missing reads as zeros and is made when it is first needed. None is given back before the
/// file is gone, because programs' page tables may still lead to it.
pub struct Pages { frames: BTreeMap<u64, u64>, len: u64, /** What may never be done to it again, see `seal`. None: it isn't memory that a program asked for by itself. */ seals: Option<u32> }
impl Default for Pages { fn default() -> Pages { Pages::new(0) } }
const PAGES_MAX: u64 = 1 << 40;
/// So many links and more: see `names_it_has`.
const COUNTS: u32 = 1 << 30;
/// Seals: no more seals, no shorter, no longer, no writing, no new way to write, no other mode. `SEAL` is there from the start where nobody asked for seals.
pub const SEAL: u32 = 1;
pub const SHRINK: u32 = 2;
pub const GROW: u32 = 4;
pub const WRITE: u32 = 8;
pub const LATER: u32 = 16;
pub const EXEC: u32 = 32;
impl Pages {
    pub fn len(&self) -> u64 { self.len }
    pub fn new(len: u64) -> Pages { Pages { frames: BTreeMap::new(), len, seals: None } }
    /// Memory that has seals and may take more.
    pub fn sealable(seals: u32) -> Pages { Pages { frames: BTreeMap::new(), len: 0, seals: Some(seals) } }
    fn page(&mut self, n: u64) -> Option<u64> {
        if let Some(p) = self.frames.get(&n) { return Some(*p); }
        let p = mem::alloc_user()?;
        self.frames.insert(n, p);
        Some(p)
    }
    fn read(&self, off: u64, out: &mut [u8]) -> usize {
        let len = (out.len() as u64).min(self.len.saturating_sub(off)) as usize;
        let mut done = 0;
        while done < len {
            let at = off + done as u64;
            let (skip, to) = ((at % 4096) as usize, unsafe { out.as_mut_ptr().add(done) });
            let k = (4096 - skip).min(len - done);
            // A program can read a file into its own mapping of that file, so the two may overlap.
            match self.frames.get(&(at / 4096)) { Some(p) => unsafe { core::ptr::copy(mem::p2v(*p).add(skip), to, k) }, None => unsafe { core::ptr::write_bytes(to, 0, k) } }
            done += k;
        }
        len
    }
    /// Less than asked for when memory runs out.
    fn write(&mut self, off: u64, data: &[u8]) -> Result<usize, i32> {
        if off.checked_add(data.len() as u64).is_none_or(|e| e > PAGES_MAX) { return Err(27); }
        let mut done = 0;
        while done < data.len() {
            let at = off + done as u64;
            let (skip, Some(p)) = ((at % 4096) as usize, self.page(at / 4096)) else { break };
            let k = (4096 - skip).min(data.len() - done);
            unsafe { core::ptr::copy(data.as_ptr().add(done), mem::p2v(p).add(skip), k) };
            done += k;
        }
        if done == 0 && !data.is_empty() { return Err(28); }
        self.len = self.len.max(off + done as u64);
        Ok(done)
    }
    /// The whole file, a page at a time.
    pub fn pieces(&self) -> impl Iterator<Item = &[u8]> + Clone {
        static NOTHING: [u8; 4096] = [0; 4096];
        (0..self.len.div_ceil(4096)).map(|n| {
            let b = self.frames.get(&n).map_or(&NOTHING[..], |p| unsafe { core::slice::from_raw_parts(mem::p2v(*p), 4096) });
            &b[..(self.len - n * 4096).min(4096) as usize]
        })
    }
    /// Pages that are missing read as zeros already.
    fn zero(&mut self, from: u64, to: u64) {
        for (n, p) in self.frames.range(from / 4096..to.div_ceil(4096)) {
            let (a, b) = (from.saturating_sub(n * 4096), (to - n * 4096).min(4096));
            unsafe { core::ptr::write_bytes(mem::p2v(*p).add(a as usize), 0, (b - a) as usize) };
        }
    }
    fn cut(&mut self, len: u64) -> Result<(), i32> {
        if len > PAGES_MAX { return Err(27); }
        if len < self.len {
            for (n, p) in self.frames.range(len / 4096..) {
                let from = len.saturating_sub(n * 4096) as usize;
                unsafe { core::ptr::write_bytes(mem::p2v(*p).add(from), 0, 4096 - from) };
            }
        }
        self.len = len;
        Ok(())
    }
}
impl Drop for Pages { fn drop(&mut self) { for p in self.frames.values() { mem::free_frame(*p); } } }
impl Data {
    pub fn len(&self) -> u64 { match self { Data::Disk(d) => d.len() as u64, Data::Later(l) => l.len, Data::Own(v) => v.len() as u64, Data::Shared(p) => p.len } }
    /// Everything in one piece, which is a copy for shared files and for those still on the disk. Error 12: there isn't enough memory for one.
    pub fn bytes(&self) -> Result<Cow<'_, [u8]>, i32> {
        Ok(match self {
            Data::Disk(d) => Cow::Borrowed(d),
            Data::Own(v) => Cow::Borrowed(v),
            Data::Shared(_) | Data::Later(_) if mem::tight(self.len() as usize) => return Err(12),
            Data::Later(l) => { let mut v = alloc::vec![0; l.len as usize]; lazy::read(*l, 0, &mut v)?; Cow::Owned(v) }
            Data::Shared(p) => { let mut v = alloc::vec![0; p.len as usize]; p.read(0, &mut v); Cow::Owned(v) }
        })
    }
}
/// Makes a file's bytes longer, or says no: running out of memory here would stop the whole machine. While it
/// grows, the old bytes and the new ones are both there.
fn grow(v: &mut Vec<u8>, len: usize) -> Result<(), i32> {
    if len > v.capacity() {
        if len as u64 > mem::usage().0 / 3 + v.len() as u64 { return Err(28); }
        // Twice the room if there is enough, so that a file written bit by bit isn't copied every time.
        let room = [len.max(v.capacity() * 2), len].into_iter().find(|n| !mem::tight(*n)).ok_or(28)?;
        v.reserve_exact(room - v.len());
    }
    v.resize(len, 0);
    Ok(())
}
impl Node {
    pub fn new(kind: Kind, mode: u32) -> NodeRef {
        let n = NEXT_INO.get();
        *n += 1;
        Self::numbered(*n, kind, mode)
    }
    fn numbered(ino: u64, kind: Kind, mode: u32) -> NodeRef {
        Rc::new(Node { ino, ver: Cell::new(0), mode: Cell::new(mode), mtime: Cell::new(unix_ns()), ctime: Cell::new(unix_ns()), links: Cell::new(0), locks: RefCell::new(None), kind: RefCell::new(kind) })
    }
    pub fn dir() -> NodeRef { Self::new(Kind::Dir(BTreeMap::new()), 0o755) }
    pub fn is_dir(&self) -> bool { matches!(*self.kind.borrow(), Kind::Dir(_)) }
    pub fn is_file(&self) -> bool { matches!(*self.kind.borrow(), Kind::File(_)) }
    pub fn len(&self) -> u64 {
        match &*self.kind.borrow() { Kind::File(d) => d.len(), Kind::Link(s) | Kind::Leads(s, _) => s.len() as u64, _ => 0 }
    }
    /// How much was read: less than asked for only where the file ends. An error is a part the disk didn't give.
    pub fn read_at(&self, off: u64, out: &mut [u8]) -> Result<usize, i32> {
        let k = self.kind.borrow();
        let Kind::File(d) = &*k else { return Ok(0) };
        let b = match d { Data::Shared(p) => return Ok(p.read(off, out)), Data::Later(l) => return lazy::read(*l, off, out), Data::Disk(b) => b, Data::Own(v) => &v[..] };
        if off >= b.len() as u64 { return Ok(0); }
        let n = out.len().min(b.len() - off as usize);
        out[..n].copy_from_slice(&b[off as usize..][..n]);
        Ok(n)
    }
    fn change<T>(&self, own: impl FnOnce(&mut Vec<u8>) -> Result<T, i32>, shared: impl FnOnce(&mut Pages) -> Result<T, i32>) -> Result<T, i32> {
        let mut k = self.kind.borrow_mut();
        let Kind::File(d) = &mut *k else { return Err(if matches!(*k, Kind::Dir(_)) { 21 } else { 22 }) };
        if matches!(d, Data::Disk(_) | Data::Later(_)) {
            if mem::tight(d.len() as usize) { return Err(28); }
            let own = d.bytes()?.into_owned();
            *d = Data::Own(own);
        }
        self.mtime.set(unix_ns());
        self.touched();
        self.ver.set(self.ver.get() + 1);
        changed();
        match d { Data::Own(v) => own(v), Data::Shared(p) => shared(p), Data::Disk(_) | Data::Later(_) => Err(5) }
    }
    /// Turns the file into pages that programs can share. That isn't a change to what is in it.
    pub fn share(&self) -> Result<(), i32> {
        let mut k = self.kind.borrow_mut();
        let Kind::File(d) = &mut *k else { return Err(22) };
        if mem::tight(d.len() as usize) && !matches!(d, Data::Shared(_)) { return Err(12); }
        let mut p = Pages::default();
        match d {
            Data::Shared(_) => return Ok(()),
            Data::Disk(b) => if p.write(0, b) != Ok(b.len()) { return Err(12); },
            Data::Own(v) => if p.write(0, v) != Ok(v.len()) { return Err(12); },
            Data::Later(l) => {
                for n in 0..l.len.div_ceil(4096) { let f = p.page(n).ok_or(12)?; lazy::read(*l, n * 4096, unsafe { core::slice::from_raw_parts_mut(mem::p2v(f), 4096) })?; }
                p.len = l.len;
            }
        }
        *d = Data::Shared(p);
        Ok(())
    }
    /// The page with this number of a shared file. None: it is after the file's end. `Some(None)`: no memory.
    pub fn page(&self, n: u64) -> Option<Option<u64>> {
        match &mut *self.kind.borrow_mut() { Kind::File(Data::Shared(p)) if n < p.len.div_ceil(4096) => Some(p.page(n)), _ => None }
    }
    /// The page of memory that has this page of a start-up file, and whether its users are counted. None: there is none, or it won't stay. It is only
    /// good until the next request for memory.
    pub fn frame(&self, off: u64) -> Option<(u64, bool)> {
        if off % 4096 != 0 || off.checked_add(4096)? > self.len() { return None; }
        match &*self.kind.borrow() {
            Kind::File(Data::Disk(b)) => Some(b.as_ptr() as u64 - mem::p2v(0) as u64 + off).filter(|p| p % 4096 == 0).map(|p| (p, false)),
            Kind::File(Data::Later(l)) => lazy::frame(*l, off).map(|p| (p, true)),
            _ => None,
        }
    }
    pub fn on_disk(&self) -> bool { matches!(*self.kind.borrow(), Kind::File(Data::Disk(_) | Data::Later(_))) }
    /// Which seals it has. None: it isn't memory of the kind that can have any.
    pub fn seals(&self) -> Option<u32> { match &*self.kind.borrow() { Kind::File(Data::Shared(p)) => p.seals, _ => None } }
    /// All that asking for these seals means. One that is a program and stays one may not change either: it would be another program.
    pub fn implied(&self, new: u32) -> u32 { new | if new & EXEC != 0 && self.mode.get() & 0o111 != 0 { SHRINK | GROW | WRITE | LATER } else { 0 } }
    pub fn seal(&self, more: u32) {
        if let Kind::File(Data::Shared(Pages { seals: Some(s), .. })) = &mut *self.kind.borrow_mut() { *s |= more; }
    }
    /// Error 1: a seal forbids it. Whatever is a new way to a file's bytes or its length asks here.
    pub fn unsealed(&self, by: u32) -> Result<(), i32> { if self.seals().is_some_and(|s| s & by != 0) { Err(1) } else { Ok(()) } }
    pub fn write_at(&self, off: u64, data: &[u8]) -> Result<usize, i32> {
        // Nothing at a place behind the end stays nothing. It would make the file longer, also longer than the program may.
        if data.is_empty() && self.is_file() { return Ok(0); }
        let end = (off as usize).checked_add(data.len()).ok_or(27)?;
        self.unsealed(WRITE | LATER)?;
        // Where it may not become longer, whole pages before its end still go in, as on Linux.
        let end = if end as u64 > self.len() && self.unsealed(GROW).is_err() { self.len() as usize & !4095 } else { end };
        let data = data.get(..end.saturating_sub(off as usize)).filter(|d| !d.is_empty()).ok_or(1)?;
        self.change(|v| {
            if end > v.len() { grow(v, end)?; }
            v[off as usize..end].copy_from_slice(data);
            Ok(data.len())
        }, |p| p.write(off, data))
    }
    /// New contents for the same file. Whatever goes wrong, the old ones are still there, and the version says nothing changed.
    pub fn replace(&self, b: Vec<u8>) -> Result<(), i32> {
        self.unsealed(WRITE | LATER | match (b.len() as u64).cmp(&self.len()) { Ordering::Less => SHRINK, Ordering::Equal => 0, Ordering::Greater => GROW })?;
        let mut k = self.kind.borrow_mut();
        let Kind::File(d) = &mut *k else { return Err(if matches!(*k, Kind::Dir(_)) { 21 } else { 22 }) };
        // Programs may have the pages of a shared file, so it keeps them. With this much room all of them can be made.
        if let Data::Shared(p) = d { if mem::tight(b.len() + b.len() / 64) { return Err(28); } if p.write(0, &b)? != b.len() { return Err(28); } p.cut(b.len() as u64)?; } else { *d = Data::Own(b); }
        self.mtime.set(unix_ns());
        self.touched();
        self.ver.set(self.ver.get() + 1);
        changed();
        Ok(())
    }
    pub fn chmod(&self, mode: u32) -> Result<(), i32> {
        if is_empty_root(self) { return Err(1); }
        if (self.mode.get() ^ mode) & 0o111 != 0 { self.unsealed(EXEC)?; }
        self.mode.set(mode & 0o7777); self.touched(); changed();
        Ok(())
    }
    /// The version stays: what is in the file didn't change. `save` compares the times too.
    pub fn set_time(&self, ns: u64) -> Result<(), i32> { if is_empty_root(self) { return Err(1); } self.mtime.set(ns); self.touched(); changed(); Ok(()) }
    fn touched(&self) { self.ctime.set(unix_ns()); }
    pub fn truncate(&self, n: u64) -> Result<(), i32> {
        self.unsealed(if n > self.len() { GROW } else if n < self.len() { SHRINK } else { 0 })?;
        // Nothing of the old contents is needed, and there may be more of them than memory.
        if n == 0 && self.on_disk() { return self.replace(Vec::new()); }
        self.change(|v| {
            if n > v.len() as u64 { return grow(v, n as usize); }
            v.truncate(n as usize);
            if !mem::tight(n as usize) { v.shrink_to_fit(); }
            Ok(())
        }, |p| p.cut(n))
    }
    /// Fills a piece of the file with zeros, up to where the file ends.
    pub fn zero(&self, from: u64, to: u64) -> Result<(), i32> {
        self.unsealed(WRITE | LATER)?;
        let to = to.min(self.len());
        if from >= to { return Ok(()); }
        self.change(|v| { v[from as usize..to as usize].fill(0); Ok(()) }, |p| { p.zero(from, to); Ok(()) })
    }
    /// Shows all of a file at once. Error 12: there isn't enough memory for that. 5: it can't be read. 22: it isn't a file.
    pub fn read<T>(&self, f: impl FnOnce(&[u8]) -> T) -> Result<T, i32> { match &*self.kind.borrow() { Kind::File(d) => d.bytes().map(|b| f(&b)), _ => Err(22) } }
    pub fn get(&self, name: &str) -> Option<NodeRef> { match &*self.kind.borrow() { Kind::Dir(m) => m.get(name).cloned(), _ => None } }
    pub fn insert(&self, name: &str, n: NodeRef) -> bool {
        match &mut *self.kind.borrow_mut() { Kind::Dir(m) => { changed(); n.named(); if let Some(old) = m.insert(name.to_owned(), n) { old.unnamed(); } true } _ => false }
    }
    pub fn take(&self, name: &str) -> Option<NodeRef> { match &mut *self.kind.borrow_mut() { Kind::Dir(m) => { changed(); m.remove(name).inspect(|n| n.unnamed()) } _ => None } }
    /// Looks at the file's locks or changes them. What `f` does can't wait: others look too.
    pub fn locks<T>(&self, f: impl FnOnce(&mut Locks) -> T) -> T {
        let mut l = self.locks.borrow_mut();
        let r = f(l.get_or_insert_default());
        if l.as_ref().is_some_and(|l| l.is_empty()) { *l = None; }
        r
    }
    pub fn unlock(&self, who: Owner) { if self.locks.borrow().is_some() { self.locks(|l| l.release(who)); } }
    /// How many names it has. A folder has one, but for one of threads, which counts them as Linux does: that stays right while somebody holds it.
    pub fn names_it_has(&self) -> u32 {
        match &*self.kind.borrow() { Kind::Dir(m) if self.links.get() >= COUNTS => m.len() as u32 + 2, Kind::Dir(_) => self.links.get().max(1), _ => self.links.get() }
    }
    fn named(&self) { self.links.set(self.links.get() + 1); self.touched(); }
    fn unnamed(&self) { self.links.set(self.links.get() - 1); self.touched(); }
    /// How many things are in a folder, without making a list of them.
    pub fn count(&self) -> usize { match &*self.kind.borrow() { Kind::Dir(m) => m.len(), _ => 0 } }
    pub fn list(&self) -> Vec<(String, NodeRef)> {
        match &*self.kind.borrow() { Kind::Dir(m) => m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(), _ => Vec::new() }
    }
    /// The names in a folder. It says no only when the kernel's own last 16 MB would go: `mem::tight` stops files from
    /// growing before that, and then people have to be able to list what they want to delete.
    pub fn names(&self) -> Result<Vec<String>, i32> {
        let k = self.kind.borrow();
        let Kind::Dir(m) = &*k else { return Err(20) };
        let need = mem::heap_cost(m.len() * size_of::<String>()) + m.keys().map(|k| mem::heap_cost(k.len())).sum::<u64>();
        if mem::usage().0 < need + (16 << 20) { return Err(12); }
        Ok(m.keys().cloned().collect())
    }
    pub fn full_mode(&self) -> u32 {
        self.mode.get() | match &*self.kind.borrow() { Kind::File(_) | Kind::Map(..) => 0o100000, Kind::Dir(_) => 0o040000, Kind::Link(_) | Kind::Leads(..) => 0o120000, Kind::Dev(_) => 0o020000, Kind::Sock(_) => 0o140000, Kind::Fifo(_) => 0o010000 }
    }
}
/// A folder that goes takes itself apart with a list, whoever held it last. Going into each folder in turn would run off
/// the end of the kernel's small stack.
impl Drop for Node {
    fn drop(&mut self) {
        let Kind::Dir(m) = self.kind.get_mut() else { return };
        let mut left: Vec<NodeRef> = core::mem::take(m).into_values().collect();
        while let Some(mut n) = left.pop() {
            n.unnamed(); // it may have other names, or be open
            if let Some(n) = Rc::get_mut(&mut n) && let Kind::Dir(m) = n.kind.get_mut() { left.extend(core::mem::take(m).into_values()); }
        }
    }
}
pub fn root() -> NodeRef { ROOT.get().as_ref().unwrap().clone() }

/// Absolute path with `.` and `..` worked out.
pub fn normalize(cwd: &str, path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let both = [if path.starts_with('/') { "" } else { cwd }, path];
    for p in both.iter().flat_map(|s| s.split('/')) {
        match p { "" | "." => {} ".." => { parts.pop(); } p => parts.push(p) }
    }
    format!("/{}", parts.join("/"))
}
pub fn split(path: &str) -> (&str, &str) {
    match path.rfind('/') { Some(0) => ("/", &path[1..]), Some(i) => (&path[..i], &path[i + 1..]), None => ("/", path) }
}
/// Why there is nothing with this name: it isn't there, or it's too long to be. Longer ones from an older AXIOM can be there, so look first.
pub fn absent(name: &str) -> i32 { if name::len(name) > name::LONGEST { 36 } else { 2 } }
/// A place in a tree of folders, as text, and in which: AXIOM's, or the empty root that a program shut itself into (46). The text alone doesn't say it: `/` is in both.
#[derive(Clone)]
pub struct Spot { pub text: String, pub void: bool }
impl From<String> for Spot { fn from(text: String) -> Spot { Spot { text, void: false } } }
impl From<&str> for Spot { fn from(text: &str) -> Spot { Spot { text: text.into(), void: false } } }
impl Spot {
    pub fn void() -> Spot { Spot { text: "/".into(), void: true } }
    /// As a program in the other tree reads it. No path begins like that, so it leads nowhere.
    pub fn shown(&self, void: bool) -> String { if self.void == void { self.text.clone() } else { format!("(unreachable){}", self.text) } }
}
/// Who looks something up, where that makes a difference. AXIOM itself always looks in its own tree, whoever it does that for.
#[derive(Clone)]
pub struct Eyes { /** Its root is the empty one. */ pub void: bool, /** `/proc` shows it only what lies in here. */ pub room: Option<Rc<Numbers>> }
impl Eyes {
    pub const KERNEL: Eyes = Eyes { void: false, room: None };
    /// Whether it may know of the program that has this name in `/proc`. Everybody shares one `/proc`, filled by whoever looked last: so this is asked at each step and for each name in a list.
    pub fn sees(&self, name: &str) -> bool { self.room.as_ref().filter(|r| r.up.is_some()).is_none_or(|r| name.parse().map_or(true, |n| task::proc(n).is_some_and(|p| r.holds(&p.room)))) }
}
/// A path on its way: where it leads, with `.` and `..` worked out, and for whom. A link with a whole path begins at the root of that one, wherever the link was.
#[derive(Clone)]
pub struct Way { pub at: Spot, pub eyes: Eyes }
/// The empty root's only folder.
static EMPTY: Global<Option<NodeRef>> = Global::new(None);
fn empty() -> NodeRef { EMPTY.get().get_or_insert_with(|| Node::new(Kind::Dir(BTreeMap::new()), 0o555)).clone() }
pub fn is_empty_root(n: &Node) -> bool { EMPTY.get().as_ref().is_some_and(|e| core::ptr::eq(&**e, n)) }

/// What a path leads to: something with a name, and its real path, or what the program has open under a number. That has a name in `/proc`, which is a link
/// whose text helps nobody: a pipe has no name, and a file may have lost its own.
pub enum Found { Node(NodeRef, Spot), Open(OpenRef) }
/// Which number of the program's own this is, if it is one. They are written in one way only, and none is larger than 32 bits: `file` would cut it down to another one.
fn number(path: &str) -> Option<u32> {
    let plain = |n: &str| (n == "0" || !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit())).then(|| n.parse::<u32>().ok())?;
    let (who, n) = path.trim_end_matches('/').strip_prefix("/proc/")?.split_once("/fd/")?;
    let own = task::try_cur()?.proc.pid;
    (who == "self" || plain(who)? as i32 == own).then(|| plain(n))?
}
impl Way {
    /// For AXIOM itself.
    pub fn kernel(path: &str) -> Way { Way { at: path.into(), eyes: Eyes::KERNEL } }
    /// From a folder, for the same one.
    pub fn from(at: &Spot, path: &str, eyes: Eyes) -> Way { let void = if path.starts_with('/') { eyes.void } else { at.void }; Way { at: Spot { text: normalize(&at.text, path), void }, eyes } }
    /// Follows links; returns the node and its real path.
    pub fn resolve(&self, follow: bool) -> Result<(NodeRef, Spot), i32> { match self.walk(follow, false)? { Found::Node(n, real) => Ok((n, real)), Found::Open(_) => Err(2) } }
    pub fn find(&self, follow: bool) -> Result<Found, i32> { self.walk(follow, true) }
    pub fn lookup(&self) -> Result<NodeRef, i32> { self.resolve(true).map(|r| r.0) }
    /// `any`: also what is open and no file or folder.
    fn walk(&self, follow: bool, any: bool) -> Result<Found, i32> {
        let (Spot { text: mut path, mut void }, mut fresh) = (self.at.clone(), None);
        'again: for _ in 0..20 {
            // Before anything is thought of what a path may name: in here there is nothing, no `/proc` either.
            if void { return match path.split('/').find(|p| !p.is_empty()) { None => Ok(Found::Node(empty(), Spot::void())), Some(p) => Err(absent(p)) }; }
            // Looked at each time a link was followed: it can lead to a number, and to another program's folder.
            if follow && let Some(n) = number(&path) {
                let o = crate::sys::file(n.into()).map_err(|_| 2)?;
                match &o.what { What::Node(n) if n.is_file() || n.is_dir() => return Ok(Found::Node(n.clone(), o.path.clone())), _ if any => return Ok(Found::Open(o)), _ => {} }
            }
            if path == "/proc" || path.starts_with("/proc/") {
                let now = wanted(&path);
                if fresh != Some(now) { refresh_proc(now)?; fresh = Some(now); }
            }
            let mut n = root();
            let mut done = String::new();
            let mut it = path.split('/').filter(|p| !p.is_empty()).peekable();
            while let Some(p) = it.next() {
                if !n.is_dir() { return Err(20); }
                if done == "/proc" && !self.eyes.sees(p) { return Err(2); }
                let next = n.get(p).ok_or_else(|| absent(p))?;
                let link = match &*next.kind.borrow() { Kind::Link(t) if follow || it.peek().is_some() => Some(t.clone()), _ => None };
                if let Some(t) = link {
                    if name::folds_long(&t) { return Err(36); }
                    let base = normalize(&done, &t);
                    let rest: Vec<&str> = it.collect();
                    path = format!("{base}/{}", rest.join("/"));
                    if t.starts_with('/') { void = self.eyes.void; }
                    continue 'again;
                }
                let to = match &*next.kind.borrow() { Kind::Leads(_, to) if follow || it.peek().is_some() => Some(to.clone()), _ => None };
                // Not copied at each step: folders can be 2,000 deep.
                done.push('/');
                done.push_str(p);
                n = to.unwrap_or(next);
            }
            return Ok(Found::Node(n, if done.is_empty() { "/".into() } else { done.into() }));
        }
        Err(40)
    }
    /// The folder that would hold it, its name, and the real path of the two together, with no links in it but perhaps the last name.
    pub fn place(&self) -> Result<(NodeRef, String, Spot), i32> {
        let (d, name) = split(&self.at.text);
        if name.is_empty() { return Err(17); }
        let (d, real) = Way { at: Spot { text: d.into(), void: self.at.void }, eyes: self.eyes.clone() }.resolve(true)?;
        if !d.is_dir() { return Err(20); }
        // Who deletes, renames or makes something learns no more than who looks.
        if !real.void && real.text == "/proc" && !self.eyes.sees(name) { return Err(2); }
        Ok((d, name.to_string(), Spot { text: format!("{}/{name}", real.text.trim_end_matches('/')), void: real.void }))
    }
    /// Where a file would come to be: links are followed also when the last one leads nowhere. Nothing comes to be in `/proc`.
    pub fn future(&self) -> Result<Way, i32> {
        let mut way = self.clone();
        for _ in 0..20 {
            let Ok((n, real)) = way.resolve(false) else { way.at = way.place()?.2; return if way.at.text.starts_with("/proc/") { Err(2) } else { Ok(way) } };
            let Kind::Link(t) = &*n.kind.borrow() else { way.at = real; return Ok(way) };
            way = Way::from(&Spot { text: split(&real.text).0.into(), void: real.void }, t, way.eyes);
        }
        Err(40)
    }
    pub fn create(&self, node: NodeRef) -> Result<NodeRef, i32> {
        let (d, name, real) = self.place()?;
        if is_pts(&d) { return Err(1); }
        // It would be gone at the next look.
        if !real.void && real.text.starts_with("/proc/") { return Err(2); }
        if is_empty_root(&d) { return Err(13); }
        if d.get(&name).is_none() && absent(&name) == 36 { return Err(36); }
        d.insert(&name, node.clone());
        Ok(node)
    }
}
/// These four are for AXIOM itself. What a program names goes through a `Way` of its own, or it would get out of its root here.
pub fn resolve(path: &str, follow: bool) -> Result<(NodeRef, String), i32> { Way::kernel(path).resolve(follow).map(|(n, at)| (n, at.text)) }
pub fn lookup(path: &str) -> Result<NodeRef, i32> { Way::kernel(path).lookup() }
pub fn parent(path: &str) -> Result<(NodeRef, String), i32> { Way::kernel(path).place().map(|(d, name, _)| (d, name)) }
pub fn create(path: &str, node: NodeRef) -> Result<NodeRef, i32> { Way::kernel(path).create(node) }
pub fn mkdirs(path: &str) -> NodeRef {
    let mut n = root();
    for p in path.split('/').filter(|p| !p.is_empty()) {
        n = match n.get(p) { Some(x) => x, None => { let d = Node::dir(); n.insert(p, d.clone()); d } };
    }
    n
}
/// Writes a whole file. False: a folder has its name, or something that is no folder is in the way.
pub fn put(path: &str, data: Vec<u8>) -> bool {
    let (up, name) = (mkdirs(split(path).0), split(path).1);
    if up.get(name).is_some_and(|n| n.is_dir()) { return false; }
    let n = Node::new(Kind::File(Data::Own(data)), 0o644);
    up.insert(name, n.clone());
    lookup(path).is_ok_and(|f| Rc::ptr_eq(&f, &n))
}

/// Error: the start-up disk doesn't give what it should.
pub fn init(epoch: u64, files: impl Iterator<Item = (&'static str, Data)>) -> Result<(), i32> {
    *EPOCH.get() = epoch;
    *ROOT.get() = Some(Node::dir());
    for d in ["/dev/shm", "/tmp", "/proc", "/bin", "/etc", "/home", "/programs", "/usr/bin", "/var/tmp", "/root", "/run"] { mkdirs(d); }
    for (path, data) in files {
        mkdirs(split(path).0).insert(split(path).1, Node::new(Kind::File(data), 0o755));
    }
    for (n, d) in [("null", Dev::Null), ("zero", Dev::Zero), ("random", Dev::Random), ("urandom", Dev::Random), ("full", Dev::Full), ("tty", Dev::Tty), ("console", Dev::Tty), ("ptmx", Dev::Ptmx), ("dsp", Dev::Dsp)] {
        mkdirs("/dev").insert(n, Node::new(Kind::Dev(d), 0o666));
    }
    *PTS.get() = Some(mkdirs("/dev/pts"));
    for (n, t) in [("fd", "/proc/self/fd"), ("stdin", "/proc/self/fd/0"), ("stdout", "/proc/self/fd/1"), ("stderr", "/proc/self/fd/2")] {
        mkdirs("/dev").insert(n, Node::new(Kind::Link(t.into()), 0o777));
    }
    put("/etc/passwd", b"root:x:0:0:AXIOM:/home:/bin/sh\n".to_vec());
    put("/etc/group", b"root:x:0:\n".to_vec());
    put("/etc/hostname", b"axiom\n".to_vec());
    put("/etc/hosts", b"127.0.0.1 localhost axiom\n".to_vec());
    put("/etc/nsswitch.conf", b"hosts: files dns\n".to_vec());
    put("/etc/protocols", b"icmp 1 ICMP\ntcp 6 TCP\nudp 17 UDP\n".to_vec());
    put("/etc/services", b"ftp 21/tcp\nssh 22/tcp\ntelnet 23/tcp\nsmtp 25/tcp\ndomain 53/tcp\ndomain 53/udp\ntftp 69/udp\nhttp 80/tcp www\npop3 110/tcp\nntp 123/udp\nimap2 143/tcp\nhttps 443/tcp\nimaps 993/tcp\nirc 6667/tcp\n".to_vec());
    put("/etc/os-release", b"NAME=\"AXIOM OS\"\nID=axiom\nVERSION_ID=0.1\nPRETTY_NAME=\"AXIOM OS 0.1\"\n".to_vec());
    // One line per link: where it is, a space, what it points at.
    let links = lookup("/axiom/links")?.read(|b| b.to_vec())?;
    for l in String::from_utf8_lossy(&links).lines() {
        if let Some((at, to)) = l.split_once(' ') {
            let d = mkdirs(split(at).0);
            if d.get(split(at).1).is_none() { d.insert(split(at).1, Node::new(Kind::Link(to.into()), 0o777)); }
        }
    }
    Ok(())
}

fn bytes(b: Vec<u8>) -> NodeRef { Node::new(Kind::File(Data::Own(b)), 0o444) }
/// What `insert` does.
fn folder(m: BTreeMap<String, NodeRef>) -> Kind { for n in m.values() { n.named(); } Kind::Dir(m) }
/// A name that a program chose, any bytes: as it is, and as `status` has it, where it may not look like more lines.
fn names(comm: &task::Name) -> (&[u8], Vec<u8>) {
    let comm = comm.split(|b| *b == 0).next().unwrap_or(&[]);
    (comm, comm.iter().flat_map(|b| match b { b'\n' => &b"\\n"[..], b'\\' => b"\\\\", b => core::slice::from_ref(b) }).copied().collect())
}
/// Which rights a thread has, as `status` has it: those it hands on, has, uses, could get at most, and would keep over the start of another program.
fn rights(r: Rights) -> String { format!("CapInh:\t{:016x}\nCapPrm:\t{:016x}\nCapEff:\t{:016x}\nCapBnd:\t{:016x}\nCapAmb:\t{:016x}\n", r.heirs, r.has, r.now, rooms::ALL, 0) }
/// The user as `status` has it, called what the program that asks calls it.
fn users() -> String { let (u, g) = task::try_cur().map_or((0, 0), |t| (t.proc.users.borrow().user(), t.proc.users.borrow().group())); format!("Uid:\t{u}\t{u}\t{u}\t{u}\nGid:\t{g}\t{g}\t{g}\t{g}\n") }
/// A room by its name: a link whose text is the kind and the number, and behind it a file that has that number.
fn room(kind: &str, id: u64) -> (String, NodeRef) { (kind.into(), Node::new(Kind::Leads(format!("{kind}:[{id}]"), Node::numbered(id, Kind::File(Data::Own(Vec::new())), 0o444)), 0o777)) }
/// What a thread has said about its own calls, as `status` has it.
fn bounds((bound, n): (bool, usize)) -> String {
    format!("NoNewPrivs:\t{}\nSeccomp:\t{}\nSeccomp_filters:\t{n}\n", bound as u8, if n > 0 { 2 } else { 0 })
}
/// What /proc says of one thread.
fn thread(t: &task::Task) -> BTreeMap<String, NodeRef> {
    let (pr, comm) = (&t.proc, t.comm.get());
    let ((comm, line), (state, word)) = (names(&comm), t.state());
    BTreeMap::from_iter([
        ("comm".to_string(), bytes([comm, b"\n"].concat())),
        ("stat".into(), bytes([format!("{} (", t.tid).as_bytes(), comm, format!(") {state} {} {} {} 0 0 0 0 0 0 0 {} 0 0 0 20 0 {} 0 0 0 {} 0 0 0 0 0 0 0 0 0 0 0 0 17 0 0 0 0 0 0\n",
            pr.ppid.get(), pr.pgid.get(), pr.sid.get(), t.used() / 10_000_000, pr.threads.get(), pr.rss() / 4096).as_bytes()].concat())),
        ("status".into(), bytes([b"Name:\t", &line[..], format!("\nState:\t{state} ({word})\nTgid:\t{}\nPid:\t{}\nPPid:\t{}\n{}NSpid:{}\nVmRSS:\t{} kB\nThreads:\t{}\n{}{}",
            pr.pid, t.tid, pr.ppid.get(), users(), pr.room.all(t.tid), pr.rss() >> 10, pr.threads.get(), rights(t.rights.get()), bounds(t.bounds())).as_bytes()].concat())),
    ])
}
/// Whether this names a room of a program's.
pub fn of_a_room(real: &str) -> bool { real.split('/').nth(3) == Some("ns") && real.split('/').nth(4).is_some() }
/// What a path in `/proc` leads to: which program, into which of the folders that cost something, and to which thread.
type Wanted = (Option<i32>, Part, Option<i32>);
#[derive(Clone, Copy, PartialEq)]
enum Part { Threads, Open, About, Rest }
fn wanted(path: &str) -> Wanted {
    let mut want = path.split('/').filter(|p| !p.is_empty()).skip(1);
    let whose = match want.next() { Some("self") => task::try_cur().map(|t| t.proc.pid), Some(n) => n.parse().ok(), None => None };
    let part = match want.next() { Some("task") => Part::Threads, Some("fd") => Part::Open, Some("fdinfo") => Part::About, _ => Part::Rest };
    (whose, part, want.next().and_then(|n| n.parse().ok()))
}
/// The folder of a program is filled only when it leads there, and its threads and what it has open only when it leads to them: some programs look here
/// very often, and each look would cost everything about all programs otherwise.
///
/// Only ever fills a folder. Anything else found at /proc is left whole and a new folder takes its place: turning a file
/// into a folder would free its pages while programs still have them mapped.
fn refresh_proc((whose, part, thread_of): Wanted) -> Result<(), i32> {
    let p = root().get("proc").filter(|p| p.is_dir()).unwrap_or_else(|| { let d = Node::dir(); root().insert("proc", d.clone()); d });
    let file = |s: String| bytes(s.into_bytes());
    let (free, total) = crate::mem::usage();
    let up = arch::now_ns() / 10_000_000;
    let mut m = BTreeMap::new();
    m.insert("version".into(), file("AXIOM version 0.1.0 (its own kernel, written in Rust)\n".into()));
    m.insert("uptime".into(), file(format!("{}.{:02} 0.00\n", up / 100, up % 100)));
    m.insert("loadavg".into(), file(format!("0.00 0.00 0.00 1/{} 1\n", task::seen())));
    m.insert("mounts".into(), file(format!("axiom / {} rw 0 0\n", if crate::save::working() { "axiomsave" } else { "ramfs" })));
    m.insert("filesystems".into(), file("nodev\tramfs\n\taxiomsave\n".into()));
    m.insert("meminfo".into(), file(format!("MemTotal: {:>12} kB\nMemFree: {:>13} kB\nMemAvailable: {:>8} kB\nBuffers: 0 kB\nCached: 0 kB\nSwapTotal: 0 kB\nSwapFree: 0 kB\n", total >> 10, free >> 10, free >> 10)));
    m.insert("stat".into(), file(format!("cpu  0 0 0 {up} 0 0 0 0 0 0\ncpu0 0 0 0 {up} 0 0 0 0 0 0\nbtime {}\n", *EPOCH.get())));
    m.insert("cpuinfo".into(), file("processor\t: 0\nvendor_id\t: AXIOM\nmodel name\t: x86-64 processor\n\n".into()));
    for pr in task::procs() {
        if whose != Some(pr.pid) { m.insert(format!("{}", pr.pid), Node::new(Kind::Dir(BTreeMap::new()), 0o555)); continue; }
        let comm = pr.comm.get();
        let (comm, line) = names(&comm);
        // Its folder counts two names more than there are threads. By that, programs find out whether they have only one.
        let mut threads = BTreeMap::new();
        if part == Part::Threads {
            let all = || task::tasks().iter().filter(|t| Rc::ptr_eq(&t.proc, &pr) && !t.over());
            // For each: a folder, its place in the list, and its name. Only one is filled.
            let each = mem::heap_cost(size_of::<Node>() + 16) + 128;
            if mem::usage().0 < all().count() as u64 * each + (16 << 20) { return Err(12); }
            for t in all() { threads.insert(format!("{}", t.tid), Node::new(if thread_of == Some(t.tid) { folder(thread(t)) } else { Kind::Dir(BTreeMap::new()) }, 0o555)); }
        }
        // What it has open, where the path leads there: up to 4,096 numbers, each with a text that can be as long as a path. Asked for before any of it is made.
        let open = |this, text: &dyn Fn(&Open) -> usize| {
            if part != this { return Ok(Vec::new()); }
            let all = pr.open_files();
            let need: u64 = all.iter().map(|(_, f, _)| mem::heap_cost(size_of::<Node>() + 16) + mem::heap_cost(text(f)) + 128).sum();
            if mem::usage().0 < need + (16 << 20) { Err(12) } else { Ok(all) }
        };
        // The first thread's, or any other's once that one has ended.
        let own = |first: bool| task::tasks().iter().find(|t| Rc::ptr_eq(&t.proc, &pr) && !t.over() && (!first || t.tid == pr.main.get()));
        let one = own(true).or_else(|| own(false));
        let lines = rights(one.map_or(Rights::NONE, |t| t.rights.get())) + &bounds(one.map_or(pr.bounds.get(), |t| t.bounds()));
        let map = |which| Node::new(Kind::Map(pr.users.borrow().clone(), which), 0o644);
        let d = BTreeMap::from_iter([
            ("exe".to_string(), Node::new(Kind::Link(pr.exe.borrow().clone()), 0o777)),
            ("cwd".into(), Node::new(Kind::Link(pr.base.borrow().cwd.borrow().shown(false)), 0o777)),
            ("cmdline".into(), Node::new(Kind::File(Data::Own(pr.cmdline.borrow().clone())), 0o444)),
            ("comm".into(), bytes([comm, b"\n"].concat())),
            ("stat".into(), bytes([format!("{} (", pr.pid).as_bytes(), comm, format!(") {} {} {} {} 0 0 0 0 0 0 0 {} 0 {} 0 20 0 {} 0 0 {} {} 0 0 0 0 0 0 0 0 0 0 0 0 17 0 0 0 0 0 0\n",
                pr.state().0, pr.ppid.get(), pr.pgid.get(), pr.sid.get(), pr.used() / 10_000_000, pr.kids.get().0 / 10_000_000, pr.threads.get(), pr.rss(), pr.rss() / 4096).as_bytes()].concat())),
            ("status".into(), bytes([b"Name:\t", &line[..], format!("\nState:\t{} ({})\nPid:\t{}\nPPid:\t{}\n{}VmRSS:\t{} kB\nThreads:\t{}\n{}",
                pr.state().0, pr.state().1, pr.pid, pr.ppid.get(), users(), pr.rss() >> 10, pr.threads.get(), lines).as_bytes()].concat())),
            ("uid_map".into(), map(rooms::USER)), ("gid_map".into(), map(rooms::GROUP)), ("setgroups".into(), map(rooms::GROUPS)),
            // The network is a thread's. Once none is left there is no answer, as on Linux: the outermost one would say that it had been out.
            ("ns".into(), Node::new(folder([room("user", pr.users.borrow().id), room("pid", pr.room.id)].into_iter().chain(one.map(|t| room("net", t.wires().id))).collect()), 0o555)),
            ("maps".into(), file(pr.maps())),
            ("task".into(), Node::new(folder(core::mem::take(&mut threads)), 0o555)),
            ("fdinfo".into(), {
                let all = Node::new(Kind::Dir(BTreeMap::new()), 0o555);
                for (i, f, close) in open(Part::About, &|_| 64)? { all.insert(&format!("{i}"), bytes(format!("pos:\t{}\nflags:\t0{:o}\nmnt_id:\t1\n", f.off.get(), f.flags.get() | if close { 0o2000000 } else { 0 }).into_bytes())); }
                all
            }),
            ("fd".into(), {
                let fd = Node::dir();
                for (i, f, _) in open(Part::Open, &|f| f.path.text.len() + 16)? { fd.insert(&format!("{i}"), Node::new(Kind::Link(f.path.shown(false)), 0o777)); }
                fd
            }),
        ]);
        if let Some(t) = d.get("task") { t.links.set(COUNTS + 1); }
        m.insert(format!("{}", pr.pid), Node::new(folder(d), 0o555));
    }
    if let Some(t) = task::try_cur() { m.insert("self".into(), Node::new(Kind::Link(format!("{}", t.proc.pid)), 0o777)); }
    let old = p.kind.replace(folder(m));
    drop(Node::new(old, 0));
    Ok(())
}

// ---- open files ----
/// `wrote` and `room` go up with everything that may let a reader or a writer go on; see `Open::arrivals`.
/// A pipe, or what a named pipe holds. `came` counts every reader and every writer there ever was: one can
/// come and go in a single turn while another program waits for it.
#[derive(Default)]
pub struct Pipe { pub buf: RefCell<VecDeque<u8>>, pub readers: Cell<u32>, pub writers: Cell<u32>, came: [Cell<u64>; 2], pub wrote: Cell<u64>, pub room: Cell<u64> }
impl Pipe {
    /// Room for what has to go in in one piece. False: there isn't enough memory. Without it a pipe can't be opened, so there is always this much.
    fn reserve(&self) -> bool {
        let mut b = self.buf.borrow_mut();
        b.capacity() >= PIPE_LEAST || !mem::tight(mem::heap_cost(PIPE_LEAST) as usize) && b.try_reserve_exact(PIPE_LEAST).is_ok()
    }
    /// How many bytes fit now. A pipe grows only while there is memory to spare; otherwise the writer waits for the reader.
    fn free(&self) -> usize {
        let b = self.buf.borrow();
        let most = if b.capacity() >= PIPE_MAX || !mem::tight(mem::heap_cost(PIPE_MAX) as usize) { PIPE_MAX } else { b.capacity() };
        most.saturating_sub(b.len())
    }
    /// Puts in what `free` has said there is room for. False: there was no memory after all.
    fn put(&self, data: &[u8]) -> bool {
        let mut b = self.buf.borrow_mut();
        let n = b.len();
        if n + data.len() > b.capacity() && b.try_reserve_exact((n + data.len()).next_power_of_two() - n).is_err() { return false; }
        b.extend(data);
        true
    }
    fn enter(&self, r: bool, w: bool) {
        if r { self.readers.set(self.readers.get() + 1); up(&self.came[0]); up(&self.room); }
        if w { self.writers.set(self.writers.get() + 1); up(&self.came[1]); up(&self.wrote); }
    }
    fn leave(&self, r: bool, w: bool) {
        if r { self.readers.set(self.readers.get() - 1); up(&self.room); }
        if w { self.writers.set(self.writers.get() - 1); up(&self.wrote); }
        if self.readers.get() + self.writers.get() == 0 { *self.buf.borrow_mut() = VecDeque::new(); }
    }
}
/// A number that is added to by writing and taken by reading, all of it or `single`, one at a time.
pub struct Event { pub n: Cell<u64>, pub single: bool, pub wrote: Cell<u64>, pub room: Cell<u64> }
const EVENT_MAX: u64 = u64::MAX - 1;
fn up(c: &Cell<u64>) { c.set(c.get() + 1); }
pub enum What { Node(NodeRef), Dev(Dev), Tty(Rc<Tty>), /** The controlling end of a pseudo-terminal. */ Master(Rc<Tty>), /** For the reading end, `off` says how many writers had come when it was opened without one. */ PipeR(Rc<Pipe>), PipeW(Rc<Pipe>), PipeRW(Rc<Pipe>), Event(Event), Epoll(Epoll), Timer(Timer), /** The signals it takes. */ Signals(Cell<u64>), Sock(Rc<Sock>), /** A user room's names, and who opened it. */ Map(Rc<Users>, u8, Who), /** What one program plays. */ Voice(Rc<crate::snd::Voice>), /** What happens to the windows of the program with this number. */ Windows(i32) }
pub struct Open { pub what: What, pub path: Spot, pub off: Cell<u64>, pub flags: Cell<u32>, /** What was in a folder when its listing began, so that deleting in between moves nothing. */ pub names: RefCell<Vec<String>> }
pub type OpenRef = Rc<Open>;
pub const NONBLOCK: u32 = 0o4000;
pub const APPEND: u32 = 0o2000;

impl Open {
    /// The program is about to wait for something to read here, because there is nothing. Then it is through with what it read before (101).
    pub fn waited_for(&self) {
        match &self.what { What::Tty(t) => t.waited_for(), What::Windows(_) => crate::task::cur().proc.heard.set(2), What::Epoll(e) => e.waited_for(), _ => {} }
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        match &self.what { What::PipeR(p) => p.leave(true, false), What::PipeW(p) => p.leave(false, true), What::PipeRW(p) => p.leave(true, true), What::Sock(s) => s.close(), What::Node(n) => n.unlock(self.owner()),
            What::Tty(t) => if let Some(p) = t.pty() { p.leave() }, What::Master(t) => end_pty(t), What::Voice(v) => v.closed.set(true), _ => {} }
    }
}
/// The pseudo-terminals by number. A number is free again when nothing is left of its terminal: programs may have the other end open for
/// longer than the controlling one.
static PTYS: Global<BTreeMap<u32, Weak<Tty>>> = Global::new(BTreeMap::new());
const PTYS_MOST: u32 = 256;
/// `/dev/pts`. Only the kernel puts names there: one that a program made or moved could lead to whoever gets that number next.
static PTS: Global<Option<NodeRef>> = Global::new(None);
pub fn is_pts(d: &NodeRef) -> bool { PTS.get().as_ref().is_some_and(|p| Rc::ptr_eq(p, d)) }
/// Makes a pseudo-terminal and opens its controlling end.
pub fn new_pty(flags: u32) -> Result<OpenRef, i32> {
    let all = PTYS.get();
    all.retain(|_, t| t.strong_count() > 0);
    let n = (0..PTYS_MOST).find(|n| !all.contains_key(n)).ok_or(28)?;
    let node = Node::new(Kind::Dev(Dev::Pts(n)), 0o620);
    let t = Tty::new(Screen::Pty(Pty::new(node.clone(), n)), 0, 0);
    if !t.reserve() { return Err(12); }
    PTS.get().as_ref().ok_or(2)?.insert(&format!("{n}"), node);
    all.insert(n, Rc::downgrade(&t));
    Ok(Open::new(What::Master(t), "/dev/ptmx", 0, flags & !0o1700))
}
/// Opens the terminal end. Unless the program says no (`0o400`) or only writes, it becomes its own if it can.
pub fn open_pty(n: u32, flags: u32) -> Result<OpenRef, i32> {
    let t = PTYS.get().get(&n).and_then(|t| t.upgrade()).ok_or(5)?;
    if t.closed.get() || t.pty().is_none_or(|p| p.locked.get()) { return Err(5); }
    if flags & 0o400 == 0 && flags & 3 != 1 { task::take_terminal(&task::cur().proc, &t); }
    Ok(Open::new(What::Tty(t), format!("/dev/pts/{n}"), 0, flags & !0o1700))
}
/// The controlling end is gone. This may run while a program ends: there is no current task to ask, and tables of files may be in use.
fn end_pty(t: &Rc<Tty>) {
    let Some(p) = t.pty() else { return };
    if let Some(d) = PTS.get() { d.take(&format!("{}", p.number)); }
    t.close();
    task::hang_up(t);
}
pub fn open_null() -> OpenRef { Open::new(What::Dev(Dev::Null), "/dev/null", 0, 2) }
pub fn open_tty(t: &Rc<Tty>) -> OpenRef { Open::new(What::Tty(t.clone()), "/dev/tty", 0, 2) }
pub fn pipe(flags: u32) -> Result<(OpenRef, OpenRef), i32> {
    let p = Rc::new(Pipe::default());
    if !p.reserve() { return Err(12); }
    p.enter(true, true);
    let o = |what, f| Open::new(what, "pipe", 0, f);
    Ok((o(What::PipeR(p.clone()), flags & NONBLOCK), o(What::PipeW(p), flags & NONBLOCK | 1)))
}
/// Opens a named pipe. Unless it is opened for both, it waits until someone has opened the other side.
pub fn open_fifo(p: &Rc<Pipe>, path: Spot, flags: u32) -> Result<OpenRef, i32> {
    let (r, w) = (flags & 3 != 1, flags & 3 != 0);
    if !r && flags & NONBLOCK != 0 && p.readers.get() == 0 { return Err(6); }
    if !p.reserve() { return Err(12); }
    p.enter(r, w);
    let what = match (r, w) { (true, true) => What::PipeRW(p.clone()), (true, _) => What::PipeR(p.clone()), _ => What::PipeW(p.clone()) };
    // Made before waiting, so that giving up lowers the counts again.
    let o = Open::new(what, path, u64::MAX, flags & !0o1700);
    let (there, came) = if r { (&p.writers, &p.came[1]) } else { (&p.readers, &p.came[0]) };
    if there.get() == 0 {
        let before = came.get();
        if flags & NONBLOCK != 0 { o.off.set(before); } else { while came.get() == before { task::block()?; } }
    }
    Ok(o)
}
const PIPE_MAX: usize = 65536;
const PIPE_LEAST: usize = 4096;

/// Programs tell computers apart by this number. It's made up on the first start, never on the disk AXIOM comes on, which many may
/// have. Call it once kept files are back: then it is kept too.
pub fn name_computer() {
    if lookup("/etc/machine-id").is_ok() { return; }
    let mut b = [0; 16];
    random::fill(&mut b);
    put("/etc/machine-id", (b.iter().map(|b| alloc::format!("{b:02x}")).collect::<String>() + "\n").into_bytes());
}
/// What one read of `/dev/random` or `/dev/urandom` gives at most, as on Linux.
pub const RANDOM_MOST: usize = 32 << 20;

impl Open {
    pub fn new(what: What, path: impl Into<Spot>, off: u64, flags: u32) -> OpenRef {
        if let What::Tty(t) = &what && let Some(p) = t.pty() { p.enter(); }
        Rc::new(Open { what, path: path.into(), off: Cell::new(off), flags: Cell::new(flags), names: Default::default() }) }
    /// This open file as the holder of locks. Every copy of its number is the same one.
    pub fn owner(&self) -> Owner { Owner::Open(self as *const Open as usize) }
    pub fn readable(&self) -> bool {
        match &self.what { What::Tty(t) => t.readable(), What::Master(t) => t.pty().is_some_and(|p| p.printed() > 0 || p.hung.get()), What::PipeR(p) | What::PipeRW(p) => !p.buf.borrow().is_empty() || self.hung_up(), What::Event(e) => e.n.get() > 0, What::Epoll(e) => e.any(), What::Timer(t) => t.due(arch::now_ns()) > 0,
            What::Signals(s) => task::cur().waiting(s.get()) != 0, What::Sock(s) => s.ready() & (wait::IN | wait::ERROR | wait::HUNG_UP) != 0, What::Windows(p) => crate::desktop::has_event(*p), What::PipeW(_) | What::Voice(_) => false, What::Dev(Dev::Random) => random::ready(), What::Node(_) | What::Dev(_) | What::Map(..) => true }
    }
    pub fn writable(&self) -> bool {
        match &self.what { What::PipeW(p) | What::PipeRW(p) => p.free() > 0 || p.readers.get() == 0, What::Event(e) => e.n.get() < EVENT_MAX, What::Sock(s) => s.ready() & (wait::OUT | wait::ERROR) != 0,
            What::PipeR(_) | What::Epoll(_) | What::Timer(_) | What::Signals(_) | What::Windows(_) => false, What::Tty(t) => t.closed.get() || t.pty().is_none_or(|p| p.room() >= PIECE), What::Master(t) => t.takes_keys(), What::Voice(v) => v.room() >= v.block(), What::Node(_) | What::Dev(_) | What::Map(..) => true }
    }
    pub fn hung_up(&self) -> bool { match &self.what { What::PipeR(p) => p.writers.get() == 0 && p.came[1].get() != self.off.get(), What::Tty(t) => t.closed.get(), What::Master(t) => t.pty().is_some_and(|p| p.hung.get()), _ => false } }
    /// Waits until ready, unless the file is non-blocking or a signal arrives.
    fn wait(&self, ready: impl Fn() -> bool) -> Result<(), i32> {
        while !ready() {
            if self.flags.get() & NONBLOCK != 0 { return Err(11); }
            task::block()?;
        }
        Ok(())
    }
    pub fn read(&self, at: Option<u64>, out: &mut [u8]) -> Result<usize, i32> {
        if self.flags.get() & 3 == 1 { return Err(9); }
        if out.is_empty() { return Ok(0); }
        Ok(match &self.what {
            What::Node(n) => {
                if n.is_dir() { return Err(21); }
                let got = n.read_at(at.unwrap_or(self.off.get()), out)?;
                if at.is_none() { self.off.set(self.off.get() + got as u64); }
                got
            }
            What::Map(u, which, who) => {
                let (text, from) = (u.text(*which, &who.users), at.unwrap_or(self.off.get()).min(4096) as usize);
                let rest = text.as_bytes().get(from..).unwrap_or(&[]);
                let n = rest.len().min(out.len());
                out[..n].copy_from_slice(&rest[..n]);
                if at.is_none() { self.off.set(self.off.get() + n as u64); }
                n
            }
            What::Dev(Dev::Zero | Dev::Full) => { out.fill(0); out.len() }
            What::Dev(Dev::Random) => {
                self.wait(random::ready)?;
                let (most, mut done) = (out.len().min(RANDOM_MOST), 0);
                for part in out[..most].chunks_mut(1 << 20) {
                    // The others go on in between. Meanwhile a signal may come, or this memory may go.
                    let gone = if done == 0 { mem::still(part, true) } else { task::give_way().and_then(|_| mem::still(part, true)) };
                    if let Err(e) = gone { if done == 0 { return Err(e); } break; }
                    random::for_keys(part)?;
                    done += part.len();
                }
                done
            }
            What::Dev(_) => 0,
            What::Tty(t) => {
                task::ask_front(t, 21)?;
                let gone = t.closed.get();
                let until = t.until();
                let (p, stops) = (&task::cur().proc, task::cur().proc.stops.get());
                self.wait(|| t.readable() || p.stops.get() != stops || until.is_some_and(|u| arch::now_ns() >= u) || { t.waited_for(); false })?;
                // It goes on after a stop, but maybe no longer in front.
                if p.stops.get() != stops { return Err(crate::sys::RESTART); }
                // Whoever waited when the controlling end closed is told so. After that there is nothing any more.
                if !gone && t.closed.get() && t.pty().is_some() { return Err(5); }
                mem::still(out, true)?;
                t.read(out)
            }
            What::Master(t) => {
                let p = t.pty().ok_or(5)?;
                self.wait(|| p.printed() > 0 || p.hung.get())?;
                if p.printed() == 0 { return Err(5); }
                mem::still(out, true)?;
                p.read(out)
            }
            What::PipeR(p) | What::PipeRW(p) => {
                self.wait(|| !p.buf.borrow().is_empty() || p.writers.get() == 0)?;
                mem::still(out, true)?;
                let mut b = p.buf.borrow_mut();
                let n = out.len().min(b.len());
                for (o, v) in out.iter_mut().zip(b.drain(..n)) { *o = v; }
                up(&p.room);
                n
            }
            What::Event(_) | What::Timer(_) if out.len() < 8 => return Err(22),
            What::Event(e) => {
                self.wait(|| e.n.get() > 0)?;
                mem::still(out, true)?;
                let n = if e.single { 1 } else { e.n.get() };
                e.n.set(e.n.get() - n);
                up(&e.room);
                out[..8].copy_from_slice(&n.to_le_bytes());
                8
            }
            What::Timer(t) => { self.wait(|| t.due(arch::now_ns()) > 0)?; mem::still(out, true)?; out[..8].copy_from_slice(&t.take(arch::now_ns()).to_le_bytes()); 8 }
            What::Signals(_) if out.len() < 128 => return Err(22),
            What::Signals(s) => {
                self.wait(|| self.readable())?;
                mem::still(out, true)?;
                let mut n = 0;
                for o in out.as_chunks_mut::<128>().0 {
                    let Some((sig, told)) = task::cur().take(s.get()) else { break };
                    for (to, v) in o.as_chunks_mut::<4>().0.iter_mut().zip(crate::sys::heard(told).file(sig)) { *to = v.to_le_bytes(); }
                    n += 128;
                }
                n
            }
            // `sys` takes sockets to `sock` itself, which wants the program's addresses.
            What::Epoll(_) | What::Sock(_) | What::Windows(_) => return Err(22),
            What::PipeW(_) => return Err(9),
            What::Voice(_) => return Err(22),
        })
    }
    pub fn write(&self, at: Option<u64>, data: &[u8]) -> Result<usize, i32> {
        if self.flags.get() & 3 == 0 { return Err(9); }
        match &self.what {
            What::Node(n) => {
                let off = if self.flags.get() & APPEND != 0 { n.len() } else { at.unwrap_or(self.off.get()) };
                let room = task::try_cur().map_or(u64::MAX, |t| t.proc.limit(1)).saturating_sub(off);
                if room == 0 && !data.is_empty() { return Err(crate::sys::TOO_LONG); }
                let w = n.write_at(off, &data[..room.min(data.len() as u64) as usize])?;
                if at.is_none() { self.off.set(off + w as u64); }
                Ok(w)
            }
            What::Map(u, which, who) => {
                let from = at.unwrap_or(self.off.get());
                u.write(*which, who, &task::cur().who(), from, data)?;
                if at.is_none() { self.off.set(from + data.len() as u64); }
                Ok(data.len())
            }
            What::Dev(Dev::Full) => Err(28),
            What::Dev(_) => Ok(data.len()),
            What::Tty(t) => {
                if t.flags.get()[3] & 0x100 != 0 { task::ask_front(t, 22)?; }
                let Some(p) = t.pty() else { t.print(data, task::cur().proc.pgid.get()); return Ok(data.len()) };
                let mut done = 0;
                while done < data.len() {
                    if t.closed.get() { return if done > 0 { Ok(done) } else { Err(5) }; }
                    // Every byte may become two.
                    let n = (p.room() / 2).min(data.len() - done);
                    if n == 0 {
                        match self.wait(|| t.closed.get() || p.room() >= PIECE).and_then(|_| mem::still(data, false)) { Err(_) if done > 0 => return Ok(done), r => r? }
                        continue;
                    }
                    t.write(&data[done..done + n]);
                    done += n;
                }
                Ok(done)
            }
            What::Master(t) => {
                let mut done = 0;
                while done < data.len() {
                    // Letters of a line that is full are dropped, so this could go on for long without waiting for anyone.
                    let turn = if done % (PIECE * 16) == PIECE * 15 { task::give_way() } else { Ok(()) };
                    let r = turn.and_then(|_| self.wait(|| t.takes_keys())).and_then(|_| mem::still(data, false));
                    if let Err(e) = r { return if done > 0 { Ok(done) } else { Err(e) }; }
                    let n = PIECE.min(data.len() - done);
                    t.input(&data[done..done + n]);
                    done += n;
                }
                Ok(done)
            }
            What::PipeW(p) | What::PipeRW(p) => {
                let mut done = 0;
                while done < data.len() {
                    if p.readers.get() == 0 { task::cur().raise_own(13); return Err(32); }
                    let room = p.free();
                    if room == 0 || (data.len() <= PIPE_LEAST && room < data.len()) {
                        match self.wait(|| p.readers.get() == 0 || p.free() >= (data.len() - done).min(PIPE_LEAST)) {
                            Err(_) if done > 0 => return Ok(done),
                            r => r?,
                        }
                        mem::still(data, false)?;
                        continue;
                    }
                    let n = room.min(data.len() - done);
                    if !p.put(&data[done..done + n]) { return if done > 0 { Ok(done) } else { Err(12) }; }
                    up(&p.wrote);
                    done += n;
                }
                Ok(done)
            }
            What::Event(e) => {
                let v = u64::from_le_bytes(*data.first_chunk().ok_or(22)?);
                if v > EVENT_MAX { return Err(22); }
                self.wait(|| v <= EVENT_MAX - e.n.get())?;
                e.n.set(e.n.get() + v);
                up(&e.wrote);
                Ok(8)
            }
            What::Voice(v) => {
                let mut done = 0;
                while done < data.len() {
                    let n = v.write(&data[done..]);
                    done += n;
                    if n > 0 { continue; }
                    match self.wait(|| v.room() >= v.block().min(data.len() - done)).and_then(|_| mem::still(data, false)) { Err(_) if done > 0 => return Ok(done), r => r? }
                }
                Ok(done)
            }
            What::Epoll(_) | What::Timer(_) | What::Signals(_) | What::Sock(_) | What::Windows(_) => Err(22),
            What::PipeR(_) => Err(9),
        }
    }
}
