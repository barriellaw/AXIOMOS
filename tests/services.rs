//! Reads service files, puts them in order and works out when a job is due, with the code of `/axiom/services`. No virtual
//! computer is needed. Time zones are compared with this computer's `zdump`.
use std::{fs, path::{Path, PathBuf}, process::Command};

#[path = "../system/zone.rs"]
#[allow(dead_code)]
mod zone;
#[path = "../system/userland/src/bin/services/read.rs"]
#[allow(dead_code)]
mod read;
mod common;
use common::skip;
use read::*;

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
        (Admin, &[r#"memory = "1024 GB""#, "files = 65536"], |s| { s.memory = 1 << 40; s.files = 65536; }),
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
        (Admin, "files", &["15", "65537", "\"256\"", "99999999999999999999999"], "It takes a number from 16 to 65536, without quotes."),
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
            Ok(s) => { read_well += 1; assert!(s.name == "backup" && s.run[0].starts_with('/') && (16..=65536).contains(&s.files)); }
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
