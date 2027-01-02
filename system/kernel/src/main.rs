//! The AXIOM kernel.
#![no_std]
#![no_main]
extern crate alloc;
mod acpi;
#[path = "../../apps.rs"]
mod apps;
mod clock;
mod arch;
mod blk;
#[path = "../../bootinfo.rs"]
mod bootinfo;
mod desktop;
mod dev;
mod driven;
mod exec;
mod filter;
mod fs;
#[path = "../../font/draw.rs"]
mod draw;
mod gfx;
#[path = "../../kept.rs"]
#[allow(dead_code)]
mod kept;
mod lazy;
#[path = "../../keys.rs"]
#[allow(dead_code)]
mod keys;
#[path = "../../list.rs"]
mod list;
mod lock;
mod mem;
mod name;
mod net;
mod notes;
mod pci;
mod ps2;
mod random;
mod rooms;
mod save;
mod settings;
mod signal;
mod snd;
mod sys;
mod sys32;
mod task;
mod term;
mod tty;
mod virtio;
mod sock;
mod wait;
#[path = "../../zone.rs"]
#[allow(dead_code)]
mod zone;
use alloc::{format, rc::Rc, string::ToString, vec, vec::Vec};
use arch::Global;
use bootinfo::*;

core::arch::global_asm!(".global _start", "_start:", "lea rsp, [rip + BOOT_STACK + 65536]", "xor ebp, ebp", "call {m}", m = sym start);
#[repr(align(16))] struct Boot(#[allow(dead_code)] [u8; 65536]);
#[unsafe(no_mangle)] static mut BOOT_STACK: Boot = Boot([0; 65536]);
static INFO: Global<Option<BootInfo>> = Global::new(None);
/// How many times: reporting a panic can panic too.
static PANICKED: Global<u32> = Global::new(0);
/// The crash a test asked for, if AXIOM is to restart after it, though it runs a script.
static ASKED: Global<Option<Crash>> = Global::new(None);
#[derive(Clone, Copy, PartialEq)]
enum Crash { Once, Later, Twice, Full }
static SCRIPTED: Global<bool> = Global::new(false);
/// The ports for turning off and restarting, worked out at the start so that a crashed kernel can still use them.
static POWER: Global<acpi::Power> = Global::new(acpi::Power { off: None, reset: None });

/// Whether this is a safe start: someone asked for one, or three starts in a row failed. What the desktop can do without stays off.
pub fn safe() -> bool { INFO.get().as_ref().is_some_and(|b| b.flags & SAFE != 0) }

/// Settings the virtual computer passes in (used by the tests to run a script).
fn setting(name: &str) -> Option<Vec<u8>> {
    let sel = |n: u16| arch::outw(0x510, n);
    let rd = || arch::inb(0x511);
    sel(0);
    if [rd(), rd(), rd(), rd()] != *b"QEMU" { return None; }
    sel(0x19);
    let n = u32::from_be_bytes([rd(), rd(), rd(), rd()]);
    for _ in 0..n.min(512) {
        let size = u32::from_be_bytes([rd(), rd(), rd(), rd()]);
        let id = u16::from_be_bytes([rd(), rd()]);
        (rd(), rd());
        let raw: Vec<u8> = (0..56).map(|_| rd()).collect();
        if raw.split(|b| *b == 0).next() == Some(name.as_bytes()) { sel(id); return Some((0..size).map(|_| rd()).collect()); }
    }
    None
}

