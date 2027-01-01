//! What the desktop is told about an app that lies under `/apps` (46): the file `/apps/<id>/App`, which the workshop writes from the app's recipe. Compiled into the workshop, the kernel and
//! `open`. Every program can write there until 50, so nothing in it is believed: this imports nothing, takes no memory and never panics.
#![allow(dead_code)]

/// The most bytes that an `App` file has.
pub const MOST: usize = 4096;
/// Dots on a side of an `Icon` file, each `0xAARRGGBB` with the lowest byte first.
pub const SIDE: usize = 24;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct App<'a> { pub name: &'a str, pub version: &'a str, /** The whole path of what starts it */ pub start: &'a str, /** Started with `/axiom/as-person` */ pub person: bool, /** Words with one space between two */ pub opens: &'a str }
/// Whether an app's folder may be called so: the same rule as for its services (63).
pub fn is_id(s: &str) -> bool { (1..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') }
/// A folder's name too, beside the files `App` and `Icon`, on a disk that doesn't tell capitals apart.
pub fn is_version(s: &str) -> bool { (1..=32).contains(&s.len()) && !matches!(s, "app" | "icon") && !s.starts_with('.') && !s.ends_with('.') && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-.".contains(&b)) }
/// What a person reads in the menu: only letters that can be seen, and few enough for a line.
pub fn is_name(s: &str) -> bool { !s.is_empty() && s.trim() == s && s.chars().count() <= 40 && s.chars().all(|c| c.is_alphanumeric() && !"\u{115f}\u{1160}\u{3164}\u{ffa0}".contains(c) || " +-._&'!".contains(c)) }
/// A kind of thing that an app opens: `http`, `html`.
pub fn is_kind(s: &str) -> bool { !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) }

/// None: this isn't what the workshop writes, and the app doesn't count.
pub fn parse<'a>(id: &str, text: &'a [u8]) -> Option<App<'a>> {
    if text.len() > MOST || !is_id(id) { return None; }
    let text = core::str::from_utf8(text).ok()?.strip_suffix('\n')?;
    let mut all = [None::<&str>; 5];
    for line in text.split('\n') {
        let (key, value) = line.split_once(' ')?;
        let i = ["name", "version", "start", "person", "opens"].iter().position(|k| *k == key)?;
        if value.is_empty() || value.chars().any(char::is_control) || all[i].replace(value).is_some() { return None; }
    }
    let [Some(name), Some(version), Some(start), person, opens] = all else { return None };
    let inside = start.strip_prefix("/apps/")?.strip_prefix(id)?.strip_prefix('/')?.strip_prefix(version)?.strip_prefix('/')?;
    let good = is_name(name) && is_version(version) && inside.split('/').all(|p| !matches!(p, "" | "." | "..")) && person.is_none_or(|p| p == "yes") && opens.is_none_or(|o| o.split(' ').all(is_kind));
    good.then_some(App { name, version, start, person: person.is_some(), opens: opens.unwrap_or("") })
}
impl App<'_> { pub fn opens(&self, kind: &str) -> bool { is_kind(kind) && self.opens.split(' ').any(|k| k == kind) } }
