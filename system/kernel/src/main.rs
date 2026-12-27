//! The AXIOM kernel.
#![no_std]
#![no_main]
extern crate alloc;
mod acpi;
mod clock;
mod arch;
mod blk;
#[path = "../../bootinfo.rs"]
mod bootinfo;
mod desktop;
mod dev;
mod exec;
mod fs;
#[path = "../../font/draw.rs"]
mod draw;
mod gfx;
mod lazy;
#[path = "../../list.rs"]
mod list;
mod lock;
mod mem;
mod net;
mod notes;
mod pci;
mod ps2;
mod save;
mod sys;
mod task;
mod term;
mod tty;
mod virtio;
mod sock;
mod wait;
use alloc::{string::ToString, vec, vec::Vec};
use arch::Global;
use bootinfo::*;

core::arch::global_asm!(".global _start", "_start:", "lea rsp, [rip + BOOT_STACK + 65536]", "xor ebp, ebp", "call {m}", m = sym start);
#[repr(align(16))] struct Boot(#[allow(dead_code)] [u8; 65536]);
#[unsafe(no_mangle)] static mut BOOT_STACK: Boot = Boot([0; 65536]);
static INFO: Global<Option<BootInfo>> = Global::new(None);
static PANICKED: Global<bool> = Global::new(false);
static SCRIPTED: Global<bool> = Global::new(false);
/// The ports for turning off and restarting, worked out at the start so that a crashed kernel can still use them.
static POWER: Global<acpi::Power> = Global::new(acpi::Power { off: None, reset: None });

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
    desktop::letter();
    save::init();
    fs::name_computer();
    log!("[axiom] kernel ready: {count} files, {} MB free, screen {}x{}", mem::usage().0 >> 20, b.width, b.height);
    if setting("opt/axiom/crash").is_some() { *SCRIPTED.get() = true; crash_on_purpose(); }
    if setting("opt/axiom/disktest").is_some() { *SCRIPTED.get() = true; blk::self_check(); power(false); }
    let mut script = None;
    if let Some(s) = setting("opt/axiom/script") {
        *SCRIPTED.get() = true;
        fs::put("/tmp/script", s);
        let t = tty::Tty::new(tty::Screen::Serial, 80, 25);
        match task::spawn("/axiom/shell", &vec!["/tmp/script".to_string()], "/home", &t) { Ok(p) => script = Some((p, t)), Err(e) => { log!("[axiom] script: {e}"); power(false); } }
    } else { desktop::welcome(); }
    loop {
        desktop::tick();
        save::tick();
        task::alarms();
        clock::check();
        let more = dev::poll();
        let busy = task::run_all() || more;
        if let Some((p, t)) = &script {
            while let Some(c) = tty::serial_read() { t.input(&[c]); }
            if let Some(s) = p.exited.get() { sys::log_declined(); log!("[axiom] script finished with {}", s >> 8); power(false); }
        }
        if !busy { arch::idle(); }
    }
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
    *tty::SENT.get() = 0; // each way tried has to be said
    let ways = *POWER.get();
    if restart {
        if let Some((port, value)) = ways.reset {
            log!("[axiom] restarting: ACPI tables, port {port:#x}, value {value:#x}");
            arch::outb(port, value);
            pause();
        }
        // Where most PCs have it. It takes the two writes.
        log!("[axiom] restarting: port 0xcf9, value 0x6");
        arch::outb(0xCF9, 2);
        arch::outb(0x80, 0);
        arch::outb(0xCF9, 6);
        pause();
        log!("[axiom] restarting: triple fault");
        arch::triple_fault()
    }
    if let Some(sleep) = ways.off { turn_off(sleep); }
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
    let end = arch::rdtsc() + 3 * INFO.get().map_or(0, |b| b.tsc_hz);
    while arch::rdtsc() < end { core::hint::spin_loop(); }
}

/// For the test that checks how a crash is reported. Only someone outside the virtual computer
/// can ask for it.
#[inline(never)]
fn crash_on_purpose() {
    unsafe { (0xFFFF_B000_0000_0000 as *const u8).read_volatile(); }
    log!("[axiom] the crash didn't happen");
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

#[panic_handler]
fn panic(i: &core::panic::PanicInfo) -> ! {
    *tty::SENT.get() = 0; // however full the log is, this has to get out
    log!("[axiom] KERNEL PANIC: {i}");
    // A second panic while reporting the first must not start all over again.
    if core::mem::replace(PANICKED.get(), true) { arch::halt_forever(); }
    log_callers();
    // So that a test's computer doesn't stay on.
    if *SCRIPTED.get() && let Some(sleep) = POWER.get().off { turn_off(sleep); }
    desktop::panic_screen(&i.to_string());
    arch::halt_forever()
}
