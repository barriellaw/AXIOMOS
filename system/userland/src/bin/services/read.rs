//! Service files: what one says, and what is wrong with it. `docs/specs/63-services.md` has the rules.
//! Anybody may have written such a file. Nothing here makes a system call or panics, and one mistake refuses the whole file: a slip of the pen
//! must never quietly change what a service may do.

use std::collections::{BTreeMap, BTreeSet};

/// Whose folder a file is in, in the order in which they count.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Whose { Axiom, Admin, App, Person }
#[derive(Clone, Copy)]
pub struct File<'a> { pub whose: Whose, pub folder: &'a str, /** With `.service`. */ pub name: &'a str, pub text: &'a [u8] }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum When { Always, Start, SignIn, /** Seconds. */ Every(i64), /** The minute of the day. */ Day(u32), /** The weekday, 0 for Sunday, and the minute. */ Week(u32, u32) }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Again { Always, OnFailure, Never }
/// A path may begin with `$RUN/`, for the folder of the person it runs for.
#[derive(Clone, Debug, PartialEq)]
pub enum Socket { Path(String), Port(u16) }
#[derive(Clone, Debug, PartialEq)]
pub struct Service {
    pub name: String, pub whose: Whose, pub folder: String, pub says: String, pub if_off: Option<String>, pub stays_on: Option<String>, pub run: Vec<String>, pub user: String,
    pub socket: Option<Socket>, pub mode: u32, pub after: Vec<String>, pub again: Again, /** It says itself when it is ready. */ pub says_so: bool,
    pub when: When, /** Whether a time that passed while the computer was off is made up for. */ pub missed: bool, pub on: bool, pub memory: u64, pub files: u64,
}

impl Service {
    /// A job: it runs at its times and ends, where others run once or go on.
    pub fn timed(&self) -> bool { matches!(self.when, When::Every(_) | When::Day(_) | When::Week(..)) }
}

const LONGEST: usize = 64 << 10;
/// The lines there are, and how "can't be" goes on.
const LINES: [(&str, &str); 18] = [
    ("name", "It takes 1 to 32 of a to z, 0 to 9 and -."), ("says", "It takes 1 to 80 letters."), ("run", "It takes a full path and its arguments, like \"/bin/date -u\" or [\"/bin/sh\", \"-c\", \"echo a b\"]."),
    ("as", "It takes a user's name, or \"person\"."), ("socket", "It takes a path under /run, like \"/run/backup\"."), ("socket-mode", "It takes three digits from 0 to 7, like \"600\"."),
    ("after", "It takes a list of up to 32 services, like [\"keys\"]."), ("again", "It takes \"always\", \"on-failure\" or \"never\"."), ("ready", "It takes \"started\" or \"says-so\"."),
    ("every", "It takes a time from \"1m\" to \"366d\", like \"6h\"."), ("at", "It takes \"03:30\", \"sun 03:30\", \"start\" or \"sign-in\"."), ("missed", "It takes \"run\" or \"skip\"."), ("on", "It takes \"yes\" or \"no\"."),
    ("stays-on", "It takes 1 to 200 letters."), ("only", ""), ("if-off", "It takes 1 to 200 letters."), ("memory", "It takes a size from \"1 MB\" to \"1024 GB\"."), ("files", "It takes a number from 16 to 65536, without quotes."),
];
/// What people who know systemd would write.
const WORDS: [(&str, &str); 19] = [
    ("description", "says"), ("execstart", "run"), ("exec", "run"), ("command", "run"), ("user", "as"), ("restart", "again"), ("type", "ready"), ("oncalendar", "at"), ("time", "at"), ("schedule", "at"),
    ("onunitactivesec", "every"), ("persistent", "missed"), ("enabled", "on"), ("listenstream", "socket"), ("socketmode", "socket-mode"), ("requires", "after"), ("wants", "after"), ("memorymax", "memory"), ("limitnofile", "files"),
];

enum Value { Text(String), Number(u64), List(Vec<String>) }

