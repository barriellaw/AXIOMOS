//! What is in a package: `ar`, `tar` and `cpio` archives, the `control` file, the header of an `.rpm`, `.desktop` files, and the record of what was placed.
//! Everything read here was downloaded. Nothing makes a system call or panics, and sizes are compared with what is
//! there before they are used.
use std::{collections::{HashMap, HashSet}, fmt::Write};

#[derive(Debug, PartialEq, Clone)]
pub enum Bad { Damaged(&'static str), Unsafe(&'static str), /** Packed in a way AXIOM doesn't know, and its name. */ Unknown(&'static str) }
use Bad::*;
impl Bad {
    /// What a decompressor says. That AXIOM lacks something is no fault of the file.
    pub fn of(why: &'static str) -> Bad { match why { super::squeeze::FILTER => Unknown("an xz filter"), super::squeeze::KIND => Unknown("an xz checksum"), w => Damaged(w) } }
}
pub const OUTSIDE: &str = "it tries to write outside its own folders";
pub const UNSHOWN: &str = "it has a name that can't be shown";
pub const NAMELESS: &str = "it doesn't have a proper name";
pub const STRANGE: &str = "it holds something that isn't a file, a folder or a link";
pub const LONG: &str = "it has a name that is too long";
pub const CROWD: &str = "it holds more files and folders than AXIOM can keep track of";
pub const TWICE: &str = "two things in it have the same name";
/// By two names that lead to one place through a link that was there before.
pub const MEET: &str = "two things in it would get the same place";
/// The most that one package may hold, folders that are only on the way included.
pub const MANY: usize = 200_000;
/// The longest path, without the slash in front. The longest in 36 real packages has 172 bytes.
pub const LENGTH: usize = 1000;
/// The longest part of a path that AXIOM's kernel takes, in bytes.
const PART: usize = 255;
const CUT: Bad = Damaged("it ends too early");
const HEADER: Bad = Damaged("a header in it makes no sense");
const SILENT: Bad = Damaged("it doesn't say what it is");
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

fn versioned(s: &str) -> bool { (1..=100).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-._:~^".contains(&b)) }

pub fn members(b: &[u8]) -> Result<Vec<(&str, &[u8])>, Bad> {
    let mut b = b.strip_prefix(b"!<arch>\n").ok_or(Damaged("it doesn't begin like a package"))?;
    let mut all = Vec::new();
    while !b.is_empty() {
        let (h, rest) = b.split_at_checked(60).ok_or(CUT)?;
        if &h[58..] != b"`\n" { return Err(HEADER); }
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
/// Where a link leads. It may be anywhere: nothing is placed through a link of the package's own.
pub fn leads(b: &[u8]) -> Result<String, Bad> { let t = shown(b)?; if t.len() > LENGTH { return Err(Unsafe(LONG)); } if t.is_empty() { return Err(Damaged("a link in it leads nowhere")); } Ok(t.into()) }
pub fn tar(b: &[u8]) -> Result<Vec<Entry<'_>>, Bad> { tar_until(b).map(|t| t.0) }
/// Also says where the end mark begins, or the archive's own end where it has none: whoever wants to know whether all of it was read looks at what follows.
pub fn tar_until(b: &[u8]) -> Result<(Vec<Entry<'_>>, usize), Bad> {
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
                    let bad = || HEADER;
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
            b'2' => What::Link(leads(to)?),
            b'5' => What::Folder,
            _ => return Err(Unsafe(STRANGE)),
        };
        if path.is_empty() { if matches!(what, What::Folder) { continue; } return Err(Unsafe(UNSHOWN)); }
        if all.len() == MANY { return Err(Unsafe(CROWD)); }
        all.push(Entry { path, mode: number(&h[100..108])? as u32, time: number(&h[136..148])?, what });
    }
    Ok((all, at.min(b.len())))
}

/// The archive in an `.rpm`.
pub fn cpio(b: &[u8]) -> Result<Vec<Entry<'_>>, Bad> {
    let (mut all, mut at) = (Vec::<Entry>::new(), 0usize);
    // Files with several names: where the first of them is in `all`. Only the last has the data, and `plan` needs it at the first.
    let mut same: HashMap<[usize; 3], usize> = HashMap::new();
    loop {
        match b.get(at..at + 6).ok_or(CUT)? { b"070701" | b"070702" => {} b"07070X" => return Err(Unknown("rpm 6")), _ => return Err(HEADER) }
        let h = b.get(at + 6..at + 110).ok_or(CUT)?;
        let mut f = [0usize; 13];
        for (f, h) in f.iter_mut().zip(h.chunks(8)) { for c in h { *f = *f << 4 | (*c as char).to_digit(16).ok_or(NUMBER)? as usize; } }
        let [number, mode, _, _, names, time, size, major, minor, _, _, len, _] = f;
        if !(1..=4096).contains(&len) { return Err(NUMBER); }
        let name = b.get(at + 110..at + 110 + len).ok_or(CUT)?.strip_suffix(&[0]).ok_or(HEADER)?;
        if name == b"TRAILER!!!" { return Ok(all); }
        let start = (at + 110 + len).next_multiple_of(4);
        let data = b.get(start..).and_then(|r| r.get(..size)).ok_or(CUT)?;
        at = (start + size).next_multiple_of(4);
        let path = fitting(name)?;
        let mut what = match mode & 0o170000 { 0o040000 => What::Folder, 0o100000 => What::File(data), 0o120000 => What::Link(leads(data)?), _ => return Err(Unsafe(STRANGE)) };
        if path.is_empty() { if matches!(what, What::Folder) { continue; } return Err(Unsafe(UNSHOWN)); }
        if all.len() == MANY { return Err(Unsafe(CROWD)); }
        if names > 1 && matches!(what, What::File(_)) {
            let first = *same.entry([number, major, minor]).or_insert(all.len());
            if let Some(Entry { path, what: What::File(d), .. }) = all.get_mut(first) {
                if d.is_empty() { *d = data; } else if !data.is_empty() && *d != data { return Err(Damaged("two things in it are one file and differ")); }
                what = What::Hard(path.clone());
            }
        }
        all.push(Entry { path, mode: mode as u32, time: time as u64, what });
    }
}

/// What a package says of itself. `size` is in bytes.
pub struct Control { pub name: String, pub version: String, pub made_for: String, pub size: u64, pub needs: Vec<String> }
pub fn control(b: &[u8]) -> Result<Control, Bad> {
    let t = String::from_utf8_lossy(b);
    let mut fields: Vec<(&str, String)> = Vec::new();
    for l in t.lines() {
        if l.starts_with([' ', '\t']) { if let Some(f) = fields.last_mut() { f.1.push(' '); f.1 += l.trim(); } }
        else if let Some((k, v)) = l.split_once(':') { fields.push((k, v.trim().into())); }
    }
    let get = |k: &str| fields.iter().find(|f| f.0.eq_ignore_ascii_case(k)).map(|f| f.1.as_str());
    let must = |k| get(k).ok_or(SILENT);
    let (name, version, made_for) = (must("Package")?, must("Version")?, must("Architecture")?);
    if !named(name) || !versioned(version) || !named(made_for) { return Err(Unsafe(NAMELESS)); }
    let (mut needs, mut known) = (Vec::new(), HashSet::new());
    for n in get("Depends").unwrap_or("").split(',') {
        // "libvulkan1 (>= 1.2) | libegl1:any" in the words of a person.
        let any: Vec<&str> = n.split('|').map(|a| a.trim().split([' ', '(', ':', '[']).next().unwrap_or("")).filter(|a| named(a)).collect();
        let n = any.join(" or ");
        if !n.is_empty() && known.insert(n.clone()) { needs.push(n); }
    }
    Ok(Control { name: name.into(), version: version.into(), made_for: made_for.into(), size: get("Installed-Size").and_then(|s| s.parse::<u64>().ok()).unwrap_or(0).saturating_mul(1024), needs })
}
/// A list of numbered facts: 16 bytes for each, which say what kind it is and where in `data` it begins.
struct Tags<'a> { list: &'a [u8], data: &'a [u8] }
fn big(b: &[u8], at: usize) -> Option<usize> { Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize) }
impl<'a> Tags<'a> {
    /// The one at the start of `b`, and how long it is.
    fn read(b: &'a [u8]) -> Result<(Tags<'a>, usize), Bad> {
        let h = b.get(..16).ok_or(CUT)?;
        if h[..4] != [0x8E, 0xAD, 0xE8, 1] { return Err(HEADER); }
        let (n, size) = (big(h, 8).ok_or(CUT)?, big(h, 12).ok_or(CUT)?);
        if n > 65535 || size > 256 << 20 { return Err(NUMBER); }
        let (list, rest) = b[16..].split_at_checked(n * 16).ok_or(CUT)?;
        Ok((Tags { list, data: rest.get(..size).ok_or(CUT)? }, 16 + n * 16 + size))
    }
    fn find(&self, tag: usize, kinds: &[usize]) -> Result<Option<(&'a [u8], usize, usize)>, Bad> {
        let Some(e) = self.list.chunks(16).find(|e| big(e, 0) == Some(tag)) else { return Ok(None) };
        let [kind, at, n] = [4, 8, 12].map(|i| big(e, i).unwrap_or(0));
        if !kinds.contains(&kind) || n == 0 { return Err(HEADER); }
        Ok(Some((self.data.get(at..).ok_or(CUT)?, n, kind)))
    }
    fn number(&self, tag: usize) -> Result<Option<u64>, Bad> {
        let Some((b, _, kind)) = self.find(tag, &[4, 5])? else { return Ok(None) };
        b.get(..if kind == 4 { 4 } else { 8 }).ok_or(CUT).map(|b| Some(b.iter().fold(0, |a, c| a << 8 | *c as u64)))
    }
    fn texts(&self, tag: usize) -> Result<Vec<&'a [u8]>, Bad> {
        let Some((mut b, n, _)) = self.find(tag, &[6, 8, 9])? else { return Ok(Vec::new()) };
        // Each is a byte at least in the file, and 16 in memory.
        if n > MANY { return Err(NUMBER); }
        let mut all = Vec::new();
        for _ in 0..n { let end = b.iter().position(|c| *c == 0).ok_or(CUT)?; all.push(&b[..end]); b = &b[end + 1..]; }
        Ok(all)
    }
    fn text(&self, tag: usize) -> Result<Option<String>, Bad> {
        let Some((b, ..)) = self.find(tag, &[6, 8, 9])? else { return Ok(None) };
        b.iter().position(|c| *c == 0).ok_or(CUT).map(|end| Some(String::from_utf8_lossy(&b[..end]).into_owned()))
    }
}
/// An `.rpm` up to its archive. `ending` is how that is packed, as the end of a file's name; `sum` is the SHA-256 it must have.
pub struct Rpm<'a> { pub says: Control, pub system: String, /** A program's text, to be made into one. */ pub source: bool, pub packed: &'a [u8], pub ending: String, pub sum: Option<String> }
pub fn rpm(b: &[u8]) -> Result<Rpm<'_>, Bad> {
    let lead = b.get(..96).ok_or(CUT)?;
    // A signature, which numbers things differently.
    let at = 96 + Tags::read(&b[96..])?.1.next_multiple_of(8);
    let (t, n) = Tags::read(b.get(at..).ok_or(CUT)?)?;
    let packed = &b[at + n..];
    let must = |tag| t.text(tag)?.ok_or(SILENT);
    let (name, made_for, system) = (must(1000)?, must(1022)?, must(1021)?);
    let epoch = t.number(1003)?.filter(|e| *e > 0).map_or(String::new(), |e| format!("{e}:"));
    let version = format!("{epoch}{}-{}", must(1001)?, must(1002)?);
    if !named(&name) || !versioned(&version) || !named(&made_for) || !named(&system) { return Err(Unsafe(NAMELESS)); }
    if t.text(1124)?.is_some_and(|k| k != "cpio") { return Err(Damaged("it isn't an .rpm package of a kind AXIOM knows")); }
    let (own, mut known, mut needs) = (t.texts(1047)?.into_iter().collect::<HashSet<_>>(), HashSet::new(), Vec::new());
    for n in t.texts(1049)? {
        // "libc.so.6(GLIBC_2.34)(64bit)" in the words of a person. Some are about `rpm` itself, or choices for it to make.
        if own.contains(n) || [&b"/"[..], b"(", b"rpmlib(", b"config(", b"rtld("].iter().any(|p| n.starts_with(p)) { continue; }
        let n = String::from_utf8_lossy(n.split(|c| *c == b'(').next().unwrap_or(&[])).into_owned();
        if named(&n) && known.insert(n.clone()) { needs.push(n); }
    }
    let ending = match packed {
        [0x1F, 0x8B, ..] => ".gz".into(), [0xFD, b'7', b'z', b'X', b'Z', 0, ..] => ".xz".into(), [0x28, 0xB5, 0x2F, 0xFD, ..] => ".zst".into(), [b'0', b'7', b'0', b'7', b'0', ..] => String::new(),
        _ => format!(".{}", t.text(1125)?.filter(|n| named(n)).ok_or(Damaged("its packed data makes no sense"))?),
    };
    let sum = if t.number(5093)? == Some(8) { t.text(5092)? } else { None };
    let size = match t.number(5009)? { Some(n) => n, None => t.number(1009)?.unwrap_or(0) };
    Ok(Rpm { says: Control { name, version, made_for, size, needs }, system, source: lead[6..8] == [0, 1] || t.find(1106, &[4, 6, 8, 9])?.is_some(), packed, ending, sum })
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
