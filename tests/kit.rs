//! The kit for AXIOM's own apps, without QEMU: `ui.rs` is handed events as `run` would, and what it does is compared with what a person expects.
#![allow(dead_code)]
extern crate alloc;
#[path = "../system/userland/src/kit/canvas.rs"]
mod canvas;
#[path = "../system/font/draw.rs"]
mod draw;
#[path = "../system/userland/src/kit/look.rs"]
mod look;
#[path = "../system/userland/src/picture/mod.rs"]
mod picture;
#[path = "../system/userland/src/squeeze.rs"]
mod squeeze;
#[path = "../system/userland/src/text.rs"]
mod text;
#[path = "../system/font/truetype.rs"]
mod truetype;
#[path = "../system/userland/src/typefaces.rs"]
mod typefaces;
#[path = "../system/userland/src/kit/ui.rs"]
mod ui;

use canvas::Rect;
use std::cell::{Cell, RefCell};
use ui::{Event, Fit, Key, Kind, Press, Seen, Ui};

thread_local! { static CLIP: RefCell<Option<String>> = const { RefCell::new(None) }; static FULL: Cell<bool> = const { Cell::new(false) }; }
fn copy(s: &str) -> bool { if FULL.get() { return false; } CLIP.set(Some(s.into())); true }
fn new(w: i32, h: i32) -> Ui { Ui::new(w, h, copy) }
/// A key as the kernel would tell it: its number, its letter, and 1 for Shift, 2 for Control, 4 for Alt.
fn press(ui: &mut Ui, code: u32, c: char, with: u32, frame: &mut dyn FnMut(&mut Ui)) {
    let e = ui.read([1, 1, code, c as u32, with, 0]).unwrap();
    let e = if ui.pastes(&e) { Event::Paste(CLIP.with_borrow(|c| c.clone().unwrap_or_default())) } else { e };
    ui.hear(e, frame);
    assert!(ui.read([1, 6, code, c as u32, with, 0]).is_none());
}
const ENTER: (u32, char) = (0x1C, '\r');
const TAB: (u32, char) = (0x0F, '\t');
const BACK: (u32, char) = (0x0E, '\x7f');
const LEFT: (u32, char) = (0xCB, '\0');
const RIGHT: (u32, char) = (0xCD, '\0');
const UP: (u32, char) = (0xC8, '\0');
const DOWN: (u32, char) = (0xD0, '\0');
const HOME: (u32, char) = (0xC7, '\0');
const END: (u32, char) = (0xCF, '\0');
const ESC: (u32, char) = (1, '\x1b');
fn types(ui: &mut Ui, s: &str, frame: &mut dyn FnMut(&mut Ui)) { for c in s.chars() { press(ui, 0x10, c, 0, frame); } }
fn click(ui: &mut Ui, x: i32, y: i32, double: bool, frame: &mut dyn FnMut(&mut Ui)) { ui.hear(Event::Down { x, y, double }, frame); ui.hear(Event::Up { x, y }, frame); }
fn middle(r: Rect) -> (i32, i32) { (r.x + r.w / 2, r.y + r.h / 2) }
fn nth(ui: &Ui, kind: Kind, n: usize) -> Rect { ui.places().into_iter().filter(|p| p.0 == kind).nth(n).unwrap().1 }