pub fn read(f: &File) -> Result<Service, String> {
    let file = short(f.name);
    if f.text.len() > LONGEST { return Err(format!("{file} is longer than 64 KB.")); }
    right_name(f)?;
    let app = app(f);
    let text = std::str::from_utf8(f.text).map_err(|_| format!("{file} isn't text."))?;
    let person = f.whose == Whose::Person;
    let mut s = Service {
        name: String::new(), whose: f.whose, folder: f.folder.into(), says: String::new(), if_off: None, stays_on: None, run: vec![], user: if person { "person" } else { "nobody" }.into(),
        socket: None, mode: 0o600, after: vec![], again: Again::OnFailure, says_so: false, when: When::Always, missed: true, on: true, memory: 512 << 20, files: 1024,
    };
    // On which line each was.
    let mut seen = [0; LINES.len()];
    let at = |name: &str| LINES.iter().position(|l| l.0 == name).unwrap_or(0);
    for (n, line) in text.strip_prefix('\u{feff}').unwrap_or(text).lines().enumerate() {
        let (n, line) = (n + 1, line.trim());
        if line.is_empty() || line.starts_with('#') { continue; }
        let wrong = |why: String| Err(format!("{file} line {n}: {why}"));
        let unclear = || wrong("this isn't a line like name = \"value\".".into());
        let Some((name, raw)) = line.split_once('=').map(|(n, v)| (n.trim(), v.trim())) else { return unclear() };
        if name.is_empty() || name.contains(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_') { return unclear(); }
        let Some(i) = LINES.iter().position(|l| l.0 == name) else { return wrong(format!("AXIOM doesn't know \"{}\".{}", short(name), meant(name).map_or(String::new(), |m| format!(" Did you mean \"{m}\"?")))) };
        if seen[i] > 0 { return wrong(format!("\"{name}\" is there twice.")); }
        seen[i] = n;
        let Some(v) = value(raw) else { return unclear() };
        let own = |what: &str| if f.whose == Whose::Axiom { Ok(()) } else { Err(format!("{file} line {n}: only AXIOM's own services may use {what}.")) };
        let good = match (name, v) {
            ("only", _) => return wrong("\"only\" can't be used yet: AXIOM doesn't know about batteries and paid networks.".into()),
            ("name", Value::Text(v)) => {
                let want = f.name.strip_suffix(".service").unwrap_or(f.name);
                if named(&v) && v != want { return wrong(format!("the name has to be the same as the file's, \"{}\".", short(want))); }
                named(&v).then(|| s.name = v)
            }
            ("says", Value::Text(v)) => sentence(&v, 80).then(|| s.says = v),
            ("if-off", Value::Text(v)) => sentence(&v, 200).then(|| s.if_off = Some(v)),
            ("stays-on", Value::Text(v)) => { own("\"stays-on\"")?; sentence(&v, 200).then(|| s.stays_on = Some(v)) }
            ("run", v) => match v {
                Value::Text(v) if !v.contains(['"', '\'']) => Some(v.split(' ').filter(|w| !w.is_empty()).map(String::from).collect()),
                Value::List(v) => Some(v),
                _ => None,
            }.filter(|v: &Vec<String>| v.first().is_some_and(|p| path(p)) && v.iter().all(|w| w.chars().all(shows))).map(|v| s.run = v),
            ("as", Value::Text(v)) => {
                if person && v != "person" { return wrong("a person's own service always runs as \"person\".".into()); }
                if f.whose == Whose::App && v != "person" && v != "nobody" { return wrong("an app's service runs as \"person\" or \"nobody\".".into()); }
                user(&v).then(|| s.user = v)
            }
            ("socket", Value::Text(v)) => {
                if v == "/run/axiom" || v.starts_with("/run/axiom/") { own("\"/run/axiom\"")?; }
                // Else a program would talk to whoever took the name of the one it means: an app may be called `pulse` or `keys`.
                if f.whose == Whose::App && !v.strip_prefix("$RUN/app/").and_then(|v| v.strip_prefix(app)).is_some_and(|v| v.starts_with('/')) {
                    return wrong(format!("an app's socket lies in its own folder, like \"$RUN/app/{app}/socket\"."));
                }
                if let Some(p) = v.strip_prefix("127.0.0.1:") {
                    own("a port")?;
                    p.parse().ok().filter(|n: &u16| *n > 0 && n.to_string() == p).map(|n| s.socket = Some(Socket::Port(n)))
                } else {
                    if v == "/run/user" || v.starts_with("/run/user/") { return wrong("\"/run/user\" can't be written out. Use \"$RUN\".".into()); }
                    let under = v.strip_prefix("/run").or(v.strip_prefix("$RUN")).is_some_and(path);
                    // Linux takes 107 bytes, and `$RUN` can become `/run/user/4294967295`.
                    (under && v.len() + if v.starts_with('$') { 16 } else { 0 } <= 107).then(|| s.socket = Some(Socket::Path(v)))
                }
            }
            ("socket-mode", Value::Text(v)) => (v.len() == 3 && v.bytes().all(|b| (b'0'..b'8').contains(&b))).then(|| s.mode = v.bytes().fold(0, |m, b| m * 8 + (b - b'0') as u32)),
            ("after", Value::List(v)) => (v.len() <= 32 && v.iter().all(|n| named(n))).then(|| s.after = v),
            ("again", Value::Text(v)) => match &v[..] { "always" => Some(Again::Always), "on-failure" => Some(Again::OnFailure), "never" => Some(Again::Never), _ => None }.map(|a| s.again = a),
            ("ready", Value::Text(v)) => either(&v, "says-so", "started").map(|v| s.says_so = v),
            ("missed", Value::Text(v)) => either(&v, "run", "skip").map(|v| s.missed = v),
            ("on", Value::Text(v)) => either(&v, "yes", "no").map(|v| s.on = v),
            ("every" | "at", _) if seen[at("every")] > 0 && seen[at("at")] > 0 => return wrong("\"at\" and \"every\" can't be used together.".into()),
            ("every", Value::Text(v)) => every(&v).map(|w| s.when = w),
            ("at", Value::Text(v)) => time(&v).map(|w| s.when = w),
            ("memory", Value::Text(v)) => size(&v).map(|m| s.memory = m),
            ("files", Value::Number(4097..=65536)) => return wrong("\"files\" can't be more than 4096 yet.".into()),
            ("files", Value::Number(v)) => (16..=65536).contains(&v).then(|| s.files = v),
            _ => None,
        };
        if good.is_none() { return wrong(format!("\"{name}\" can't be {}. {}", short(raw), LINES[i].1)); }
    }
    let line = |name: &str| seen[at(name)];
    for name in ["name", "says", "run", "if-off"] { if line(name) == 0 && (name != "if-off" || f.whose == Whose::Axiom) { return Err(format!("{file}: the line \"{name}\" is missing.")); } }
    let timed = s.timed();
    if s.again == Again::Always && timed { return Err(format!("{file} line {}: \"again\" can't be \"always\" with \"every\" or a time in \"at\".", line("again"))); }
    let person = s.user == "person";
    if s.when == When::Start && person { return Err(format!("{file} line {}: \"start\" can't be used with as = \"person\". Use \"sign-in\".", line("at"))); }
    if s.when == When::SignIn && s.user != "person" { return Err(format!("{file} line {}: \"sign-in\" needs as = \"person\".", line("at"))); }
    if line("missed") > 0 && !timed { return Err(format!("{file} line {}: \"missed\" needs \"every\" or a time in \"at\".", line("missed"))); }
    if line("socket-mode") > 0 && s.socket.is_none() { return Err(format!("{file} line {}: \"socket-mode\" needs \"socket\".", line("socket-mode"))); }
    // One for each person signed in, so none of them can have what there is only one of.
    let theirs = matches!(&s.socket, Some(Socket::Path(p)) if p.starts_with('$'));
    if person && s.socket.is_some() && !theirs { return Err(format!("{file} line {}: a service that runs as \"person\" needs a socket in \"$RUN\", like \"$RUN/backup\".", line("socket"))); }
    if !person && theirs { return Err(format!("{file} line {}: \"$RUN\" needs as = \"person\".", line("socket"))); }
    Ok(s)
}

/// The app whose folder it is: `/apps/<name>/<version>/services`.
fn app<'a>(f: &File<'a>) -> &'a str { if f.whose == Whose::App { f.folder.rsplit('/').nth(2).unwrap_or("") } else { "" } }
/// Whether a file may be called so. An app's services have its name in front, or they could switch off what a person made.
fn right_name(f: &File) -> Result<(), String> {
    let (file, name, app) = (short(f.name), f.name.strip_suffix(".service").unwrap_or(""), app(f));
    if !named(name) { return Err(format!("{file} has to be renamed: in front of \".service\" it takes 1 to 32 of a to z, 0 to 9 and -.")); }
    if f.whose != Whose::App { return Ok(()); }
    if !named(app) { return Err(format!("{file} isn't used: an app called \"{}\" can't have services: its name takes 1 to 32 of a to z, 0 to 9 and -.", short(app))); }
    if name.strip_prefix(app).is_some_and(|r| r.is_empty() || r.starts_with('-')) { return Ok(()); }
    Err(format!("{file} has to be renamed: an app's services are called \"{app}\", or \"{app}-\" and more."))
}
/// Whether a letter shows as itself. Those that can't be seen, or turn the direction of a line round, could make a text say something else.
pub(super) fn shows(c: char) -> bool {
    !c.is_control() && !matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}'
        | '\u{2800}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}