extern "C" fn start(b: *const BootInfo) -> ! {
    let b = unsafe { *b };
    tty::keep(&b);
    arch::init(b.tsc_hz);
    // The information block sits in the loader's memory: reach everything through the
    // kernel's own view from here on, because the loader's low mapping goes away.
    let screen = mem::init(&b);
    *INFO.get() = Some(b);
    let clocks = find_power(&b);
    // Whoever is waiting for a script to end wants to know at once when something stops the start.
    *SCRIPTED.get() = setting("opt/axiom/script").is_some();
    // Tests make the loader's figure, and later the rate in use, wrong by so many percent.
    let percent = |name| setting(name).and_then(|s| core::str::from_utf8(&s).ok()?.trim().parse::<u64>().ok()).filter(|p| (1..=1000).contains(p));
    clock::init(clocks, b.tsc_hz * percent("opt/axiom/tsc").unwrap_or(100) / 100, percent("opt/axiom/drift"));
    desktop::init(screen, b.width as i32, b.height as i32, b.stride as usize, b.bgr != 0);
    dev::disks();
    random::init(b.epoch, setting("opt/axiom/moments").and_then(|s| core::str::from_utf8(&s).ok()?.trim().parse().ok()));
    let bytes = |p: u64, n: u64| if n == 0 { &[][..] } else { unsafe { core::slice::from_raw_parts(mem::p2v(p), n as usize) } };
    let mut count = 0;
    let started = if b.list_len != 0 {
        lazy::init(bytes(b.list, b.list_len)).is_some_and(|l| fs::init(b.epoch, l.inspect(|_| count += 1).map(|(p, f)| (p, fs::Data::Later(f)))).is_ok())
    } else {
        let files = unsafe { core::slice::from_raw_parts(mem::p2v(b.files) as *const BootFile, b.file_count as usize) };
        count = files.len();
        fs::init(b.epoch, files.iter().map(|f| (core::str::from_utf8(bytes(f.path, f.path_len)).unwrap_or("/lost"), fs::Data::Disk(bytes(f.data, f.len))))).is_ok()
    };
    if !started { cannot_start(); }
    ps2::init();
    dev::network();
    dev::sound();
    desktop::letter();
    settings::given(setting("opt/axiom/zone"));
    save::init();
    settings::init();
    random::keep();
    fs::name_computer();
    let before = tty::last_start();
    let mut written = false;
    if let Some((end, early, text)) = before {
        let how = match end {
            kept::STARTING => "AXIOM didn't get as far as its desktop.", kept::DESKTOP => "AXIOM was cut short while it ran.", kept::CRASHED => "AXIOM crashed.",
            // Stopping on purpose sets the count to 0, and this start has made it 1.
            _ if early > 1 => "AXIOM was stopped on purpose, but didn't start the next time.", _ => "AXIOM was stopped on purpose.",
        };
        let ((y, m, d), minute) = (clock::date(fs::unix_ns() / 1_000_000_000), fs::unix_ns() / 60_000_000_000);
        let head = format!("{how} Noted at the start after it, {y}-{m:02}-{d:02} {:02}:{:02} UTC. What it said last:\n", minute / 60 % 24, minute % 60);
        let (path, all) = ("/var/log/last-start.txt", [head.as_bytes(), text].concat());
        // A start that ended in the loader said nothing, and the file may still hold what an earlier one said.
        // When the save disk is full nothing more is saved, so this may never be what fills it.
        written = !text.is_empty() && save::space(path).is_none_or(|(free, _)| all.len() as u64 <= free / 8) && fs::put(path, all);
        log!("[axiom] last start: state {end}, {} bytes kept, {early} early", text.len());
    } else { log!("[axiom] last start: nothing kept"); }
    log!("[axiom] kernel ready: {count} files, {} MB free, screen {}x{}", mem::usage().0 >> 20, b.width, b.height);
    if let Some(how) = setting("opt/axiom/crash") {
        // These crash one start, and the one after it finds out. Any other word: crash and turn off.
        let how = match &how[..] { b"once" => Crash::Once, b"later" => Crash::Later, b"twice" => Crash::Twice, b"full" => Crash::Full, _ => { *SCRIPTED.get() = true; crash_on_purpose(); return power(false) } };
        if before.is_none() {
            *ASKED.get() = Some(how);
            if how == Crash::Full { use_up(); }
            if how != Crash::Later { crash_on_purpose(); }
        }
    }
    if let Some(how) = setting("opt/axiom/hurt") {
        *SCRIPTED.get() = true;
        mem::hurt(&how);
        log!("[axiom] hurt: nothing stopped it");
        power(false);
    }
    if setting("opt/axiom/tone").is_some() { *SCRIPTED.get() = true; snd::tone(); power(false); }
    if setting("opt/axiom/disktest").is_some() { *SCRIPTED.get() = true; blk::self_check(); power(false); }
    if setting("opt/axiom/knowntest").is_some() {
        *SCRIPTED.get() = true;
        for (part, check) in crypto::known::ALL { match check() { Ok(()) => log!("[axiom] known {part}: right"), Err(what) => log!("[axiom] known {part}: wrong: {what}") } }
        power(false);
    }
    driven::init(setting("opt/axiom/driven"));
    let mut script = None;
    if let Some(s) = setting("opt/axiom/script") {
        *SCRIPTED.get() = true;
        fs::put("/tmp/script", s);
        let t = tty::Tty::new(tty::Screen::Serial, 80, 25);
        match task::spawn("/axiom/shell", &vec!["/tmp/script".to_string()], "/home", Some(&t)) { Ok(p) => script = Some((p, t)), Err(e) => { log_passing!("[axiom] script: {e}"); power(false); } }
    } else {
        // First, so that its sockets are there for whatever the desktop starts.
        SERVICES.get().wanted = true;
        start_services();
        desktop::welcome();
    }
    let mut unexpected = script.is_none() && before.is_some_and(|(end, early, _)| end != kept::ON_PURPOSE || early > 1);
    let mut safely = script.is_none() && safe();
    let (mut settled, since) = (false, arch::now_ns());
    loop {
        desktop::tick();
        services();
        if *ASKED.get() == Some(Crash::Later) { crash_on_purpose(); }
        save::tick();
        random::tick();
        // Not before the first round, whose windows would cover it, and what `save` has to say.
        if core::mem::take(&mut unexpected) {
            let place = if written { " What it said last is in /var/log/last-start.txt." } else { "" };
            desktop::message("AXIOM stopped unexpectedly", &format!("AXIOM stopped unexpectedly last time.{place}"));
        }
        if core::mem::take(&mut safely) { desktop::message("Safe start", "This is a safe start. The network is off, and the size of the screen wasn't changed. Restart AXIOM to start it the usual way."); }
        if !settled && arch::now_ns() - since > 60_000_000_000 { settled = true; tty::settled(); }
        task::alarms();
        clock::check();
        let more = dev::poll();
        let busy = task::run_all() || more;
        let busy = driven::poll() || busy;
        if let Some((p, t)) = &script {
            while let Some(c) = tty::serial_read() { t.input(&[c]); }
            if let Some(s) = p.exited.get() { sys::log_declined(); log!("[axiom] script finished with {}", s >> 8); power(false); }
        }
        if !busy { arch::idle(); }
    }
}

