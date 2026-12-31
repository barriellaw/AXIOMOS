//! Running programs: threads, processes, taking turns, signals, starting and ending.
use alloc::{boxed::Box, collections::BTreeMap, format, rc::{Rc, Weak}, string::{String, ToString}, vec, vec::Vec};
use core::cell::{Cell, RefCell, UnsafeCell};
use crate::{arch::{self, Frame, Global}, fs::{Eyes, Node, NodeRef, OpenRef, Spot}, lock::{Owner, Range}, log_passing, mem::{self, Space, SpaceRef}, rooms::{Numbers, Rights, Users, Who, Wires}, signal::{bit, FAULTS, Ring, To, Told, Waits}, tty::Tty};

#[derive(Clone)]
pub struct Fd { pub file: OpenRef, pub cloexec: bool }
pub type Files = Rc<RefCell<Vec<Option<Fd>>>>;
#[derive(Clone, Copy, Default)]
pub struct Action { pub handler: u64, pub flags: u64, pub restorer: u64, pub mask: u64 }

/// Where a thread is and what it leaves out of the rights of new files. All threads of a program have one, and so has whoever is made with `CLONE_FS`.
pub struct Base { pub cwd: RefCell<Spot>, pub umask: Cell<u32>, /** Its root is an empty one, for ever. */ pub void: Cell<bool> }
impl Base {
    /// What a copy takes of the kernel's memory.
    pub fn cost(&self) -> u64 { mem::heap_cost(size_of::<Base>() + 16) + mem::heap_cost(self.cwd.borrow().text.len()) }
    pub fn copy(&self) -> Rc<Base> { Rc::new(Base { cwd: self.cwd.clone(), umask: self.umask.clone(), void: self.void.clone() }) }
}