/// What a message repeats from a file.
pub(super) fn short(s: &str) -> String {
    let mut c = s.chars().filter(|c| shows(*c));
    let mut out: String = c.by_ref().take(40).collect();
    if c.next().is_some() { out += "..."; }
    out
}
pub fn named(s: &str) -> bool { (1..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') }
fn user(s: &str) -> bool { s.len() <= 32 && s.starts_with(|c: char| c.is_ascii_lowercase() || c == '_') && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_') }
fn sentence(s: &str, most: usize) -> bool { !s.trim().is_empty() && s.chars().count() <= most && s.chars().all(shows) }
fn path(s: &str) -> bool { s.strip_prefix('/').is_some_and(|r| r.split('/').all(|p| !p.is_empty() && p != "." && p != "..")) && s.chars().all(shows) }
fn either(v: &str, yes: &str, no: &str) -> Option<bool> { if v == yes { Some(true) } else { (v == no).then_some(false) } }
/// Digits only: `parse` alone would take a plus in front.
fn count(s: &str) -> Option<u64> { if s.bytes().all(|b| b.is_ascii_digit()) { s.parse().ok() } else { None } }

fn text<'a>(s: &'a str, out: &mut String) -> Option<&'a str> {
    let mut c = s.strip_prefix('"')?.chars();
    loop { match c.next()? { '"' => return Some(c.as_str()), '\\' => out.push(c.next().filter(|c| *c == '"' || *c == '\\')?), c => out.push(c) } }
}
fn value(s: &str) -> Option<Value> {
    let mut one = String::new();
    if s.starts_with('"') { return text(s, &mut one)?.is_empty().then_some(Value::Text(one)); }
    let Some(mut s) = s.strip_prefix('[') else { return if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) { None } else { Some(Value::Number(s.parse().unwrap_or(u64::MAX))) } };
    let mut all = vec![];
    if s.trim() == "]" { return Some(Value::List(all)); }
    loop {
        s = s.trim_start();
        let mut one = String::new();
        // A number in a list is a value nobody takes, not a line that can't be read.
        let digits = s.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits > 0 { one.push('\0'); s = &s[digits..]; } else { s = text(s, &mut one)?; }
        all.push(one);
        s = s.trim_start();
        if let Some(rest) = s.strip_prefix(',') { s = rest; } else { return (s == "]").then_some(Value::List(all)); }
    }
}

