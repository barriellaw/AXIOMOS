//! What is in a package: `ar` and `tar` archives, the `control` file, `.desktop` files, and the record of what was placed.
//! Everything read here was downloaded. Nothing makes a system call or panics, and sizes are compared with what is
//! there before they are used.
use std::{collections::HashSet, fmt::Write};

#[derive(Debug, PartialEq, Clone)]
pub enum Bad { Damaged(&'static str), Unsafe(&'static str) }
use Bad::*;
pub const OUTSIDE: &str = "it tries to write outside its own folders";
pub const UNSHOWN: &str = "it has a name that can't be shown";
pub const NAMELESS: &str = "it doesn't have a proper name";
pub const STRANGE: &str = "it holds something that isn't a file, a folder or a link";
pub const LONG: &str = "it has a name that is too long";
pub const CROWD: &str = "it holds more files and folders than AXIOM can keep track of";
pub const TWICE: &str = "two things in it have the same name";
/// The most that one package may hold, folders that are only on the way included.
pub const MANY: usize = 200_000;
/// The longest path, without the slash in front. The longest in 36 real packages has 172 bytes.
pub const LENGTH: usize = 1000;
/// The longest part of a path that AXIOM's kernel takes, in bytes.
const PART: usize = 255;
const CUT: Bad = Damaged("it ends too early");
const NUMBER: Bad = Damaged("a number in it makes no sense");

/// Text that can stand in a line of the record and on the screen.
pub fn shown(b: &[u8]) -> Result<&str, Bad> { std::str::from_utf8(b).ok().filter(|s| !s.chars().any(char::is_control)).ok_or(Unsafe(UNSHOWN)) }
/// A path without `./`, doubled or leading slashes. Empty for the folder itself.
pub fn clean(b: &[u8]) -> Result<String, Bad> {
    if b.len() > LENGTH { return Err(Unsafe(LONG)); }
    let mut out = String::new();
    for p in shown(b)?.split('/') {
        match p { "" | "." => {} ".." => return Err(Unsafe(OUTSIDE)), p => { if !out.is_empty() { out.push('/'); } out += p; } }
    }
    Ok(out)
}
/// The same for something that is still to be placed. A record isn't read with this: what an older AXIOM took has to go away again.
pub fn fitting(b: &[u8]) -> Result<String, Bad> { clean(b).and_then(|p| if p.split('/').any(|x| x.len() > PART) { Err(Unsafe(LONG)) } else { Ok(p) }) }
/// Whether a package may call itself this. It becomes the name of a file.
pub fn named(s: &str) -> bool { (1..=100).contains(&s.len()) && !s.starts_with('.') && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-._".contains(&b)) }

pub fn members(b: &[u8]) -> Result<Vec<(&str, &[u8])>, Bad> {
    let mut b = b.strip_prefix(b"!<arch>\n").ok_or(Damaged("it doesn't begin like a package"))?;
    let mut all = Vec::new();
    while !b.is_empty() {
        let (h, rest) = b.split_at_checked(60).ok_or(CUT)?;
        if &h[58..] != b"`\n" { return Err(Damaged("a header in it makes no sense")); }
        let size = std::str::from_utf8(&h[48..58]).ok().and_then(|s| s.trim_end().parse::<usize>().ok()).ok_or(NUMBER)?;
        let (data, rest) = rest.split_at_checked(size).ok_or(CUT)?;
        all.push((shown(&h[..16])?.trim_end().trim_end_matches('/'), data));
        b = if size % 2 == 1 { rest.get(1..).unwrap_or(&[]) } else { rest };
    }
    Ok(all)
}

#[derive(Debug)]
pub enum What<'a> { Folder, File(&'a [u8]), Link(String), Hard(String) }
#[derive(Debug)]
pub struct Entry<'a> { pub path: String, pub mode: u32, pub time: u64, pub what: What<'a> }