#[test]
fn colours_are_the_desktops() {
    let of = |f: &str| std::fs::read_to_string(format!("{}/system/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let (desk, own) = (of("kernel/src/desktop.rs"), of("userland/src/kit/look.rs"));
    for name in ["PANEL", "RAISED", "EDGE", "TEXT", "MUTED", "ACCENT"] {
        let find = |t: &str| t.lines().map(|l| l.trim_start_matches("pub ")).find(|l| l.starts_with(&format!("const {name}: u32"))).unwrap_or_else(|| panic!("{name}")).to_string();
        assert_eq!(find(&desk), find(&own));
    }
}
#[test]
fn things_are_where_they_belong() {
    let mut ui = new(400, 300);
    let mut frame = |ui: &mut Ui| {
        ui.heading("Title");
        ui.row(|ui| { ui.button("Left"); ui.fill(); ui.button("Right"); ui.space(20); ui.button("Edge"); });
        ui.list("l", 3, &mut 0, |i| i.to_string());
        ui.row(|ui| { ui.text("a", &mut String::new()); ui.button("Go"); });
    };
    ui.draw(&mut frame);
    // 16 at each side, 10 between two, and the list has what is left.
    let (b, list, t) = ([0, 1, 2, 3].map(|n| nth(&ui, Kind::Button, n)), nth(&ui, Kind::List, 0), nth(&ui, Kind::Text, 0));
    assert_eq!((b[0].x, b[0].y, b[0].h), (16, 16 + 20 + 10, 30));
    assert_eq!((b[2].x + b[2].w, b[1].x + b[1].w + 20), (384, b[2].x));
    assert_eq!(list, Rect { x: 16, y: 86, w: 368, h: 300 - 86 - 16 - 30 - 10 });
    assert_eq!((t.x, t.y, t.w + 10 + b[3].w), (16, 254, 368));
    assert_eq!(b[3].y, 254);
    // What is drawn after a text and a list is there too.
    assert_eq!(ui.canvas.px[((b[3].y) * 400 + b[3].x + b[3].w / 2) as usize], look::EDGE);
    // Three that share what is left leave nothing over.
    ui.draw(&mut |ui| ui.row(|ui| for id in ["a", "b", "c"] { ui.text(id, &mut String::new()); }));
    let mut ui = new(600, 100);
    ui.draw(&mut |ui| ui.row(|ui| for id in ["a", "b", "c"] { ui.text(id, &mut String::new()); }));
    let t = nth(&ui, Kind::Text, 2);
    assert_eq!((nth(&ui, Kind::Text, 0).x, t.x + t.w), (16, 584));
    for wide in -9..90 { let s = canvas::fitting(&look::PLAIN, wide, "A longer name"); assert!(canvas::width(&look::PLAIN, &s) <= wide.max(0), "{wide}: {s}"); }
    // Too small for all of it: nothing breaks, and nothing is drawn outside.
    for (w, h) in [(1, 1), (30, 500), (500, 30), (90, 90)] { let mut ui = new(w, h); ui.draw(&mut frame); assert_eq!(ui.canvas.px.len(), (w * h) as usize); }
}
/// It fills what is there, from nothing to all of it, whatever the numbers are.
#[test]
fn a_bar_shows_how_much_is_done() {
    let blue = |part: u64, of: u64| {
        let mut ui = new(232, 60);
        ui.draw(&mut |ui| ui.bar(part, of));
        // 16 at each side, and the middle of a bar that is 12 high.
        let line = &ui.canvas.px[(16 + 6) * 232..][..232];
        assert!(line[..16].iter().chain(&line[216..]).all(|p| *p != look::ACCENT), "{part} of {of}");
        line.iter().filter(|p| **p == look::ACCENT).count()
    };
    // The outermost dot of each round end is mixed with what is behind it.
    assert_eq!([blue(0, 100), blue(50, 100), blue(100, 100)], [0, 98, 198]);
    assert_eq!([blue(7, 0), blue(0, 0), blue(300, 100), blue(u64::MAX, u64::MAX), blue(1, 1000)], [0, 0, 198, 198, 0]);
}
#[test]
fn a_button_says_yes_once() {
    let (mut ui, yes, other, mut busy) = (new(300, 100), Cell::new(0), Cell::new(0), false);
    let mut frame = |ui: &mut Ui| ui.row(|ui| { if ui.button(if busy { "Stop" } else { "Go" }) { yes.set(yes.get() + 1); busy = !busy; } if ui.button("Other") { other.set(other.get() + 1); } if ui.button("Other") { other.set(other.get() + 100); } });
    ui.draw(&mut frame);
    let (x, y) = middle(nth(&ui, Kind::Button, 0));
    ui.hear(Event::Down { x, y, double: false }, &mut frame);
    assert_eq!(yes.get(), 0);
    ui.hear(Event::Up { x, y }, &mut frame);
    assert_eq!(yes.get(), 1);
    // Let go beside it: they have thought better of it. Going down beside it and up in it isn't meant either.
    ui.hear(Event::Down { x, y, double: false }, &mut frame);
    ui.hear(Event::Up { x: 299, y: 99 }, &mut frame);
    ui.hear(Event::Down { x: 299, y: 99, double: false }, &mut frame);
    ui.hear(Event::Up { x, y }, &mut frame);
    assert_eq!(yes.get(), 1);
    // It is called something else now, and still has the keys. Held down, Enter counts once.
    ui.hear(Event::Key(Press { code: 0x1C, c: '\r', shift: false, ctrl: false, alt: false, again: false }), &mut frame);
    ui.hear(Event::Key(Press { code: 0x1C, c: '\r', shift: false, ctrl: false, alt: false, again: true }), &mut frame);
    assert_eq!(yes.get(), 2);
    // Tab goes on, around and back; two with the same words are two.
    press(&mut ui, TAB.0, TAB.1, 0, &mut frame);
    press(&mut ui, 0x39, ' ', 0, &mut frame);
    assert_eq!(other.get(), 1);
    press(&mut ui, TAB.0, TAB.1, 0, &mut frame);
    press(&mut ui, 0x39, ' ', 0, &mut frame);
    assert_eq!(other.get(), 101);
    press(&mut ui, TAB.0, TAB.1, 0, &mut frame);
    press(&mut ui, TAB.0, TAB.1, 1, &mut frame);
    press(&mut ui, 0x39, ' ', 0, &mut frame);
    assert_eq!((yes.get(), other.get()), (2, 201));
    // The one with the keys has a border in the accent colour.
    ui.draw(&mut frame);
    let edge = |ui: &Ui, n| { let r = nth(ui, Kind::Button, n); ui.canvas.px[(r.y * 300 + r.x + r.w / 2) as usize] };
    assert_eq!([edge(&ui, 0), edge(&ui, 1), edge(&ui, 2)], [look::EDGE, look::EDGE, look::ACCENT]);
}
#[test]
fn a_text_is_typed_and_changed() {
    let (mut ui, t, changes) = (new(200, 100), RefCell::new(String::new()), Cell::new(0));
    let mut f = |ui: &mut Ui| if ui.text("t", &mut t.borrow_mut()) { changes.set(changes.get() + 1); };
    ui.draw(&mut f);
    let is = |s: &str| assert_eq!(*t.borrow(), s);
    types(&mut ui, "Grüße 世", &mut f);
    is("Grüße 世");
    assert_eq!(changes.get(), 7);
    press(&mut ui, LEFT.0, LEFT.1, 0, &mut f);
    press(&mut ui, BACK.0, BACK.1, 0, &mut f);
    press(&mut ui, 0xD3, '\0', 0, &mut f);
    is("Grüße");
    press(&mut ui, 0xD3, '\0', 0, &mut f);
    assert_eq!(changes.get(), 9, "nothing was there to be deleted");
    // Shift chooses, typing replaces what is chosen, and arrows go to its ends.
    press(&mut ui, HOME.0, HOME.1, 0, &mut f);
    for _ in 0..3 { press(&mut ui, RIGHT.0, RIGHT.1, 1, &mut f); }
    types(&mut ui, "Fü", &mut f);
    is("Füße");
    press(&mut ui, 0x1E, '\x01', 2, &mut f);
    press(&mut ui, 0x2E, '\x03', 2, &mut f);
    press(&mut ui, RIGHT.0, RIGHT.1, 0, &mut f);
    press(&mut ui, 0x2F, '\x16', 2, &mut f);
    is("FüßeFüße");
    press(&mut ui, HOME.0, HOME.1, 0, &mut f);
    for _ in 0..2 { press(&mut ui, RIGHT.0, RIGHT.1, 1, &mut f); }
    press(&mut ui, RIGHT.0, RIGHT.1, 0, &mut f);
    types(&mut ui, "-", &mut f);
    is("Fü-ßeFüße");
    press(&mut ui, BACK.0, BACK.1, 0, &mut f);
    // Cutting takes it away only when the clipboard has it.
    press(&mut ui, 0x1E, '\x01', 2, &mut f);
    FULL.set(true);
    press(&mut ui, 0x2D, '\x18', 2, &mut f);
    is("FüßeFüße");
    FULL.set(false);
    press(&mut ui, 0x2D, '\x18', 2, &mut f);
    is("");
    // It is one line, whatever was copied. And it ends somewhere.
    ui.hear(Event::Paste("a\tb\r\nc\n".into()), &mut f);
    is("a b  c");
    ui.hear(Event::Paste("x".repeat(1 << 20)), &mut f);
    assert_eq!(t.borrow().len(), 4096);
    // Full, but what is chosen makes room.
    press(&mut ui, LEFT.0, LEFT.1, 1, &mut f);
    types(&mut ui, "yz", &mut f);
    assert!(t.borrow().len() == 4096 && t.borrow().ends_with("xy"));
    // The end can be seen: the caret is inside.
    ui.draw(&mut f);
    let r = nth(&ui, Kind::Text, 0);
    let caret = |ui: &Ui| (r.x + 5..r.x + r.w - 5).find(|x| (r.y + 6..r.y + 24).all(|y| ui.canvas.px[(y * 200 + x) as usize] == look::ACCENT));
    assert!(caret(&ui).is_some_and(|x| x > r.x + r.w - 20));
    // A click goes to the letter that is seen there, not to one far to the left.
    click(&mut ui, r.x + r.w - 40, r.y + 10, false, &mut f);
    types(&mut ui, "!", &mut f);
    press(&mut ui, BACK.0, BACK.1, 0, &mut f);
    types(&mut ui, "!", &mut f);
    assert!(t.borrow().find('!').is_some_and(|i| i > 4000 && i < 4095), "{:?}", t.borrow().find('!'));
    // The app puts something shorter there.
    t.replace("é".into());
    ui.hear(Event::Nothing, &mut f);
    press(&mut ui, BACK.0, BACK.1, 0, &mut f);
    is("");
    t.replace("abcdef".into());
    ui.draw(&mut f);
    click(&mut ui, r.x + 10, r.y + 10, false, &mut f);
    types(&mut ui, "1", &mut f);
    is("1abcdef");
    ui.hear(Event::Down { x: r.x + 10, y: r.y + 10, double: false }, &mut f);
    ui.hear(Event::Move { x: 199, y: 0 }, &mut f);
    ui.hear(Event::Up { x: 199, y: 0 }, &mut f);
    types(&mut ui, "2", &mut f);
    is("2");
    // Alt and Control with something don't type.
    press(&mut ui, 0x10, 'q', 4, &mut f);
    press(&mut ui, 0x10, '\x11', 2, &mut f);
    press(&mut ui, 0x0D, '=', 2, &mut f);
    is("2");
}
#[test]
fn a_list_of_any_length() {
    let n = 1_000_000_000usize;
    let (mut ui, at, went, asked) = (new(300, 200), Cell::new(0), Cell::new(None), Cell::new(0));
    let mut f = |ui: &mut Ui| { let mut a = at.get(); if let Some(i) = ui.list("l", n, &mut a, |i| { asked.set(asked.get() + 1); assert!(i < n); format!("line {i}") }) { went.set(Some(i)); } at.set(a); };
    ui.draw(&mut f);
    let (r, shown) = (nth(&ui, Kind::List, 0), 6);
    assert_eq!(asked.get(), shown);
    for (k, to) in [(DOWN, 1), (DOWN, 2), (UP, 1), (END, n - 1), (DOWN, n - 1), ((0xC9, '\0'), n - 1 - shown), (HOME, 0), (UP, 0), ((0xD1, '\0'), shown)] { press(&mut ui, k.0, k.1, 0, &mut f); ui.draw(&mut f); assert_eq!(at.get(), to, "{k:?}"); }
    press(&mut ui, ENTER.0, ENTER.1, 0, &mut f);
    assert_eq!(went.take(), Some(shown));
    // It was scrolled by one so that line 6 can be seen. The third line on the screen is number 3.
    click(&mut ui, 50, r.y + 4 + 2 * 26 + 5, false, &mut f);
    assert_eq!((at.get(), went.get()), (3, None));
    click(&mut ui, 50, r.y + 4 + 2 * 26 + 5, true, &mut f);
    assert_eq!(went.take(), Some(3));
    // The wheel moves what is seen and not what is chosen; the bar goes everywhere.
    ui.hear(Event::Wheel(1), &mut f);
    ui.draw(&mut f);
    click(&mut ui, 50, r.y + 10, false, &mut f);
    assert_eq!(at.get(), 4);
    // Not while the mouse is elsewhere.
    ui.hear(Event::Move { x: 1, y: 1 }, &mut f);
    ui.hear(Event::Wheel(1), &mut f);
    ui.draw(&mut f);
    click(&mut ui, 50, r.y + 10, false, &mut f);
    assert_eq!(at.get(), 4);
    ui.hear(Event::Down { x: r.x + r.w - 8, y: r.y + 5, double: false }, &mut f);
    ui.hear(Event::Move { x: 0, y: 5000 }, &mut f);
    ui.hear(Event::Up { x: 0, y: 5000 }, &mut f);
    ui.draw(&mut f);
    click(&mut ui, 50, r.y + 4 + 5 * 26 + 10, false, &mut f);
    assert_eq!(at.get(), n - 1);
    // None at all, and fewer than before.
    let (mut a, mut g) = (5, 0);
    let mut empty = |ui: &mut Ui| { if ui.list("l", 0, &mut a, |_| unreachable!()).is_some() { g += 1; } };
    ui.draw(&mut empty);
    press(&mut ui, ENTER.0, ENTER.1, 0, &mut empty);
    click(&mut ui, 50, 50, true, &mut empty);
    assert_eq!((a, g), (0, 0));
}
#[test]
fn one_of_several_and_yes_or_no() {
    let names = ["Red", "Green", "Blue", "A longer name"];
    let (mut ui, at, on, below) = (new(300, 300), Cell::new(0), Cell::new(false), Cell::new(0));
    let mut f = |ui: &mut Ui| {
        let (mut a, mut o) = (at.get(), on.get());
        ui.choose("Colour", &names, &mut a);
        ui.check("Yes", &mut o);
        if ui.button("Below") { below.set(below.get() + 1); }
        (at.set(a), on.set(o));
    };
    ui.draw(&mut f);
    let (c, k, b) = (nth(&ui, Kind::Choose, 0), nth(&ui, Kind::Check, 0), nth(&ui, Kind::Button, 0));
    let (kx, ky) = middle(k);
    click(&mut ui, kx, ky, false, &mut f);
    assert!(on.get());
    // It opens over what is below, which hears nothing of a click on it.
    let x = c.x + c.w - 20;
    click(&mut ui, x, c.y + 10, false, &mut f);
    ui.draw(&mut f);
    click(&mut ui, x, c.y + c.h + 2 + 4 + 2 * 26 + 10, false, &mut f);
    assert_eq!((at.get(), on.get(), below.get()), (2, true, 0));
    // Beside it: it closes, and that is all.
    click(&mut ui, x, c.y + 10, false, &mut f);
    let (bx, by) = (b.x + 3, b.y + 25);
    click(&mut ui, bx, by, false, &mut f);
    assert_eq!((at.get(), below.get()), (2, 0));
    click(&mut ui, bx, by, false, &mut f);
    assert_eq!(below.get(), 1);
    // By keys: straight on, in the open list, and back out of it.
    press(&mut ui, TAB.0, TAB.1, 0, &mut f);
    press(&mut ui, DOWN.0, DOWN.1, 0, &mut f);
    press(&mut ui, DOWN.0, DOWN.1, 0, &mut f);
    assert_eq!(at.get(), 3);
    press(&mut ui, ENTER.0, ENTER.1, 0, &mut f);
    for _ in 0..3 { press(&mut ui, UP.0, UP.1, 0, &mut f); }
    assert_eq!(at.get(), 3);
    press(&mut ui, ENTER.0, ENTER.1, 0, &mut f);
    assert_eq!(at.get(), 0);
    press(&mut ui, ENTER.0, ENTER.1, 0, &mut f);
    press(&mut ui, DOWN.0, DOWN.1, 0, &mut f);
    press(&mut ui, ESC.0, ESC.1, 0, &mut f);
    press(&mut ui, 0x39, ' ', 0, &mut f);
    press(&mut ui, 0x39, ' ', 0, &mut f);
    assert_eq!(at.get(), 0);
}
/// At the lower end of the window the list opens upwards.
#[test]
fn a_choice_near_the_edge() {
    let (mut ui, at) = (new(200, 200), Cell::new(0));
    let mut f = |ui: &mut Ui| { let mut a = at.get(); ui.fill(); ui.choose("", &["One", "Two", "Three"], &mut a); at.set(a); };
    ui.draw(&mut f);
    let c = nth(&ui, Kind::Choose, 0);
    assert_eq!(c.y + c.h, 184);
    click(&mut ui, c.x + 9, c.y + 9, false, &mut f);
    ui.draw(&mut f);
    click(&mut ui, c.x + 9, c.y - 2 - 4 - 9, false, &mut f);
    assert_eq!(at.get(), 2);
}
#[test]
fn keys_that_nobody_takes_are_the_apps() {
    let (mut ui, seen, t) = (new(300, 200), RefCell::new(vec![]), RefCell::new(String::new()));
    let mut f = |ui: &mut Ui| {
        for k in [Key::Char('q'), Key::Ctrl('s'), Key::Left, Key::Escape, Key::Enter, Key::Place(0x0B)] { if ui.key(k) { seen.borrow_mut().push((k, ui.again())); } }
        ui.text("t", &mut t.borrow_mut());
    };
    ui.draw(&mut f);
    for (k, with) in [((0x10, 'q'), 0), ((0x1F, '\x13'), 2), (LEFT, 0), (ESC, 0), (ENTER, 0), ((0x0B, 'à'), 0)] { press(&mut ui, k.0, k.1, with, &mut f); }
    assert_eq!(*seen.borrow(), [(Key::Ctrl('s'), false), (Key::Escape, false), (Key::Enter, false)]);
    // The arrow went to the front of the text.
    assert_eq!(*t.borrow(), "àq");
    // Without a control that takes them.
    let mut f = |ui: &mut Ui| for k in [Key::Char('q'), Key::Left, Key::Place(0x0B)] { if ui.key(k) { seen.borrow_mut().push((k, ui.again())); } };
    seen.borrow_mut().clear();
    ui.draw(&mut f);
    for _ in 0..2 { let e = ui.read([1, 1, 0xCB, 0, 0, 0]).unwrap(); ui.hear(e, &mut f); }
    press(&mut ui, 0x0B, 'à', 0, &mut f);
    assert_eq!(*seen.borrow(), [(Key::Left, false), (Key::Left, true), (Key::Place(0x0B), false)]);
    // Tab too, where it has nowhere to go.
    let tab = Cell::new(0);
    let mut f = |ui: &mut Ui| if ui.key(Key::Tab) { tab.set(tab.get() + 1); };
    press(&mut ui, TAB.0, TAB.1, 0, &mut f);
    assert_eq!(tab.get(), 1);
}
#[test]
fn the_end_and_the_time() {
    // Whoever doesn't ask ends.
    let mut ui = new(100, 100);
    ui.draw(&mut |_| ());
    ui.hear(Event::Close, &mut |_| ());
    assert!(ui.ended);
    let (mut ui, mut asks, mut sure) = (new(200, 100), false, false);
    let mut f = |ui: &mut Ui| { if ui.on_close() { asks = true; } if asks && ui.button("Lose it") { sure = true; } if sure { ui.close(); } ui.wake_in(500); ui.wake_in(20); ui.wake_in(90); ui.title("now"); };
    ui.draw(&mut f);
    assert_eq!((ui.wake, ui.title.as_deref()), (Some(20), Some("now")));
    ui.hear(Event::Close, &mut f);
    assert!(!ui.ended);
    ui.draw(&mut f);
    let (x, y) = middle(nth(&ui, Kind::Button, 0));
    click(&mut ui, x, y, false, &mut f);
    assert!(ui.ended);
    // Nothing happens, and nothing is drawn.
    let mut ui = new(100, 100);
    ui.draw(&mut |_| ());
    ui.hear(Event::Move { x: 5, y: 5 }, &mut |_| panic!("nobody asked"));
    assert!(!ui.stale && ui.wake.is_none());
}
#[test]
fn a_picture_is_moved_by_hand() {
    let p = picture::Picture { w: 400, h: 400, px: (0..160_000).map(|i| 0xFF00_0000 | i % 400 / 200 * 0xFF | i / 80_000 * 0xFF00).collect(), whole: true };
    let (mut ui, seen) = (new(200, 200), RefCell::new(Seen::default()));
    let mut f = |ui: &mut Ui| { ui.margin(0); if ui.key(Key::Char('1')) { seen.borrow_mut().own_size(); } ui.picture(&p, Fit::Seen(&mut seen.borrow_mut())); };
    ui.draw(&mut f);
    let is = |ui: &Ui, x: usize, y: usize| ui.canvas.px[y * 200 + x];
    assert_eq!([is(&ui, 99, 99), is(&ui, 100, 99), is(&ui, 99, 100), is(&ui, 100, 100)], [0, 0xFF, 0xFF00, 0xFFFF]);
    press(&mut ui, 2, '1', 0, &mut f);
    ui.draw(&mut f);
    ui.hear(Event::Down { x: 50, y: 50, double: false }, &mut f);
    ui.hear(Event::Move { x: 80, y: 60 }, &mut f);
    ui.hear(Event::Move { x: 90, y: 70 }, &mut f);
    ui.hear(Event::Up { x: 90, y: 70 }, &mut f);
    ui.hear(Event::Move { x: 10, y: 10 }, &mut f);
    ui.draw(&mut f);
    assert_eq!([is(&ui, 139, 119), is(&ui, 140, 119), is(&ui, 139, 120), is(&ui, 140, 120)], [0, 0xFF, 0xFF00, 0xFFFF]);
    ui.draw(&mut f);
    assert_eq!([is(&ui, 139, 119), is(&ui, 140, 119), is(&ui, 139, 120), is(&ui, 140, 120)], [0, 0xFF, 0xFF00, 0xFFFF], "drawn twice, moved twice");
    // What stays while another one is read is what was seen.
    let old = std::mem::take(&mut *seen.borrow_mut()).last().unwrap();
    let mut still = new(200, 200);
    still.draw(&mut |ui| { ui.margin(0); ui.picture(&old, Fit::Whole); });
    assert!(still.canvas.px == ui.canvas.px);
    ui.draw(&mut f);
    ui.hear(Event::Wheel(20), &mut f);
    ui.draw(&mut f);
    assert_eq!([is(&ui, 99, 99), is(&ui, 100, 100)], [0, 0xFFFF]);
}
// ---- what a reviewer found ----

/// Whoever presses Enter twice has seen one question, not two.
#[test]
fn what_nobody_has_seen_is_not_answered() {
    let (asks, gone, rows) = (Cell::new(false), Cell::new(false), Cell::new(3));
    let mut f = |ui: &mut Ui| {
        if !asks.get() { if ui.button("Clear") { asks.set(true); } } else { ui.label("Really?"); if ui.button("Delete all") { gone.set(true); } }
        for _ in 0..rows.get() { if ui.button("x") { rows.set(rows.get() - 1); break; } }
    };
    let key = |down: bool| [1, if down { 1 } else { 6 }, 0x1C, 13, 0, 0];
    let mut ui = new(300, 300);
    ui.draw(&mut f);
    let mut waits: std::collections::VecDeque<_> = [key(true), key(false), key(true), key(false)].into();
    ui.hear_all(&mut || waits.pop_front(), &mut || None, &mut f);
    assert_eq!((asks.get(), gone.get(), waits.len()), (true, false, 3));
    ui.draw(&mut f);
    ui.hear_all(&mut || waits.pop_front(), &mut || None, &mut f);
    assert!(gone.get() && waits.is_empty());
    let (x, y) = middle(nth(&ui, Kind::Button, 1));
    let mut waits: std::collections::VecDeque<_> = [3, 4, 3, 4].map(|k| [1, k, x as u32, y as u32, 1, 0]).into();
    ui.draw(&mut f);
    ui.hear_all(&mut || waits.pop_front(), &mut || None, &mut f);
    assert_eq!((rows.get(), waits.len()), (2, 2));
    // Where nothing moves, all of it is heard at once, and what is on the clipboard comes with it.
    let t = RefCell::new(String::new());
    let mut f = |ui: &mut Ui| { ui.text("t", &mut t.borrow_mut()); };
    let mut ui = new(300, 300);
    ui.draw(&mut f);
    let mut waits: std::collections::VecDeque<_> = [('a', 0), ('b', 0), ('\x16', 2), ('c', 0)].map(|(c, with)| [1, 1, 0x10 + c as u32 % 7, c as u32, with, 0]).into();
    ui.hear_all(&mut || waits.pop_front(), &mut || Some("-".into()), &mut f);
    assert_eq!(*t.borrow(), "ab-c");
}
#[test]
fn an_open_choice_that_is_emptied_lets_go() {
    let (n, at, yes) = (Cell::new(3), Cell::new(9), Cell::new(0));
    let mut f = |ui: &mut Ui| { let mut a = at.get(); let new = ui.choose("One", &["a", "b", "c"][..n.get()], &mut a); at.set(a); if new { yes.set(yes.get() + 100); } if ui.button("Go") { yes.set(yes.get() + 1); } };
    let mut ui = new(300, 200);
    ui.draw(&mut f);
    let (c, b) = (nth(&ui, Kind::Choose, 0), middle(nth(&ui, Kind::Button, 0)));
    // Nobody chose, although the number was too large.
    assert_eq!((at.get(), yes.get()), (2, 0));
    click(&mut ui, c.x + c.w - 9, c.y + 9, false, &mut f);
    n.set(0);
    ui.hear(Event::Nothing, &mut f);
    ui.draw(&mut f);
    click(&mut ui, b.0, b.1, false, &mut f);
    assert_eq!(yes.get(), 1);
}
#[test]
fn the_kernel_says_once_that_all_buttons_are_up() {
    let mut ui = new(100, 100);
    for which in [1, 2] { assert_eq!(ui.read([1, 4, 5, 6, which, 0]), Some(Event::Up { x: 5, y: 6 })); }
    assert_eq!(ui.read([1, 3, 5, 6, 2, 0]), None);
}
#[test]
fn space_and_long_names_keep_to_themselves() {
    let mut ui = new(300, 400);
    ui.draw(&mut |ui| { ui.row(|ui| { ui.button("A"); ui.space(100); ui.button("B"); }); ui.row(|ui| { ui.column(|ui| { ui.button("C"); ui.space(150); ui.button("D"); }); ui.button("E"); }); });
    let b = [0, 1, 2, 3, 4].map(|n| nth(&ui, Kind::Button, n));
    assert_eq!((b[0].y, b[1].x - b[0].x - b[0].w, b[2].y), (16, 100, 56));
    assert_eq!((b[3].y - b[2].y - b[2].h, b[4].x - b[2].x - b[2].w), (150, 10));
    // What stands behind words can always be reached, also when there are two that are too long.
    for name in ["n".repeat(90), "a b ".repeat(40)] {
        let mut ui = new(300, 100);
        ui.draw(&mut |ui| ui.row(|ui| { ui.label(&name); ui.label(&name); ui.button("Delete"); }));
        let b = nth(&ui, Kind::Button, 0);
        assert_eq!((b.x + b.w, b.w), (284, 76));
    }
    for px in [i32::MIN, i32::MAX] { let mut ui = new(300, 100); ui.draw(&mut |ui| { ui.margin(px); ui.space(px); ui.space(px); ui.button("A"); }); }
}
#[test]
fn a_clock_begun_by_a_button_and_keys_given_back() {
    let t = RefCell::new(String::new());
    let mut f = |ui: &mut Ui| ui.row(|ui| { ui.text("new", &mut t.borrow_mut()); if ui.button("Add") { ui.focus("new"); ui.wake_in(700); ui.wake_in(900); } });
    let mut ui = new(300, 100);
    ui.draw(&mut f);
    let (x, y) = middle(nth(&ui, Kind::Button, 0));
    click(&mut ui, x, y, false, &mut f);
    ui.draw(&mut f);
    assert_eq!(ui.wake, Some(700));
    ui.draw(&mut f);
    assert_eq!(ui.wake, None);
    types(&mut ui, "milk", &mut f);
    assert_eq!(*t.borrow(), "milk");
    // Two clicks, and the mouse moved a little: all of it is chosen.
    let r = nth(&ui, Kind::Text, 0);
    ui.hear(Event::Down { x: r.x + 20, y: r.y + 9, double: true }, &mut f);
    ui.hear(Event::Move { x: r.x + 21, y: r.y + 9 }, &mut f);
    ui.hear(Event::Up { x: r.x + 21, y: r.y + 9 }, &mut f);
    types(&mut ui, "X", &mut f);
    assert_eq!(*t.borrow(), "X");
    // Longer than a person could type: a letter still takes the place of what is chosen.
    t.replace("z".repeat(5000));
    press(&mut ui, 0x1E, '\x01', 2, &mut f);
    press(&mut ui, RIGHT.0, RIGHT.1, 0, &mut f);
    press(&mut ui, LEFT.0, LEFT.1, 1, &mut f);
    types(&mut ui, "e", &mut f);
    assert!(t.borrow().len() == 5000 && t.borrow().ends_with("ze"));
}
#[test]
fn a_wheel_under_a_mouse_that_rests() {
    let p = picture::Picture { w: 400, h: 400, px: vec![0xFF00FF00; 160_000], whole: true };
    let (seen, below) = (RefCell::new(Seen::default()), Cell::new(false));
    let mut f = |ui: &mut Ui| { ui.picture(&p, Fit::Seen(&mut seen.borrow_mut())); if below.get() { ui.label("Saved."); } };
    let mut ui = new(300, 200);
    ui.draw(&mut f);
    let wide = |ui: &Ui| ui.canvas.px[60 * 300..61 * 300].iter().filter(|c| **c == 0xFF00).count();
    assert_eq!(wide(&ui), 168);
    ui.hear(Event::Wheel(-1), &mut f);
    ui.draw(&mut f);
    assert_eq!(wide(&ui), 210);
    // Something comes below it: it stays as large as it was. And all of it stays all of it.
    below.set(true);
    ui.hear(Event::Nothing, &mut f);
    ui.draw(&mut f);
    assert_eq!(wide(&ui), 210);
    seen.borrow_mut().fit();
    ui.hear(Event::Nothing, &mut f);
    ui.draw(&mut f);
    assert_eq!(wide(&ui), 138);
    below.set(false);
    ui.hear(Event::Nothing, &mut f);
    ui.draw(&mut f);
    assert_eq!(wide(&ui), 168);
    below.set(true);
    ui.hear(Event::Nothing, &mut f);
    ui.draw(&mut f);
    assert_eq!(wide(&ui), 138);
    // A list that was scrolled away shows its line again before Enter opens it.
    let mut f = |ui: &mut Ui| { ui.list("l", 100, &mut 0, |i| format!("{i}")); };
    let mut ui = new(300, 200);
    ui.draw(&mut f);
    let first = ui.canvas.px.clone();
    ui.hear(Event::Wheel(9), &mut f);
    ui.draw(&mut f);
    assert!(ui.canvas.px != first);
    press(&mut ui, HOME.0, HOME.1, 0, &mut f);
    ui.draw(&mut f);
    assert!(ui.canvas.px == first);
}
/// Whatever happens in whatever order, and whatever an app says: nothing panics, and what is drawn is what would be drawn anew.
#[test]
fn anything_at_all() {
    let mut seed = 88172645463325252u64;
    let mut dice = move |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % n as u64) as usize };
    for round in 0..300 {
        let (w, h) = ([1, 60, 200, 500][dice(4)], [1, 60, 200, 400][dice(4)]);
        let (mut ui, mut t, mut at, mut one, mut on, mut n, mut kinds) = (new(w, h), String::from("ä"), 3usize, 9usize, false, 20usize, dice(64));
        // One that never says the same twice.
        let (odd, mut calls) = (round % 10 == 0, 0);
        let names: Vec<String> = (0..dice(30)).map(|i| "n".repeat(i % 9)).collect();
        let names: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let mut f = |ui: &mut Ui| {
            calls += 1;
            if odd && calls % 3 == 0 { ui.label("again"); }
            if kinds & 1 != 0 { ui.heading("One\ntwo"); }
            ui.row(|ui| { if kinds & 2 != 0 { ui.text("t", &mut t); } if ui.button("More") { n += 7; kinds ^= 5; } ui.column(|ui| { ui.fill(); ui.label("a b c d e f g h i j k l m n o p q r s t"); }); if ui.button("Less") { n /= 2; kinds ^= 34; } });
            if kinds & 4 != 0 { ui.choose("One", &names, &mut one); }
            if kinds & 8 != 0 { ui.check("On", &mut on); }
            if kinds & 16 != 0 { if ui.list("l", n, &mut at, |i| "x".repeat(i)).is_some() { kinds ^= 9; } assert!(at < n.max(1)); }
            if kinds & 32 != 0 { ui.fill(); ui.space(5); }
            if ui.on_close() { kinds ^= 63; }
        };
        for _ in 0..60 {
            let (x, y) = (dice(w as usize + 9) as i32 - 4, dice(h as usize + 9) as i32 - 4);
            let e = match dice(12) {
                0 => Event::Wheel(dice(9) as i32 - 4), 1 => Event::Close, 2 => Event::Paste("p\nq".into()), 3 | 4 => Event::Move { x, y }, 5 => Event::Up { x, y }, 6 | 7 => Event::Down { x, y, double: dice(2) == 0 },
                8 => Event::Size(1 + dice(300) as i32, 1 + dice(300) as i32),
                _ => { let codes = [1u8, 0x0E, 0x0F, 0x0F, 0x1C, 0x39, 0xC7, 0xC8, 0xC9, 0xCB, 0xCD, 0xCF, 0xD0, 0xD1, 0xD3, 0x10]; let code = codes[dice(16)]; Event::Key(Press { code, c: ['\0', ' ', 'q', '\x01', '\x18', '\x03'][dice(6)], shift: dice(2) == 0, ctrl: dice(4) == 0, alt: dice(9) == 0, again: dice(5) == 0 }) }
            };
            ui.hear(e, &mut f);
            if dice(2) == 0 {
                ui.draw(&mut f);
                let first = ui.canvas.px.clone();
                assert_eq!(first.len(), (ui.canvas.w * ui.canvas.h) as usize);
                if !odd { ui.draw(&mut f); assert!(first == ui.canvas.px, "{round}"); }
            }
        }
    }
}