fn every(s: &str) -> Option<When> {
    let (n, unit) = s.split_at_checked(s.len().checked_sub(1)?)?;
    let unit = match unit { "m" => 60, "h" => 3600, "d" => 86400, _ => return None };
    let t = count(n)?.checked_mul(unit)?;
    (60..=366 * 86400).contains(&t).then_some(When::Every(t as i64))
}
pub const DAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
fn time(s: &str) -> Option<When> {
    let minute = |s: &str| {
        let (h, m) = s.split_once(':').filter(|(h, m)| h.len() == 2 && m.len() == 2)?;
        let (h, m) = (count(h)?, count(m)?);
        (h < 24 && m < 60).then_some((h * 60 + m) as u32)
    };
    match s { "start" => return Some(When::Start), "sign-in" => return Some(When::SignIn), _ => {} }
    let Some((day, rest)) = s.split_once(' ') else { return minute(s).map(When::Day) };
    let day = DAYS.iter().position(|d| *d == day)?;
    Some(When::Week(day as u32, minute(rest)?))
}
fn size(s: &str) -> Option<u64> {
    let (n, unit) = s.split_once(' ')?;
    let size = count(n)?.checked_mul(match unit { "MB" => 1 << 20, "GB" => 1 << 30, _ => return None })?;
    (1 << 20..=1 << 40).contains(&size).then_some(size)
}
/// The same the other way round.
pub fn told(size: u64) -> String { if size % (1 << 30) == 0 { format!("{} GB", size >> 30) } else { format!("{} MB", size >> 20) } }

