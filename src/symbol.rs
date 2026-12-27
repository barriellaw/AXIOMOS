//! Turns addresses inside the kernel into the names of its functions.
use std::{fs, path::Path};

/// `kernel::sys::call + 0x1a4` for an address in the kernel's instructions, otherwise nothing.
pub fn symbol(addr: u64) -> Option<String> { find(&fs::read(Path::new(crate::SYSTEM).join("axiom/kernel.elf")).ok()?, addr) }

fn find(b: &[u8], addr: u64) -> Option<String> {
    let u = |o: usize, n: usize| b.get(o..o.checked_add(n)?).map(|s| s.iter().rev().fold(0u64, |v, c| v << 8 | *c as u64));
    let text = |o: usize| b.get(o..).map(|s| String::from_utf8_lossy(s.split(|c| *c == 0).next().unwrap_or(&[])).into_owned());
    let (table, size, count, names) = (u(40, 8)? as usize, u(58, 2)? as usize, u(60, 2)? as usize, u(62, 2)? as usize);
    let part = |i: usize, o: usize, n: usize| u(table + i * size + o, n);
    let (names, mut code, mut list) = (part(names, 24, 8)? as usize, None, None);
    for i in 0..count {
        if part(i, 4, 4)? == 2 { list = Some(i); }
        if text(names + part(i, 0, 4)? as usize)? == ".text" { code = Some(i); }
    }
    let (code, list) = (code?, list?);
    let start = part(code, 16, 8)?;
    if addr < start || addr >= start + part(code, 32, 8)? { return None; }
    let (from, len, strings) = (part(list, 24, 8)? as usize, part(list, 32, 8)? as usize, part(part(list, 40, 4)? as usize, 24, 8)? as usize);
    // Names that come from assembly, such as _start, have no type (0); functions have type 2.
    let best = (0..len / 24).map(|i| from + i * 24).filter_map(|e| Some((u(e + 8, 8)?, u(e + 4, 1)? & 15, u(e + 6, 2)? as usize, u(e, 4)? as usize)))
        .filter(|(at, kind, place, name)| *at <= addr && matches!(kind, 0 | 2) && *place == code && *name != 0).max_by_key(|s| (s.0, s.1))?;
    Some(format!("{} + {:#x}", readable(&text(strings + best.3)?), addr - best.0))
}

/// Rust's older way of writing names: `_ZN`, parts with their length in front, a hash, `E`.
fn readable(name: &str) -> String {
    let parts = || {
        let (mut s, mut out) = (name.strip_prefix("_ZN")?, vec![]);
        while !s.starts_with('E') {
            let n = s.find(|c: char| !c.is_ascii_digit())?;
            let len: usize = s[..n].parse().ok()?;
            out.push(s.get(n..n + len)?);
            s = &s[n + len..];
        }
        if out.last().is_some_and(|h| h.len() == 17 && h.starts_with('h')) { out.pop(); }
        Some(out.into_iter().map(plain).collect::<Vec<_>>().join("::"))
    };
    parts().unwrap_or(name.into())
}
/// Signs a name can't hold are written as `$LT$` for `<`, `$u7b$` for `{` and so on.
fn plain(part: &str) -> String {
    let mut s = part.strip_prefix('_').filter(|p| p.starts_with('$')).unwrap_or(part).replace("..", "::");
    for (a, b) in [("$LT$", "<"), ("$GT$", ">"), ("$LP$", "("), ("$RP$", ")"), ("$C$", ","), ("$RF$", "&"), ("$BP$", "*"), ("$SP$", "@")] { s = s.replace(a, b); }
    let mut out = String::new();
    while let Some((before, rest)) = s.split_once("$u") {
        let sign = rest.split_once('$').and_then(|(n, r)| Some((char::from_u32(u32::from_str_radix(n, 16).ok()?)?, r.to_string())));
        let Some((c, r)) = sign else { break };
        out += before;
        out.push(c);
        s = r;
    }
    out + &s
}

