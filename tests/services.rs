//! Reads service files, puts them in order and works out when a job is due, with the code of `/axiom/services`. No virtual
//! computer is needed. Time zones are compared with this computer's `zdump`.
use std::{fs, path::{Path, PathBuf}, process::Command};

#[path = "../system/zone.rs"]
#[allow(dead_code)]
mod zone;
mod common;
use common::skip;

struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 >> 11 }
    fn below(&mut self, n: usize) -> usize { self.next() as usize % n.max(1) }
}

const DAY: i64 = 86400;
/// "2026-03-29 01:00" as seconds since 1970, the way clocks in UTC show it.
fn at(s: &str) -> i64 {
    let n: Vec<i64> = s.split(['-', ' ', ':']).map(|n| n.parse().unwrap()).collect();
    zone::days(n[0], n[1], n[2]) * DAY + n[3] * 3600 + n[4] * 60
}

// ---- Time zones ----

/// One block of a zone file: moments at which clocks change with the kind that begins then, and the offset of each kind.
fn block(version: u8, changes: &[(i64, u8)], kinds: &[i32]) -> Vec<u8> {
    let mut b = [b"TZif", &[version][..], &[0; 15]].concat();
    for n in [0, 0, 0, changes.len(), kinds.len(), 1] { b.extend((n as u32).to_be_bytes()); }
    b
}
fn body(wide: bool, changes: &[(i64, u8)], kinds: &[i32]) -> Vec<u8> {
    let mut b = vec![];
    for (t, _) in changes { if wide { b.extend(t.to_be_bytes()) } else { b.extend((*t as i32).to_be_bytes()) } }
    b.extend(changes.iter().map(|c| c.1));
    for k in kinds { b.extend(k.to_be_bytes()); b.extend([0, 0]); }
    b.push(0);
    b
}
fn made_with(changes: &[(i64, u8)], kinds: &[i32], rule: &str) -> Vec<u8> {
    // The first block says something else, so that reading the wrong one shows.
    [block(b'2', &[], &[7777]), body(false, &[], &[7777]), block(b'2', changes, kinds), body(true, changes, kinds), format!("\n{rule}\n").into_bytes()].concat()
}
/// A zone that has only a rule. Its one kind says something else, so that not reading the rule shows.
fn made(rule: &str) -> Vec<u8> { made_with(&[], &[5555], rule) }

const LISBON: &str = "WET0WEST,M3.5.0/1,M10.5.0";
const SYDNEY: &str = "AEST-10AEDT,M10.1.0,M4.1.0/3";
const KOLKATA: &str = "IST-5:30";
const LORD_HOWE: &str = "<+1030>-10:30<+11>-11,M10.1.0,M4.1.0";
const NUUK: &str = "<-02>2<-01>,M3.5.0/-1,M10.5.0/0";
const CAIRO: &str = "EET-2EEST,M4.5.5/0,M10.5.4/24";
const GAZA: &str = "EET-2EEST,M3.4.4/50,M10.4.4/50";
/// Ireland's own way of saying it: winter is the exception, and an hour less.
const DUBLIN: &str = "IST-1GMT0,M10.5.0,M3.5.0/1";
const RULES: [&str; 8] = [LISBON, SYDNEY, KOLKATA, LORD_HOWE, NUUK, CAIRO, GAZA, DUBLIN];

#[test]
fn dates_go_there_and_back() {
    let long = |y: i64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let mut n = zone::days(1600, 1, 1);
    for y in 1600..2400 { for (m, len) in [31, if long(y) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31].into_iter().enumerate() { for d in 1..=len {
        let m = m as i64 + 1;
        assert_eq!((zone::days(y, m, d), zone::date(n)), (n, (y, m, d)));
        assert_eq!(zone::weekday(n + 1), (zone::weekday(n) + 1) % 7);
        n += 1;
    } } }
    assert_eq!((zone::days(1970, 1, 1), zone::weekday(0), zone::weekday(zone::days(2026, 3, 29))), (0, 4, 0));
    assert_eq!(zone::date(zone::days(2028, 2, 29)), (2028, 2, 29));
}