/// The line somebody may have meant.
fn meant(s: &str) -> Option<&'static str> {
    if s.len() > 20 { return None; }
    let s = s.to_ascii_lowercase();
    if let Some(w) = WORDS.iter().find(|w| w.0 == s) { return Some(w.1); }
    LINES.iter().map(|l| (far(&s, l.0), l.0)).min().filter(|(n, _)| *n <= 2 && n * 2 < s.len()).map(|m| m.1)
}
/// How many letters have to be changed, added or left out.
fn far(a: &str, b: &str) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.bytes().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.bytes().enumerate() { let up = row[j + 1]; row[j + 1] = (corner + (x != y) as usize).min(up + 1).min(row[j] + 1); corner = up; }
    }
    row[b.len()]
}

/// A file that isn't used, for the list, and what to tell whoever it belongs to. Nothing in it needs cleaning before it is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Refused { pub name: String, pub whose: Whose, pub folder: String, pub why: String }
/// Reads files in the order in which their folders count, and says which aren't used. With those of one person at most: two people may each have a
/// `nightly`. A file that is refused keeps its name, or a mistake in it
/// would let somebody else's file take its place.
pub fn gather(files: &[File]) -> (Vec<Service>, Vec<Refused>) {
    let (mut all, mut refused): (Vec<Service>, Vec<Refused>) = (vec![], vec![]);
    let (mut names, mut sockets) = (BTreeSet::new(), BTreeMap::new());
    let apps: BTreeSet<&str> = files.iter().map(app).filter(|a| named(a)).collect();
    for f in files {
        let Some(name) = f.name.strip_suffix(".service") else { continue };
        let folder: String = f.folder.chars().filter(|c| shows(*c)).collect();
        let no = |why: String| Refused { name: short(name), whose: f.whose, folder: folder.clone(), why };
        let not = |why: String| no(format!("{} in {folder} isn't used: {why}", short(f.name)));
        // One that can't be called so takes the name from nobody.
        if let Err(e) = right_name(f) { refused.push(no(e)); continue; }
        // `sync-files` can be of the app `sync` or of the app `sync-files`. It belongs to the one with the longer name.
        let better = (app(f).len() + 1..=name.len()).rev().filter(|n| *n == name.len() || name.as_bytes()[*n] == b'-').map(|n| &name[..n]).find(|a| f.whose == Whose::App && apps.contains(a));
        if let Some(a) = better { refused.push(not(format!("that name belongs to the app \"{a}\"."))); continue; }
        if !names.insert(name) { refused.push(not(format!("there is already a service called \"{}\".", short(name)))); continue; }
        let s = match read(f) { Ok(s) => s, Err(e) => { refused.push(no(e)); continue; } };
        if let Some(socket) = &s.socket {
            let socket = match socket { Socket::Path(p) => p.clone(), Socket::Port(n) => format!("127.0.0.1:{n}") };
            if let Some(first) = sockets.get(&socket) { refused.push(not(format!("\"{first}\" already has the socket {socket}."))); continue; }
            sockets.insert(socket, s.name.clone());
        }
        all.push(s);
    }
    (all, refused)
}

