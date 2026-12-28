//! Addresses, what to ask a web server, and what its answer means: HTTP/1.1 as RFC 9112 describes it, as much as one file needs. No system calls.
//! Nothing here may panic, loop for ever or take memory because a server says so, and where two ways of reading an answer are possible it is refused.
use std::io::{self, ErrorKind::InvalidData};
#[path = "../../../../zone.rs"]
#[allow(dead_code)]
mod zone;

const ONLY: &str = "fetch only takes addresses that begin with https://. At others nobody can say who answers.";
const ODD: &str = "That address can't be right. It has to look like https://example.com/file.";
/// No address is longer, and no head of an answer, with everything that comes before it.
const LONGEST: usize = 8000;
const HEAD: usize = 64 << 10;

/// Holds only what `address` let through: a name of letters, digits, `-`, `_` and `.`, and a path without spaces or anything invisible.
#[derive(Clone, Debug, PartialEq)]
pub struct Address { pub name: String, pub port: u16, pub path: String }

fn secure(text: &str) -> Option<&str> { text.get(..8).filter(|s| s.eq_ignore_ascii_case("https://")).map(|_| &text[8..]) }
pub fn address(text: &str) -> Result<Address, String> {
    let rest = secure(text).ok_or(ONLY)?;
    let rest = rest.split('#').next().unwrap_or("");
    let (who, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
    let (name, port) = who.split_once(':').unwrap_or((who, "443"));
    let named = name.len() <= 253 && name.split('.').all(|l| !l.is_empty() && l.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')));
    let port = number(port.as_bytes()).and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0);
    let Some(port) = port.filter(|_| named && text.len() <= LONGEST && path.bytes().all(|b| b.is_ascii_graphic())) else { return Err(ODD.into()) };
    Ok(Address { name: name.to_ascii_lowercase(), port, path: tidy(path) })
}
/// Takes `.` and `..` out of a path, and never leads above its beginning.
fn tidy(path: &str) -> String {
    let (path, query) = path.split_at(path.find('?').unwrap_or(path.len()));
    let (mut out, mut parts) = (vec![], path.strip_prefix('/').unwrap_or(path).split('/').peekable());
    while let Some(p) = parts.next() {
        if p == ".." { out.pop(); }
        if p != "." && p != ".." { out.push(p); } else if parts.peek().is_none() { out.push(""); }
    }
    format!("/{}{query}", out.join("/"))
}
/// Where a server sends us on to: never away from https.
pub fn follow(from: &Address, to: &str) -> Result<Address, String> {
    let here = |path: &str| address(&format!("https://{}:{}{path}", from.name, from.port));
    let path = from.path.split('?').next().unwrap_or("/");
    match to.find([':', '/', '?', '#']).map(|i| (i, to.as_bytes()[i])) {
        Some((_, b':')) => address(to),
        Some((0, b'/')) if to.starts_with("//") => address(&format!("https:{to}")),
        Some((0, b'/')) => here(to),
        Some((0, b'?')) => here(&format!("{path}{to}")),
        Some((0, _)) => Err(ODD.into()),
        _ if to.is_empty() => Err(ODD.into()),
        _ => here(&format!("{}{to}", &path[..path.rfind('/').map_or(0, |i| i + 1)])),
    }
}
/// What to call the file when nobody said. Never a hidden one, and never `-`, which means the screen.
pub fn file_name(a: &Address) -> Option<&str> { a.path.split('?').next()?.rsplit('/').next().filter(|n| !n.is_empty() && !n.starts_with('.') && *n != "-") }

pub fn ask(a: &Address) -> Vec<u8> {
    let port = if a.port == 443 { String::new() } else { format!(":{}", a.port) };
    format!("GET {} HTTP/1.1\r\nHost: {}{port}\r\nUser-Agent: fetch\r\nAccept: */*\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n", a.path, a.name).into_bytes()
}

/// How much comes after the head: so many bytes, pieces that each say their size, or all until the connection ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size { Known(u64), Pieces, UntilEnd }
#[derive(Debug, PartialEq)]
pub struct Head { pub status: u16, pub to: Option<String>, pub size: Size }

/// Digits and nothing else.
fn number(b: &[u8]) -> Option<u64> { if b.is_empty() || !b.iter().all(u8::is_ascii_digit) { return None; } std::str::from_utf8(b).ok()?.parse().ok() }
/// The head of an answer and how long it is. `None`: not all of it is there yet.
pub fn head(b: &[u8]) -> Result<Option<(Head, usize)>, &'static str> {
    let mut at = 0;
    loop {
        let end = b[at..].windows(4).position(|w| w == b"\r\n\r\n").map(|n| at + n);
        if end.unwrap_or(b.len()) > HEAD { return Err("the head doesn't end"); }
        let Some(end) = end else { return Ok(None) };
        let h = one(&b[at..end])?;
        at = end + 4;
        // Those below 200 only say that the answer is still to come.
        if h.status >= 200 { return Ok(Some((h, at))); }
    }
}
fn one(b: &[u8]) -> Result<Head, &'static str> {
    if b.iter().enumerate().any(|(i, c)| match c { b'\r' => b.get(i + 1) != Some(&b'\n'), b'\n' => i == 0 || b[i - 1] != b'\r', b'\t' => false, c => c.is_ascii_control() }) { return Err("something invisible in the head"); }
    let mut lines = b.split(|c| *c == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l));
    let first = lines.next().unwrap_or(b"");
    let rest = first.strip_prefix(b"HTTP/1.1 ").or(first.strip_prefix(b"HTTP/1.0 ")).ok_or("not HTTP")?;
    let status = rest.get(..3).filter(|_| matches!(rest.get(3), None | Some(b' '))).and_then(number).filter(|s| (100..600).contains(s) && *s != 101).ok_or("no status")? as u16;
    let (mut to, mut length, mut pieces) = (None, None, false);
    for l in lines {
        let (name, value) = l.split_at(l.iter().position(|c| *c == b':').ok_or("a line without a name")?);
        let value = value[1..].trim_ascii();
        if name.is_empty() || !name.iter().all(|c| c.is_ascii_graphic()) { return Err("a line without a name"); }
        if name.eq_ignore_ascii_case(b"content-length") {
            let n = number(value).ok_or("a size that isn't one")?;
            if length.replace(n).is_some_and(|o| o != n) { return Err("two sizes"); }
        } else if name.eq_ignore_ascii_case(b"transfer-encoding") {
            if pieces || !value.eq_ignore_ascii_case(b"chunked") { return Err("packed in a way nobody asked for"); }
            pieces = true;
        } else if name.eq_ignore_ascii_case(b"location") && to.replace(value).is_some_and(|o| o != value) { return Err("two places to go"); }
    }
    let size = match (length, pieces) { (Some(_), true) => return Err("a size and pieces"), (_, true) => Size::Pieces, (Some(n), _) => Size::Known(n), _ => Size::UntilEnd };
    Ok(Head { status, to: to.and_then(|t| String::from_utf8(t.to_vec()).ok()), size })
}

