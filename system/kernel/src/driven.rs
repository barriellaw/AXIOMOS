//! Says what is on the screen and what AXIOM has taken in, on the second serial line, to whoever started this virtual computer and asked for that (101).
//! Without `opt/axiom/driven` from outside, that line is dead. What is said on it never gets into the log.
use crate::{arch::{self, Global, inb, outb}, desktop, mem, ps2};
use alloc::{collections::VecDeque, format, string::String, vec::Vec};
mod words;
pub use words::quoted;
use words::{Ask, Lines, answer, ask};

const PORT: u16 = 0x2F8;
/// The longest answer. More never waits here, because nothing is read while an answer isn't out.
const MOST_OUT: usize = 64 << 10;
/// How long `settled` waits before it says what is missing.
const PATIENCE: u64 = 5_000_000_000;
/// A question about when all is settled. `quiet`: how many looks in a row found nothing to wait for, `seen` what had been taken in at the last one, and `drawn` how often the screen had been drawn when nothing else was missing.
struct Due { but: Vec<u64>, until: u64, quiet: u32, seen: [u64; 2], drawn: Option<u64> }
struct Driven { lines: Lines, out: VecDeque<u8>, due: Option<Due> }
static DRIVEN: Global<Option<Driven>> = Global::new(None);
/// Goes up with every look, so that what a program did since the last one can be told.
static ROUND: Global<u64> = Global::new(1);
pub fn round() -> u64 { *ROUND.get() }

/// Whether somebody outside asks.
pub fn on() -> bool { DRIVEN.get().is_some() }
/// `how`: what the setting says. `lose N` makes the kernel lose the Nth press, for the test of what is said then.
pub fn init(how: Option<Vec<u8>>) {
    let Some(how) = how else { return };
    // 115,200 bits a second, eight at a time, without interrupts. The queues are on and empty: the firmware used this port, and what was sent to it isn't for AXIOM.
    for (at, v) in [(1, 0), (3, 0x80), (0, 1), (1, 0), (3, 3), (2, 0xC7), (4, 3)] { outb(PORT + at, v); }
    if inb(PORT + 5) == 0xFF { return; }
    for _ in 0..4096 { if inb(PORT + 5) & 1 == 0 { break; } inb(PORT); }
    if let Some(n) = core::str::from_utf8(&how).ok().and_then(|h| h.strip_prefix("lose ")?.trim().parse().ok()) { ps2::lose(n); }
    *DRIVEN.get() = Some(Driven { lines: Lines::default(), out: b"axiom driven 1\n".iter().copied().collect(), due: None });
}
/// Once a round, after the programs had their turn: before it, one that has just printed would look as if all were done. Never waits for the port.
/// True while there is more to do at once.
pub fn poll() -> bool {
    let Some(d) = DRIVEN.get() else { return false };
    let more = look(d);
    *ROUND.get() += 1;
    more
}
fn look(d: &mut Driven) -> bool {
    if let Some(due) = &mut d.due && let Some(said) = settled(due) { d.due = None; say(&mut d.out, said); }
    // One question after the other. Until its answer is out, the next one waits with the virtual computer.
    for _ in 0..16 {
        if !d.out.is_empty() || d.due.is_some() || inb(PORT + 5) & 1 == 0 { break; }
        let Some(line) = d.lines.take(inb(PORT)) else { continue };
        let said = match line.map_err(|()| "this question is too long").and_then(|l| ask(&l)) {
            Err(why) => format!("no: {why}"),
            Ok(Ask::Settled(but)) => { d.due = Some(Due { but, until: arch::now_ns() + PATIENCE, quiet: 0, seen: [0; 2], drawn: None }); break; }
            Ok(Ask::Screen) => desktop::screen(),
            Ok(Ask::Took) => { let (t, (x, y)) = (ps2::took(), desktop::pointer()); format!("moves {} downs {} ups {} wheels {} keys {} lost {} at {x} {y}", t.moves, t.downs, t.ups, t.wheels, t.keys, t.lost) }
            // The others need next to nothing, and there is never more than one answer.
            Ok(Ask::Windows) if mem::scarce(4 * MOST_OUT) => "no: there isn't enough free memory to say it".into(),
            Ok(Ask::Windows) => desktop::windows(),
            Ok(Ask::Echo(n)) => format!("{n}"),
            Ok(Ask::Front) => desktop::front().map_or("no: there is no window in front".into(), |id| format!("{id}")),
            Ok(Ask::Memory) => { let (free, all) = mem::usage(); format!("free {} of {} MB, heap {} MB", free >> 20, all >> 20, mem::heap_bytes() >> 20) }
        };
        say(&mut d.out, said);
    }
    let mut moved = false;
    for _ in 0..16 {
        if d.out.is_empty() || inb(PORT + 5) & 0x20 == 0 { break; }
        moved = true;
        // Its queue is empty now, and takes this many.
        for b in d.out.drain(..d.out.len().min(16)) { outb(PORT, b); }
    }
    // When nobody takes it, AXIOM may rest all the same.
    moved && !d.out.is_empty()
}
fn say(out: &mut VecDeque<u8>, text: String) {
    let a = answer(&text);
    if a.len() > MOST_OUT { out.extend(answer("no: the answer is too long").bytes()); } else { out.extend(a.bytes()); }
}
/// The answer, once there is one.
fn settled(due: &mut Due) -> Option<String> {
    if crate::leaving() { return Some("no: AXIOM is turning off".into()); }
    let seen = [ps2::took().all(), desktop::events_seen()];
    let mut why = desktop::unsettled(&due.but);
    if why.is_some() || seen != due.seen { due.drawn = None; }
    // One that doesn't count, or the Monitor, may have something new to draw all the time. Whatever was to be drawn by now is in the next drawing.
    if why.is_none() {
        let from = due.drawn.unwrap_or(desktop::drawn());
        if desktop::undrawn() && from == desktop::drawn() { due.drawn = Some(from); why = Some("the screen isn't drawn yet".into()); }
    }
    // Twice in a row, with a whole round in between in which nothing came in and nothing was drawn.
    due.quiet = if why.is_some() { 0 } else if seen == due.seen { due.quiet + 1 } else { 1 };
    due.seen = seen;
    if due.quiet >= 2 { return Some("yes".into()); }
    (arch::now_ns() >= due.until).then(|| format!("no: {}", why.unwrap_or("something comes in or is drawn all the time".into())))
}