/// The program that starts services (63), and how AXIOM turns off: not before they had time to end.
struct Services { /** Not when a script runs, nor after it was given up. */ wanted: bool, watcher: Option<Rc<task::Proc>>, /** When it ended or couldn't be started, the last few times. */ ends: Vec<u64>, /** Not to be started before. */ rest: u64, leaving: Option<Leaving> }
/// `asks`: the person gets to hear when something can't be saved.
#[derive(Clone, Copy)]
struct Leaving { restart: bool, asks: bool, since: u64, told: bool }
static SERVICES: Global<Services> = Global::new(Services { wanted: false, watcher: None, ends: Vec::new(), rest: 0, leaving: None });
const LEAVING: &str = "AXIOM is turning off";

fn start_services() {
    let own = if safe() { vec!["watch".to_string(), "--own".to_string()] } else { vec!["watch".to_string()] };
    match task::spawn("/axiom/services", &own, "/", None) {
        // Whatever it starts has the mark from it, and nobody can take it off.
        Ok(p) => { p.service.set(true); SERVICES.get().watcher = Some(p); }
        Err(why) => {
            log!("[axiom] services: can't be started");
            log_passing!("[axiom] services: {why}");
            // Too little memory is no fault of the watcher's: that is tried for as long as it takes.
            if !mem::tight(0) { services_ended(); }
            SERVICES.get().rest = arch::now_ns() + 5_000_000_000;
        }
    }
}
fn services_ended() { let ends = &mut SERVICES.get().ends; ends.push(arch::now_ns()); if ends.len() > 6 { ends.remove(0); } }
/// Whether nobody could answer a question that this program asks: it belongs to a script or a service.
pub fn alone(p: &task::Proc) -> bool { *SCRIPTED.get() || p.service.get() }
/// The watcher itself, not what it started.
pub fn is_watcher(p: &task::Proc) -> bool { SERVICES.get().watcher.as_ref().is_some_and(|w| w.pid == p.pid) }
/// Whether AXIOM is turning off. What is typed or clicked now would be lost without a question.
pub fn leaving() -> bool { SERVICES.get().leaving.is_some() }
/// Turns AXIOM off, or restarts it, once its services have ended or had 15 seconds. A later call only changes which of the two it is.
/// Without services it doesn't come back.
pub fn leave(restart: bool, asks: bool) {
    let s = SERVICES.get();
    if let Some(l) = &mut s.leaving { l.restart = restart; return; }
    if s.watcher.is_none() && !marked(0) { power(restart); }
    s.leaving = Some(Leaving { restart, asks, since: arch::now_ns(), told: false });
    if let Some(p) = &s.watcher { task::signal_proc(p, 15, signal::Told::SYSTEM); }
}
/// Sends a signal to the watcher and everything it started, wherever it went. Says whether anybody is there; signal 0 only asks.
fn marked(sig: i32) -> bool {
    let all = task::procs().into_iter().filter(|p| p.service.get() && p.exited.get().is_none());
    all.inspect(|p| task::signal_proc(p, sig, signal::Told::SYSTEM)).count() > 0
}
/// Looks after the watcher in each round.
fn services() {
    let now = arch::now_ns();
    let s = SERVICES.get();
    if let Some(status) = s.watcher.as_ref().and_then(|p| p.exited.get()) {
        s.watcher = None;
        if s.leaving.is_none() {
            log!("[axiom] services: ended with {} by signal {}", status >> 8, status & 127);
            services_ended();
        }
    }
    let leaving = s.leaving;
    if let Some(l) = leaving {
        let late = now - l.since > 15_000_000_000;
        if (s.watcher.is_none() && !marked(9)) || late {
            // Services wrote until now. What can't be kept is said while there is still somebody to say it to.
            if !l.asks || save::may_stop() { power(l.restart); }
            SERVICES.get().leaving = None;
            desktop::take_back(LEAVING);
        } else if !l.told && now - l.since > 1_000_000_000 {
            SERVICES.get().leaving = Some(Leaving { told: true, ..l });
            desktop::message(LEAVING, "AXIOM is turning off. It waits for its services to finish.");
        }
        return;
    }
    // A new one couldn't wait for the old one's children, and would start a second copy of each.
    if !s.wanted || s.watcher.is_some() || marked(9) || now < s.rest { return; }
    if s.ends.len() == 6 && now - s.ends[0] < 60_000_000_000 {
        s.wanted = false;
        log!("[axiom] services: given up after six ends in a minute");
        return;
    }
    start_services();
}