/// What all threads of one program share.
pub struct Proc {
    pub pid: i32, /** Who made it, 0 for AXIOM itself. Never changed, whoever takes over orphans. */ pub starter: i32, pub ppid: Cell<i32>, pub pgid: Cell<i32>, pub sid: Cell<i32>,
    /** That of its first thread, for `/proc`. */ pub base: RefCell<Rc<Base>>, pub exe: RefCell<String>, /** What it was called before its last `exec`. */ pub was: RefCell<String>, pub cmdline: RefCell<Vec<u8>>,
    pub threads: Cell<u32>, pub exited: Cell<Option<i32>>, /** How it ends, once that is said: threads that are on their way out don't change it. */ ends: Cell<Option<i32>>, pub cpu_ns: Cell<u64>,
    pub tty: RefCell<Option<Rc<Tty>>>, pub actions: RefCell<Box<[Action; 65]>>, /** Signals for no thread in particular. */ waits: Waits,
    pub space: RefCell<Option<SpaceRef>>, pub files: RefCell<Option<Files>>, pub parent_waits: Cell<bool>,
    /// When the program's alarm rings and how often it rings again, in nanoseconds since the start. 0 means off.
    pub alarm: Cell<(u64, u64)>,
    /// The timers it made, each at the place of its number.
    pub timers: RefCell<Vec<Option<Ring>>>,
    /// When the first of them rings that hasn't: in nanoseconds since the start, and in time that the program used. See `plan`.
    next: Cell<(u64, u64)>,
    /// Whether its system calls go to the log.
    pub trace: Cell<bool>,
    /// What its last thread had said about its own calls, once it has ended.
    pub bounds: Cell<(bool, usize)>,
    /// The files it holds ranges of.
    pub locked: RefCell<Vec<Weak<Node>>>,
    /// Belongs to the watcher over services: what it starts, and what that starts, ends with it.
    pub service: Cell<bool>,
    /// Why it ended, in plain words, when it didn't end by itself.
    pub story: RefCell<String>,
    /// The group that was in front of its terminal when that was closed. It hears of it when this program, the leader of the session, ends.
    left: Cell<i32>,
    /// The signal that stopped it. 0: it isn't stopped. Set by `Task::stop`, cleared by `send`.
    pub stopped: Cell<i32>,
    /// How often it was stopped. Some calls that wait mind that.
    pub stops: Cell<u32>,
    /// The last stop or going on that its parent hasn't asked about, as `wait4` tells it. 0: none.
    pub report: Cell<i32>,
    /// The most memory it had before it started the program it is now, and the time and the most memory of the children it waited for.
    pub most: Cell<u64>, pub kids: Cell<(u64, u64)>,
    /// Whether it started a program since it is there. Its parent can't move it into another group then.
    pub execed: Cell<bool>,
    /// How far it is with the events of its windows. 0: it has taken one. 1: then it asked again and there was none. 2: since then it waits, or has asked once more:
    /// a program may take all events first and draw afterwards. For `settled` (101).
    pub heard: Cell<u8>,
    /// What it may have. See `limits`.
    pub limits: Cell<Limits>,
    /// The name its first thread has or had. Only `/proc` shows it: a program chooses it. See `name`.
    pub comm: Cell<Name>,
    /// The number of its first thread, or of the one that started the program it is now.
    pub main: Cell<i32>,
    /// The thread of its parent that made it. When that one ends, another counts as that.
    pub maker: Cell<i32>,
    /// Takes over the children of programs below it that end.
    pub adopts: Cell<bool>,
    /// The kernel started it, for a person or for itself. What it starts doesn't get this.
    first: Cell<bool>,
    /// The user room it is in.
    pub users: RefCell<Rc<Users>>,
    /// The room by which it has and names numbers, for as long as it lives.
    pub room: Rc<Numbers>,
}
/// What a thread calls itself: at most 15 bytes, and zeros.
pub type Name = [u8; 16];
/// The signals that stop a program: 19 to 22.
const STOPS: u64 = 15 << 18;
/// What `Proc::report` says when a program goes on.
pub const GOES_ON: i32 = 0xFFFF;
impl Proc {
    /// Whether it is number 1 of a room. That one hears only signals it has a handler for, and with it ends everything in the room.
    pub fn is_first(&self) -> bool { self.room.first() == Some(self.pid) }
    /// How it ended, once that may be told. Of number 1 it is told when nobody is left in its room.
    pub fn told(&self) -> Option<i32> { self.exited.get().filter(|_| !self.is_first() || self.room.living.get() == 0) }
    /// The time it had, with the turn that is running.
    pub fn used(&self) -> u64 { self.cpu_ns.get() + try_cur().filter(|t| core::ptr::eq(&*t.proc, self)).map_or(0, |_| turn()) }
    pub fn most(&self) -> u64 { self.most.get().max(self.space.borrow().as_ref().map_or(0, |s| s.borrow().most())) }
    /// Forgets signals that wait in this place. A timer that sent one goes on.
    fn forget(&self, place: &Waits, bits: u64) {
        place.forget(bits);
        if place.rung.get() & bits == 0 { return; }
        let (used, deaf) = (self.used(), unheard(18, self.actions.borrow()[18].handler));
        for r in self.timers.borrow().iter().flatten().filter(|r| bit(r.sig) & bits != 0 && r.waits(place, r.sig)) { r.rung.set(false); r.rests.set(r.sig == 18 && deaf); r.timer.take(r.now(used)); }
        place.rung.set(place.rung.get() & !bits);
        self.plan();
    }
    /// Takes a signal that waits in this place, and says what the program is told. What was sent goes before what rang, and that in its order.
    fn take(&self, place: &Waits, sig: i32) -> Told {
        if let Some(t) = place.take(sig) { return t; }
        let all = self.timers.borrow();
        let first = all.iter().enumerate().filter_map(|(i, r)| Some((i, r.as_ref().filter(|r| r.waits(place, sig))?))).min_by_key(|(_, r)| r.timer.at());
        let told = first.map_or(Told::SYSTEM, |(i, r)| r.tell(i, self.used()));
        if !all.iter().flatten().any(|r| r.waits(place, sig)) { place.rung.set(place.rung.get() & !bit(sig)); }
        self.plan();
        told
    }
    /// Takes back a ring that nobody was told of. For a timer that is set again or deleted.
    pub fn recall(&self, r: &Ring) {
        if !r.rung.replace(false) { return; }
        let thread = if let To::Thread(_, t) = &r.to { let Some(t) = t.upgrade() else { return }; Some(t) } else { None };
        let place = thread.as_ref().map_or(&self.waits, |t| &t.waits);
        if !self.timers.borrow().iter().flatten().any(|r2| r2.waits(place, r.sig)) { place.rung.set(place.rung.get() & !bit(r.sig)); }
    }
    /// Drops this signal wherever it waits, for the program or for one thread.
    pub fn forget_all(&self, sig: i32) {
        for from in TASKS.get().iter().filter(|t| core::ptr::eq(&*t.proc, self)).map(|t| &t.waits).chain([&self.waits]) { self.forget(from, bit(sig)); }
    }
    /// The program listens to 18 from now on.
    pub fn wake_timers(&self) { self.timers.borrow().iter().flatten().for_each(|r| r.rests.set(false)); self.plan(); }
    /// Notes when the next timer rings. Whatever changes a timer or takes its ring calls this, or it stays silent.
    pub fn plan(&self) {
        let mut next = (u64::MAX, u64::MAX);
        for r in self.timers.borrow().iter().flatten().filter(|r| r.awake()) {
            let n = if r.used { &mut next.1 } else { &mut next.0 };
            *n = (*n).min(r.timer.at());
        }
        self.next.set(next);
    }
    /// Rings the timers whose time has come.
    fn ring(&self) {
        let used = self.used();
        for r in self.timers.borrow().iter().flatten() {
            if !r.awake() || r.timer.due(r.now(used)) == 0 { continue; }
            let thread = match &r.to {
                To::Nobody => continue,
                To::Program => None,
                // It ended. Its timer goes on, and nobody hears it.
                To::Thread(_, t) => match t.upgrade().filter(|t| !t.done.get()) { None => { r.timer.take(r.now(used)); continue; } t => t },
            };
            let place = thread.as_ref().map_or(&self.waits, |t| &t.waits);
            // As with `kill`: number 1 of a room can't end or stop itself.
            if matches!(r.sig, 9 | 19) && self.is_first() { r.timer.take(r.now(used)); continue; }
            r.rung.set(true);
            send(self, place, r.sig, None);
        }
        self.plan();
    }
    /// Time and most memory, with the children it waited for.
    pub fn whole(&self) -> (u64, u64) { let (t, m) = self.kids.get(); (t + self.used(), m.max(self.most())) }
    /// How it is, as `/proc` says it.
    pub fn state(&self) -> (char, &'static str) {
        if self.exited.get().is_some() { ('Z', "zombie") } else if self.stopped.get() != 0 { ('T', "stopped") }
        else if TASKS.get().iter().any(|t| core::ptr::eq(&*t.proc, self) && !t.done.get() && !t.idle.get()) { ('R', "running") } else { ('S', "sleeping") }
    }
    pub fn name(&self) -> String {
        // Windows and DOS programs run through a translator: show the program, not the translator.
        let exe = self.exe.borrow();
        let line = self.cmdline.borrow();
        let arg = |n: usize| line.split(|b| *b == 0).nth(n).map(|s| String::from_utf8_lossy(s).into_owned()).unwrap_or_default();
        let p = if exe.starts_with("/axiom/") && exe.ends_with("run") { arg(1) } else if exe.ends_with("busybox") { arg(0) } else { crate::name::shown(&exe) };
        p.rsplit('/').next().unwrap_or("").to_string()
    }
    /// The name for the log. A program chooses its own, so it could be long or look like more lines.
    pub fn plain_name(&self) -> String { self.name().chars().filter(|c| !c.is_control()).take(64).collect() }
    pub fn limit(&self, which: usize) -> u64 { self.limits.get()[which][0] }
    pub fn has(&self, t: &Rc<Tty>) -> bool { self.tty.borrow().as_ref().is_some_and(|h| Rc::ptr_eq(h, t)) }
    pub fn rss(&self) -> u64 { self.space.borrow().as_ref().map(|s| s.borrow().resident()).unwrap_or(0) }
    pub fn maps(&self) -> String {
        let mut o = String::new();
        if let Some(s) = &*self.space.borrow() {
            for r in &s.borrow().regions {
                let p = |b, c| if r.prot & b != 0 { c } else { '-' };
                let s = if matches!(r.back, mem::Back::Shared { .. }) { 's' } else { 'p' };
                let name = if r.end == mem::USER_TOP { "[stack]" } else { "" };
                o += &format!("{:x}-{:x} {}{}{}{s} 00000000 00:00 0 {name}\n", r.start, r.end, p(1, 'r'), p(2, 'w'), p(4, 'x'));
            }
        }
        o
    }
    /// Each number, what is behind it, and whether it is closed when another program starts.
    pub fn open_files(&self) -> Vec<(usize, OpenRef, bool)> {
        self.files.borrow().as_ref().map(|f| f.borrow().iter().enumerate().filter_map(|(i, f)| f.as_ref().map(|f| (i, f.file.clone(), f.cloexec))).collect()).unwrap_or_default()
    }
}

