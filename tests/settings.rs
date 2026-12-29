//! The text of the settings file, the names of time zones, and what the clock says. No virtual computer is needed: the kernel and this test use the
//! same file.
extern crate alloc;
#[path = "../system/kernel/src/settings/text.rs"]
mod text;
use text::*;

fn all(t: &[u8]) -> [Option<&str>; 3] { let c = read(t); [c.zone, c.keys, c.clock] }
#[test]
fn a_setting_is_a_line() {
    assert_eq!(all(b"zone Europe/Lisbon\nkeys pt\nclock 24\n"), [Some("Europe/Lisbon"), Some("pt"), Some("24")]);
    assert_eq!(all(b""), [None; 3]);
    // Spaces, tabs, a line end from Windows, an empty line, a remark, no line end at the end, and what nobody knows.
    assert_eq!(all(b"\r\n  zone\t  Asia/Tokyo  \r\n\n# keys de\n#clock 12\nkey Win+E files\nclock  12"), [Some("Asia/Tokyo"), None, Some("12")]);
    // The last one counts, and a key without a value is a value that isn't valid, not none.
    assert_eq!(all(b"zone A\nzone B\nclock\n"), [Some("B"), None, Some("")]);
    assert_eq!(all(b"zones A\nZone B\nzoneC\nclock 12 24\n"), [None, None, Some("12 24")]);
    // A line that isn't text spoils only itself.
    assert_eq!(all(b"zone \xFF\nkeys de\n\xFF\nclock 12\n"), [None, Some("de"), Some("12")]);
    assert_eq!([twelve("12"), twelve("24"), twelve(""), twelve("12 24"), twelve("am")], [Some(true), Some(false), None, None, None]);
}
#[test]
fn names_of_zones() {
    for n in ["UTC", "Europe/Lisbon", "America/Argentina/Buenos_Aires", "Etc/GMT+5", "Etc/GMT-14", "NZ-CHAT", &"a".repeat(64)] { assert!(named(n), "{n}"); }
    for n in ["", "/", "/etc/passwd", "Europe/", "/Europe", "Europe//Lisbon", ".", "..", "../UTC", "Europe/../UTC", "Europe/.", "a b", "a\nb", "a\0", "é", "Europe\\Lisbon", &"a".repeat(65)] { assert!(!named(n), "{n:?}"); }
    for n in ["UTC", "Etc/UTC", "UCT", "Etc/UCT", "Universal", "Etc/Universal", "Zulu", "Etc/Zulu"] { assert!(is_utc(n), "{n}"); }
    // The same time as UTC, for now, but a place of its own.
    for n in ["", "Europe/London", "GMT", "Africa/Abidjan", "utc"] { assert!(!is_utc(n), "{n}"); }
}
#[test]
fn what_the_clock_says() {
    let at = |h: i64, m: i64| h * 3600 + m * 60 + 59;
    for (h, m, day, half) in [(0, 0, "00:00", "12:00 AM"), (0, 5, "00:05", "12:05 AM"), (11, 59, "11:59", "11:59 AM"), (12, 0, "12:00", "12:00 PM"), (12, 59, "12:59", "12:59 PM"), (13, 0, "13:00", "1:00 PM"), (23, 59, "23:59", "11:59 PM")] {
        for days in [0, 20_000 * 86_400, -86_400] {
            let t = at(h, m) + days;
            assert_eq!((clock(t, false, false), clock(t, true, false)), (day.to_string(), half.to_string()));
            assert_eq!((clock(t, false, true), clock(t, true, true)), (format!("{day} UTC"), format!("{half} UTC")));
        }
    }
    for t in [i64::MIN, i64::MAX] { clock(t, true, true); }
}
/// The file may be anybody's.
#[test]
fn nonsense_does_no_harm() {
    let mut n = 0x9E37_79B9_7F4A_7C15u64;
    let mut below = |m: usize| { n ^= n << 13; n ^= n >> 7; n ^= n << 17; (n >> 11) as usize % m };
    for _ in 0..50_000 {
        let t: Vec<u8> = (0..below(40)).flat_map(|_| [&b"zone"[..], b"clock", b"keys", b" ", b"\t", b"\n", b"\r", b"#", b"/", b"..", b"12", b"\0", b"\xFF", b"\xC3", "é".as_bytes(), b"UTC"][below(16)].to_vec()).collect();
        let c = read(&t);
        for v in [c.zone, c.keys, c.clock].into_iter().flatten() { assert!(v.trim() == v && !v.contains('\n')); twelve(v); if named(v) { assert!(!v.contains("..") && !v.starts_with('/')); } }
    }
    let long = [b"zone ".to_vec(), vec![b'a'; 1 << 16]].concat();
    assert!(!named(read(&long).zone.unwrap()));
}