/// Without its files AXIOM can't do anything.
fn cannot_start() -> ! {
    log!("[axiom] AXIOM could not start: the start-up disk can't be read.");
    if *SCRIPTED.get() { power(false); }
    desktop::stop_screen("AXIOM could not start", "The start-up disk can't be read.", "Turn the computer off and on again. If this comes back, the disk or its copy of AXIOM is damaged.");
    arch::halt_forever()
}

/// Turns the computer off, or restarts it, through its firmware.
pub fn power(restart: bool) -> ! {
    let _ = save::now();
    snd::last_words();
    tty::state(kept::ON_PURPOSE);
    *tty::SENT.get() = 0; // each way tried has to be said
    if restart { restart_now(false) }
    if let Some(sleep) = POWER.get().off { turn_off(sleep); }
    // What the firmware is asked next shouldn't return. If it does, this stays on the screen.
    desktop::stop_screen("AXIOM has stopped", "You can turn the computer off now.", "");
    log!("[axiom] turning off: the firmware");
    let b = INFO.get().unwrap();
    arch::load_cr3(b.boot_cr3);
    unsafe {
        let rt = *((b.system_table + 88) as *const u64);
        let f: extern "efiapi" fn(u32, usize, usize, usize) = core::mem::transmute(*((rt + 104) as *const usize));
        f(2, 0, 0, 0);
    }
    arch::halt_forever()
}

