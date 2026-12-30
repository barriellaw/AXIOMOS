//! The words on the line on which AXIOM says what is on its screen and what it has taken in (101). Imports nothing from the kernel: the workshop
//! speaks the same language, and `tests/driven.rs` throws nonsense at it.
#![allow(dead_code)] // the kernel answers, and the workshop asks
use alloc::{format, string::{String, ToString}, vec::Vec};

/// The longest question, in bytes, without the end of its line.
pub const LONGEST: usize = 4096;
/// How many windows one question may leave out.
pub const MOST: usize = 16;
#[derive(Debug, PartialEq)]
pub enum Ask { Screen, Took, /** Whatever these windows do. */ Settled(Vec<u64>), Windows, Front, Memory, /** Says this number: whoever lost count of the answers knows then which one is which. */ Echo(u64) }

pub fn ask(line: &[u8]) -> Result<Ask, &'static str> {
    Ok(match line {
        b"screen" => Ask::Screen, b"took" => Ask::Took, b"windows" => Ask::Windows, b"front" => Ask::Front, b"memory" => Ask::Memory, b"settled" => Ask::Settled(Vec::new()),
        _ => {
            // `parse` alone would take a plus.
            let number = |n: &[u8]| core::str::from_utf8(n).ok().filter(|n| n.bytes().all(|b| b.is_ascii_digit())).and_then(|n| n.parse().ok());
            if let Some(n) = line.strip_prefix(b"echo ") { return Ok(Ask::Echo(number(n).ok_or("only a number comes back")?)); }
            let but = line.strip_prefix(b"settled but ").ok_or("there is no such question")?;
            let mut all = Vec::new();
            for n in but.split(|b| *b == b' ') {
                if all.len() == MOST { return Err("these are too many windows"); }
                all.push(number(n).ok_or("a window is a number")?);
            }
            Ask::Settled(all)
        }
    })
}
/// Puts bytes together into lines. One that is too long is dropped whole, and said to be when it ends.
#[derive(Default)]
pub struct Lines { line: Vec<u8>, long: bool }
impl Lines {
    pub fn take(&mut self, b: u8) -> Option<Result<Vec<u8>, ()>> {
        if b == b'\n' {
            let l = core::mem::take(&mut self.line);
            return Some(if core::mem::take(&mut self.long) { Err(()) } else { Ok(l) });
        }
        if b == b'\r' || self.long { return None; }
        if self.line.len() == LONGEST { (self.line, self.long) = (Vec::new(), true); } else { self.line.push(b); }
        None
    }
}
/// An answer as it goes over the line: its own lines, and one with only a dot.
pub fn answer(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for l in text.lines() { if l.starts_with('.') { out.push('.'); } out.push_str(l); out.push('\n'); }
    out.push_str(".\n");
    out
}
/// The other side of `answer`: gives the whole answer once its end is there.
#[derive(Default)]
pub struct Reader { lines: Vec<String> }
impl Reader {
    pub fn line(&mut self, l: &str) -> Option<Vec<String>> {
        if l == "." { return Some(core::mem::take(&mut self.lines)); }
        self.lines.push(l.strip_prefix('.').unwrap_or(l).to_string());
        None
    }
}
/// A text in quotes, on one line, whatever is in it. What isn't text, and what a terminal would obey, is `\xNN`.
pub fn quoted(b: &[u8]) -> String {
    let mut out = String::from("\"");
    for part in b.utf8_chunks() {
        for c in part.valid().chars() {
            match c {
                '"' | '\\' => { out.push('\\'); out.push(c); }
                '\n' => out.push_str("\\n"),
                c if c.is_control() => for b in c.encode_utf8(&mut [0; 4]).bytes() { out.push_str(&format!("\\x{b:02X}")); },
                c => out.push(c),
            }
        }
        for b in part.invalid() { out.push_str(&format!("\\x{b:02X}")); }
    }
    out.push('"');
    out
}
/// What stands in the quotes. None: it isn't one text in quotes.
pub fn unquoted(s: &str) -> Option<Vec<u8>> {
    let s = s.strip_prefix('"')?.strip_suffix('"')?.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(s.len()), 0);
    while i < s.len() {
        let b = s[i];
        i += 1;
        if b == b'"' || b < b' ' { return None; }
        if b != b'\\' { out.push(b); continue; }
        let k = *s.get(i)?;
        i += 1;
        match k {
            b'"' | b'\\' => out.push(k),
            b'n' => out.push(b'\n'),
            b'x' => {
                let hex = |b: u8| (b as char).to_digit(16);
                out.push((hex(*s.get(i)?)? * 16 + hex(*s.get(i + 1)?)?) as u8);
                i += 2;
            }
            _ => return None,
        }
    }
    Some(out)
}
