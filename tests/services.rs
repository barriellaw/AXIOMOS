//! Reads service files, puts them in order and works out when a job is due, with the code of `/axiom/services`. No virtual
//! computer is needed. Time zones are compared with this computer's `zdump`.
use std::{collections::{BTreeSet, VecDeque}, fs, path::{Path, PathBuf}, process::Command};

#[path = "../system/zone.rs"]
#[allow(dead_code)]
mod zone;
#[path = "../system/userland/src/bin/services/read.rs"]
#[allow(dead_code)]
mod read;
#[path = "../system/userland/src/bin/services/watch.rs"]
mod watch;
#[path = "../system/userland/src/bin/services/add.rs"]
mod add;
mod common;
use common::skip;
use read::*;
use watch::{Do, End, Lines, Now, Room, State, Watch, room};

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
    // Leap seconds and the two kinds of flags are stepped over, in both blocks.
    let more = |version, wide: bool| {
        let mut b = block(version, &[(1000, 1)], &[60, 120]);
        for (place, n) in [(20, 2u32), (24, 1), (28, 3)] { b[place..place + 4].copy_from_slice(&n.to_be_bytes()); }
        [b, body(wide, &[(1000, 1)], &[60, 120]), vec![1; 3 * if wide { 12 } else { 8 } + 3]].concat()
    };
    let leaps = [more(b'2', false), more(b'2', true), format!("\n{KOLKATA}\n").into()].concat();
    assert_eq!((zone::offset(&leaps, 999), zone::offset(&leaps, 1000)), (60, 19800));
    // A rule longer than any there is isn't read: the kernel may ask, and has no time for one of megabytes.
    let long = |n: usize| made(&format!("<{}>-5", "A".repeat(n - 4)));
    assert_eq!((zone::offset(&long(255), 0), zone::offset(&long(256), 0), zone::offset(&long(257), 0), zone::offset(&long(1 << 20), 0)), (18000, 18000, 0, 0));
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

