//! User rooms, rights and their maps (`system/kernel/src/rooms.rs`), without QEMU. What Linux does is from user_namespaces(7) and capabilities(7).
extern crate alloc;
#[path = "../system/kernel/src/rooms.rs"]
#[allow(dead_code)]
mod rooms;
use rooms::*;
use std::rc::Rc;

fn full(u: &Rc<Users>) -> Who { Who { users: u.clone(), now: ALL } }
fn none(u: &Rc<Users>) -> Who { Who { users: u.clone(), now: 0 } }
/// A room with both maps, in which programs are called this.
fn mapped(up: &Rc<Users>, inside: u32, outside: u32) -> Rc<Users> {
    let r = Users::within(up).unwrap();
    let (me, line) = (full(&r), format!("{inside} {outside} 1\n"));
    r.write(GROUPS, &me, &me, 0, b"deny").unwrap();
    r.write(GROUP, &me, &me, 0, line.as_bytes()).unwrap();
    r.write(USER, &me, &me, 0, line.as_bytes()).unwrap();
    r
}

#[test]
fn a_map_is_one_line() {
    for (text, want) in [("0 0 1", Some((0, 0))), ("1000 0 1\n", Some((1000, 0))), ("  7\t8   1 \n", Some((7, 8))), ("4294967294 0 1", Some((4294967294, 0))),
        ("", None), ("\n", None), ("0 0", None), ("0 0 0", None), ("0 0 2", None), ("0 0 4294967295", None), ("0 0 1\n1 1 1\n", None), ("0 0 1\n\n", None), ("0 0 1 1", None), ("0 0 1x", None), ("-1 0 1", None), ("4294967295 0 1", None),
        ("0 4294967295 1", None), ("4294967296 0 1", None), ("99999999999999999999999 0 1", None), ("+0 0 1", None), ("0x0 0 1", None), ("0 0 1\0", Some((0, 0))), ("0 0\0 1", None), ("\u{e4} 0 1", None)] {
        assert_eq!(line(text.as_bytes()), want, "{text:?}");
    }
    // Whatever comes, it answers.
    let mut x = 1u32;
    for _ in 0..200_000 {
        let b: Vec<u8> = (0..x % 24).map(|_| { x = x.wrapping_mul(1664525).wrapping_add(1013904223); b"0123456789 \n\t-\xFFa"[(x >> 16) as usize % 16] }).collect();
        line(&b);
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
    }
}
#[test]
fn who_may_write_a_map() {
    let out = Users::outermost();
    assert_eq!((out.user(), out.group(), out.text(USER, &out)), (0, 0, "         0          0 4294967295\n".into()));
    assert_eq!(out.write(USER, &full(&out), &full(&out), 0, b"0 0 1"), Err(1));
    let a = Users::within(&out).unwrap();
    assert_eq!((a.user(), a.group(), a.text(USER, &a), a.text(GROUPS, &a)), (NOBODY, NOBODY, "".into(), "allow\n".into()));
    let w = |o: &Who, w: &Who, which, at, t: &[u8]| a.write(which, o, w, at, t);
    let (me, maker, b) = (full(&a), none(&out), Users::within(&out).unwrap());
    // Who gave up the right, who is in the room beside it, and either of the two who opened and wrote.
    for (o, by) in [(&none(&a), &me), (&me, &none(&a)), (&full(&b), &me), (&me, &full(&b)), (&none(&a), &none(&a))] { assert_eq!(w(o, by, USER, 0, b"0 0 1"), Err(1)); }
    assert_eq!([w(&me, &me, USER, 1, b"0 0 1"), w(&me, &me, USER, 0, &[b' '; 4096]), w(&me, &me, USER, 0, b"0 0 2"), w(&me, &me, USER, 0, b"5 1 1")], [Err(22), Err(22), Err(22), Err(1)]);
    // The one for groups only once that call is given up, and then there is no way back.
    assert_eq!(w(&me, &me, GROUP, 0, b"0 0 1"), Err(1));
    assert_eq!([&b"no"[..], b"", b"denyx", b"deny x", b"deny    "].map(|t| w(&me, &me, GROUPS, 0, t)), [Err(22); 5]);
    assert_eq!([w(&me, &me, GROUPS, 0, b"allow"), w(&me, &me, GROUPS, 0, b"deny\n"), w(&me, &me, GROUPS, 0, b"allow"), w(&me, &me, GROUPS, 0, b"deny")], [Ok(()), Ok(()), Err(1), Ok(())]);
    assert_eq!(a.text(GROUPS, &out), "deny\n");
    // From outside, by whom it belongs to, without a right.
    assert_eq!([w(&maker, &maker, GROUP, 0, b"6 0 1"), w(&maker, &maker, GROUP, 0, b"6 0 1"), w(&me, &me, USER, 0, b"5 0 1\n"), w(&me, &me, USER, 0, b"5 0 1\n")], [Ok(()), Err(1), Ok(()), Err(1)]);
    assert_eq!((a.user(), a.group()), (5, 6));
    // The number outside is the one that the reader knows.
    assert_eq!([a.text(USER, &a), a.text(USER, &out), a.text(USER, &b)], ["         5          0          1\n", "         5          0          1\n", "         5 4294967295          1\n"]);
}
#[test]
fn rooms_in_rooms() {
    let out = Users::outermost();
    let a = Users::within(&out).unwrap();
    assert_eq!(Users::within(&a).err(), Some(1), "before its own map");
    let a = mapped(&out, 1000, 0);
    let b = mapped(&a, 65534, 1000);
    assert_eq!((b.user(), b.text(GROUPS, &b)), (65534, "deny\n".into()), "denied is handed on");
    let c = Users::within(&b).unwrap();
    assert_eq!(c.write(USER, &full(&c), &full(&c), 0, b"0 1000 1"), Err(1), "not the number there");
    // Rights: in the room itself those one has, in a room below all, in none beside or above.
    assert!(full(&b).may(&b, ADMIN) && !none(&b).may(&b, ADMIN) && none(&b).may(&c, ADMIN) && none(&out).may(&c, ADMIN) && !full(&b).may(&a, ADMIN) && !full(&b).may(&out, ADMIN) && !full(&c).may(&mapped(&b, 1, 65534), ADMIN));
    assert!(!none(&out).may(&out, ADMIN));
    let mut deep = out.clone();
    let mut n = 0;
    let why = loop { match Users::within(&deep) { Err(e) => break e, Ok(r) => { n += 1; assert!(n < 100, "there is no end to it"); r.write(GROUPS, &full(&r), &full(&r), 0, b"deny").unwrap(); for m in [USER, GROUP] { r.write(m, &full(&r), &full(&r), 0, b"0 0 1").unwrap(); } deep = r; } } };
    assert_eq!((n, why), (32, 28));
}
#[test]
fn rights_go_with_the_program() {
    let out = Users::outermost();
    let some = Rights { has: 0b1110, now: 0b0110, heirs: 0 };
    // Without its own number for user 0 a program starts another one with none.
    let a = mapped(&out, 1000, 0);
    assert_eq!(Rights::ALL.started(&a, false), Rights { has: 0, now: 0, heirs: 0 });
    let zero = mapped(&out, 0, 0);
    assert_eq!([some.started(&zero, false), some.started(&zero, true)], [Rights::ALL, Rights { has: 0b1110, now: 0b1110, heirs: 0 }], "bound: never more than before");
    assert_eq!(Rights::NONE.started(&out, false), Rights::NONE, "nobody is an administrator outside before 50");
    // Down is always possible, up never.
    let set = |has, now, heirs| some.set(Rights { has, now, heirs });
    assert_eq!([set(0b1110, 0b1110, 0), set(0, 0, 0), set(0b0010, 0b0010, 0b1000), set(0b1111, 0, 0), set(0b0010, 0b0110, 0), set(0b1110, 0, 1)].map(|r| r.is_ok()), [true, true, true, false, false, false]);
}
#[test]
fn numbers_in_rooms() {
    let out = Numbers::outermost();
    // Outside a number is itself, whatever it is.
    for n in [1, 7, i32::MAX] { assert_eq!((out.shown(n), out.meant(n)), (n, Some(n))); }
    assert_eq!((out.shown(0), out.meant(0), out.meant(-5)), (0, None, None));
    let (a, b) = (Numbers::within(&out).unwrap(), Numbers::within(&out).unwrap());
    let deep = Numbers::within(&a).unwrap();
    for (room, n) in [(&a, 10), (&b, 11), (&a, 12), (&deep, 13), (&a, 14), (&deep, 20)] { room.enter(n); }
    // Each room counts from 1, and a deeper one's programs have a number in those round it too.
    assert_eq!([10, 11, 12, 13, 14, 20].map(|n| a.shown(n)), [1, 0, 2, 3, 4, 5]);
    assert_eq!([10, 11, 12, 13, 14, 20].map(|n| deep.shown(n)), [0, 0, 0, 1, 0, 2]);
    assert_eq!([1, 2, 3, 4, 5, 6, 0, -1, i32::MIN].map(|n| a.meant(n)), [Some(10), Some(12), Some(13), Some(14), Some(20), None, None, None, None]);
    assert_eq!((b.meant(1), b.meant(2), deep.meant(1), deep.meant(2), deep.meant(3)), (Some(11), None, Some(13), Some(20), None));
    assert_eq!([(&out, &out), (&out, &deep), (&a, &a), (&a, &deep), (&deep, &a), (&a, &b), (&b, &deep), (&a, &out)].map(|(x, y)| x.holds(y)), [true, true, true, true, false, false, false, false]);
    // Number 1 is the first that came, and stays it.
    assert_eq!((out.first(), a.first(), b.first(), deep.first()), (None, Some(10), Some(11), Some(13)));
    let mut r = out.clone();
    for n in 0..32 { r = Numbers::within(&r).unwrap_or_else(|e| panic!("{n}: {e}")); r.enter(100 + n); }
    assert_eq!((Numbers::within(&r).err(), r.shown(131), r.shown(130)), (Some(28), 1, 0));
}
#[test]
fn numbers_are_never_used_again_and_not_kept_for_ever() {
    let (out, mut outer) = (Numbers::outermost(), 0);
    let a = Numbers::within(&out).unwrap();
    // One in a hundred is still there: a leader of a group, say.
    let stays = |n: i32| n % 100 == 1;
    for n in 1..=200_000 {
        // Others start programs meanwhile.
        outer += 1 + n % 3;
        a.enter(outer);
        assert_eq!((a.shown(outer), a.meant(n)), (n, Some(outer)));
        a.tidy(&stays);
        if n > 500 { assert!(a.kept() < 2 * outer as usize / 100 + 3 * RECENT as usize + 2, "{n}: {}", a.kept()); }
    }
    assert_eq!((a.shown(outer - 1), a.shown(outer)), (if (200_000 % 3) == 0 { 199_999 } else { 0 }, 200_000));
    assert!(a.kept() < 12_000 && a.shown(1) == 0 && a.first() == Some(2), "{} {:?}", a.kept(), a.first());
}
/// As many as nearly fill the list go on living, and for each that ends another begins. Going through all of them at each one would be 24 million looks.
#[test]
fn a_full_list_is_not_tidied_at_each_new_number() {
    let a = Numbers::within(&Numbers::outermost()).unwrap();
    let (looks, living) = (std::cell::Cell::new(0u64), 8_190);
    for n in 1..=living + 3_000 {
        // As the kernel does it before each.
        if a.grows().next().is_some() { a.tidy(&|m| { looks.set(looks.get() + 1); m > n - living }); }
        a.enter(n);
        assert_eq!(a.meant(n), Some(n));
    }
    assert!(looks.get() < 100_000, "{}", looks.get());
}
