//! Runs programs that weren't written for AXIOM. Each has a `.expect` file saying how to start it
//! and what it should do; docs/BUILD_AND_TEST.md, "Outside programs", has the details.
mod common;
use common::*;

#[test] fn linux() { outside("linux"); }
#[test] fn windows() { outside("windows"); }
#[test] fn dos() { outside("dos"); }
#[test] fn cxx() { outside("cxx"); }
#[test] fn wasm() { outside("wasm"); }
#[test] fn packages() { outside("packages"); }

#[test]
fn an_expect_file_is_read_line_by_line() {
    let e = expect("t", "# from somewhere\n\nfrom: /usr/bin/rg\nargs: -e \"two words\" \"\" x\"y z\"\nstdin: a: b\nexit: 3\ncontains: one\ncontains: two\nlacks: bad\nsame-as-here: yes\nneeds: 9\n").unwrap();
    let s = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(e, Expect { from: Some("/usr/bin/rg".into()), args: s(&["-e", "two words", "", "xy z"]), stdin: Some("a: b".into()), exit: 3, contains: s(&["one", "two"]), lacks: s(&["bad"]), same: true, needs: Some(9) });
    for (text, why) in [("exit: 0\ncontain: x", "t line 2: there's no such line: contain: x"), ("hello", "t line 1: there's no name with a colon: hello"), ("args: \"a", "t line 1: a quote was never closed: args: \"a"), ("exit: no", "t line 1: that isn't a number: exit: no"), ("same-as-here: maybe", "t line 1: it has to be yes or no: same-as-here: maybe")] {
        assert_eq!(expect("t", text).unwrap_err(), why);
    }
}

#[test]
fn a_program_that_misbehaves_is_named() {
    let e = |t: &str| expect("t", t).unwrap();
    let text = "Starting AXIOM...\n@@start a\n@@exit 0\nhello\n@@errors\noops\n@@end\n@@start b\nstuck here";
    assert_eq!(judge("a", text, &e("contains: hello\ncontains: oops"), Some("hello\n")), Ok(()));
    for (name, want, here, why) in [("a", "exit: 1", None, "exit code 0, not 1"), ("a", "contains: bye", None, "missing: bye"), ("a", "lacks: oops", None, "printed: oops"), ("a", "", Some("hi\n"), "this computer prints:\nhi"),
        ("b", "", None, "started and never finished"), ("c", "", None, "not reached")] {
        let got = judge(name, text, &e(want), here).unwrap_err();
        assert!(got.starts_with(why), "{got}");
    }
}

#[test]
fn the_report_groups_what_was_asked_for() {
    let text = "[axiom] node asked for unknown system call 425\n@@start es\n[asked for GetThing, not there]\n@@end\nhalf a line[axiom] curl was refused system call 283\n[axiom] python3 was refused system call 283\n[axiom] git was told yes to system call 73, which does nothing\nold.exe needs the Windows function Beep (from kernel32), which AXIOM doesn't have yet.\n[axiom] node asked for unknown system call 425\n";
    assert_eq!(report(&asked_for(text)), "AXIOM was asked for these and doesn't have them:

  Linux system calls AXIOM doesn't know
    425 io_uring_setup                       asked by: node

  Linux system calls AXIOM knows and refuses
    283 timerfd_create                       asked by: curl, python3

  Linux system calls AXIOM says yes to without doing them
     73 flock                                asked by: git

  Windows functions
    Beep (from kernel32)                     asked by: old.exe

  Windows functions looked up while running
    GetThing                                 asked by: es
");
}
