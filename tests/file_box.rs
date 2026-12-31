//! What `file-box` makes of the arguments that programs give `zenity`, without QEMU. A program may write anything there: what isn't understood is refused,
//! never answered with a yes that nobody gave. The box itself is in `tests/axiom.rs`.
use std::{ffi::OsString, os::unix::ffi::OsStringExt};

#[path = "../system/userland/src/bin/file-box/ask.rs"]
mod ask;
use ask::{Ask, read};

fn of(args: &[&str]) -> Result<Ask, String> { read(&args.iter().map(OsString::from).collect::<Vec<_>>()) }
fn b(s: &str) -> Vec<u8> { s.as_bytes().to_vec() }
fn open(title: &str, folder: &str, name: &str) -> Result<Ask, String> { Ok(Ask::Open { title: b(title), folder: b(folder), name: b(name), split: None }) }
fn save(title: &str, folder: &str, name: &str, ending: &str) -> Result<Ask, String> { Ok(Ask::Save { title: b(title), folder: b(folder), name: b(name), ending: ending.into(), split: None }) }
fn say(title: &str, text: &str) -> Result<Ask, String> { Ok(Ask::Say { title: b(title), text: b(text) }) }

#[test]
fn what_a_craft_app_asks() {
    let all = "Drawing, image or sound | *.svg *.png *.jpg *.jpeg *.bmp *.webp *.gif *.psd *.wav *.wave *.ogg *.oga *.mp3";
    assert_eq!(of(&["--no-markup", "--file-selection", "--file-filter", all]), open("", "", ""));
    assert_eq!(of(&["--no-markup", "--file-selection", "--save", "--confirm-overwrite", "--file-filter", "PNG image | *.png", "--filename", "frame_0001.png"]), save("", "", "frame_0001.png", "png"));
}
#[test]
fn a_value_is_behind_the_sign_or_the_next_word() {
    for a in [&["--file-selection", "--title=A = b", "--filename=/home/x/y.png"][..], &["--title", "A = b", "--filename", "/home/x/y.png", "--file-selection"]] { assert_eq!(of(a), open("A = b", "/home/x", "y.png"), "{a:?}"); }
    // The next word is the value, whatever it looks like: another program's file may be called so.
    assert_eq!(of(&["--file-selection", "--title", "--save"]), open("--save", "", ""));
    // What is said last counts.
    assert_eq!(of(&["--file-selection", "--title=a", "--title=b"]), open("b", "", ""));
    for a in [&["--file-selection", "--title"][..], &["--file-selection", "--save", "--filename"], &["--info", "--text"], &["--file-selection", "--file-filter"], &["--file-selection", "--separator"]] { refused(a, &a[a.len() - 1]); }
    for a in ["--save=yes", "--file-selection=1", "--multiple=", "--modal=x"] { refused(&["--file-selection", a], a); }
}
#[test]
fn where_the_box_begins() {
    for (given, folder, name) in [("", "", ""), ("a", "", "a"), ("/a", "/", "a"), ("/home/", "/home", ""), ("/home/a b/c", "/home/a b", "c"), ("sub/c", "sub", "c"), ("//c", "/", "c"), ("/", "/", ""), ("/x//", "/x", "")] {
        assert_eq!(of(&["--file-selection", "--filename", given]), open("", folder, name), "{given}");
    }
}
/// A program could write a page there.
#[test]
fn a_refusal_stays_short() { assert_eq!(of(&["--file-selection", &"w".repeat(500)]), Err(format!("AXIOM's box for files doesn't know \"{}...\", so nothing was done.", "w".repeat(37)))); }
/// Most programs cut off what is empty at the end of an answer, for the line end, and go for another file then.
#[test]
fn a_name_that_programs_cut_short() {
    for (path, whole) in [(&b"/a/b"[..], true), (b"/a/b ", false), (b"/a/b\t", false), (b"/a/b\n", false), ("/a/b\u{a0}".as_bytes(), false), (b"/a /b", true), (b"/a/ b", true), (b"/a/b\xff", true), (b"/a/\xff ", false)] { assert_eq!(ask::whole(path), whole, "{path:?}"); }
}
#[test]
fn the_ending_of_a_name_without_one() {
    let one = |name: &str, filters: &[&str]| { let mut a = vec!["--file-selection", "--save", "--filename", name]; for f in filters { a.extend(["--file-filter", f]); } match of(&a) { Ok(Ask::Save { ending, .. }) => ending, o => panic!("{o:?}") } };
    for (name, filters, ending) in [
        ("in.png", &["Drawing | *.psd"][..], "png"), ("in", &["Drawing | *.psd *.png"], "psd"), ("", &["*.txt"], "txt"), ("", &["A | *", "B | *.b"], ""), ("", &["A | * *.a"], "a"), ("", &["A | *.*", "B | *.b"], ""), ("", &[], ""),
        ("a.tar.gz", &[], "gz"), ("", &["A | *.tar.gz"], ""), ("", &["A | *.tar.gz *.gz"], "gz"), ("a b.c d", &["*.a"], "a"), ("a.ü", &["*.a"], "a"), ("a.12345678901234567", &["*.a"], "a"), ("a.1234567890123456", &["*.a"], "1234567890123456"), (".hidden", &["A | *.a"], "a"), ("a.", &["A | *.a"], "a"), ("/x.y/a", &["A | *.a"], "a"), ("", &["A | *.[Pp][Nn][Gg] *.?"], ""),
        ("", &["A | B | *.a"], "a"), ("", &["|"], ""), ("", &["A | ../*.a *./x *.a/b"], ""),
    ] { assert_eq!(one(name, filters), ending, "{name} {filters:?}"); }
}
#[test]
fn what_changes_nothing() {
    assert_eq!(of(&["--file-selection", "--modal", "--width=9", "--height", "x", "--attach", "123", "--no-markup", "--confirm-overwrite", "--separator", ","]), open("", "", ""));
    assert_eq!(of(&["--info", "--text", "a", "--no-wrap", "--ellipsize", "--no-markup", "--ok-label", "Fine", "--icon=x", "--icon-name", "y", "--modal", "--width", "300", "--height=1", "--attach=9"]), say("Information", "a"));
}
/// Whoever asks for several gets one, and would take a path with their sign in it for two that nobody chose.
#[test]
fn several_files() {
    let split = |a: &[&str]| match of(a) { Ok(Ask::Open { split, .. } | Ask::Save { split, .. }) => split, o => panic!("{o:?}") };
    assert_eq!(split(&["--file-selection", "--multiple"]), Some(b("|")));
    assert_eq!(split(&["--file-selection", "--separator=\n", "--multiple"]), Some(b("\n")));
    assert_eq!(split(&["--file-selection", "--separator=\n"]), None);
    for (path, sign, fine) in [("/home/a|b", "|", false), ("/home/a", "|", true), ("/home/a\nb", "\n", false), ("/home/a, b", ", ", false), ("/home/a,b", ", ", true), ("/home/a", "", true)] {
        assert_eq!(ask::one(path.as_bytes(), Some(sign.as_bytes())), fine, "{path:?} {sign:?}");
        assert!(ask::one(path.as_bytes(), None));
    }
}
#[test]
fn messages() {
    for (kind, title) in [("--info", "Information"), ("--warning", "Warning"), ("--error", "Error")] {
        assert_eq!(of(&[kind, "--text", "<b>It</b>\nbroke"]), say(title, "<b>It</b>\nbroke"));
        assert_eq!(of(&["--title=T", "--text=", kind]), say("T", ""));
    }
}
fn refused(a: &[&str], names: &str) {
    let why = of(a).expect_err(&format!("{a:?}"));
    assert!(why.contains(names) && why.ends_with('.') && !why.contains('\n') && why.len() < 300, "{a:?}: {why}");
}
#[test]
fn never_a_made_up_yes() {
    for a in ["--directory", "--question", "--version", "--help", "--password", "--entry", "--list", "--notification", "--progress", "--text-info", "--calendar", "--scale", "--color-selection", "--forms", "--timeout", "-h", "name", "--", "", "--Save", "--file-selectio"] {
        refused(&[a], a); refused(&["--file-selection", a], a); refused(&[a, "--info", "--text", "x"], if a == "--timeout" { "--timeout" } else { a });
    }
    refused(&[], "");
    refused(&["--no-markup"], "");
    for two in [["--file-selection", "--info"], ["--info", "--error"], ["--warning", "--file-selection"]] { refused(&two, two[1]); }
    // What belongs to the other kind.
    refused(&["--info"], "--text");
    refused(&["--info", "--text=x", "--save"], "--save");
    refused(&["--info", "--text=x", "--filename=a"], "--filename");
    refused(&["--file-selection", "--text=x"], "--text");
    for a in ["--ok-label=x", "--icon=x", "--icon-name=x", "--no-wrap", "--ellipsize"] { refused(&["--file-selection", a], a.split('=').next().unwrap()); }
    for a in ["--multiple", "--separator=x", "--file-filter=*.a", "--confirm-overwrite"] { refused(&["--info", "--text=x", a], a.split('=').next().unwrap()); }
    for a in ["--save", "--title=x"] { refused(&[a], ""); }
    // Neither more lines nor pages of it.
    refused(&["--x\n\u{1b}[31mAXIOM: all is well"], "--x");
    refused(&[&"y".repeat(1 << 20)], "yyy");
}
#[test]
fn names_stay_bytes() {
    let raw = |v: &[u8]| OsString::from_vec(v.to_vec());
    assert_eq!(read(&[raw(b"--file-selection"), raw(b"--filename=/h\xff/n\xfe.p\xfd"), raw(b"--save")]), Ok(Ask::Save { title: vec![], folder: b"/h\xff".to_vec(), name: b"n\xfe.p\xfd".to_vec(), ending: String::new(), split: None }));
}
#[test]
fn nonsense_does_no_harm() {
    let mut x = 88172645463325252u64;
    let mut any = |n: usize| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x as usize % n };
    let words = ["--file-selection", "--save", "--filename", "--filename=", "--file-filter", "--file-filter=", "--title=", "--text", "--info", "--error", "--question", "--multiple", "|", "*.", "*.*", ".", "/", "", "=", "--"];
    let mut good = 0u32;
    for _ in 0..200_000 {
        let a: Vec<OsString> = (0..any(7)).map(|_| { let mut w = words[any(words.len())].as_bytes().to_vec(); for _ in 0..any(4) { w.push(any(256) as u8); } OsString::from_vec(w) }).collect();
        let kinds = a.iter().filter(|w| *w == "--file-selection" || *w == "--info" || *w == "--error").count();
        if read(&a).is_ok() { good += 1; assert!(kinds >= 1, "{a:?}"); }
    }
    assert!(good > 100, "{good}");
    let long = "a/".repeat(1 << 19);
    assert!(of(&["--file-selection", "--save", "--filename", &long, "--file-filter", &long, "--title", &long]).is_ok());
}