#[repr(C, align(16))]
struct Fx([u8; 512]);
pub struct Task {
    pub tid: i32, pub proc: Rc<Proc>,
    stack: Box<[u8]>, sp: Cell<u64>, fx: UnsafeCell<Box<Fx>>,
    pub fs: Cell<u64>, pub gs: Cell<u64>, pub mask: Cell<u64>, waits: Waits,
    /// The signal of a fault, which goes before all others: its handler has to see the registers of the fault.
    broke: Cell<u64>,
    pub killed: Cell<Option<i32>>, done: Cell<bool>, idle: Cell<bool>,
    pub clear_tid: Cell<u64>, pub altstack: Cell<(u64, u64)>, pub saved_mask: Cell<Option<u64>>,
    pub futex: Cell<u64>, cpu_ns: Cell<u64>,
    /// Gets no turn before this time, unless a signal comes. See `doze`.
    pub wake_at: Cell<u64>,
    pub comm: Cell<Name>,
    /// The signal it wants when whoever made its program ends. 0: none.
    pub dies: Cell<i32>,
    /// What it said about rights: to keep them when the user changes, and never to get new ones. There are none here.
    pub keeps: Cell<bool>, pub bound: Cell<bool>,
    /// Which rights it has in its user room.
    pub rights: Cell<Rights>,
    /// The network its new sockets belong to.
    pub wires: RefCell<Rc<Wires>>,
    /// The filters over its calls. Its children and new threads get them, and nobody takes them away.
    pub filters: RefCell<Option<Rc<crate::filter::Lists>>>,
    /// The range of a file it waits for.
    pub wants: RefCell<Option<(NodeRef, Range)>>, space: RefCell<SpaceRef>, files: RefCell<Files>, base: RefCell<Rc<Base>>,
}
static TASKS: Global<Vec<Rc<Task>>> = Global::new(Vec::new());
static PROCS: Global<BTreeMap<i32, Rc<Proc>>> = Global::new(BTreeMap::new());
static OUTSIDE: Global<Option<Rc<Users>>> = Global::new(None);
/// The user room that all others are in.
fn outside() -> Rc<Users> { OUTSIDE.get().get_or_insert_with(Users::outermost).clone() }
static WIRES: Global<Option<Rc<Wires>>> = Global::new(None);
/// The network that AXIOM itself has.
pub fn wires() -> Rc<Wires> { WIRES.get().get_or_insert_with(Wires::outermost).clone() }
static ALL: Global<Option<Rc<Numbers>>> = Global::new(None);
/// The room that everybody is in: in it, a number is what the kernel calls a program.
fn everywhere() -> Rc<Numbers> { ALL.get().get_or_insert_with(Numbers::outermost).clone() }
static CUR: Global<Option<Rc<Task>>> = Global::new(None);
static SCHED_SP: Global<u64> = Global::new(0);
static SLICE: Global<u32> = Global::new(0);
/// When the turn that is running began.
static TURN: Global<u64> = Global::new(0);
fn turn() -> u64 { arch::now_ns() - *TURN.get() }
static NEXT_PID: Global<i32> = Global::new(1);
pub const STACK: usize = 40 * 1024;

/// The thread being served. The reference is only for the current system call.
pub fn cur() -> &'static Task { unsafe { &*(&**CUR.get().as_ref().expect("no current task") as *const Task) } }
pub fn try_cur() -> Option<&'static Task> { CUR.get().is_some().then(cur) }
pub fn procs() -> Vec<Rc<Proc>> { PROCS.get().values().cloned().collect() }
pub fn proc(pid: i32) -> Option<Rc<Proc>> { PROCS.get().get(&pid).cloned() }
/// How many programs the one that is running can know of.
pub fn seen() -> usize { try_cur().map_or(PROCS.get().len(), |t| PROCS.get().values().filter(|p| t.proc.room.holds(&p.room)).count()) }
pub fn tasks() -> &'static Vec<Rc<Task>> { TASKS.get() }
pub fn new_pid() -> i32 { let n = NEXT_PID.get(); *n += 1; *n }