fn until_zero(b: &[u8]) -> &[u8] { b.split(|c| *c == 0).next().unwrap_or(&[]) }
fn number(b: &[u8]) -> Result<u64, Bad> {
    if b[0] == 0x80 { return b[1..].iter().try_fold(0u64, |a, c| a.checked_mul(256)?.checked_add(*c as u64)).ok_or(NUMBER); }
    let s = std::str::from_utf8(until_zero(b)).map_err(|_| NUMBER)?.trim_matches(' ');
    if s.is_empty() { Ok(0) } else { u64::from_str_radix(s, 8).map_err(|_| NUMBER) }
}
pub fn tar(b: &[u8]) -> Result<Vec<Entry<'_>>, Bad> {
    let (mut all, mut at) = (Vec::new(), 0usize);
    // What came before an entry and belongs to it: its long name, its long target, its size.
    let (mut name, mut target, mut long) = (None::<&[u8]>, None::<&[u8]>, None::<u64>);
    while at < b.len() {
        let h = b.get(at..at + 512).ok_or(CUT)?;
        if h.iter().all(|c| *c == 0) { break; }
        let sum: u64 = h.iter().enumerate().map(|(i, c)| if (148..156).contains(&i) { 32 } else { *c as u64 }).sum();
        if number(&h[148..156]) != Ok(sum) { return Err(Damaged("a checksum in it doesn't fit")); }
        let kind = h[156];
        let size = match (kind, long) { (b'L' | b'K' | b'x' | b'g', _) | (_, None) => number(&h[124..136])?, (_, Some(n)) => n };
        // Links and folders have no data, whatever they state.
        let size = if (b'1'..=b'6').contains(&kind) { 0 } else { usize::try_from(size).map_err(|_| NUMBER)? };
        at += 512;
        let data = b.get(at..).and_then(|r| r.get(..size)).ok_or(CUT)?;
        at = at.saturating_add(size.div_ceil(512) * 512);
        match kind {
            b'L' => { name = Some(until_zero(data)); continue; }
            b'K' => { target = Some(until_zero(data)); continue; }
            b'g' => continue,
            b'x' => {
                let mut r = data;
                while !r.is_empty() {
                    // "27 path=some/name\n", where 27 counts the whole line.
                    let bad = || Damaged("a header in it makes no sense");
                    let gap = r.iter().take(21).position(|c| *c == b' ').ok_or_else(bad)?;
                    let n = std::str::from_utf8(&r[..gap]).ok().and_then(|s| s.parse::<usize>().ok()).filter(|n| *n > gap + 1 && *n <= r.len()).ok_or_else(bad)?;
                    let line = r[gap + 1..n].strip_suffix(b"\n").ok_or_else(bad)?;
                    let eq = line.iter().position(|c| *c == b'=').ok_or_else(bad)?;
                    let v = &line[eq + 1..];
                    match &line[..eq] { b"path" => name = Some(v), b"linkpath" => target = Some(v), b"size" => long = Some(std::str::from_utf8(v).ok().and_then(|s| s.parse().ok()).ok_or(NUMBER)?), _ => {} }
                    r = &r[n..];
                }
                continue;
            }
            _ => {}
        }
        let name = match name.take() {
            Some(n) => n.to_vec(),
            None => { let mut n = Vec::new(); if h[257..263] == *b"ustar\0" && h[345] != 0 { n.extend(until_zero(&h[345..500])); n.push(b'/'); } n.extend(until_zero(&h[..100])); n }
        };
        let path = fitting(&name)?;
        let to = target.take().unwrap_or(until_zero(&h[157..257]));
        long = None;
        let what = match kind {
            // Before there was a kind for folders, a slash at the end said it.
            b'0' | 0 if name.ends_with(b"/") => What::Folder,
            b'0' | b'7' | 0 => What::File(data),
            b'1' => What::Hard(fitting(to)?),
            b'2' => { let t = shown(to)?; if t.len() > LENGTH { return Err(Unsafe(LONG)); } if t.is_empty() { return Err(Damaged("a link in it leads nowhere")); } What::Link(t.into()) }
            b'5' => What::Folder,
            _ => return Err(Unsafe(STRANGE)),
        };
        if path.is_empty() { if matches!(what, What::Folder) { continue; } return Err(Unsafe(UNSHOWN)); }
        if all.len() == MANY { return Err(Unsafe(CROWD)); }
        all.push(Entry { path, mode: number(&h[100..108])? as u32, time: number(&h[136..148])?, what });
    }
    Ok(all)
}

