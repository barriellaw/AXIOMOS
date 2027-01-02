//! System calls: the Linux interface, so unmodified Linux programs work, plus a few of
//! AXIOM's own (0xA000 and up) for windows on the desktop.
use alloc::{boxed::Box, format, rc::Rc, string::{String, ToString}, vec::Vec};
use core::cell::{Cell, RefCell};
use crate::{arch::{self, Frame, UCS, UCS32, UDS}, desktop, exec, filter::{self, Say}, fs::{self, Data, Dev, Event, Kind, Node, NodeRef, Open, OpenRef, Pages, What, Way}, rooms::{self, Numbers, Rights, Users, Wires}, lock::{self, Owner, Range}, log_passing, name, mem::{self, Back, R, W, X, get, put, user, user_mut}, random, signal::{self, Ring, To, Told}, sock, task::{self, Action, Fd, cur}, wait::{self, Epoll, Timer}};

pub type Res = Result<u64, i32>;
/// The call begins again, unless a handler of the program's runs first and doesn't want that.
pub const RESTART: i32 = 512;
/// A file may not become longer because of the program's own limit. When that is the answer to the whole call, it is 27, and signal 25 comes with it.
pub const TOO_LONG: i32 = 513;
pub const AT_CWD: i32 = -100;

pub fn explain(n: i32) -> &'static str {
    match n { 2 => "There is no file with that name.", 5 => "The file couldn't be read from the disk.", 7 => "Too many or too long arguments.", 8 => "This isn't a program AXIOM can run.", 12 => "There isn't enough free memory.",
        13 => "That isn't a program.", 20 => "Part of that path isn't a folder.", 21 => "That's a folder, not a file.", 28 => "There isn't enough space left.", 36 => "That name is too long. AXIOM keeps names of up to 255 bytes, about 255 plain letters.", _ => "The program couldn't be started." }
}

/// A new thread begins. It may have been ended already, or been sent a signal: it would do one call before anybody looked.
pub extern "C" fn first(f: &mut Frame) { leave(f) }
/// The 64-bit way in: the instruction `syscall`. The other one is `sys32::syscall`.
pub extern "C" fn syscall(f: &mut Frame) {
    // A 32-bit program reaches this by jumping into 64-bit code. It would get addresses that it can't use.
    if cur().narrow() {
        task::fault(f, 4, arch::NOT_HERE, Told { code: 2, error: 0, at: f.rip - 2, more: 0, by: 0 });
        return leave(f);
    }
    // 32 bits, for everybody alike: a filter that saw another number than the one that is carried out would hold nobody.
    let n = f.rax as u32 as u64;
    made(f, Said { n, processor: filter::PROCESSOR }, Some(n), [f.rdi, f.rsi, f.rdx, f.r10, f.r8, f.r9]);
}
/// A call as the program said it: its own number for it, and whose numbers those are.
#[derive(Clone, Copy)]
pub struct Said { pub n: u64, pub processor: u32 }
/// Carries a call out, whichever way it came in: the program's filters first, and every way back through `leave`. `n` is AXIOM's number for it, which is Linux's 64-bit one.
pub fn made(f: &mut Frame, said: Said, n: Option<u64>, a: [u64; 6]) {
    if filtered(said, n, &a, f) { leave(f); return; }
    let asked = if cur().proc.trace.get() { asks(said, n, &a) } else { None };
    let Some(n) = n else { unknown(&cur().proc, said.n); f.rax = -38i64 as u64; answered(asked, Some(-38)); return leave(f); };
    let r = call(n, a, f);
    let gone = r.is_ok() && matches!(n, 15 | 59 | 60 | 231 | 322); // nobody is left to get the answer
    if n == 15 && r.is_ok() { answered(asked, None); leave(f); return; } // return from a signal: registers are already in place
    match r {
        Ok(v) => f.rax = v,
        Err(RESTART | 4) if cur().killed.get().is_none() => {
            // Interrupted. Start again afterwards if no handler minds.
            let t = cur();
            let d = t.deliverable();
            let a = t.proc.actions.borrow()[t.first(d).unwrap_or(64) as usize];
            let restartable = matches!(n, 0..=2 | 16 | 19 | 20 | 40 | 42..=47 | 61 | 72 | 73 | 202 | 247 | 257 | 288 | 318);
            if restartable && (d == 0 || a.handler <= 1 || a.flags & 0x1000_0000 != 0) { f.back(2); f.rax = said.n; drop(asked); leave(f); return; } else { f.rax = -4i64 as u64; }
        }
        Err(TOO_LONG) => { cur().raise_own(25); f.rax = -27i64 as u64; }
        Err(e) => f.rax = -(e as i64) as u64,
    }
    answered(asked, (!gone).then_some(f.rax as i64));
    leave(f);
}

/// How many lines about calls one start of AXIOM may write while a script runs.
const TRACE_MAX: u32 = 20_000;
static TRACED: arch::Global<u32> = arch::Global::new(0);
/// The first part of a traced call's line, with the number that the program said. Made before the call, which can change the program's name and
/// the memory its path is in.
fn asks(said: Said, n: Option<u64>, a: &[u64; 6]) -> Option<String> {
    if *crate::SCRIPTED.get() && *TRACED.get() > TRACE_MAX { return None; }
    let path = match n.unwrap_or(u64::MAX) {
        2 | 4 | 6 | 21 | 59 | 76 | 80 | 82..=90 | 92 | 94 | 132 | 133 | 137 | 235 | 266 => 0,
        257..=265 | 267..=269 | 280 | 316 | 322 | 332 | 439 => 1,
        _ => 4,
    };
    let mut s = format!("[trace] {}({}) {}{}(", cur().proc.plain_name(), cur().tid, if said.processor == filter::PROCESSOR { "" } else { "i386 " }, said.n);
    for (i, v) in a[..4].iter().enumerate() {
        if i > 0 { s += ", "; }
        match if i == path && *v != 0 { text(*v).ok() } else { None } {
            Some(t) => { s.push('"'); s.extend(t.chars().take(80).map(|c| if c.is_control() { '?' } else { c })); s.push('"'); }
            None => s += &format!("{v:#x}"),
        }
    }
    s.push(')');
    Some(s)
}
/// Writes the line. It takes the text and lets go of it, because `leave` may never come back.
fn answered(asked: Option<String>, answer: Option<i64>) {
    let Some(s) = asked else { return };
    let k = TRACED.get();
    *k = k.saturating_add(1);
    if *crate::SCRIPTED.get() && *k > TRACE_MAX { if *k == TRACE_MAX + 1 { log_passing!("[trace] too many lines; the rest are left out"); } return; }
    match answer { Some(v) => log_passing!("{s} = {v}"), None => log_passing!("{s} = ?") }
}

