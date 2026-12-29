//! Local time and time zones for Windows programs. `system/zone.rs` does the arithmetic; `docs/specs/14-settings.md`, "Windows programs", has the rules:
//! "now" goes by today's offset, and everything that is given a time by the offset of that time.
use crate::{api, base::*, crt::{SCRATCH, asctime}, kernel::{date, now}};
use userland::{ahead, here, zone};

const DAY: i64 = 86400;
/// Seconds between Windows' year 1601 and 1970.
const BEFORE: i64 = 11_644_473_600;
/// C's fields for a moment, by clocks in UTC: seconds, minutes, hours, day, month from 0, years since 1900, day of the week and of the year.
fn civil(t: i64) -> [i32; 9] {
    let (days, s) = (t.div_euclid(DAY), t.rem_euclid(DAY) as i32);
    let (y, m, d) = zone::date(days);
    [s % 60, s / 60 % 60, s / 3600, d as i32, m as i32 - 1, y.saturating_sub(1900) as i32, zone::weekday(days) as i32, (days - zone::days(y, 1, 1)) as i32, 0]
}
/// The other way. Fields may be larger than usual: the 32nd of a month is the first of the next.
fn seconds(t: &[i32; 9]) -> i64 {
    let t = t.map(|n| n as i64);
    (zone::days(t[5] + 1900 + t[4].div_euclid(12), t[4].rem_euclid(12) + 1, 1) + t[3] - 1) * DAY + t[2] * 3600 + t[1] * 60 + t[0]
}
/// The two offsets that take turns, the smaller one first, with the name of each. The larger one is summer time, whatever a place calls it.
struct Turns { small: (i64, String), large: (i64, String), /** When each begins, by the clocks before. */ begins: [[i64; 4]; 2] }
fn turns(z: &[u8]) -> Option<Turns> {
    let y = zone::yearly(z)?;
    let o = y.other?;
    let text = |n: &[u8]| String::from_utf8_lossy(n).into_owned();
    let (usual, other) = ((y.usual, text(y.name)), (o.offset, text(o.name)));
    Some(if usual.0 <= other.0 { Turns { small: usual, large: other, begins: [o.to, o.from] } } else { Turns { small: other, large: usual, begins: [o.from, o.to] } })
}
fn is_summer(z: &[u8], t: i64) -> bool { turns(z).is_some_and(|w| w.small.0 != w.large.0 && zone::offset(z, t) as i64 == w.large.0) }
fn local(t: i64) -> [i32; 9] { let z = here(); let mut c = civil(t.saturating_add(zone::offset(&z, t) as i64)); c[8] = is_summer(&z, t) as i32; c }
/// The name of the time here, in summer or not, and how far it is ahead of UTC.
pub fn called(summer: bool) -> (String, i64) {
    let (z, t) = (here(), unix(now()));
    if let Some(w) = turns(&z) { return if summer { (w.large.1, w.large.0) } else { (w.small.1, w.small.0) }; }
    let o = zone::offset(&z, t) as i64;
    match zone::yearly(&z) {
        Some(y) if y.usual == o => (String::from_utf8_lossy(y.name).into_owned(), o),
        _ if o == 0 => ("UTC".into(), 0),
        _ => (format!("{}{:02}{:02}", if o < 0 { '-' } else { '+' }, o.abs() / 3600, o.abs() / 60 % 60), o),
    }
}
fn unix(t: u64) -> i64 { (t / 10_000_000) as i64 - BEFORE }
/// Windows' time so many seconds later, if that is one.
fn later(t: u64, by: i64) -> Option<u64> { t.checked_add_signed(by * 10_000_000).filter(|t| *t < 1 << 63) }
/// Windows' time for its fields.
fn stamp(t: &[u16; 8]) -> Option<u64> {
    let n = t.map(|n| n as i64);
    if !(1601..=30827).contains(&n[0]) || !(1..=12).contains(&n[1]) || n[4] > 23 || n[5] > 59 || n[6] > 59 || n[7] > 999 { return None; }
    let days = zone::days(n[0], n[1], n[3]);
    // The 31st of February is no day.
    if n[3] < 1 || zone::date(days) != (n[0], n[1], n[3]) { return None; }
    Some(((days * DAY + n[4] * 3600 + n[5] * 60 + n[6] + BEFORE) * 10_000_000 + n[7] * 10_000) as u64)
}
/// How Windows writes down a change of every year: the day of the week and which of them in the month, with year 0. It has no way to say an hour before 0 or
/// after 23, which some places have. There it is the day of `year`, for both changes: one with a year and one without don't go together.
fn change(c: [i64; 4], year: Option<i64>) -> [u16; 8] {
    let [month, week, day, time] = c;
    if let Some(year) = year { return date(((zone::moment_of(c, year) + BEFORE) * 10_000_000) as u64); }
    [0, month as u16, day as u16, week as u16, (time / 3600) as u16, (time / 60 % 60) as u16, (time % 60) as u16, 0]
}
/// What `GetTimeZoneInformation` writes, 172 bytes, and what it answers.
fn information() -> ([u8; 172], u32) {
    let (z, t) = (here(), unix(now()));
    let o = zone::offset(&z, t) as i64;
    let mut b = [0u8; 172];
    let mut at = |i: usize, v: &[u8]| b[i..i + v.len()].copy_from_slice(v);
    let text = |s: &str| s.encode_utf16().take(31).flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
    let minutes = |s: i64| ((s / 60) as i32).to_le_bytes();
    // What holds now may not be one of the two: some places have a list for years to come, and no rule.
    let Some(w) = turns(&z).filter(|w| o == w.small.0 || o == w.large.0) else {
        at(0, &minutes(-o));
        for i in [4, 88] { at(i, &text(&called(false).0)); }
        return (b, 0);
    };
    let year = w.begins.iter().any(|c| !(0..DAY).contains(&c[3])).then(|| zone::date((t + o).div_euclid(DAY)).0);
    at(0, &minutes(-w.small.0));
    for (i, name, c) in [(4, &w.small.1, w.begins[0]), (88, &w.large.1, w.begins[1])] {
        at(i, &text(name));
        at(i + 64, &change(c, year).iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>());
    }
    at(168, &minutes(w.small.0 - w.large.0));
    (b, if o == w.large.0 { 2 } else { 1 })
}
/// How far the clocks are ahead of UTC at a moment, in a zone that a program describes as `information` does. `None`: it makes no sense.
unsafe fn ahead_in(p: usize, t: i64) -> Option<i64> {
    let (bias, dates) = unsafe { ([0, 84, 168].map(|i| rd::<i32>(p + i) as i64 * 60), [68, 152].map(|i| rd::<[u16; 8]>(p + i))) };
    if dates.iter().any(|d| d[1] == 0) { return Some(-bias[0]); }
    let standard = -(bias[0] + bias[1]);
    let summer = -(bias[0] + bias[2]);
    let year = zone::date(t.saturating_add(standard).div_euclid(DAY)).0;
    // Each by the clocks before it.
    let when = |d: [u16; 8], y: i64, before: i64| {
        if d[0] != 0 { return Some(unix(stamp(&d)?) - before); }
        let [_, month, day, week, h, m, s, _] = d.map(|n| n as i64);
        ((1..=12).contains(&month) && (1..=5).contains(&week) && day < 7 && h < 24 && m < 60 && s < 60).then(|| zone::moment_of([month, week, day, h * 3600 + m * 60 + s], y) - before)
    };
    let mut all = vec![];
    for y in year - 1..=year + 1 { all.extend([(when(dates[0], y, summer)?, standard), (when(dates[1], y, standard)?, summer)]); }
    all.sort();
    // Before the first there is what it ends. That happens when the dates are those of one year.
    Some(all.iter().rev().find(|c| c.0 <= t).map_or(standard + summer - all[0].1, |c| c.1))
}
unsafe fn done(o: usize, t: Option<u64>) -> i32 { match t { Some(t) => { unsafe { wr(o, t) }; 1 } None => { set_error(87); 0 } } }