// ---- what the window writes, and the places it lists ----
#[test]
fn one_line_changes_and_nothing_else() {
    let new = |t: &[u8], k: &str, v: &str| change(t, k, v);
    // What nobody knows, remarks, line ends from Windows, odd spaces and bytes that aren't text stay where they are.
    let t = b"# mine\r\nkey Win+E  files\r\n  zone\t Asia/Tokyo \r\n\xFF\xFE\n\n# keys de\ngame.a.limit 60\nclock 12";
    assert_eq!(new(t, "zone", "Europe/Oslo"), b"# mine\r\nkey Win+E  files\r\nzone Europe/Oslo\r\n\xFF\xFE\n\n# keys de\ngame.a.limit 60\nclock 12");
    assert_eq!(new(t, "clock", "24"), b"# mine\r\nkey Win+E  files\r\n  zone\t Asia/Tokyo \r\n\xFF\xFE\n\n# keys de\ngame.a.limit 60\nclock 24");
    // One that isn't there comes last, and not onto the end of another line.
    assert_eq!(new(t, "keys", "fr"), [&t[..], b"\nkeys fr\n"].concat());
    assert_eq!([new(b"", "keys", "fr"), new(b"clock 12\n", "keys", "fr"), new(b"\n", "keys", "fr")], [&b"keys fr\n"[..], b"clock 12\nkeys fr\n", b"\nkeys fr\n"]);
    // Of two the last one counts, so that one changes. A key without a value is one too.
    assert_eq!(new(b"keys de\nkeys uk\nclock 12\n", "keys", "fr"), b"keys de\nkeys fr\nclock 12\n");
    assert_eq!([new(b"keys\n", "keys", "fr"), new(b"keyss de\nkeys", "keys", "fr"), new(b"keys \xFF\n", "keys", "fr")], [&b"keys fr\n"[..], b"keyss de\nkeys fr", b"keys \xFF\nkeys fr\n"]);
    // What it says already stays as somebody wrote it.
    assert_eq!(new(b"  keys   fr \r\nclock 12", "keys", "fr"), b"  keys   fr \r\nclock 12");
}
#[test]
fn whatever_is_in_the_file_the_choice_counts() {
    let mut n = 0x2545_F491_4F6C_DD1Du64;
    let mut below = |m: usize| { n ^= n << 13; n ^= n >> 7; n ^= n << 17; (n >> 11) as usize % m };
    for _ in 0..50_000 {
        let t: Vec<u8> = (0..below(40)).flat_map(|_| [&b"zone"[..], b"clock", b"keys", b" ", b"\t", b"\n", b"\r", b"#", b"/", b"..", b"12", b"\0", b"\xFF", b"\xC3", "\u{2003}".as_bytes(), b"UTC"][below(16)].to_vec()).collect();
        let (k, v) = [("zone", "Europe/Oslo"), ("keys", "fr"), ("clock", "24")][below(3)];
        let c = change(&t, k, v);
        let (was, is) = (all(&t), all(&c));
        for (i, key) in ["zone", "keys", "clock"].iter().enumerate() { assert_eq!(is[i], if *key == k { Some(v) } else { was[i] }, "{:?} {k}", String::from_utf8_lossy(&t)); }
        assert_eq!(change(&c, k, v), c);
        // All other lines are there, in their order.
        let lines = |b: &[u8]| b.split(|b| *b == b'\n').map(|l| l.to_vec()).collect::<Vec<_>>();
        let (a, b) = (lines(&t), lines(&c));
        assert!(b.len() - a.len() <= 2 && a.iter().zip(&b).filter(|(a, b)| a != b).count() <= 1, "{:?}", String::from_utf8_lossy(&t));
    }
}
#[test]
fn places_have_a_country() {
    let (tab, names) = (std::fs::read("/usr/share/zoneinfo/zone.tab").unwrap(), std::fs::read("/usr/share/zoneinfo/iso3166.tab").unwrap());
    let p = places(&tab, &names);
    assert_eq!(p.len(), tab.split(|b| *b == b'\n').filter(|l| !l.is_empty() && l[0] != b'#').count());
    assert!(p.len() > 400 && p.is_sorted_by(|a, b| a.0 < b.0));
    for (z, c) in &p { assert!(named(z) && std::fs::read(format!("/usr/share/zoneinfo/{z}")).unwrap().starts_with(b"TZif") && c.len() > 2, "{z} {c}"); }
    // Cities that share their time with another since 1970 are looked for all the same.
    for (z, c) in [("Europe/Oslo", "Norway"), ("Europe/Amsterdam", "Netherlands"), ("Europe/Stockholm", "Sweden"), ("Europe/Copenhagen", "Denmark"), ("America/Argentina/Buenos_Aires", "Argentina"), ("Africa/Abidjan", "Côte d’Ivoire")] { assert!(p.contains(&(z.into(), c.into())), "{z}"); }
}
#[test]
fn a_damaged_list_of_places_does_no_harm() {
    let is = |t: &str, n: &str| places(t.as_bytes(), n.as_bytes()).into_iter().map(|(a, b)| format!("{a}={b}")).collect::<Vec<_>>().join(" ");
    assert_eq!(is("#a\tb\tc/d\nNO\t+1\tEurope/Oslo\nXX\t\tEurope/Atlantis\tsaid to be there\r\n", "# x\nNO\tNorway\n"), "Europe/Atlantis=XX Europe/Oslo=Norway");
    // No region, a way out, too few parts, one country or none in its place, and one name twice.
    assert_eq!(is("NO\t+1\tOslo\nNO\t+1\t../../etc/passwd\nNO\tEurope/Oslo\nnorway\t1\tEurope/A\n\t\tEurope/B\nNO\t1\tEurope/C\nSE\t1\tEurope/C\nNO\t1\t/Europe\n", ""), "Europe/C=NO");
    // A name with something in it that isn't a letter is no name.
    assert_eq!(is("NO\t+1\tEurope/Oslo\n", "NO\tNor\u{1b}[2Jway\n"), "Europe/Oslo=NO");
    assert_eq!(is("NO\t+1\tEurope/Oslo\n", &format!("NO\t{}\n", "a".repeat(65))), "Europe/Oslo=NO");
    assert_eq!([places(b"", b""), places(b"\n\t\n\xFF\t\t\xFF\n", b"\t")], [vec![], vec![]]);
    let many: String = (0..100_000).map(|i| format!("NO\t\tA/{i}\n")).collect();
    assert_eq!(places(many.as_bytes(), many.as_bytes()).len(), 1000);
    let mut n = 0x9E37_79B9_7F4A_7C15u64;
    let mut below = |m: usize| { n ^= n << 13; n ^= n >> 7; n ^= n << 17; (n >> 11) as usize % m };
    for _ in 0..50_000 {
        let mut t = || (0..below(40)).flat_map(|_| [&b"NO"[..], b"SE", b"\t", b"\t", b"\t", b"\n", b"\n", b"Europe", b"/", b"/Oslo", b"..", b"\0", b"\xFF", b"\xC3", "é".as_bytes(), b"#"][below(16)].to_vec()).collect::<Vec<u8>>();
        let (a, b) = (t(), t());
        for (z, c) in places(&a, &b) { assert!(named(&z) && z.contains('/') && !c.is_empty() && !c.contains(char::is_control)); }
    }
}
