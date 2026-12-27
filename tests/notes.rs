//! Opens, edits and saves texts the way Notes does. No virtual computer is needed: the kernel and this test use the
//! same file.
extern crate alloc;
#[path = "../system/kernel/src/notes.rs"]
#[allow(dead_code)]
mod notes;
#[path = "../system/font/draw.rs"]
#[allow(dead_code)]
mod draw;
use notes::*;

struct Dice(u64);
impl Dice {
    fn below(&mut self, n: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as usize % n }
    fn text(&mut self) -> String { (0..self.below(60)).map(|_| ["a", "b", " ", "\t", "\n", "\r\n", "\r", "é", "世", "\0"][self.below(10)]).collect() }
}

#[test]
fn what_isnt_touched_is_saved_as_it_was() {
    for t in ["", "\n", "\r\n", "\r", "a", "a\n", "a\r\nb", "a\nb\r\nc", "\ta\t\n  b", "a\rb\r\r\n", "\n\n\n", "世界\n日本語", "é\r\n\u{feff}x"] { assert_eq!(Text::open(t.as_bytes()).bytes(), t.as_bytes(), "{t:?}"); }
    let mut d = Dice(7);
    for _ in 0..20_000 {
        let t = d.text();
        let o = Text::open(t.as_bytes());
        assert_eq!(o.bytes(), t.as_bytes(), "{t:?}");
        assert_eq!((o.len(), o.changed, o.lines.len()), (t.len(), false, t.matches('\n').count() + 1));
        assert!(o.lines.iter().rev().skip(1).all(|l| l.end != End::None) && o.lines.last().unwrap().end == End::None);
    }
}

#[test]
fn a_new_line_ends_as_most_do() {
    for (t, end) in [("", End::Lf), ("a", End::Lf), ("a\r\nb", End::CrLf), ("a\r\nb\n", End::Lf), ("a\r\nb\r\nc\n", End::CrLf)] { assert_eq!(Text::open(t.as_bytes()).end, end, "{t:?}"); }
    let mut t = Text::open(b"ab\r\nc\r\nd\n");
    t.right();
    t.edit(Edit::Enter);
    assert_eq!((t.bytes(), t.x, t.y), (b"a\r\nb\r\nc\r\nd\n".to_vec(), 0, 1));
}

/// The same edits, done to a plain list of characters and line ends.
#[test]
fn edits_do_what_they_do_to_a_list() {
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Unit { Char(char), End(End) }
    let list = |t: &Text| -> Vec<Unit> { t.lines.iter().flat_map(|l| l.text.chars().map(Unit::Char).chain((l.end != End::None).then_some(Unit::End(l.end)))).collect() };
    let place = |t: &Text| t.lines[..t.y].iter().map(|l| l.text.chars().count() + 1).sum::<usize>() + t.x;
    let mut d = Dice(99);
    for _ in 0..3_000 {
        let mut t = Text::open(d.text().as_bytes());
        let mut l = list(&t);
        for _ in 0..40 {
            let (at, was) = (place(&t), l.clone());
            match d.below(9) {
                0 => { t.left(); assert_eq!(place(&t), at.saturating_sub(1)); }
                1 => { t.right(); assert_eq!(place(&t), (at + 1).min(l.len())); }
                2 => t.home(),
                3 => t.end(),
                4 => { let y = d.below(t.lines.len() + 1); t.go(y); assert_eq!(t.y, y.min(t.lines.len() - 1)); }
                n => {
                    let e = [Edit::Type(['x', '\t', '世'][d.below(3)]), Edit::Enter, Edit::Back, Edit::Delete][n - 5];
                    let (need, before) = (t.growth(e, |n| n as u64 + 1), (t.lines.capacity(), t.lines.iter().map(|l| l.text.capacity()).sum::<usize>()));
                    t.changed = false;
                    t.edit(e);
                    match e {
                        Edit::Type(c) => { l.insert(at, Unit::Char(c)); assert_eq!(place(&t), at + 1); }
                        Edit::Enter => { l.insert(at, Unit::End(t.end)); assert_eq!(place(&t), at + 1); }
                        Edit::Back => { if at > 0 { l.remove(at - 1); } assert_eq!(place(&t), at.saturating_sub(1)); }
                        Edit::Delete => { if at < l.len() { l.remove(at); } assert_eq!(place(&t), at); }
                    }
                    assert_eq!(t.changed, l != was || matches!(e, Edit::Type(_) | Edit::Enter) || l.len() != was.len(), "{e:?}");
                    if need == 0 { assert!(t.lines.capacity() <= before.0 && t.lines.iter().map(|l| l.text.capacity()).sum::<usize>() <= before.1, "{e:?} took memory and said it wouldn't"); }
                }
            }
            assert_eq!(list(&t), l);
            assert!(t.y < t.lines.len() && t.x <= t.lines[t.y].text.chars().count());
        }
    }
}

#[test]
fn tabs_reach_to_the_next_eighth_column() {
    assert_eq!([0, 1, 2, 3, 4].map(|x| column("a\tb\t", x)), [0, 1, 8, 9, 16]);
    assert_eq!([0, 1, 7, 8, 9, 15, 16, 99].map(|c| at_column("a\tb\t", c)), [0, 1, 1, 2, 3, 3, 4, 4]);
    let mut d = Dice(3);
    for _ in 0..2_000 {
        let l = d.text().replace(['\n', '\r'], "");
        for x in 0..=l.chars().count() { assert_eq!(at_column(&l, column(&l, x)), x, "{l:?}"); }
    }
}

#[test]
fn bytes_that_arent_text_are_shown_and_cost_more() {
    let t = Text::open(b"caf\xE9\nx");
    assert_eq!((t.lines[0].text.as_str(), t.lines.len()), ("caf\u{fffd}", 2));
    // The memory is promised before it is taken, so it has to be all of it.
    let mut d = Dice(5);
    for _ in 0..5_000 {
        let b: Vec<u8> = (0..d.below(200)).map(|_| [0xE9, 0xF0, 0x9F, 0x80, b'a', b'\r', b'\n'][d.below(7)]).collect();
        let t = Text::open(&b);
        assert_eq!(t.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n"), String::from_utf8_lossy(&b).replace("\r\n", "\n"));
        let took: usize = t.lines.iter().map(|l| l.text.capacity()).sum::<usize>() + t.lines.capacity() * size_of::<Line>();
        assert!(took as u64 <= Text::cost(&b, |n| n as u64), "{b:?}");
    }
}
#[test]
fn wide_letters_take_two_columns() {
    let mut t = Text::open("a世b\nabcd\ne\u{301}f".as_bytes());
    assert_eq!([0, 1, 2, 3].map(|x| column(&t.lines[0].text, x)), [0, 1, 3, 4]);
    // A click on either half is a click on the letter.
    assert_eq!([0, 1, 2, 3, 4].map(|c| at_column(&t.lines[0].text, c)), [0, 1, 1, 2, 3]);
    t.put(0, 3); t.go(1); assert_eq!(t.x, 3);
    assert_eq!(column(&t.lines[2].text, 2), 1);
}