/// The order to start them in, who can't start, and what belongs in whose log. Those that are off, and jobs, have their place in it too.
pub struct Turns { pub order: Vec<usize>, pub refused: Vec<String>, pub notes: Vec<(usize, String)> }
/// A chain can be as long as there are files, so nothing here calls itself.
pub fn turns(all: &[Service]) -> Turns {
    let mut t = Turns { order: vec![], refused: vec![], notes: vec![] };
    let places: BTreeMap<&str, usize> = all.iter().enumerate().map(|(i, s)| (&s.name[..], i)).collect();
    let mut next: Vec<Vec<usize>> = vec![];
    for (i, s) in all.iter().enumerate() {
        let mut waits = vec![];
        for a in s.after.iter().collect::<BTreeSet<_>>() {
            // What comes later, or belongs to another app, is as if it weren't there. Else a person's file could hold up AXIOM's own services.
            let seen = places.get(&a[..]).map(|p| (*p, &all[*p])).filter(|(_, o)| o.whose < s.whose || o.folder == s.folder);
            let why = match seen {
                None => ": no service in its own folder or an earlier one has that name, or its file was refused",
                Some((_, o)) if !o.on => ", which is off",
                Some((_, o)) if o.timed() => ", which runs only at its times",
                Some((_, o)) if o.user == "person" && s.user != "person" => ", which starts only when somebody signs in",
                Some((p, _)) => { waits.push(p); continue; }
            };
            t.notes.push((i, format!("It doesn't wait for \"{a}\"{why}.")));
        }
        next.push(waits);
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, g) in circles(&next).into_iter().enumerate() { groups.entry(g).or_default().push(i); }
    let mut stuck = vec![false; all.len()];
    let mut found: Vec<&Vec<usize>> = groups.values().filter(|g| g.len() > 1 || next[g[0]].contains(&g[0])).collect();
    found.sort();
    for g in found {
        for i in g { stuck[*i] = true; }
        let names = g.iter().take(10).map(|i| &all[*i].name[..]).collect::<Vec<_>>().join(", ");
        let more = if g.len() > 10 { format!(" and {} more", g.len() - 10) } else { String::new() };
        t.refused.push(if g.len() == 1 { format!("{names} waits for itself, so it can't start.") } else { format!("These services wait for each other, so none of them can start: {names}{more}.") });
    }
    let (mut left, mut waiting, mut ready) = (vec![0; all.len()], vec![vec![]; all.len()], BTreeSet::new());
    for i in (0..all.len()).filter(|i| !stuck[*i]) {
        for p in &next[i] {
            if stuck[*p] { t.notes.push((i, format!("It doesn't wait for \"{}\", which can't start.", all[*p].name))); } else { left[i] += 1; waiting[*p].push(i); }
        }
        if left[i] == 0 { ready.insert(i); }
    }
    while let Some(i) = ready.pop_first() {
        t.order.push(i);
        for w in &waiting[i] { left[*w] -= 1; if left[*w] == 0 { ready.insert(*w); } }
    }
    t
}
/// Gives those that can reach each other the same number (Tarjan's way, with a list in place of calls).
fn circles(next: &[Vec<usize>]) -> Vec<usize> {
    const NONE: usize = usize::MAX;
    let n = next.len();
    let (mut seen, mut low, mut group, mut edge) = (vec![NONE; n], vec![NONE; n], vec![NONE; n], vec![0; n]);
    let (mut open, mut path, mut count) = (vec![], vec![], 0);
    for start in 0..n {
        if seen[start] == NONE { path.push(start); }
        while let Some(&i) = path.last() {
            if seen[i] == NONE { (seen[i], low[i]) = (count, count); count += 1; open.push(i); }
            if let Some(&to) = next[i].get(edge[i]) {
                edge[i] += 1;
                if seen[to] == NONE { path.push(to); } else if group[to] == NONE { low[i] = low[i].min(seen[to]); }
                continue;
            }
            path.pop();
            if low[i] == seen[i] { while let Some(m) = open.pop() { group[m] = i; if m == i { break; } } }
            if let Some(&up) = path.last() { low[up] = low[up].min(low[i]); }
        }
    }
    group
}

