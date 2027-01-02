//! Throws damaged kept memory at `system/kept.rs`, which the loader and the kernel share. Needs no QEMU.
#[path = "../system/kept.rs"]
#[allow(dead_code)]
mod kept;
use kept::*;

const WORDS: usize = LEN / 8;
/// Memory as a restart may leave it: any bytes at all, looked at as what is kept there.
fn seen(m: &mut [u64; WORDS]) -> &mut Kept { unsafe { &mut *(m.as_mut_ptr() as *mut Kept) } }
fn memory(fill: impl FnMut(usize) -> u64) -> Box<[u64; WORDS]> { (0..WORDS).map(fill).collect::<Vec<_>>().try_into().unwrap() }
/// Memory with some lines in it, as a start leaves it.
fn used() -> Box<[u64; WORDS]> {
    let mut m = memory(|_| 0);
    let k = seen(&mut m);
    k.format();
    for b in b"[axiom] kernel ready\n[axiom] KERNEL PANIC: panicked\n" { k.add(*b); }
    k.state = 4;
    m
}
fn text(k: &Kept) -> String { let mut out = Box::new([0; RING]); let n = k.text(&mut out); String::from_utf8(out[..n].to_vec()).unwrap() }
/// Neither side believes it, and asking how many starts failed doesn't change it.
fn refused(what: &str, m: &mut Box<[u64; WORDS]>) {
    let before = m.clone();
    assert!(!seen(m).sound(), "believed: {what}");
    assert_eq!(seen(m).starting(), None, "{what}");
    assert!(*m == before, "changed: {what}");
}

#[test]
fn damaged_kept_memory_is_not_believed() {
    assert_eq!(size_of::<Kept>(), LEN);
    assert!(seen(&mut used()).sound());
    refused("zeroes", &mut memory(|_| 0));
    refused("ones", &mut memory(|_| u64::MAX));
    let mut r = 0x9E37_79B9_7F4A_7C15u64;
    for n in 0..200 {
        let mut noise = || { r ^= r << 13; r ^= r >> 7; r ^= r << 17; r };
        refused(&format!("noise {n}"), &mut memory(|_| noise()));
        // The same with the right mark, so that the other checks have something to do.
        refused(&format!("marked noise {n}"), &mut memory(|i| if i == 0 { MARK } else { noise() }));
    }
    let fields: [(&str, fn(&mut Kept)); 11] = [
        ("mark", |k| k.mark ^= 1), ("state 0", |k| k.state = 0), ("state 5", |k| k.state = 5), ("state", |k| k.state = u32::MAX), ("early", |k| k.early = 4), ("early", |k| k.early = u32::MAX),
        ("last 5", |k| k.last = 5), ("last", |k| k.last = u32::MAX), ("end", |k| k.end = (1 << 40) + 1), ("end", |k| k.end = u64::MAX), ("sum", |k| k.sum ^= 1 << 31),
    ];
    for (what, spoil) in fields { let mut m = used(); spoil(seen(&mut m)); refused(what, &mut m); }
    for at in (0..RING).step_by(97) { let mut m = used(); seen(&mut m).ring[at] ^= 0x10; refused(&format!("ring byte {at}"), &mut m); }
}

#[test]
fn a_full_ring_keeps_the_last_lines() {
    let mut m = memory(|_| 0x5555_5555_5555_5555);
    let k = seen(&mut m);
    k.format();
    assert!(k.sound() && text(k).is_empty());
    let (mut all, mut n) = (String::new(), 0);
    while all.len() < 200_000 {
        let line = format!("[axiom] line {n}, which is {} long\n", "very ".repeat(n % 7));
        for b in line.bytes() { k.add(b); if k.end % 1000 == 0 { assert!(k.sound(), "after {}", k.end); } }
        all += &line;
        n += 1;
        let t = text(k);
        assert!(all.ends_with(&t) && t.starts_with("[axiom] line ") && t.ends_with(&line), "line {n}");
        // Everything while it fits, and later only one cut line less.
        assert!(if all.len() <= RING { t.len() == all.len() } else { t.len() > RING - 80 }, "line {n}: {} of {}", t.len(), all.len());
    }
    // One line longer than the ring has no beginning to show from.
    for _ in 0..RING + 5 { k.add(b'x'); }
    assert_eq!(text(k), "x".repeat(RING));
    k.empty();
    assert!(k.sound() && k.end == 0 && text(k).is_empty());
}

#[test]
fn starts_are_counted() {
    let mut m = memory(|_| 0);
    let k = seen(&mut m);
    k.format();
    assert_eq!((k.state, k.early, k.last), (1, 1, 0));
    let mut was = 1;
    for (failed, stored, next) in [(1, 2, 4), (2, 3, 1), (3, 3, 4), (3, 3, 2), (3, 3, 3)] {
        assert_eq!(k.starting(), Some(failed));
        assert_eq!((k.state, k.early, k.last), (1, stored, was));
        k.empty();
        assert_eq!((k.state, k.early, k.last), (1, stored, 0));
        k.state = next;
        was = next;
        assert!(k.sound());
    }
    // The desktop came: from here on it counts anew.
    k.early = 0;
    assert_eq!((k.starting(), k.early, k.last), (Some(0), 1, 3));
}
/// The text is the last kernel's, however many starts have ended in the loader since.
#[test]
fn a_text_stays_with_the_start_that_said_it() {
    let mut m = used();
    let k = seen(&mut m);
    let said = text(k);
    for stored in [2, 3, 3] {
        k.starting().unwrap();
        assert_eq!((k.state, k.early, k.last, text(k) == said, k.sound()), (1, stored, 4, true, true));
    }
    k.empty();
    k.starting().unwrap();
    assert_eq!((k.last, text(k).len()), (1, 0));
}
/// What is kept goes into a file, so lines that hold a name, a person's words or an address on a network have a macro of their own.
/// Some of these are only said just before AXIOM turns off, where a test inside AXIOM can't see the difference.
#[test]
fn lines_with_names_have_their_own_macro() {
    let (mut folders, mut all) = (vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/system/kernel/src"))], String::new());
    while let Some(f) = folders.pop() {
        for e in std::fs::read_dir(f).unwrap() { let p = e.unwrap().path(); if p.is_dir() { folders.push(p); } else { all += &std::fs::read_to_string(p).unwrap(); } }
    }
    for what in ["{name} was refused system call", "{name} was told yes to", "{} asked for unknown system call", "{} (pid {}) fault vec", "{} (pid {}) ended by signal", "Linux programs can't open windows: {e}", "script: {e}", "Notes can't open {}",
        "question: {}", "{says}", "network: {}{guess}, no gateway", "network: {}{guess}, gateway"] {
        let said: Vec<&str> = all.match_indices(&format!("[axiom] {what}")).map(|(i, _)| &all[..i]).collect();
        assert!(!said.is_empty() && said.iter().all(|before| before.ends_with("log_passing!(\"")), "{what}");
    }
    for line in all.lines().filter(|l| l.contains("log!(")) { assert!(!["plain_name", "{name}", "{text}", "{path", "{says", "short(", "dotted("].iter().any(|w| line.split_once("log!(").unwrap().1.contains(w)), "{line}"); }
}

#[test]
fn only_plain_letters_come_out() {
    let mut m = memory(|_| 0);
    let k = seen(&mut m);
    k.format();
    for b in "a\x1b[2J\r\n\t~ \x7f\0é\u{9b}z\n".bytes() { k.add(b); }
    assert_eq!(text(k), "a?[2J?\n?~ ??????z\n");
}
