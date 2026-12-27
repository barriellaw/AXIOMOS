//! The firmware's ACPI tables: finds one by name, and works out from them how to turn the computer off and restart it.
//! Everything in them is the firmware's word, so nothing is followed or used before it is checked. Nothing is imported
//! from the kernel: memory comes through a function, so that `tests/acpi_tables.rs` can hand it damaged tables.

/// Gives `len` bytes of physical memory at `at`, or nothing where tables may not be.
pub type Read<'a> = dyn Fn(u64, usize) -> Option<&'a [u8]> + 'a;

const LONGEST: usize = 1 << 20;
const HEADER: usize = 36;
const ENTRIES: usize = 128;

fn number(t: &[u8], at: usize, n: usize) -> Option<u64> { Some(t.get(at..at.checked_add(n)?)?.iter().rev().fold(0, |v, b| v << 8 | *b as u64)) }
fn sound(b: &[u8]) -> bool { b.iter().fold(0u8, |s, b| s.wrapping_add(*b)) == 0 }

/// The table at `at`, if it is all there and its sum is right.
fn whole<'a>(read: &Read<'a>, at: u64) -> Option<&'a [u8]> {
    let len = number(read(at, HEADER)?, 4, 4)? as usize;
    if !(HEADER..=LONGEST).contains(&len) { return None; }
    read(at, len).filter(|t| sound(t))
}
/// The root table, which lists the others, and how wide its addresses are.
fn root<'a>(read: &Read<'a>, rsdp: u64) -> Option<(&'a [u8], usize)> {
    let r = read(rsdp, 20)?;
    if &r[..8] != b"RSD PTR " || !sound(r) { return None; }
    let (at, wide, name) = if r[15] < 2 { (number(r, 16, 4)?, 4, b"RSDT") } else {
        let len = number(read(rsdp, 36)?, 20, 4)? as usize;
        if !(36..=256).contains(&len) || !sound(read(rsdp, len)?) { return None; }
        (number(read(rsdp, 36)?, 24, 8)?, 8, b"XSDT")
    };
    Some((whole(read, at)?, wide)).filter(|(t, _)| &t[..4] == name)
}
/// Every table the root lists that can be believed.
pub fn tables<'r, 'a>(read: &'r Read<'a>, rsdp: u64) -> impl Iterator<Item = &'a [u8]> + 'r {
    let (list, wide) = root(read, rsdp).map_or((&[][..], 8), |(t, wide)| (&t[HEADER..], wide));
    list.chunks_exact(wide).take(ENTRIES).filter_map(move |e| whole(read, number(e, 0, e.len())?))
}
/// The first table with this name.
pub fn table<'a>(read: &Read<'a>, rsdp: u64, name: &[u8; 4]) -> Option<&'a [u8]> { tables(read, rsdp).find(|t| &t[..4] == name) }

/// What turning off takes: the two registers (`b` may not be there), what to put in each, and how to switch ACPI on first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sleep {
    pub a: u16, pub b: Option<u16>, pub values: (u8, u8), pub switch: Option<(u16, u8)>,
    /// Where events that already happened are noted, and the blocks that say which events count (port, length in bytes:
    /// the first half notes, the second lets through). Left as they are, one could wake the computer at once.
    pub status: [Option<u16>; 2], pub events: [Option<(u16, u8)>; 2],
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Power { pub off: Option<Sleep>, pub reset: Option<(u16, u8)> }

