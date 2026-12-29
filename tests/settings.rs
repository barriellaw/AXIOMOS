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