impl Task {
    /// Whether it has ended: it goes at the end of the round.
    pub fn over(&self) -> bool { self.done.get() }
    /// The same as `Proc::state`, for this thread alone.
    pub fn state(&self) -> (char, &'static str) { if self.proc.stopped.get() != 0 { ('T', "stopped") } else if !self.idle.get() { ('R', "running") } else { ('S', "sleeping") } }
    /// What it has said about its own calls: that no program it starts gets more rights, and how many filters there are.
    pub fn bounds(&self) -> (bool, usize) { (self.bound.get(), self.filters.borrow().as_ref().map_or(0, |f| f.count)) }
    pub fn space(&self) -> SpaceRef { self.space.borrow().clone() }
    pub fn files(&self) -> Files { self.files.borrow().clone() }
    pub fn who(&self) -> Who { Who { users: self.proc.users.borrow().clone(), now: self.rights.get().now } }
    /// Goes into a new user room, where it has all rights.
    pub fn move_in(&self, users: Rc<Users>) { *self.proc.users.borrow_mut() = users; self.rights.set(Rights::ALL); self.keeps.set(false); }
    pub fn base(&self) -> Rc<Base> { self.base.borrow().clone() }
    pub fn eyes(&self) -> Eyes { Eyes { void: self.base.borrow().void.get(), room: Some(self.proc.room.clone()) } }
    pub fn wires(&self) -> Rc<Wires> { self.wires.borrow().clone() }
    /// What this program calls a program, a thread, a group or a session. 0: it lies outside its room.
    pub fn shown(&self, n: i32) -> i32 { self.proc.room.shown(n) }
    /// The one it means by this number.
    pub fn meant(&self, n: i32) -> Option<i32> { self.proc.room.meant(n) }
    /// Whether it stands for its program: it is the only thread, or the first. `/proc` shows that one's files and folder.
    fn alone(&self) -> bool { self.proc.main.get() == self.tid || self.proc.threads.get() == 1 }
    /// From here on nobody else moves it.
    pub fn unshare_base(&self) {
        let b = self.base().copy();
        if self.alone() { *self.proc.base.borrow_mut() = b.clone(); }
        *self.base.borrow_mut() = b;
    }
    pub fn set_space(&self, s: Space) {
        arch::load_cr3(s.cr3);
        self.proc.most.set(self.proc.most());
        let s = Rc::new(RefCell::new(s));
        *self.proc.space.borrow_mut() = Some(s.clone());
        *self.space.borrow_mut() = s;
    }
    pub fn unshare_files(&self, only: bool) {
        let f = Rc::new(RefCell::new(self.files().borrow().clone()));
        if only || self.alone() { *self.proc.files.borrow_mut() = Some(f.clone()); }
        *self.files.borrow_mut() = f;
    }
    /// Sends a signal to this thread only.
    pub fn raise(&self, sig: i32, told: Told) { send(&self.proc, &self.waits, sig, Some(told)); }
    /// Sends it a signal because of what it did itself.
    pub fn raise_own(&self, sig: i32) { self.raise(sig, Told::by(0, self.proc.pid)); }
    /// `exec` and the end of a program: its timers are gone, and so is what they sent.
    pub fn drop_timers(&self) {
        drop(self.proc.timers.take());
        for w in [&self.waits, &self.proc.waits] { w.rung.set(0); }
        self.proc.plan();
    }
    pub fn used(&self) -> u64 { self.cpu_ns.get() + turn() }
    /// Whether it is ending, or 9 came. What waits without looking at other signals looks at this.
    pub fn dying(&self) -> bool { self.killed.get().is_some() || self.waiting(bit(9)) != 0 }
    /// This program stops here, with all its threads, until somebody sends 18 or 9.
    pub fn stop(&self, sig: i32) {
        let p = &self.proc;
        for from in [&self.waits, &p.waits] { p.forget(from, bit(sig)); }
        if p.stopped.get() == 0 {
            p.stopped.set(sig);
            p.stops.set(p.stops.get().wrapping_add(1));
            p.report.set(sig << 8 | 0x7F);
            tell(p, 5, sig);
        }
        while p.stopped.get() != 0 && self.killed.get().is_none() { yield_now(true); }
    }
    /// Whether the program must react to something. A stop isn't that: it is done here, and what the thread waits for goes on afterwards.
    fn called(&self) -> bool {
        loop {
            if self.killed.get().is_some() { return true; }
            let d = self.deliverable();
            if d == 0 { return false; }
            let caught = |s: usize| self.proc.actions.borrow()[s].handler > 1;
            if d & !STOPS != 0 || (19..=22).any(|s| d & 1 << (s - 1) != 0 && caught(s)) { return true; }
            self.stop(d.trailing_zeros() as i32 + 1);
        }
    }
    fn asleep(&self) -> bool { self.wake_at.get() != 0 && self.wake_at.get() > arch::now_ns() && self.killed.get().is_none() && self.deliverable() == 0 }
    /// Signals waiting that this thread is willing to take now.
    pub fn deliverable(&self) -> u64 {
        let all = self.waiting(!self.mask.get() | bit(9) | bit(19));
        let acts = self.proc.actions.borrow();
        let mut out = 0;
        for s in 1..=64 {
            if all & 1 << (s - 1) == 0 { continue; }
            let h = acts[s].handler;
            // Nobody would let the watcher over services go on, nor a group without a shell.
            let stays = || crate::is_watcher(&self.proc) || s != 19 && orphaned(self.proc.pgid.get());
            // What a fault sends never comes here: `forced` looks for a handler itself. Otherwise a page's process, a number 1 like all of them, would survive its own filter.
            let deaf = || !matches!(s, 9 | 19) && self.proc.is_first();
            if unheard(s, h) || h == 0 && (matches!(s, 19..=22) && stays() || deaf()) {
                // Ignored: forget it, so it doesn't interrupt anything.
                for from in [&self.waits, &self.proc.waits] { self.proc.forget(from, bit(s as i32)); }
            } else { out |= 1 << (s - 1); }
        }
        out
    }
    /// Waiting signals among `which`, blocked or not.
    pub fn waiting(&self, which: u64) -> u64 { (self.waits.bits() | self.proc.waits.bits()) & which }
    /// The first of them: 9, that of a fault just now, the thread's own, the program's. In each place those of faults go first, then the lowest.
    pub fn first(&self, which: u64) -> Option<i32> {
        let own = self.waits.bits() & which;
        let n = [self.waiting(which & bit(9)), own & self.broke.get(), own & FAULTS, own, self.waiting(which & FAULTS), self.waiting(which)].into_iter().find(|b| *b != 0)?;
        Some(n.trailing_zeros() as i32 + 1)
    }
    /// Takes that one, from one place only: the same signal may wait in the other as well.
    pub fn take(&self, which: u64) -> Option<(i32, Told)> {
        let sig = self.first(which)?;
        self.broke.set(self.broke.get() & !bit(sig));
        Some((sig, self.proc.take(if self.waits.bits() & bit(sig) != 0 { &self.waits } else { &self.proc.waits }, sig)))
    }
    /// What went wrong in a calculation, as Linux numbers it: from the processor's own notes, without those the program asked not to hear of.
    pub fn sum_trouble(&self, sse: bool) -> i32 {
        self.save_fx();
        let f = self.fx();
        let n = if sse { f[24] as u32 & !(u16::from_le_bytes([f[24], f[25]]) >> 7) as u32 } else { f[2] as u32 & !f[0] as u32 };
        match n { n if n & 1 != 0 => 7, n if n & 4 != 0 => 3, n if n & 8 != 0 => 4, n if n & 0x12 != 0 => 5, n if n & 0x20 != 0 => 6, _ => 0 }
    }
    pub fn fx(&self) -> &'static mut [u8; 512] { unsafe { &mut (*self.fx.get()).0 } }
    /// Resets floating point to its power-on state (a new program starts clean).
    pub fn fresh_fx(&self) { let f = self.fx(); f.fill(0); f[0] = 0x7F; f[1] = 3; f[24] = 0x80; f[25] = 0x1F; }
    pub fn load_fx(&self) { unsafe { core::arch::asm!("fxrstor64 [{}]", in(reg) self.fx().as_ptr()) } }
    pub fn save_fx(&self) { unsafe { core::arch::asm!("fxsave64 [{}]", in(reg) self.fx().as_mut_ptr()) } }
    pub fn set_bases(&self) { arch::wrmsr(0xC000_0100, self.fs.get()); arch::wrmsr(0xC000_0101, self.gs.get()); }
}

/// Whether nobody hears this signal with such a handler: it is ignored, or nothing comes of it by itself.
pub fn unheard(sig: usize, handler: u64) -> bool { handler == 1 || handler == 0 && matches!(sig, 17 | 18 | 23 | 28) }

/// What a program may have, by Linux's numbers: how much now, and up to where it may raise that itself.
type Limits = [[u64; 2]; 16];
fn limits() -> Limits {
    let mut l = [[u64::MAX; 2]; 16];
    (l[3][0], l[4][0], l[6], l[7]) = (8 << 20, 0, [threads_most(); 2], [1024, 4096]);
    l
}
/// A small program takes half a megabyte. This many leave half the memory for everything else.
fn threads_most() -> u64 { (mem::usage().1 >> 20).clamp(256, 4096) }
/// Whether the current program may make another thread or program. All there are count, also those that ended and nobody has asked about: they
/// are still kept. When there are as many as may be, a few more are there for whoever has to put things right.
pub fn may_add(thread: bool) -> bool {
    let (p, most) = (&cur().proc, threads_most());
    let there = TASKS.get().iter().filter(|t| !t.done.get()).count() as u64 + PROCS.get().values().filter(|p| p.exited.get().is_some()).count() as u64;
    let kids = || PROCS.get().values().filter(|c| c.ppid.get() == p.pid).count();
    there < p.limit(6) || p.limit(6) >= most && there < most + 64 && !thread && (crate::is_watcher(p) || p.first.get() && kids() < 8)
}

/// A number for a new program or thread in this room, and one in each room round it.
pub fn number_in(room: &Numbers) -> i32 { let n = new_pid(); room.enter(n); n }
/// Forgets numbers that nobody goes by any more, where a room has many.
pub fn tidy(room: &Numbers) {
    if room.grows().all(|n| n < 32 * crate::rooms::RECENT as usize) { return; }
    let mut used: Vec<i32> = TASKS.get().iter().map(|t| t.tid).collect();
    used.extend(PROCS.get().values().flat_map(|p| [p.pid, p.pgid.get(), p.sid.get()]));
    used.sort_unstable();
    room.tidy(&|n| used.binary_search(&n).is_ok());
}
pub fn new_proc(ppid: i32, from: Option<&Proc>, base: Rc<Base>, room: Option<Rc<Numbers>>) -> Rc<Proc> {
    let room = room.or_else(|| from.map(|f| f.room.clone())).unwrap_or_else(everywhere);
    let pid = number_in(&room);
    for r in core::iter::successors(Some(&room), |r| r.up.as_ref()) { r.living.set(r.living.get() + 1); }
    let p = Rc::new(Proc {
        pid, starter: ppid, ppid: Cell::new(ppid), pgid: Cell::new(from.map_or(pid, |f| f.pgid.get())), sid: Cell::new(from.map_or(pid, |f| f.sid.get())),
        base: RefCell::new(base), exe: RefCell::new(from.map_or(String::new(), |f| f.exe.borrow().clone())), was: RefCell::new(String::new()),
        cmdline: RefCell::new(from.map_or(Vec::new(), |f| f.cmdline.borrow().clone())),
        threads: Cell::new(0), exited: Cell::new(None), ends: Cell::new(None), bounds: Cell::default(), cpu_ns: Cell::new(0), tty: RefCell::new(from.and_then(|f| f.tty.borrow().clone())),
        actions: RefCell::new(from.map_or(Box::new([Action::default(); 65]), |f| f.actions.borrow().clone())), waits: Waits::new(0), timers: RefCell::default(), next: Cell::new((u64::MAX, u64::MAX)),
        space: RefCell::new(None), files: RefCell::new(None), parent_waits: Cell::new(false), alarm: Cell::new((0, 0)), trace: Cell::new(from.is_some_and(|f| f.trace.get())), service: Cell::new(from.is_some_and(|f| f.service.get())), locked: RefCell::default(), story: RefCell::new(String::new()), left: Cell::new(0),
        stopped: Cell::new(0), stops: Cell::new(0), report: Cell::new(0), most: Cell::new(0), kids: Cell::default(), execed: Cell::new(false), heard: Cell::new(1),
        limits: Cell::new(from.map_or_else(limits, |f| f.limits.get())), first: Cell::new(false),
        comm: Cell::default(), main: Cell::new(pid), maker: Cell::new(0), adopts: Cell::new(false), users: RefCell::new(from.map_or_else(outside, |f| f.users.borrow().clone())), room,
    });
    PROCS.get().insert(pid, p.clone());
    p
}
/// Adds a thread that will start in user mode with the registers in `frame`.
pub fn add(tid: i32, proc: Rc<Proc>, space: SpaceRef, files: Files, base: Rc<Base>, frame: Frame) -> Rc<Task> {
    let mut stack = vec![0u8; STACK].into_boxed_slice();
    let top = (stack.as_mut_ptr() as u64 + STACK as u64) & !15;
    let f = top - size_of::<Frame>() as u64;
    unsafe {
        *(f as *mut Frame) = frame;
        *((f - 8) as *mut u64) = arch::first_turn as *const () as u64;
    }
    proc.threads.set(proc.threads.get() + 1);
    *proc.space.borrow_mut() = Some(space.clone());
    *proc.files.borrow_mut() = Some(files.clone());
    let t = Rc::new(Task {
        tid, proc, stack, sp: Cell::new(f - 56), fx: UnsafeCell::new(Box::new(Fx([0; 512]))), fs: Cell::new(0), gs: Cell::new(0),
        mask: Cell::new(0), waits: Waits::new(tid), broke: Cell::new(0), killed: Cell::new(None), done: Cell::new(false), idle: Cell::new(false), clear_tid: Cell::new(0),
        altstack: Cell::new((0, 0)), saved_mask: Cell::new(None), futex: Cell::new(0), cpu_ns: Cell::new(0), wake_at: Cell::new(0), wants: RefCell::new(None), rights: Cell::new(Rights::NONE), wires: RefCell::new(wires()), filters: RefCell::new(None), comm: Cell::default(), dies: Cell::new(0), keeps: Cell::new(false), bound: Cell::new(false), space: RefCell::new(space), files: RefCell::new(files), base: RefCell::new(base),
    });
    t.fresh_fx();
    TASKS.get().push(t.clone());
    t
}
impl Task {
    pub fn frame(&self) -> &'static mut Frame {
        let top = (self.stack.as_ptr() as u64 + STACK as u64) & !15;
        unsafe { &mut *((top - size_of::<Frame>() as u64) as *mut Frame) }
    }
}

