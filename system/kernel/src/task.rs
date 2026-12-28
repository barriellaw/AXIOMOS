//! Running programs: threads, processes, taking turns, signals, starting and ending.
use alloc::{boxed::Box, collections::BTreeMap, format, rc::{Rc, Weak}, string::{String, ToString}, vec, vec::Vec};
use core::cell::{Cell, RefCell, UnsafeCell};
use crate::{arch::{self, Frame, Global}, fs::{Node, NodeRef, OpenRef}, lock::{Owner, Range}, log_passing, mem::{self, Space, SpaceRef}, tty::Tty};

#[derive(Clone)]
pub struct Fd { pub file: OpenRef, pub cloexec: bool }
pub type Files = Rc<RefCell<Vec<Option<Fd>>>>;
#[derive(Clone, Copy, Default)]
pub struct Action { pub handler: u64, pub flags: u64, pub restorer: u64, pub mask: u64 }

/// What all threads of one program share.
pub struct Proc {
    pub pid: i32, pub ppid: Cell<i32>, pub pgid: Cell<i32>, pub sid: Cell<i32>,
    pub cwd: RefCell<String>, pub exe: RefCell<String>, pub cmdline: RefCell<Vec<u8>>, pub umask: Cell<u32>,
    pub threads: Cell<u32>, pub exited: Cell<Option<i32>>, pub cpu_ns: Cell<u64>,
    pub tty: RefCell<Option<Rc<Tty>>>, pub actions: RefCell<Box<[Action; 65]>>, pub pending: Cell<u64>,
    pub space: RefCell<Option<SpaceRef>>, pub files: RefCell<Option<Files>>, pub parent_waits: Cell<bool>,
    /// When the program's alarm rings and how often it rings again, in nanoseconds since the start. 0 means off.
    pub alarm: Cell<(u64, u64)>,
    /// Whether its system calls go to the log.
    pub trace: Cell<bool>,
    /// The files it holds ranges of.
    pub locked: RefCell<Vec<Weak<Node>>>,
    /// Belongs to the watcher over services: what it starts, and what that starts, ends with it.
    pub service: Cell<bool>,
    /// Why it ended, in plain words, when it didn't end by itself.
    pub story: RefCell<String>,
    /// What the signal 17 that waits is about: the program that ended, 1 when it did so by itself or 2 by a signal, and its status or that signal.
    pub ended: Cell<(i32, i32, i32)>,
    /// The group that was in front of its terminal when that was closed. It hears of it when this program, the leader of the session, ends.
    left: Cell<i32>,
}
impl Proc {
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
    pub fn open_files(&self) -> Vec<(usize, String)> {
        self.files.borrow().as_ref().map(|f| f.borrow().iter().enumerate().filter_map(|(i, f)| f.as_ref().map(|f| (i, f.file.path.clone()))).collect()).unwrap_or_default()
    }
}

#[repr(C, align(16))]
struct Fx([u8; 512]);
pub struct Task {
    pub tid: i32, pub proc: Rc<Proc>,
    stack: Box<[u8]>, sp: Cell<u64>, fx: UnsafeCell<Box<Fx>>,
    pub fs: Cell<u64>, pub gs: Cell<u64>, pub mask: Cell<u64>, pub pending: Cell<u64>,
    pub killed: Cell<Option<i32>>, done: Cell<bool>, idle: Cell<bool>,
    pub clear_tid: Cell<u64>, pub altstack: Cell<(u64, u64)>, pub saved_mask: Cell<Option<u64>>,
    pub futex: Cell<u64>,
    /// Gets no turn before this time, unless a signal comes. See `doze`.
    pub wake_at: Cell<u64>,
    /// The range of a file it waits for.
    pub wants: RefCell<Option<(NodeRef, Range)>>, space: RefCell<SpaceRef>, files: RefCell<Files>,
}
static TASKS: Global<Vec<Rc<Task>>> = Global::new(Vec::new());
static PROCS: Global<BTreeMap<i32, Rc<Proc>>> = Global::new(BTreeMap::new());
static CUR: Global<Option<Rc<Task>>> = Global::new(None);
static SCHED_SP: Global<u64> = Global::new(0);
static SLICE: Global<u32> = Global::new(0);
static NEXT_PID: Global<i32> = Global::new(1);
pub const STACK: usize = 40 * 1024;

