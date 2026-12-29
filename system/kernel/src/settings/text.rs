//! What is written in `/etc/axiom/settings`, which names a time zone can have, and what the clock says. Nothing here knows about the kernel, so
//! `tests/settings.rs` and the workshop can use it too. `docs/specs/14-settings.md` has the rules.
use alloc::{collections::BTreeMap, format, string::{String, ToString}, vec::Vec};

/// The values as they are written, if they are there. Whether one is valid is asked separately, or the log couldn't say which isn't.
pub struct Chosen<'a> { pub zone: Option<&'a str>, pub keys: Option<&'a str>, pub clock: Option<&'a str> }
fn setting(line: &[u8]) -> Option<(&str, &str)> {
    let l = core::str::from_utf8(line).ok()?.trim();
    let (key, value) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
    Some((key, value.trim()))
}
/// A line for each setting: its name, and the rest is its value. The last of two counts. What isn't known is somebody else's.
pub fn read(text: &[u8]) -> Chosen<'_> {
    let mut c = Chosen { zone: None, keys: None, clock: None };
    for (key, value) in text.split(|b| *b == b'\n').filter_map(setting) {
        match key { "zone" => c.zone = Some(value), "keys" => c.keys = Some(value), "clock" => c.clock = Some(value), _ => {} }
    }
    c
}
/// The text with another value for a key, and every other byte as it was. The line that counts changes, which is the last one.
pub fn change(text: &[u8], key: &str, value: &str) -> Vec<u8> {
    let (mut at, mut found) = (0, None);
    for l in text.split(|b| *b == b'\n') {
        if let Some((k, v)) = setting(l) && k == key { found = Some((at, at + l.len(), v == value)); }
        at += l.len() + 1;
    }
    match found {
        Some((_, _, true)) => text.to_vec(),
        Some((from, to, _)) => [&text[..from], key.as_bytes(), b" ", value.as_bytes(), if text[from..to].ends_with(b"\r") { b"\r" } else { b"" }, &text[to..]].concat(),
        None => [text, if text.last().is_some_and(|b| *b != b'\n') { b"\n" } else { b"" }, key.as_bytes(), b" ", value.as_bytes(), b"\n"].concat(),
    }
}
fn lines(t: &[u8]) -> impl Iterator<Item = &str> { t.split(|b| *b == b'\n').filter_map(|l| core::str::from_utf8(l).ok()).map(|l| l.trim_end_matches('\r')) }
/// The places in `zone.tab`, by their names, each with its country's name from `iso3166.tab`, or its two letters. The files may be anybody's.
pub fn places(tab: &[u8], countries: &[u8]) -> Vec<(String, String)> {
    let country = |c: &str| c.len() == 2 && c.bytes().all(|c| c.is_ascii_uppercase());
    let names: BTreeMap<&str, &str> = lines(countries).filter_map(|l| l.split_once('\t')).filter(|(c, n)| country(c) && !n.is_empty() && n.len() <= 64 && !n.contains(char::is_control)).collect();
    let mut all: Vec<(String, String)> = lines(tab).filter_map(|l| {
        let mut p = l.split('\t');
        let (c, z) = (p.next()?, p.nth(1)?);
        (country(c) && named(z) && z.contains('/')).then(|| (z.to_string(), names.get(c).unwrap_or(&c).to_string()))
    }).take(1000).collect();
    all.sort();
    all.dedup_by(|a, b| a.0 == b.0);
    all
}
/// Whether the clock goes to 12 twice a day, if this says either.
pub fn twelve(clock: &str) -> Option<bool> { match clock { "12" => Some(true), "24" => Some(false), _ => None } }
/// Whether a zone can have this name. It never leads out of the folder by itself; a link in there still can.
pub fn named(n: &str) -> bool { n.len() <= 64 && n.split('/').all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'+' | b'-'))) }
pub fn is_utc(zone: &str) -> bool { matches!(zone.strip_prefix("Etc/").unwrap_or(zone), "UTC" | "UCT" | "Universal" | "Zulu") }
/// `local` is in seconds, by the clocks there.
pub fn clock(local: i64, twelve: bool, utc: bool) -> String {
    let (h, m, utc) = (local.div_euclid(3600).rem_euclid(24), local.div_euclid(60).rem_euclid(60), if utc { " UTC" } else { "" });
    if twelve { format!("{}:{m:02} {}{utc}", (h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" }) } else { format!("{h:02}:{m:02}{utc}") }
}