/// From the package's `control` file. `size` is what it says of itself, in bytes.
pub struct Control { pub name: String, pub version: String, pub made_for: String, pub size: u64, pub needs: Vec<String> }
pub fn control(b: &[u8]) -> Result<Control, Bad> {
    let t = String::from_utf8_lossy(b);
    let mut fields: Vec<(&str, String)> = Vec::new();
    for l in t.lines() {
        if l.starts_with([' ', '\t']) { if let Some(f) = fields.last_mut() { f.1.push(' '); f.1 += l.trim(); } }
        else if let Some((k, v)) = l.split_once(':') { fields.push((k, v.trim().into())); }
    }
    let get = |k: &str| fields.iter().find(|f| f.0.eq_ignore_ascii_case(k)).map(|f| f.1.as_str());
    let must = |k| get(k).ok_or(Damaged("it doesn't say what it is"));
    let (name, version, made_for) = (must("Package")?, must("Version")?, must("Architecture")?);
    if !named(name) || !(1..=100).contains(&version.len()) || !version.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-._:~".contains(&b)) || !named(made_for) { return Err(Unsafe(NAMELESS)); }
    let (mut needs, mut known) = (Vec::new(), HashSet::new());
    for n in get("Depends").unwrap_or("").split(',') {
        // "libvulkan1 (>= 1.2) | libegl1:any" in the words of a person.
        let any: Vec<&str> = n.split('|').map(|a| a.trim().split([' ', '(', ':', '[']).next().unwrap_or("")).filter(|a| named(a)).collect();
        let n = any.join(" or ");
        if !n.is_empty() && known.insert(n.clone()) { needs.push(n); }
    }
    Ok(Control { name: name.into(), version: version.into(), made_for: made_for.into(), size: get("Installed-Size").and_then(|s| s.parse::<u64>().ok()).unwrap_or(0).saturating_mul(1024), needs })
}
/// The program a `.desktop` file starts.
pub fn starter(b: &[u8]) -> Option<String> {
    let t = String::from_utf8_lossy(b);
    let line = t.lines().map(str::trim).skip_while(|l| *l != "[Desktop Entry]").skip(1).take_while(|l| !l.starts_with('[')).find_map(|l| l.split_once('=').filter(|l| l.0.trim() == "Exec"))?.1.trim();
    let word = match line.strip_prefix('"') { Some(q) => q.split('"').next(), None => line.split(' ').next() };
    word.filter(|w| !w.is_empty()).map(String::from)
}

#[derive(Debug, PartialEq, Clone)]
pub enum Line { Folder(String), File(String, u64, u32), Link(String, String) }
impl Line { pub fn path(&self) -> &str { match self { Line::Folder(p) | Line::File(p, ..) | Line::Link(p, _) => p } } }
/// What a package brought, so that it can be taken out again.
#[derive(Debug, PartialEq, Clone)]
pub struct Record { pub name: String, pub version: String, pub finished: bool, pub lines: Vec<Line> }
impl Record {
    pub fn write(&self) -> Vec<u8> {
        let mut t = format!("axiom package 1\t{}\nname\t{}\t{}\n", if self.finished { "finished" } else { "unfinished" }, self.name, self.version);
        for l in &self.lines { let _ = match l { Line::Folder(p) => writeln!(t, "d\t{p}"), Line::File(p, n, c) => writeln!(t, "f\t{p}\t{n}\t{c:08x}"), Line::Link(p, to) => writeln!(t, "l\t{p}\t{to}") }; }
        t.into_bytes()
    }
    /// Nothing at all if any of it isn't as `write` makes it.
    pub fn read(b: &[u8]) -> Option<Record> {
        let mut lines = std::str::from_utf8(b).ok()?.strip_suffix('\n')?.split('\n');
        let finished = match lines.next()? { "axiom package 1\tfinished" => true, "axiom package 1\tunfinished" => false, _ => return None };
        let (name, version) = lines.next()?.strip_prefix("name\t")?.split_once('\t')?;
        if !named(name) { return None; }
        let path = |p: &str| (p.len() > 1 && p.starts_with('/') && clean(&p.as_bytes()[1..]).as_deref() == Ok(&p[1..])).then(|| p.to_string());
        let lines = lines.map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Some(match f[..] {
                ["d", p] => Line::Folder(path(p)?),
                ["f", p, n, c] => Line::File(path(p)?, n.parse().ok()?, u32::from_str_radix(c, 16).ok()?),
                ["l", p, to] => Line::Link(path(p)?, shown(to.as_bytes()).ok()?.into()),
                _ => return None,
            })
        }).collect::<Option<_>>()?;
        Some(Record { name: name.into(), version: version.into(), finished, lines })
    }
}