/// Gives every thread one turn. Says whether anything useful happened, so the caller
/// knows when the processor can rest.
pub fn run_all() -> bool {
    let list = TASKS.get().clone();
    let mut busy = false;
    for t in list.iter().filter(|t| !t.done.get() && (t.proc.stopped.get() == 0 || t.killed.get().is_some()) && !t.asleep()) {
        *CUR.get() = Some(t.clone());
        *SLICE.get() = 5;
        arch::set_kernel_stack((t.stack.as_ptr() as u64 + STACK as u64) & !15);
        let cr3 = t.space.borrow().borrow().cr3;
        arch::load_cr3(cr3);
        // The timer keeps that page going only while a program calculates. One that slept would read when it fell asleep.
        t.space.borrow().borrow().show_time();
        t.set_bases();
        t.load_fx();
        *TURN.get() = arch::now_ns();
        unsafe { arch::switch_stack(SCHED_SP.get(), t.sp.get()) };
        t.save_fx();
        let had = turn();
        for n in [&t.proc.cpu_ns, &t.cpu_ns] { n.set(n.get() + had); }
        *CUR.get() = None;
        crate::snd::poll();
        busy |= !t.idle.get();
    }
    arch::load_cr3(mem::kernel_cr3());
    TASKS.get().retain(|t| !t.done.get());
    busy
}
/// Called on each tick that lands in a program.
pub fn slice_over() -> bool { let s = SLICE.get(); *s = s.saturating_sub(1); *s == 0 }
pub fn yield_now(idle: bool) {
    let t = cur();
    t.idle.set(idle);
    unsafe { arch::switch_stack(t.sp.as_ptr(), *SCHED_SP.get()) };
}
/// Waits a moment inside a system call; fails when the program must react to a signal.
pub fn block() -> Result<(), i32> { rest(true) }
/// Lets the others go on in the middle of long work; fails as `block` does.
pub fn give_way() -> Result<(), i32> { rest(false) }
fn rest(idle: bool) -> Result<(), i32> {
    let t = cur();
    if t.called() { return Err(4); }
    yield_now(idle);
    if t.called() { Err(4) } else { Ok(()) }
}

/// `block` for a thread that waits for nothing but a time (`u64::MAX`: none), a signal, or someone who
/// clears `wake_at`. Never for one that waits for a file: nobody would wake it.
pub fn doze(until: u64) -> Result<(), i32> {
    let t = cur();
    t.wake_at.set(until);
    let r = block();
    t.wake_at.set(0);
    r
}

