//! What a person has chosen, in `/etc/axiom/settings`, and the time zone, for the kernel and through `/etc/localtime` for every program.
//! `docs/specs/14-settings.md` has the rules. A file that can't be read is never taken for an empty one: what was in use stays.
use crate::{fs::{self, Data, Kind, Node, NodeRef}, log, mem, arch::Global, zone};
use alloc::{format, string::{String, ToString}, vec::Vec};
use core::sync::atomic::{AtomicI32, Ordering::Relaxed};
pub mod text;

const FILE: &str = "/etc/axiom/settings";
const ZONES: &str = "/usr/share/zoneinfo/";
const PLACE: &str = "/etc/localtime";
const NAME: &str = "/etc/timezone";
/// Neither file is read when it is larger. The largest zone has 4 KB.
const MOST: u64 = 64 << 10;

/// Which file, or link, it was: its number and version.
type Seen = Option<(u64, u64)>;
/// `zone` is empty for a file of a person's own in the link's place. `rules` is the zone's file. `told` is the settings file whose mistakes are in the log.
struct Now { zone: String, rules: Vec<u8>, twelve: bool, seen: [Seen; 2], told: Seen }
static NOW: Global<Now> = Global::new(Now { zone: String::new(), rules: Vec::new(), twelve: false, seen: [None; 2], told: None });
/// Seconds that clocks are ahead of UTC, worked out when the minute changes. The timer's interrupt reads it for the page with the time.
static OFFSET: AtomicI32 = AtomicI32::new(0);

pub fn offset() -> i64 { OFFSET.load(Relaxed) as i64 }
pub fn clock() -> String { let n = NOW.get(); text::clock((fs::unix_ns() / 1_000_000_000) as i64 + offset(), n.twelve, n.rules.is_empty() || text::is_utc(&n.zone)) }

/// Before the save disk is read: what every start has. `given` is the zone that the virtual computer was told.
pub fn given(given: Option<Vec<u8>>) {
    let given = given.and_then(|g| String::from_utf8(g).ok()).filter(|z| matches!(zone_file(z), Ok(Some(_))));
    fs::mkdirs("/etc/axiom");
    point(given.as_deref().unwrap_or("UTC"));
}
/// After it was read.
pub fn init() { if let Err(e) = apply() { log!("[axiom] settings: error {e} while reading, so the clock shows UTC"); } minute(); }
/// When the minute changes, which is also when clocks do.
pub fn minute() {
    if seen() != NOW.get().seen { let _ = apply(); }
    OFFSET.store(zone::offset(&NOW.get().rules, (fs::unix_ns() / 1_000_000_000) as i64), Relaxed);
}

fn seen() -> [Seen; 2] { [fs::lookup(FILE), fs::resolve(PLACE, false).map(|r| r.0)].map(|n| n.ok().map(|n| (n.ino, n.ver.get()))) }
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
    fs::normalize(fs::split(&at).0, to).strip_prefix(ZONES).map(|z| z.to_string())
}
/// The zone that `/etc/localtime` gives to programs.
fn placed() -> Result<Option<(String, Vec<u8>)>, i32> {
    if let Some(z) = linked() { return Ok(zone_file(&z)?.map(|b| (z, b))); }
    let Ok((n, _)) = fs::resolve(PLACE, false) else { return Ok(None) };
    Ok(small(&n)?.filter(|b| b.starts_with(b"TZif")).map(|b| (String::new(), b)))
}
/// Puts something in a file's place, but never in that of a folder or a pipe.
fn put(ours: &'static str, new: NodeRef) {
    let Ok((up, name)) = fs::parent(ours) else { return log!("[axiom] settings: {ours} has no place to be") };
    if up.get(&name).is_some_and(|n| !matches!(&*n.kind.borrow(), Kind::File(_) | Kind::Link(_))) { return log!("[axiom] settings: {ours} is no file, so it stays as it is"); }
    up.insert(&name, new);
}
/// Has all programs use a zone. Changes only what says something else, or every start would save it.
fn point(zone: &str) {
    if linked().as_deref() != Some(zone) { put(PLACE, Node::new(Kind::Link(format!("{ZONES}{zone}")), 0o777)); }
    let line = format!("{zone}\n");
    // Without memory to look it is written anew.
    if !fs::resolve(NAME, false).is_ok_and(|(n, _)| small(&n).is_ok_and(|b| b.is_some_and(|b| b == line.as_bytes()))) { put(NAME, Node::new(Kind::File(Data::Own(line.into_bytes())), 0o644)); }
}

/// Reads the settings and does what they say. An error: a file couldn't be read, and nothing has changed.
pub fn apply() -> Result<(), i32> {
    let file = fs::lookup(FILE).ok();
    let now = NOW.get();
    let which = file.as_ref().map(|n| (n.ino, n.ver.get()));
    let first = now.told != which;
    let wrong = |what: &str| if first { log!("[axiom] settings: {what}"); };
    let bytes = match &file { Some(n) => small(n)?, None => Some(Vec::new()) };
    if bytes.is_none() { wrong("this is no file, or too large, so it isn't used"); }
    let bytes = bytes.unwrap_or_default();
    let chosen = text::read(&bytes);
    // The log never says what somebody wrote: every program can read it.
    let zone = match chosen.zone { Some(z) => { let f = zone_file(z)?; if f.is_none() { wrong("the zone isn't valid"); } f.map(|b| (z.to_string(), b)) } None => None };
    let picked = zone.is_some();
    // One that isn't valid leaves what is in use, and at the start nothing is.
    let zone = if picked || chosen.zone.is_some() && !now.rules.is_empty() { zone } else { placed()? };
    now.twelve = match chosen.clock.map(text::twelve) { Some(Some(t)) => t, Some(None) => { wrong("the clock isn't valid"); now.twelve } None => false };
    if let Some((name, rules)) = zone { (now.zone, now.rules) = (name, rules); } else if now.rules.is_empty() { now.zone = "UTC".into(); }
    if picked || !now.zone.is_empty() && linked().as_deref() == Some(&now.zone) { point(&now.zone); }
    (now.seen, now.told) = (seen(), which);
    OFFSET.store(zone::offset(&now.rules, (fs::unix_ns() / 1_000_000_000) as i64), Relaxed);
    crate::desktop::redraw();
    Ok(())
}
