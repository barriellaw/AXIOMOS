//! The words on the line on which AXIOM says what is on its screen (`driven/words.rs`), without QEMU: quoting there and back, and questions that are nonsense.
extern crate alloc;
#[path = "../system/kernel/src/driven/words.rs"]
mod words;
use words::*;

#[test]
fn every_byte_comes_back() {
    let all: Vec<u8> = (0..=255).collect();
    for b in [&all[..], b"", b"plain", "Übung \u{1F600}".as_bytes(), b"\\x41 \\n \"", b"\xC3", b"a\xE2\x82", b"\n.\n..\n", b"\x7F\x1B[0m", "\u{85}\u{2028}\u{202E}".as_bytes()] {
        let q = quoted(b);
        assert!(q.starts_with('"') && q.ends_with('"') && !q.chars().any(char::is_control), "{q:?}");
        assert_eq!(unquoted(&q).as_deref(), Some(b), "{q}");
    }
    assert_eq!(quoted("Müll \"a\\b\"\n\t".as_bytes()), r#""Müll \"a\\b\"\n\x09""#);
    assert_eq!(quoted(b"\xC3("), r#""\xC3(""#);
    // Every place where a letter can be cut in two.
    let t = "aß€\u{1F600}z".as_bytes();
    for i in 0..=t.len() { for j in i..=t.len() { assert_eq!(unquoted(&quoted(&t[i..j])).unwrap(), &t[i..j]); } }
}
#[test]
fn what_is_no_text_in_quotes_is_refused() {
    for q in ["", "\"", "a", "\"a", "a\"", "\"a\"b\"", r#""\""#, r#""\q""#, r#""\x""#, r#""\x4""#, r#""\x4g""#, r#""\x+1""#, "\"a\nb\"", " \"a\""] { assert_eq!(unquoted(q), None, "{q:?}"); }
}
#[test]
fn questions_are_understood_or_refused() {
    for (l, a) in [("screen", Ask::Screen), ("took", Ask::Took), ("windows", Ask::Windows), ("front", Ask::Front), ("memory", Ask::Memory), ("settled", Ask::Settled(vec![])), ("echo 17", Ask::Echo(17)), ("settled but 9", Ask::Settled(vec![9])), ("settled but 9 12", Ask::Settled(vec![9, 12]))] {
        assert_eq!(ask(l.as_bytes()), Ok(a), "{l}");
    }
    let most = format!("settled but{}", " 1".repeat(MOST));
    assert!(ask(most.as_bytes()).is_ok() && ask(format!("{most} 1").as_bytes()).is_err());
    for l in ["", " ", "Screen", "screen 1", "screen ", " screen", "settled but", "settled but ", "settled 9", "settled but x", "settled but -1", "settled but +1", "settled but 1  2", "settled but 99999999999999999999999", "windows\0", "quit", "\u{FF53}creen"] {
        assert!(ask(l.as_bytes()).is_err(), "{l:?}");
    }
    for l in ["echo", "echo ", "echo +1", "echo x", "echo 99999999999999999999999"] { assert!(ask(l.as_bytes()).is_err(), "{l}"); }
    assert!(ask(b"\xFF\xFE").is_err());
}
#[test]
fn lines_are_put_together_and_long_ones_dropped() {
    let mut l = Lines::default();
    let mut feed = |b: &[u8]| -> Vec<Result<Vec<u8>, ()>> { b.iter().filter_map(|b| l.take(*b)).collect() };
    assert_eq!(feed(b"scr"), []);
    assert_eq!(feed(b"een\r\ntook\n\nfr"), [Ok(b"screen".to_vec()), Ok(b"took".to_vec()), Ok(vec![])]);
    assert_eq!(feed(b"ont\n"), [Ok(b"front".to_vec())]);
    // The longest that is taken, one more, and then all is as before.
    assert_eq!(feed(&[&vec![b'a'; LONGEST][..], b"\n"].concat()), [Ok(vec![b'a'; LONGEST])]);
    assert_eq!(feed(&[&vec![b'a'; LONGEST + 1][..], b"\ntook\n"].concat()), [Err(()), Ok(b"took".to_vec())]);
    assert_eq!(feed(&vec![b'a'; 1 << 20]), []);
    assert_eq!(feed(b"\nscreen\n"), [Err(()), Ok(b"screen".to_vec())]);
}
#[test]
fn answers_end_with_a_dot_and_nothing_in_them_does() {
    assert_eq!(answer("1280 800 frame 5"), "1280 800 frame 5\n.\n");
    assert_eq!(answer(""), ".\n");
    assert_eq!(answer("a\n.\n..b\n"), "a\n..\n...b\n.\n");
    for t in ["", "a", "a\nb", ".", ".\n.", "..", "a\n\nb"] {
        let mut r = Reader::default();
        let mut got = vec![];
        for l in answer(t).lines() { assert!(got.is_empty(), "went on after its end"); got.extend(r.line(l)); }
        assert_eq!(got, [t.lines().map(String::from).collect::<Vec<_>>()], "{t:?}");
    }
}
/// Whatever comes, nothing panics, nothing grows, and what is no question is refused.
#[test]
fn nonsense_does_no_harm() {
    let mut x = 0x1234_5678_9ABC_DEF1u64;
    let mut next = || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x };
    let words = ["screen", "settled", "but", "9", " ", "\"", "\\x", ".", "\n", "\r", "windows", "front", "-", "\u{0}", "ü"];
    for _ in 0..200_000 {
        let b: Vec<u8> = (0..next() % 12).flat_map(|_| if next() % 3 == 0 { vec![next() as u8] } else { words[next() as usize % words.len()].as_bytes().to_vec() }).collect();
        let _ = ask(&b);
        assert_eq!(unquoted(&quoted(&b)).as_deref(), Some(&b[..]));
        if let Ok(t) = std::str::from_utf8(&b) { let _ = unquoted(t); }
        let mut l = Lines::default();
        for c in &b { if let Some(Ok(w)) = l.take(*c) { assert!(w.len() <= LONGEST); } }
    }
}