static SIGNALS: Global<u64> = Global::new(0);
/// How many signals were ever sent, to anyone.
pub fn signals() -> u64 { *SIGNALS.get() }
pub fn signal_proc(p: &Proc, sig: i32, told: Told) { send(p, &p.waits, sig, Some(told)); }
/// One living thread of this program.
pub fn thread(p: &Rc<Proc>, tid: i32) -> Option<Rc<Task>> { TASKS.get().iter().find(|t| t.tid == tid && !t.done.get() && Rc::ptr_eq(&t.proc, p)).cloned() }
/// Every signal goes through here. `to` is where it waits: the program's place or a thread's. Keys send signals while no program is
/// running, so nothing in it may use `cur()`, and whoever sends says who it is; and it looks into `PROCS`, so nobody may be walking that.
/// Without `told` it is a timer's, which knows that itself.
fn send(p: &Proc, to: &Waits, sig: i32, told: Option<Told>) {
    if sig <= 0 { return; }
    *SIGNALS.get() += 1;
    let threads = || TASKS.get().iter().filter(|t| core::ptr::eq(&*t.proc, p));
    // No thread may stop the program before another one finds its 9.
    let to = if sig == 9 { &p.waits } else { to };
    // One that rang here before this one did all of what follows.
    if told.is_none() && to.rung.replace(to.rung.get() | bit(sig)) & bit(sig) != 0 { return; }
    // Stopping and going on take each other's place, whoever they wait for.
    let not = match sig { 18 => STOPS, 19..=22 => bit(18), _ => 0 };
    // One that still waits here did all of what follows: the other kind would have taken it away. Looking through all threads again only costs time.
    if not != 0 && told.is_some() && to.sent(sig) { return; }
    if not != 0 { for from in threads().map(|t| &t.waits).chain([&p.waits]) { p.forget(from, not); } }
    if let Some(t) = told { to.put(sig, t); }
    // A stopped program does nothing, not even end. Whoever wants it to go on does it for the program.
    if !matches!(sig, 9 | 18) || p.stopped.replace(0) == 0 { return; }
    threads().for_each(|t| t.wake_at.set(0));
    p.report.set(if sig == 18 { GOES_ON } else { 0 });
    if sig == 18 { tell(p, 6, 18); }
}
/// Tells the parent with signal 17 that a program ended by itself (1) or by a signal (2), stopped (5) or goes on (6).
fn tell(p: &Proc, how: i32, status: i32) {
    let Some(pp) = proc(p.ppid.get()).filter(|pp| pp.exited.get().is_none()) else { return };
    let a = pp.actions.borrow()[17];
    if how > 2 && (a.handler == 1 || a.flags & 1 != 0) { return; }
    signal_proc(&pp, 17, Told { more: status as u64, ..Told::by(how, p.pid) });
}
/// Whether nobody is left who could let a stopped program of this group go on: no living parent in the same session but outside the group.
fn orphaned(pgid: i32) -> bool {
    let all = PROCS.get();
    !all.values().filter(|p| p.pgid.get() == pgid && p.exited.get().is_none())
        .any(|p| all.get(&p.ppid.get()).is_some_and(|pp| pp.exited.get().is_none() && pp.pgid.get() != pgid && pp.sid.get() == p.sid.get()))
}
/// The groups of these programs, in order.
fn groups(all: &BTreeMap<i32, Rc<Proc>>, which: impl Fn(&Proc) -> bool) -> Vec<i32> {
    let mut v: Vec<i32> = all.values().filter(|p| which(p)).map(|p| p.pgid.get()).collect();
    v.sort_unstable();
    v.dedup();
    v
}
/// All groups with a stopped program in them, and all that aren't `orphaned`. Each is found in one walk, because many programs can end at once.
fn halted() -> Vec<i32> { groups(PROCS.get(), |p| p.stopped.get() != 0 && p.exited.get().is_none()) }
fn led() -> Vec<i32> { let all = &*PROCS.get(); groups(all, |p| p.exited.get().is_none() && all.get(&p.ppid.get()).is_some_and(|pp| pp.exited.get().is_none() && pp.pgid.get() != p.pgid.get() && pp.sid.get() == p.sid.get())) }
/// Says whether anybody living is in the group. Signal 0 only asks.
pub fn signal_group(pgid: i32, sig: i32, told: Told) -> bool {
    let to: Vec<_> = PROCS.get().values().filter(|p| pgid > 0 && p.pgid.get() == pgid && p.exited.get().is_none()).cloned().collect();
    to.iter().for_each(|p| signal_proc(p, sig, told));
    !to.is_empty()
}
/// The current program sends it to a group. Who lies outside its room gets nothing, though a program begins in the group of whoever made it: Linux lets that one through.
pub fn signal_own(pgid: i32, sig: i32, told: Told) -> bool {
    let me = cur();
    let to: Vec<_> = PROCS.get().values().filter(|p| pgid > 0 && p.pgid.get() == pgid && p.exited.get().is_none() && me.proc.room.holds(&p.room)).cloned().collect();
    to.iter().filter(|p| !spared(p, sig)).for_each(|p| signal_proc(p, sig, told));
    !to.is_empty()
}
/// Whether this signal of the current program is nothing to number 1 of a room: 9 and 19, from anybody in it. The others are dropped where it would act on them, `deliverable`.
pub fn spared(p: &Proc, sig: i32) -> bool { matches!(sig, 9 | 19) && p.is_first() && p.room.holds(&cur().proc.room) }

/// The program whose session this terminal belongs to: it leads the session, is alive and has the terminal. Nothing else says whose it is.
pub fn holder(t: &Rc<Tty>) -> Option<Rc<Proc>> { PROCS.get().values().find(|p| p.sid.get() == p.pid && p.exited.get().is_none() && p.has(t)).cloned() }
/// For a program that wants to read from its own terminal (`sig` 21) or change it (22) while another group is in front. Its group is sent
/// that signal, and the call begins again when it was acted on. 5: nobody could bring the group in front, or it doesn't want the signal and
/// can't read.
pub fn ask_front(t: &Rc<Tty>, sig: i32) -> Result<(), i32> {
    let me = cur();
    let (p, own) = (&me.proc, me.proc.pgid.get());
    if [0, own].contains(&t.pgrp.get()) || !p.has(t) { return Ok(()); }
    if me.mask.get() & 1 << (sig - 1) != 0 || p.actions.borrow()[sig as usize].handler == 1 { return if sig == 21 { Err(5) } else { Ok(()) }; }
    if orphaned(own) { return Err(5); }
    signal_group(own, sig, Told::SYSTEM);
    Err(crate::sys::RESTART)
}
/// Gives a terminal that is nobody's to a program that leads its session and has none.
pub fn take_terminal(p: &Proc, t: &Rc<Tty>) -> bool {
    if p.sid.get() != p.pid || p.tty.borrow().is_some() || holder(t).is_some() { return false; }
    *p.tty.borrow_mut() = Some(t.clone());
    t.pgrp.set(p.pgid.get());
    p.left.set(0);
    true
}
/// Takes the terminal from a whole session.
pub fn lose_terminal(sid: i32, t: &Rc<Tty>) {
    for p in PROCS.get().values().filter(|p| p.sid.get() == sid && p.has(t)) { drop(p.tty.take()); }
    if t.pty().is_some() { t.pgrp.set(0); }
}
/// The controlling end of a pseudo-terminal was closed. May run while a program ends; see `end_pty` in `fs.rs`.
pub fn hang_up(t: &Rc<Tty>) {
    let Some(p) = holder(t) else { return };
    p.left.set(t.pgrp.get());
    for s in [1, 18] { signal_proc(&p, s, Told::SYSTEM); }
    lose_terminal(p.pid, t);
}
/// A program ends. When it leads a session, that session's pseudo-terminal is nobody's from now on. Windows of the desktop go on: what was
/// started there with `&` may still print.
fn leave_terminal(p: &Proc) {
    let t = p.tty.take();
    if p.sid.get() != p.pid { return; }
    if let Some(t) = t.filter(|t| t.pty().is_some()) { signal_group(t.pgrp.get(), 1, Told::SYSTEM); lose_terminal(p.pid, &t); }
    for s in [1, 18] { signal_group(p.left.get(), s, Told::SYSTEM); }
}