/// The two values for "off" from the `_S5_` package of the small programs in the `DSDT`, which nothing here can run yet.
/// Nothing when there is none, or two that disagree: a wrong value can mean sleep.
pub fn sleep_values(code: &[u8]) -> Option<(u8, u8)> {
    let mut found = None;
    for (at, _) in code.windows(4).enumerate().filter(|(_, w)| w == b"_S5_") {
        let named = at >= 1 && code[at - 1] == 0x08 || at >= 2 && code[at - 1] == b'\\' && code[at - 2] == 0x08;
        let Some(here) = package(&code[at + 4..]).filter(|_| named) else { continue };
        if found.is_some_and(|f| f != here) { return None; }
        found = Some(here);
    }
    found
}
/// A package's first two elements, when both are small numbers.
fn package(b: &[u8]) -> Option<(u8, u8)> {
    if *b.first()? != 0x12 { return None; }
    // The package's length takes one to four bytes, as the top bits of the first say. Then comes the count.
    let mut at = 2 + (*b.get(1)? >> 6) as usize;
    if *b.get(at)? < 2 { return None; }
    at += 1;
    let mut value = || {
        let v = match *b.get(at)? { v @ (0 | 1) => v, 0x0A => { at += 1; *b.get(at)? } _ => return None };
        at += 1;
        (v < 8).then_some(v)
    };
    Some((value()?, value()?))
}

/// A port from a register described at `at` in the table: 12 bytes, of which the first says what kind of address follows.
fn described(t: &[u8], at: usize) -> Option<u16> {
    let r = t.get(at..at + 12)?;
    (r[0] == 1).then(|| number(r, 4, 8)).flatten().and_then(port)
}
fn port(v: u64) -> Option<u16> { u16::try_from(v).ok().filter(|p| *p != 0) }

/// Clocks whose rate is known, for checking the processor's counter: where the `HPET` lies in memory, and the port of the
/// ACPI timer with how many bits it counts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Clocks { pub hpet: Option<u64>, pub timer: Option<(u16, u32)> }

pub fn clocks<'a>(read: &Read<'a>, rsdp: u64) -> Clocks {
    // It will be written to, so only where a chipset puts it: below 4 GB and far above any memory.
    let hpet = table(read, rsdp, b"HPET").and_then(|t| (*t.get(40)? == 0).then(|| number(t, 44, 8)).flatten()).filter(|a| (0xF000_0000..0xFFFF_0000).contains(a) && a % 1024 == 0);
    let timer = table(read, rsdp, b"FACP").and_then(|f| {
        let bits = if number(f, 112, 4).unwrap_or(0) >> 8 & 1 != 0 { 32 } else { 24 };
        let at = described(f, 208).or_else(|| number(f, 76, 4).and_then(port))?;
        (f.get(91) == Some(&4)).then_some((at, bits))
    });
    Clocks { hpet, timer }
}

/// How to turn off and restart, as the `FACP` says.
pub fn power<'a>(read: &Read<'a>, rsdp: u64) -> Power {
    let Some(f) = table(read, rsdp, b"FACP") else { return Power::default() };
    let flags = number(f, 112, 4).unwrap_or(0);
    let reset = (flags >> 10 & 1 != 0).then(|| Some((described(f, 116)?, *f.get(128)?))).flatten();
    // Computers with "reduced hardware" have no such registers, whatever the fields say.
    let off = (flags >> 20 & 1 == 0).then(|| {
        let register = |new: usize, old: usize| described(f, new).or_else(|| number(f, old, 4).and_then(port));
        let code = number(f, 140, 8).filter(|a| *a != 0).or_else(|| number(f, 40, 4))?;
        let switch = number(f, 48, 4).and_then(port).zip(f.get(52).copied().filter(|v| *v != 0));
        let status = [register(148, 56), register(160, 60)];
        let block = |new: usize, old: usize, len: usize| register(new, old).zip(f.get(len).copied()).filter(|&(p, n)| n > 0 && p.checked_add(n as u16 - 1).is_some());
        let events = [block(220, 80, 92), block(232, 84, 93)];
        Some(Sleep { a: register(172, 64)?, b: register(184, 68), values: sleep_values(&whole(read, code).filter(|t| &t[..4] == b"DSDT")?[HEADER..])?, switch, status, events })
    }).flatten();
    Power { off, reset }
}