/// What Windows programs are told: the rule for every year, and what it says is what `offset` says.
#[test]
fn the_yearly_rule_is_what_offset_says() {
    let is = |line: &str| { let b = made(line); zone::yearly(&b).map(|y| (y.usual, String::from_utf8_lossy(y.name).into_owned(), y.other.map(|o| (o.offset, String::from_utf8_lossy(o.name).into_owned(), o.from, o.to)))) };
    assert_eq!(is(LISBON), Some((0, "WET".into(), Some((3600, "WEST".into(), [3, 5, 0, 3600], [10, 5, 0, 7200])))));
    // In Dublin it is winter that differs.
    assert_eq!(is("IST-1GMT0,M10.5.0,M3.5.0/1"), Some((3600, "IST".into(), Some((0, "GMT".into(), [10, 5, 0, 7200], [3, 5, 0, 3600])))));
    assert_eq!(is("<+0545>-5:45"), Some((20700, "+0545".into(), None)));
    assert_eq!(is("<-04>4<-03>,M9.1.6/24,M4.1.6/24").unwrap().2.unwrap().2, [9, 1, 6, 86400]);
    // Ways to name a day that nobody uses, and what makes no sense.
    assert_eq!(is("EST5EDT,J60,J300"), Some((-18000, "EST".into(), None)));
    for line in ["", "E5", "EST5EDT,M3.2.0", "EST5EDT,M3.2.0,M11.1.0,", "<+05-5"] { assert_eq!(is(line), None, "{line}"); }
    assert!(zone::yearly(&[]).is_none());
    let (mut two, all) = (0, zones());
    if all.is_empty() { return skip("This computer has no time zones"); }
    for p in &all {
        let b = fs::read(p).unwrap();
        let Some(y) = zone::yearly(&b) else { panic!("{} has no rule", p.display()) };
        let Some(o) = y.other else {
            // Some list changes for decades and have no rule for them, such as Morocco's.
            for year in [2090, 2095] { for month in [1, 7] { assert_eq!(zone::offset(&b, zone::days(year, month, 1) * DAY) as i64, y.usual, "{}", p.display()); } }
            continue;
        };
        two += 1;
        // Havana doesn't leave summer time at the end of 2026. Two places list more than two changes a year, for Ramadan, until 2086.
        for year in if p.ends_with("Asia/Gaza") || p.ends_with("Asia/Hebron") { 2090..=2095 } else { 2028..=2040 } {
            let (from, to) = (zone::moment_of(o.from, year) - y.usual, zone::moment_of(o.to, year) - o.offset);
            assert_eq!([from - 1, from, to - 1, to].map(|t| zone::offset(&b, t) as i64), [y.usual, o.offset, o.offset, y.usual], "{} in {year}", p.display());
        }
    }
    assert!(two > 50, "only {two} zones have two offsets");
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

/// Bringing a file up to date changes what was, and seldom what is to come.
#[test]
fn what_lasts_is_the_rule() {
    assert_eq!(zone::lasting(&made(LISBON)), LISBON.as_bytes());
    assert_eq!(zone::lasting(&made_with(&[(1000, 1)], &[60, 120], LISBON)), LISBON.as_bytes());
    for whole in [made(""), block(b'1', &[], &[60]), b"nonsense".to_vec(), vec![]] { assert_eq!(zone::lasting(&whole), whole); }
}
#[test]
fn a_damaged_zone_file_does_no_harm() {
    let times = [i64::MIN, i64::MIN + 1, -1 << 40, -1, 0, at("2026-07-01 00:00"), 1 << 40, i64::MAX - 1, i64::MAX];
    let ask = |b: &[u8]| {
        for t in times { assert!(zone::offset(b, t).abs() <= 26 * 3600); zone::moment(b, t); }
        assert!(zone::lasting(b).len() <= b.len());
        if let Some(y) = zone::yearly(b) {
            assert!(y.usual.abs() <= 26 * 3600);
            if let Some(o) = y.other { assert!(o.offset.abs() <= 26 * 3600); for c in [o.from, o.to] { for year in [1601, 2026, 30827] { zone::moment_of(c, year); } } }
        }
    };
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

// ---- One file ----

fn file<'a>(whose: Whose, name: &'a str, text: &'a [u8]) -> File<'a> { File { whose, folder: if whose == Whose::App { "/apps/backup/1/services" } else { "/etc/axiom/services" }, name, text } }
/// What every file needs, one line each.
const NEEDED: [(&str, &str); 4] = [("name", "\"backup\""), ("says", "\"Copies your files\""), ("if-off", "\"No copies are made.\""), ("run", "\"/axiom/backup\"")];
/// Reads what every file needs, with these lines after it or in place of one with the same name.
fn with(whose: Whose, lines: &[&str]) -> Result<Service, String> {
    let named = |l: &str, n: &str| l.split('=').next().unwrap().trim() == n;
    let mut all: Vec<String> = NEEDED.iter().filter(|(n, _)| !lines.iter().any(|l| named(l, n))).map(|(n, v)| format!("{n} = {v}")).collect();
    all.extend(lines.iter().map(|l| l.to_string()));
    read(&file(whose, "backup.service", all.join("\n").as_bytes()))
}
fn plain(whose: Whose) -> Service { with(whose, &[]).unwrap() }

#[test]
fn the_example_in_the_spec_is_read() {
    let spec = fs::read_to_string("docs/specs/63-services.md").unwrap();
    let text = spec.split("### The file\n\n```\n").nth(1).unwrap().split("```").next().unwrap();
    let want = Service {
        name: "backup".into(), whose: Whose::Axiom, folder: "/etc/axiom/services".into(), says: "Copies your files to your backup disk".into(), if_off: Some("Your files are safe, but no new copies are being made.".into()), stays_on: None,
        run: vec!["/axiom/backup".into(), "--service".into()], user: "backup".into(), socket: Some(Socket::Path("/run/axiom/backup".into())), mode: 0o600, after: vec!["keys".into()],
        again: Again::OnFailure, says_so: false, when: When::Always, missed: true, on: true, memory: 200 << 20, files: 256,
    };
    assert_eq!(read(&file(Whose::Axiom, "backup.service", text.as_bytes())), Ok(want));
}

#[test]
fn what_a_file_leaves_out_has_a_usual_value() {
    let want = Service {
        name: "backup".into(), whose: Whose::Admin, folder: "/etc/axiom/services".into(), says: "Copies your files".into(), if_off: None, stays_on: None, run: vec!["/axiom/backup".into()], user: "nobody".into(), socket: None, mode: 0o600, after: vec![],
        again: Again::OnFailure, says_so: false, when: When::Always, missed: true, on: true, memory: 512 << 20, files: 1024,
    };
    let text = "\u{feff}# Mine\r\n\r\nname=\"backup\"\r\n  says  =  \"Copies your files\"  \r\n  # more\r\nrun = \"/axiom/backup\"";
    assert_eq!(read(&file(Whose::Admin, "backup.service", text.as_bytes())), Ok(want));
    assert_eq!(plain(Whose::App).user, "nobody");
    assert_eq!(plain(Whose::Person).user, "person");
}

#[test]
fn every_line_right() {
    use Whose::*;
    type Change = fn(&mut Service);
    let right: &[(Whose, &[&str], Change)] = &[
        (Admin, &[r#"says = "Says \"hi\" and \\ in żółw""#], |s| s.says = r#"Says "hi" and \ in żółw"#.into()),
        (Admin, &[r#"run = "/bin/date  -u   +%s""#], |s| s.run = vec!["/bin/date".into(), "-u".into(), "+%s".into()]),
        (Admin, &[r#"run = ["/bin/sh", "-c", "echo \"a  b\"", ""]"#], |s| s.run = vec!["/bin/sh".into(), "-c".into(), "echo \"a  b\"".into(), "".into()]),
        (Admin, &[r#"as = "www-data""#], |s| s.user = "www-data".into()),
        (App, &[r#"as = "person""#], |s| s.user = "person".into()),
        (Person, &[r#"as = "person""#], |_| {}),
        (Admin, &[r#"socket = "/run/mine/a.sock""#, r#"socket-mode = "660""#], |s| { s.socket = Some(Socket::Path("/run/mine/a.sock".into())); s.mode = 0o660; }),
        (Person, &[r#"socket = "$RUN/keys""#], |s| s.socket = Some(Socket::Path("$RUN/keys".into()))),
        (Axiom, &[r#"socket = "127.0.0.1:48129""#], |s| s.socket = Some(Socket::Port(48129))),
        (Axiom, &[r#"stays-on = "Without it nothing can be saved.""#], |s| s.stays_on = Some("Without it nothing can be saved.".into())),
        (Admin, &[r#"if-off = "Nothing.""#], |s| s.if_off = Some("Nothing.".into())),
        (Admin, &["after = []"], |_| {}),
        (Admin, &[r#"after = ["keys","network" , "a-1"]"#], |s| s.after = vec!["keys".into(), "network".into(), "a-1".into()]),
        (Admin, &[r#"again = "always""#], |s| s.again = Again::Always),
        (Admin, &[r#"again = "on-failure""#], |_| {}),
        (Admin, &[r#"again = "never""#], |s| s.again = Again::Never),
        (Admin, &[r#"ready = "says-so""#], |s| s.says_so = true),
        (Admin, &[r#"ready = "started""#], |_| {}),
        (Admin, &[r#"every = "1m""#], |s| s.when = When::Every(60)),
        (Admin, &[r#"every = "6h""#], |s| s.when = When::Every(6 * 3600)),
        (Admin, &[r#"every = "366d""#, r#"missed = "skip""#], |s| { s.when = When::Every(366 * DAY); s.missed = false; }),
        (Admin, &[r#"at = "00:00""#, r#"missed = "run""#], |s| s.when = When::Day(0)),
        (Admin, &[r#"at = "23:59""#], |s| s.when = When::Day(23 * 60 + 59)),
        (Admin, &[r#"at = "sun 03:30""#], |s| s.when = When::Week(0, 210)),
        (Admin, &[r#"at = "sat 03:30""#], |s| s.when = When::Week(6, 210)),
        (Admin, &[r#"at = "start""#], |s| s.when = When::Start),
        (Admin, &[r#"at = "sign-in""#, r#"as = "person""#], |s| { s.when = When::SignIn; s.user = "person".into(); }),
        (Admin, &[r#"at = "start""#, r#"again = "always""#], |s| { s.when = When::Start; s.again = Again::Always; }),
        (Admin, &[r#"on = "no""#], |s| s.on = false),
        (Admin, &[r#"on = "yes""#], |_| {}),
        (Admin, &[r#"memory = "1 MB""#, "files = 16"], |s| { s.memory = 1 << 20; s.files = 16; }),
        (Admin, &[r#"memory = "1024 GB""#, "files = 4096"], |s| { s.memory = 1 << 40; s.files = 4096; }),
    ];
    for (whose, lines, change) in right {
        let mut want = plain(*whose);
        // `with` gives AXIOM's needed sentence to all; a line of the same name replaces it.
        change(&mut want);
        assert_eq!(with(*whose, lines), Ok(want), "{lines:?}");
    }
    // A path of 107 bytes, also once the person's folder is written out: /run/user/4294967295/.
    assert!(with(Admin, &[&format!("socket = \"/run/{}\"", "x".repeat(102))]).is_ok());
    assert!(with(Person, &[&format!("socket = \"$RUN/{}\"", "x".repeat(86))]).is_ok());
    // An apostrophe is no quote in a list.
    assert_eq!(with(Admin, &[r#"run = ["/bin/echo", "it's"]"#]).unwrap().run, ["/bin/echo", "it's"]);
    let longest = format!("name = \"{}\"\nsays = \"{}\"\nrun = \"/a\"", "a".repeat(32), "ż".repeat(80));
    assert!(read(&file(Admin, &format!("{}.service", "a".repeat(32)), longest.as_bytes())).is_ok());
}

#[test]
fn every_line_wrong() {
    use Whose::*;
    let long = |n: usize| "x".repeat(n);
    // The name, wrong values, and what is said after the value.
    let wrong: &[(Whose, &str, &[&str], &str)] = &[
        (Admin, "name", &["\"\"", "\"Backup\"", "\"a b\"", "\"../../etc/passwd\"", "7", "[\"backup\"]"], "It takes 1 to 32 of a to z, 0 to 9 and -."),
        (Admin, "says", &["\"\"", "\"  \"", &format!("\"{}\"", long(81)), "\"a\tb\"", "\"\u{1b}[31mred\"", "\"\u{202e}abc\"", "5"], "It takes 1 to 80 letters."),
        (Axiom, "if-off", &["\"\"", &format!("\"{}\"", long(201)), "[]"], "It takes 1 to 200 letters."),
        (Axiom, "stays-on", &["\"\"", "1"], "It takes 1 to 200 letters."),
        (Admin, "run", &["\"\"", "\"date\"", "\"./date\"", "\"/bin/../date\"", "\"/bin//date\"", "\"/bin/\"", "\"/\"", "[]", "[\"date\"]", "[1]", r#""/bin/sh -c \"echo a b\"""#, "\"/bin/a\tb\"", "\"/bin/sh -c 'echo a b'\"", "\"/usr/bin/find /tmp -name '*.tmp'\"", "\"/bin/./a\"", "[\"/bin/a\", \"b\u{7}\"]", "[\"/bin/a\", \"\u{200b}\"]"], "It takes a full path and its arguments, like \"/bin/date -u\" or [\"/bin/sh\", \"-c\", \"echo a b\"]."),
        (Admin, "as", &["\"\"", "\"Root\"", "\"a:b\"", "\"-a\"", &format!("\"{}\"", long(33)), "0"], "It takes a user's name, or \"person\"."),
        (Admin, "socket", &["\"\"", "\"/tmp/a\"", "\"/run\"", "\"/run/\"", "\"/run/a/../b\"", "\"/run/./axiom/keys\"", "\"run/a\"", "\"/running/a\"", &format!("\"/run/{}\"", long(103)), &format!("\"$RUN/{}\"", long(87)), "\"0.0.0.0:80\"", "\"$RUN\"", "\"$RUN/../a\"", "80"], "It takes a path under /run, like \"/run/backup\"."),
        (Axiom, "socket", &["\"127.0.0.1:0\"", "\"127.0.0.1:65536\"", "\"127.0.0.1:+80\"", "\"127.0.0.1:080\"", "\"127.0.0.1:\""], "It takes a path under /run, like \"/run/backup\"."),
        (Admin, "socket-mode", &["\"\"", "\"0600\"", "\"680\"", "\"rw-\"", "600"], "It takes three digits from 0 to 7, like \"600\"."),
        (Admin, "after", &["\"keys\"", "[\"Keys\"]", "[1]", &format!("[{}\"a\"]", "\"a\", ".repeat(32))], "It takes a list of up to 32 services, like [\"keys\"]."),
        (Admin, "again", &["\"no\"", "\"\"", "1"], "It takes \"always\", \"on-failure\" or \"never\"."),
        (Admin, "ready", &["\"yes\"", "1"], "It takes \"started\" or \"says-so\"."),
        (Admin, "every", &["\"0m\"", "\"6\"", "\"h\"", "\"6 h\"", "\"6s\"", "\"-6h\"", "\"+6h\"", "\"1.5h\"", "\"367d\"", "\"99999999999999999999d\"", "\"6ż\"", "6"], "It takes a time from \"1m\" to \"366d\", like \"6h\"."),
        (Admin, "at", &["\"3:30\"", "\"24:00\"", "\"03:60\"", "\"03:30:00\"", "\"Sun 03:30\"", "\"sunday 03:30\"", "\"sun  03:30\"", "\"sun\"", "\"+3:30\"", "\"* * * * *\"", "\"ż3:30\"", "330"], "It takes \"03:30\", \"sun 03:30\", \"start\" or \"sign-in\"."),
        (Admin, "missed", &["\"yes\"", "1"], "It takes \"run\" or \"skip\"."),
        (Admin, "on", &["\"true\"", "1", "\"\""], "It takes \"yes\" or \"no\"."),
        (Admin, "memory", &["\"200\"", "\"200MB\"", "\"0 MB\"", "\"1025 GB\"", "\"99999999999999999999 GB\"", "\"200 mb\"", "\"-1 MB\"", "200"], "It takes a size from \"1 MB\" to \"1024 GB\"."),
        (Admin, "files", &["15", "65537", "\"256\"", "99999999999999999999999"], "It takes a number from 16 to 4096, without quotes."),
    ];
    for (whose, name, values, takes) in wrong { for v in *values {
        let got = with(*whose, &[&format!("{name} = {v}")]).expect_err(&format!("{name} = {v}"));
        assert!(got.starts_with("backup.service line ") && got.contains(&format!(": \"{name}\" can't be ")) && got.ends_with(&format!(". {takes}")), "{name} = {v}: {got}");
    } }
}

#[test]
fn mistakes_are_explained() {
    use Whose::*;
    let start = "name = \"backup\"\nsays = \"a\"\nrun = \"/a\"\n";
    let whole = |whose, text: &str| read(&file(whose, "backup.service", text.as_bytes())).unwrap_err();
    for (whose, line, why) in [
        (Admin, "restart = \"always\"", "backup.service line 4: AXIOM doesn't know \"restart\". Did you mean \"again\"?"),
        (Admin, "Restart=always", "backup.service line 4: AXIOM doesn't know \"Restart\". Did you mean \"again\"?"),
        (Admin, "ExecStart=/bin/a", "backup.service line 4: AXIOM doesn't know \"ExecStart\". Did you mean \"run\"?"),
        (Admin, "User=me", "backup.service line 4: AXIOM doesn't know \"User\". Did you mean \"as\"?"),
        (Admin, "OnCalendar=daily", "backup.service line 4: AXIOM doesn't know \"OnCalendar\". Did you mean \"at\"?"),
        (Admin, "evrey = \"6h\"", "backup.service line 4: AXIOM doesn't know \"evrey\". Did you mean \"every\"?"),
        (Admin, "Memory = \"1 MB\"", "backup.service line 4: AXIOM doesn't know \"Memory\". Did you mean \"memory\"?"),
        (Admin, "colour = \"red\"", "backup.service line 4: AXIOM doesn't know \"colour\"."),
        (Admin, "xy = 1", "backup.service line 4: AXIOM doesn't know \"xy\"."),
        (Admin, "[Service]", "backup.service line 4: this isn't a line like name = \"value\"."),
        (Admin, "on", "backup.service line 4: this isn't a line like name = \"value\"."),
        (Admin, "on =", "backup.service line 4: this isn't a line like name = \"value\"."),
        (Admin, "on = yes", "backup.service line 4: this isn't a line like name = \"value\"."),
        (Admin, "on = \"yes", "backup.service line 4: this isn't a line like name = \"value\"."),
        (Admin, "on = \"yes\" # now", "backup.service line 4: this isn't a line like name = \"value\"."),
        (Admin, "on = \"yes\\n\"", "backup.service line 4: this isn't a line like name = \"value\"."),
        (Admin, "on = \"yes\\\"", "backup.service line 4: this isn't a line like name = \"value\"."),
        (Admin, "after = [\"a\" \"b\"]", "backup.service line 4: this isn't a line like name = \"value\"."),
        (Admin, "after = [\"a\",]", "backup.service line 4: this isn't a line like name = \"value\"."),
        (Admin, "after = [\"a\"", "backup.service line 4: this isn't a line like name = \"value\"."),
        (Admin, "files = 4097", "backup.service line 4: \"files\" can't be more than 4096 yet."),
        (Admin, "files = 65536", "backup.service line 4: \"files\" can't be more than 4096 yet."),
        (Admin, "files = -1", "backup.service line 4: this isn't a line like name = \"value\"."),
        (Admin, "run = \"/b\"", "backup.service line 4: \"run\" is there twice."),
        (Admin, "every = \"0m\"", "backup.service line 4: \"every\" can't be \"0m\". It takes a time from \"1m\" to \"366d\", like \"6h\"."),
        (Admin, "at = \"03:30\"\nevery = \"6h\"", "backup.service line 5: \"at\" and \"every\" can't be used together."),
        (Admin, "every = \"6h\"\n\nat = \"start\"", "backup.service line 6: \"at\" and \"every\" can't be used together."),
        (Admin, "stays-on = \"I want it.\"", "backup.service line 4: only AXIOM's own services may use \"stays-on\"."),
        (Admin, "only = [\"charger\"]", "backup.service line 4: \"only\" can't be used yet: AXIOM doesn't know about batteries and paid networks."),
        (Admin, "missed = \"skip\"", "backup.service line 4: \"missed\" needs \"every\" or a time in \"at\"."),
        (Admin, "missed = \"skip\"\nat = \"start\"", "backup.service line 4: \"missed\" needs \"every\" or a time in \"at\"."),
        (Admin, "again = \"always\"\nevery = \"6h\"", "backup.service line 4: \"again\" can't be \"always\" with \"every\" or a time in \"at\"."),
        (Admin, "at = \"sun 03:30\"\nagain = \"always\"", "backup.service line 5: \"again\" can't be \"always\" with \"every\" or a time in \"at\"."),
        (Admin, "at = \"sign-in\"", "backup.service line 4: \"sign-in\" needs as = \"person\"."),
        (Admin, "socket-mode = \"600\"", "backup.service line 4: \"socket-mode\" needs \"socket\"."),
        (Admin, "socket = \"$RUN/a\"", "backup.service line 4: \"$RUN\" needs as = \"person\"."),
        (Admin, "socket = \"/run/axiom/keys\"", "backup.service line 4: only AXIOM's own services may use \"/run/axiom\"."),
        (Admin, "socket = \"/run/user/1001/keys\"", "backup.service line 4: \"/run/user\" can't be written out. Use \"$RUN\"."),
        (Axiom, "socket = \"/run/user\"", "backup.service line 4: \"/run/user\" can't be written out. Use \"$RUN\"."),
        (App, "socket = \"/run/axiom\"", "backup.service line 4: only AXIOM's own services may use \"/run/axiom\"."),
        (Person, "socket = \"/run/cups/cups.sock\"", "backup.service line 4: a service that runs as \"person\" needs a socket in \"$RUN\", like \"$RUN/backup\"."),
        (Admin, "as = \"person\"\nsocket = \"/run/mine\"", "backup.service line 5: a service that runs as \"person\" needs a socket in \"$RUN\", like \"$RUN/backup\"."),
        (Person, "at = \"start\"", "backup.service line 4: \"start\" can't be used with as = \"person\". Use \"sign-in\"."),
        (App, "as = \"root\"", "backup.service line 4: an app's service runs as \"person\" or \"nobody\"."),
        (App, "as = \"backup\"", "backup.service line 4: an app's service runs as \"person\" or \"nobody\"."),
        (Admin, "socket = \"127.0.0.1:80\"", "backup.service line 4: only AXIOM's own services may use a port."),
        (Person, "as = \"root\"", "backup.service line 4: a person's own service always runs as \"person\"."),
        (Axiom, "on = \"no\"", "backup.service: the line \"if-off\" is missing."),
    ] { assert_eq!(whole(whose, &format!("{start}{line}")), why); }
    // An app's names and sockets begin with its own name, or it could switch off what a person made, or take the socket of the keeper of keys.
    let app = |folder: &str, name: &str, more: &str| read(&File { whose: App, folder, name: &format!("{name}.service"), text: text_of(name, more).as_bytes() });
    for (name, more) in [("sync", ""), ("sync-files", ""), ("sync", "as = \"person\"\nsocket = \"$RUN/app/sync/page\"")] { assert!(app("/apps/sync/1.2/services", name, more).is_ok()); }
    for name in ["nightly", "syncer", "synchronise", "a-sync"] { assert_eq!(app("/apps/sync/1.2/services", name, "").unwrap_err(), format!("{name}.service has to be renamed: an app's services are called \"sync\", or \"sync-\" and more.")); }
    for socket in ["$RUN/keys", "$RUN/sync/page", "$RUN/app/sync", "$RUN/app/syncer/a", "$RUN/app/../keys", "$RUN/sync", "$RUN/syncer/a", "/run/sync/a", "127.0.0.1:80"] {
        assert_eq!(app("/apps/sync/1.2/services", "sync", &format!("as = \"person\"\nsocket = \"{socket}\"")).unwrap_err(), "sync.service line 5: an app's socket lies in its own folder, like \"$RUN/app/sync/socket\".");
    }
    // Not even an app called like a folder that others trust.
    for (name, socket) in [("pulse", "$RUN/pulse/native"), ("keys", "$RUN/keys"), ("keys", "$RUN/keys/a")] {
        assert!(app(&format!("/apps/{name}/1/services"), name, &format!("as = \"person\"\nsocket = \"{socket}\"")).unwrap_err().contains("an app's socket lies in its own folder"), "{socket}");
    }
    for folder in ["services", "", "/apps/My App/1/services", "/apps/Sync/1/services"] { assert!(app(folder, "sync", "").unwrap_err().ends_with("can't have services: its name takes 1 to 32 of a to z, 0 to 9 and -.")); }
    // A file whose own name can't be right is told so, and not that its text should follow it.
    for name in ["Backup.service", ".service", "a b.service"] { assert_eq!(read(&file(Admin, name, b"name = \"backup\"")).unwrap_err(), format!("{name} has to be renamed: in front of \".service\" it takes 1 to 32 of a to z, 0 to 9 and -.")); }
    assert_eq!(whole(Admin, ""), "backup.service: the line \"name\" is missing.");
    assert_eq!(whole(Admin, "name = \"backup\"\nrun = \"/a\""), "backup.service: the line \"says\" is missing.");
    assert_eq!(whole(Admin, "name = \"backup\"\nsays = \"a\""), "backup.service: the line \"run\" is missing.");
    assert_eq!(whole(Admin, "name = \"other\""), "backup.service line 1: the name has to be the same as the file's, \"backup\".");
    assert_eq!(read(&file(Admin, "backup.service", b"\xff\xfe")).unwrap_err(), "backup.service isn't text.");
    assert_eq!(read(&file(Admin, "backup.service", &[b'#'; 65537])).unwrap_err(), "backup.service is longer than 64 KB.");
    // What a message repeats is short and can be shown.
    let e = whole(Admin, &format!("{start}{} = 1", "k".repeat(5000)));
    assert_eq!(e, format!("backup.service line 4: AXIOM doesn't know \"{}...\".", "k".repeat(40)));
    let e = whole(Admin, &format!("{start}again = \"\u{1b}]0;x\u{7}\u{202e}{}\"", "ż".repeat(5000)));
    assert_eq!(e, format!("backup.service line 4: \"again\" can't be \"]0;x{}.... It takes \"always\", \"on-failure\" or \"never\".", "ż".repeat(35)));
}

#[test]
fn what_cannot_be_seen_is_refused() {
    for c in "\u{7f}\u{85}\u{ad}\u{34f}\u{61c}\u{115f}\u{1160}\u{180b}\u{180e}\u{200b}\u{200e}\u{200f}\u{2028}\u{202a}\u{202d}\u{202e}\u{2060}\u{2066}\u{2069}\u{206f}\u{2800}\u{3164}\u{feff}\u{ffa0}\u{fff9}\u{e0041}".chars() {
        let e = with(Whose::App, &[&format!("says = \"a{c}b\"")]).expect_err(&format!("{c:?}"));
        assert!(!e.contains(c) && e.contains("\"ab\""), "{c:?}: {e:?}");
    }
    // Every alphabet, and pictures.
    for s in ["Kopie zapasowe w żółwiu", "備份您的文件", "نسخ ملفاتك", "❤\u{fe0f} 💾"] { assert_eq!(with(Whose::App, &[&format!("says = \"{s}\"")]).unwrap().says, s); }
}

#[test]
fn a_strange_file_does_no_harm() {
    let good = r#"# all of them
name = "backup"
says = "Copies \"your\" files"
if-off = "No copies."
run = ["/bin/sh", "-c", "echo a b"]
as = "person"
socket = "$RUN/keys"
socket-mode = "660"
after = ["keys", "network"]
again = "never"
ready = "says-so"
at = "sun 03:30"
missed = "skip"
on = "no"
memory = "200 MB"
files = 256
"#;
    for whose in [Whose::Axiom, Whose::Admin, Whose::App, Whose::Person] { read(&file(whose, "backup.service", good.replace("$RUN/", "$RUN/app/backup/").as_bytes())).unwrap(); }
    let pieces = ["\"", "\\", "[", "]", ",", "=", "\n", "\r", "#", "$RUN", "..", "/", "ż", "\u{1b}[2J", "\u{202e}", "\0", "99999999999999999999", "every = \"1d\"\n", " "];
    let (mut d, mut read_well) = (Dice(5), 0);
    for _ in 0..100_000 {
        let mut b = good.as_bytes().to_vec();
        for _ in 0..1 + d.below(3) {
            let i = d.below(b.len());
            match d.below(4) { 0 => b[i] = d.next() as u8, 1 => { b.remove(i); } 2 => { b.splice(i..i, pieces[d.below(pieces.len())].bytes()); } _ => { let to = (i + d.below(30)).min(b.len()); b.drain(i..to); } }
        }
        match read(&file(Whose::Admin, "backup.service", &b)) {
            Ok(s) => { read_well += 1; assert!(s.name == "backup" && s.run[0].starts_with('/') && (16..=4096).contains(&s.files)); }
            Err(e) => assert!(e.starts_with("backup.service") && e.chars().count() < 250 && !e.chars().any(|c| c.is_control() || c == '\u{202e}'), "{e:?}"),
        }
    }
    assert!((1000..90_000).contains(&read_well), "{read_well}");
}

// ---- All files together ----

fn text_of(name: &str, more: &str) -> String { format!("name = \"{name}\"\nsays = \"a\"\nrun = \"/a\"\n{more}") }
/// Services with these names, each after the ones listed with it.
fn services(all: &[(&str, &[&str])]) -> Vec<Service> {
    all.iter().map(|(name, after)| { let mut s = plain(Whose::Admin); s.name = name.to_string(); s.after = after.iter().map(|a| a.to_string()).collect(); s }).collect()
}

#[test]
fn the_first_of_two_names_wins() {
    let in_folder = |whose, folder, name, text| File { whose, folder, name, text };
    let (a, b, own) = (text_of("a", "socket = \"/run/one\""), text_of("b", "socket = \"/run/one\""), text_of("a", "if-off = \"Nothing.\""));
    let (c, bad) = (text_of("c", ""), text_of("c", "colour = 1"));
    let (all, refused) = gather(&[
        in_folder(Whose::Axiom, "/axiom/services.d", "a.service", own.as_bytes()), in_folder(Whose::Admin, "/etc/axiom/services", "a.service", a.as_bytes()),
        in_folder(Whose::Admin, "/etc/axiom/services", "c.service", bad.as_bytes()), in_folder(Whose::Admin, "/etc/axiom/services", "b.service~", b"left by an editor"),
        in_folder(Whose::Person, "/home/.config/axiom/services", "c.service", c.as_bytes()),
    ]);
    assert_eq!(all.iter().map(|s| (&s.name[..], s.whose)).collect::<Vec<_>>(), [("a", Whose::Axiom)]);
    // A file that is refused keeps its name: a mistake in it must not let somebody else's take its place.
    let why = |r: &[Refused]| r.iter().map(|r| r.why.clone()).collect::<Vec<_>>();
    assert_eq!(why(&refused), [
        "a.service in /etc/axiom/services isn't used: there is already a service called \"a\".", "c.service line 4: AXIOM doesn't know \"colour\".",
        "c.service in /home/.config/axiom/services isn't used: there is already a service called \"c\".",
    ]);
    let (all, refused) = gather(&[in_folder(Whose::Admin, "/etc/axiom/services", "a.service", a.as_bytes()), in_folder(Whose::Admin, "/etc/axiom/services", "b.service", b.as_bytes())]);
    assert_eq!((all.len(), why(&refused)), (1, vec!["b.service in /etc/axiom/services isn't used: \"a\" already has the socket /run/one.".to_string()]));
    // Whose it was is told apart from why, and whatever is in a folder's name can be shown.
    let (_, refused) = gather(&[in_folder(Whose::App, "/ap\u{202e}ps/b/1/services", "b-x.service", b"colour = 1"), in_folder(Whose::App, "/ap\u{1b}ps/b/2/services", "b-x.service", b"")]);
    assert_eq!(refused[0], Refused { name: "b-x".into(), whose: Whose::App, folder: "/apps/b/1/services".into(), why: "b-x.service line 1: AXIOM doesn't know \"colour\".".into() });
    assert_eq!(refused[1].why, "b-x.service in /apps/b/2/services isn't used: there is already a service called \"b-x\".");
    // An app's file, right or wrong, doesn't switch off what a person made.
    let mine = text_of("nightly", "");
    for theirs in [&mine[..], "colour = 1"] {
        let (all, refused) = gather(&[in_folder(Whose::App, "/apps/b/1/services", "nightly.service", theirs.as_bytes()), in_folder(Whose::Person, "/home/.config/axiom/services", "nightly.service", mine.as_bytes())]);
        assert_eq!((all.len(), all[0].whose, refused.len(), refused[0].whose), (1, Whose::Person, 1, Whose::App));
    }
    // A name belongs to the app that it fits best, whichever comes first and whether that app's own file is right or wrong.
    let files = text_of("sync-files", "");
    for theirs in [&files[..], "colour = 1"] {
        let (sync, own) = (in_folder(Whose::App, "/apps/sync/1/services", "sync-files.service", files.as_bytes()), in_folder(Whose::App, "/apps/sync-files/1/services", "sync-files.service", theirs.as_bytes()));
        for order in [[sync, own], [own, sync]] {
            let (all, refused) = gather(&order);
            assert!(all.iter().all(|s| s.folder == "/apps/sync-files/1/services") && all.len() == (theirs == files) as usize);
            assert!(why(&refused).contains(&"sync-files.service in /apps/sync/1/services isn't used: that name belongs to the app \"sync-files\".".to_string()));
        }
    }
    let (more, syn) = (text_of("sync-files-old", ""), text_of("syn", ""));
    assert_eq!(gather(&[in_folder(Whose::App, "/apps/sync/1/services", "sync-files-old.service", more.as_bytes()), in_folder(Whose::App, "/apps/sync-files/1/services", "sync-files.service", files.as_bytes())]).0.len(), 1);
    assert_eq!(gather(&[in_folder(Whose::App, "/apps/sync/1/services", "sync-files.service", files.as_bytes()), in_folder(Whose::App, "/apps/syn/1/services", "syn.service", syn.as_bytes())]).0.len(), 2);
    // `sync-filesystem` isn't of the app `sync-files`, and an app takes no name from AXIOM's own, the administrator's or a person's.
    let (system, own) = (text_of("sync-filesystem", ""), text_of("sync-files", "if-off = \"a\""));
    assert_eq!(gather(&[in_folder(Whose::App, "/apps/sync/1/services", "sync-filesystem.service", system.as_bytes()), in_folder(Whose::App, "/apps/sync-files/1/services", "sync-files.service", files.as_bytes())]).0.len(), 2);
    for whose in [Whose::Axiom, Whose::Admin, Whose::Person] {
        let (all, _) = gather(&[in_folder(whose, "/any/services", "sync-files.service", own.as_bytes()), in_folder(Whose::App, "/apps/sync-files/1/services", "sync-files.service", files.as_bytes())]);
        assert_eq!(all.iter().map(|s| s.whose).collect::<Vec<_>>(), [whose]);
    }
    // A person's sockets are compared as well.
    let (one, two) = (text_of("one", "socket = \"$RUN/x\""), text_of("two", "socket = \"$RUN/x\""));
    assert_eq!(why(&gather(&[file(Whose::Person, "one.service", one.as_bytes()), file(Whose::Person, "two.service", two.as_bytes())]).1), ["two.service in /etc/axiom/services isn't used: \"one\" already has the socket $RUN/x."]);
    let port = |n| text_of(n, "if-off = \"a\"\nsocket = \"127.0.0.1:80\"");
    let (a, b) = (port("a"), port("b"));
    assert_eq!(why(&gather(&[file(Whose::Axiom, "a.service", a.as_bytes()), file(Whose::Axiom, "b.service", b.as_bytes())]).1), ["b.service in /etc/axiom/services isn't used: \"a\" already has the socket 127.0.0.1:80."]);
}

#[test]
fn order_and_circles() {
    let ask = |all: &[(&str, &[&str])]| { let t = turns(&services(all)); (t.order.iter().map(|i| all[*i].0).collect::<Vec<_>>().join(" "), t.refused, t.notes) };
    let quiet = |order: &str| (order.to_string(), vec![], vec![]);
    assert_eq!(ask(&[]), quiet(""));
    // Without a reason not to, they start in the order of the list.
    assert_eq!(ask(&[("c", &[]), ("a", &[]), ("b", &[])]), quiet("c a b"));
    assert_eq!(ask(&[("c", &["b"]), ("b", &["a", "a"]), ("a", &[])]), quiet("a b c"));
    assert_eq!(ask(&[("d", &["b", "c"]), ("c", &["a"]), ("b", &["a"]), ("a", &[])]), quiet("a c b d"));
    let circle = "These services wait for each other, so none of them can start: a, b, c.".to_string();
    assert_eq!(ask(&[("a", &["b"]), ("b", &["c"]), ("x", &["a"]), ("c", &["a", "y"]), ("y", &[])]), ("x y".into(), vec![circle], vec![(2, "It doesn't wait for \"a\", which can't start.".to_string())]));
    assert_eq!(ask(&[("a", &["a"]), ("b", &["nobody"])]), ("b".into(), vec!["a waits for itself, so it can't start.".into()], vec![(1, "It doesn't wait for \"nobody\": no service in its own folder or an earlier one has that name, or its file was refused.".to_string())]));
    // One that lies between two circles is in neither.
    let t = turns(&services(&[("a", &["b"]), ("b", &["a"]), ("m", &["a"]), ("c", &["d", "m"]), ("d", &["c"])]));
    assert_eq!((t.order, t.refused.len()), (vec![2], 2));
    // Long ones, in both directions, need no deep stack, and their message stays short.
    let names: Vec<String> = (0..10_000).map(|n| format!("s{n}")).collect();
    let chain = |next: &dyn Fn(usize) -> Option<usize>| { let mut v = services(&[]); for (i, n) in names.iter().enumerate() { let mut s = plain(Whose::Admin); s.name = n.clone(); s.after = next(i).map(|n| names[n].clone()).into_iter().collect(); v.push(s); } turns(&v) };
    assert!(chain(&|i| (i + 1 < 10_000).then_some(i + 1)).order.into_iter().eq((0..10_000).rev()));
    assert!(chain(&|i| i.checked_sub(1)).order.into_iter().eq(0..10_000));
    let t = chain(&|i| Some((i + 1) % 10_000));
    assert_eq!((t.order.len(), &t.refused[..]), (0, &["These services wait for each other, so none of them can start: s0, s1, s2, s3, s4, s5, s6, s7, s8, s9 and 9990 more.".to_string()][..]));
}

#[test]
fn nobody_can_stop_what_comes_before_them() {
    let place = |s: &mut Service, whose, folder: &str| { s.whose = whose; s.folder = folder.into(); };
    // AXIOM's backup wants the keeper of keys, which isn't there yet. A person's service takes that name and waits for the backup.
    let mut all = services(&[("backup", &["keys"]), ("keys", &["backup"])]);
    place(&mut all[0], Whose::Axiom, "/axiom/services.d");
    for (whose, folder) in [(Whose::Person, "/home/.config/axiom/services"), (Whose::App, "/apps/a/1/services"), (Whose::Admin, "/etc/axiom/services")] {
        place(&mut all[1], whose, folder);
        let t = turns(&all);
        assert_eq!((t.order, t.refused, t.notes), (vec![0, 1], vec![], vec![(0, "It doesn't wait for \"keys\": no service in its own folder or an earlier one has that name, or its file was refused.".to_string())]));
    }
    // One app can't hold up another either, but the services of one app may wait for each other.
    let mut all = services(&[("a", &["b"]), ("b", &["a"])]);
    place(&mut all[0], Whose::App, "/apps/a/1/services");
    place(&mut all[1], Whose::App, "/apps/b/1/services");
    let t = turns(&all);
    assert_eq!((t.order, t.refused.len(), t.notes.len()), (vec![0, 1], 0, 2));
    place(&mut all[1], Whose::App, "/apps/a/1/services");
    assert_eq!(turns(&all).refused.len(), 1);
}

#[test]
fn nobody_waits_for_what_may_never_come() {
    let ask = |change: fn(&mut Service)| { let mut all = services(&[("a", &["b"]), ("b", &["a"])]); change(&mut all[1]); let t = turns(&all); (t.order, t.refused.len(), t.notes) };
    let note = |why: &str| (vec![0, 1], 0, vec![(0, format!("It doesn't wait for \"b\", {why}."))]);
    assert_eq!(ask(|s| s.on = false), note("which is off"));
    for when in [When::Every(60), When::Day(1), When::Week(1, 1)] { let mut all = services(&[("a", &["b"]), ("b", &[])]); all[1].when = when; assert_eq!(turns(&all).notes, note("which runs only at its times").2); }
    assert_eq!(ask(|s| s.when = When::Day(210)), note("which runs only at its times"));
    assert_eq!(ask(|s| s.user = "person".into()), note("which starts only when somebody signs in"));
    // Both start with the person, so one can wait for the other. What runs once at start is waited for too.
    let mut all = services(&[("a", &["b"]), ("b", &[])]);
    for s in &mut all { s.user = "person".into(); }
    assert_eq!(turns(&all).order, [1, 0]);
    let mut all = services(&[("a", &["b"]), ("b", &[])]);
    all[1].when = When::Start;
    assert_eq!(turns(&all).order, [1, 0]);
}

#[test]
fn any_order_keeps_its_promises() {
    let names = ["a", "b", "c", "d", "e", "f", "g"];
    let (mut d, mut circles) = (Dice(9), 0);
    for round in 0..20_000 {
        let after: Vec<Vec<&str>> = names.iter().map(|_| (0..d.below(4)).map(|_| names[d.below(7)]).collect()).collect();
        let all = services(&names.iter().zip(&after).map(|(n, a)| (*n, &a[..])).collect::<Vec<_>>());
        // Who waits for whom, through others too.
        let mut waits = [[false; 7]; 7];
        for i in 0..7 { for a in &after[i] { waits[i][names.iter().position(|n| n == a).unwrap()] = true; } }
        for k in 0..7 { for i in 0..7 { for j in 0..7 { waits[i][j] |= waits[i][k] && waits[k][j]; } } }
        let t = turns(&all);
        let mut order = t.order.clone();
        order.sort();
        assert_eq!(order, (0..7).filter(|i| !waits[*i][*i]).collect::<Vec<_>>(), "round {round}: {after:?}");
        let place = |i: usize| t.order.iter().position(|o| *o == i);
        // Only direct waiting counts: whoever waits for one that can't start doesn't wait for what that one wanted.
        for i in &t.order { for a in &after[*i] { if let Some(p) = place(names.iter().position(|n| n == a).unwrap()) { assert!(p < place(*i).unwrap(), "round {round}: {after:?}"); } } }
        circles += t.refused.len();
    }
    assert!(circles > 1000);
}

// ---- When a job is due ----

/// A service with this line for its time, and maybe `missed`.
fn job(lines: &[&str]) -> Service { with(Whose::Admin, lines).unwrap() }
/// The day and the time, without the seconds when there are none.
fn shown(t: i64) -> String { let s = watch::stamp(t); s.strip_suffix(":00").map(String::from).unwrap_or(s) }
fn never(since: i64) -> Past { Past { since, start: None, end: None } }
fn ran(start: i64) -> Past { Past { since: at("2026-01-02 00:00"), start: Some(start), end: None } }

#[test]
fn a_job_is_due_when_clocks_show_its_time() {
    for (rule, time, from, want) in [
        // The hour that is left out, and the one that comes twice.
        (LISBON, "01:30", "2026-03-28 12:00", "2026-03-29 01:00"), (LISBON, "01:30", "2026-10-24 12:00", "2026-10-25 00:30"),
        (SYDNEY, "02:30", "2026-10-03 00:00", "2026-10-03 16:00"), (SYDNEY, "02:30", "2026-04-04 00:00", "2026-04-04 15:30"),
        // The hour that is left out ends at midnight, so Saturday's job runs as Sunday begins.
        (NUUK, "sat 23:30", "2026-03-27 00:00", "2026-03-29 01:00"), (CAIRO, "fri 00:30", "2026-04-22 00:00", "2026-04-23 22:00"),
        ("UTC0", "03:30", "2028-02-28 04:00", "2028-02-29 03:30"), (KOLKATA, "sun 03:30", "2026-12-28 00:00", "2027-01-02 22:00"),
    ] {
        let from = at(from);
        assert_eq!(next(&job(&[&format!("at = \"{time}\"")]), never(from), from, &made(rule)), Some(at(want)), "{rule}: {time}");
    }
    assert_eq!(next(&job(&["at = \"03:30\""]), never(at("2028-02-28 04:00")), at("2028-02-28 04:00"), &[]), Some(at("2028-02-29 03:30")));
    // Once, though clocks show 1:30 again an hour later.
    for now in ["2026-10-25 00:30", "2026-10-25 01:15", "2026-10-25 01:30"] { assert_eq!(next(&job(&["at = \"01:30\""]), ran(at("2026-10-25 00:30")), at(now), &made(LISBON)), Some(at("2026-10-26 01:30"))); }
    // Exactly at its time it is due, and a watcher that asks a moment later still hears so.
    for late in [0, 1, 59] { assert_eq!(next(&job(&["at = \"03:30\""]), ran(at("2026-05-01 03:30")), at("2026-05-02 03:30") + late, &[]), Some(at("2026-05-02 03:30") + late)); }
    for none in [&["on = \"yes\""][..], &["at = \"start\""], &["at = \"sign-in\"", "as = \"person\""]] { assert_eq!(next(&job(none), never(0), at("2026-05-01 00:00"), &[]), None); }
}

#[test]
fn a_missed_job_runs_once() {
    let (night, skip) = (job(&["at = \"03:30\""]), job(&["at = \"03:30\"", "missed = \"skip\""]));
    // Off for five nights: once, and then the next night.
    let noon = at("2026-05-06 12:00");
    assert_eq!(next(&night, ran(at("2026-05-01 03:30")), noon, &[]), Some(noon));
    assert_eq!(next(&night, ran(noon), noon + 5, &[]), Some(at("2026-05-07 03:30")));
    // Added in the evening, off that night, on at noon.
    assert_eq!(next(&night, never(at("2026-05-05 20:00")), noon, &[]), Some(noon));
    assert_eq!(next(&night, never(noon - 60), noon, &[]), Some(at("2026-05-07 03:30")));
    // What was turned off on purpose missed nothing.
    assert_eq!(next(&night, Past { since: noon - 60, start: Some(at("2026-04-01 03:30")), end: None }, noon, &[]), Some(at("2026-05-07 03:30")));
    // A minute late isn't missed.
    let time = at("2026-05-06 03:30");
    for (late, want) in [(30, time + 30), (60, time + 60), (61, time + DAY), (300, time + DAY)] { assert_eq!(next(&skip, ran(time - DAY), time + late, &[]), Some(want), "{late} seconds late"); }
    let (often, skip) = (job(&["every = \"6h\""]), job(&["every = \"6h\"", "missed = \"skip\""]));
    for s in [&often, &skip] {
        assert_eq!(next(s, never(noon), noon, &[]), Some(noon));
        assert_eq!(next(s, ran(noon), noon + 60, &[]), Some(noon + 6 * 3600));
        assert_eq!(next(s, ran(noon), noon + 6 * 3600 + 20, &[]), Some(noon + 6 * 3600 + 20));
    }
    assert_eq!(next(&often, ran(noon), noon + 5 * DAY + 100, &[]), Some(noon + 5 * DAY + 100));
    assert_eq!(next(&skip, ran(noon), noon + 5 * DAY + 100, &[]), Some(noon + 5 * DAY + 6 * 3600));
}

#[test]
fn a_time_that_comes_while_it_runs_is_left_out() {
    let noon = at("2026-05-06 12:00");
    let took = |start: i64, long: i64| Past { end: Some(start + long), ..ran(start) };
    // Twenty minutes every fifteen: not again the moment it ends.
    for missed in ["run", "skip"] {
        let often = job(&["every = \"15m\"", &format!("missed = \"{missed}\"")]);
        assert_eq!(next(&often, took(noon, 1200), noon + 1200, &[]), Some(noon + 1800));
        assert_eq!(next(&often, took(noon, 60), noon + 60, &[]), Some(noon + 900));
        let night = job(&["at = \"03:30\"", &format!("missed = \"{missed}\"")]);
        assert_eq!(next(&night, took(at("2026-05-05 03:30"), DAY + 600), at("2026-05-06 03:40"), &[]), Some(at("2026-05-07 03:30")));
    }
    // What came after it ended was missed as ever.
    assert_eq!(next(&job(&["every = \"15m\""]), took(noon, 1200), noon + 1900, &[]), Some(noon + 1900));
    // An end from before the last start is that of an earlier run: this one was cut off with the power.
    let cut = Past { end: Some(noon - DAY), ..ran(noon) };
    assert_eq!(next(&job(&["every = \"15m\""]), cut, noon + 5000, &[]), Some(noon + 5000));
    for missed in ["run", "skip"] { assert_eq!(next(&job(&["every = \"15m\"", &format!("missed = \"{missed}\"")]), cut, noon + 10, &[]), Some(noon + 900)); }
    // An end that a wrong clock left puts nothing off.
    let wrong = Past { end: Some(at("2040-01-01 00:00")), ..ran(noon) };
    assert_eq!(next(&job(&["every = \"15m\""]), wrong, noon + 5000, &[]), Some(noon + 5000));
    assert_eq!(next(&job(&["at = \"03:30\""]), wrong, noon + DAY, &[]), Some(noon + DAY));
}

#[test]
fn a_wrong_clock_silences_nothing() {
    let (night, often) = (job(&["at = \"03:30\""]), job(&["every = \"6h\""]));
    let (now, time) = (at("2026-05-06 12:00"), at("2026-05-07 03:30"));
    let wrong = at("2040-01-01 00:00");
    for past in [ran(wrong), Past { since: wrong, start: Some(wrong), end: None }, never(wrong), never(0), Past { since: 0, start: Some(5000), end: None }] {
        assert_eq!(next(&often, past, now, &[]), Some(now));
        // It comes, and asking again and again doesn't push it away.
        assert_eq!(next(&night, past, time, &[]), Some(time));
        assert_eq!(next(&night, past, time + 20, &[]), Some(time + 20));
    }
    // Setting a wrong clock right doesn't start every nightly job at once.
    for past in [never(wrong), never(0), Past { since: 0, start: Some(5000), end: None }, Past { since: wrong, start: Some(wrong), end: None }] { assert_eq!(next(&night, past, now, &[]), Some(time)); }
    // The watcher puts right once what a wrong clock left. After that a night with the computer off counts as missed.
    for since in [0, at("2026-01-01 00:00") - 1, now + 3601, wrong, i64::MIN, i64::MAX] { assert_eq!(settled(never(since), now), never(now)); }
    for past in [never(at("2026-01-01 00:00")), never(now), never(now + 3600), ran(now - DAY), ran(now + 3600), Past { end: Some(now - 5), ..ran(now - 9) }] { assert_eq!(settled(past, now), past); }
    // Before the clock is set nothing can be put right.
    for past in [never(0), never(wrong), ran(5000)] { assert_eq!(settled(past, 5000), past); }
    let (good, late) = (now - 90 * DAY, now + 5 * 3600);
    for start in [wrong, late, 5000] {
        let past = settled(Past { since: good, start: Some(start), end: Some(start + 5) }, now);
        assert_eq!(past, never(now));
        // Not at once, though it was put in months ago; at its time; and when it was off then, afterwards.
        assert_eq!(next(&night, past, now, &[]), Some(time));
        assert_eq!(next(&night, past, time + 20, &[]), Some(time + 20));
        assert_eq!(next(&night, past, time + 9000, &[]), Some(time + 9000));
    }
    assert_eq!(settled(Past { since: 0, start: Some(good), end: Some(wrong) }, now), Past { since: good, start: Some(good), end: None });
    // The wrong one of the two doesn't hide the right one.
    assert_eq!(next(&night, Past { since: 0, start: Some(at("2026-05-01 03:30")), end: None }, now, &[]), Some(now));
    // Before 2026 no clock is right, so there are no nights yet.
    assert_eq!(next(&night, never(0), 5000, &[]), None);
    assert_eq!(next(&night, never(0), at("2026-01-01 00:00") - 1, &[]), None);
    assert_eq!(next(&night, never(0), at("2026-01-01 00:00"), &[]), Some(at("2026-01-01 03:30")));
    assert_eq!(next(&often, Past { since: 0, start: Some(5000), end: None }, 6000, &[]), Some(5000 + 6 * 3600));
    // Set back by a minute, or by the hour that somebody forgot, it doesn't run twice.
    for back in [60, 3600] { assert_eq!(next(&night, ran(time), time - back, &[]), Some(time + DAY)); assert_eq!(next(&often, ran(time), time - back, &[]), Some(time + 6 * 3600)); }
    for now in [i64::MIN, -1, i64::MAX] { for past in [ran(i64::MIN), ran(i64::MAX), never(i64::MIN), never(i64::MAX)] { for s in [&night, &often, &job(&["every = \"366d\"", "missed = \"skip\""])] { next(s, past, now, &made(LISBON)); } } }
}

#[test]
fn next_agrees_with_trying_every_minute() {
    let start = at("2026-01-10 00:00");
    let try_all = |rule: &str, seed: u64| {
        let z = made(rule);
        // Clocks change at half hours only, in these zones.
        let offsets: Vec<i64> = (0..2 * 366 * 48).map(|n| zone::offset(&z, start + n * 1800) as i64).collect();
        let local = |t: i64| t + offsets[((t - start) / 1800) as usize];
        let mut d = Dice(seed);
        for round in 0..400 {
            let (day, minute) = (d.below(10) as i64, d.below(1440) as i64);
            let time = format!("at = \"{}{:02}:{:02}\"", ["sun ", "mon ", "tue ", "wed ", "thu ", "fri ", "sat ", "", "", ""][day as usize], minute / 60, minute % 60);
            let runs = d.below(2) == 0;
            let last = start + 3 * DAY + d.below(690 * 86400) as i64;
            let off = if d.below(2) == 0 { 12 * 86400 } else { 7200 };
            let now = last + d.below(off) as i64;
            let after = if runs { last } else { last.max(now - 61) };
            // The first minute at which clocks show the time or have jumped over it, while they had never shown so late a time before.
            let mut t = (after - 2 * DAY).div_euclid(60) * 60;
            let mut most = local(t);
            let want = loop {
                t += 60;
                let l = local(t);
                let d = l.div_euclid(DAY);
                let due = (d - 1..=d).any(|d| { let w = d * DAY + minute * 60; (day > 6 || zone::weekday(d) == day) && w > most && w <= l });
                most = most.max(l);
                if due && t > after { break t.max(now); }
            };
            let s = job(&[&time, if runs { "missed = \"run\"" } else { "missed = \"skip\"" }]);
            assert_eq!(next(&s, ran(last), now, &z), Some(want), "round {round}: {rule}, {time}, last {last}, now {now}, runs {runs}");
        }
    };
    std::thread::scope(|s| for (n, rule) in RULES.into_iter().enumerate() { s.spawn(move || try_all(rule, 21 + n as u64)); });
}

// ---- The watcher: what to do when ----

/// Stands in for `main.rs`: does what the watcher says, and notes it. A service here has a main program and may have left a child behind.
struct World { w: Watch, ms: u64, clock: i64, did: Vec<(u64, String)>, main: BTreeSet<usize>, group: BTreeSet<usize>, open: BTreeSet<usize>, names: Vec<String>, /** Programs that can't run. */ bad: BTreeSet<String>, gone: bool, files: (Vec<Service>, Vec<Refused>), /** What was read last. */ read: Vec<Service>, /** What is on the disk of what the watcher remembers, and whether it asked for more to be written. */ disk: ([String; 2], bool) }
/// When the world begins, unless a test says otherwise: a Monday.
const MONDAY: &str = "2026-12-28 10:00";
impl World {
    fn new(all: Vec<Service>) -> World { World::with(all, vec![], "") }
    fn with(all: Vec<Service>, refused: Vec<Refused>, state: &str) -> World { World::from(at(MONDAY), all, refused, [state, ""], "") }
    fn from(clock: i64, all: Vec<Service>, refused: Vec<Refused>, state: [&str; 2], ran: &str) -> World { World::there(clock, all, refused, state, ran, vec![]) }
    fn there(clock: i64, all: Vec<Service>, refused: Vec<Refused>, state: [&str; 2], ran: &str, zone: Vec<u8>) -> World {
        let (mut w, mut first) = Watch::new(all.clone(), refused.clone(), state, ran, zone, Now { ms: 0, clock });
        first.extend(w.gone());
        let mut o = World { w, ms: 0, clock, did: vec![], main: BTreeSet::new(), group: BTreeSet::new(), open: BTreeSet::new(), names: vec![], bad: BTreeSet::new(), gone: false, read: all.clone(), files: (all, refused), disk: (state.map(String::from), false) };
        o.act(first);
        o
    }
    fn now(&self) -> Now { Now { ms: self.ms, clock: self.clock + (self.ms / 1000) as i64 } }
    fn i(&self, name: &str) -> usize { self.w.rows().iter().find(|r| r.name == name).unwrap_or_else(|| panic!("no {name}")).i }
    fn state(&self, name: &str) -> State { self.w.rows().iter().find(|r| r.name == name).unwrap().state }
    fn name(&mut self, i: usize) -> String { while self.names.len() <= i { self.names.push(String::new()); } self.names[i] = self.w.service(i).name.clone(); self.names[i].clone() }
    fn act(&mut self, todo: Vec<Do>) {
        let (mut todo, mut gone): (VecDeque<Do>, Vec<usize>) = (todo.into(), vec![]);
        while let Some(d) = todo.pop_front() {
            let now = self.now();
            let (what, more) = match d {
                Do::Open(i) => { assert!(self.open.insert(i), "opened twice"); (format!("open {}", self.name(i)), vec![]) }
                Do::Shut(i) => { self.open.remove(&i); (format!("shut {}", self.name(i)), vec![]) }
                Do::Start(i) => {
                    assert!(!self.main.contains(&i) && !self.group.contains(&i), "two copies of {}", self.name(i));
                    let n = self.name(i);
                    if self.bad.contains(&n) { let mut m = self.w.ended(i, End::Cannot("There is no file with that name.".into()), now); m.extend(self.w.empty(i, now)); (format!("cannot {n}"), m) }
                    else { self.main.insert(i); self.group.insert(i); (format!("start {n}"), self.w.started(i, now)) }
                }
                Do::Signal(i, s) => { if s == 9 { gone.push(i); } (format!("signal {s} {}", self.name(i)), vec![]) }
                Do::Log(i, t) => (format!("log {}: {t}", self.name(i)), vec![]),
                Do::Notice(t, x) => (format!("notice {t}: {x}"), vec![]),
                Do::Remember => { self.disk.1 = true; ("remember".into(), vec![]) }
                Do::Read => { let (a, r) = self.files.clone(); if self.read != a { self.did.push((self.ms, "other files".into())); self.read = a.clone(); } ("read".into(), self.w.read_again(a, r, now)) }
                Do::Answer(who, ok, lines) => (format!("answer {who} {} {}", if ok { "ok" } else { "no" }, lines.join("|")), vec![]),
                Do::List(who) => (format!("list {who}"), vec![]),
                Do::Gone => { assert!(!std::mem::replace(&mut self.gone, true), "gone twice"); assert!(self.main.is_empty() && self.group.is_empty(), "gone too early"); ("gone".into(), vec![]) }
            };
            self.did.push((self.ms, what));
            todo.extend(more);
        }
        self.keep();
        // The watcher hears only later that they are gone.
        for i in gone {
            let now = self.now();
            self.group.remove(&i);
            if self.main.remove(&i) { let d = self.w.ended(i, End::Signal(9), now); self.act(d); }
            let d = self.w.empty(i, now);
            self.act(d);
        }
    }
    /// What happens later in AXIOM happens after this.
    fn keep(&mut self) { if std::mem::take(&mut self.disk.1) { self.disk.0 = [false, true].map(|p| self.w.state(p)); } }
    /// The main program ends; a child stays behind if `child`.
    fn ends(&mut self, name: &str, how: End, child: bool) {
        let i = self.i(name);
        assert!(self.main.remove(&i), "{name} doesn't run");
        let now = self.now();
        let d = self.w.ended(i, how, now);
        self.act(d);
        if !child { self.empties(i); }
    }
    fn empties(&mut self, i: usize) { if self.group.remove(&i) { let now = self.now(); let d = self.w.empty(i, now); self.act(d); } }
    fn says_ready(&mut self, name: &str) { let (i, now) = (self.i(name), self.now()); let d = self.w.ready(i, now); self.act(d); }
    /// Lets time pass, and does what comes due on the way at its own time.
    fn wait(&mut self, ms: u64) {
        let end = self.ms + ms;
        let mut same = 0;
        while let Some(t) = self.w.next(self.now()).filter(|t| *t <= end) {
            same = if t > self.ms { 0 } else { same + 1 };
            assert!(same < 1000, "it never waits: {:?}", self.did.iter().rev().take(10).collect::<Vec<_>>());
            self.ms = self.ms.max(t);
            let now = self.now();
            let d = self.w.tick(now);
            self.act(d);
        }
        self.ms = end;
    }
    fn ask(&mut self, who: u64, line: &str) { let now = self.now(); let d = self.w.asked(who, line, now); self.act(d); }
    fn leaves(&mut self) { let now = self.now(); let d = self.w.leave(now); self.act(d); }
    /// What was done since the last look, without what isn't asked about.
    fn took(&mut self, kinds: &[&str]) -> Vec<String> { std::mem::take(&mut self.did).into_iter().map(|d| d.1).filter(|d| kinds.iter().any(|k| d.starts_with(k))).collect() }
    fn when(&self, what: &str) -> Vec<u64> { self.did.iter().filter(|d| d.1 == what).map(|d| d.0).collect() }
    /// Lets time pass until clocks show this. Whatever starts meanwhile ends after `takes` milliseconds, as `how` says.
    fn until(&mut self, clock: &str, takes: u64, how: End) {
        let end = ((at(clock) - self.clock) * 1000) as u64;
        while self.ms < end {
            if self.main.is_empty() { self.wait((self.w.next(self.now()).unwrap_or(end)).clamp(self.ms, end) - self.ms); }
            if self.main.is_empty() { continue; }
            self.wait(takes.min(end - self.ms));
            if self.ms == end && takes > 0 { return; }
            for i in self.main.clone() { let n = self.name(i); self.ends(&n, how.clone(), false); }
        }
    }
    /// When it started, as clocks showed it.
    fn starts(&self, name: &str) -> Vec<String> { self.when(&format!("start {name}")).into_iter().map(|t| shown(self.clock + (t / 1000) as i64)).collect() }
    fn next(&self, name: &str) -> Option<String> { self.w.rows().iter().find(|r| r.name == name).unwrap().next.map(shown) }
    /// AXIOM goes off here and comes back then, with what was written down.
    fn later_in(self, clock: &str, rule: &str) -> World { let [a, p] = &self.disk.0; World::there(at(clock), self.files.0.clone(), self.files.1.clone(), [a, p], "", made(rule)) }
    fn later(self, clock: &str) -> World { let [a, p] = &self.disk.0; World::from(at(clock), self.files.0.clone(), self.files.1.clone(), [a, p], "") }
}
fn named_so(name: &str, whose: Whose, lines: &[&str]) -> Service { let mut s = with(whose, lines).unwrap(); s.name = name.into(); s }
fn own(name: &str, lines: &[&str]) -> Service { named_so(name, Whose::Admin, lines) }

#[test]
fn tries_and_giving_up() {
    for whose in [Whose::Axiom, Whose::Admin] {
        let mut o = World::new(vec![named_so("backup", whose, &[])]);
        for _ in 0..6 { o.wait(0); while o.main.is_empty() { o.wait(1000); } o.ends("backup", End::Code(1), false); }
        o.wait(1_000_000);
        assert_eq!(o.when("start backup"), [0, 1000, 3000, 7000, 15_000, 31_000]);
        assert_eq!(o.state("backup"), State::GivenUp);
        let told = o.took(&["notice"]);
        if whose == Whose::Axiom { assert_eq!(told, ["notice Backup stopped working: Backup stopped working and couldn't be started again. No copies are made."]); } else { assert!(told.is_empty(), "{told:?}"); }
    }
    // A minute of running, from when it was ready, starts the count anew. One millisecond less doesn't.
    for (ran, tries) in [(60_000, 0), (59_999, 5)] {
        let mut o = World::new(vec![own("a", &["ready = \"says-so\""])]);
        for _ in 0..5 { while o.main.is_empty() { o.wait(1000); } o.ends("a", End::Code(1), false); }
        while o.main.is_empty() { o.wait(1000); }
        o.wait(20_000); // the time before it was ready doesn't count
        o.says_ready("a");
        o.wait(ran);
        o.did.clear();
        let t = o.ms;
        o.ends("a", End::Code(1), false);
        o.wait(100_000);
        if tries == 0 { assert_eq!(o.when("start a")[0], t + 1000); } else { assert_eq!((o.when("start a"), o.state("a")), (vec![], State::GivenUp)); }
    }
    // One that can't be started at all is tried in the same way, and its log says why.
    let mut o = World::with(vec![], vec![], "");
    o.bad.insert("a".into());
    o.files.0 = vec![own("a", &[])];
    o.ask(1, "again a");
    o.wait(100_000);
    assert_eq!(o.when("cannot a").len(), 6);
    let said = o.took(&["log a", "answer"]);
    assert_eq!(said[0], "log a: couldn't start: There is no file with that name.");
    assert!(said.contains(&"answer 1 no a couldn't start: There is no file with that name.".to_string()) && said.last().unwrap().starts_with("log a: given up"), "{said:?}");
}

#[test]
fn again_decides() {
    for (line, code, one, signal) in [("always", true, true, true), ("on-failure", false, true, true), ("never", false, false, false)] {
        for (how, back) in [(End::Code(0), code), (End::Code(1), one), (End::Signal(11), signal)] {
            let mut o = World::new(vec![own("a", &[&format!("again = \"{line}\"")])]);
            o.ends("a", how.clone(), false);
            assert_eq!(o.state("a"), if back { State::Waiting } else { State::Ended }, "{line} {how:?}");
            o.wait(5000);
            assert_eq!(o.when("start a").len(), 1 + back as usize, "{line} {how:?}");
        }
    }
    // Once at the start of AXIOM: when it ends well, that is all.
    let mut o = World::new(vec![own("a", &["at = \"start\""])]);
    o.ends("a", End::Code(0), false);
    o.wait(1_000_000);
    assert_eq!((o.when("start a").len(), o.state("a")), (1, State::Ended));
    // However long each run was: nobody wants it to go on for ever. One that is always to run is another matter.
    for (line, tries) in [("at = \"start\"", 6), ("at = \"start\"\nagain = \"always\"", 20)] {
        let mut o = World::new(vec![own("a", &line.split('\n').collect::<Vec<_>>())]);
        for _ in 0..20 { o.wait(20_000); if o.main.is_empty() { break; } o.wait(600_000); o.ends("a", End::Code(1), false); }
        assert_eq!(o.when("start a").len(), tries, "{line}");
    }
}

#[test]
fn ready_and_after() {
    let says = "ready = \"says-so\"";
    let mut o = World::new(vec![own("b", &["after = [\"a\"]"]), own("a", &[says])]);
    assert_eq!((o.took(&["start"]), o.state("a"), o.state("b")), (vec!["start a".to_string()], State::Waiting, State::Waiting));
    o.wait(29_999);
    o.says_ready("a");
    assert_eq!((o.took(&["start", "log b", "signal"]), o.state("a")), (vec!["start b".to_string(), "log b: started".into()], State::On));
    o.wait(1_000_000);
    assert!(o.took(&["signal"]).is_empty());
    // Silence for 30 seconds is an end: it is stopped, and `again` decides.
    let mut o = World::new(vec![own("a", &[says])]);
    o.wait(29_999);
    assert!(o.took(&["signal"]).is_empty());
    o.wait(1);
    assert_eq!(o.took(&["signal", "log a: It"]), ["log a: It didn't say within 30 seconds that it is ready.", "signal 15 a"]);
    o.ends("a", End::Signal(15), false);
    o.wait(1000);
    assert_eq!(o.took(&["start"]), ["start a"]);
    let mut o = World::new(vec![own("a", &[says, "again = \"never\""]), own("b", &["after = [\"a\"]"])]);
    o.wait(30_000);
    o.ends("a", End::Code(0), false);
    assert_eq!((o.state("a"), o.took(&["start b", "log b"])), (State::Ended, vec!["start b".to_string(), "log b: It doesn't wait for \"a\", which has ended.".into(), "log b: started".into()]));
    // Whoever waited starts when the other is given up, not before, and its log says that.
    let mut o = World::new(vec![own("a", &[says]), own("b", &["after = [\"a\"]"])]);
    for k in 0..6 { while o.main.is_empty() { o.wait(1000); } assert!(o.when("start b").is_empty(), "{k}"); o.ends("a", End::Code(1), false); }
    assert_eq!(o.took(&["start b", "log b"]), ["start b", "log b: It doesn't wait for \"a\", which was given up.", "log b: started"]);
    // One that is off, or that nobody has, holds nobody up.
    let mut o = World::new(vec![own("a", &["on = \"no\""]), own("b", &["after = [\"a\", \"c\"]"])]);
    assert_eq!(o.took(&["start", "log b"]), ["start b", "log b: It doesn't wait for \"a\", which is off.", "log b: It doesn't wait for \"c\": no service in its own folder or an earlier one has that name, or its file was refused.", "log b: started"]);
    assert_eq!(o.state("a"), State::Off);
    // In a circle nobody starts, and whoever waits for one of them does.
    let mut o = World::new(services(&[("a", &["b"]), ("b", &["a"]), ("c", &["a"])]));
    assert_eq!((o.took(&["start"]), o.state("a")), (vec!["start c".to_string()], State::GivenUp));
    assert_eq!(o.w.refused(), ["These services wait for each other, so none of them can start: a, b."]);
    o.ask(1, "start a");
    assert_eq!(o.took(&["start", "answer"]), ["answer 1 no These services wait for each other, so none of them can start: a, b."]);
}

#[test]
fn sockets_open_first() {
    let port = named_so("p", Whose::Axiom, &["socket = \"127.0.0.1:80\""]);
    let mut o = World::new(vec![own("a", &["socket = \"/run/a\""]), port.clone(), own("n", &[]), own("b", &["socket = \"/run/b\"", "after = [\"a\"]"]), own("c", &["socket = \"/run/c\"", "on = \"no\""])]);
    let did = o.took(&["open", "start", "shut"]);
    assert_eq!(did[..3], ["open a", "open p", "open b"]);
    assert!(did[3..].iter().all(|d| d.starts_with("start")) && did.len() == 7, "{did:?}");
    // It stays open while the service comes back, and is closed once nobody will answer there. A port is kept.
    o.ends("a", End::Code(1), false);
    o.wait(1000);
    assert!(o.took(&["open", "shut"]).is_empty());
    for (n, shut) in [("a", vec!["shut a".to_string()]), ("p", vec![])] {
        o.ask(1, &format!("stop {n}"));
        assert!(o.took(&["shut"]).is_empty());
        o.ends(n, End::Signal(15), false);
        assert_eq!(o.took(&["shut"]), shut);
    }
    o.ask(1, "start a");
    assert_eq!(o.took(&["open", "start"]), ["open a", "start a"]);
    for _ in 0..6 { while !o.main.contains(&o.i("b")) { o.wait(1000); } o.ends("b", End::Code(1), false); }
    assert_eq!(o.took(&["shut"]), ["shut b"]);
    // Held also while it is off, or somebody else could sit there (76).
    let mut off = port;
    off.on = false;
    let mut o = World::new(vec![off]);
    assert_eq!(o.took(&["open", "start"]), ["open p"]);
}

#[test]
fn stopping() {
    let mut o = World::new(vec![own("a", &[])]);
    let i = o.i("a");
    // The main program is gone at once, its child isn't: that one has its 10 seconds too.
    o.ask(1, "stop a");
    assert_eq!(o.took(&["signal", "answer"]), ["signal 15 a"]);
    o.ends("a", End::Signal(15), true);
    o.wait(9999);
    assert_eq!(o.took(&["signal", "answer", "log"]), ["log a: ended by signal 15"]);
    o.wait(1);
    assert_eq!(o.took(&["signal", "answer"]), ["signal 9 a", "answer 1 ok a has ended."]);
    assert_eq!(o.state("a"), State::Ended);
    o.wait(1_000_000);
    assert!(o.took(&["start"]).is_empty());
    // It ends by itself: what it left behind goes at once, and nothing starts before that is gone.
    o.ask(1, "start a");
    o.did.clear();
    o.main.remove(&i);
    let now = o.now();
    let d = o.w.ended(i, End::Code(1), now);
    assert_eq!(d.iter().filter(|d| matches!(d, Do::Signal(..))).collect::<Vec<_>>(), [&Do::Signal(i, 9)]);
    assert!(!d.iter().any(|d| matches!(d, Do::Start(_))));
    // Even if it takes long, and then the wait before the next try begins.
    o.ms += 700;
    let now = o.now();
    assert!(o.w.tick(now).iter().all(|d| !matches!(d, Do::Start(_))));
    o.group.remove(&i);
    let d = o.w.empty(i, now);
    o.act(d);
    o.wait(999);
    assert!(o.took(&["start"]).is_empty());
    o.wait(1);
    assert_eq!(o.took(&["start"]), ["start a"]);
    // `again` starts it anew once the old one is gone.
    o.ask(2, "again a");
    assert_eq!(o.took(&["signal", "start", "answer"]), ["signal 15 a"]);
    o.ends("a", End::Code(0), false);
    assert_eq!(o.took(&["start", "answer"]), ["start a", "answer 2 ok a runs."]);
    // Turning off: all at once, nobody comes back, and it says when all are gone.
    let mut o = World::new(vec![own("a", &[]), own("b", &["after = [\"a\"]"]), own("c", &["ready = \"says-so\""]), own("d", &["after = [\"c\"]"]), own("e", &[])]);
    o.ends("e", End::Code(1), false);
    o.did.clear();
    o.leaves();
    assert_eq!(o.took(&["signal", "start", "gone"]), ["signal 15 a", "signal 15 b", "signal 15 c"]);
    o.ends("a", End::Signal(15), false);
    o.ends("c", End::Code(1), false);
    o.wait(9999);
    o.ask(5, "start a");
    assert_eq!(o.took(&["start", "gone", "answer"]), ["answer 5 no AXIOM is turning off."]);
    o.wait(1);
    assert_eq!(o.took(&["signal", "start", "gone"]), ["signal 9 b", "gone"]);
    o.wait(1_000_000);
    assert!(o.took(&["start"]).is_empty() && o.w.next(o.now()).is_none());
    // Somebody asks, and before the folders are read AXIOM turns off: nobody starts, whoever asked hears why, and it still ends.
    let mut o = World::new(vec![own("a", &[])]);
    o.ends("a", End::Code(0), false);
    let now = o.now();
    assert_eq!(o.w.asked(3, "again a", now), [Do::Read]);
    o.did.clear();
    o.leaves();
    let (all, refused) = o.files.clone();
    let d = o.w.read_again(all, refused, now);
    o.act(d);
    assert_eq!(o.took(&["answer", "start", "gone"]), ["answer 3 no AXIOM is turning off.", "gone"]);
    // The group looks empty before anybody was told that the main program ended: that isn't the end yet.
    let mut o = World::new(vec![own("a", &[])]);
    o.ask(1, "again a");
    let (i, now) = (o.i("a"), o.now());
    assert_eq!(o.w.empty(i, now), []);
    o.did.clear();
    o.ends("a", End::Signal(15), false);
    assert_eq!(o.took(&["start"]), ["start a"]);
    let mut o = World::new(vec![]);
    assert!(o.did.is_empty() && o.w.next(o.now()).is_none());
    o.leaves();
    assert_eq!(o.took(&[""]), ["gone"]);
}

/// Whoever asked for something gets an answer, whatever comes in between: the command waits for it without an end.
#[test]
fn nobody_waits_for_ever() {
    // Started again before it had ended: it did end.
    let mut o = World::new(vec![own("a", &[])]);
    o.did.clear();
    o.ask(1, "stop a");
    o.ask(2, "start a");
    o.ends("a", End::Signal(15), false);
    assert_eq!(o.took(&["answer", "start"]), ["answer 1 ok a has ended.", "start a", "answer 2 ok a runs."]);
    // Its file goes while somebody waits for it to be ready.
    let mut o = World::new(vec![own("a", &["ready = \"says-so\""]), own("b", &[])]);
    o.ask(1, "start a");
    o.files.0.remove(0);
    o.ask(2, "again b");
    o.did.clear();
    o.ends("a", End::Signal(15), false);
    assert_eq!(o.took(&["answer"]), ["answer 1 no a has ended."]);
    // It waits for another, and new files make them a circle.
    let mut o = World::new(vec![own("a", &["ready = \"says-so\""]), own("b", &["after = [\"a\"]"])]);
    o.ask(1, "start b");
    o.files.0 = vec![own("a", &["ready = \"says-so\"", "after = [\"b\"]"]), own("b", &["after = [\"a\"]"])];
    o.did.clear();
    o.ask(2, "on a");
    let told = o.took(&["answer 1"]);
    assert!(told.len() == 1 && told[0].starts_with("answer 1 no ") && o.state("b") == State::GivenUp, "{told:?}");
}
/// What a person can see running they can stop, whatever is wrong with its file by now.
#[test]
fn one_with_a_mistake_can_be_stopped() {
    for what in ["stop", "off"] {
        let mut o = World::new(vec![own("a", &[])]);
        o.files = (vec![], vec![Refused { name: "a".into(), whose: Whose::Admin, folder: "/etc/axiom/services".into(), why: "a.service isn't text.".into() }]);
        o.ask(1, "again a");
        assert!(o.main.len() == 1, "a mistake stopped it");
        o.did.clear();
        o.ask(1, &format!("{what} a"));
        o.ends("a", End::Signal(15), false);
        assert_eq!(o.took(&["signal", "answer", "start"]), ["signal 15 a", "answer 1 ok a has ended."], "{what}");
        assert!(o.w.rows().is_empty() && o.w.refused().len() == 1);
        o.ask(1, "stop a");
        assert!(o.took(&["answer"])[0].starts_with("answer 1 no a.service is"));
    }
}

#[test]
fn requests() {
    let stays = named_so("keys", Whose::Axiom, &["stays-on = \"Without it nobody can sign in.\""]);
    let mut o = World::with(vec![stays, own("a", &["ready = \"says-so\""])], vec![Refused { name: "bad".into(), whose: Whose::Admin, folder: "/etc/axiom/services".into(), why: "bad.service isn't text.".into() }], "");
    o.did.clear();
    for (line, answer) in [
        ("", "no \"\" isn't something services can do."), ("dance a", "no \"dance\" isn't something services can do."), ("start", "no A service's name is missing after \"start\"."), ("stop a b", "no There is something behind the name \"a\"."),
        ("start ../../etc/passwd", "no \"../../etc/passwd\" can't be a service's name."), ("start b", "no There is no service called \"b\"."), ("start bad", "no bad.service isn't text."), ("again bad", "no bad.service isn't text."),
        ("stop keys", "no Without it nobody can sign in."), ("off keys", "no Without it nobody can sign in."), ("start keys", "ok keys runs already."), ("stop a\u{1b}[2J", "no \"a[2J\" can't be a service's name."),
    ] {
        o.ask(7, line);
        assert_eq!(o.took(&["answer", "signal", "start", "remember"]), [format!("answer 7 {answer}")], "{line:?}");
    }
    assert!(!o.gone && o.state("keys") == State::On);
    let long = format!("start {}", "x".repeat(100_000));
    o.ask(7, &long);
    assert!(o.took(&["answer"])[0].len() < 200);
    o.ask(7, "list");
    assert_eq!(o.took(&["list"]), ["list 7"]);
    // Answers come when it is done, to everybody who asked, and to nobody who has left.
    for who in [1, 2, 3] { o.ask(who, "start a"); }
    o.w.forget(2);
    assert!(o.took(&["answer"]).is_empty());
    o.says_ready("a");
    assert_eq!(o.took(&["answer"]), ["answer 1 ok a runs.", "answer 3 ok a runs."]);
    // Whoever waits for a start hears that it was stopped instead, or that it failed.
    o.ask(1, "again a");
    o.ends("a", End::Code(0), false);
    o.ask(2, "stop a");
    o.ends("a", End::Code(0), false);
    assert_eq!(o.took(&["answer"]), ["answer 1 no a was stopped.", "answer 2 ok a has ended."]);
    o.ask(1, "start a");
    o.ends("a", End::Code(3), false);
    assert_eq!(o.took(&["answer"]), ["answer 1 no a ended with 3. Type \"services log a\" to see what it said."]);
    // Stopped between two tries: that is all there was to stop.
    o.ask(1, "stop a");
    assert_eq!((o.took(&["answer", "signal"]), o.state("a")), (vec!["answer 1 ok a has ended.".to_string()], State::Ended));
    o.ask(1, "stop a");
    assert_eq!(o.took(&["answer"]), ["answer 1 ok a isn't running."]);
    // Given up, and then turned off: it is off.
    o.ask(1, "start a");
    for _ in 0..6 { while !o.main.contains(&o.i("a")) { o.wait(1000); } o.ends("a", End::Code(1), false); }
    assert_eq!(o.state("a"), State::GivenUp);
    o.ask(1, "off a");
    assert_eq!(o.state("a"), State::Off);
    o.ask(1, "on a");
    o.says_ready("a");
    o.ask(1, "stop a");
    o.ends("a", End::Code(0), false);
    assert_eq!(o.state("a"), State::Ended);
    o.did.clear();
    // Off and on are for good, start and stop aren't.
    o.ask(1, "off a");
    assert_eq!((o.took(&["answer", "remember"]), o.state("a")), (vec!["remember".to_string(), "answer 1 ok a isn't running.".into()], State::Off));
    assert!(o.w.state(false).starts_with("a off "), "{}", o.w.state(false));
    o.ask(1, "start a");
    o.says_ready("a");
    assert_eq!(o.state("a"), State::On);
    assert!(o.w.state(false).starts_with("a off "));
    o.ask(1, "on a");
    assert!(o.w.state(false).starts_with("a on "));
    // `start` counts the tries of one that was given up from 0.
    while o.state("a") != State::GivenUp { while !o.main.contains(&o.i("a")) { o.wait(1000); } o.ends("a", End::Code(1), false); }
    o.did.clear();
    o.ask(1, "start a");
    o.ends("a", End::Code(1), false);
    let t = o.ms;
    o.wait(10_000);
    assert_eq!(o.when("start a"), [t, t + 1000]);
}

/// What `services add` makes of its first word, and what it says about one it can't use.
#[test]
fn what_add_understands() {
    for (words, line, when) in [("at 03:30", "at = \"03:30\"", When::Day(210)), ("at sun 03:30", "at = \"sun 03:30\"", When::Week(0, 210)), ("At  Sun 03:30 ", "at = \"sun 03:30\"", When::Week(0, 210)), ("at sign-in", "at = \"sign-in\"", When::SignIn), ("every 6h", "every = \"6h\"", When::Every(21600)), ("every 1m", "every = \"1m\"", When::Every(60))] {
        assert_eq!(add::when(words), Ok(line.to_string()), "{words}");
        assert_eq!(with(Whose::Person, &[line]).unwrap().when, when);
    }
    let takes = "It takes \"at 03:30\", \"at sun 03:30\", \"at sign-in\" or \"every 6h\", with the quotes.";
    for words in ["", "at 25:00", "at 3:30", "every 30s", "every 0m", "every", "at", "daily", "at sun", "at 03:30 04:30", "at start", "every 6h x", "\u{202e}"] { let e = add::when(words).unwrap_err(); assert!(e.ends_with(takes) && !e.contains('\u{202e}'), "{words}: {e}"); }
    assert_eq!(add::when("at 25:00").unwrap_err(), format!("\"at 25:00\" can't be used. {takes}"));
    // What cron takes, where there is something that does the same.
    for (fields, same) in [("*/15 * * * *", "every 15m"), ("* * * * *", "every 1m"), ("0 * * * *", "every 1h"), ("0 */6 * * *", "every 6h"), ("30 3 * * *", "at 03:30"), ("5 23 * * *", "at 23:05"), ("30 3 * * 0", "at sun 03:30"), ("30 3 * * 7", "at sun 03:30"), ("0 12 * * Fri", "at fri 12:00")] {
        let near = if same.starts_with("every") { format!("The nearest is \"{same}\", counted from each start.") } else { format!("Write \"{same}\" instead.") };
        assert_eq!(add::when(fields), Err(format!("AXIOM doesn't take cron's fields. {near}")));
        assert!(add::when(same).is_ok_and(|l| with(Whose::Person, &[&l]).is_ok()), "{same}");
    }
    for fields in ["*/7 * * * *", "0 */5 * * *", "30 3 1 * *", "30 3 * 1 *", "30 3 * * 1-5", "1,2 3 * * *", "61 3 * * *", "30 24 * * *", "30 3 * * 8", "5 * * * *", "*/0 * * * *", "0 */0 * * *", "99999999999999999999 3 * * *"] { assert_eq!(add::when(fields), Err(format!("AXIOM doesn't take cron's fields. {takes}")), "{fields}"); }
}

/// Whatever a person has typed: the service gets exactly these words, or it is refused.
#[test]
fn what_add_writes_can_be_read() {
    let mut dice = Dice(0x5e12);
    let pieces = ["a", "b c", "\"", "\\", "\\\\\"", "'", " ", "", "]", ",", "#", "=", "[", "ä", "漢", "\n", "\r", "\t", "\0", "\u{202e}", "\u{200b}", "7", "$HOME", "-x"];
    let (mut good, mut bad) = (0, 0);
    for _ in 0..20_000 {
        let mut run = vec!["/bin/x".to_string()];
        for _ in 0..dice.below(6) { run.push((0..dice.below(5)).map(|_| pieces[dice.below(if dice.0 % 3 == 0 { 24 } else { 15 })]).collect()); }
        if dice.below(50) == 0 { run.push("long ".repeat(dice.below(20_000))); }
        let odd = run.iter().any(|w| w.contains(['\n', '\r', '\t', '\0', '\u{202e}', '\u{200b}']));
        match add::text("x", "every = \"1h\"", &run) {
            Ok(t) => {
                assert!(!odd, "{run:?}");
                let s = read::read(&File { whose: Whose::Person, folder: "/f", name: "x.service", text: t.as_bytes() }).unwrap();
                // Once, as cron would: what a script ends with often means nothing.
                assert_eq!((&s.run, s.when, s.user, s.again), (&run, When::Every(3600), "person".into(), Again::Never));
                assert!(s.says.chars().count() <= 80 && s.says.starts_with("/bin/x"));
                good += 1;
            }
            Err(e) => { assert!(odd && e == "The command has a line end or a letter in it that can't be shown, so it can't be used." || e.contains("longer than 64 KB"), "{e} {run:?}"); bad += 1; }
        }
    }
    assert!(good > 5000 && bad > 1000, "{good} {bad}");
}

#[test]
fn names_that_are_taken() {
    let mut there = BTreeSet::new();
    let mut new = |program: &str| { let n = add::name(program, |n| there.contains(n)); assert!(named(&n), "{n}"); there.insert(n.clone()); n };
    assert_eq!(["/home/Backup.sh", "/home/backup", "/x/BACKUP.PY"].map(&mut new), ["backup", "backup-2", "backup-3"]);
    assert_eq!(["/home/my backup_now!.sh", "/home/漢字", "/home/.sh", "/home/---", "/home/a.tar.gz"].map(&mut new), ["my-backup-now", "job", "sh", "job-2", "a-tar"]);
    let long = "/home/".to_string() + &"x".repeat(40);
    assert_eq!([&long[..], &long].map(&mut new), ["x".repeat(32), "x".repeat(30) + "-2"]);
    // The hyphen that would come before the number falls away.
    let odd = "/".to_string() + &"y".repeat(29) + "-zzzz";
    assert_eq!([&odd[..], &odd].map(&mut new), ["y".repeat(29) + "-zz", "y".repeat(29) + "-2"]);
    for _ in 0..300 { new(&long); }
}

fn axioms(name: &str, lines: &[&str]) -> Service { named_so(name, Whose::Axiom, lines) }
fn theirs(name: &str, lines: &[&str]) -> Service { named_so(name, Whose::Person, lines) }

#[test]
fn a_job_runs_at_its_time() {
    let mut o = World::new(vec![own("nightly", &["at = \"03:30\""]), own("weekly", &["at = \"thu 12:00\""]), own("often", &["every = \"12h\""]), own("off", &["every = \"1h\"", "on = \"no\""])]);
    // Only what has never run and has no time of the day runs now.
    assert_eq!(o.took(&["start"]), Vec::<String>::new());
    assert_eq!([o.next("nightly"), o.next("weekly"), o.next("often"), o.next("off")], [Some("2026-12-29 03:30".into()), Some("2026-12-31 12:00".into()), Some(MONDAY.into()), None]);
    assert_eq!((o.state("nightly"), o.state("off")), (State::Waiting, State::Off));
    o.until("2027-01-04 10:00", 90_000, End::Code(0));
    assert_eq!(o.starts("nightly"), ["2026-12-29", "2026-12-30", "2026-12-31", "2027-01-01", "2027-01-02", "2027-01-03", "2027-01-04"].map(|d| format!("{d} 03:30")));
    assert_eq!(o.starts("weekly"), ["2026-12-31 12:00"]);
    let often = o.starts("often");
    assert!(often.len() == 15 && often.iter().all(|t| t.ends_with(" 10:00") || t.ends_with(" 22:00")), "{often:?}");
    assert!(o.starts("off").is_empty() && o.took(&["log nightly: s", "log nightly: e"])[..2] == ["log nightly: started", "log nightly: ended with 0"]);
    // It sleeps for a minute at most, so that a clock that jumps is noticed; without a job as long as it likes.
    let now = o.now();
    assert_eq!(o.w.next(now), Some(now.ms + 60_000));
    assert_eq!(World::new(vec![own("a", &[])]).w.next(now), None);
    // Nothing begins any more once AXIOM turns off.
    let mut o = World::new(vec![own("a", &["every = \"1m\""])]);
    o.wait(0);
    assert_eq!(o.took(&["start"]), ["start a"]);
    o.leaves();
    o.wait(200_000);
    assert!(o.gone && o.took(&["start"]).is_empty());
}

#[test]
fn a_missed_job_is_made_up_for() {
    let jobs = || vec![own("run", &["at = \"03:30\""]), own("skip", &["at = \"03:30\"", "missed = \"skip\""]), own("often", &["every = \"6h\""])];
    let mut o = World::new(jobs());
    o.until("2026-12-28 22:00", 1000, End::Code(0));
    // Four nights off: once, not four times.
    let mut o = o.later("2027-01-01 09:00");
    o.until("2027-01-01 09:20", 1000, End::Code(0));
    assert_eq!((o.starts("run"), o.starts("skip"), o.starts("often")), (vec!["2027-01-01 09:00".to_string()], vec![], vec!["2027-01-01 09:00".to_string()]));
    assert_eq!((o.next("run"), o.next("skip")), (Some("2027-01-02 03:30".into()), Some("2027-01-02 03:30".into())));
    // On again the same day: it had its turn.
    let mut o = o.later("2027-01-01 12:00");
    o.until("2027-01-02 04:00", 1000, End::Code(0));
    assert_eq!((o.starts("run"), o.starts("skip")), (vec!["2027-01-02 03:30".to_string()], vec!["2027-01-02 03:30".to_string()]));
    // Cut off in the middle of a run, by the power or because the watcher itself ended: that was its run.
    let mut o = World::new(jobs());
    o.until("2026-12-29 03:30", 1000, End::Code(0));
    o.wait(1000);
    assert!(o.main.len() == 2, "{:?}", o.did);
    let mut o = o.later("2026-12-29 03:31");
    o.until("2026-12-29 09:00", 1000, End::Code(0));
    assert!(o.starts("run").is_empty() && o.starts("skip").is_empty(), "{:?}", o.did);
    // Off on purpose for a week: nothing was missed. The next night is the first.
    let mut o = World::new(jobs());
    o.ask(1, "off run");
    let mut o = o.later("2027-01-05 09:00");
    o.did.clear();
    o.ask(1, "on run");
    assert_eq!(o.took(&["answer", "start run"]), ["answer 1 ok run runs next at 2027-01-06 03:30."]);
}

#[test]
fn a_job_that_fails() {
    // Six tries, however long each takes, and the next night six more.
    for takes in [1000, 600_000] {
        let mut o = World::new(vec![axioms("backup", &["at = \"03:30\""])]);
        o.until("2026-12-29 12:00", takes, End::Code(1));
        assert_eq!((o.starts("backup").len(), o.state("backup"), o.next("backup")), (6, State::GivenUp, Some("2026-12-30 03:30".into())), "{takes}");
        // What counts is when the run began, not its tries.
        let t = at("2026-12-29 03:30");
        assert!(o.w.state(false).starts_with(&format!("backup - {} {t} ", at(MONDAY))) && o.w.state(false).ends_with(" given-up 03:30\n"), "{}", o.w.state(false));
        // One window, however many nights it fails; and one again after it had worked.
        assert_eq!(o.took(&["notice"]), ["notice Backup failed: Backup failed 6 times in a row. AXIOM tries again at its next time. No copies are made."]);
        o.until("2026-12-31 12:00", takes, End::Code(1));
        assert_eq!((o.starts("backup").len(), o.took(&["notice"]).len()), (12, 0));
        // Also when AXIOM was off in between.
        let mut o = o.later("2027-01-01 03:00");
        assert_eq!(o.state("backup"), State::GivenUp);
        o.until("2027-01-01 04:50", takes, End::Code(1));
        assert_eq!((o.starts("backup").len(), o.took(&["notice"]).len()), (6, 0));
        o.until("2027-01-02 02:00", takes, End::Code(0));
        o.until("2027-01-02 12:00", takes, End::Code(0));
        assert_eq!((o.starts("backup").len(), o.state("backup")), (1, State::Waiting));
        o.until("2027-01-03 12:00", takes, End::Code(1));
        assert_eq!(o.took(&["notice"]).len(), 1);
    }
    // A person's own has none until 57.
    let mut o = World::new(vec![own("a", &["every = \"1h\""])]);
    o.until("2026-12-28 10:30", 1000, End::Code(1));
    assert!(o.starts("a").len() == 6 && o.took(&["notice"]).is_empty());
    // A program that isn't there: tried six times, and then not before the next time.
    let mut o = World::with(vec![], vec![], "");
    o.bad.insert("a".into());
    o.files.0 = vec![own("a", &["every = \"1h\""])];
    o.ask(1, "again a");
    o.wait(3_599_000);
    assert_eq!((o.when("cannot a"), o.state("a")), (vec![0, 1000, 3000, 7000, 15_000, 31_000], State::GivenUp));
    o.wait(3_600_000);
    assert_eq!(o.when("cannot a").len(), 12);
    assert!(o.w.state(false).contains(" given-up every-3600\n"), "{}", o.w.state(false));
    // `never`: one try is all.
    let mut o = World::new(vec![own("a", &["every = \"1h\"", "again = \"never\""])]);
    o.until("2026-12-28 10:59", 1000, End::Code(1));
    assert_eq!((o.starts("a").len(), o.state("a")), (1, State::Waiting));
}

const LEFT_OUT: &str = "log a: Its time came while it was still running, so that one is left out.";
#[test]
fn a_time_during_a_run() {
    let mut o = World::new(vec![own("a", &["every = \"15m\""])]);
    o.wait(50 * 60_000);
    // Three of its times came. The log says it once.
    assert_eq!((o.starts("a").len(), o.took(&["log a: Its"])), (1, vec![LEFT_OUT.to_string()]));
    assert_eq!(o.next("a"), Some("2026-12-28 11:00".into()));
    o.ends("a", End::Code(0), false);
    o.wait(9 * 60_000);
    assert!(o.took(&["start"]).is_empty());
    o.wait(2 * 60_000);
    assert_eq!(o.took(&["start", "log a: Its"]), ["start a"]);
    // The next run says it again.
    o.wait(20 * 60_000);
    assert_eq!(o.took(&["log a: Its"]), [LEFT_OUT]);
    // A time that comes between two tries begins a new run, but they are counted on. Otherwise a short job that always fails would never be given up.
    let mut o = World::new(vec![own("a", &["every = \"1m\""])]);
    o.wait(0);
    for _ in 0..5 { while o.main.is_empty() { o.wait(500); } o.wait(6000); o.ends("a", End::Code(1), false); }
    o.did.clear();
    let t = o.ms;
    // 45 seconds in, and 16 to wait until the sixth try: the minute is there before that.
    assert_eq!(t, 45_000);
    o.wait(15_000);
    assert_eq!(o.when("start a"), [60_000]);
    o.ends("a", End::Code(1), false);
    assert_eq!(o.state("a"), State::GivenUp);
    o.wait(60_000);
    assert_eq!(o.when("start a"), [60_000, 120_000]);
    let mut o = World::new(vec![axioms("a", &["every = \"1m\""])]);
    o.until("2026-12-28 10:20", 20_000, End::Code(1));
    assert!(o.when("log a: given up until its next time: it failed 6 times in a row").len() > 3 && o.took(&["notice"]).len() == 1);
}

/// Whoever deletes a job's file, or changes what it does, needn't tell anybody: the folders are read before it begins.
#[test]
fn a_job_begins_with_what_its_file_says() {
    let mut o = World::new(vec![own("wipe", &["at = \"03:30\""]), own("copy", &["at = \"03:30\""]), own("moved", &["at = \"03:30\""]), own("off", &["at = \"03:30\""])]);
    o.files.0 = vec![own("copy", &["at = \"03:30\"", "after = [\"nobody\"]"]), own("moved", &["at = \"05:00\""]), own("off", &["at = \"03:30\"", "on = \"no\""])];
    o.until("2026-12-29 04:00", 1000, End::Code(0));
    assert_eq!(o.took(&["start"]), ["start copy"]);
    assert_eq!(o.w.service(o.i("copy")).after, ["nobody"]);
    o.until("2026-12-29 06:00", 1000, End::Code(0));
    assert_eq!(o.starts("moved"), ["2026-12-29 05:00"]);
}

/// What was off on purpose has missed nothing, whichever way it was turned off.
#[test]
fn turned_on_in_its_file() {
    let job = |on: &str| vec![own("n", &["at = \"03:30\"", on])];
    for how in ["file", "gone", "restart", "gone, restart", "gone while off, restart"] {
        let gone = how.starts_with("gone");
        let mut o = World::new(if gone { job("on = \"yes\"") } else { job("on = \"no\"") });
        if gone { o.files.0.clear(); }
        if how == "gone while off, restart" { o = o.later("2026-12-28 12:00"); } else if gone { o.ask(1, "again n"); }
        o.until("2026-12-31 10:00", 1000, End::Code(0));
        o.files.0 = job("on = \"yes\"");
        let mut o = if how.ends_with("restart") { o.later("2026-12-31 10:00") } else { o };
        o.ask(1, "again n");
        assert_eq!(o.took(&["answer 1 ok"]), ["answer 1 ok n runs next at 2027-01-01 03:30."], "{how}");
        o.until("2027-01-01 03:00", 1000, End::Code(0));
        assert!(o.starts("n").is_empty(), "{how}");
    }
}

/// A mistake in a file is put right without a word to anybody, as any other change. What was missed meanwhile is made up for.
#[test]
fn a_mistake_put_right() {
    let job = vec![own("n", &["at = \"03:30\""])];
    let broken = vec![Refused { name: "n".into(), whose: Whose::Admin, folder: "/f".into(), why: "n.service isn't used".into() }];
    for from_the_start in [false, true] {
        let mut o = if from_the_start { World::with(vec![], broken.clone(), "") } else { World::new(job.clone()) };
        o.files = (vec![], broken.clone());
        o.until("2026-12-29 09:00", 1000, End::Code(0));
        assert!(o.when("start n").is_empty() && o.w.refused() == ["n.service isn't used"]);
        o.files = (job.clone(), vec![]);
        o.until("2026-12-29 09:10", 1000, End::Code(0));
        assert!(o.w.refused().is_empty());
        assert_eq!(o.starts("n").len(), !from_the_start as usize);
        o.until("2026-12-30 04:00", 1000, End::Code(0));
        assert_eq!(o.starts("n").last().unwrap(), "2026-12-30 03:30");
        // Nobody looks when there is nothing wrong.
        o.did.clear();
        o.until("2026-12-30 23:00", 1000, End::Code(0));
        assert!(o.took(&["read"]).is_empty());
    }
}

/// A job whose time has come may still wait for a service. `stop` ends that as well, and its next time stands.
#[test]
fn a_job_that_waits_can_be_stopped() {
    for when in ["at = \"03:30\"", "every = \"1d\""] {
        let mut o = World::from(at("2026-12-29 03:29"), vec![own("a", &["ready = \"says-so\"", "again = \"always\""]), own("n", &[when, "after = [\"a\"]"])], vec![], ["n - 1798000000 1798428600 1798428605 0 03:30", ""], "");
        o.wait(70_000);
        assert_eq!(o.state("n"), State::Waiting);
        o.did.clear();
        o.ask(1, "stop n");
        o.wait(10_000);
        o.says_ready("a");
        o.wait(60_000);
        assert_eq!(o.took(&["answer", "start n"]), ["answer 1 ok n has ended."], "{when}");
        assert!(o.next("n").unwrap().starts_with("2026-12-30 03:"), "{:?}", o.next("n"));
        // Nor does it run at the next start.
        let mut o = o.later("2026-12-29 09:00");
        o.wait(0);
        o.says_ready("a");
        o.wait(1000);
        assert!(o.when("start n").is_empty(), "{when}");
    }
}

/// The administrator puts in a service whose name a person has already. Nothing of the old one's belongs to the new one.
#[test]
fn a_name_changes_hands() {
    let mut o = World::new(vec![theirs("tidy", &["at = \"03:30\""]), theirs("run", &[])]);
    o.ask(1, "off tidy");
    o.files = (vec![own("tidy", &["at = \"05:00\""]), own("run", &[])], ["tidy", "run"].map(|n| Refused { name: n.into(), whose: Whose::Person, folder: "/f".into(), why: "there is already one".into() }).into());
    o.did.clear();
    o.ask(1, "again tidy");
    assert_eq!(o.took(&["answer", "signal", "start"]), ["signal 15 run", "start run", "answer 1 ok tidy runs next at 2026-12-29 05:00."]);
    assert!(o.w.state(true).contains("tidy off ") && o.w.state(false).contains("tidy - ") && o.w.state(false).contains("run - "), "{}", o.w.state(false));
    // `stop` reaches the one that has the name now.
    let new = o.w.rows().iter().filter(|r| r.name == "run").map(|r| (r.i, r.whose)).collect::<Vec<_>>();
    assert_eq!(new.iter().map(|n| n.1).collect::<Vec<_>>(), [Whose::Person, Whose::Admin]);
    o.ask(1, "stop run");
    assert_eq!(o.w.rows().iter().find(|r| r.i == new[1].0).unwrap().state, State::On);
    assert_eq!(o.w.service(new[1].0).whose, Whose::Admin);
    assert!(o.did.last().unwrap().1.starts_with("signal 15"));
}

#[test]
fn a_job_and_the_commands() {
    let one = |lines: &[&str]| { let mut o = World::new(vec![own("n", lines)]); o.did.clear(); o };
    let night = &["at = \"03:30\""][..];
    let next = "answer 1 ok n runs next at 2026-12-29 03:30.";
    let all = ["answer", "start", "signal"];
    let mut o = one(night);
    // Not running: only `start` runs it.
    for (line, answer) in [("on n", next), ("again n", next), ("stop n", "answer 1 ok n isn't running. To leave out its times, type \"services off n\"."), ("off n", "answer 1 ok n is off."), ("again n", "answer 1 ok n is off."), ("off n", "answer 1 ok n is off."), ("on n", next)] {
        o.ask(1, line);
        assert_eq!(o.took(&all), [answer], "{line}");
    }
    o.ask(1, "start n");
    assert_eq!(o.took(&all), ["start n", "answer 1 ok n runs."]);
    o.ask(1, "start n");
    o.ask(1, "on n");
    assert_eq!(o.took(&all), ["answer 1 ok n runs already.", next]);
    o.ask(1, "again n");
    assert_eq!(o.took(&all), ["signal 15 n"]);
    o.ends("n", End::Signal(15), false);
    assert_eq!(o.took(&all), ["start n", "answer 1 ok n runs."]);
    // `stop` ends this run and its tries, and the next time stands.
    o.ends("n", End::Code(1), false);
    o.did.clear();
    o.ask(1, "stop n");
    assert_eq!((o.took(&all), o.state("n"), o.next("n")), (vec!["answer 1 ok n has ended.".to_string()], State::Waiting, Some("2026-12-29 03:30".into())));
    o.wait(100_000);
    assert!(o.took(&["start"]).is_empty());
    // Off while it runs: it ends, and its times don't count.
    o.ask(1, "start n");
    o.did.clear();
    o.ask(1, "off n");
    o.ends("n", End::Signal(15), false);
    assert_eq!((o.took(&all), o.state("n"), o.next("n")), (vec!["signal 15 n".to_string(), "answer 1 ok n has ended.".into()], State::Off, None));
    // One that is off can be run by hand, once.
    o.ask(1, "start n");
    o.ends("n", End::Code(0), false);
    o.until("2026-12-31 10:00", 1000, End::Code(0));
    assert_eq!((o.starts("n").len(), o.state("n")), (1, State::Off));
    // By hand counts as its last start: an hour from then, not from before.
    let mut o = one(&["every = \"1h\""]);
    o.until("2026-12-28 10:40", 1000, End::Code(0));
    o.ask(1, "start n");
    o.ends("n", End::Code(0), false);
    assert_eq!(o.next("n"), Some("2026-12-28 11:40".into()));
    // Turned on when its time has passed.
    o.ask(1, "off n");
    o.until("2026-12-28 15:00", 1000, End::Code(0));
    o.did.clear();
    o.ask(1, "on n");
    o.wait(0);
    assert_eq!(o.took(&all), ["answer 1 ok n runs now.", "start n"]);
    // Given up it stays until the next run begins, also when somebody stops what isn't there.
    let mut o = one(night);
    o.until("2026-12-29 04:00", 1000, End::Code(1));
    o.ask(1, "stop n");
    assert_eq!(o.state("n"), State::GivenUp);
    o.until("2026-12-30 03:30", 1000, End::Code(1));
    o.wait(0);
    assert_eq!(o.state("n"), State::On);
}

#[test]
fn a_new_time_counts_at_once() {
    // Idle: neither at the old time, nor now because the new one was missed today.
    let mut o = World::new(vec![own("n", &["at = \"03:30\""])]);
    o.files.0 = vec![own("n", &["at = \"09:00\""])];
    o.wait(1000);
    o.ask(1, "again n");
    assert_eq!(o.took(&["answer", "start"]), ["answer 1 ok n runs next at 2026-12-29 09:00."]);
    o.until("2026-12-29 12:00", 1000, End::Code(0));
    assert_eq!(o.starts("n"), ["2026-12-29 09:00"]);
    // Something else changed: `since` stays, so what was missed stays missed.
    let since = |o: &World| o.w.state(false).split(' ').nth(2).unwrap().parse::<i64>().unwrap();
    let old = since(&o);
    o.files.0 = vec![own("n", &["at = \"09:00\"", "missed = \"skip\""])];
    o.ask(1, "again n");
    assert_eq!(since(&o), old);
    // While it runs.
    let mut o = World::new(vec![own("n", &["at = \"03:30\""])]);
    o.ask(1, "start n");
    o.files.0 = vec![own("n", &["at = \"05:00\""])];
    o.ask(1, "on n");
    assert_eq!(o.took(&["answer 1 ok n runs n", "signal"]), ["answer 1 ok n runs next at 2026-12-29 05:00."]);
    o.ends("n", End::Code(0), false);
    o.did.clear();
    o.until("2026-12-29 12:00", 1000, End::Code(0));
    assert_eq!(o.starts("n"), ["2026-12-29 05:00"]);
    // While AXIOM was off.
    let mut o = World::new(vec![own("n", &["at = \"03:30\""])]);
    o.files.0 = vec![own("n", &["at = \"05:00\""])];
    let mut o = o.later("2026-12-29 09:00");
    o.until("2026-12-29 12:00", 1000, End::Code(0));
    assert!(o.starts("n").is_empty(), "{:?}", o.did);
    // One that always ran gets a time: it goes on, and once it has ended it waits. Between two tries it waits at once.
    for between in [false, true] {
        let mut o = World::new(vec![own("n", &["again = \"always\""])]);
        if between { o.ends("n", End::Code(0), false); }
        o.files.0 = vec![own("n", &["at = \"03:30\""])];
        o.ask(1, "on n");
        if !between { assert!(o.took(&["signal"]).is_empty()); o.ends("n", End::Code(0), false); }
        o.did.clear();
        o.until("2026-12-29 12:00", 1000, End::Code(0));
        assert_eq!(o.starts("n"), ["2026-12-29 03:30"], "{between}");
    }
    // And the other way round it starts at once, or when the run has ended.
    for running in [false, true] {
        let mut o = World::new(vec![own("n", &["at = \"03:30\""])]);
        if running { o.ask(1, "start n"); }
        o.did.clear();
        o.files.0 = vec![own("n", &[])];
        o.ask(1, "on n");
        if running { assert!(o.took(&["start", "signal"]).is_empty()); o.ends("n", End::Code(0), false); }
        assert_eq!((o.took(&["start"]), o.state("n"), o.next("n")), (vec!["start n".to_string()], State::On, None), "{running}");
    }
    // Its file is gone: it ends, and has no next time.
    let mut o = World::new(vec![own("n", &["every = \"1h\""]), own("b", &[])]);
    o.wait(0);
    o.files.0.remove(0);
    o.ends("n", End::Code(0), false);
    o.ask(1, "again b");
    o.did.clear();
    o.wait(9_000_000);
    assert!(o.starts("n").is_empty());
}

#[test]
fn a_job_holds_nobody_up() {
    let mut o = World::new(vec![own("job", &["every = \"1h\"", "ready = \"says-so\"", "socket = \"/run/job\""]), own("b", &["after = [\"job\"]"]), axioms("p", &["at = \"03:30\"", "socket = \"127.0.0.1:80\""])]);
    assert_eq!(o.took(&["open", "start"]), ["open p", "start b"]);
    o.wait(0);
    assert_eq!(o.took(&["open", "start"]), ["open job", "start job"]);
    // While it isn't ready yet, and between its tries.
    for step in 0..2 {
        o.ask(1, "again b");
        o.ends("b", End::Signal(15), false);
        assert_eq!(o.took(&["start"]), ["start b"], "{step}");
        if step == 0 { o.ends("job", End::Code(1), false); }
    }
    // Between runs nobody answers there.
    o.wait(1000);
    assert!(o.took(&["shut"]).is_empty());
    o.says_ready("job");
    o.ends("job", End::Code(0), false);
    assert_eq!(o.took(&["shut"]), ["shut job"]);
    // One that ran once at the start, when only the watcher begins again: nobody will answer.
    let once = || own("once", &["at = \"start\"", "socket = \"/run/once\""]);
    assert_eq!(World::from(at(MONDAY), vec![once()], vec![], ["", ""], "once\n").took(&["open", "start"]), Vec::<String>::new());
    assert_eq!(World::new(vec![once()]).took(&["open", "start"]), ["open once", "start once"]);
}

#[test]
fn a_clock_that_jumps() {
    // Before 2026 no clock was set: the day's times wait, and as soon as it is right they count, but nothing counts as missed.
    let mut o = World::from(at("2020-01-01 00:00"), vec![own("n", &["at = \"03:30\""])], vec![], ["", ""], "");
    o.wait(5 * 3_600_000);
    assert_eq!((o.starts("n").len(), o.next("n")), (0, None));
    o.clock = at("2026-12-28 10:00") - (o.ms / 1000) as i64;
    o.wait(60_000);
    assert_eq!((o.starts("n").len(), o.next("n")), (0, Some("2026-12-29 03:30".into())));
    // Forward over its time: a minute later at most it runs. Back by a day: it doesn't wait for a day more.
    let mut o = World::new(vec![own("n", &["at = \"03:30\""]), own("e", &["every = \"1h\""])]);
    o.until("2026-12-28 10:10", 1000, End::Code(0));
    o.did.clear();
    o.clock += 20 * 3600;
    o.wait(60_000);
    assert_eq!((o.when("start n").len(), o.when("start e").len()), (1, 1));
    for n in ["n", "e"] { o.ends(n, End::Code(0), false); }
    o.clock -= 5 * DAY;
    o.did.clear();
    o.wait(60_000);
    assert_eq!((o.when("start n").len(), o.when("start e").len(), o.next("n")), (0, 1, Some("2026-12-25 03:30".into())));
}

#[test]
fn what_is_remembered() {
    let all = || vec![own("a", &[]), own("b", &[]), own("c", &["on = \"no\""]), own("d", &["on = \"no\""])];
    let mut o = World::new(all());
    for l in ["off a", "on c"] { o.ask(1, l); }
    o.ends("a", End::Signal(15), false);
    o.wait(5000);
    o.ends("b", End::Code(4), false);
    let kept = o.w.state(false);
    let t = at("2026-12-28 10:00");
    assert_eq!(kept, format!("a off {t} {t} {t} signal-15 -\nb - {t} {t} {} 4 -\nc on {t} {t} - - -\nd - {t} - - - -\n", t + 5));
    let mut o = World::with(all(), vec![], &kept);
    assert_eq!(o.took(&["start"]), ["start b", "start c"]);
    // Whoever isn't there now, as in a safe start, is remembered all the same.
    let mut o = World::with(vec![own("b", &[])], vec![], &kept);
    assert_eq!(o.took(&["start"]), ["start b"]);
    assert!(o.w.state(false).contains(&format!("a off {t} {t} {t} signal-15 -\n")) && o.w.state(false).contains("c on "), "{}", o.w.state(false));
    // A damaged file: what makes no sense is left out, and the rest counts.
    let mut o = World::with(all(), vec![], "a off\n../x off 1 2 3 4 5\nb maybe 1 1 1 0 -\n\u{1b}\nc on 9 x - - -\nd on 1767300000 - - - -\nd off 1 1 1 1 1\n");
    assert_eq!(o.took(&["start"]), ["start a", "start b", "start d"]);
    assert!(!o.w.state(false).contains("../x"));
    // An `off` from before its file said that it stays on.
    let mut o = World::with(vec![named_so("keys", Whose::Axiom, &["stays-on = \"Without it nobody can sign in.\""])], vec![], "keys off 1767300000 - - - -\n");
    assert_eq!(o.took(&["start"]), ["start keys"]);
    // Only the watcher started again, not AXIOM: what runs once at the start has had its turn, and what runs all the time hasn't.
    let now = Now { ms: 0, clock: t };
    let (mut w, first) = Watch::new(vec![own("tidy", &["at = \"start\""]), own("late", &["at = \"start\""]), own("a", &[])], vec![], ["", ""], "tidy\na\n", vec![], now);
    assert_eq!(first.iter().filter(|d| matches!(d, Do::Start(_))).collect::<Vec<_>>(), [&Do::Start(1), &Do::Start(2)]);
    assert_eq!((w.rows()[0].state, w.asked(1, "start tidy", now)[0].clone()), (State::Ended, Do::Start(0)));
    // What a clock that was wrong left is put right.
    let mut o = World::with(vec![own("a", &[])], vec![], "a - 9999999999 9999999999 9999999999 0 -\n");
    assert_eq!(o.w.state(false), format!("a - {t} {t} - 0 -\n"));
    o.did.clear();
    // Of jobs also the time that was last seen, in one word.
    let jobs = || vec![own("a", &["every = \"6h\""]), own("b", &["at = \"03:30\""]), own("c", &["at = \"sun 03:30\""]), own("d", &["at = \"start\""])];
    let o = World::new(jobs());
    let words: Vec<String> = o.w.state(false).lines().map(|l| l.split(' ').next_back().unwrap().into()).collect();
    assert_eq!(words, ["every-21600", "03:30", "sun-03:30", "start"]);
    // A person's are kept apart, also those of one name: theirs can't turn off somebody else's.
    let both = || vec![axioms("keys", &[]), theirs("mine", &[])];
    let o = World::from(t, both(), vec![], ["", "keys off 1767300000 - - - -\nmine off 1767300000 - - 0 -\n"], "");
    assert_eq!((o.state("keys"), o.state("mine")), (State::On, State::Off));
    assert!(o.w.state(false).starts_with("keys - ") && !o.w.state(false).contains("mine"), "{}", o.w.state(false));
    assert_eq!(o.w.state(true), "keys off 1767300000 - - - -\nmine off 1767300000 - - 0 -\n");
    // However often it is damaged, it doesn't grow without end.
    let many: String = (0..5000).map(|n| format!("x{n} off 1767300000 - - - -\n")).collect();
    assert!(World::with(all(), vec![], &many).w.state(false).lines().count() <= 1100);
}

#[test]
fn the_folders_are_read_again() {
    let mut o = World::new(vec![own("a", &["socket = \"/run/a\""]), own("b", &[]), own("c", &[])]);
    o.did.clear();
    // `a` is changed, `b` is gone, `d` is new. What runs isn't touched, except for what has no file any more.
    let new = own("a", &["socket = \"/run/other\"", "ready = \"says-so\""]);
    o.files.0 = vec![new.clone(), own("c", &[]), own("d", &[])];
    o.ask(1, "on c");
    assert_eq!(o.took(&["read", "open", "shut", "signal", "start", "answer"]), ["read", "signal 15 b", "start d", "answer 1 ok c runs already."]);
    assert_eq!(o.w.service(o.i("a")).socket, Some(Socket::Path("/run/a".into())));
    o.ends("b", End::Signal(15), false);
    assert!(!o.w.rows().iter().any(|r| r.name == "b"));
    // The change counts from the next start.
    o.ask(1, "again a");
    o.did.clear();
    o.ends("a", End::Signal(15), false);
    assert_eq!(o.took(&["shut", "open", "start"]), ["shut a", "open a", "start a"]);
    assert_eq!(o.w.service(o.i("a")), &new);
    assert_eq!(o.state("a"), State::Waiting);
    // Who may use the socket is part of it, even when it stays where it is.
    let mut tight = new.clone();
    tight.mode = 0o600;
    let mut loose = new.clone();
    loose.mode = 0o666;
    for s in [loose, tight] {
        o.files.0 = vec![s, own("c", &[]), own("d", &[])];
        o.ask(1, "again a");
        o.did.clear();
        o.ends("a", End::Signal(15), false);
        assert_eq!(o.took(&["shut", "open", "start"]), ["shut a", "open a", "start a"]);
    }
    // A mistake in the file of one that runs: it goes on, and whoever asks hears about the mistake.
    let bad = |n: &str| Refused { name: n.into(), whose: Whose::Admin, folder: String::new(), why: format!("{n}.service isn't text.") };
    o.files = (vec![new, own("d", &[])], vec![bad("c")]);
    o.ask(1, "again c");
    assert_eq!(o.took(&["signal", "answer"]), ["answer 1 no c.service isn't text."]);
    assert_eq!(o.state("c"), State::On);
    // It comes back while the old one is still on its way out.
    o.files = (vec![own("c", &[])], vec![]);
    o.ask(1, "again c");
    o.files.0 = vec![own("c", &[]), own("d", &[])];
    o.ask(2, "again d");
    let i = o.i("d");
    o.did.clear();
    o.main.remove(&i);
    let now = o.now();
    let d = o.w.ended(i, End::Signal(15), now);
    o.act(d);
    o.empties(i);
    assert_eq!(o.took(&["start", "answer"]), ["start d", "answer 2 ok d runs."]);
}

#[test]
fn a_strange_service_does_no_harm() {
    let mut dice = Dice(0x5EED_0063);
    let extra = ["ready = \"says-so\"", "again = \"always\"", "again = \"never\"", "on = \"no\"", "at = \"start\"", "every = \"1m\"", "every = \"2m\"", "at = \"10:02\"", "after = [\"a\"]", "after = [\"b\", \"c\"]", "after = [\"d\"]", "files = 16"];
    let make = |dice: &mut Dice| -> Vec<Service> { ["a", "b", "c", "d"].iter().filter(|_| dice.below(8) > 0).collect::<Vec<_>>().into_iter().map(|n| { let mut l = vec![extra[dice.below(extra.len())]]; let s = format!("socket = \"/run/{n}\""); if dice.below(2) == 0 { l.push(&s); } own(n, &l) }).collect() };
    let mut steps = 0;
    while steps < 100_000 {
        let mut o = World::with(vec![], vec![], "");
        for n in ["a", "b", "c", "d"] { if dice.below(8) == 0 { o.bad.insert(n.into()); } }
        o.files.0 = make(&mut dice);
        o.ask(0, "again a");
        let mut leaving = false;
        for _ in 0..200 {
            steps += 1;
            let live: Vec<usize> = o.main.iter().copied().collect();
            let left: Vec<usize> = o.group.iter().copied().filter(|i| !o.main.contains(i)).collect();
            match dice.below(12) {
                0..=2 if !live.is_empty() => {
                    let i = live[dice.below(live.len())];
                    let how = match dice.below(4) { 0 => End::Code(0), 1 => End::Signal(9), _ => End::Code(1) };
                    o.main.remove(&i);
                    let now = o.now();
                    let d = o.w.ended(i, how, now);
                    // What was asked to go by signal 9 is gone before anybody looks.
                    o.act(d);
                }
                3 | 4 if !left.is_empty() => o.empties(left[dice.below(left.len())]),
                5 if !live.is_empty() => { let (i, now) = (live[dice.below(live.len())], o.now()); let d = o.w.ready(i, now); o.act(d); }
                6 => { let l = ["start", "stop", "again", "on", "off", "list", "x"][dice.below(7)]; let n = ["a", "b", "c", "d", "e", ""][dice.below(6)]; let who = dice.next(); o.ask(who, &format!("{l} {n}")); }
                7 => { o.files.0 = make(&mut dice); }
                10 if dice.below(10) == 0 => { o.clock += [-5 * DAY, -3000, 1, 3000, 90_000, 4 * DAY][dice.below(6)]; o.did.push((o.ms, "clock".into())); }
                8 if dice.below(20) == 0 => { o.leaves(); leaving = true; }
                // Things that never happen to one that isn't there.
                9 => { let (i, now) = (dice.below(9), o.now()); if !o.main.contains(&i) && !o.group.contains(&i) { let mut d = o.w.ready(i, now); d.extend(o.w.ended(i, End::Code(0), now)); d.extend(o.w.empty(i, now)); d.extend(o.w.started(i, now)); o.act(d); } }
                _ => { let n = [1, 1000, 20_000, 70_000][dice.below(4)]; o.wait(n); }
            }
            assert!(o.w.next(o.now()).is_none_or(|t| t + 1_000_000 > o.ms));
            if o.gone { break; }
        }
        if !leaving { o.leaves(); }
        // Whoever nobody asks about begins at most seven times in any minute: a run of six tries, and the first of the next.
        for n in ["a", "b", "c", "d"] {
            let all: Vec<u64> = o.did.iter().filter(|d| d.1 == format!("start {n}") || d.1 == format!("cannot {n}")).map(|d| d.0).collect();
            let asked: Vec<u64> = o.did.iter().filter(|d| d.1 == "other files" || d.1 == "clock" || d.1.starts_with("answer")).map(|d| d.0).collect();
            for w in all.windows(8) { assert!(w[7] - w[0] > 59_000 || asked.iter().any(|t| (w[0]..=w[7]).contains(t)), "{n}: {w:?}"); }
        }
        // Everybody gets signal 9 in the end, and then it is over.
        o.wait(20_000);
        assert!(o.gone, "it never left: {:?}", o.did.iter().rev().take(20).collect::<Vec<_>>());
    }
}

#[test]
fn a_log_is_cut_into_lines() {
    let mut l = Lines::default();
    assert_eq!(l.push(b"one\ntwo\r\nth"), ["one", "two"]);
    assert_eq!(l.push(b"ree\n\n\x1b[31mred\x07\tx\n"), ["three", "", "[31mred x"]);
    assert_eq!((l.push(b"rest"), l.rest(), l.rest()), (vec![], Some("rest".to_string()), None));
    // A line without an end is cut, never in the middle of a letter, and nothing is lost.
    let long = "\u{20ac}".repeat(10_001);
    let mut got = vec![];
    for b in long.as_bytes().chunks(777) { got.extend(l.push(b)); }
    got.extend(l.rest());
    assert!(got.len() == 8 && got.iter().all(|g| g.len() <= 4096) && got.concat() == long, "{:?}", got.iter().map(|g| g.len()).collect::<Vec<_>>());
    // Letters that nobody can see, and bytes that are none.
    assert_eq!(l.push(b"a\xff\xe2\x80\xaeb\n"), ["a\u{fffd}b"]);
    let mut dice = Dice(0x5EED_0A06);
    for _ in 0..20_000 {
        let b: Vec<u8> = (0..dice.below(300)).map(|_| match dice.below(5) { 0 => b'\n', 1 => 0xC3, 2 => 0x80, _ => dice.next() as u8 }).collect();
        for s in l.push(&b) { assert!(s.len() <= 3 * 4096 && !s.contains(|c: char| c.is_control())); }
    }
    // Where a line goes: a full log is put aside, and one that takes too much of the save disk gets nothing more.
    let mb = 1 << 20;
    assert_eq!(room(0, 0, 0, 100, 100 * mb), Room::Write);
    assert_eq!((room(mb - 100, 0, 0, 100, 100 * mb), room(mb - 99, 0, 0, 100, 100 * mb)), (Room::Write, Room::Turn));
    assert_eq!((room(0, 0, 0, 100, 800), room(0, 0, 0, 101, 800), room(0, 0, 0, 1, 0)), (Room::Write, Room::Drop, Room::Drop));
    assert_eq!((room(1000, mb, 0, 100, 8 * mb), room(1000, mb, 0, 100, 9 * mb)), (Room::Drop, Room::Write));
    // The others' logs count as well. When this one turns over, its old one goes and leaves its room.
    assert_eq!((room(0, 0, mb, 100, 8 * mb), room(0, 0, mb, 100, 9 * mb)), (Room::Drop, Room::Write));
    assert_eq!((room(mb, mb, 0, 100, 9 * mb), room(mb, mb, mb, 100, 9 * mb)), (Room::Turn, Room::Drop));
    assert_eq!(room(u64::MAX, u64::MAX, u64::MAX, u64::MAX, u64::MAX), Room::Drop);
}

/// Clocks here follow other rules from one moment to the next.
/// AXIOM was off when the zone changed. What had its time by the old clocks isn't due again by the new ones, and what was missed by clocks that stayed is.
#[test]
fn another_zone_at_the_next_start() {
    let next = |o: &World| ["night", "week"].map(|n| o.w.rows().iter().find(|r| r.name == n).unwrap().next.map(shown));
    for (rule, first) in [("XXX7:30", ["2026-12-29 11:00", "2027-01-04 11:00"]), (KOLKATA, ["2026-12-29 22:00", "2027-01-03 22:00"])] {
        let first = first.map(|t| Some(t.to_string()));
        let all = vec![own("night", &["at = \"03:30\""]), own("week", &["at = \"mon 03:30\""])];
        let o = World::there(at("2026-12-28 02:00"), all, vec![], ["", ""], "", made("UTC0")).later_in("2026-12-28 23:00", rule);
        assert_eq!(next(&o), first, "{rule}");
        // It counts from this start, also when AXIOM is off again before then.
        let o = o.later_in("2026-12-28 23:30", rule);
        assert_eq!(next(&o), first);
        let o = o.later_in("2027-01-05 00:00", rule);
        assert_eq!(next(&o), [(); 2].map(|_| Some("2027-01-05 00:00".into())), "{rule}: what was missed is due at once");
    }
}
#[test]
fn another_zone_plans_all_anew() {
    let mut o = World::new(vec![own("night", &["at = \"03:30\""]), own("week", &["at = \"sun 03:30\""]), own("often", &["every = \"12h\""]), own("a", &[])]);
    let due = |o: &World| ["night", "week", "often"].map(|n| o.w.rows().iter().find(|r| r.name == n).unwrap().next.map(shown));
    let often = due(&o)[2].clone();
    assert_eq!(due(&o), [Some("2026-12-29 03:30".into()), Some("2027-01-03 03:30".into()), often.clone()]);
    o.did.clear();
    let move_to = |o: &mut World, rule: &str| { let now = o.now(); let d = o.w.moved(made(rule), now); o.act(d); };
    // Half past three there is ten at night here, so it hasn't been yet.
    move_to(&mut o, KOLKATA);
    assert_eq!(due(&o), [Some("2026-12-28 22:00".into()), Some("2027-01-02 22:00".into()), often]);
    assert!(!o.took(&["remember"]).is_empty(), "a new start of the watcher would count from the old time");
    // Two hours later. Where half past three was an hour ago, that time wasn't missed.
    o.until("2026-12-28 12:00", 1, End::Code(0));
    move_to(&mut o, "XXX7:30");
    assert_eq!(due(&o)[..2], [Some("2026-12-29 11:00".into()), Some("2027-01-03 11:00".into())]);
    // The same again changes nothing.
    o.did.clear();
    move_to(&mut o, "XXX7:30");
    assert!(o.did.is_empty(), "{:?}", o.did);
    // What it answers is by the clocks there.
    o.ask(1, "on night");
    assert_eq!(o.took(&["answer"]), ["answer 1 ok night runs next at 2026-12-29 03:30."]);
}