/// Every way there is, one after the other. The next start reads what is kept in memory, and a reset throws away what is only in the
/// processor: nothing may be said between `wbinvd` and the reset. After a second crash nothing is said at all.
fn restart_now(crashed: bool) -> ! {
    let say = |way: core::fmt::Arguments| if *PANICKED.get() < 2 { log!("[axiom] restarting: {way}"); };
    let tables = || if let Some((port, value)) = POWER.get().reset {
        say(format_args!("ACPI tables, port {port:#x}, value {value:#x}"));
        arch::wbinvd();
        arch::outb(port, value);
        pause();
    };
    // Bit 3 of this port asks for the power to go off and on, and then nothing is kept. After a crash the way without it comes first.
    let late = crashed && POWER.get().reset.is_some_and(|(port, value)| port == 0xCF9 && value & 8 != 0);
    if !late { tables(); }
    // Where most PCs have it. It takes the two writes.
    say(format_args!("port 0xcf9, value 0x6"));
    arch::wbinvd();
    arch::outb(0xCF9, 2);
    arch::outb(0x80, 0);
    arch::outb(0xCF9, 6);
    pause();
    if late { tables(); }
    say(format_args!("triple fault"));
    arch::wbinvd();
    arch::triple_fault()
}

/// How this computer turns off and restarts, from the firmware's tables.
fn find_power(b: &BootInfo) -> acpi::Clocks {
    let read = |at: u64, len: usize| mem::firmware(b, at, len);
    let found: Vec<&str> = if b.acpi == 0 { Vec::new() } else { acpi::tables(&read, b.acpi).filter_map(|t| core::str::from_utf8(&t[..4]).ok()).collect() };
    log!("[axiom] ACPI tables: {}", if found.is_empty() { "none".to_string() } else { found.join(" ") });
    if b.acpi == 0 { return acpi::Clocks::default(); }
    *POWER.get() = acpi::power(&read, b.acpi);
    acpi::clocks(&read, b.acpi)
}

/// Turns off through the registers the tables name. Returns if that did nothing.
fn turn_off(s: acpi::Sleep) {
    // Some computers listen only once ACPI has been switched on.
    if let Some((port, value)) = s.switch && arch::inw(s.a) & 1 == 0 {
        log!("[axiom] turning off: switching ACPI on, port {port:#x}, value {value:#x}");
        arch::outb(port, value);
        let end = arch::rdtsc() + 3 * INFO.get().map_or(0, |b| b.tsc_hz);
        while arch::inw(s.a) & 1 == 0 && arch::rdtsc() < end {}
    }
    // Nothing that happened before may wake the computer again: no event counts, and what was noted is wiped.
    for (port, len) in s.events.into_iter().flatten() {
        for i in 0..len as u16 / 2 {
            arch::outb(port + len as u16 / 2 + i, 0);
            arch::outb(port + i, 0xFF);
        }
    }
    // A bit is wiped by writing it back.
    for port in s.status.into_iter().flatten() { arch::outw(port, arch::inw(port)); }
    // Which sleep, and go, leaving the register's other bits as they are.
    let word = |port: u16, value: u8| arch::inw(port) & !(7 << 10) | (value as u16) << 10 | 1 << 13;
    let first = word(s.a, s.values.0);
    log!("[axiom] turning off: ACPI tables, port {:#x}, value {first:#x}", s.a);
    arch::outw(s.a, first);
    if let Some(b) = s.b { arch::outw(b, word(b, s.values.1)); }
    pause();
}
/// Time for the computer to do as it was told. Interrupts are off, so the processor's counter is all there is.
fn pause() {
    let end = arch::rdtsc() + 3 * arch::rate();
    while arch::rdtsc() < end { core::hint::spin_loop(); }
}