/// Rings every alarm and timer whose time has come. However many rings were missed, a program gets one.
pub fn alarms() {
    let now = arch::now_ns();
    let alarm = |p: &Rc<Proc>| p.alarm.get().0 != 0 && p.alarm.get().0 <= now;
    let timer = |p: &Rc<Proc>| { let (real, used) = p.next.get(); real <= now || used != u64::MAX && used <= p.used() };
    let due = |p: &&Rc<Proc>| p.exited.get().is_none() && (alarm(p) || timer(p));
    for p in &PROCS.get().values().filter(due).cloned().collect::<Vec<_>>() {
        if timer(p) { p.ring(); }
        if !alarm(p) { continue; }
        let (at, every) = p.alarm.get();
        p.alarm.set(if every == 0 { (0, 0) } else { (at.saturating_add(((now - at) / every + 1).saturating_mul(every)), every) });
        signal_proc(p, 14, Told::SYSTEM);
    }
}

/// Ends every thread of the current program.
pub fn exit_all(status: i32) {
    let me = cur();
    if me.proc.ends.get().is_none() { me.proc.ends.set(Some(status)); }
    for t in TASKS.get().iter().filter(|t| Rc::ptr_eq(&t.proc, &me.proc)) { if t.killed.get().is_none() { t.killed.set(Some(status)); } }
}
/// Ends the current thread, and with the last one its program. Those that `exec` left behind don't count, though they may still be there.
pub fn exit_one(status: i32) { let t = cur(); if goes_on(&t.proc).is_some() { t.killed.set(Some(status)) } else { exit_all(status) } }
/// The current thread stops here for good. Nothing on its stack may still own anything.
pub fn exit_thread(status: i32) -> ! {
    finish(status);
    loop { yield_now(false); }
}
/// A thread of this program that goes on.
fn goes_on(p: &Proc) -> Option<&'static Rc<Task>> { TASKS.get().iter().find(|t| core::ptr::eq(&*t.proc, p) && !t.done.get() && t.killed.get().is_none() && t.tid != cur().tid) }
pub fn others(p: &Proc) -> bool { goes_on(p).is_some() }
/// Who takes over the children of a program that has ended: the nearest above it that wanted that, but nobody out of its room, or else number 1 of that. When that one ends, so do they.
fn adopter(p: &Proc) -> Option<(i32, i32)> {
    let mut above = proc(p.ppid.get());
    if p.is_first() { return None; }
    while let Some(a) = above {
        if !Rc::ptr_eq(&a.room, &p.room) { break; }
        if a.adopts.get() && let Some(t) = goes_on(&a) { return Some((a.pid, t.tid)); }
        above = proc(a.ppid.get());
    }
    let one = proc(p.room.first()?)?;
    let t = goes_on(&one)?;
    Some((one.pid, t.tid))
}
/// Number 1 of a room is gone: everything in it ends, also in rooms inside it, whatever it does. That is one walk, however many they are.
fn end_room(p: &Proc) {
    p.room.over.set(true);
    if p.room.living.get() == 0 { return; }
    for t in TASKS.get().iter().filter(|t| !t.done.get() && !core::ptr::eq(&*t.proc, p) && p.room.holds(&t.proc.room)) {
        if t.proc.ends.get().is_none() { t.proc.ends.set(Some(9)); }
        if t.killed.get().is_none() { t.killed.set(Some(9)); }
        t.wake_at.set(0);
    }
}
/// One less is living in these rooms. Number 1 of each in which nobody is left any more has waited for that, and is told of now.
fn leave_rooms(p: &Proc) {
    for r in core::iter::successors(Some(&p.room), |r| r.up.as_ref()) {
        r.living.set(r.living.get() - 1);
        if r.living.get() == 0 && r.over.get() && let Some(one) = r.first().filter(|n| *n != p.pid).and_then(proc) && let Some(s) = one.exited.get() { ended(&one, s); }
    }
}
/// The signals that children of this program asked for, all of them or those that one thread made. Each number once for each program: a second one would be
/// lost behind the first anyway.
fn mourners(p: &Proc, maker: Option<i32>) -> Vec<(Rc<Proc>, i32)> {
    let all = TASKS.get().iter().filter(|t| t.dies.get() != 0 && !t.done.get() && t.proc.ppid.get() == p.pid && maker.is_none_or(|m| t.proc.maker.get() == m));
    BTreeMap::from_iter(all.map(|t| ((t.proc.pid, t.dies.get()), t.proc.clone()))).into_iter().map(|((_, sig), p)| (p, sig)).collect()
}
/// A program has ended: its parent hears of it, and if that never asks, nothing is kept.
fn ended(p: &Proc, status: i32) {
    let wanted = proc(p.ppid.get()).is_some_and(|pp| { let a = pp.actions.borrow()[17]; pp.exited.get().is_none() && a.handler != 1 && a.flags & 2 == 0 });
    if status & 127 == 0 { tell(p, 1, status >> 8 & 255) } else { tell(p, 2, status & 127) }
    if !wanted { PROCS.get().remove(&p.pid); }
}
fn finish(status: i32) {
    let t = cur();
    if t.clear_tid.get() != 0 {
        let _ = mem::put(t.clear_tid.get(), 0u32);
        crate::sys::futex_wake(t.clear_tid.get(), u32::MAX);
    }
    let p = t.proc.clone();
    p.threads.set(p.threads.get() - 1);
    p.parent_waits.set(false);
    // Let go of memory and files now; a waiting parent only needs the exit status.
    let empty = PARKED.get().get_or_insert_with(|| (Rc::new(RefCell::new(Space { cr3: mem::kernel_cr3(), regions: Vec::new(), brk0: 0, brk: 0, clock: false, pages: (0, 0), shy: false })), Files::default()));
    arch::load_cr3(mem::kernel_cr3());
    *t.space.borrow_mut() = empty.0.clone();
    // Files are let go only when no table of them is in use: the last end of a pseudo-terminal reaches other programs.
    let had = t.files.replace(empty.1.clone());
    // What the program is said to have open is a thread's that goes on. This one's own would stay open for nobody.
    let of = p.files.borrow().as_ref().is_some_and(|f| Rc::ptr_eq(f, &had));
    let old = if of { goes_on(&p).and_then(|o| p.files.replace(Some(o.files()))) } else { None };
    drop((had, old));
    if Rc::ptr_eq(&p.base.borrow(), &t.base()) && let Some(o) = goes_on(&p) { let b = o.base(); drop(p.base.replace(b)); }
    // Here and not at the end of the round: thousands of lists let go of at once would leave the sound card waiting.
    let bounds = t.bounds();
    drop(t.filters.take());
    // Another thread counts as the maker of what this one made. If none goes on, the last one tells all children, once.
    if let Some(heir) = goes_on(&p) {
        let all = mourners(&p, Some(t.tid));
        for c in PROCS.get().values().filter(|c| c.ppid.get() == p.pid && c.maker.get() == t.tid) { c.maker.set(heir.tid); }
        for (c, sig) in all { signal_proc(&c, sig, Told::by(0, p.pid)); }
    }
    if p.threads.get() == 0 {
        let status = p.ends.get().unwrap_or(status);
        p.bounds.set(bounds);
        t.drop_timers();
        p.most.set(p.most());
        *p.space.borrow_mut() = None;
        drop(p.files.take());
        // Groups with a stopped program that somebody can still let go on. This end can change that only for its own group and its children's, and mostly
        // nothing is stopped in those.
        let mut held = halted();
        if !held.is_empty() { let own = groups(PROCS.get(), |c| c.ppid.get() == p.pid || c.pid == p.pid); held.retain(|g| own.binary_search(g).is_ok()); }
        if !held.is_empty() { let led = led(); held.retain(|g| led.binary_search(g).is_ok()); }
        leave_terminal(&p);
        for n in p.locked.take() { if let Some(n) = n.upgrade() { n.unlock(Owner::Proc(p.pid)); } }
        crate::desktop::program_gone(&p);
        p.exited.set(Some(status));
        let all = mourners(&p, None);
        let kids: Vec<_> = PROCS.get().values().filter(|c| c.ppid.get() == p.pid).cloned().collect();
        let (pid, tid) = if kids.is_empty() { None } else { adopter(&p) }.unwrap_or((0, 0));
        for c in &kids { (c.ppid.set(pid), c.maker.set(tid)); }
        PROCS.get().retain(|_, c| c.exited.get().is_none() || c.ppid.get() != 0);
        for (c, sig) in all { signal_proc(&c, sig, Told::by(0, p.pid)); }
        if pid != 0 { for c in &kids { if let Some(s) = c.told() { ended(c, s); } } }
        // Nobody would ever let these go on again.
        if !held.is_empty() {
            let (still, led) = (halted(), led());
            held.retain(|g| still.binary_search(g).is_ok() && led.binary_search(g).is_err());
            let to: Vec<_> = PROCS.get().values().filter(|c| c.exited.get().is_none() && held.binary_search(&c.pgid.get()).is_ok()).cloned().collect();
            for c in to { for s in [1, 18] { signal_proc(&c, s, Told::SYSTEM); } }
        }
        // It isn't among the living any more, and that is counted before anybody asks.
        if p.is_first() { p.room.living.set(p.room.living.get() - 1); end_room(&p); p.room.living.set(p.room.living.get() + 1); }
        leave_rooms(&p);
        if p.told().is_some() { ended(&p, status); }
    }
    t.done.set(true);
}
static PARKED: Global<Option<(SpaceRef, Files)>> = Global::new(None);
pub fn reap(pid: i32) { PROCS.get().remove(&pid); }