#[test]
fn rules_are_followed() {
    // The last second before each change, and the change.
    for (rule, when, before, after) in [
        (LISBON, "2026-03-29 01:00", 0, 3600), (LISBON, "2026-10-25 01:00", 3600, 0),
        (SYDNEY, "2026-04-04 16:00", 39600, 36000), (SYDNEY, "2026-10-03 16:00", 36000, 39600),
        (LORD_HOWE, "2026-04-04 15:00", 39600, 37800), (LORD_HOWE, "2026-10-03 15:30", 37800, 39600),
        (NUUK, "2026-03-29 01:00", -7200, -3600), (NUUK, "2026-10-25 01:00", -3600, -7200),
        (CAIRO, "2026-04-23 22:00", 7200, 10800), (CAIRO, "2026-10-29 21:00", 10800, 7200),
        (GAZA, "2026-03-28 00:00", 7200, 10800), (GAZA, "2026-10-23 23:00", 10800, 7200),
        (DUBLIN, "2026-03-29 01:00", 0, 3600), (DUBLIN, "2026-10-25 01:00", 3600, 0),
    ] {
        let (z, t) = (made(rule), at(when));
        assert_eq!((zone::offset(&z, t - 1), zone::offset(&z, t)), (before, after), "{rule} at {when}");
    }
    for (rule, want) in [(KOLKATA, 19800), ("UTC0", 0), ("<+0545>-5:45", 20700), ("XYZ3:30:15", -12615), ("EST5EDT,J60,J300", -18000), ("EST5EDT,59/1,299", -18000), ("EST5EDT", -18000)] {
        for t in ["1980-01-01 00:00", "2026-07-01 00:00", "2100-12-31 23:59"] { assert_eq!(zone::offset(&made(rule), at(t)), want, "{rule} at {t}"); }
    }
    // What makes no sense is UTC.
    for rule in ["E5", "EST", "EST5EDT,M3.2.0", "EST5EDT,M13.2.0,M11.1.0", "EST5EDT,M3.6.0,M11.1.0", "EST5EDT,M3.2.7,M11.1.0", "EST5EDT,M3.2.0/168,M11.1.0", "EST25", "<+05-5", "UTC0x", "EST5EDT,M3.2.0,M11.1.0,"] {
        assert_eq!(zone::offset(&made(rule), at("2026-07-01 00:00")), 0, "{rule}");
    }
}

#[test]
fn the_list_of_changes_comes_before_the_rule() {
    let z = made_with(&[(1000, 1), (2000, 2)], &[60, 120, 180], KOLKATA);
    for (t, want) in [(i64::MIN, 60), (999, 60), (1000, 120), (1999, 120), (2000, 19800), (i64::MAX, 19800)] { assert_eq!(zone::offset(&z, t), want, "at {t}"); }
    // Without a rule the last change goes on, and without changes the first kind.
    assert_eq!(zone::offset(&made_with(&[(1000, 1), (2000, 2)], &[60, 120, 180], ""), 5000), 180);
    assert_eq!(zone::offset(&made_with(&[], &[60, 120], ""), 5000), 60);
    // The first version of these files had short numbers and no rule.
    let old = [block(0, &[(1000, 1), (2000, 2)], &[60, 120, 180]), body(false, &[(1000, 1), (2000, 2)], &[60, 120, 180])].concat();
    for (t, want) in [(999, 60), (1000, 120), (2000, 180), (1 << 40, 180)] { assert_eq!(zone::offset(&old, t), want, "at {t}"); }
    assert_eq!((zone::offset(&[], 0), zone::offset(b"TZif", 0), zone::offset(b"hello", 0)), (0, 0, 0));
}

/// Every zone of this computer, without the two folders that repeat the rest.
fn zones() -> Vec<PathBuf> {
    fn look(d: &Path, all: &mut Vec<PathBuf>) {
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() { if !p.ends_with("posix") && !p.ends_with("right") { look(&p, all); } }
            else if fs::read(&p).is_ok_and(|b| b.starts_with(b"TZif")) { all.push(p); }
        }
    }
    let mut all = vec![];
    look(Path::new("/usr/share/zoneinfo"), &mut all);
    all.sort();
    all
}

#[test]
fn offsets_agree_with_this_computer() {
    let zones = zones();
    if zones.is_empty() || Command::new("zdump").arg("--version").output().is_err() { return skip("This computer has no time zones, or no zdump"); }
    // Zone files list the changes up to 2037, so only the years after that use the rule.
    let compare = |some: &[PathBuf]| {
        let o = Command::new("zdump").args(["-v", "-c", "1970,2060"]).args(some).env("LC_ALL", "C").output().unwrap();
        assert!(o.status.success());
        let mut told: std::collections::BTreeMap<String, Vec<(i64, i32)>> = Default::default();
        for l in String::from_utf8(o.stdout).unwrap().lines().filter(|l| l.contains(" UT = ")) {
            // /usr/share/zoneinfo/Europe/Lisbon  Sun Mar 29 00:59:59 2026 UT = Sun Mar 29 00:59:59 2026 WET isdst=0 gmtoff=0
            let w: Vec<&str> = l.split_whitespace().collect();
            let month = "JanFebMarAprMayJunJulAugSepOctNovDec".find(w[2]).unwrap() as i64 / 3 + 1;
            let time = w[4].split(':').fold(0, |t, n| t * 60 + n.parse::<i64>().unwrap());
            told.entry(w[0].into()).or_default().push((zone::days(w[5].parse().unwrap(), month, w[3].parse().unwrap()) * DAY + time, w.last().unwrap().strip_prefix("gmtoff=").unwrap().parse().unwrap()));
        }
        for p in some {
            let (name, b) = (p.to_str().unwrap(), fs::read(p).unwrap());
            let mut points = told.remove(name).unwrap_or_default();
            // Half way between two changes nothing has changed.
            points.extend(points.clone().windows(2).filter(|w| w[0].1 == w[1].1).map(|w| ((w[0].0 + w[1].0) / 2, w[0].1)));
            if points.is_empty() {
                let o = Command::new("date").args(["-d", "@1800000000", "+%z"]).env("TZ", format!(":{name}")).output().unwrap();
                let n: i32 = String::from_utf8(o.stdout).unwrap().trim().parse().unwrap();
                points.push((1_800_000_000, (n / 100 * 60 + n % 100) * 60));
            }
            for (t, want) in points { assert_eq!(zone::offset(&b, t), want, "{name} at {t}"); }
        }
    };
    std::thread::scope(|s| for some in zones.chunks(20) { s.spawn(move || compare(some)); });
    assert!(zones.len() > 100, "only {} zones were compared", zones.len());
}

