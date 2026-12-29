//! What a person has chosen, in `/etc/axiom/settings`, and the time zone, for the kernel and through `/etc/localtime` for every program.
//! `docs/specs/14-settings.md` has the rules. A file that can't be read is never taken for an empty one: what was in use stays.
use crate::{fs::{self, Data, Kind, Node, NodeRef}, keys, log, log_passing, mem, arch::Global, zone};
use alloc::{format, string::{String, ToString}, vec::Vec};
use core::sync::atomic::{AtomicI32, AtomicU8, Ordering::Relaxed};
pub mod text;

const FILE: &str = "/etc/axiom/settings";
const ZONES: &str = "/usr/share/zoneinfo/";
const PLACE: &str = "/etc/localtime";
const NAME: &str = "/etc/timezone";
/// Neither file is read when it is larger. The largest zone has 4 KB.
const MOST: u64 = 64 << 10;

/// Which file, or link, it was: its number and version.
type Seen = Option<(u64, u64)>;
/// `zone` is empty for a file of a person's own. `rules` is the zone's file, or nothing for UTC. `seen`: the settings, what stands at `PLACE`, and where that leads.
struct Now { zone: String, rules: Vec<u8>, twelve: bool, seen: [Seen; 3] }
static NOW: Global<Now> = Global::new(Now { zone: String::new(), rules: Vec::new(), twelve: false, seen: [None; 3] });
/// Seconds that clocks are ahead of UTC, worked out when the minute changes. The timer's interrupt reads it for the page with the time.
static OFFSET: AtomicI32 = AtomicI32::new(0);

/// The keyboard's, as a number of `keys::NAMES`.
static LAYOUT: AtomicU8 = AtomicU8::new(0);

pub fn layout() -> u8 { LAYOUT.load(Relaxed) }
pub fn offset() -> i64 { OFFSET.load(Relaxed) as i64 }
pub fn clock() -> String { let n = NOW.get(); text::clock((fs::unix_ns() / 1_000_000_000) as i64 + offset(), n.twelve, n.rules.is_empty() || text::is_utc(&n.zone)) }

/// The zone in use, by its name, which a file of a person's own hasn't, and whether the clock goes to 12 twice a day.
pub fn now() -> (&'static str, bool) { let n = NOW.get(); (&n.zone, n.twelve) }
/// The places a person can choose, with their countries. Nothing if the lists aren't there or can't be read.
pub fn places() -> Vec<(String, String)> {
    let list = |name: &str| fs::lookup(&format!("{ZONES}{name}")).and_then(|n| small(&n)).ok().flatten();
    if mem::tight(1 << 20) { return Vec::new(); }
    list("zone.tab").map_or(Vec::new(), |t| text::places(&t, &list("iso3166.tab").unwrap_or_default()))
}
/// What the Settings window does: changes one line of the file, and then the same as `SETTINGS 0`. Otherwise it says why nothing has changed, or what
/// hasn't. Nobody may have borrowed the desktop: `apply` asks for it.
pub fn choose(key: &str, value: &str) -> Result<(), &'static str> {
    const LARGE: &str = "The settings file is too large, so nothing was changed.";
    const ODD: &str = "/etc/axiom/settings is no ordinary file, so nothing was changed.";
    let why = crate::desktop::trouble;
    if key == "zone" && zone_file(value).map_err(why)?.is_none() { return Err("This place's time isn't on the disk, so nothing was changed."); }
    // A link that leads nowhere is somebody's too, and a new file would take its place.
    let file = match fs::lookup(FILE) { Ok(n) => Some(n), Err(2) if fs::resolve(FILE, false).is_ok() => return Err(ODD), Err(2) => None, Err(e) => return Err(why(e)) };
    let old = match &file {
        Some(n) if !n.is_file() => return Err(ODD),
        Some(n) => small(n).map_err(why)?.ok_or(LARGE)?,
        None => Vec::new(),
    };
    if mem::tight(3 * old.len() + 4096) { return Err(why(12)); }
    let new = text::change(&old, key, value);
    if new.len() as u64 > MOST { return Err(LARGE); }
    if file.is_none() || new != old {
        match file { Some(n) => n.replace(new), None => { fs::mkdirs("/etc/axiom"); fs::create(FILE, Node::new(Kind::File(Data::Own(new)), 0o644)).map(|_| ()) } }.map_err(why)?;
    }
    // The line is written by now, and every minute tries again what couldn't be read.
    apply().map_err(|_| "This is in the settings file now, but not all of it could be read. AXIOM tries again every minute.")?;
    if key == "zone" && linked().as_deref() != Some(value) { return Err("Programs keep their old time: /etc/localtime is no file."); }
    Ok(())
}

/// Before the save disk is read: what every start has. `given` is the zone that the virtual computer was told.
pub fn given(given: Option<Vec<u8>>) {
    let given = given.and_then(|g| String::from_utf8(g).ok()).filter(|z| matches!(zone_file(z), Ok(Some(_))));
    fs::mkdirs("/etc/axiom");
    point(given.as_deref().unwrap_or("UTC"), true);
}
/// After it was read.
pub fn init() { if let Err(e) = apply() { log!("[axiom] settings: error {e} while reading, so the clock shows UTC"); } minute(); }
/// When the minute changes, which is also when clocks do.
pub fn minute() {
    if seen() != NOW.get().seen { let _ = apply(); }
    OFFSET.store(zone::offset(&NOW.get().rules, (fs::unix_ns() / 1_000_000_000) as i64), Relaxed);
}