const DAY: i64 = 86400;
/// 2026-01-01. No clock that shows less has been set.
pub const SET: i64 = 1_767_225_600;
/// A time that passed this long ago hasn't been missed, only looked at late.
const LATE: i64 = 60;

/// When a service was first seen, last turned on or given another time; when it last started, tries after a failure left out; when that ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Past { pub since: i64, pub start: Option<i64>, pub end: Option<i64> }
/// What a wrong clock left, put right as soon as the clock is. Whoever keeps `past` asks this first and writes the answer down. Without it a
/// nightly job put in months ago would run at once when its last start is dropped, and one whose time always finds the computer off never.
pub fn settled(past: Past, now: i64) -> Past {
    if now < SET { return past; }
    let right = |t: &i64| (SET..=now.saturating_add(3600)).contains(t);
    match past.start {
        Some(start) if !right(&start) => Past { since: now, start: None, end: None },
        start => Past { since: if right(&past.since) { past.since } else { start.unwrap_or(now) }, start, end: past.end.filter(right) },
    }
}
/// When it is due, never before `now`: a time that has passed means now, however many did. One that came while it ran is left out, or what takes
/// longer than its step would never stop. Nothing for a service without a time, and for one with a time of the day while the clock isn't set: ask again when it is.
pub fn next(s: &Service, past: Past, now: i64, zone_file: &[u8]) -> Option<i64> {
    // A clock that was wrong left a time behind that says nothing. To take it for now instead would put the job off each time somebody asks.
    let believed = |t: &i64| *t <= now.saturating_add(3600);
    let recent = now.saturating_sub(LATE + 1);
    let start = past.start.filter(believed);
    // An end from before the start is that of an earlier run.
    let end = past.end.filter(|e| believed(e) && start.is_some_and(|s| *e >= s));
    let (day, minute) = match s.when {
        When::Always | When::Start | When::SignIn => return None,
        When::Every(n) => {
            let Some(start) = start else { return Some(now) };
            let after = end.unwrap_or(start).max(if s.missed { start } else { recent });
            let steps = after.saturating_sub(start).div_euclid(n.max(1)).saturating_add(1);
            return Some(start.saturating_add(steps.saturating_mul(n)).max(now));
        }
        When::Day(m) => (None, m as i64),
        When::Week(d, m) => (Some(d as i64), m as i64),
    };
    if now < SET { return None; }
    // What was turned off on purpose has missed nothing, so the latest of them counts.
    let last = start.into_iter().chain(end).chain([past.since]).filter(|t| *t >= SET && believed(t)).max().unwrap_or(recent);
    let after = if s.missed { last } else { last.max(recent) };
    // One moment for each day by the clocks there, never 24 hours more: days are longer and shorter when clocks change.
    let today = after.saturating_add(super::zone::offset(zone_file, after) as i64).div_euclid(DAY);
    (today - 2..=today + 10).filter(|d| day.is_none_or(|w| super::zone::weekday(*d) == w))
        .map(|d| super::zone::moment(zone_file, d.saturating_mul(DAY).saturating_add(minute * 60))).find(|t| *t > after).map(|t| t.max(now))
}
