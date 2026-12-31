//! What a program means with the arguments it gives `zenity` (46, stage 5). No system calls. A program may write anything there: what isn't understood is
//! refused with a sentence, never answered with a yes that nobody gave.
use std::{ffi::OsString, os::unix::ffi::OsStrExt};

/// Names are bytes, as files have them. `split`: whoever asks for several files takes a path apart at this.
#[derive(Debug, PartialEq)]
pub enum Ask {
    Open { title: Vec<u8>, folder: Vec<u8>, name: Vec<u8>, split: Option<Vec<u8>> },
    Save { title: Vec<u8>, folder: Vec<u8>, name: Vec<u8>, ending: String, split: Option<Vec<u8>> },
    Say { title: Vec<u8>, text: Vec<u8> },
}

/// Which options there are: for a file, for a message or for both, and whether a value follows.
#[derive(Clone, Copy, PartialEq)]
enum For { File, Message, Both }
const KNOWN: [(&str, For, bool); 22] = [
    ("--file-selection", For::Both, false), ("--info", For::Both, false), ("--warning", For::Both, false), ("--error", For::Both, false),
    ("--title", For::Both, true), ("--no-markup", For::Both, false), ("--modal", For::Both, false), ("--width", For::Both, true), ("--height", For::Both, true), ("--attach", For::Both, true),
    ("--save", For::File, false), ("--filename", For::File, true), ("--file-filter", For::File, true), ("--confirm-overwrite", For::File, false), ("--multiple", For::File, false), ("--separator", For::File, true),
    ("--text", For::Message, true), ("--ok-label", For::Message, true), ("--no-wrap", For::Message, false), ("--ellipsize", For::Message, false), ("--icon", For::Message, true), ("--icon-name", For::Message, true),
];

/// What they wrote, for a sentence: on one line, and not a page of it.
fn shown(b: &[u8]) -> String {
    let mut s: String = String::from_utf8_lossy(&b[..b.len().min(400)]).chars().filter(|c| !c.is_control()).take(41).collect();
    if s.chars().count() > 40 { s = s.chars().take(37).chain("...".chars()).collect(); }
    s
}
fn cant(b: &[u8]) -> String { format!("AXIOM's box for files doesn't know \"{}\", so nothing was done.", shown(b)) }

/// What comes after `*.`, or after the last dot of a name: 1 to 16 letters or digits, or it is none.
fn ending(b: &[u8]) -> Option<String> { ((1..=16).contains(&b.len()) && b.iter().all(u8::is_ascii_alphanumeric)).then(|| String::from_utf8_lossy(b).into_owned()) }
fn of_name(name: &[u8]) -> Option<String> { name.iter().rposition(|c| *c == b'.').filter(|i| *i > 0).and_then(|i| ending(&name[i + 1..])) }
/// `NAME | *.a *.b`, or without a name.
fn of_filter(f: &[u8]) -> Option<String> {
    let kinds = f.iter().rposition(|c| *c == b'|').map_or(f, |i| &f[i + 1..]);
    kinds.split(|c| c.is_ascii_whitespace()).find_map(|k| ending(k.strip_prefix(b"*.")?))
}
/// Whether a path is one path for whoever takes it apart at this sign.
pub fn one(path: &[u8], split: Option<&[u8]>) -> bool { split.is_none_or(|s| s.is_empty() || s.len() > path.len() || !path.windows(s.len()).any(|w| w == s)) }

/// Whether whoever cuts off what is empty at the end, as most do because of the line end, still has this path.
pub fn whole(path: &[u8]) -> bool { !String::from_utf8_lossy(path).ends_with(char::is_whitespace) }

pub fn read(args: &[OsString]) -> Result<Ask, String> {
    // What was said: where in the list, and the value. What comes last counts, but for filters, of which the first one does.
    let mut said: Vec<(usize, Vec<u8>)> = Vec::new();
    let mut kind = None;
    let mut rest = args.iter().map(|a| a.as_bytes());
    while let Some(a) = rest.next() {
        let (word, value) = match a.iter().position(|c| *c == b'=') { Some(i) => (&a[..i], Some(&a[i + 1..])), None => (a, None) };
        let i = KNOWN.iter().position(|k| k.0.as_bytes() == word).filter(|i| KNOWN[*i].2 || value.is_none()).ok_or_else(|| cant(a))?;
        let value = if !KNOWN[i].2 { Vec::new() } else { value.or_else(|| rest.next()).ok_or_else(|| format!("{} needs something behind it, so nothing was done.", shown(a)))?.to_vec() };
        if i < 4 && kind.replace(i).is_some_and(|k| k != i) { return Err(format!("AXIOM's box for files can't do two things at once, and {} is the second. Nothing was done.", shown(a))); }
        if KNOWN[i].0 != "--file-filter" || !said.iter().any(|s| s.0 == i) { said.retain(|s| s.0 != i); said.push((i, value)); }
    }
    let kind = kind.ok_or("AXIOM's box for files wasn't told what to ask for, so nothing was done.")?;
    let not = if kind == 0 { For::Message } else { For::File };
    if let Some(s) = said.iter().find(|s| KNOWN[s.0].1 == not) { return Err(format!("{} doesn't go with {}, so nothing was done.", KNOWN[s.0].0, KNOWN[kind].0)); }
    let mut take = |name: &str| said.iter().position(|s| KNOWN[s.0].0 == name).map(|i| said.swap_remove(i).1);
    let title = take("--title").unwrap_or_default();
    if kind > 0 {
        let text = take("--text").ok_or("There is no --text to show, so nothing was done.")?;
        return Ok(Ask::Say { title: if title.is_empty() { ["", "Information", "Warning", "Error"][kind].into() } else { title }, text });
    }
    let given = take("--filename").unwrap_or_default();
    let (folder, name) = match given.iter().rposition(|c| *c == b'/') {
        None => (&b""[..], &given[..]),
        // `/x` lies in `/`, and so does `//x`.
        Some(i) => { let f = &given[..i]; let end = f.iter().rposition(|c| *c != b'/').map_or(0, |i| i + 1); (if end == 0 { &b"/"[..] } else { &f[..end] }, &given[i + 1..]) }
    };
    let (folder, name) = (folder.to_vec(), name.to_vec());
    let sign = take("--separator").unwrap_or_else(|| b"|".to_vec());
    let split = take("--multiple").map(|_| sign);
    if take("--save").is_none() { return Ok(Ask::Open { title, folder, name, split }); }
    let ending = of_name(&name).or_else(|| of_filter(&take("--file-filter")?)).unwrap_or_default();
    Ok(Ask::Save { title, folder, name, ending, split })
}