api! {
    GetLocalTime(p: usize) { let t = now(); wr(p, date(later(t, ahead(unix(t))).unwrap_or(t))) }
    // Windows only adds, and never says no: programs do ask about a file without a time.
    FileTimeToLocalFileTime(a: *const u64, b: usize) -> i32 { wr(b, a.read_unaligned().wrapping_add_signed(ahead(unix(now())) * 10_000_000)); 1 }
    SystemTimeToFileTime(p: usize, o: usize) -> i32 { done(o, stamp(&rd(p))) }
    SystemTimeToTzSpecificLocalTime(z: usize, a: usize, b: usize) -> i32 {
        let there = stamp(&rd(a)).and_then(|t| later(t, if z == 0 { ahead(unix(t)) } else { ahead_in(z, unix(t))? }));
        match there { Some(t) => { wr(b, date(t)); 1 } None => { set_error(87); 0 } }
    }
    GetTimeZoneInformation(p: usize) -> u32 { let (b, r) = information(); wr(p, b); r }
    // The same, a name in the registry, which is none here, and that summer time counts.
    GetDynamicTimeZoneInformation(p: usize) -> u32 { let (b, r) = information(); std::ptr::write_bytes((p + 172) as *mut u8, 0, 260); wr(p, b); r }

    localtime(t: *const i64) -> usize { SCRATCH.with(|p| { wr(*p, local(*t)); *p }) }
    _localtime64(t: *const i64) -> usize { localtime(t) }
    _localtime64_s(o: usize, t: *const i64) -> i32 { wr(o, local(*t)); 0 }
    gmtime(t: *const i64) -> usize { SCRATCH.with(|p| { wr(*p, civil(*t)); *p }) }
    _gmtime64(t: *const i64) -> usize { gmtime(t) }
    _gmtime64_s(o: usize, t: *const i64) -> i32 { wr(o, civil(*t)); 0 }
    ctime(t: *const i64) -> usize { asctime(localtime(t) as _) }
    mktime(p: *mut [i32; 9]) -> i64 {
        let (z, f) = (here(), p.read_unaligned());
        let want = seconds(&f);
        let mut t = zone::moment(&z, want);
        // Who says that it is standard or summer time means those clocks, also on a day when others hold.
        if f[8] >= 0 && let Some(w) = turns(&z) && [w.small.0, w.large.0].contains(&(zone::offset(&z, t) as i64)) { t = want - if f[8] == 0 { w.small.0 } else { w.large.0 }; }
        p.write_unaligned(local(t));
        t
    }
    _mktime64(p: *mut [i32; 9]) -> i64 { mktime(p) }
    _tzset() {}
    _get_timezone(p: *mut i32) -> i32 { give(p, -called(false).1 as i32); 0 }
    _get_daylight(p: *mut i32) -> i32 { give(p, turns(&here()).is_some() as i32); 0 }
    _get_dstbias(p: *mut i32) -> i32 { give(p, turns(&here()).map_or(0, |w| w.small.0 - w.large.0) as i32); 0 }
}
fn more() -> Vec<(&'static str, usize)> { vec![] }