/// Every return to a program passes here: end it or deliver its signals first.
pub fn leave(f: &mut Frame) {
    loop {
        if let Some(s) = cur().killed.get() { task::exit_thread(s); }
        let t = cur();
        let Some((sig, told)) = t.take(t.deliverable()) else {
            if let Some(m) = t.saved_mask.take() { t.mask.set(m); }
            return;
        };
        let a = t.proc.actions.borrow()[sig as usize];
        if a.handler <= 1 { if matches!(sig, 19..=22) { t.stop(sig) } else { gave_up(sig); task::exit_all(sig) } continue; }
        match deliver(f, sig, told, a) { Ok(()) => return, Err(12) => task::no_memory(), Err(_) => { gave_up(11); task::exit_all(11) } }
    }
}
/// Says in the log that a program ended by a signal that means a fault: it called `abort`, or sent itself once more what it had caught. Nothing else would tell.
fn gave_up(sig: i32) {
    if matches!(sig, 4..=8 | 11 | 31) { log_passing!("[axiom] {} (pid {}) ended by signal {sig}", cur().proc.plain_name(), cur().proc.pid); }
}
/// The program's own filters, before anything else is done or looked at (46). Yes: the call isn't made, and its answer is there.
fn filtered(said: Said, n: Option<u64>, a: &[u64; 6], f: &mut Frame) -> bool {
    let t = cur();
    let Some(l) = t.filters.borrow().clone() else { return false };
    let mut about: filter::About = [said.n as u32, said.processor, f.rip as u32, (f.rip >> 32) as u32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    for (to, a) in about[4..].chunks_exact_mut(2).zip(a) { (to[0], to[1]) = (*a as u32, (*a >> 32) as u32); }
    let say = filter::says(l.answer(&about));
    if t.proc.trace.get() && matches!(say, Say::Signal(_) | Say::EndThread | Say::EndProgram) { answered(asks(said, n, a), None); }
    match say {
        Say::Go => return false,
        Say::Error(e) => { f.rax = -(e as i64) as u64; if t.proc.trace.get() { answered(asks(said, n, a), Some(-(e as i64))); } }
        // The handler finds the number where it was, and leaves the answer there.
        Say::Signal(w) => task::forbidden(said.n, Some(Told { code: 1, error: w as i32, at: f.rip, more: said.n | (said.processor as u64) << 32, by: 0 })),
        Say::EndThread if task::others(&t.proc) => t.killed.set(Some(31)),
        Say::EndThread | Say::EndProgram => task::forbidden(said.n, None),
    }
    true
}
/// `seccomp`: a program forbids itself calls. The errors come in Linux's order: programs find out by them whether there are filters. Nobody counts as an
/// administrator, though everybody is user 0 until there are accounts (50): that would switch the rule off.
fn seccomp(t: &task::Task, what: u32, flags: u32, at: u64) -> Res {
    match what {
        1 if flags & !(1 | 4 | 16) == 0 => {}
        2 if flags == 0 => return if filter::known(get(at)?) { Ok(0) } else { Err(95) },
        _ => return Err(22),
    }
    let [len, from]: [u64; 2] = get(at)?;
    let len = len as u16 as usize;
    if len == 0 || len > filter::MOST { return Err(22); }
    if !t.bound.get() { return Err(13); }
    if from == 0 { return Err(22); }
    let older = t.filters.borrow().clone();
    // The list, a mark for each step while it is checked, and where the others lie.
    let places = if flags & 1 != 0 { older.as_ref().map_or(0, |o| o.count * 8) } else { 0 };
    if mem::tight(3 * mem::heap_cost(len * size_of::<filter::Step>()) as usize + mem::heap_cost(places) as usize) { return Err(12); }
    // Copied once, and the copy is what is checked and kept: another thread can write there.
    let steps: Box<[filter::Step]> = user(from, len * 8)?.chunks_exact(8).map(|b| filter::Step { code: u16::from_le_bytes([b[0], b[1]]), yes: b[2], no: b[3], k: u32::from_le_bytes([b[4], b[5], b[6], b[7]]) }).collect();
    if !filter::check(&steps) { return Err(22); }
    if !filter::Lists::fits(len, older.as_ref()) { return Err(12); }
    let others = || task::tasks().iter().filter(|o| flags & 1 != 0 && Rc::ptr_eq(&o.proc, &t.proc) && o.tid != t.tid && !o.over() && o.killed.get().is_none());
    // All of them or none: one with a list that this thread doesn't have would lose it.
    let known = if flags & 1 != 0 { older.as_ref().map(|o| o.places()).unwrap_or_default() } else { Box::default() };
    if let Some(o) = others().find(|o| o.filters.borrow().as_ref().is_some_and(|f| !f.is_in(&known))) { return if flags & 16 != 0 { Err(3) } else { Ok(t.shown(o.tid) as u64) }; }
    let new = filter::Lists::add(steps, older);
    for o in others() { o.bound.set(true); *o.filters.borrow_mut() = Some(new.clone()); }
    *t.filters.borrow_mut() = Some(new);
    Ok(0)
}
/// What the program that is running calls the sender of a signal.
pub fn heard(told: Told) -> Told { told.heard(|n| cur().shown(n), cur().proc.users.borrow().user()) }
fn deliver(f: &mut Frame, sig: i32, told: Told, a: Action) -> Result<(), i32> {
    let t = cur();
    if a.handler >= mem::USER_TOP { return Err(14); }
    let (alt, size) = t.altstack.get();
    let on_alt = size != 0 && f.rsp > alt && f.rsp <= alt + size;
    let mut sp = if a.flags & 0x0800_0000 != 0 && size != 0 && !on_alt { alt + size } else { f.rsp - 128 };
    sp = (sp - 512) & !63;
    let fp = sp;
    t.save_fx();
    user_mut(fp, 512)?.copy_from_slice(&t.fx()[..]);
    sp -= 128;
    let info = sp;
    put(info, heard(told).record(sig))?;
    sp -= 304;
    let uc = sp;
    let mask = t.saved_mask.take().unwrap_or(t.mask.get());
    let words: [u64; 38] = [0, 0, alt, if size == 0 { 2 } else { on_alt as u64 }, size,
        f.r8, f.r9, f.r10, f.r11, f.r12, f.r13, f.r14, f.r15, f.rdi, f.rsi, f.rbp, f.rbx, f.rdx, f.rax, f.rcx, f.rsp, f.rip, f.rflags,
        f.cs | UDS << 48, f.err, f.vec, mask, if f.vec == 14 { arch::read_cr2() } else { 0 }, fp, 0, 0, 0, 0, 0, 0, 0, 0, mask];
    put(uc, words)?;
    sp -= 8;
    put(sp, a.restorer)?;
    if a.flags & 0x4000_0000 == 0 { t.mask.set(t.mask.get() | 1 << (sig - 1)); }
    t.mask.set(t.mask.get() | a.mask);
    if a.flags & 0x8000_0000 != 0 { t.proc.actions.borrow_mut()[sig as usize] = Action::default(); }
    (f.rdi, f.rsi, f.rdx, f.rax, f.rip, f.rsp) = (sig as u64, info, uc, 0, a.handler, sp);
    // The program may be in 32-bit code of its own. Its handler is 64-bit code, and the processor refuses in the kernel to go to an address above 4 GB otherwise.
    (f.cs, f.ss) = (UCS, UDS);
    f.rflags &= !0x400;
    Ok(())
}
fn sigreturn(f: &mut Frame) -> Res {
    let t = cur();
    let w: [u64; 38] = get(f.rsp)?;
    // Back to where it was, also into 32-bit code. Anything else in there would be refused in the kernel.
    let cs = w[23] & 0xFFFF;
    if w[21] >= mem::USER_TOP || cs != UCS && (cs != UCS32 || w[21] >> 32 != 0) { return Err(14); }
    if w[28] != 0 {
        t.fx().copy_from_slice(user(w[28], 512)?);
        t.fx()[26..28].fill(0); // reserved control bits must stay clear
        t.load_fx();
    }
    [f.r8, f.r9, f.r10, f.r11, f.r12, f.r13, f.r14, f.r15, f.rdi, f.rsi, f.rbp, f.rbx, f.rdx, f.rax, f.rcx, f.rsp, f.rip] = w[5..22].try_into().unwrap();
    (f.cs, f.ss) = (cs, UDS);
    f.rflags = w[22] & 0xCD5 | 0x202;
    t.mask.set(w[37]);
    Ok(0)
}

pub fn file(fd: u64) -> Result<OpenRef, i32> { cur().files().borrow().get(fd as u32 as usize).and_then(|f| f.as_ref()).map(|f| f.file.clone()).ok_or(9) }
pub fn add_fd(file: OpenRef, cloexec: bool, min: usize) -> Res {
    let files = cur().files();
    let mut v = files.borrow_mut();
    let i = (min..v.len()).find(|i| v[*i].is_none()).unwrap_or(v.len().max(min));
    if i as u64 >= cur().proc.limit(7) { return Err(24); }
    // An open file keeps its whole path, and that can be long.
    if mem::scarce(0) { return Err(12); }
    reach(&mut v, i)?;
    v[i] = Some(Fd { file, cloexec });
    Ok(i as u64)
}
/// Makes the table long enough for this number.
fn reach(v: &mut Vec<Option<Fd>>, i: usize) -> Result<(), i32> {
    if i >= v.capacity() && mem::scarce(mem::heap_cost(2 * (i + 1) * size_of::<Option<Fd>>()) as usize) { return Err(12); }
    if v.len() <= i { v.resize(i + 1, None); }
    Ok(())
}
/// Sees to it that `n` files can get a number, before anything is made, emptied or taken that would need one: there are free numbers, and memory
/// for the table and for what an open file keeps. High numbers that are in use don't count: the limit may have been lowered since.
pub fn room_for(n: usize) -> Result<(), i32> {
    let (files, most) = (cur().files(), cur().proc.limit(7) as usize);
    let mut v = files.borrow_mut();
    let free = v.iter().take(most).filter(|f| f.is_none()).count();
    if free + most.saturating_sub(v.len()) < n { return Err(24); }
    // More than `add_fd` asks for, so that it doesn't say no later.
    const PATHS: usize = 2 << 20;
    let new = n.saturating_sub(free);
    let table = if v.len() + new > v.capacity() { mem::heap_cost(2 * (v.len() + new) * size_of::<Option<Fd>>()) as usize } else { 0 };
    if mem::scarce(table + PATHS) { return Err(12); }
    v.reserve(new);
    Ok(())
}
/// Changes how long a file is, if it may become that long.
fn resize(n: &Node, len: u64) -> Result<(), i32> { if n.is_file() && len > n.len() && len > cur().proc.limit(1) { return Err(TOO_LONG); } n.truncate(len) }
pub fn close(fd: u64) -> Res { let fs = cur().files(); let old = fs.borrow_mut().get_mut(fd as u32 as usize).and_then(|x| x.take()); shut([old.ok_or(9)?]); Ok(0) }
/// Every number that stops meaning a file comes through here, after it left the table. The program loses all its ranges
/// of the file, even if it has other numbers for it: Linux does that, and programs know it. A number that was opened only
/// to name the file (`O_PATH`) doesn't count.
pub fn shut(gone: impl IntoIterator<Item = Fd>) {
    for f in gone { if let What::Node(n) = &f.file.what && f.file.flags.get() & 0o10000000 == 0 && cur().proc.locked.borrow().iter().any(|w| w.as_ptr() == Rc::as_ptr(n)) { hold(n, |l, who| l.release(who)); } }
}
/// Changes which ranges of a file the program has, and keeps its list of such files right.
fn hold<T>(n: &NodeRef, f: impl FnOnce(&mut lock::Locks, Owner) -> T) -> T {
    let p = &cur().proc;
    let who = Owner::Proc(p.pid);
    let (r, some) = n.locks(|l| { let r = f(l, who); (r, l.held(who) > 0) });
    let mut list = p.locked.borrow_mut();
    let at = list.iter().position(|w| w.as_ptr() == Rc::as_ptr(n));
    match at { None if some => list.push(Rc::downgrade(n)), Some(i) if !some => { list.swap_remove(i); } _ => {} }
    r
}
/// The most ranges one program, or one open file, may have.
const RANGES: usize = 10_000;
/// Locks a range of a file for the program (5 to 7) or for the open file (36 to 38): asks who has it, takes it, or waits for it.
fn range_lock(fd: u64, o: &OpenRef, cmd: u64, a: u64) -> Res {
    let [kind, start, len, pid]: [u64; 4] = get(a)?;
    let (ty, whence, own) = (kind as i16, (kind >> 16) as i16, cmd >= 36);
    let What::Node(n) = &o.what else { return Err(22) };
    if !n.is_file() || own && pid as i32 != 0 { return Err(22); }
    let base = match whence { 0 => 0, 1 => o.off.get() as i64, 2 => n.len() as i64, _ => return Err(22) };
    let (from, to) = lock::place(base, start as i64, len as i64)?;
    let want = Range { owner: if own { o.owner() } else { Owner::Proc(cur().proc.pid) }, write: ty == 1, from, to };
    if !matches!(ty, 0 | 1) && (ty != 2 || matches!(cmd, 5 | 36)) { return Err(22); }
    if matches!(cmd, 5 | 36) {
        let Some(r) = n.locks(|l| l.blocker(&want)) else { put(a, kind & !0xFFFF | 2)?; return Ok(0) };
        let who = match r.owner { Owner::Proc(p) => cur().shown(p), Owner::Open(_) => -1 };
        put(a, [kind & !0xFFFF_FFFF | r.write as u64, r.from as u64, if r.to == i64::MAX { 0 } else { (r.to - r.from + 1) as u64 }, pid & !0xFFFF_FFFF | who as u32 as u64])?;
        return Ok(0);
    }
    if ty < 2 && o.flags.get() & 3 == 1 - ty as u32 { return Err(9); }
    let t = cur();
    while ty != 2 && let Some(r) = n.locks(|l| l.blocker(&want)) {
        if matches!(cmd, 6 | 37) { return Err(11); }
        if !own && let Owner::Proc(p) = r.owner && lock::circle(t.proc.pid, p, waits_for) { return Err(35); }
        *t.wants.borrow_mut() = Some((n.clone(), want));
        let r = task::block();
        *t.wants.borrow_mut() = None;
        r?;
        // Another thread may have closed the number. The program couldn't let go of what it got after that.
        if !own && !file(fd).is_ok_and(|now| Rc::ptr_eq(&now, o)) { return Err(9); }
    }
    let elsewhere: usize = if own { 0 } else { t.proc.locked.borrow().iter().filter_map(|w| w.upgrade()).filter(|w| !Rc::ptr_eq(w, n)).map(|w| w.locks(|l| l.held(want.owner))).sum() };
    let set = |l: &mut lock::Locks| l.set(want, ty != 2, RANGES.saturating_sub(elsewhere), |n| !mem::tight(n + (1 << 20)));
    if own { n.locks(set)?; } else { hold(n, |l, _| set(l))?; }
    Ok(0)
}
/// The program that this one waits for now, if one of its threads waits for a range. A wait of an open file isn't the
/// program's: what the program holds can still be let go of.
fn waits_for(pid: i32) -> Option<i32> {
    task::tasks().iter().filter(|t| t.proc.pid == pid).find_map(|t| match t.wants.borrow().as_ref().filter(|(_, r)| matches!(r.owner, Owner::Proc(_))).and_then(|(n, r)| n.locks(|l| l.blocker(r)))?.owner { Owner::Proc(p) => Some(p), Owner::Open(_) => None })
}
fn text(a: u64) -> Result<String, i32> { Ok(String::from_utf8_lossy(&mem::cstr(a)?).into_owned()) }
/// A path, or where a link leads. Not for other texts: a name has to come back as it was, whatever its bytes are.
fn path(mut a: u64) -> Result<String, i32> {
    let mut v = Vec::new();
    while v.len() < 4096 {
        let n = ((mem::PAGE - a % mem::PAGE) as usize).min(4096 - v.len());
        let s = user(a, n)?;
        if let Some(i) = s.iter().position(|b| *b == 0) { v.extend_from_slice(&s[..i]); return Ok(name::kept(&v)); }
        v.extend_from_slice(s);
        a += n as u64;
    }
    Err(36)
}
pub fn path_at(dir: u64, p: &str) -> Result<Way, i32> {
    if p.is_empty() { return Err(2); }
    if name::folds_long(p) { return Err(36); }
    let t = cur();
    if p.starts_with('/') || dir as i32 == AT_CWD { return Ok(Way::from(&t.base().cwd.borrow(), p, t.eyes())); }
    let o = file(dir)?;
    // What else is open has a name that is no path. Taken for one, `..` would lead from it into AXIOM's tree, whatever root the program has.
    if !matches!(&o.what, What::Node(n) if n.is_dir()) { return Err(20); }
    Ok(Way::from(&o.path, p, t.eyes()))
}
fn open(path: &Way, flags: u32, mode: u32) -> Res {
    // With 0o300 only something new will do, and a link is something, wherever it leads.
    if flags & 0o300 == 0o300 && path.resolve(false).is_ok() { return Err(17); }
    let (mut node, real) = match path.find(flags & 0o400000 == 0) {
        // By a number or its name, such as /dev/stdin. A file comes as a node: it is opened anew, with the rights that are asked for now and a place of its own.
        Ok(fs::Found::Open(o)) => { if flags & 0o200000 != 0 { return Err(20); } return add_fd(o, flags & 0o2000000 != 0, 0) }
        Ok(fs::Found::Node(n, real)) => (n, real),
        Err(2) if flags & 0o100 != 0 => {
            // Creating through a link that leads nowhere creates what it names.
            let at = path.future()?;
            at.create(Node::new(Kind::File(Data::Own(Vec::new())), mode & 0o777 & !cur().base().umask.get()))?; at.resolve(true)?
        }
        Err(e) => return Err(e),
    };
    if node.is_dir() && flags & 3 != 0 { return Err(21); }
    if let Kind::Map(users, which) = &*node.kind.borrow() && flags & 0o10000000 == 0 {
        let who = cur().who();
        if *which == rooms::GROUPS && flags & 3 != 0 && !who.may(users, rooms::ADMIN) { return Err(13); }
        return add_fd(Open::new(What::Map(users.clone(), *which, who), real, 0, flags & !0o1700), flags & 0o2000000 != 0, 0);
    }
    // What is written there would be lost, and a program would be told that it did something. Rooms are looked at by their names only.
    if real.text.starts_with("/proc/") && (flags & 3 != 0 || fs::of_a_room(&real.text)) { return Err(13); }
    if !node.is_dir() && flags & 0o200000 != 0 { return Err(20); }
    if matches!(*node.kind.borrow(), Kind::Link(_) | Kind::Leads(..)) && flags & 0o10000000 == 0 { return Err(40); }
    if matches!(*node.kind.borrow(), Kind::Sock(_)) && flags & 0o10000000 == 0 { return Err(6); }
    let fifo = match &*node.kind.borrow() { Kind::Fifo(p) if flags & 0o10000000 == 0 => Some(p.clone()), _ => None };
    if let Some(p) = fifo { return add_fd(fs::open_fifo(&p, real, flags)?, flags & 0o2000000 != 0, 0); }
    if node.is_file() && flags & 0o1000 != 0 && flags & 3 != 0 { node.truncate(0)?; }
    let dev = match *node.kind.borrow() { Kind::Dev(d) => Some(d), _ => None };
    let what = match dev {
        Some(Dev::Ptmx) if flags & 0o10000000 == 0 => return add_fd(fs::new_pty(flags)?, flags & 0o2000000 != 0, 0),
        Some(Dev::Pts(n)) if flags & 0o10000000 == 0 => return add_fd(fs::open_pty(n, flags)?, flags & 0o2000000 != 0, 0),
        Some(Dev::Dsp) if flags & 0o10000000 == 0 => { room_for(1)?; What::Voice(crate::snd::open(flags)?) }
        Some(Dev::Tty) => What::Tty(cur().proc.tty.borrow().clone().ok_or(6)?),
        Some(d) => What::Dev(d),
        None => What::Node(core::mem::replace(&mut node, fs::root())),
    };
    add_fd(Open::new(what, real, 0, flags & !0o1700), flags & 0o2000000 != 0, 0)
}

struct Meta { ino: u64, mode: u32, links: u32, size: u64, mtime: u64, ctime: u64, rdev: u64 }
fn meta(n: &NodeRef) -> Meta { Meta { ino: n.ino, mode: n.full_mode(), links: n.names_it_has(), size: match &*n.kind.borrow() { Kind::Link(to) => name::len(to) as u64, _ => n.len() }, mtime: n.mtime.get(), ctime: n.ctime.get(), rdev: match *n.kind.borrow() { Kind::Dev(Dev::Null) => 0x103, Kind::Dev(Dev::Tty) => 0x500, Kind::Dev(Dev::Ptmx) => 0x502, Kind::Dev(Dev::Dsp) => 0xE03, Kind::Dev(Dev::Pts(n)) => 0x8800 + n as u64, Kind::Dev(_) => 0x105, _ => 0 } } }
fn meta_open(o: &OpenRef) -> Meta {
    let special = |mode, rdev| Meta { ino: Rc::as_ptr(o) as *const u8 as u64 >> 4 & 0xFFFF_FFFF, mode, links: 1, size: 0, mtime: 0, ctime: 0, rdev };
    match &o.what { What::Node(n) => meta(n), What::Tty(t) => t.pty().map_or_else(|| special(0o020620, 0x8800), |p| meta(&p.node)), What::Master(_) => special(0o020666, 0x502), What::Voice(_) => special(0o020666, 0xE03), What::Dev(Dev::Null) => special(0o020666, 0x103), What::Dev(_) => special(0o020666, 0x105), What::Sock(_) => special(0o140777, 0), What::Map(..) => special(0o100644, 0), _ => special(0o010600, 0) }
}
fn put_stat(a: u64, m: Meta) -> Res {
    let mut s = [0u64; 18];
    (s[0], s[1], s[2]) = (1, m.ino, m.links as u64);
    let u = cur().proc.users.borrow();
    (s[3], s[4]) = (m.mode as u64 | (u.user() as u64) << 32, u.group() as u64);
    (s[5], s[6], s[7], s[8]) = (m.rdev, m.size, 4096, m.size.div_ceil(512));
    for (i, t) in [(9, m.mtime), (11, m.mtime), (13, m.ctime)] { [s[i], s[i + 1]] = split_ns(t); }
    put(a, s)?;
    Ok(0)
}
fn meta_at(dir: u64, p: u64, flags: u64) -> Result<Meta, i32> {
    let p = if p == 0 { String::new() } else { self::path(p)? };
    if p.is_empty() && flags & 0x1000 != 0 { return if dir as i32 == AT_CWD { Ok(meta(&Way { at: cur().base().cwd.borrow().clone(), eyes: cur().eyes() }.lookup()?)) } else { Ok(meta_open(&file(dir)?)) }; }
    let p = path_at(dir, &p)?;
    // An open pipe or console seen through its number has no name to look up.
    Ok(match p.find(flags & 0x100 == 0)? { fs::Found::Open(o) => meta_open(&o), fs::Found::Node(n, _) => meta(&n) })
}
/// The time a program gives a file, in nanoseconds: before 1970 is 1970, and too late is the latest there is. `unit` is how many
/// of the smaller parts make a second. None: leave it alone, which only nanoseconds can say.
fn new_time([s, small]: [i64; 2], unit: i64) -> Result<Option<u64>, i32> {
    match small {
        0x3FFF_FFFF if unit == 1_000_000_000 => Ok(Some(fs::unix_ns())),
        0x3FFF_FFFE if unit == 1_000_000_000 => Ok(None),
        _ if !(0..unit).contains(&small) => Err(22),
        _ => Ok(Some(if s < 0 { 0 } else { (s as u64).saturating_mul(1_000_000_000).saturating_add((small * (1_000_000_000 / unit)) as u64) })),
    }
}
/// `times` leads to when the file was last read and when it was changed. AXIOM keeps the second; the first still has to make sense.
fn set_times(dir: u64, path: u64, times: u64, unit: i64, flags: u64) -> Res {
    let time = if times == 0 { Some(fs::unix_ns()) } else {
        let [read, changed]: [[i64; 2]; 2] = get(times)?;
        let (read, changed) = (new_time(read, unit)?, new_time(changed, unit)?);
        if read.is_none() && changed.is_none() { return Ok(0); }
        changed
    };
    if flags & !0x1100 != 0 || path == 0 && dir as i32 != AT_CWD && flags != 0 { return Err(22); }
    let p = if path == 0 && dir as i32 != AT_CWD { String::new() } else { self::path(path)? };
    let node = if p.is_empty() && (path == 0 || flags & 0x1000 != 0) && dir as i32 != AT_CWD {
        match &file(dir)?.what { What::Node(n) => n.clone(), _ => return Ok(0) }
    } else { path_at(dir, &p)?.resolve(flags & 0x100 == 0)?.0 };
    if let Some(ns) = time { node.set_time(ns)?; }
    Ok(0)
}
/// Whether a program may do something with a file. There is one person, who may do everything but run what isn't meant to be run.
fn may(dir: u64, path: u64, how: u64, flags: u64) -> Res {
    if how as u32 & !7 != 0 || flags & !0x1300 != 0 { return Err(22); }
    if path == 0 { return Err(14); }
    let m = meta_at(dir, path, flags)?.mode;
    if how & 1 != 0 && m & 0o170000 != 0o040000 && m & 0o111 == 0 { return Err(13); }
    Ok(0)
}
fn getdents(o: &OpenRef, buf: u64, len: usize) -> Res {
    let What::Node(n) = &o.what else { return Err(20) };
    if !n.is_dir() { return Err(20); }
    let out = user_mut(buf, len)?;
    let mut i = o.off.get();
    let (proc, eyes) = (!o.path.void && o.path.text == "/proc", cur().eyes());
    // Without those that this program can't see: the places in the listing would count them.
    if i == 0 || o.names.borrow().is_empty() { *o.names.borrow_mut() = Vec::new(); let mut v = n.names()?; if proc { v.retain(|n| eyes.sees(n)); } *o.names.borrow_mut() = v; }
    let names = o.names.borrow();
    let mut p = 0;
    while let Some(name) = match i { 0 => Some("."), 1 => Some(".."), _ => names.get(i as usize - 2).map(|s| &s[..]) } {
        i += 1;
        // Gone since the listing began. The rest is still to come, and an empty answer would mean that it isn't.
        let Some(e) = (if i <= 2 { Some(n.clone()) } else if proc && !eyes.sees(name) { None } else { n.get(name) }) else { continue };
        let name = name::raw(name);
        let l = (19 + name.len() + 1 + 7) & !7;
        if p + l > len { if p == 0 { return Err(22); } i -= 1; break; }
        out[p..p + 8].copy_from_slice(&e.ino.to_le_bytes());
        out[p + 8..p + 16].copy_from_slice(&i.to_le_bytes());
        out[p + 16..p + 18].copy_from_slice(&(l as u16).to_le_bytes());
        out[p + 18] = (e.full_mode() >> 12) as u8;
        out[p + 19..p + l].fill(0);
        out[p + 19..p + 19 + name.len()].copy_from_slice(&name);
        p += l;
    }
    o.off.set(i);
    Ok(p as u64)
}
pub fn iovec(a: u64, n: u64) -> Result<Vec<(u64, usize)>, i32> {
    if n > 1024 { return Err(22); }
    (0..n).map(|i| get::<[u64; 2]>(a + i * 16).map(|v| (v[0], v[1] as usize))).collect()
}
fn writev(o: &OpenRef, a: u64, n: u64) -> Res {
    let (mut t, v) = (0, iovec(a, n)?);
    if matches!(o.what, What::Sock(_)) { return Ok(sock::send(o, &sock::Source::Program(&v), None, Vec::new(), 0)? as u64); }
    for (b, l) in v {
        if l == 0 { continue; }
        match o.write(None, user(b, l)?) { Ok(w) => { t += w as u64; if w < l { break; } } Err(e) => { if t == 0 { return Err(e); } break; } }
    }
    Ok(t)
}
/// Copies from one open file to another without the program's memory: `sendfile`, and with `files` `copy_file_range`, which is
/// stricter. A place comes from an address, or is the file's own when that is 0. It moves by what was written, not by what
/// was read. Never 0 unless the file ended there: programs take that for the end.
fn copy(i: &OpenRef, from: u64, o: &OpenRef, to: u64, len: u64, files: bool) -> Res {
    let place = |a: u64, f: &OpenRef| -> Result<u64, i32> {
        if a == 0 { return Ok(f.off.get()); }
        let at: u64 = get(a)?;
        put(a, at)?; // so that it can be written to later
        if at > i64::MAX as u64 { Err(22) } else { Ok(at) }
    };
    let (src, dst) = (place(from, i)?, place(to, o)?);
    if files { for f in [i, o] { match &f.what { What::Node(n) if n.is_dir() => return Err(21), What::Node(_) => {} _ => return Err(22) } } }
    if i.flags.get() & 3 == 1 || o.flags.get() & 3 == 0 { return Err(9); }
    if o.flags.get() & fs::APPEND != 0 { return Err(if files { 9 } else { 22 }); }
    let left = match &i.what { What::Node(n) if n.is_file() => n.len().saturating_sub(src), What::Dev(_) => u64::MAX, _ => return Err(22) };
    let len = len.min(left).min(1 << 20);
    if files && let (What::Node(a), What::Node(b)) = (&i.what, &o.what) {
        if dst.checked_add(len).is_none_or(|e| e > i64::MAX as u64) { return Err(27); }
        if Rc::ptr_eq(a, b) && src < dst + len && dst < src + len { return Err(22); }
    }
    if len == 0 { return Ok(0); }
    if mem::tight(2 * len as usize) { return Err(12); }
    let mut b = alloc::vec![0; len as usize];
    let n = i.read(Some(src), &mut b)?;
    b.truncate(n);
    let w = match &o.what { What::Sock(_) => sock::send(o, &sock::Source::Kernel(&b), None, Vec::new(), 0)?, _ => o.write(if to == 0 { None } else { Some(dst) }, &b)? } as u64;
    if from == 0 { i.off.set(src + w); } else { put(from, src + w)?; }
    if to != 0 { put(to, dst + w)?; }
    Ok(w)
}
fn read(o: &OpenRef, at: Option<u64>, buf: u64, len: u64) -> Res {
    if matches!(o.what, What::Sock(_)) { return if at.is_some() { Err(29) } else if len == 0 { Ok(0) } else { Ok(sock::recv(o, &[(buf, len as usize)], 0, &|| Ok(()))?.n as u64) }; }
    // Cut first: looking at a buffer brings all of it into memory.
    let most = if matches!(o.what, What::Dev(fs::Dev::Random)) { fs::RANDOM_MOST } else { 1 << 30 };
    Ok(o.read(at, user_mut(buf, len.min(most as u64) as usize)?)? as u64)
}

fn ioctl(o: &OpenRef, req: u64, a: u64) -> Res {
    if req == 0x5421 { let on: u32 = get(a)?; o.flags.set(o.flags.get() & !fs::NONBLOCK | if on != 0 { fs::NONBLOCK } else { 0 }); return Ok(0); }
    if let (What::PipeR(p) | What::PipeRW(p), 0x541B) = (&o.what, req) { put(a, p.buf.borrow().len() as u32)?; return Ok(0); }
    if let (What::Sock(s), 0x541B) = (&o.what, req) { put(a, s.waiting() as u32)?; return Ok(0); }
    if let What::Voice(v) = &o.what {
        // What it is set to is given back, so there has to be a place for that first. The upper bits say who reads and who writes: 1 only the kernel reads.
        let (size, way) = ((req >> 16 & 0x3FFF) as usize, req >> 30);
        if way > 1 { user_mut(a, size)?; }
        match (req, v.ask(req, if way & 1 != 0 { get(a)? } else { 0 })?) {
            (0x500E, _) => o.flags.set(o.flags.get() | fs::NONBLOCK),
            (_, [n, ..]) if size == 4 && way > 1 => put(a, n)?,
            (_, [x, y, z, _]) if size == 12 => put(a, [x, y, z])?,
            (_, all) if size == 16 => put(a, all)?,
            _ => {}
        }
        return Ok(0);
    }
    let (t, controls) = match &o.what { What::Tty(t) => (t, None), What::Master(t) => (t, t.pty()), _ => return Err(25) };
    if t.pty().is_some() && t.closed.get() { return Err(5); }
    if let Some(p) = controls {
        match req {
            0x80045430 => { put(a, p.number)?; return Ok(0); }
            0x40045431 => { p.locked.set(get::<u32>(a)? != 0); return Ok(0); }
            0x5441 => { room_for(1)?; return add_fd(fs::open_pty(p.number, a as u32)?, a & 0o2000000 != 0, 0) }
            0x541B => { put(a, p.printed() as u32)?; return Ok(0); }
            _ => {}
        }
    }
    let p = &cur().proc;
    let own = p.has(t);
    if matches!(req, 0x5402..=0x5404 | 0x5409..=0x540B | 0x5410) { task::ask_front(t, 22).map_err(|e| if (e, req) == (5, 0x5410) { 25 } else { e })?; }
    match req {
        0x5401 => { put(a, t.flags.get())?; user_mut(a + 16, 1)?[0] = 0; user_mut(a + 17, 19)?.copy_from_slice(&t.cc.get()); }
        0x5402..=0x5404 => { t.set_modes(get(a)?, get(a + 17)?); if req == 0x5404 { t.flush(); } }
        0x5441 => return Err(5),
        0x5413 => { let (r, c) = t.size.get(); let (x, y) = t.pty().map_or((c * 9, r * 18), |p| p.pixels.get()); put(a, [r, c, x, y])?; }
        // The size of a window is the person's.
        0x5414 => if let Some(q) = t.pty() {
            let [r, c, x, y]: [u16; 4] = get(a)?;
            if (t.size.replace((r, c)), q.pixels.replace((x, y))) != ((r, c), (x, y)) { task::signal_group(t.pgrp.get(), 28, Told::SYSTEM); }
        },
        0x540F if controls.is_some() || own => put(a, cur().shown(t.pgrp.get()))?,
        0x5429 if controls.is_some() || own => put(a, cur().shown(task::holder(t).ok_or(25)?.pid))?,
        0x5410 if own => {
            let g: i32 = get(a)?;
            if g < 0 { return Err(22); }
            let g = cur().meant(g).ok_or(3)?;
            let mut there = task::procs().into_iter().filter(|q| q.pgid.get() == g).peekable();
            if there.peek().is_none() { return Err(3); }
            if !there.any(|q| q.sid.get() == p.sid.get()) { return Err(1); }
            t.pgrp.set(g);
        }
        0x541B => put(a, t.pending() as u32)?,
        // Whoever leads a session and has no terminal gets this one, if it is nobody's.
        0x540E => if !(own && p.sid.get() == p.pid || task::take_terminal(p, t)) { return Err(1); },
        0x5422 if own => if p.sid.get() != p.pid { drop(p.tty.take()); } else {
            if t.pty().is_some() { for s in [1, 18] { task::signal_group(t.pgrp.get(), s, Told::SYSTEM); } }
            task::lose_terminal(p.pid, t);
        },
        // Forget what this end could read (0), what it wrote (1), or both (2).
        0x540B => {
            if a > 2 { return Err(22); }
            let (typed, printed) = if controls.is_some() { (a != 0, a != 1) } else { (a != 1, a != 0) };
            if typed { t.flush(); }
            if printed { t.unprint(); }
        }
        0x5411 => put(a, 0u32)?,
        0x5409 | 0x540A => {}
        _ => return Err(25),
    }
    Ok(0)
}

fn deadline(ts: u64) -> Result<Option<u64>, i32> {
    if ts == 0 { return Ok(None); }
    let [s, n]: [u64; 2] = get(ts)?;
    if n >= 1_000_000_000 || s as i64 <= -1 { return Err(22); }
    Ok(Some(arch::now_ns().saturating_add(s.saturating_mul(1_000_000_000)).saturating_add(n)))
}
fn poll(a: u64, n: u64, until: Option<u64>) -> Res {
    if n > cur().proc.limit(7) { return Err(22); }
    loop {
        let (mut hits, mut files) = (0, false);
        for i in 0..n {
            let (fd, ev): (i32, u16) = (get(a + i * 8)?, get(a + i * 8 + 4)?);
            let mut r = 0u16;
            if fd >= 0 {
                files = true;
                match file(fd as u64) {
                    Ok(o) => {
                        r = o.ready() as u16 & (ev & (wait::IN | wait::OUT | wait::NO_MORE) as u16 | (wait::ERROR | wait::HUNG_UP) as u16);
                    }
                    Err(_) => r = 0x20,
                }
            }
            put(a + i * 8 + 6, r)?;
            hits += (r != 0) as u64;
        }
        if hits > 0 || until.is_some_and(|u| arch::now_ns() >= u) { return Ok(hits); }
        if crate::driven::on() { for i in 0..n { if get::<u16>(a + i * 8 + 4)? & wait::IN as u16 != 0 && let Ok(o) = file(get::<i32>(a + i * 8)? as u64) { o.waited_for(); } } }
        if files { task::block()?; } else { task::doze(until.unwrap_or(u64::MAX))?; }
    }
}
fn epoll_wait(ep: u64, a: u64, max: u64, until: Option<u64>) -> Res {
    let o = file(ep)?;
    let What::Epoll(e) = &o.what else { return Err(22) };
    let max = max as u32 as u64;
    if max == 0 || max > i32::MAX as u64 / 12 { return Err(22); }
    if a.checked_add(max * 12).is_none_or(|e| e > mem::USER_TOP) { return Err(14); }
    let stops = cur().proc.stops.get();
    loop {
        let hits = e.look(max as usize);
        if !hits.is_empty() {
            for (h, to) in hits.iter().zip(user_mut(a, hits.len() * 12)?.chunks_mut(12)) { to[..4].copy_from_slice(&h.bits.to_le_bytes()); to[4..].copy_from_slice(&h.data.to_le_bytes()); }
            e.took(&hits);
            return Ok(hits.len() as u64);
        }
        // Unlike other calls that wait, this one ends when the program was stopped, as on Linux.
        if cur().proc.stops.get() != stops { return Err(4); }
        if until.is_some_and(|u| arch::now_ns() >= u) { return Ok(0); }
        if crate::driven::on() { e.waited_for(); }
        task::block()?;
    }
}
fn after_ms(ms: u64) -> Option<u64> { (ms as i32 >= 0).then(|| arch::now_ns() + ms as u32 as u64 * 1_000_000) }
/// A signal mask that holds while the program waits. `leave` puts the old one back.
fn mask_while_waiting(a: u64, size: u64) -> Result<(), i32> {
    if a == 0 { return Ok(()); }
    if size != 8 { return Err(22); }
    let (t, m) = (cur(), get(a)?);
    t.saved_mask.set(Some(t.mask.get()));
    t.mask.set(m);
    Ok(())
}
/// A new open file that has no name. In `flags`, 0o2000000 closes it on exec.
fn unnamed(what: What, path: &str, flags: u64) -> Res {
    add_fd(Open::new(what, path, 0, 2 | flags as u32 & fs::NONBLOCK), flags & 0o2000000 != 0, 0)
}
fn select(n: u64, sets: [u64; 3], until: Option<u64>) -> Res {
    if (n as i32) < 0 { return Err(22); }
    let n = (n as u32 as u64).min(cur().files().borrow().len().next_multiple_of(64) as u64);
    let words = n.div_ceil(64) as usize;
    let load = |a: u64| -> Result<Vec<u64>, i32> { (0..words).map(|i| if a == 0 { Ok(0) } else { get(a + i as u64 * 8) }).collect() };
    let want = [load(sets[0])?, load(sets[1])?];
    let files = want.iter().flatten().any(|w| *w != 0);
    loop {
        let mut out = [alloc::vec![0u64; words], alloc::vec![0u64; words]];
        let mut hits = 0;
        for fd in 0..n as usize {
            for k in 0..2 {
                if want[k][fd / 64] >> (fd % 64) & 1 == 0 { continue; }
                let o = file(fd as u64)?;
                if if k == 0 { o.readable() } else { o.writable() } { out[k][fd / 64] |= 1 << (fd % 64); hits += 1; }
            }
        }
        if hits > 0 || until.is_some_and(|u| arch::now_ns() >= u) {
            for i in 0..words { for k in 0..3 { if sets[k] != 0 { put(sets[k] + i as u64 * 8, if k < 2 { out[k][i] } else { 0 })?; } } }
            return Ok(hits);
        }
        if crate::driven::on() { for fd in 0..n as usize { if want[0][fd / 64] >> (fd % 64) & 1 != 0 && let Ok(o) = file(fd as u64) { o.waited_for(); } } }
        if files { task::block()?; } else { task::doze(until.unwrap_or(u64::MAX))?; }
    }
}

fn mmap(a: u64, len: u64, prot: u64, flags: u64, fd: u64, off: u64) -> Res {
    if len == 0 || off % 4096 != 0 { return Err(22); }
    if len > mem::USER_TOP { return Err(12); }
    let len = mem::up(len);
    let shared = flags & 1 != 0;
    // Shared memory without a file is a file without a name.
    let plain = || if shared { Back::Shared { node: Node::new(Kind::File(Data::Shared(Pages::new(len))), 0o600), off: 0, ro: false } } else { Back::Anon };
    let back = if flags & 0x20 != 0 { plain() } else {
        let o = file(fd)?;
        if o.flags.get() & 3 == 1 { return Err(13); }
        // Nobody would notice that a program changed a file through its memory, so files that are kept can't be shared for writing.
        let (ro, kept) = (o.flags.get() & 3 == 0, o.path.text != "memfd" && !crate::save::unsaved(&o.path.text));
        if shared && prot & 2 != 0 && (ro || kept) { return Err(if ro { 13 } else { 19 }); }
        match &o.what {
            // A file from the start-up disk that is only read can stay as it is.
            What::Node(n) if n.is_file() && shared && !(n.on_disk() && (ro || kept)) => {
                let sealed = n.seals().is_some_and(|s| s & (fs::WRITE | fs::LATER) != 0);
                if sealed && prot & 2 != 0 { return Err(1); }
                n.share()?;
                Back::Shared { node: n.clone(), off, ro: ro || kept || sealed }
            }
            What::Node(n) if n.is_file() => Back::File { node: n.clone(), off, len: n.len().saturating_sub(off).min(len) }, What::Dev(Dev::Zero) => plain(), _ => return Err(19) }
    };
    let sp = cur().space();
    let mut s = sp.borrow_mut();
    let fits = |at: u64| at % 4096 == 0 && at >= 0x10000 && at.checked_add(len).is_some_and(|e| e <= mem::USER_TOP);
    let at = if flags & 0x10 != 0 { if !fits(a) { return Err(22); } a }
        else if flags & 0x100000 != 0 { if !fits(a) { return Err(22); } if !s.is_free(a, a + len) { return Err(17); } a }
        else if a != 0 && fits(mem::down(a)) && s.is_free(mem::down(a), mem::down(a) + len) { mem::down(a) }
        else { s.gap(len).ok_or(12)? };
    // What takes the place of something isn't new.
    let written = if !shared && prot as u8 & W != 0 { len - s.private(at, at + len, true) } else { 0 };
    // Large runtimes set more aside than there is, and say so with 0x4000.
    if flags & 0x4000 == 0 { possible(if flags & 0x21 == 0x21 { len } else { written })?; }
    within(&s, len - s.within(at, at + len), written)?;
    s.add(at, at + len, prot as u8 & (R | W | X), back);
    if flags & 0x4000 != 0 { s.set_aside(at, at + len); }
    Ok(at)
}
/// More than all the memory there is, in one piece, can never be written.
fn possible(written: u64) -> Result<(), i32> { if written > mem::usage().1 { Err(12) } else { Ok(()) } }
/// Whether the program may have this much more memory, and this much more that is private and can be written.
fn more(s: &mem::Space, n: u64, written: u64) -> Result<(), i32> { possible(written)?; within(s, n, written) }
/// The program's own limits. The stack that `exec` set aside isn't counted.
fn within(s: &mem::Space, n: u64, written: u64) -> Result<(), i32> {
    let over = |n: u64, which: usize, there: &dyn Fn() -> u64| { let most = cur().proc.limit(which); n > 0 && most != u64::MAX && there().saturating_add(n) > most };
    if over(n, 9, &|| s.within(0, exec::STACK)) || over(written, 2, &|| s.private(0, exec::STACK, true)) { Err(12) } else { Ok(()) }
}
fn mremap(old: u64, olen: u64, nlen: u64, flags: u64) -> Res {
    if olen > mem::USER_TOP || nlen > mem::USER_TOP || old >= mem::USER_TOP { return Err(22); }
    let (olen, nlen) = (mem::up(olen), mem::up(nlen));
    if old % 4096 != 0 || nlen == 0 || old + olen > mem::USER_TOP { return Err(22); }
    let sp = cur().space();
    let mut s = sp.borrow_mut();
    let r = s.find(old).cloned().ok_or(14)?;
    if nlen <= olen { s.remove(old + nlen, old + olen); return Ok(old); }
    if !s.is_one(old, old + olen) { return Err(14); }
    // What stands `skip` bytes after the old start.
    let back = |skip: u64| Ok(match &r.back { Back::Anon => Back::Anon, Back::Shared { node, off, ro } => Back::Shared { node: node.clone(), off: off + old - r.start + skip, ro: *ro }, Back::File { .. } => return Err(22) });
    let rest = back(olen)?;
    more(&s, nlen - olen, if r.prot & W != 0 && !matches!(r.back, Back::Shared { .. }) { nlen - olen } else { 0 })?;
    if s.is_free(old + olen, old + nlen) && old + nlen < mem::USER_TOP { s.add(old + olen, old + nlen, r.prot, rest); return Ok(old); }
    if flags & 1 == 0 { return Err(12); }
    let at = s.gap(nlen).ok_or(12)?;
    s.add(at, at + nlen, r.prot, back(0)?);
    if matches!(r.back, Back::Shared { .. }) { s.remove(old, old + olen); return Ok(at); }
    drop(s);
    let copied = user(old, olen as usize).and_then(|from| { user_mut(at, olen as usize)?.copy_from_slice(from); Ok(()) });
    // One of the two places goes: the old one, or the new one when nothing could be copied to it.
    let gone = if copied.is_ok() { (old, old + olen) } else { (at, at + nlen) };
    sp.borrow_mut().remove(gone.0, gone.1);
    copied.map(|_| at)
}

const EVERYONE: u64 = 1 << 63;
/// What a futex is known by: its address in this program or, in shared memory, its place in the computer's.
fn futex_key(a: u64) -> u64 {
    let sp = cur().space();
    let s = sp.borrow();
    // From the file, not from the program's table: that may lack the page, and there may be no memory to put it there.
    let Some(mem::Region { start, back: Back::Shared { node, off, .. }, .. }) = s.find(a) else { return a };
    node.page((off + a - start) / 4096).flatten().map_or(a, |p| p + a % 4096 | EVERYONE)
}
pub fn futex_wake(a: u64, n: u32) -> u64 {
    // Higher up, a number could be taken for the name of somebody else's futex.
    if a >= mem::USER_TOP { return 0; }
    let (me, a) = (cur().space(), futex_key(a));
    let mut k = 0;
    for t in task::tasks().iter() { if k < n && t.futex.get() == a && (a & EVERYONE != 0 || Rc::ptr_eq(&t.space(), &me)) { t.futex.set(0); t.wake_at.set(0); k += 1; } }
    k as u64
}
fn futex(a: u64, op: u64, v: u32, ts: u64, a2: u64, how: u32) -> Res {
    if a >= mem::USER_TOP { return Err(14); }
    // One bit says that only this program waits there, another which clock counts. Only 9 knows that one.
    let op = op as u32 as u64 & !0x80;
    match if op & 0xFF == 9 { op & !0x100 } else { op } {
        0 | 9 => {
            if get::<u32>(a)? != v { return Err(11); }
            let until = if op & 0x7F == 9 && ts != 0 {
                let at = span(get(ts)?, 1_000_000_000)?;
                let now = if op & 0x100 != 0 { fs::unix_ns() } else { arch::now_ns() };
                Some(arch::now_ns().saturating_add(at.saturating_sub(now)))
            } else { deadline(ts)? };
            let t = cur();
            t.futex.set(futex_key(a));
            loop {
                if t.futex.get() == 0 { return Ok(0); }
                if until.is_some_and(|u| arch::now_ns() >= u) { t.futex.set(0); return Err(110); }
                if let Err(e) = task::doze(until.unwrap_or(u64::MAX)) { t.futex.set(0); return Err(e); }
            }
        }
        1 | 10 => Ok(futex_wake(a, v)),
        3 | 4 => { // wake some, wake the rest too: allowed, they just check again
            let _ = a2;
            Ok(futex_wake(a, u32::MAX))
        }
        5 => { // change the second number, wake for the first and, if the second was right before, for the second too
            if a2 % 4 != 0 { return Err(22); }
            let old: u32 = get(a2)?;
            // Two signed numbers of 12 bits. The first may name a bit instead, and any number may come there.
            let (with, than) = ((how << 8) as i32 >> 20, (how << 20) as i32 >> 20);
            let with = if how >> 31 != 0 { 1u32 << (with & 31) } else { with as u32 };
            let new = match how >> 28 & 7 { 0 => with, 1 => old.wrapping_add(with), 2 => old | with, 3 => old & !with, 4 => old ^ with, _ => return Err(38) };
            put(a2, new)?;
            let was = old as i32;
            let right = match how >> 24 & 15 { 0 => was == than, 1 => was != than, 2 => was < than, 3 => was <= than, 4 => was > than, 5 => was >= than, _ => return Err(38) };
            Ok(futex_wake(a, v) + if right { futex_wake(a2, ts as u32) } else { 0 })
        }
        _ => Err(38),
    }
}

/// Rooms that AXIOM has none of (46, 89). A yes to one of them would be believed. So would one to a number of a file for the child, and to the caller's parent as its parent.
const ROOMS: u64 = 0x2_0000 | 0x200_0000 | 0x400_0000 | 0x800_0000;
const USERS: u64 = 0x1000_0000;
const NUMBERS: u64 = 0x2000_0000;
const WIRES: u64 = 0x4000_0000;
/// Not from an empty root: with all rights in a new room one would get out of it again.
fn new_users(t: &task::Task) -> Result<Rc<Users>, i32> { let u = Users::within(&t.proc.users.borrow()); if t.eyes().void && u.as_ref().err() != Some(&28) { return Err(1); } u }
fn clone(f: &Frame, flags: u64, stack: u64, ptid: u64, ctid: u64, tls: u64) -> Res {
    let t = cur();
    if flags & (ROOMS | 0x1000 | 0x8000) != 0 { decline(&t.proc, 56); return Err(22); }
    // A thread has its program's handlers, and handlers mean nothing in other memory.
    if flags & 0x10800 == 0x10000 || flags & 0x900 == 0x800 { return Err(22); }
    // Whoever shares a program or a folder with somebody outside a user room would take what it may do in there out with it.
    if flags & USERS != 0 && flags & 0x1_0200 != 0 || flags & NUMBERS != 0 && flags & 0x1_0000 != 0 { return Err(22); }
    if flags & 0x80000 != 0 && tls >= mem::USER_TOP { return Err(1); }
    let mut nf = *f;
    nf.rax = 0;
    if stack != 0 { nf.rsp = stack; }
    let thread = flags & 0x10000 != 0;
    // Everything is asked before anything is made. What the kernel keeps for a program is its own memory, and when that is gone it stops.
    if !task::may_add(thread) { return Err(11); }
    let mut need = 2 * mem::heap_cost(task::STACK) + 2 * mem::heap_cost(signal::Waits::SIZE);
    if flags & 0x200 == 0 { need += t.base().cost(); }
    if flags & 0x400 == 0 { need += mem::heap_cost(t.files().borrow().len() * size_of::<Option<Fd>>()); }
    if !thread { need += mem::heap_cost(t.proc.cmdline.borrow().len()); }
    if flags & 0x100 == 0 { let s = t.space(); let s = s.borrow(); need += mem::heap_cost(s.regions.len() * size_of::<mem::Region>()); }
    if flags & USERS != 0 { need += mem::heap_cost(size_of::<Users>() + 16); }
    let own = &t.proc.room;
    // Its number 1 ended, and the caller is about to. No program gets here like that today: nothing above waits, and whoever was ended leaves before its next step. It stays for the
    // day on which something does: whoever began now would be in no list of those that end with number 1, and the room would never be told of.
    if own.over.get() { return Err(12); }
    task::tidy(own);
    need += own.grows().map(mem::heap_cost).sum::<u64>();
    if flags & NUMBERS != 0 { need += mem::heap_cost(size_of::<Numbers>() + 16) + mem::heap_cost(64); }
    if flags & WIRES != 0 { need += mem::heap_cost(size_of::<Wires>() + 16); }
    if mem::tight(need as usize) { return Err(12); }
    let users = if flags & USERS != 0 { Some(new_users(t)?) } else { None };
    // In a new user room the child has all rights, and its other rooms belong to that one.
    if flags & (NUMBERS | WIRES) != 0 && users.is_none() && !t.who().may(&t.proc.users.borrow(), rooms::ADMIN) { return Err(1); }
    let room = if flags & NUMBERS != 0 { Some(Numbers::within(own)?) } else { None };
    let space = if flags & 0x100 != 0 { t.space() } else { let s = t.space().borrow_mut().fork().ok_or(12)?; Rc::new(RefCell::new(s)) };
    let files = if flags & 0x400 != 0 { t.files() } else { Rc::new(RefCell::new(t.files().borrow().clone())) };
    let base = if flags & 0x200 != 0 { t.base() } else { t.base().copy() };
    let proc = if thread { t.proc.clone() } else { task::new_proc(t.proc.pid, Some(&t.proc), base.clone(), room) };
    let tid = if thread { task::number_in(own) } else { proc.pid };
    // Each of the two is told what it calls the child itself.
    let (named, itself) = (t.shown(tid), proc.room.shown(tid));
    // An address that isn't the program's is no reason to say no: by now there is a program. There is memory for it: `fork` stops at 24 MB, a page for
    // a program at 16.
    if flags & 0x100000 != 0 { let _ = put(ptid, named); }
    let n = task::add(tid, proc.clone(), space, files, base, nf);
    n.fs.set(if flags & 0x80000 != 0 { tls } else { t.fs.get() });
    n.gs.set(t.gs.get());
    n.mask.set(t.mask.get());
    (n.comm.set(t.comm.get()), n.keeps.set(t.keeps.get()), n.bound.set(t.bound.get()), n.rights.set(t.rights.get()));
    if let Some(u) = users { n.move_in(u); }
    *n.wires.borrow_mut() = if flags & WIRES != 0 { Wires::new() } else { t.wires() };
    *n.filters.borrow_mut() = t.filters.borrow().clone();
    if !thread { (proc.comm.set(t.comm.get()), proc.maker.set(t.tid)); }
    t.save_fx();
    n.fx().copy_from_slice(&t.fx()[..]);
    if flags & 0x200000 != 0 { n.clear_tid.set(ctid); }
    if flags & 0x1000000 != 0 {
        // Byte by byte, because it may cross into another page. An address that isn't the program's is skipped, as on Linux.
        for (i, b) in itself.to_le_bytes().into_iter().enumerate() { if let Some(p) = n.space().borrow_mut().poke(ctid.wrapping_add(i as u64)) { unsafe { *p = b } } }
    }
    drop(n);
    if flags & 0x4000 != 0 {
        proc.parent_waits.set(true);
        while proc.parent_waits.get() && !t.dying() { task::yield_now(true); }
    }
    Ok(named as u64)
}
/// A child with something to tell, and what: its status as `wait4` gives it. `pid` is -1 for any child, -group, or one child's number. In
/// `opts`, 1 doesn't wait, 2, 4 and 8 ask for stops, ends and going on, and 0x0100_0000 leaves it to be told again. `room` is asked before anything is forgotten.
fn child(pid: i32, opts: u64, room: impl Fn() -> Result<(), i32>) -> Result<Option<(Rc<task::Proc>, i32)>, i32> {
    let me = &cur().proc;
    // Whom it means outside its room is no child of its.
    let pid = match pid { -1 | 0 => pid, n if n > 0 => cur().meant(n).ok_or(10)?, n => -cur().meant(n.wrapping_neg()).ok_or(10)? };
    // Looked once more after a signal: it may be the one that tells of a child, and then the child is the answer.
    let mut waited = Ok(());
    loop {
        let kids: Vec<_> = task::procs().into_iter().filter(|p| p.ppid.get() == me.pid && match pid { -1 => true, 0 => p.pgid.get() == me.pgid.get(), n if n > 0 => p.pid == n, n => p.pgid.get() == -n }).collect();
        let (mut some, keep) = (false, opts & 0x0100_0000 != 0);
        for p in kids {
            if let Some(s) = p.told() {
                if opts & 4 == 0 { continue; }
                room()?;
                if !keep {
                    let ((t, m), (time, most)) = (me.kids.get(), p.whole());
                    me.kids.set((t + time, m.max(most)));
                    task::reap(p.pid);
                }
                return Ok(Some((p, s)));
            }
            some = true;
            let r = p.report.get();
            if r != 0 && opts & (if r == task::GOES_ON { 8 } else { 2 }) != 0 {
                room()?;
                if !keep { p.report.set(0); }
                return Ok(Some((p, r)));
            }
        }
        if !some { return Err(10); }
        if opts & 1 != 0 { return Ok(None); }
        waited?;
        let stops = me.stops.get();
        waited = task::block();
        // What came while it was stopped is for the next call.
        if me.stops.get() != stops { waited?; }
    }
}
fn wait4(pid: i32, status: u64, opts: u64, used: u64) -> Res {
    if opts as u32 & !0xE000_000B != 0 { return Err(22); }
    if pid == i32::MIN { return Err(3); }
    let Some((p, s)) = child(pid, opts & 11 | 4, || { mem::room(status, 4)?; mem::room(used, 144) })? else { return Ok(0) };
    if status != 0 { put(status, s)?; }
    if used != 0 { put(used, usage(p.whole()))?; }
    Ok(cur().shown(p.pid) as u64)
}
fn waitid(kind: u64, id: i32, info: u64, opts: u64, used: u64) -> Res {
    let which = || match kind as u32 { _ if opts as u32 & !0xE100_000F != 0 || opts & 14 == 0 => Err(22), 0 => Ok(-1), 1 if id > 0 => Ok(id), 2 if id == 0 => Ok(0), 2 if id > 1 => Ok(-id), _ => Err(22) };
    let r = which().and_then(|pid| child(pid, opts, || { mem::room(info, 28)?; mem::room(used, 144) }));
    if let Ok(Some((p, _))) = &r && used != 0 { put(used, usage(p.whole()))?; }
    if info != 0 {
        let [sig, how, pid, status] = match &r {
            Ok(Some((p, task::GOES_ON))) => [17, 6, cur().shown(p.pid), 18],
            Ok(Some((p, s))) => { let (how, n) = match (s & 127, s >> 8 & 255) { (0, n) => (1, n), (127, n) => (5, n), (n, _) => (2, n) }; [17, how, cur().shown(p.pid), n] }
            _ => [0; 4],
        };
        put(info, [sig, 0, how])?;
        put(info.wrapping_add(16), [pid, if matches!(r, Ok(Some(_))) { cur().proc.users.borrow().user() as i32 } else { 0 }, status])?;
    }
    r.map(|_| 0)
}
/// Time and memory as programs get told. Time in the kernel isn't measured apart.
fn usage((ns, most): (u64, u64)) -> [u64; 18] { let mut r = [0; 18]; (r[0], r[1], r[4]) = (ns / 1_000_000_000, ns / 1000 % 1_000_000, most >> 10); r }
fn do_exec(path: Way, av: u64, ev: u64, f: &mut Frame) -> Res {
    // `exec` asks the same, but by then all of it has been copied, and one long text can be in the list any number of times.
    let mut all = 0;
    let mut list = |mut a: u64| -> Result<Vec<Vec<u8>>, i32> {
        let mut v = Vec::new();
        if a == 0 { return Ok(v); }
        loop { let p: u64 = get(a)?; if p == 0 { return Ok(v); } let s = mem::cstr(p)?; all += s.len() + 9; if all > 2 << 20 || v.len() >= 20000 { return Err(7); } v.push(s); a += 8; }
    };
    let (args, vars) = (list(av)?, list(ev)?);
    exec::exec(path, args, vars, f).map(|_| f.rax).map_err(|e| e.0)
}
/// `flags`: 1 keeps what is at `to`, 2 swaps the two. What is inside what is decided by real paths: through a link, a
/// folder could end up in itself, where nobody finds it again.
fn rename(from: &Way, to: &Way, flags: u32) -> Res {
    if flags > 2 { return Err(22); }
    let ((fd, fnm, from), (td, tn, to)) = (from.place()?, to.place()?);
    let (from, to) = (from.text, to.text);
    if fs::is_pts(&fd) || fs::is_pts(&td) { return Err(1); }
    // What is in /proc is made anew at every look, so anything moved there would be gone.
    for p in [&from, &to] { if p == "/proc" { return Err(16); } if p.starts_with("/proc/") { return Err(18); } }
    // No path is looked up after this: that would make everything in /proc anew.
    let n = fd.get(&fnm).ok_or_else(|| fs::absent(&fnm))?;
    if fs::is_empty_root(&td) { return Err(13); }
    let old = td.get(&tn);
    if fs::is_pts(&n) || old.as_ref().is_some_and(fs::is_pts) { return Err(1); }
    if old.is_none() && fs::absent(&tn) == 36 { return Err(36); }
    if flags == 1 && old.is_some() { return Err(17); }
    if flags == 2 && old.is_none() { return Err(2); }
    if from == to || old.as_ref().is_some_and(|o| Rc::ptr_eq(o, &n)) { return Ok(0); }
    if to.starts_with(&format!("{from}/")) { return Err(if n.is_dir() { 22 } else { 20 }); }
    if from.starts_with(&format!("{to}/")) { return Err(if flags == 2 { 22 } else { 39 }); }
    if let (Some(old), 2) = (&old, flags) {
        (fd.take(&fnm), td.take(&tn));
        (fd.insert(&fnm, old.clone()), td.insert(&tn, n));
        return Ok(0);
    }
    if let Some(old) = &old {
        if old.is_dir() { if !n.is_dir() { return Err(21); } if !old.list().is_empty() { return Err(39); } } else if n.is_dir() { return Err(20); }
    }
    fd.take(&fnm);
    td.insert(&tn, n);
    Ok(0)
}
fn unlink(path: &Way, dir: bool) -> Res {
    let (d, name, real) = path.place()?;
    let n = d.get(&name).ok_or_else(|| fs::absent(&name))?;
    if dir && real.text == "/proc" { return Err(16); }
    // It would be there again at the next look.
    if real.text.starts_with("/proc/") && n.is_dir() == dir { return Err(1); }
    if fs::is_pts(&d) || fs::is_pts(&n) { return Err(1); }
    match (n.is_dir(), dir) { (true, false) => return Err(21), (false, true) => return Err(20), (true, true) if !n.list().is_empty() => return Err(39), _ => {} }
    d.take(&name);
    Ok(0)
}
/// A new file, named pipe or socket's name. Devices are the kernel's own.
fn mknod(p: &Way, mode: u32) -> Res {
    if p.resolve(false).is_ok() { return Err(17); }
    let kind = match mode & 0o170000 { 0 | 0o100000 => Kind::File(Data::Own(Vec::new())), 0o010000 => Kind::Fifo(Default::default()), 0o140000 => Kind::Sock(alloc::rc::Weak::new()), 0o020000 | 0o040000 | 0o060000 => return Err(1), _ => return Err(22) };
    p.create(Node::new(kind, mode & 0o777 & !cur().base().umask.get()))?;
    Ok(0)
}
fn mkdir(p: &Way, mode: u64) -> Res {
    if p.resolve(false).is_ok() { return Err(17); }
    let d = Node::dir();
    d.mode.set(mode as u32 & 0o777 & !cur().base().umask.get());
    p.create(d)?;
    Ok(0)
}
/// Nanoseconds from the seconds and smaller units a program gave; `unit` is how many of those make a second.
fn span([s, small]: [u64; 2], unit: u64) -> Result<u64, i32> {
    if s as i64 <= -1 || small >= unit { return Err(22); }
    Ok(s.saturating_mul(1_000_000_000).saturating_add(small * (1_000_000_000 / unit)))
}
/// Sets the program's alarm, `first` nanoseconds from now and then every `every`. Gives back what was left of the old one.
fn set_alarm(first: u64, every: u64) -> (u64, u64) {
    let (now, old) = (arch::now_ns(), alarm_left());
    cur().proc.alarm.set(if first == 0 { (0, 0) } else { (now.saturating_add(first), every) });
    old
}
fn alarm_left() -> (u64, u64) { let (at, every) = cur().proc.alarm.get(); (if at == 0 { 0 } else { at.saturating_sub(arch::now_ns()).max(1000) }, every) }
fn put_alarm(a: u64, (left, every): (u64, u64)) -> Result<(), i32> { let s = |n: u64| [n / 1_000_000_000, n % 1_000_000_000 / 1000]; put(a, [s(every), s(left)]) }
/// Makes a timer that sends a signal, and writes its number to `id_at`.
fn make_timer(clock: i32, how: u64, id_at: u64) -> Res {
    let p = &cur().proc;
    // The value, the signal and the kind, the thread. Without any of that it is an alarm.
    let how: Option<[u64; 8]> = if how == 0 { None } else { Some(get(how)?) };
    let used = match clock { 0 | 1 | 7 => false, 2 | -6 => true, 3..=6 | 11 | -2 => return Err(95), 8 | 9 => return Err(1), _ => return Err(22) };
    let id = p.timers.borrow().iter().position(|r| r.is_none()).unwrap_or(p.timers.borrow().len());
    if id >= signal::RINGS || mem::scarce(mem::heap_cost(signal::RINGS * size_of::<Option<Ring>>()) as usize) { return Err(11); }
    let (value, sig, kind, tid) = how.map_or((id as u64, 14, 0, 0), |w| (w[0], w[1] as i32, (w[1] >> 32) as i32, w[2] as i32));
    let to = match kind { 0 | 2 => To::Program, 1 => To::Nobody, 4 => { let tid = cur().meant(tid).ok_or(22)?; To::Thread(tid, Rc::downgrade(&task::thread(p, tid).ok_or(22)?)) }, _ => return Err(22) };
    if kind != 1 && !(1..=64).contains(&sig) { return Err(22); }
    put(id_at, id as i32)?;
    let mut all = p.timers.borrow_mut();
    if id == all.len() { all.push(None); }
    all[id] = Some(Ring { sig, value, to, used, timer: Timer::new(clock == 0), rung: Cell::new(false), rests: Cell::new(false), missed: Cell::new(0) });
    Ok(0)
}
fn sleep_until(until: u64, rem: u64) -> Res {
    while arch::now_ns() < until {
        if let Err(e) = task::doze(until) {
            if rem != 0 { let l = until.saturating_sub(arch::now_ns()); put(rem, [l / 1_000_000_000, l % 1_000_000_000])?; }
            return Err(e);
        }
    }
    Ok(0)
}
fn clock(id: u64) -> u64 { match id { 0 | 5 => fs::unix_ns(), 2 => cur().proc.used(), 3 => cur().used(), _ => arch::now_ns() } }
fn split_ns(n: u64) -> [u64; 2] { [n / 1_000_000_000, n % 1_000_000_000] }

/// The thread gets its own table of files.
fn own_files(t: &task::Task) -> Result<(), i32> {
    let s = t.files().borrow().len() * size_of::<Option<Fd>>();
    if mem::tight(mem::heap_cost(s) as usize) { return Err(12); }
    t.unshare_files(false);
    Ok(())
}
/// Whether it is asked with something that nobody knows, or that AXIOM would leave undone. Linux refuses the first too, and filters are written for that:
/// one that forbids a call with exactly these bits lets the same with a strange one more go by.
fn strange(n: u64, a: &[u64; 6]) -> bool {
    let (which, known) = match n {
        26 => (2, 7), 260 => (4, 0x1100), 262 | 332 => (if n == 262 { 3 } else { 2 }, 0x7900), 263 => (2, 0x200), 265 => (4, 0x1400), 292 => (2, 0o2000000), 293 => (1, 0o2004000), 322 => (4, 0x1100), 436 => (2, 6),
        // Of these, the whole number counts.
        10 => return a[2] & !(15 | 1 << 24) != 0,
        25 => return a[3] & !1 != 0,
        // 11 and 19 take back 10 and 18, which nobody has got. To say yes to what programs trust in, such as that a child finds nothing there (18), and not do it, would be worse than a no.
        28 => return !matches!(a[2] as u32, 0..=4 | 8 | 11..=17 | 19..=21),
        _ => return false,
    };
    let b = a[which] as u32;
    b & !known != 0 || match n { 26 => b & 5 == 5, 332 => b & 0x6000 == 0x6000 || a[3] as u32 >> 31 != 0, 436 => a[0] as u32 > a[1] as u32, _ => false }
}
/// The program that the current one means by this number. One outside its room isn't there.
fn named(n: i32) -> Result<Rc<task::Proc>, i32> { cur().meant(n).and_then(task::proc).ok_or(3) }
/// The same for a thread, of any program. 0 is the caller.
fn thread(n: i32) -> Result<(), i32> { let t = cur(); if n == 0 { return Ok(()); } let n = t.meant(n).ok_or(3)?; if task::tasks().iter().any(|q| q.tid == n && !q.over()) { Ok(()) } else { Err(3) } }
/// What isn't for programs in rooms, whatever they were in before. A user room keeps from the computer itself: from turning it off, its settings and what its kernel says.
/// In an empty root, a process room and a network room none of AXIOM's own calls is left but the one for the clock: windows, message boxes and the clipboard are no files, so nothing else would stop them.
fn walled(t: &task::Task, n: u64) -> bool { matches!(n, 103 | 0xA006 | 0xA00E) && t.proc.users.borrow().up.is_some() || (0xA000..0xB000).contains(&n) && n != 0xA00A && (t.base().void.get() || t.proc.room.up.is_some() || !t.wires().is_out()) }
fn call(n: u64, a: [u64; 6], f: &mut Frame) -> Res {
    let t = cur();
    if walled(t, n) { return Err(1); }
    let p = &t.proc;
    if strange(n, &a) { return Err(22); }
    let cwd = AT_CWD as u64;
    let at = |d: u64, x: u64| -> Result<Way, i32> { path_at(d, &path(x)?) };
    Ok(match n {
        0 => read(&file(a[0])?, None, a[1], a[2])?,
        1 => { let o = file(a[0])?; if matches!(o.what, What::Sock(_)) { return Ok(sock::send(&o, &sock::Source::Program(&[(a[1], a[2] as usize)]), None, Vec::new(), 0)? as u64); } o.write(None, user(a[1], a[2].min(1 << 30) as usize)?)? as u64 }
        2 => { room_for(1)?; open(&at(cwd, a[0])?, a[1] as u32, a[2] as u32)? }
        257 => { room_for(1)?; open(&at(a[0], a[1])?, a[2] as u32, a[3] as u32)? }
        85 => { room_for(1)?; open(&at(cwd, a[0])?, 0o1101, a[1] as u32)? }
        3 => close(a[0])?,
        436 => {
            // First a table of its own (2): what is closed then is still open for the other threads.
            if a[2] & 2 != 0 { own_files(t)?; }
            let fs = t.files();
            let mut gone = Vec::new();
            for (_, s) in fs.borrow_mut().iter_mut().enumerate().filter(|(i, _)| (a[0] as u32..=a[1] as u32).contains(&(*i as u32))) { if a[2] & 4 == 0 { gone.extend(s.take()); } else if let Some(s) = s { s.cloexec = true; } }
            shut(gone);
            0
        }
        4 => put_stat(a[1], meta_at(cwd, a[0], 0)?)?,
        5 => put_stat(a[1], meta_open(&file(a[0])?))?,
        6 => put_stat(a[1], meta_at(cwd, a[0], 0x100)?)?,
        262 => put_stat(a[2], meta_at(a[0], a[1], a[3])?)?,
        332 => {
            let m = meta_at(a[0], a[1], a[2])?;
            let mut s = [0u32; 64];
            (s[0], s[1], s[4], s[5], s[6], s[7]) = (0x7FF, 4096, m.links, p.users.borrow().user(), p.users.borrow().group(), m.mode);
            (s[8], s[10], s[11], s[12]) = (m.ino as u32, m.size as u32, (m.size >> 32) as u32, m.size.div_ceil(512) as u32);
            for (i, t) in [(16, m.mtime), (20, m.mtime), (24, m.ctime), (28, m.mtime)] { let [secs, ns] = split_ns(t); (s[i], s[i + 1], s[i + 2]) = (secs as u32, (secs >> 32) as u32, ns as u32); }
            (s[32], s[33], s[35]) = ((m.rdev >> 8) as u32, (m.rdev & 0xFF) as u32, 1);
            put(a[4], s)?;
            0
        }
        7 => poll(a[0], a[1], after_ms(a[2]))?,
        271 => { let d = deadline(a[2])?; if a[3] != 0 { t.saved_mask.set(Some(t.mask.get())); t.mask.set(get(a[3])?); } poll(a[0], a[1], d)? }
        23 => { let d = if a[4] == 0 { None } else { let [s, u]: [i64; 2] = get(a[4])?; Some(arch::now_ns().saturating_add(span([s.wrapping_add(u / 1_000_000) as u64, (u % 1_000_000) as u64], 1_000_000)?)) }; select(a[0], [a[1], a[2], a[3]], d)? }
        270 => {
            let d = deadline(a[4])?;
            if a[5] != 0 { let m: u64 = get(a[5])?; if m != 0 { t.saved_mask.set(Some(t.mask.get())); t.mask.set(get(m)?); } }
            select(a[0], [a[1], a[2], a[3]], d)?
        }
        8 => {
            let o = file(a[0])?;
            let What::Node(nd) = &o.what else { return if matches!(o.what, What::Dev(_)) { Ok(0) } else { Err(29) } };
            let base = match a[2] { 0 => 0, 1 => o.off.get() as i64, 2 => nd.len() as i64, _ => return Err(22) };
            let v = base.checked_add(a[1] as i64).filter(|v| *v >= 0).ok_or(22)?;
            o.off.set(v as u64);
            v as u64
        }
        9 => mmap(a[0], a[1], a[2], a[3], a[4], a[5])?,
        10 => {
            if a[0] % 4096 != 0 { return Err(22); }
            let (sp, end, prot) = (t.space(), a[0].saturating_add(mem::up(a[1])).min(mem::USER_TOP), a[2] as u8 & 7);
            let mut s = sp.borrow_mut();
            // Down to where the stack begins (1 << 24). Nothing else grows that way here.
            let from = if a[2] & 1 << 24 == 0 { a[0] } else { s.find(a[0]).filter(|r| r.end == mem::USER_TOP).ok_or(22)?.start };
            // What was only reserved, or only read, counts from now on. The stack never does.
            if prot & W != 0 { let end = end.min(exec::STACK); possible(s.unasked(from, end))?; within(&s, 0, s.private(from, end, false))?; }
            s.protect(from, end, prot)?;
            0
        }
        11 => { if a[0] % 4096 != 0 || a[1] == 0 { return Err(22); } let e = a[0].checked_add(mem::up(a[1])).filter(|e| *e <= mem::USER_TOP).ok_or(22)?; t.space().borrow_mut().remove(a[0], e); 0 }
        12 => {
            let sp = t.space();
            let mut s = sp.borrow_mut();
            let (cur, want) = (s.brk, a[0]);
            if want >= s.brk0 && want < s.brk0 + (16 << 30) && want <= exec::STACK {
                let (o, n) = (mem::up(cur), mem::up(want));
                if n > o { if !s.is_free(o, n) || more(&s, n - o, n - o).is_err() { return Ok(cur); } s.add(o, n, R | W, Back::Anon); } else if n < o { s.remove(n, o); }
                s.brk = want;
            }
            s.brk
        }
        13 => {
            if a[0] == 0 || a[0] > 64 { return Err(22); }
            let old = p.actions.borrow()[a[0] as usize];
            if a[2] != 0 { put(a[2], [old.handler, old.flags, old.restorer, old.mask])?; }
            if a[1] != 0 {
                if a[0] == 9 || a[0] == 19 { return Err(22); }
                let [handler, flags, restorer, mask]: [u64; 4] = get(a[1])?;
                p.actions.borrow_mut()[a[0] as usize] = Action { handler, flags, restorer, mask };
                // What waits goes too, also where it is blocked.
                if task::unheard(a[0] as usize, handler) { p.forget_all(a[0] as i32); } else if a[0] == 18 { p.wake_timers(); }
            }
            0
        }
        14 => {
            let old = t.mask.get();
            mem::room(a[2], 8)?;
            if a[1] != 0 { let s: u64 = get(a[1])?; t.mask.set(match a[0] { 0 => old | s, 1 => old & !s, 2 => s, _ => return Err(22) }); }
            if a[2] != 0 { put(a[2], old)?; }
            0
        }
        15 => sigreturn(f)?,
        16 => ioctl(&file(a[0])?, a[1] & 0xFFFF_FFFF, a[2])?,
        17 => read(&file(a[0])?, Some(a[3]), a[1], a[2])?,
        18 if (a[3] as i64) < 0 => return Err(22),
        18 => { let o = file(a[0])?; if matches!(o.what, What::Sock(_)) { return Err(29); } o.write(Some(a[3]), user(a[1], a[2] as usize)?)? as u64 }
        19 => {
            let o = file(a[0])?;
            let (mut tot, v) = (0, iovec(a[1], a[2])?);
            if matches!(o.what, What::Sock(_)) { return Ok(sock::recv(&o, &v, 0, &|| Ok(()))?.n as u64); }
            // Many parts are one read: they share what one may give, and the others have their turns here too.
            let (random, mut turn) = (matches!(o.what, What::Dev(fs::Dev::Random)), 0);
            for (b, l) in v {
                let l = if random { l.min(fs::RANDOM_MOST - tot as usize) } else { l };
                if l == 0 { continue; }
                if tot > 0 && !o.readable() { break; }
                if random && tot - turn >= 1 << 20 { if task::give_way().is_err() { break; } turn = tot; }
                // What the parts before it got is out of the pipe by now.
                let r = match read(&o, None, b, l as u64) { Err(_) if tot > 0 => break, r => r? };
                tot += r;
                if r < l as u64 { break; }
            }
            tot
        }
        20 => writev(&file(a[0])?, a[1], a[2])?,
        21 => may(cwd, a[0], a[1], 0)?,
        269 => may(a[0], a[1], a[2], 0)?,
        439 => may(a[0], a[1], a[2], a[3])?,
        22 | 293 => {
            let fl = if n == 293 { a[1] as u32 } else { 0 };
            room_for(2)?;
            let (r, w) = fs::pipe(fl)?;
            let c = fl & 0o2000000 != 0;
            let first = add_fd(r, c, 0)?;
            let r = add_fd(w, c, 0).and_then(|second| put(a[0], [first as u32, second as u32]).inspect_err(|_| { let _ = close(second); }));
            if let Err(e) = r { close(first)?; return Err(e); }
            0
        }
        24 => { task::yield_now(false); 0 }
        25 => mremap(a[0], a[1], a[2], a[3])?,
        // Bytes of a shared file are in the file at once. Asked to wait until they are on the disk (4), nothing does.
        26 | 28 => { if n == 26 && a[2] & 4 != 0 { pretend(p, n); } if n == 28 && a[2] as u32 == 4 { let e = a[0].saturating_add(mem::up(a[1])).min(mem::USER_TOP); t.space().borrow_mut().discard(mem::down(a[0]), e); } 0 }
        32 => add_fd(file(a[0])?, false, 0)?,
        33 | 292 => {
            let o = file(a[0])?;
            if a[0] == a[1] { return if n == 33 { Ok(a[1]) } else { Err(22) }; }
            if a[1] >= p.limit(7) { return Err(9); }
            let fs = t.files();
            let mut v = fs.borrow_mut();
            let i = a[1] as usize;
            reach(&mut v, i)?;
            let old = v[i].replace(Fd { file: o, cloexec: n == 292 && a[2] & 0o2000000 != 0 });
            drop(v);
            shut(old);
            a[1]
        }
        34 => { while task::doze(u64::MAX).is_ok() {} return Err(4) }
        // Special rights, such as raw packets. Outside of user rooms no program has any, and none can be had.
        125 | 126 => {
            let halves = match get::<u32>(a[0])? { 0x1998_0330 => 1, 0x2007_1026 | 0x2008_0522 => 2, _ => { put(a[0], 0x2008_0522u32)?; return if a[1] == 0 && n == 125 { Ok(0) } else { Err(22) } } };
            let whose = get::<i32>(a[0].wrapping_add(4))?;
            let place = |i: u64, k: u64| a[1].wrapping_add(i * 12 + k * 4);
            if n == 125 {
                if whose < 0 { return Err(22); }
                let r = if whose == 0 { t.rights.get() } else { let whose = t.meant(whose).ok_or(3)?; task::tasks().iter().find(|q| q.tid == whose && !q.over()).ok_or(3)?.rights.get() };
                if a[1] != 0 { for i in 0..halves { for (k, v) in [r.now, r.has, r.heirs].into_iter().enumerate() { put(place(i, k as u64), (v >> (32 * i)) as u32)?; } } }
            } else {
                if whose != 0 && t.meant(whose) != Some(t.tid) { return Err(1); }
                let mut w = [0u64; 3];
                for i in 0..halves { for (k, w) in w.iter_mut().enumerate() { *w |= (get::<u32>(place(i, k as u64))? as u64) << (32 * i); } }
                t.rights.set(t.rights.get().set(Rights { has: w[1], now: w[0], heirs: w[2] })?);
            }
            0
        }
        // The kernel's log. Lengths are 32 bits wide, as on Linux.
        103 => match a[0] as i32 {
            2..=4 => {
                if a[1] == 0 || (a[2] as i32) < 0 { return Err(22); }
                let out = user_mut(a[1], (a[2] as i32 as usize).min(crate::tty::kept()))?;
                crate::tty::last(out);
                out.len() as u64
            }
            10 => crate::tty::RING_SIZE as u64,
            0 | 1 | 5..=9 => 0,
            _ => return Err(22),
        },
        130 => { t.saved_mask.set(Some(t.mask.get())); t.mask.set(get(a[0])?); while task::doze(u64::MAX).is_ok() {} return Err(4) }
        35 => { let d = deadline(a[0])?.ok_or(14)?; sleep_until(d, a[1])? }
        230 => {
            let v = span(get(a[2])?, 1_000_000_000)?;
            let until = arch::now_ns().saturating_add(if a[1] & 1 != 0 { v.saturating_sub(clock(a[0])) } else { v });
            sleep_until(until, if a[1] & 1 != 0 { 0 } else { a[3] })?
        }
        // The seconds left on the old alarm go to the nearest one, but only "no alarm" is 0.
        37 => { let (left, _) = set_alarm(a[0] as u32 as u64 * 1_000_000_000, 0); if left == 0 { 0 } else { ((left + 500_000_000) / 1_000_000_000).max(1) } }
        36 | 38 if a[0] != 0 => return Err(22),
        36 => { put_alarm(a[1], alarm_left())?; 0 }
        38 => {
            let [every, first]: [[u64; 2]; 2] = if a[1] == 0 { [[0; 2]; 2] } else { get(a[1])? };
            let (every, first) = (span(every, 1_000_000)?, span(first, 1_000_000)?);
            if a[2] != 0 { put_alarm(a[2], alarm_left())?; }
            set_alarm(first, every);
            0
        }
        39 => t.shown(p.pid) as u64,
        186 => t.shown(t.tid) as u64,
        // 0 also when it lies outside the room.
        110 => t.shown(p.ppid.get()) as u64,
        56 => clone(f, a[0], a[1], a[2], a[3], a[4])?,
        57 => clone(f, 17, 0, 0, 0, 0)?,
        58 => clone(f, 0x4111, 0, 0, 0, 0)?,
        59 => do_exec(at(cwd, a[0])?, a[1], a[2], f)?,
        322 => {
            let named = path(a[1])?;
            // Without a name it is the open file itself. It is found again by where it was: one that has no name any more, or whose name another has by now, is 2.
            let from = if named.is_empty() && a[4] & 0x1000 != 0 {
                let o = file(a[0])?;
                let way = Way { at: o.path.clone(), eyes: t.eyes() };
                if !matches!(&o.what, What::Node(n) if Rc::ptr_eq(n, &way.lookup()?)) { return Err(2); }
                way
            } else { path_at(a[0], &named)? };
            if a[4] & 0x100 != 0 && matches!(*from.resolve(false)?.0.kind.borrow(), Kind::Link(_)) { return Err(40); }
            do_exec(from, a[2], a[3], f)?
        }
        60 => { task::exit_one((a[0] as i32 & 0xFF) << 8); 0 }
        231 => { task::exit_all((a[0] as i32 & 0xFF) << 8); 0 }
        61 => wait4(a[0] as i32, a[1], a[2], a[3])?,
        247 => waitid(a[0], a[1] as i32, a[2], a[3], a[4])?,
        62 => {
            let (id, sig) = (a[0] as i32, a[1] as i32);
            if !(0..=64).contains(&sig) { return Err(22); }
            let me = Told::by(0, p.pid);
            match id {
                i if i > 0 => { let q = named(i)?; if !task::spared(&q, sig) { task::signal_proc(&q, sig, me) } }
                0 => if !task::signal_own(p.pgid.get(), sig, me) { return Err(3); },
                // Everybody it can see, but for number 1 of its room.
                -1 => {
                    let to: Vec<_> = task::procs().into_iter().filter(|q| q.pid != p.pid && p.room.first() != Some(q.pid) && p.room.holds(&q.room)).collect();
                    if to.is_empty() { return Err(3); }
                    for q in to { task::signal_proc(&q, sig, me); }
                }
                i => if !task::signal_own(t.meant(i.wrapping_neg()).ok_or(3)?, sig, me) { return Err(3); },
            }
            0
        }
        200 | 234 => {
            // Only a thread of the program that is named: a filter lets a program do this with its own number, and nobody else's threads.
            let (of, id, sig) = if n == 200 { (None, a[0] as i32, a[1]) } else { (Some(a[0] as i32), a[1] as i32, a[2] as u32 as u64) };
            if id <= 0 || of.is_some_and(|p| p <= 0) { return Err(22); }
            let id = t.meant(id).ok_or(3)?;
            let q = task::tasks().iter().find(|q| q.tid == id && of.is_none_or(|p| t.meant(p) == Some(q.proc.pid))).ok_or(3)?;
            if sig > 64 { return Err(22); }
            if sig > 0 && !task::spared(&q.proc, sig as i32) { q.raise(sig as i32, Told::by(-6, p.pid)); }
            0
        }
        // The same with the sender's own words about it. Only to itself may a thread say what AXIOM and `kill` say.
        129 | 297 => {
            let (sig, from) = if n == 129 { (a[1] as i32, a[2]) } else { (a[2] as i32, a[3]) };
            let w: [u64; 16] = get(from)?;
            let told = Told { code: w[1] as i32, error: (w[0] >> 32) as i32, at: w[2], more: w[3], by: 0 };
            let to = if n == 129 { a[0] } else { a[1] } as i32;
            if n == 297 && (a[0] as i32 <= 0 || to <= 0) { return Err(22); }
            if (told.code >= 0 || told.code == -6) && t.meant(to) != Some(t.tid) { return Err(1); }
            let q = named(if n == 129 { to } else { a[0] as i32 })?;
            // Its own number and user are told as whoever hears it calls them, as with `kill`, and one that is out of sight there has none. Other words are its own (-2 and -5 mean none by them).
            let own = told.at == t.shown(p.pid) as u32 as u64 | (p.users.borrow().user() as u64) << 32;
            let told = if !matches!(told.code, -2 | -5) && (own || q.room.shown(p.pid) == 0) { Told { by: p.pid, ..told } } else { told };
            let one = if n == 297 { Some(task::thread(&q, t.meant(to).ok_or(3)?).ok_or(3)?) } else { None };
            if !(0..=64).contains(&sig) { return Err(22); }
            if sig > 0 && !task::spared(&q, sig) { match one { Some(t) => t.raise(sig, told), None => task::signal_proc(&q, sig, told) } }
            0
        }
        // The waiting signals that are blocked. As many bytes as asked for, up to all.
        127 => {
            if a[1] > 8 { return Err(22); }
            user_mut(a[0], a[1] as usize)?.copy_from_slice(&t.waiting(t.mask.get()).to_le_bytes()[..a[1] as usize]);
            0
        }
        128 => {
            if a[3] != 8 { return Err(22); }
            let which = get::<u64>(a[0])? & !(signal::bit(9) | signal::bit(19));
            let until = deadline(a[2])?;
            // Not `doze`: that one doesn't wake for a signal that is blocked. Looked once more after an interruption, which may be the answer.
            let mut waited = Ok(());
            loop {
                if t.waiting(which) != 0 { mem::room(a[1], 128)?; }
                if let Some((sig, told)) = t.take(which) { if a[1] != 0 { put(a[1], heard(told).record(sig))?; } break sig as u64; }
                waited?;
                if until.is_some_and(|u| arch::now_ns() >= u) { return Err(11); }
                waited = task::block();
            }
        }
        222 => make_timer(a[0] as i32, a[1], a[2])?,
        223..=226 => {
            let id = a[0] as u32 as usize;
            let new: Option<[[u64; 2]; 2]> = if n == 223 { if a[2] == 0 { return Err(22); } Some(get(a[2])?) } else { None };
            let all = p.timers.borrow();
            let r = all.get(id).and_then(|r| r.as_ref()).ok_or(22)?;
            let now = r.now(p.used());
            // One that is off has no gap here, unlike a file that is a timer.
            let (every, left) = if r.timer.at() == 0 { (0, 0) } else { r.timer.left(now) };
            let old = [split_ns(every), split_ns(left)];
            match n {
                223 => {
                    let [every, first] = new.unwrap();
                    let (every, first) = (span(every, 1_000_000_000)?, span(first, 1_000_000_000)?);
                    mem::room(a[3], 32)?;
                    p.recall(r);
                    r.missed.set(0);
                    r.rests.set(false);
                    r.timer.set(first, every, a[1] & 1 != 0, now);
                    p.plan();
                    if a[3] != 0 { put(a[3], old)?; }
                    0
                }
                224 => { put(a[1], old)?; 0 }
                225 => r.missed.get() as u64,
                _ => { p.recall(r); drop(all); p.timers.borrow_mut()[id] = None; p.plan(); 0 }
            }
        }
        63 => {
            let mut u = [0u8; 390];
            for (i, s) in ["Linux", "axiom", "6.1.0-axiom", "AXIOM OS 0.1", "x86_64", "(none)"].iter().enumerate() { u[i * 65..i * 65 + s.len()].copy_from_slice(s.as_bytes()); }
            put(a[0], u)?;
            0
        }
        72 => {
            let o = file(a[0])?;
            let (fs, i) = (t.files(), a[0] as u32 as usize); // the same narrowing as `file`
            match a[1] {
                0 | 1030 if a[2] as u32 as u64 >= p.limit(7) => return Err(22),
                0 | 1030 => add_fd(o, a[1] == 1030, a[2] as usize)?,
                1 => fs.borrow()[i].as_ref().unwrap().cloexec as u64,
                2 => { fs.borrow_mut()[i].as_mut().unwrap().cloexec = a[2] & 1 != 0; 0 }
                3 => o.flags.get() as u64,
                4 => { let k = fs::NONBLOCK | fs::APPEND; o.flags.set(o.flags.get() & !k | a[2] as u32 & k); 0 }
                1033 => {
                    let new = a[2] as u32;
                    if o.flags.get() & 3 == 0 { return Err(1); }
                    let What::Node(nd) = &o.what else { return Err(22) };
                    if new & !0x3F != 0 { return Err(22); }
                    if nd.seals().ok_or(22)? & fs::SEAL != 0 { return Err(1); }
                    let new = nd.implied(new);
                    if new & fs::WRITE != 0 && task::procs().iter().any(|p| p.space.borrow().as_ref().is_some_and(|s| s.borrow().writes(nd))) { return Err(16); }
                    nd.seal(new);
                    0
                }
                1034 => { let What::Node(nd) = &o.what else { return Err(22) }; nd.seals().ok_or(22)? as u64 }
                5..=7 | 36..=38 => range_lock(a[0], &o, a[1], a[2])?,
                1031 | 1032 => 65536,
                _ => return Err(22),
            }
        }
        74 | 75 | 306 => { let o = file(a[0])?; crate::save::now()?; if let What::Node(n) = &o.what && !crate::save::kept(n) { return Err(5); } 0 }
        162 => { let _ = crate::save::now(); 0 }
        // A lock on the whole file belongs to the open file. On what isn't a file it does nothing, and says yes.
        73 => {
            let (o, how) = (file(a[0])?, a[1] as u32);
            if !matches!(how & !4, 1 | 2 | 8) { return Err(22); }
            let What::Node(nd) = &o.what else { pretend(p, n); return Ok(0) };
            let me = Rc::as_ptr(&o) as usize;
            if how & 8 != 0 { nd.locks(|l| l.unlock(me)); return Ok(0); }
            while !nd.locks(|l| l.whole(me, how & 2 != 0)) { if how & 4 != 0 { return Err(11); } task::block()?; }
            0
        }
        157 => ask(t, &a)?,
        221 | 141 | 140 | 115 | 273 => { pretend(p, n); 0 }
        203 => { thread(a[0] as i32)?; pretend(p, n); 0 }
        // Who the program is. There is one user, so doing nothing is right, but in a user room only for the number it has there.
        105 | 106 | 113 | 114 | 117 | 119 => {
            let (u, group) = (p.users.borrow(), matches!(n, 106 | 114 | 119));
            let many = match n { 105 | 106 => 1, 113 | 114 => 2, _ => 3 };
            // Only where there are several, -1 leaves one alone.
            if a[..many].iter().any(|v| !(u.takes(group, *v as u32) || many > 1 && *v as u32 == u32::MAX)) { return Err(22); }
            0
        }
        116 => {
            let u = p.users.borrow();
            if u.up.is_some() && !(u.sets_groups() && t.who().may(&u, 6)) { return Err(1); }
            0
        }
        76 | 77 if (a[1] as i64) < 0 => return Err(22),
        76 => { let (nd, real) = at(cwd, a[0])?.resolve(true)?; if real.text.starts_with("/proc/") && !nd.is_dir() { return Err(13); } resize(&nd, a[1])?; 0 }
        77 => { let o = file(a[0])?; let What::Node(nd) = &o.what else { return Err(22) }; if o.flags.get() & 3 == 0 { return Err(22); } resize(nd, a[1])?; 0 }
        285 => {
            let (o, mode, off, len) = (file(a[0])?, a[1] as u32, a[2] as i64, a[3] as i64);
            if off < 0 || len <= 0 { return Err(22); }
            if !matches!(mode, 0 | 1 | 3 | 0x10 | 0x11) { return Err(95); }
            if o.flags.get() & 3 == 0 { return Err(9); }
            let What::Node(nd) = &o.what else { return Err(if matches!(o.what, What::Dev(_) | What::Tty(_) | What::Master(_)) { 19 } else { 29 }) };
            let end = off.checked_add(len).ok_or(27)? as u64;
            // What a seal forbids is asked first of all, or a part would be done.
            if mode > 1 { nd.unsealed(fs::WRITE | fs::LATER)?; }
            if mode != 3 && end > nd.len() { nd.unsealed(fs::GROW)?; }
            // Longer first: when there is no room for that, nothing has changed.
            if mode & 1 == 0 && end > nd.len() { resize(nd, end)?; }
            // Mode 1 asks to set room aside, and AXIOM has none to set aside. The rest clear.
            if mode > 1 { nd.zero(off as u64, end)?; }
            0
        }
        217 => getdents(&file(a[0])?, a[1], a[2] as usize)?,
        79 => { let c = name::raw(&t.base().cwd.borrow().shown(t.eyes().void)); if a[1] <= c.len() as u64 { return Err(34); } let m = user_mut(a[0], c.len() + 1)?; m[..c.len()].copy_from_slice(&c); m[c.len()] = 0; c.len() as u64 + 1 }
        // Only into an empty root (46): a folder of its own for each program is 89, stage 2. The way in is the one that browsers take. There is none out.
        161 => {
            let (nd, real) = at(cwd, a[0])?.resolve(true)?;
            if !nd.is_dir() { return Err(20); }
            if t.rights.get().now >> 18 & 1 == 0 || real.void || real.text != format!("/proc/{}/fdinfo", p.pid) { return Err(1); }
            t.base().void.set(true);
            0
        }
        80 => { let (nd, real) = at(cwd, a[0])?.resolve(true)?; if !nd.is_dir() { return Err(20); } *t.base().cwd.borrow_mut() = real; 0 }
        81 => { let o = file(a[0])?; if !matches!(&o.what, What::Node(n) if n.is_dir()) { return Err(20); } *t.base().cwd.borrow_mut() = o.path.clone(); 0 }
        82 => rename(&at(cwd, a[0])?, &at(cwd, a[1])?, 0)?,
        264 | 316 => rename(&at(a[0], a[1])?, &at(a[2], a[3])?, if n == 316 { a[4] as u32 } else { 0 })?,
        83 => mkdir(&at(cwd, a[0])?, a[1])?,
        258 => mkdir(&at(a[0], a[1])?, a[2])?,
        133 => mknod(&at(cwd, a[0])?, a[1] as u32)?,
        259 => mknod(&at(a[0], a[1])?, a[2] as u32)?,
        84 => unlink(&at(cwd, a[0])?, true)?,
        87 => unlink(&at(cwd, a[0])?, false)?,
        263 => unlink(&at(a[0], a[1])?, a[2] & 0x200 != 0)?,
        86 | 265 => {
            let (x, y) = if n == 86 { (at(cwd, a[0])?, at(cwd, a[1])?) } else { (at(a[0], a[1])?, at(a[2], a[3])?) };
            let (nd, real) = x.resolve(n == 265 && a[4] & 0x400 != 0)?;
            if y.resolve(false).is_ok() { return Err(17); }
            if nd.is_dir() || matches!(*nd.kind.borrow(), Kind::Dev(Dev::Pts(_))) { return Err(1); }
            // What is there is made anew at every look, and says who may write it by whose room it is.
            if real.text.starts_with("/proc/") { return Err(18); }
            y.create(nd)?; 0
        }
        88 | 266 => {
            let (to, l) = if n == 88 { (path(a[0])?, at(cwd, a[1])?) } else { (path(a[0])?, at(a[1], a[2])?) };
            if l.resolve(false).is_ok() { return Err(17); }
            l.create(Node::new(Kind::Link(to), 0o777))?; 0
        }
        89 | 267 => {
            let (pa, b, l) = if n == 89 { (at(cwd, a[0])?, a[1], a[2]) } else { (at(a[0], a[1])?, a[2], a[3]) };
            let nd = pa.resolve(false)?.0;
            let (Kind::Link(s) | Kind::Leads(s, _)) = &*nd.kind.borrow() else { return Err(22) };
            let s = name::raw(s);
            let k = s.len().min(l as usize);
            user_mut(b, k)?.copy_from_slice(&s[..k]);
            k as u64
        }
        280 => set_times(a[0], a[1], a[2], 1_000_000_000, a[3])?,
        235 => set_times(cwd, a[0], a[1], 1_000_000, 0)?,
        261 => set_times(a[0], a[1], a[2], 1_000_000, 0)?,
        132 => { let time = if a[1] == 0 { fs::unix_ns() } else { new_time([get::<[i64; 2]>(a[1])?[1], 0], 1)?.unwrap_or(0) }; at(cwd, a[0])?.lookup()?.set_time(time)?; 0 }
        90 => { at(cwd, a[0])?.lookup()?.chmod(a[1] as u32)?; 0 }
        91 => { if let What::Node(nd) = &file(a[0])?.what { nd.chmod(a[1] as u32)?; } 0 }
        268 => { at(a[0], a[1])?.lookup()?.chmod(a[2] as u32)?; 0 }
        92 | 93 | 94 | 260 => {
            let [user, group] = match n { 260 => [a[2], a[3]], _ => [a[1], a[2]] }.map(|v| v as u32);
            match n {
                93 => { file(a[0])?; }
                260 => { meta_at(a[0], a[1], a[4])?; }
                _ => { at(cwd, a[0])?.resolve(n == 92)?; }
            }
            let u = p.users.borrow();
            if [(false, user), (true, group)].iter().any(|(g, v)| *v != u32::MAX && !u.takes(*g, *v)) { return Err(22); }
            pretend(p, n);
            0
        }
        95 => t.base().umask.replace(a[0] as u32 & 0o777) as u64,
        96 => { if a[0] != 0 { let v = fs::unix_ns(); put(a[0], [v / 1_000_000_000, v % 1_000_000_000 / 1000])?; } 0 }
        201 => { let v = fs::unix_ns() / 1_000_000_000; if a[0] != 0 { put(a[0], v)?; } v }
        228 => { put(a[1], split_ns(clock(a[0])))?; 0 }
        229 => { if a[1] != 0 { put(a[1], [0u64, 1])?; } 0 }
        97 => { let l = *p.limits.get().get(a[0] as u32 as usize).ok_or(22)?; put(a[1], l)?; 0 }
        160 => { let new = get(a[1])?; limit(p, a[0] as u32 as usize, new)?; 0 }
        302 => {
            let new = if a[2] != 0 { Some(get(a[2])?) } else { None };
            let q = if a[0] as i32 == 0 { p.clone() } else { named(a[0] as i32)? };
            let which = a[1] as u32 as usize;
            let old = *q.limits.get().get(which).ok_or(22)?;
            mem::room(a[3], 16)?;
            if let Some(new) = new { limit(&q, which, new)?; }
            if a[3] != 0 { put(a[3], old)?; }
            0
        }
        98 => { put(a[1], usage(match a[0] as i32 { 0 => (p.used(), p.most()), 1 => (t.used(), p.most()), -1 => p.kids.get(), _ => return Err(22) }))?; 0 }
        99 => {
            let (free, total) = mem::usage();
            put(a[0], [arch::now_ns() / 1_000_000_000, 0, 0, 0, total, free, 0, 0, 0, 0, task::seen() as u64, 0, 0, 1])?;
            0
        }
        100 => { if a[0] != 0 { put(a[0], [p.used() / 10_000_000, 0, p.kids.get().0 / 10_000_000, 0])?; } arch::now_ns() / 10_000_000 }
        102 | 107 => p.users.borrow().user() as u64,
        104 | 108 => p.users.borrow().group() as u64,
        // Only for oneself and one's children, and only within a session: with a foreign group one could stop others, or have them ended.
        109 => {
            let g = a[1] as i32;
            if g < 0 { return Err(22); }
            // A group that it can't see is as much as none.
            let g = if g == 0 { 0 } else { t.meant(g).unwrap_or(-1) };
            let q = if a[0] as i32 == 0 { p.clone() } else { Some(named(a[0] as i32)?).filter(|q| q.pid == p.pid || q.ppid.get() == p.pid).ok_or(3)? };
            if q.sid.get() != p.sid.get() { return Err(1); }
            if q.pid != p.pid && q.execed.get() { return Err(13); }
            let there = || task::procs().iter().any(|o| o.pgid.get() == g && o.sid.get() == p.sid.get());
            if q.sid.get() == q.pid || g != 0 && g != q.pid && !there() { return Err(1); }
            q.pgid.set(if g == 0 { q.pid } else { g });
            0
        }
        111 => t.shown(p.pgid.get()) as u64,
        121 | 124 => { let q = if a[0] as i32 == 0 { p.clone() } else { named(a[0] as i32)? }; t.shown(if n == 121 { q.pgid.get() } else { q.sid.get() }) as u64 }
        112 => {
            // Others may be in a group it leads, and they stay in the old session.
            if task::signal_group(p.pid, 0, Told::SYSTEM) { return Err(1); }
            p.sid.set(p.pid); p.pgid.set(p.pid);
            drop(p.tty.take());
            t.shown(p.pid) as u64
        }
        118 | 120 => { let v = if n == 118 { p.users.borrow().user() } else { p.users.borrow().group() }; for x in &a[..3] { put(*x, v)?; } 0 }
        131 => {
            let (sp, sz) = t.altstack.get();
            if a[1] != 0 { put(a[1], [sp, if sz == 0 { 2 } else { 0 }, sz])?; }
            if a[0] != 0 { let v: [u64; 3] = get(a[0])?; if v[1] as u32 & 0x7FFF_FFFF > 2 { return Err(22); } t.altstack.set(if v[1] & 2 != 0 { (0, 0) } else { (v[0], v[2]) }); }
            0
        }
        137 | 138 => {
            let (free, total) = mem::usage();
            let path = if n == 137 { at(cwd, a[0])?.resolve(true)?.1 } else { file(a[0])?.path.clone() };
            let path = if path.void { "/proc" } else { &path.text };
            // Where nothing is kept it is a file system in memory, and says so.
            let (kind, free, total) = match crate::save::space(path) { Some((f, t)) => (0x858458F6u64, f.min(free), t.min(total)), None => (0x01021994, free, total) };
            put(a[1], [kind, 4096, total / 4096, free / 4096, free / 4096, 0, 0, 0, 255, 4096, 0, 0, 0, 0, 0])?;
            0
        }
        158 => {
            if a[0] < 0x2000 && a[1] >= mem::USER_TOP { return Err(1); }
            match a[0] {
                0x1002 => { t.fs.set(a[1]); t.set_bases(); }
                0x1001 => { t.gs.set(a[1]); t.set_bases(); }
                0x1003 => put(a[1], t.fs.get())?,
                0x1004 => put(a[1], t.gs.get())?,
                _ => return Err(22),
            }
            0
        }
        202 => futex(a[0], a[1], a[2] as u32, a[3], a[4], a[5] as u32)?,
        204 => { if a[1] < 8 { return Err(22); } thread(a[0] as i32)?; put(a[2], 1u64)?; 8 }
        218 => { t.clear_tid.set(a[0]); t.shown(t.tid) as u64 }
        // Flags these don't know are refused; 0o2004000 is "don't wait" and "close on exec".
        284 | 290 => {
            let fl = if n == 290 { a[1] } else { 0 };
            if fl & !0o2004001 != 0 { return Err(22); }
            unnamed(What::Event(Event { n: Cell::new(a[0] as u32 as u64), single: fl & 1 != 0, wrote: Cell::new(0), room: Cell::new(0) }), "event", fl)?
        }
        213 | 291 => {
            if n == 213 && a[0] as i32 <= 0 || n == 291 && a[0] & !0o2000000 != 0 { return Err(22); }
            unnamed(What::Epoll(Epoll::default()), "epoll", if n == 291 { a[0] } else { 0 })?
        }
        233 => {
            // Three packed fields read as one: what to wait for, then the program's own 8 bytes.
            let ev: [u32; 3] = if a[1] == 2 { [0; 3] } else { get(a[3])? };
            let (ep, o) = (file(a[0])?, file(a[2])?);
            let What::Epoll(e) = &ep.what else { return Err(22) };
            e.control(&ep, a[1], a[2] as i32, &o, ev[0], ev[1] as u64 | (ev[2] as u64) << 32)?;
            0
        }
        232 => epoll_wait(a[0], a[1], a[2], after_ms(a[3]))?,
        281 => { let d = after_ms(a[3]); mask_while_waiting(a[4], a[5])?; epoll_wait(a[0], a[1], a[2], d)? }
        441 => { let d = deadline(a[3])?; mask_while_waiting(a[4], a[5])?; epoll_wait(a[0], a[1], a[2], d)? }
        283 => {
            if !matches!(a[0], 0 | 1 | 7) || a[1] & !0o2004000 != 0 { return Err(22); }
            unnamed(What::Timer(Timer::new(a[0] == 0)), "timer", a[1])?
        }
        286 | 287 => {
            let o = file(a[0])?;
            let What::Timer(tm) = &o.what else { return Err(22) };
            let (every, left) = tm.left(arch::now_ns());
            let old = [split_ns(every), split_ns(left)];
            if n == 287 { put(a[1], old)?; return Ok(0); }
            if a[1] & !3 != 0 { return Err(22); }
            let [every, first]: [[u64; 2]; 2] = get(a[2])?;
            let (every, first) = (span(every, 1_000_000_000)?, span(first, 1_000_000_000)?);
            if a[3] != 0 { put(a[3], old)?; }
            tm.set(first, every, a[1] & 1 != 0, arch::now_ns());
            0
        }
        282 | 289 => {
            let fl = if n == 289 { a[3] } else { 0 };
            if a[2] != 8 || fl & !0o2004000 != 0 { return Err(22); }
            let which = get::<u64>(a[1])? & !(1 << 8 | 1 << 18); // these two can't be caught in any way
            if a[0] as i32 == -1 { return unnamed(What::Signals(Cell::new(which)), "signals", fl); }
            let o = file(a[0])?;
            let What::Signals(s) = &o.what else { return Err(22) };
            s.set(which);
            a[0]
        }
        // getrandom. Flags first, then waiting, then the buffer, as on Linux: asking for nothing waits too.
        318 => {
            let (how, l) = (a[2] as u32, a[1].min(1 << 20) as usize);
            if how & !7 != 0 || how & 6 == 6 { return Err(22); }
            let early = how & 4 != 0;
            while !early && !random::ready() { if how & 1 != 0 { return Err(11); } task::block()?; }
            let out = user_mut(a[0], l)?;
            if early { random::fill(out); } else { random::for_keys(out)?; }
            l as u64
        }
        319 => {
            let f = a[1] as u32;
            if f & !0x1B != 0 || f & 0x18 == 0x18 { return Err(22); }
            // The name is for whoever looks for faults. AXIOM shows it nowhere, but a wrong one is told.
            if mem::cstr(a[0]).map_err(|e| if e == 7 { 22 } else { e })?.len() > 249 { return Err(22); }
            let seals = if f & 8 != 0 { fs::EXEC } else if f & 2 != 0 { 0 } else { fs::SEAL };
            add_fd(Open::new(What::Node(Node::new(Kind::File(Data::Shared(Pages::sealable(seals))), if f & 8 != 0 { 0o666 } else { 0o777 })), "memfd", 0, 2), f & 1 != 0, 0)?
        }
        324 => { decline(p, n); return Err(38) }
        41 | 53 if !matches!(a[0] as u32, 1 | 2) => { decline(p, n); return Err(97) }
        41 => sock::socket(a[0], a[1], a[2])?,
        53 => sock::pair(a[0], a[1], a[2], a[3])?,
        42 => sock::connect(&file(a[0])?, a[1], a[2])?,
        43 | 288 => sock::accept(&file(a[0])?, a[1], a[2], if n == 288 { a[3] } else { 0 })?,
        44 => sock::sendto(&file(a[0])?, a[1], a[2], a[3], a[4], a[5])?,
        45 => sock::recvfrom(&file(a[0])?, a[1], a[2], a[3], a[4], a[5])?,
        46 => sock::sendmsg(&file(a[0])?, a[1], a[2])?,
        40 => copy(&file(a[1])?, a[2], &file(a[0])?, 0, a[3], false)?,
        326 => { if a[5] != 0 { return Err(22); } copy(&file(a[0])?, a[1], &file(a[2])?, a[3], a[4], true)? }
        307 => sock::sendmmsg(&file(a[0])?, a[1], a[2], a[3])?,
        47 => sock::recvmsg(&file(a[0])?, a[1], a[2])?,
        48 => sock::shutdown(&file(a[0])?, a[1])?,
        49 => sock::bind(&file(a[0])?, a[1], a[2])?,
        50 => sock::listen(&file(a[0])?, a[1])?,
        51 | 52 => sock::name(&file(a[0])?, a[1], a[2], n == 52)?,
        54 => sock::set_option(&file(a[0])?, a[1], a[2], a[3], a[4])?,
        55 => sock::option(&file(a[0])?, a[1], a[2], a[3], a[4])?,
        // Known, and politely declined: programs fall back to something else.
        317 => seccomp(t, a[0] as u32, a[1] as u32, a[2])?,
        // Its own table of files, its own folder and mask, a user room, a network room. A process room is only for children, and there are no others.
        272 => {
            if a[0] & !(USERS | WIRES | 0x600) != 0 { decline(p, n); return Err(22); }
            let room = a[0] & USERS != 0;
            if room && task::others(p) { return Err(22); }
            // A user room has a folder of its own: with rights in there, one could move whoever shares it outside.
            let folder = room || a[0] & 0x200 != 0;
            // All of it is asked before anything is parted, or half of it would be done.
            if (folder || a[0] & WIRES != 0) && mem::tight((t.base().cost() + mem::heap_cost(size_of::<Users>() + 16) + mem::heap_cost(size_of::<Wires>() + 16)) as usize) { return Err(12); }
            if a[0] & WIRES != 0 && !room && !t.who().may(&p.users.borrow(), rooms::ADMIN) { return Err(1); }
            let users = if room { Some(new_users(t)?) } else { None };
            if a[0] & 0x400 != 0 { own_files(t)?; }
            if folder { t.unshare_base(); }
            if let Some(u) = users { t.move_in(u); }
            // Only this thread goes, and only what it opens from now on is in there.
            if a[0] & WIRES != 0 { *t.wires.borrow_mut() = Wires::new(); }
            0
        }
        334 | 435 | 434 | 101 | 187..=199 | 253 | 254 | 294 | 251 | 252 | 425 | 437 | 452 | 206 => { decline(p, n); return Err(if matches!(n, 188..=199) { 95 } else { 38 }) }

        // ---- AXIOM's own ----
        0xA000 => desktop::win_create(&text(a[0])?, a[1] as i32, a[2] as i32, a[3], a[4] as i32, a[5] as i32)?,
        0xA001 => { let len = desktop::win_bytes(a[0])?; desktop::win_paint(a[0], user(a[1], len)?)?; 0 }
        0xA009 => { desktop::win_size(a[0], a[1] as i32, a[2] as i32)?; 0 }
        // Longer than allowed is refused before anybody looks at so much memory.
        0xA00B => if a[1] > desktop::CLIP_MAX as u64 { return Err(22) } else { desktop::clip_set(user(a[0], a[1] as usize)?)? },
        0xA00C => {
            let (text, count) = desktop::clip_get();
            let k = text.len().min(a[1] as usize);
            if a[2] != 0 { user_mut(a[2], 8)?; }
            user_mut(a[0], k)?.copy_from_slice(&text[..k]);
            if a[2] != 0 { put(a[2], *count)?; }
            text.len() as u64
        }
        // The person chooses a file, and the program waits for that.
        0xA00D => {
            // Every address first, then whether there is anybody to ask.
            let [title, start, name, ending, flags, rest]: [u64; 6] = get(a[1])?;
            if a[0] > 1 || flags > 1 || rest != 0 { return Err(22); }
            let title = if title == 0 { String::new() } else { text(title)? };
            let given = |a: u64| if a == 0 { Ok(String::new()) } else { path(a) };
            let (start, name, ending) = (given(start)?, given(name)?, given(ending)?);
            if a[3] < desktop::LONGEST as u64 { return Err(34); }
            mem::user_mut(a[2], desktop::LONGEST)?;
            let id = desktop::pick(a[0] == 1, flags == 1, &title, &start, &name, &ending)?;
            let got = loop {
                if let Some(got) = desktop::picked(id) { break mem::room(a[2], desktop::LONGEST as u64).map(|_| got); }
                if let Err(e) = task::block() { break Err(e); }
            };
            // However it ended: the box, a question about it and the answer are gone before this returns.
            desktop::unpick(id);
            let Some(got) = got? else { return Ok(0) };
            let got = name::raw(&got);
            mem::user_mut(a[2], got.len())?.copy_from_slice(&got);
            got.len() as u64
        }
        // Next event of any of this program's windows, waiting up to a[1] milliseconds.
        0xA002 => {
            let until = arch::now_ns().saturating_add(a[1].saturating_mul(1_000_000));
            loop {
                if desktop::has_event(p.pid) { mem::room(a[0], 24)?; }
                if let Some(e) = desktop::win_event(p.pid) { p.heard.set(0); put(a[0], e)?; return Ok(1); }
                p.heard.set((p.heard.get() + 1).min(2));
                if arch::now_ns() >= until { return Ok(0); }
                task::block()?;
            }
        },
        0xA003 => { desktop::win_close(a[0]); 0 }
        0xA004 => { desktop::win_title(a[0], &text(a[1])?); 0 }
        // Why a file can't run, in words; empty when it can.
        0xA005 => {
            let path = at(cwd, a[0])?;
            let s = match path.lookup() { Ok(nd) if nd.is_dir() => "That's a folder, not a program.".into(), Ok(nd) => exec::identify(&path.at.text, &nd, &path.eyes).problem.unwrap_or_default(), Err(e) => explain(e).to_string() };
            let k = s.len().min(a[2] as usize);
            user_mut(a[1], k)?.copy_from_slice(&s.as_bytes()[..k]);
            k as u64
        }
        // A service that asks is told to end like the others, and hears of it here.
        0xA006 => { crate::leave(a[0] == 1, false); loop { task::doze(u64::MAX)?; } }
        0xA007 => {
            let (title, says) = (text(a[0])?, text(a[1])?);
            // Nobody would read it. The watcher is a service itself, and tells what became of the others.
            if crate::alone(p) && !crate::is_watcher(p) { return Err(6); }
            desktop::program_says(&title, &says)?;
            0
        }
        0xA008 => match a[0] { 0 => desktop::screen_size(), 1 => desktop::free_size(), _ => return Err(22) },
        0xA00E => match a[0] { 0 => { crate::settings::apply()?; 0 } 1 => crate::settings::layout() as u64, _ => return Err(22) },
        0xA029 => { desktop::win_for(a[0], || named(a[1] as i32).ok().filter(|p| p.exited.get().is_none()).map(|p| p.pid).ok_or(3))?; 0 }
        0xA02A => { desktop::win_raise(a[0])?; 0 }
        0xA00F => unnamed(What::Windows(p.pid), "windows", 0)?,
        0xA00A => { mem::user_mut(mem::CLOCK, 4096)?; let s = task::cur().space(); s.borrow_mut().clock = true; s.borrow().show_time(); 0 }
        _ => { log_passing!("[axiom] {} asked for unknown system call {n}", p.plain_name()); return Err(38) }
    })
}
/// `prctl`: what a thread sets and asks about itself. Each does what it says or is refused, because programs build their safety on the answer. Nobody
/// has special rights. See 46.
fn ask(t: &task::Task, a: &[u64; 6]) -> Res {
    let (p, v) = (&t.proc, a[1]);
    let flag = |c: &core::cell::Cell<bool>| if v > 1 { Err(22) } else { c.set(v == 1); Ok(0) };
    Ok(match a[0] as u32 {
        1 if v <= 64 => { t.dies.set(v as i32); 0 }
        2 => { put(v, t.dies.get())?; 0 }
        3 => !t.space().borrow().shy as u64,
        4 if v <= 1 => { t.space().borrow_mut().shy = v == 0; 0 }
        7 => t.keeps.get() as u64,
        8 => flag(&t.keeps)?,
        15 => {
            let mut n = task::Name::default();
            for i in 0..15 { match get::<u8>(v.wrapping_add(i as u64))? { 0 => break, b => n[i] = b } }
            t.comm.set(n);
            if p.main.get() == t.tid { p.comm.set(n); }
            0
        }
        16 => { put(v, t.comm.get())?; 0 }
        21 => if t.filters.borrow().is_some() { 2 } else { 0 },
        22 if v == 2 => seccomp(t, 1, 0, a[2])?,
        // Rights are counted by asking until there is no such number.
        23 if v <= 40 => 0,
        24 | 28 => return Err(1),
        27 => (t.keeps.get() as u64) << 4,
        36 => { p.adopts.set(v != 0); 0 }
        37 => { put(v, p.adopts.get() as i32)?; 0 }
        38 if a[1..5] == [1, 0, 0, 0] => { t.bound.set(true); 0 }
        39 if a[1..5] == [0; 4] => t.bound.get() as u64,
        47 if a[3..5] == [0; 2] => match (v, a[2]) { (1 | 3, 0..=40) | (4, 0) => 0, (2, 0..=40) => return Err(1), _ => return Err(22) },
        _ => { decline(p, 157); return Err(22) }
    })
}
/// Which program was politely declined what, and which was told yes when nothing was done, each once.
/// Printed when a script ends and not as it happens: the log would land in the middle of what the
/// program prints. Lists of their own, so that none can crowd out the others.
static DECLINED: arch::Global<Vec<(String, u64)>> = arch::Global::new(Vec::new());
static PRETENDED: arch::Global<Vec<(String, u64)>> = arch::Global::new(Vec::new());
/// Numbers from `int 0x80` that `sys32` doesn't have. They are others than those of the two lists above.
static UNKNOWN: arch::Global<Vec<(String, u64)>> = arch::Global::new(Vec::new());
fn note(list: &arch::Global<Vec<(String, u64)>>, p: &task::Proc, n: u64) {
    if !*crate::SCRIPTED.get() || list.get().len() >= 256 { return; }
    let name = p.plain_name();
    if !list.get().iter().any(|(a, b)| *a == name && *b == n) { list.get().push((name, n)); }
}
fn decline(p: &task::Proc, n: u64) { note(&DECLINED, p, n); }
fn unknown(p: &task::Proc, n: u64) { note(&UNKNOWN, p, n); }
/// Sets what a program may have. Nobody gets back what was taken: everybody is the administrator here, so an exception for that one would be none.
fn limit(p: &task::Proc, which: usize, new: [u64; 2]) -> Result<(), i32> {
    let mut all = p.limits.get();
    let l = all.get_mut(which).ok_or(22)?;
    if new[0] > new[1] { return Err(22); }
    if new[1] > l[1] || crate::is_watcher(p) && p.pid != cur().proc.pid { return Err(1); }
    *l = new;
    p.limits.set(all);
    // Kept and told, but nothing is held to these.
    if !matches!(which, 1 | 2 | 4 | 6 | 7 | 9) { pretend(&cur().proc, 160); }
    Ok(())
}
/// For every arm that answers yes without doing what was asked.
fn pretend(p: &task::Proc, n: u64) { note(&PRETENDED, p, n); }
pub fn log_declined() {
    for (name, n) in DECLINED.get().iter() { log_passing!("[axiom] {name} was refused system call {n}"); }
    for (name, n) in UNKNOWN.get().iter() { log_passing!("[axiom] {name} asked for unknown 32-bit system call {n}"); }
    for (name, n) in PRETENDED.get().iter() { log_passing!("[axiom] {name} was told yes to system call {n}, which does nothing"); }
}
impl mem::Space {
    /// Kernel address of a byte in this (possibly not active) space, bringing it in if needed.
    pub fn poke(&mut self, a: u64) -> Option<*mut u8> { if self.fault(a, true, false) != mem::Fault::Ready { return None; } self.lookup(a).map(|p| mem::p2v(p)) }
}