/// Where in a body that comes in pieces we are.
#[derive(Clone, Copy, PartialEq)]
enum At { Size, Data(u64), After, Trailer, End }
/// What comes after the head, however it is cut up on its way.
pub struct Body { size: Size, left: u64, at: At, line: Vec<u8>, trailers: usize }
impl Body {
    pub fn new(size: Size) -> Body { Body { size, left: if let Size::Known(n) = size { n } else { 0 }, at: At::Size, line: vec![], trailers: 0 } }
    /// Hands on what belongs to the file. `InvalidData` when the pieces make no sense; any other error comes from `out`.
    pub fn take(&mut self, mut b: &[u8], out: &mut dyn FnMut(&[u8]) -> io::Result<()>) -> io::Result<()> {
        match self.size {
            Size::UntilEnd => return if b.is_empty() { Ok(()) } else { out(b) },
            Size::Known(_) => { let n = self.left.min(b.len() as u64); self.left -= n; return if n == 0 { Ok(()) } else { out(&b[..n as usize]) }; }
            Size::Pieces => {}
        }
        while let (Some(&c), true) = (b.first(), self.at != At::End) {
            if let At::Data(left) = self.at {
                let n = left.min(b.len() as u64);
                out(&b[..n as usize])?;
                b = &b[n as usize..];
                self.at = if n == left { At::After } else { At::Data(left - n) };
                continue;
            }
            b = &b[1..];
            let half = self.line.last() == Some(&b'\r');
            if half != (c == b'\n') || self.line.len() > 4096 { return Err(InvalidData.into()); }
            if !half { self.line.push(c); continue; }
            self.line.pop();
            self.at = self.next().ok_or(InvalidData)?;
            self.line.clear();
        }
        Ok(())
    }
    /// What a whole line leads to.
    fn next(&mut self) -> Option<At> {
        match self.at {
            At::Size => {
                let digits = self.line.split(|c| *c == b';').next()?.trim_ascii_end();
                if digits.is_empty() || digits.len() > 16 || !digits.iter().all(u8::is_ascii_hexdigit) { return None; }
                Some(match u64::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()? { 0 => At::Trailer, n => At::Data(n) })
            }
            At::After => self.line.is_empty().then_some(At::Size),
            At::Trailer if self.line.is_empty() => Some(At::End),
            At::Trailer => { self.trailers += self.line.len() + 2; (self.trailers <= HEAD).then_some(At::Trailer) }
            At::Data(_) | At::End => None,
        }
    }
    /// Whether all of it is there. `ended`: the other side has said, over the secure connection, that nothing more comes.
    pub fn whole(&self, ended: bool) -> bool { match self.size { Size::Known(_) => self.left == 0, Size::Pieces => self.at == At::End, Size::UntilEnd => ended } }
}

/// Why it isn't sure who answers. `crypto::web::Why`, which the tests of this file can't use.
#[derive(Clone, Copy)]
pub enum Doubt { Stranger, Name, Time, Broken }
pub fn refusal(name: &str, why: Doubt, today: &str) -> String {
    let more = match why {
        Doubt::Stranger => "Nobody AXIOM trusts vouches for it.".into(),
        Doubt::Name => "What it showed belongs to another name.".into(),
        Doubt::Time => format!("What it showed isn't valid on {today}, today by this computer's clock. If that date is wrong, this may be too."),
        Doubt::Broken => "What it showed is damaged or meant for something else.".to_string(),
    };
    format!("AXIOM can't be sure that this is really {name}. The connection was not made.\n{more}")
}
/// The date in UTC, for people.
pub fn day(unix_seconds: u64) -> String {
    let (y, m, d) = zone::date((unix_seconds / 86400) as i64);
    format!("{d} {} {y}", ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][(m - 1).clamp(0, 11) as usize])
}