/// For the test that checks how a crash is reported. Only someone outside the virtual computer
/// can ask for it.
#[inline(never)]
fn crash_on_purpose() {
    unsafe { (0xFFFF_B000_0000_0000 as *const u8).read_volatile(); }
    log!("[axiom] the crash didn't happen");
}

/// Takes all memory there is, down to the last few bytes, for the test that crashes without any.
fn use_up() {
    let mut n = 1 << 20;
    while n > 0 {
        let mut v = Vec::<u8>::new();
        if v.try_reserve_exact(n).is_ok() { core::mem::forget(core::hint::black_box(v)); } else { n /= 2; }
    }
}

/// Logs the return addresses on the stack in use, innermost first. A frame counts only when it
/// lies inside that stack: the last link is whatever the program had in rbp, and a bad read here
/// would panic again.
#[inline(always)]
fn log_callers() {
    let mut at: u64;
    unsafe { core::arch::asm!("mov {}, rbp", out(reg) at, options(nomem, nostack)); }
    let (boot, own) = (&raw const BOOT_STACK as u64, arch::kernel_stack());
    let stacks = [(boot, boot + 65536), (own.saturating_sub(task::STACK as u64), own)];
    let Some((low, top)) = stacks.into_iter().find(|s| at >= s.0 && at < s.1) else { return };
    use core::fmt::Write;
    let _ = write!(tty::Log, "[axiom] called from:");
    for _ in 0..16 {
        if at % 8 != 0 || at < low || at + 16 > top { break; }
        let [next, back] = unsafe { *(at as *const [u64; 2]) };
        let _ = write!(tty::Log, " {back:#x}");
        if next <= at { break; }
        at = next;
    }
    log!("");
}

/// Text that asks for no memory. What doesn't fit is left out.
struct Short([u8; 1024], usize);
impl core::fmt::Write for Short {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for b in s.bytes().take(self.0.len() - self.1) { self.0[self.1] = if b.is_ascii() { b } else { b'?' }; self.1 += 1; }
        Ok(())
    }
}
/// Time to read why, or until someone presses a key. Not at once: they may have been typing. A key held since then goes on
/// saying that it is down, and doesn't count either.
fn let_it_be_read() {
    let (from, second, mut held) = (arch::rdtsc(), arch::rate(), 0u128);
    loop {
        let gone = (arch::rdtsc() - from) / second;
        if gone >= 30 { return; }
        match ps2::raw() {
            Some((key, true)) if gone >= 2 && held & 1 << key == 0 => return,
            Some((key, true)) => held |= 1 << key,
            Some((key, false)) => held &= !(1 << key),
            None => {}
        }
        core::hint::spin_loop();
    }
}

/// Having no memory is one reason to come here, so nothing may ask for any. Files aren't saved: this could damage them.
#[panic_handler]
fn panic(i: &core::panic::PanicInfo) -> ! {
    let times = *PANICKED.get() + 1;
    *PANICKED.get() = times;
    if times > 2 { arch::halt_forever(); }
    // A crash while saying why. What says it may be what is broken, so not another word.
    if times == 2 { restart_now(true); }
    tty::state(kept::CRASHED);
    *tty::SENT.get() = 0; // however full the log is, this has to get out
    log!("[axiom] KERNEL PANIC: {i}");
    log_callers();
    if *ASKED.get() == Some(Crash::Twice) { crash_on_purpose(); }
    if !*SCRIPTED.get() {
        static WHY: Global<Short> = Global::new(Short([0; 1024], 0));
        use core::fmt::Write;
        let _ = write!(WHY.get(), "{i}");
        if desktop::panic_screen(core::str::from_utf8(&WHY.get().0[..WHY.get().1]).unwrap_or("")) { let_it_be_read(); }
    // So that a test's computer doesn't stay on.
    } else if ASKED.get().is_none() && let Some(sleep) = POWER.get().off { turn_off(sleep); }
    restart_now(true)
}