/// The moments between two others at which clocks change. They do so at half hours only, in the zones above.
fn changes(z: &[u8], from: i64, to: i64) -> Vec<i64> { (0..(to - from) / 1800).map(|n| from + n * 1800).filter(|t| zone::offset(z, *t) != zone::offset(z, t - 1800)).collect() }

#[test]
fn a_time_of_the_day_is_found_the_first_time_clocks_show_it() {
    for (rule, local, want) in [
        (LISBON, "2026-03-29 01:30", "2026-03-29 01:00"), (LISBON, "2026-10-25 01:30", "2026-10-25 00:30"), (LISBON, "2026-10-25 02:00", "2026-10-25 02:00"),
        (SYDNEY, "2026-10-04 02:30", "2026-10-03 16:00"), (SYDNEY, "2026-04-05 02:30", "2026-04-04 15:30"),
        (NUUK, "2026-03-28 23:30", "2026-03-29 01:00"), (CAIRO, "2026-04-24 00:30", "2026-04-23 22:00"), (KOLKATA, "2026-04-24 00:00", "2026-04-23 18:30"),
    ] { assert_eq!(zone::moment(&made(rule), at(local)), at(want), "{rule}: {local}"); }
    assert_eq!(zone::moment(&[], 12345), 12345);
    // Against trying every minute, close to the changes and elsewhere.
    let start = at("2026-01-01 00:00");
    let all: Vec<(&str, Vec<u8>, Vec<i64>)> = RULES.map(|r| { let z = made(r); let c = changes(&z, start, start + 4 * 366 * DAY); (r, z, c) }).into();
    let mut d = Dice(11);
    for round in 0..4000 {
        let (rule, z, changes) = &all[d.below(all.len())];
        let mut local = start + d.below(4 * 365 * 1440) as i64 * 60;
        // Three of four are moved next to a change.
        if d.below(4) > 0 && !changes.is_empty() {
            let change = changes[d.below(changes.len())];
            local = change + zone::offset(z, change) as i64 + (d.below(360) as i64 - 180) * 60;
        }
        let want = (-26 * 60..=26 * 60).map(|n| local + n * 60).find(|t| t + zone::offset(z, *t) as i64 >= local).unwrap();
        assert_eq!(zone::moment(z, local), want, "round {round}: {rule}, local {local}");
    }
}

#[test]
fn a_damaged_zone_file_does_no_harm() {
    let times = [i64::MIN, i64::MIN + 1, -1 << 40, -1, 0, at("2026-07-01 00:00"), 1 << 40, i64::MAX - 1, i64::MAX];
    let ask = |b: &[u8]| for t in times { assert!(zone::offset(b, t).abs() <= 26 * 3600); zone::moment(b, t); };
    let mut whole: Vec<Vec<u8>> = RULES.iter().map(|r| made(r)).collect();
    whole.push(made_with(&[(-5_000_000_000, 1), (1000, 2), (i64::MAX, 0)], &[60, -120, 180], SYDNEY));
    for b in &whole { ask(b); for cut in 0..b.len() { ask(&b[..cut]); } }
    // Numbers that promise far more than there is, in both blocks and in every place.
    for b in &whole { for start in [20, 51 + 20] { for n in 0..6 { for lie in [1_000_000_000u32, u32::MAX, 1 << 31, 0] { let mut b = b.clone(); b[start + n * 4..][..4].copy_from_slice(&lie.to_be_bytes()); ask(&b); } } } }
    // A kind that isn't there, and an offset that no place has.
    assert_eq!(zone::offset(&made_with(&[(1000, 9)], &[60], ""), 5000), 0);
    assert_eq!(zone::offset(&made_with(&[], &[i32::MIN], ""), 5000), 0);
    let mut d = Dice(3);
    for _ in 0..100_000 {
        let mut b = whole[d.below(whole.len())].clone();
        for _ in 0..1 + d.below(5) { let i = d.below(b.len()); b[i] = match d.below(3) { 0 => d.next() as u8, 1 => b"0123456789,./-+<>MJ:"[d.below(20)], _ => b[i] ^ 1 << d.below(8) }; }
        if d.below(8) == 0 { b.truncate(d.below(b.len())); }
        ask(&b);
    }
}