/// A signal that the thread can't put off: it goes to its handler now. No: there is none, or it doesn't want to hear of it, and then the program ends.
fn forced(sig: i32, told: Told) -> bool {
    let t = cur();
    let hears = t.proc.actions.borrow()[sig as usize].handler > 1 && t.mask.get() & bit(sig) == 0;
    if hears { t.waits.put_first(sig, told); t.broke.set(bit(sig)); }
    hears
}
/// A filter over its own calls said no to call `n`, and that this ends it, or that signal 31 tells it.
pub fn forbidden(n: u64, told: Option<Told>) {
    if told.is_some_and(|t| forced(31, t)) { return; }
    let p = &cur().proc;
    log_passing!("[axiom] {} (pid {}) ended by its own filter at system call {n}", p.plain_name(), p.pid);
    let story = format!("{} tried something it had forbidden itself and was closed. AXIOM and your other programs are fine.", p.name());
    // A browser has a program for each page, and those say nothing. One that a shell started says it in the terminal: a person's has a group of its own, and a script's has as its parent whoever began the session.
    if (p.pgid.get() == p.pid || p.ppid.get() == p.sid.get()) && let Some(tty) = &*p.tty.borrow() { tty.write(format!("\n{story}\n").as_bytes()); }
    *p.story.borrow_mut() = story;
    exit_all(31);
}
/// A program did something impossible. Its own handler gets a chance; otherwise only
/// that program ends, and the console says why.
pub fn fault(f: &Frame, sig: i32, what: &str, told: Told) {
    let t = cur();
    if forced(sig, told) { return; }
    let addr = if f.vec == 14 { arch::read_cr2() } else { 0 };
    log_passing!("[axiom] {} (pid {}) fault vec {} err {:#x} rip {:#x} addr {:#x} rsp {:#x}", t.proc.plain_name(), t.proc.pid, f.vec, f.err, f.rip, addr, f.rsp);
    close(sig, what);
}
/// For a program that can't go on because there is no memory, neither for it nor for telling it.
pub fn no_memory() {
    log_passing!("[axiom] {} (pid {}): no memory left", cur().proc.plain_name(), cur().proc.pid);
    close(9, "needed more memory than this computer has left");
}
fn close(sig: i32, what: &str) {
    let p = &cur().proc;
    let story = format!("{} {what} and was closed. AXIOM and your other programs are fine.", p.name());
    if let Some(tty) = &*p.tty.borrow() { tty.write(format!("\n{story}\n").as_bytes()); }
    *p.story.borrow_mut() = story;
    exit_all(sig);
}

/// Starts a program for the kernel, attached to `tty`. Without one, what it prints goes nowhere.
pub fn spawn(path: &str, args: &[String], cwd: &str, tty: Option<&Rc<Tty>>) -> Result<Rc<Proc>, String> {
    let base = Rc::new(Base { cwd: RefCell::new(cwd.into()), umask: Cell::new(0o22), void: Cell::new(false) });
    let p = new_proc(0, None, base.clone(), None);
    let fail = |m: String| { reap(p.pid); Err(m) };
    *p.tty.borrow_mut() = tty.cloned();
    let Some(space) = Space::new() else { return fail("There isn't enough free memory.".into()) };
    let f = tty.map_or_else(crate::fs::open_null, crate::fs::open_tty);
    let files: Files = Rc::new(RefCell::new((0..3).map(|_| Some(Fd { file: f.clone(), cloexec: false })).collect()));
    let t = add(p.pid, p.clone(), Rc::new(RefCell::new(space)), files, base, Frame::default());
    let mut argv = vec![crate::name::raw(path)];
    argv.extend(args.iter().map(|a| crate::name::raw(a)));
    // What programs only put aside to be faster next time isn't kept: there can be more of it than room on the save disk.
    // The last one is for GTK 3: it crashed at the first key when the X server had XInput and not yet XKEYBOARD, unless it kept to X11's own events.
    let env = ["PATH=/bin:/usr/bin:/programs:/usr/local/bin:/usr/games", "HOME=/home", "TERM=xterm-256color", "USER=root", "SHELL=/bin/sh", "DISPLAY=:0", "XDG_CACHE_HOME=/var/tmp/cache", "GDK_CORE_DEVICE_EVENTS=1"].iter().copied()
        // Text is UTF-8. Only with the C library's file about letters there: without it, some programs complain.
        .chain(crate::fs::lookup("/usr/lib/locale/C.utf8/LC_CTYPE").is_ok().then_some("LANG=C.UTF-8")).map(|s| s.as_bytes().to_vec()).collect();
    let before = CUR.get().replace(t.clone());
    let r = crate::exec::exec(crate::fs::Way::from(&t.base().cwd.borrow(), path, Eyes::KERNEL), argv, env, t.frame());
    *CUR.get() = before;
    arch::load_cr3(mem::kernel_cr3());
    match r {
        // It got as far as being a program and found no room for its first words. It has no place to go on from, so it may never have a turn.
        Ok(()) if t.killed.get().is_some() => { t.done.set(true); fail("There isn't enough free memory.".into()) }
        Ok(()) => { p.first.set(true); p.pgid.set(p.pid); p.sid.set(p.pid); if let Some(t) = tty { t.pgrp.set(p.pid); } Ok(p) }
        Err((_, why)) => { t.done.set(true); fail(why) }
    }
}
