//! What is written in `/etc/axiom/settings`, which names a time zone can have, and what the clock says. Nothing here knows about the kernel, so
//! `tests/settings.rs` and the workshop can use it too. `docs/specs/14-settings.md` has the rules.
use alloc::{format, string::String};

/// The values as they are written, if they are there. Whether one is valid is asked separately, or the log couldn't say which isn't.
pub struct Chosen<'a> { pub zone: Option<&'a str>, pub keys: Option<&'a str>, pub clock: Option<&'a str> }
/// A line for each setting: its name, and the rest is its value. The last of two counts. What isn't known is somebody else's.
pub fn read(text: &[u8]) -> Chosen<'_> {
    let mut c = Chosen { zone: None, keys: None, clock: None };
    for l in text.split(|b| *b == b'\n').filter_map(|l| core::str::from_utf8(l).ok()) {
        let (key, value) = l.trim().split_once(char::is_whitespace).unwrap_or((l.trim(), ""));
        match key { "zone" => c.zone = Some(value.trim()), "keys" => c.keys = Some(value.trim()), "clock" => c.clock = Some(value.trim()), _ => {} }
    }
    c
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