/// How the kernel's own line about a panic begins. A program can print the last two words too.
const PANIC: &str = "[axiom] KERNEL PANIC: ";
/// And its line about a start that went well.
const READY: &str = "[axiom] kernel ready: ";
/// What to tell a person after the window closed, when its log says that the kernel stopped. `names`: the
/// kernel is the one built here, so its addresses can be named.
pub fn last_words(text: &str, names: bool) -> Option<String> {
    // After a crash it starts again, and can crash again: the last one counts.
    let lines: Vec<&str> = text.lines().collect();
    let after = &lines[lines.iter().rposition(|l| l.starts_with(PANIC))?..];
    let what = if after.iter().any(|l| l.starts_with(READY)) { "AXIOM had a fault in its kernel and started again." } else { "AXIOM stopped because of a fault in its kernel." };
    Some(format!("{what} What it said is in target/axiom-last.log.\n{}", if names { explain(text) } else { String::new() }))
}
/// When what AXIOM printed holds a kernel panic: which functions its addresses belong to. Of several, the last one's.
pub fn explain(text: &str) -> String {
    let Some((_, t)) = text.rsplit_once(PANIC) else { return String::new() };
    let hex = |s: &str| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok();
    let name = |a: u64| symbol(a).unwrap_or("not in the kernel's instructions".into());
    let mut out = String::from("The kernel stopped");
    if let Some(a) = t.lines().find(|l| l.starts_with("trap ")).and_then(|l| hex(l.split_once(" at ")?.1.split(' ').next()?)) { out += &format!(" at {a:#x} {}", name(a)); }
    if let Some((_, l)) = t.split_once("[axiom] called from: ") {
        // A return address is the one after the call. When the call never returns that can
        // already be the next function, so the name comes from the byte before.
        for a in l.lines().next().unwrap_or("").split_whitespace().filter_map(hex) { out += &format!("\n  called from {a:#x} {}", name(a - 1)); }
    }
    out + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses_get_names() {
        let b = fs::read(Path::new(crate::SYSTEM).join("axiom/kernel.elf")).unwrap();
        let entry = u64::from_le_bytes(b[24..32].try_into().unwrap());
        assert_eq!(symbol(entry).unwrap(), "_start + 0x0");
        assert_eq!((symbol(0), symbol(u64::MAX), symbol(0xffff_ffff_8000_0000 - 1)), (None, None, None));
        assert_eq!(find(&b[..100], entry), None);
    }
    #[test]
    fn last_words_say_whether_it_went_on() {
        let crash = "[axiom] kernel ready: 1 files\n[axiom] KERNEL PANIC: panicked at x:\ntrap 14\n[axiom] restarting: port\n";
        assert_eq!(last_words("[axiom] kernel ready: 1 files\n", false), None);
        assert!(last_words(crash, false).unwrap().starts_with("AXIOM stopped because of a fault in its kernel. What it said is in target/axiom-last.log.\n"));
        assert!(last_words(&format!("{crash}Starting AXIOM...\n[axiom] kernel ready: 1 files\n"), false).unwrap().starts_with("AXIOM had a fault in its kernel and started again. What it said is in target/axiom-last.log.\n"));
        // The second crash is the one it didn't come back from, and the one to name.
        let twice = last_words(&format!("{crash}Starting AXIOM...\n{}", crash.replace("trap 14", "trap 14 err 0x0 at 0x77")), true).unwrap();
        assert!(twice.starts_with("AXIOM stopped because") && twice.contains("The kernel stopped at 0x77 "), "{twice}");
    }
    #[test]
    fn names_are_readable() {
        for (from, to) in [("_ZN6kernel3sys4call17h0123456789abcdefE", "kernel::sys::call"), ("_ZN6kernel3sys4call28_$u7b$$u7b$closure$u7d$$u7d$17h0123456789abcdefE", "kernel::sys::call::{{closure}}"),
            ("_ZN53_$LT$kernel..tty..Log$u20$as$u20$core..fmt..Write$GT$9write_str17h0123456789abcdefE", "<kernel::tty::Log as core::fmt::Write>::write_str"), ("syscall_entry", "syscall_entry"), ("_ZN99x", "_ZN99x")] {
            assert_eq!(readable(from), to);
        }
    }
}