/// The thread being served. The reference is only for the current system call.
pub fn cur() -> &'static Task { unsafe { &*(&**CUR.get().as_ref().expect("no current task") as *const Task) } }
pub fn try_cur() -> Option<&'static Task> { CUR.get().is_some().then(cur) }
pub fn procs() -> Vec<Rc<Proc>> { PROCS.get().values().cloned().collect() }
pub fn proc(pid: i32) -> Option<Rc<Proc>> { PROCS.get().get(&pid).cloned() }
pub fn tasks() -> &'static Vec<Rc<Task>> { TASKS.get() }
pub fn new_pid() -> i32 { let n = NEXT_PID.get(); *n += 1; *n }

impl Task {
    pub fn space(&self) -> SpaceRef { self.space.borrow().clone() }
    pub fn files(&self) -> Files { self.files.borrow().clone() }
    pub fn set_space(&self, s: Space) {
        arch::load_cr3(s.cr3);
        let s = Rc::new(RefCell::new(s));
        *self.proc.space.borrow_mut() = Some(s.clone());
        *self.space.borrow_mut() = s;
    }
    pub fn unshare_files(&self) {
        let f = Rc::new(RefCell::new(self.files().borrow().clone()));
        *self.proc.files.borrow_mut() = Some(f.clone());
        *self.files.borrow_mut() = f;
    }
    pub fn raise(&self, sig: i32) { *SIGNALS.get() += 1; self.pending.set(self.pending.get() | 1 << (sig - 1)); }
    fn asleep(&self) -> bool { self.wake_at.get() != 0 && self.wake_at.get() > arch::now_ns() && self.killed.get().is_none() && self.deliverable() == 0 }
    /// Signals waiting that this thread is willing to take now.
    pub fn deliverable(&self) -> u64 {
        let all = (self.pending.get() | self.proc.pending.get()) & (!self.mask.get() | 1 << 8 | 1 << 18);
        let acts = self.proc.actions.borrow();
        let mut out = 0;
        for s in 1..=64 {
            if all & 1 << (s - 1) == 0 { continue; }
            let h = acts[s].handler;
            if h == 1 || h == 0 && matches!(s, 17 | 18 | 20 | 21 | 22 | 23 | 28) {
                // Ignored: forget it, so it doesn't interrupt anything.
                self.pending.set(self.pending.get() & !(1 << (s - 1)));
                self.proc.pending.set(self.proc.pending.get() & !(1 << (s - 1)));
            } else { out |= 1 << (s - 1); }
        }
        out
    }
    /// Waiting signals among `which`, blocked or not, and taking the first of them.
    pub fn waiting(&self, which: u64) -> u64 { (self.pending.get() | self.proc.pending.get()) & which }
    pub fn take(&self, which: u64) -> Option<u32> {
        let from = if self.pending.get() & which != 0 { &self.pending } else { &self.proc.pending };
        let n = (from.get() & which).trailing_zeros();
        if n == 64 { return None; }
        from.set(from.get() & !(1 << n));
        Some(n + 1)
    }
    pub fn fx(&self) -> &'static mut [u8; 512] { unsafe { &mut (*self.fx.get()).0 } }
    /// Resets floating point to its power-on state (a new program starts clean).
    pub fn fresh_fx(&self) { let f = self.fx(); f.fill(0); f[0] = 0x7F; f[1] = 3; f[24] = 0x80; f[25] = 0x1F; }
    pub fn load_fx(&self) { unsafe { core::arch::asm!("fxrstor64 [{}]", in(reg) self.fx().as_ptr()) } }
    pub fn save_fx(&self) { unsafe { core::arch::asm!("fxsave64 [{}]", in(reg) self.fx().as_mut_ptr()) } }
    pub fn set_bases(&self) { arch::wrmsr(0xC000_0100, self.fs.get()); arch::wrmsr(0xC000_0101, self.gs.get()); }
}