fn seen() -> [Seen; 3] { [fs::lookup(FILE), fs::resolve(PLACE, false).map(|r| r.0), fs::resolve(PLACE, true).map(|r| r.0)].map(|n| n.ok().map(|n| (n.ino, n.ver.get()))) }
/// `None`: it isn't an ordinary file, or too large.
fn small(n: &Node) -> Result<Option<Vec<u8>>, i32> {
    if !n.is_file() || n.len() > MOST { return Ok(None); }
    let len = n.len() as usize;
    if mem::tight(len) { return Err(12); }
    let mut b = alloc::vec![0; len];
    let got = n.read_at(0, &mut b)?;
    b.truncate(got);
    Ok(Some(b))
}
/// The file of a zone. `None`: there is no zone of that name. A link in that folder may not lead out of it.
fn zone_file(name: &str) -> Result<Option<Vec<u8>>, i32> {
    if !text::named(name) { return Ok(None); }
    let Ok((n, real)) = fs::resolve(&format!("{ZONES}{name}"), true) else { return Ok(None) };
    if !real.starts_with(ZONES) { return Ok(None); }
    Ok(small(&n)?.filter(|b| b.starts_with(b"TZif")))
}
/// The name of the zone that `/etc/localtime` leads to.
fn linked() -> Option<String> {
    let (n, at) = fs::resolve(PLACE, false).ok()?;
    let Kind::Link(to) = &*n.kind.borrow() else { return None };
    fs::normalize(fs::split(&at).0, to).strip_prefix(ZONES).filter(|z| text::named(z)).map(|z| z.to_string())
}
/// The zone that `/etc/localtime` gives to programs, whatever it leads to. Where they find none, it is UTC for them.
fn placed() -> Result<(String, Vec<u8>), i32> {
    let utc = ("UTC".to_string(), Vec::new());
    let (n, real) = match fs::resolve(PLACE, true) { Ok(r) => r, Err(5) => return Err(5), Err(12) => return Err(12), Err(_) => return Ok(utc) };
    let name = linked().or_else(|| real.strip_prefix(ZONES).map(|z| z.to_string())).unwrap_or_default();
    Ok(small(&n)?.filter(|b| b.starts_with(b"TZif")).map_or(utc, |b| (name, b)))
}
/// Puts something in a file's place, but never in that of a folder or a pipe. `say`: that isn't in the log yet.
fn put(ours: &'static str, new: NodeRef, say: bool) {
    let why = |what: &str| if say { log_passing!("[axiom] settings: {ours} {what}"); };
    let Ok((up, name)) = fs::parent(ours) else { return why("has no place to be") };
    if up.get(&name).is_some_and(|n| !matches!(&*n.kind.borrow(), Kind::File(_) | Kind::Link(_))) { return why("is no file, so it stays as it is"); }
    up.insert(&name, new);
}
/// Has all programs use a zone. Changes only what says something else, or every start would save it.
fn point(zone: &str, say: bool) {
    if linked().as_deref() != Some(zone) { put(PLACE, Node::new(Kind::Link(format!("{ZONES}{zone}")), 0o777), say); }
    let line = format!("{zone}\n");
    // Without memory to look it is written anew.
    if !fs::resolve(NAME, false).is_ok_and(|(n, _)| small(&n).is_ok_and(|b| b.is_some_and(|b| b == line.as_bytes()))) { put(NAME, Node::new(Kind::File(Data::Own(line.into_bytes())), 0o644), say); }
}

/// Reads the settings and does what they say. An error: a file couldn't be read, and nothing has changed.
pub fn apply() -> Result<(), i32> {
    let file = fs::lookup(FILE).ok();
    let now = NOW.get();
    // A mistake is told once. These lines aren't kept over a restart: a program could make many, and push out what matters.
    let first = seen()[..2] != now.seen[..2];
    let wrong = |what: &str| if first { log_passing!("[axiom] settings: {what}"); };
    let bytes = match &file { Some(n) => small(n)?, None => Some(Vec::new()) };
    if bytes.is_none() { wrong("this is no file, or too large, so it isn't used"); }
    let bytes = bytes.unwrap_or_default();
    let chosen = text::read(&bytes);
    // The log never says what somebody wrote: every program can read it.
    let zone = match chosen.zone { Some(z) => { let f = zone_file(z)?; if f.is_none() { wrong("the zone isn't valid"); } f.map(|b| (z.to_string(), b)) } None => None };
    let picked = zone.is_some();
    // One that isn't valid leaves what is in use, which is where `/etc/localtime` leads.
    (now.zone, now.rules) = match zone { Some(z) => z, None => placed()? };
    now.twelve = match chosen.clock.map(text::twelve) { Some(Some(t)) => t, Some(None) => { wrong("the clock isn't valid"); now.twelve } None => false };
    if picked || !now.zone.is_empty() && linked().as_deref() == Some(&now.zone) { point(&now.zone, first); }
    match chosen.keys.map(keys::number) { Some(Some(l)) => LAYOUT.store(l, Relaxed), Some(None) => wrong("the keyboard isn't valid"), None => LAYOUT.store(0, Relaxed) }
    now.seen = seen();
    OFFSET.store(zone::offset(&now.rules, (fs::unix_ns() / 1_000_000_000) as i64), Relaxed);
    crate::desktop::redraw();
    Ok(())
}