pub fn new_proc(ppid: i32, from: Option<&Proc>) -> Rc<Proc> {
    let pid = new_pid();
    let p = Rc::new(Proc {
        pid, ppid: Cell::new(ppid), pgid: Cell::new(from.map_or(pid, |f| f.pgid.get())), sid: Cell::new(from.map_or(pid, |f| f.sid.get())),
        cwd: RefCell::new(from.map_or("/home".into(), |f| f.cwd.borrow().clone())), exe: RefCell::new(from.map_or(String::new(), |f| f.exe.borrow().clone())),
        cmdline: RefCell::new(from.map_or(Vec::new(), |f| f.cmdline.borrow().clone())), umask: Cell::new(from.map_or(0o22, |f| f.umask.get())),
        threads: Cell::new(0), exited: Cell::new(None), cpu_ns: Cell::new(0), tty: RefCell::new(from.and_then(|f| f.tty.borrow().clone())),
        actions: RefCell::new(from.map_or(Box::new([Action::default(); 65]), |f| f.actions.borrow().clone())), pending: Cell::new(0),
        space: RefCell::new(None), files: RefCell::new(None), parent_waits: Cell::new(false), alarm: Cell::new((0, 0)), trace: Cell::new(from.is_some_and(|f| f.trace.get())), service: Cell::new(from.is_some_and(|f| f.service.get())), locked: RefCell::default(), story: RefCell::new(String::new()), ended: Cell::default(), left: Cell::new(0),
    });
    PROCS.get().insert(pid, p.clone());
    p
}
/// Adds a thread that will start in user mode with the registers in `frame`.
pub fn add(tid: i32, proc: Rc<Proc>, space: SpaceRef, files: Files, frame: Frame) -> Rc<Task> {
    let mut stack = vec![0u8; STACK].into_boxed_slice();
    let top = (stack.as_mut_ptr() as u64 + STACK as u64) & !15;
    let f = top - size_of::<Frame>() as u64;
    unsafe {
        *(f as *mut Frame) = frame;
        *((f - 8) as *mut u64) = arch::trap_return as *const () as u64;
    }
    proc.threads.set(proc.threads.get() + 1);
    *proc.space.borrow_mut() = Some(space.clone());
    *proc.files.borrow_mut() = Some(files.clone());
    let t = Rc::new(Task {
        tid, proc, stack, sp: Cell::new(f - 56), fx: UnsafeCell::new(Box::new(Fx([0; 512]))), fs: Cell::new(0), gs: Cell::new(0),
        mask: Cell::new(0), pending: Cell::new(0), killed: Cell::new(None), done: Cell::new(false), idle: Cell::new(false), clear_tid: Cell::new(0),
        altstack: Cell::new((0, 0)), saved_mask: Cell::new(None), futex: Cell::new(0), wake_at: Cell::new(0), wants: RefCell::new(None), space: RefCell::new(space), files: RefCell::new(files),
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
    for t in list.iter().filter(|t| !t.done.get() && !t.asleep()) {
        *CUR.get() = Some(t.clone());
        *SLICE.get() = 5;
        arch::set_kernel_stack((t.stack.as_ptr() as u64 + STACK as u64) & !15);
        let cr3 = t.space.borrow().borrow().cr3;
        arch::load_cr3(cr3);
        t.set_bases();
        t.load_fx();
        let t0 = arch::now_ns();
        unsafe { arch::switch_stack(SCHED_SP.get(), t.sp.get()) };
        t.save_fx();
        t.proc.cpu_ns.set(t.proc.cpu_ns.get() + arch::now_ns() - t0);
        *CUR.get() = None;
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
    if t.killed.get().is_some() || t.deliverable() != 0 { return Err(4); }
    yield_now(idle);
    if t.killed.get().is_some() || t.deliverable() != 0 { Err(4) } else { Ok(()) }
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
pub fn signal_proc(p: &Proc, sig: i32) { if sig > 0 { *SIGNALS.get() += 1; p.pending.set(p.pending.get() | 1 << (sig - 1)); } }
/// Says whether anybody living is in the group. Signal 0 only asks.
pub fn signal_group(pgid: i32, sig: i32) -> bool {
    let mut any = false;
    for p in PROCS.get().values().filter(|p| pgid > 0 && p.pgid.get() == pgid && p.exited.get().is_none()) { any = true; signal_proc(p, sig); }
    any
}

/// The program whose session this terminal belongs to: it leads the session, is alive and has the terminal. Nothing else says whose it is.
pub fn holder(t: &Rc<Tty>) -> Option<Rc<Proc>> { PROCS.get().values().find(|p| p.sid.get() == p.pid && p.exited.get().is_none() && p.has(t)).cloned() }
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
    for s in [1, 18] { signal_proc(&p, s); }
    lose_terminal(p.pid, t);
}
/// A program ends. When it leads a session, that session's pseudo-terminal is nobody's from now on. Windows of the desktop go on: what was
/// started there with `&` may still print.
fn leave_terminal(p: &Proc) {
    let t = p.tty.take();
    if p.sid.get() != p.pid { return; }
    if let Some(t) = t.filter(|t| t.pty().is_some()) { signal_group(t.pgrp.get(), 1); lose_terminal(p.pid, &t); }
    for s in [1, 18] { signal_group(p.left.get(), s); }
}

/// Rings every alarm whose time has come. However many rings were missed, a program gets one.
pub fn alarms() {
    let now = arch::now_ns();
    for p in PROCS.get().values().filter(|p| p.exited.get().is_none()) {
        let (at, every) = p.alarm.get();
        if at == 0 || now < at { continue; }
        p.alarm.set(if every == 0 { (0, 0) } else { (at.saturating_add(((now - at) / every + 1).saturating_mul(every)), every) });
        signal_proc(p, 14);
    }
}

/// Ends every thread of the current program.
pub fn exit_all(status: i32) {
    let me = cur();
    for t in TASKS.get().iter().filter(|t| Rc::ptr_eq(&t.proc, &me.proc)) { if t.killed.get().is_none() { t.killed.set(Some(status)); } }
}
/// The current thread stops here for good. Nothing on its stack may still own anything.
pub fn exit_thread(status: i32) -> ! {
    finish(status);
    loop { yield_now(false); }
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
    let empty = PARKED.get().get_or_insert_with(|| (Rc::new(RefCell::new(Space { cr3: mem::kernel_cr3(), regions: Vec::new(), brk0: 0, brk: 0, clock: false })), Files::default()));
    arch::load_cr3(mem::kernel_cr3());
    *t.space.borrow_mut() = empty.0.clone();
    // Files are let go only when no table of them is in use: the last end of a pseudo-terminal reaches other programs.
    drop(t.files.replace(empty.1.clone()));
    if p.threads.get() == 0 {
        *p.space.borrow_mut() = None;
        drop(p.files.take());
        leave_terminal(&p);
        for n in p.locked.take() { if let Some(n) = n.upgrade() { n.unlock(Owner::Proc(p.pid)); } }
        crate::desktop::program_gone(p.pid);
        p.exited.set(Some(status));
        for c in PROCS.get().values().filter(|c| c.ppid.get() == p.pid) { c.ppid.set(0); }
        PROCS.get().retain(|_, c| c.exited.get().is_none() || c.ppid.get() != 0);
        match proc(p.ppid.get()) {
            Some(pp) if pp.exited.get().is_none() => {
                let a = pp.actions.borrow()[17];
                if a.handler == 1 || a.flags & 2 != 0 { PROCS.get().remove(&p.pid); }
                if pp.pending.get() & 1 << 16 == 0 { pp.ended.set(if status & 127 == 0 { (p.pid, 1, status >> 8 & 255) } else { (p.pid, 2, status & 127) }); }
                signal_proc(&pp, 17);
            }
            _ => { PROCS.get().remove(&p.pid); }
        }
    }
    t.done.set(true);
}
static PARKED: Global<Option<(SpaceRef, Files)>> = Global::new(None);
pub fn reap(pid: i32) { PROCS.get().remove(&pid); }

/// A program did something impossible. Its own handler gets a chance; otherwise only
/// that program ends, and the console says why.
pub fn fault(f: &Frame, sig: i32, what: &str) {
    let t = cur();
    let a = t.proc.actions.borrow()[sig as usize];
    if a.handler > 1 && t.mask.get() & 1 << (sig - 1) == 0 { t.raise(sig); return; }
    let addr = if f.vec == 14 { arch::read_cr2() } else { 0 };
    log_passing!("[axiom] {} (pid {}) fault vec {} err {:#x} rip {:#x} addr {:#x} rsp {:#x}", t.proc.plain_name(), t.proc.pid, f.vec, f.err, f.rip, addr, f.rsp);
    let story = format!("{} {what} and was closed. AXIOM and your other programs are fine.", t.proc.name());
    if let Some(tty) = &*t.proc.tty.borrow() { tty.write(format!("\n{story}\n").as_bytes()); }
    *t.proc.story.borrow_mut() = story;
    exit_all(sig);
}

/// Starts a program for the kernel, attached to `tty`. Without one, what it prints goes nowhere.
pub fn spawn(path: &str, args: &[String], cwd: &str, tty: Option<&Rc<Tty>>) -> Result<Rc<Proc>, String> {
    let p = new_proc(0, None);
    let fail = |m: String| { reap(p.pid); Err(m) };
    *p.cwd.borrow_mut() = cwd.into();
    *p.tty.borrow_mut() = tty.cloned();
    let Some(space) = Space::new() else { return fail("There isn't enough free memory.".into()) };
    let f = tty.map_or_else(crate::fs::open_null, crate::fs::open_tty);
    let files: Files = Rc::new(RefCell::new((0..3).map(|_| Some(Fd { file: f.clone(), cloexec: false })).collect()));
    let t = add(p.pid, p.clone(), Rc::new(RefCell::new(space)), files, Frame::default());
    let mut argv = vec![crate::name::raw(path)];
    argv.extend(args.iter().map(|a| crate::name::raw(a)));
    // What programs only put aside to be faster next time isn't kept: there can be more of it than room on the save disk.
    // The last one is for GTK 3. Where XInput is there and XKEYBOARD isn't, it crashes at the first key unless it keeps to X11's own events.
    let env = ["PATH=/bin:/usr/bin:/programs:/usr/local/bin:/usr/games", "HOME=/home", "TERM=xterm-256color", "USER=root", "SHELL=/bin/sh", "DISPLAY=:0", "XDG_CACHE_HOME=/var/tmp/cache", "GDK_CORE_DEVICE_EVENTS=1"].iter().copied()
        // Text is UTF-8. Only with the C library's file about letters there: without it, some programs complain.
        .chain(crate::fs::lookup("/usr/lib/locale/C.utf8/LC_CTYPE").is_ok().then_some("LANG=C.UTF-8")).map(|s| s.as_bytes().to_vec()).collect();
    let before = CUR.get().replace(t.clone());
    let r = crate::exec::exec(path, argv, env, t.frame());
    *CUR.get() = before;
    arch::load_cr3(mem::kernel_cr3());
    match r {
        Ok(()) => { p.pgid.set(p.pid); p.sid.set(p.pid); if let Some(t) = tty { t.pgrp.set(p.pid); } Ok(p) }
        Err((_, why)) => { t.done.set(true); fail(why) }
    }
}
