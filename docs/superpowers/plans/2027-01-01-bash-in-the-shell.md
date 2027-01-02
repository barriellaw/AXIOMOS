# Bash in AXIOM's Shell: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

> **Not to be started yet.** The owner said on 2027-01-01 that this is still being designed. When they say that it may begin: subagent-driven, which they chose the same day.

**Goal:** Whatever bash understands works at AXIOM's prompt, by the real bash, and nothing that works there today is lost.

**Architecture:** AXIOM's shell keeps the window's terminal and its line editor. Bash runs behind it on a pseudo-terminal of its own, gets each finished text by a key binding, and prints hidden marks that say when a text begins and ends. All reading of marks is in one file without system calls; all passing on is in another that runs the same on Linux, so most tests need no QEMU.

**Tech Stack:** Rust 1.98.1 (static Linux programs, `std`, C functions declared by hand as `shell.rs` does), this computer's bash 5.2, QEMU for the tests in AXIOM.

**Spec:** `docs/specs/118-bash-in-the-shell.md`. Read it whole first: where this plan says "as the spec says under X", the exact rules are there and count.

## Global Constraints

- `AGENTS.md` holds for every task: dense style, a `//!` header in each file, plain words in whatever a person sees, files staged by name, never `git add -A`.
- Bash starts as `/bin/bash --noprofile --rcfile /axiom/start.bash -i`. `start.bash` is the text in the spec, letter for letter, until a task here adds to it.
- Marks are `ESC ] 77 ; key ; word ; ... BEL` and are never shown. What looks like the beginning of one is held for 100 ms at most. One longer than 64 KB isn't a mark.
- At most 64 KB of output is held; then the program that prints waits.
- No mark within 10 seconds: `Bash didn't start, so only simple commands work here.`
- Bash gone without `leaving`: `Bash ended while it ran that line (code 1). Its variables and functions are gone.`
- Nothing in `answer.rs` or `history.rs` may panic, loop for ever, make a system call or take memory because bash or a program says so.
- Nothing in `__ax_do` may use bash's `read`. Names in `start.bash` begin with `__ax`, except `exit`, `programs`, `poweroff`, `restart`, `help`, `command_not_found_handle`.
- `/axiom/shell FILE`, `-c TEXT` and lines from a pipe stay as they are: every `--script` stands on them.
- Opening a Terminal takes no longer than before; the first line at most 100 ms more, each later one at most 20 ms.
- `tests/docs.rs` counts `thread::sleep` in `tests/`, also in `tests/bash.rs`: tests in a window wait for a state, or use `Remote::pass` and say why; those in `tests/bash.rs` wait by `poll` on their terminal, with a time limit.
- A program that only a test in a window needs goes into `/bin` or `/home`, never `/programs`: each one there is a line of the menu, and `TERMINAL` counts lines from below.
- `save-build.sh` runs only when the owner asks. The website is published only when the owner asks.

**Each stage** is a branch of its own: `git worktree add ../AXIOM_OS-spec-118 -b spec-118-stage-N dev`. Before building, a fresh agent reads the spec for that stage (`docs/specs/README.md`, "From a stage to a commit", step 3). It ends with step 7 there: bring in `dev`, whole `cargo test`, the status lines, the four closing lines in the message. **Ask the owner before each merge into `dev`.** Stage 1 can begin once `docs-118-119`, which holds the spec and this plan, is in `dev`.

## Review Focus

Likely to bite a person, and not in the spec's own list of tests:

1. **Output without a line end** (`printf hi`, many answers from a website): it stays readable, and the prompt begins on the next line. Today's editor wipes it. Task 6.
2. **The window changes its size** while `less` runs, or while nothing does: the program draws for the new size. Task 6.
3. **The window is closed while a program runs:** bash and the program are gone, and so is the folder in `/tmp`. Task 6.
4. **Control+C at endless output** (`yes`): the prompt is back within a second. Task 5.
5. **A folder whose name isn't text** (`cd $'\xff'`): prompt, completion and the next line work there. Task 6.

## Files

| File | What it is for |
|---|---|
| `system/userland/src/bin/shell/main.rs` | Today's `shell.rs`: the prompt, the editor, the finder, and everything for disks without bash |
| `system/userland/src/bin/shell/answer.rs` | **new**. Marks, requests, what bash's words mean. No system calls |
| `system/userland/src/bin/shell/bash.rs` | **new**. `Kept`: the inner terminal, bash on it, passing both ways. Uses only `std`, C functions and `crate::answer`, never `userland`, so that `tests/bash.rs` can include it |
| `system/userland/src/bin/shell/history.rs` | **new**, in stage 3. The text of the history file. No system calls. Not in the spec's table: add it there |
| `system/userland/src/bin/shell/start.bash` | **new**. What the kept bash reads first |
| `tests/bash.rs` | **new**. Includes `answer.rs`, `bash.rs` and `history.rs` by `#[path]` at its root, and uses this computer's `/bin/bash` |

---

# Stage 1: the kept bash at a terminal

Until Task 11 no disk has bash on it. Tests that need it bring `("/bin/bash", Path::new("/usr/bin/bash"))`.

### Task 1: The shell gets a folder

**Files:**
- Move: `system/userland/src/bin/shell.rs` → `system/userland/src/bin/shell/main.rs`
- Modify: `AGENTS.md:417`, `docs/EXTENDING.md:227`, and the "Where it goes" tables of the specs that aren't built and name the old place (47, 50, 57, 75, 107)

**Interfaces:**
- Produces: the folder in which Tasks 4 to 13 work. Behaviour is unchanged.

- [ ] **Step 1:** `git mv` the file, and give the `#[path]` in its line 4 one `../` more: `../../../../kernel/src/name.rs`.
- [ ] **Step 2:** Change the places named above. `git grep -n 'bin/shell\.rs'` then finds only built specs and 118 itself.
- [ ] **Step 3:** Run `cargo test --test axiom shell` and `cargo test --test axiom a_line_that_fails_leaves_the_shell_in_front`, then `cargo test --test docs`. Expected: PASS.
- [ ] **Step 4:** Commit: `118: the shell gets a folder of its own`.

### Task 2: The kernel knows a program that passes keys on, and a device has one number

**Files:**
- Modify: `system/kernel/src/sys.rs:345-348` (`meta_open`), `:553-580` (`poll`)
- Modify: `system/kernel/src/tty.rs:53-75` (`Tty`), `system/kernel/src/desktop.rs:1566` (`windows`)
- Modify: `system/userland/src/bin/jobs.rs:471-486` (a new part, `passes`), `system/userland/src/bin/files.rs` (a new line)
- Test: `tests/axiom.rs`

**Interfaces:**
- Produces: `poll` with `IN | 2` (`PRI`) by a holder of a pseudo-terminal's controlling end doesn't count as waiting. `Tty::passes: RefCell<Option<(u64, Weak<Tty>)>>`: the round of such a poll, and the inner terminal. `facts passes PROGRAM ARGUMENTS...`: runs a program on an inner terminal and passes everything on, 64 KB at most at a time, and ends with its code.

- [ ] **Step 1: Write `facts passes`.** The window's terminal is set to pass all, the inner one gets its size, and one `poll` asks both for `IN | PRI`.

- [ ] **Step 2: Write the failing tests**

```rust
/// A shell that passes keys on waits for them all the time. Only the program behind it says whether the Terminal waits (118).
#[test]
fn a_terminal_in_a_terminal_waits_when_its_program_does() {
    if !ready() || !tools() { return; }
    let data = save_disk("passes", 1024);
    let mut d = desk_with("passes", &data, &[("/bin/facts", &fs::read(axiom_host::JOBS).unwrap())]);
    d.menu(TERMINAL);
    d.r.until_waits();
    d.keys("f a c t s spc p a s s e s spc b u s y b o x spc s h ret");
    d.r.until_waits();
    let at = Instant::now();
    d.keys("s l e e p spc 2 ret");
    d.r.until_waits();
    assert!(at.elapsed() >= Duration::from_secs(2), "it counted as waiting while sleep ran");
    d.keys("e x i t ret");
    d.r.until_waits();
    d.menu(0);
    d.off("a terminal in a terminal");
    let _ = fs::remove_file(data);
}
#[test]
fn a_device_has_one_number() {
    if !ready() || !Path::new("/usr/bin/bash").exists() { return; }
    let t = inside("one-number", "/programs/files numbers\n/programs/bash -c 'set -C; echo x > /dev/null && echo fine'\n",
        &[("/programs/files", Path::new(axiom_host::FILES)), ("/programs/bash", Path::new("/usr/bin/bash"))]);
    has(&t, &["/dev/null: one number\n", "/dev/tty: one number\n", "fine\n"]);
}
```

`files numbers` prints, for each of the two, `one number` when `stat` of the name and `fstat` of the opened file agree in `st_ino`, `st_rdev` and the kind, and otherwise both sets.

- [ ] **Step 3:** Run both. Expected: the first FAILS with "it counted as waiting while sleep ran", the second without `one number`.
- [ ] **Step 4: Implement.**
  - `poll`: when an entry asks for `2` beside `IN` and its file is a `What::Master`, nothing in this call is `waited_for`; instead the caller's own terminal notes `(driven::round(), the inner Tty)` in `passes`.
  - `windows`: a Terminal waits when `looked` is this round, as today, or when `passes` is of this round, the inner `looked` is this round, and neither terminal has anything unread (`pending() == 0` for both, `printed() == 0` for the inner one).
  - `meta_open`: for `Dev`, `Master`, `Voice` and a `Tty` that is no pseudo-terminal, look up `o.path` as a `Way` and answer `meta` of that node if it is a device; otherwise what is there today.
- [ ] **Step 5:** Run both again, then `cargo test --test axiom terminal` and `cargo test --test driven`. Expected: PASS.
- [ ] **Step 6:** Commit: `118: a Terminal waits when the program behind the shell does; devices have one number`.

### Task 3: The gate, before the rest is built

The spec: no less than half of today's speed, and `vim`, `less` and `tmux` usable. "If that can't be had, stop and say so." The relay of Task 2 is enough to find out.

**Files:**
- Test: `tests/axiom.rs`

**Interfaces:**
- Produces: `fn seconds_for(d: &mut Desk, before: &str) -> f64`, used again in Task 7. `before` is what is typed in front of the program.

- [ ] **Step 1: Write the measurement**, `#[ignore]` because a busy computer makes it wrong:

```rust
/// 50 MB of text through one terminal and through two (118). By hand: cargo test --test axiom how_fast_output_passes -- --ignored --nocapture
#[test]
#[ignore]
fn how_fast_output_passes() {
    let text = "a line of text with a number in it, as programs print them: 1234567890\n".repeat(50_000_000 / 71);
    let data = save_disk("speed", 1024);
    let mut d = desk_with("speed", &data, &[("/bin/facts", &fs::read(axiom_host::JOBS).unwrap()), ("/home/long", text.as_bytes())]);
    d.menu(TERMINAL);
    d.r.until_waits();
    let _ = seconds_for(&mut d, ""); // the first one reads it from the disk
    let (one, two) = (seconds_for(&mut d, ""), seconds_for(&mut d, "f a c t s spc p a s s e s spc "));
    println!("one terminal {one:.2} s, two {two:.2} s: {:.0} %", one / two * 100.0);
    assert!(one / two >= 0.5);
}
```

`seconds_for` types `busybox cat /home/long`, and counts from Enter until `until_waits`.

- [ ] **Step 2:** Run it three times on a computer that does nothing else. Expected: at least 50 % each time. Write the numbers into the commit.
- [ ] **Step 3:** Start `vim.tiny`, `less /home/long` and `tmux` in a window first without the relay. `tmux` has never been tried in a window (`docs/STATUS.md`), and needs `TERMINFO` to lead to a copy of `/usr/share/terminfo`. What fails already here is no failure of the gate: write it under "Known gaps", and tell the owner. Then start `facts passes` with each of them. `keep_picture` after opening, after a page down, and after leaving, both times. Look at all pairs: same picture, apart from the clock in `tmux`.
- [ ] **Step 4:** Commit: `118: two terminals, one inside the other: how fast, and how it looks`. **If Step 2 or 3 fails: stop here, and tell the owner the numbers and what differs.**

### Task 4: `answer.rs`, which reads what bash says

**Files:**
- Create: `system/userland/src/bin/shell/answer.rs`, `tests/bash.rs`
- Modify: `AGENTS.md` (a line for `tests/bash.rs` in the map and under Commands)

**Interfaces:**
- Produces:

```rust
pub const LONGEST: usize = 64 << 10;
pub enum Word { Begun, Ended(u64), Ready, Here, Refused, Leaving }
/// `place`: the folder, without bash's quotes. None where the mark has none.
pub struct Mark { pub word: Word, pub line: u64, pub code: u8, pub place: Option<Vec<u8>> }
pub enum Piece { Show(Vec<u8>), Mark(Mark) }
pub struct Finder;
impl Finder {
    pub fn new(key: &str) -> Finder;
    pub fn take(&mut self, b: &[u8]) -> Vec<Piece>;
    pub fn holds(&self) -> bool;               // a beginning that isn't clear yet
    pub fn give_up(&mut self) -> Vec<u8>;      // after 100 ms: it was text
}
pub fn unquoted(b: &[u8]) -> Option<Vec<u8>>;  // what ${PWD@Q} wrote: '...' with '\'' and $'...'
pub fn request(word: &str, line: u64, text: &[u8]) -> Option<Vec<u8>>; // None: a zero byte in it
pub fn braced(text: &[u8]) -> Cow<[u8]>;
pub fn refusal(drawn: &[u8]) -> &[u8];         // from the first "bash: " on
/// What a program left behind in the terminal, by what was passed on.
#[derive(Default)] pub struct Left;
impl Left {
    pub fn see(&mut self, shown: &[u8]);
    pub fn undo(&mut self) -> Vec<u8>;         // only for what is still on
    pub fn open(&self) -> bool;                // the last line has no end yet
}
```

- [ ] **Step 1: Write the failing tests** in `tests/bash.rs`. `all(f, b)` feeds bytes and joins neighbouring `Show`s.

```rust
#[test]
fn marks_are_found_however_they_come() {
    let t = b"out\x1b]77;k1;ended;3;7;0;'/home/a b'\x07\x1b[1mmore";
    for size in [1, 2, 5, t.len()] { // the same pieces, whatever arrives at once
        let p = in_pieces("k1", t, size);
        assert_eq!(p, [show("out"), mark(Word::Ended(3), 7, 0, Some("/home/a b")), show("\x1b[1mmore")]);
    }
}
#[test]
fn what_is_no_mark_is_text() {
    for t in ["\x1b]77;k2;ended;3;7;0;'/'\x07", "\x1b]77;k1;ended;x;7;0;'/'\x07", "\x1b]77;k1;ended;3;7;256;'/'\x07", "\x1b]77;k1;sung;7;0;'/'\x07", "\x1b]77;k1;ready;99999999999999999999999;0;'/'\x07", "\x1b]0;title\x07"] {
        assert_eq!(in_pieces("k1", t.as_bytes(), 1), [show(t)]);
    }
    let long = [b"\x1b]77;k1;ready;1;0;'".to_vec(), vec![b'a'; LONGEST], b"'\x07".to_vec()].concat();
    assert_eq!(in_pieces("k1", &long, 4096), [Piece::Show(long.clone())]);
}
#[test]
fn a_beginning_is_held_and_given_up() {
    let mut f = Finder::new("k1");
    assert!(f.take(b"a\x1b]77;k").len() == 1 && f.holds());
    assert!(f.give_up() == b"\x1b]77;k" && !f.holds());
}
#[test]
fn folders_come_back_as_they_are() {
    for (q, n) in [("'/a b'", &b"/a b"[..]), (r"'/it'\''s'", b"/it's"), (r"$'/a\n\t\\\'\E\377'", b"/a\n\t\\'\x1b\xff")] { assert_eq!(unquoted(q.as_bytes()).as_deref(), Some(n)); }
    for bad in ["", "'", "/a", "$'", r"$'\", "'a'b"] { assert_eq!(unquoted(bad.as_bytes()), None); }
}
#[test]
fn several_lines_go_in_braces() {
    assert_eq!(&*braced(b"a\nb"), b"{\na\nb\n}");
    for t in [&b"a"[..], b"# one\n\n  # two", b""] { assert_eq!(&*braced(t), t); }
}
#[test]
fn a_program_leaves_the_terminal_in_order() {
    let mut l = Left::default();
    l.see(b"\x1b[?1049h\x1b[?2004h\x1b[?1002h\x1b[?25ltext");
    let u = l.undo();
    for m in ["1049l", "2004l", "1002l", "25h"] { assert!(String::from_utf8_lossy(&u).contains(&format!("\x1b[?{m}"))); }
    assert!(l.undo().is_empty() && !l.open());
    l.see(b"hi"); assert!(l.open());
    l.see(b"\n\x1b[0m"); assert!(!l.open());
}
```

Also `nonsense_does_no_harm`: 200,000 random pieces made of ESC, `]77;`, the key, `;`, digits, quotes and BEL, fed at random sizes; the lengths of all that is shown and all marks never exceed what came in, and it ends within 10 seconds.

- [ ] **Step 2:** Run `cargo test --test bash`. Expected: FAIL, no such functions.
- [ ] **Step 3:** Implement `answer.rs`. A code above 255 or a number that doesn't fit `u64` makes it text. `Left` knows the modes 1, 25, 47, 1000, 1002, 1003, 1006, 1047, 1049 and 2004, also when the sign comes in two pieces; leaving the second screen makes `open` false.
- [ ] **Step 4:** Run again. Expected: PASS.
- [ ] **Step 5:** Commit: `118: the marks that bash prints, and how they are read`.

### Task 5: `bash.rs` and `start.bash`: one bash, kept

**Files:**
- Create: `system/userland/src/bin/shell/bash.rs`, `system/userland/src/bin/shell/start.bash`
- Modify: `build.rs:95` (`put` for `axiom/start.bash`, and its `rerun-if-changed` if the folder isn't watched already)
- Test: `tests/bash.rs`

**Interfaces:**
- Consumes: everything of Task 4.
- Produces:

```rust
pub struct Kept { pub left: Left, /* private: the process, both ends, `go`, the folder, the number of the line */ }
pub enum Ran {
    Over { code: u8, place: Vec<u8> },
    /// The person left it: the terminal closes.
    Closed(u8),
    /// It ended otherwise. 128 and the signal's number, or its code.
    Gone(u8),
}
pub struct Asked { pub starts: Vec<u8>, pub exported: Vec<(Vec<u8>, Vec<u8>)> }
impl Kept {
    /// Err with `TimedOut` after 10 seconds without a mark, and at once with another when bash ends before its first.
    pub fn start(bash: &Path, rc: &Path, window: i32) -> io::Result<Kept>;
    /// `window`: the terminal that keys come from and output goes to. `typed`: keys that the editor had already read behind this text;
    /// the program gets them first, after `begun`, and what nobody reads is in it afterwards. None: there is a zero byte in the text.
    pub fn run(&mut self, text: &[u8], window: i32, typed: &mut VecDeque<u8>) -> Option<Ran>;
    pub fn ask(&mut self, word: &[u8]) -> Option<Asked>;
    pub fn go(&mut self, place: &[u8]) -> bool;
    pub fn set(&mut self, name: &[u8], value: &[u8]) -> bool;
    /// What programs behind printed since. Never waits.
    pub fn behind(&mut self) -> Vec<u8>;
    /// The inner terminal, to wait for what `behind` gives.
    pub fn terminal(&self) -> i32;
    /// Gives the inner terminal the window's size.
    pub fn fit(&self, window: i32);
}
impl Drop for Kept { /* closes the inner terminal, hears the end, removes the folder */ }
```

- [ ] **Step 1:** Write `start.bash`: the text in the spec between its fences.

- [ ] **Step 2: Write the failing tests.** `Bench` holds a pseudo-terminal in the window's place and a `Kept` on `/bin/bash`, with a `HOME` that has `[ -z "$PS1" ] && return`, `FROMRC=yes` and `PROMPT_COMMAND=:` in `.bashrc`. `b.line(text)` gives `(code, shown)` without `\r`. `b.keys(text, &[(after, keys)])` sends keys too, where `after` is `Ms(n)` or `Seen("text")`.

```rust
/// The kinds of line that were tried on 2027-01-01. Several go on from the one before.
const LINES: &[(&str, u8, &str)] = &[
    ("echo $FROMRC", 0, "yes\n"), ("mkdir -p d; true d", 0, ""), ("cd $_; pwd | tail -c 3", 0, "/d\n"),
    ("false | true | (exit 3)", 3, ""), ("echo ${PIPESTATUS[*]}", 0, "1 0 3\n"), ("(exit 7)", 7, ""), ("echo $?", 0, "7\n"),
    ("exec 9>f9 10>f10; echo nine >&9; echo ten >&10; cat f9 f10", 0, "nine\nten\n"),
    ("for i in 1 2\ndo\n  echo $i # x\ndone", 0, "1\n2\n"), ("cat <<E\nhere\nE", 0, "here\n"),
    ("a=(x y z); f() { echo ${a[$1]}; }; f 1", 0, "y\n"), ("alias q='echo alias'", 0, ""), ("q", 0, "alias\n"),
    ("set -e", 0, ""), ("false && true", 1, ""), ("set +e", 0, ""), ("trap 'echo T' ERR", 0, ""), ("false", 1, "T\n"), ("trap - ERR", 0, ""),
    ("# nothing", 0, ""), ("", 0, ""), ("false | true\n(exit 3) | true", 0, ""), ("x=$(echo in; exit 6)", 6, ""), ("(exit 5); (exit)", 5, ""),
    ("set -o vi", 0, ""), ("echo vi", 0, "vi\n"), ("set -o emacs", 0, ""),
    ("set -x", 0, "++ :\n"), ("echo tr", 0, "+ echo tr\ntr\n++ :\n"), ("set +x", 0, "+ set +x\n"),
    ("set -a", 0, ""), ("env | grep -c '^PS[012]=\\|^__ax'", 1, "0\n"), ("set +a", 0, ""), ("set -C", 0, ""), ("echo c", 0, "c\n"), ("set +C", 0, ""),
    ("stty sane", 0, ""), ("echo sane", 0, "sane\n"), ("export n=5 t=6 c=7 k=8 g=9; readonly c; IFS=e", 0, ""), ("echo $n$t$c$k$g", 0, "56789\n"), ("unset IFS; echo !! a!b", 0, "!! a!b\n"),
    ("echo ${AXIOM_LINE-gone}", 0, "gone\n"), ("rm -rf \"$__ax_at\"", 0, ""), ("echo after", 0, "after\n"),
];
```

  The last two lines take our folder away and go on. `HOME` is set once for the whole test program, before any bench starts; each bench begins with `go` to a folder of its own.

  Further tests, each a function of its own:
  - `a_mistake_is_shown_as_bash_says_it`: `if true; then echo; fi )` and `echo !(a)` give 2, and what is shown begins with `bash: ` and has no `\x1b]77` and no `__ax` in it.
  - `requests_disturb_nothing`: after `(exit 7)`, `ask("ls")` gives `file` and the exported `NEW=1  2` with both spaces; `go("/etc")` is true and `go("/nope")` false; `set("FROM", "$(touch no) * x")` is true; then `echo $?` still says 7, and `FROM` holds exactly that text.
  - `set_runs_nothing`: after `declare -i I1; declare -a A1; readonly R1=1`, `set` of `I1` to `q[$(touch INT)]` and of `A1` to `($(touch ARR))` are true, of `R1` false, and neither file is there. `set("PATH_X;ls", "")`, `set("__ax_n", "1")`, `set("PS1", "x")`, `set("PROMPT_COMMAND", "x")` and `set("BASH_ENV", "x")` are false without asking bash.
  - `a_lost_hook_comes_back`: after `PROMPT_COMMAND='history -a'; PS1=x` the next line still works, and `echo "${PROMPT_COMMAND[0]}"` says `history -a`.
  - `error_output_in_a_file`: `exec 2>err`, then `echo one` and `sleep 9` with Control+C work, then `exec 2>/dev/tty`.
  - `a_long_text`: 300,000 letters in a variable; `${#x}` is right.
  - `a_wrong_mark_is_only_text`: a program that prints a whole `ended` mark with the key `0000000000000000` changes nothing and is shown.
  - `the_key_is_nowhere`: after `set -a`, neither `env` nor `/proc/$$/environ` has it, the file `key` is gone, and the folder has the rights 700.
  - `a_bash_that_says_nothing`: with a script in bash's place that only does `exec sleep 60`, `start` gives `TimedOut` after 10 to 12 seconds. With `/bin/cat`, which ends at once because of the options, it gives another error within a second. No process and no folder is left either time.

- [ ] **Step 3:** Run `cargo test --test bash`. Expected: the new ones FAIL.
- [ ] **Step 4: Implement** `start`, `run` without special keys, and the requests, as the spec says under "The kept bash", "To run a text" and "To ask without running anything".
  - The child gets signals 1, 2, 3, 13, 15, 17, 18, 20, 21, 22 as they were at first, no other open file, and `AXIOM_LINE`.
  - Only its own number is waited for, never any child: the shell has others.
  - Before `go` is answered: `ICANON` off on the inner terminal, read what is there, then the modes as they were (bash takes them as those for programs) with `NOFLSH` set.
  - While a text runs, `poll` asks for `IN | 2` on both, and `OUT` on the inner one only with keys waiting; nothing more is read from it while the window hasn't taken what there is.
- [ ] **Step 5:** Run again. Expected: PASS. Commit: `118: one bash, kept: starts, runs texts, answers`.

- [ ] **Step 6: Write the failing tests for keys**
  - `two_thousand_interrupts`: four benches at once, 500 rounds each: `x=N`, Control+C after a random time up to 0.6 ms from a seed that is printed; after every tenth `echo vN` must give 0 and `vN`. No round is lost.
  - `control_z_and_back`: `cat`, Control+Z gives 148; `fg`, `hi`, Control+D gives 0 and shows `hi`.
  - `endless_output_stops`: `yes`, Control+C after the first 100 KB: 130 within 1 second, and the next line is right.
  - `what_was_typed_comes_back`: `sleep 1` with `echo later`, Enter typed meanwhile: `typed` is `echo later\n`, because a terminal makes a line end of Enter. The same, then Control+C: `typed` is empty, and nothing ran.
  - `keys_typed_ahead_reach_the_program`: `run("read v; echo \"<$v>\"")` with `hello\r` already in `typed` shows `<hello>`, and `typed` is empty.
  - `nobody_else_gets_our_keys`: Control+C, then a second of waiting, in `read v`, `read -p`, `-s`, `-n1`, `-sn1`; in `python3 -i`, where `print(6*7)` still works after it; in `vim` on a file with `41`, which stays `41`; in a raw Python program inside `$( )` and after `set +m`, which prints every byte it gets: only `Z`, which the test sent.
  - `read_with_bashs_editor`: `trap 'echo caught' INT; read -e x; echo "got [$x]"`, Control+C, `mine`, Enter: `got [mine]`, and the line after it works.
  - `the_first_of_three_lines_stops_all`: `sleep 5`, `echo SECOND`, `echo THIRD`, Control+C: 130, and `SECOND` isn't shown.
  - `left_alone_for_five_seconds`: `read v`, 5 seconds, `a`: `v` is `a`.
  - `how_it_ends`: `exit 7` → `Closed(7)`; `true && exit 3` → `Closed(3)`; `(exit 3)` → `Over`; with a stopped `sleep`, `exit` → `Over` and `There are stopped jobs.`, a second one right after → `Closed`; `exec true` → `Gone(0)`; `set -e` then `false` → `Gone(1)`; `kill -9 $$` → `Gone(137)`.
- [ ] **Step 7:** Run them. Expected: FAIL.
- [ ] **Step 8:** Implement the rest of the rules in the spec: "Our two keys go out only when bash waits", "`read -e` does", "Error output sent elsewhere", "Keys of the person", "After one of the three was passed on", "`ready` or an answer to `sync` without `ended`". Whether bash is alone in front is read from `/proc/N/stat` (field 5) and `/proc/N/comm`.
- [ ] **Step 9:** Run `cargo test --test bash` ten times. Expected: PASS each time. Commit: `118: Control+C, Control+Z and what was typed ahead`.

### Task 6: The prompt uses it

**Files:**
- Modify: `system/userland/src/bin/shell/main.rs` (today's lines 372-483: `edit`, `main`)
- Test: `tests/axiom.rs`

**Interfaces:**
- Consumes: `Kept`, `Ran`, `Asked`.
- Produces: `fn edit(prompt: &str, shown: &str, history: &[String], typed: &mut VecDeque<u8>, kept: Option<&mut Kept>) -> Option<String>`: reads `typed` before the keyboard, and shows what comes from behind above its line. `fn with_bash() -> bool`: `/bin/bash` is a file. In `tests/axiom.rs`: `const BASH: (&str, &str) = ("/bin/bash", "/usr/bin/bash")` and `fn bash() -> bool`, which skips as `tools` does.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_prompt_speaks_bash() {
    if !ready() || !tools() || !bash() { return; }
    let t = typed("speaks-bash", &[(BASH.0, Path::new(BASH.1))], &["X=3; a=(one two)\\r", "echo $X ${a[1]} $(echo in)\\r", "for i in 1 2; do echo n$i; done\\r", "f() { echo f$1; }\\r", "f 9\\r",
        "mkdir \"/home/a b\"; cd \"/home/a b\"\\r", "pwd\\r", "while :; do :; done\\r", "^C", "echo still $X\\r", "busybox sleep 100\\r", "^Z", "jobs\\r", "fg\\r", "^C",
        "printf open\\r", "echo next\\r", "mkdir $'\\xff'; cd $'\\xff'\\r", "echo there\\r", "exit\\r"]);
    has(&t, &["\n3 two in\n", "\nn1\nn2\n", "\nf9\n", "/home/a b > pwd\n/home/a b\n", "\nstill 3\n", "Stopped", "\nopen\n/home/a b > echo next\nnext\n", "\nthere\n", "the shell: ended with 0\n"]);
    assert!(!t.contains("]77") && !t.contains("__ax"), "{t}");
}
```

  In a window, with `desk_with` and bash among the files:
  - `a_new_size_reaches_the_program`: `while :; do stty size > /home/s; done`, then the window is made larger with the mouse; Control+C; `/home/s` has the new rows and columns. Then larger again at the prompt, and `stty size` says so.
  - `closing_the_window_ends_what_runs`: `busybox sleep 1000`, the window is closed by its button; in another Terminal without bash's help (`/axiom/shell -c ps`) there is neither `sleep` nor `bash`, and `/tmp` has none of our folders.
  - `programs_behind_dont_break_the_line`: `(sleep 1; echo BEHIND) &`, then `echo ab` typed before it comes and Enter after: `ab` is printed, and `BEHIND` stands on a line of its own.
  - In `vim.tiny`, where this computer has it: open a file, insert a word, Control+C, `:wq`; the file has the word.
- [ ] **Step 2:** Run them. Expected: FAIL (`X=3;: there's no program`).
- [ ] **Step 3: Implement.** With bash there:
  - `edit` reads the number 0 itself and not through `io::stdin()`, whose buffer would keep what was typed behind Enter from `poll` and from `run`. One `typed` lives in `main`, and `edit` and `run` both take from it and add to it.
  - The first line that isn't empty starts it; a failure prints the sentence of the spec, and this terminal goes on without bash.
  - The loop uses neither `tell`, `keeps` nor `JOBS`: `hear` waits for any child and would take bash's end away.
  - Before `run`, marks of pastes are off; after it, print `left.undo()`, and a line end when `left.open()`.
  - The shell changes to `place`; where it can't, the prompt shows that name all the same (`name::kept`).
  - Control+D at an empty prompt sends `exit`. `Closed` ends the shell, with 0 when the text was `exit` alone. `Gone` prints the spec's sentence with its code; the next line starts a new bash in `place`.
  - Tab takes `PATH` from `ask` once bash runs.
  - Signal 1, which a closing window sends, is caught: the wait ends, `Kept` is dropped, which removes the folder, and the shell ends.
  - A text with a zero byte gets today's `DATA` sentence and isn't run.
- [ ] **Step 4:** Run them again, then all of `cargo test --test axiom`. Expected: PASS; earlier tests have no bash on their disks.
- [ ] **Step 5:** Commit: `118: the prompt speaks bash, where the disk has it`.

### Task 7: The gate again, and the end of stage 1

- [ ] **Step 1:** In `how_fast_output_passes`, add bash to the disk and measure with and without it (`/axiom/shell` started on a disk without it gives the first number). At least 50 %.
- [ ] **Step 2:** Repeat the pictures of Task 3 at the prompt with bash, also with a window made smaller while each of the three runs.
- [ ] **Step 3:** Write into `docs/STATUS.md` what ran, with versions and numbers. Finish the stage as Global Constraints say.

---

# Stage 2: what AXIOM adds to it

### Task 8: Refused files answer with their number

**Files:**
- Modify: `system/kernel/src/exec.rs:55-165` (`recognise`, `About`), `:184` (`exec`)
- Modify: `system/userland/src/bin/winrun/kernel.rs:310`
- Test: `tests/axiom.rs`, also its lines 173 and 215

**Interfaces:**
- Produces: `About { ..., number: i32 }`, set wherever `problem` is: 8, 2 or 13 as the spec's table says.

- [ ] **Step 1: Write the failing test** `refused_files_answer_with_their_number`. A new part of `facts`, `starts FILE...`, calls `execve` in a child for each and prints `FILE: number`. Expected: a PNG with `x` 13, a PDF with `x` 13, a 32-bit program 13, an ARM program 13, a program whose loader is missing 13, a folder 13, `#!/nowhere/python` 2, text with `x`, no `#!` and no ending in its name 8, text without `x` 13, 5,000 bytes of text with a zero byte at 100 and `x` 13, the same with the zero byte at 4,500 8, a program cut in the middle 8. Then bash runs the PDF and the PNG by path: 126 both times, and `/home/oops`, which a line in the PDF would make, isn't there.
- [ ] **Step 2:** Run it. Expected: FAIL with 8 everywhere.
- [ ] **Step 3:** Implement. A file named `.sh` without `#!` is of a kind that AXIOM knows and runs by `/bin/sh` as today; only the last line of `recognise` ("This file isn't a program.") tells 8 from 13, by `x` and by a zero byte in the first 4 KB. Add `a.sh` without `#!` to the test: it runs.
- [ ] **Step 4:** In `winrun`, 193 is the answer whenever `userland::explain` has a reason, not only for 8. Bring lines 173 and 215 to the new numbers: both files of each pair still get the same, or a room learns what is outside.
- [ ] **Step 5:** Run `cargo test --test axiom refused`, `... rooms`, `... attack`, `... a_line_that_fails`, then `cargo test --test outside`. Expected: PASS. Commit: `118: a file that AXIOM refuses isn't run as a script`.

### Task 9: The finder, the reasons and the shell's own commands

**Files:**
- Modify: `system/userland/src/bin/shell/main.rs` (`find`, `builtin`, `main`), `answer.rs`, `start.bash`
- Test: `tests/axiom.rs`, `tests/bash.rs`

**Interfaces:**
- Produces: `/axiom/shell --run WORD ARGUMENTS...`. In `answer.rs`: `pub fn plain(text: &[u8]) -> Option<Range<usize>>`: where the first word stands, if the text is one plain command: no `;|&<>()$` and back quote, no quotes or `\` in that word, no `=` in it, no line end, and it isn't a word of bash's language.

- [ ] **Step 1: Write the failing tests.**
  - `plain` in `tests/bash.rs`: `./A b` and ` ./A` have one; `A=1 ./b`, `./a; b`, `./a | b`, `"./a" b`, `if`, `{ ./a; }` and an empty text have none.
  - `bash_finds_what_the_shell_found`: a table of lines typed on a disk with bash and on one without: `HELLO-WINDOWS one`, `hello-windows`, `/programs/HELLO-WINDOWS`, `nosuch`, `arm.exe`, `/programs/arm.exe`, `/programs/gone`. From the second disk each answer is taken, and the first has to show it too, word for word, and once only. With a PNG, a PDF and a `#!` line that names nothing: the sentence of `explain`, and no line of theirs ran.
  - `programs`, `help` show what they show without bash; `help cd` shows bash's own; `poweroff` turns off.
- [ ] **Step 2:** Run. Expected: FAIL (`bash: nosuch: command not found`).
- [ ] **Step 3: Implement.** Add to `start.bash`:

```bash
command_not_found_handle() { exec /axiom/shell --run "$@"; }
programs() { /axiom/shell -c programs; }
poweroff() { /axiom/shell -c poweroff; }
restart() { /axiom/shell -c restart; }
help() { if [ $# = 0 ]; then /axiom/shell -c help; else builtin help "$@"; fi; }
```

  `--run`: `builtin` first where today's shell would, then `find` and `execv`; 127 with today's sentence, 126 with `explain`'s. Before `run`, a plain word with `/` that isn't there and that `find` finds is replaced. After 126 or 127, a plain command whose word has a `/`, or is a file of exactly that name on the `PATH`, gets what `explain` says; anything else went through `--run`, which has said it.
- [ ] **Step 4:** Run again with all of `tests/bash.rs`. Expected: PASS. Commit: `118: bash finds what AXIOM's shell finds, and says why not`.

### Task 10: When bash ends

**Files:**
- Test: `tests/axiom.rs`; Modify: `main.rs`, where the test finds something

- [ ] **Step 1: Write the test** `bash_that_ends_is_replaced`, in a Terminal: in `/home/w`, each of `set -e; false`, `exec true`, `kill -9 $$` gives the sentence with 1, 0 and 137, then `pwd` says `/home/w` and `X=1; echo $X` says 1. `exit 3`, `make && exit` with a `make` that works, and Control+D close the terminal; `exit` with a stopped program says `There are stopped jobs.` and the second one closes it. With a program as `/bin/bash` that ends at once, and with one that only sleeps: the sentence about bash not starting, then `echo hi | busybox cat` works as without bash.
- [ ] **Step 2:** Run it, mend what fails, run again. Expected: PASS. Commit: `118: a bash that ended is replaced, and the person is told`.

### Task 11: Bash on every disk

**Files:**
- Modify: `build.rs:102-109`, `src/image.rs`, `src/lib.rs:87-100`, `tests/axiom.rs:2921-2930` (`desk_driven`), `:465` (`typed`)
- Test: `tests/axiom.rs`

**Interfaces:**
- Produces: `axiom_host::image::add(files: &mut Files, at: &str, b: Vec<u8>)`: a place that begins with `-` is taken away instead. `gather`, which has to look for the `-` before it reads the file, and `desk_driven` both use it. `axiom_host::NO_BASH: &str = "-/bin/bash"`. Where `typed` adds it by itself, it stands before `extra`, so that a test that brings bash has it.

- [ ] **Step 1: Write the failing test** `the_prompt_works_without_bash`: with `NO_BASH`, a pipe, `> file`, a job with Control+Z and `fg`, `nosuch`, `X=1` and `exit` answer word for word as today; and `/bin/bash` isn't there.
- [ ] **Step 2:** `build.rs`: `put` this computer's `/usr/bin/bash` or `/bin/bash` at `bin/bash` with a `rerun-if-changed`, and the link `/usr/bin/bash /bin/bash`. No bash here: nothing is put, and all works as without it.
- [ ] **Step 3:** Run all of `cargo test`. Tests about the shell's own jobs, editor and sentences (`typed` and the tests that stand on it) get `NO_BASH`. Tests that only use a Terminal keep bash, and their expected words become bash's where they print jobs. Any other failure is a fault of ours: mend it, don't change the test. List in the commit which tests got `NO_BASH` and why.
- [ ] **Step 4:** Commit: `118: bash is on every disk`. Finish stage 2.

---

# Stage 3: several lines, and history

### Task 12: Texts that go on

**Files:**
- Modify: `answer.rs`, `bash.rs`, `main.rs` (`edit`: pastes; `main`)
- Test: `tests/bash.rs`, `tests/axiom.rs`

**Interfaces:**
- Produces: `pub enum Whole { Yes, More, Wrong(Vec<u8>) }`, `pub fn whole(text: &[u8], said: &[u8]) -> Whole` in `answer.rs`. `pub fn check(bash: &Path, text: &[u8]) -> io::Result<Vec<u8>>` in `bash.rs`: what `bash -O extglob -n` says, called by the name `bash`, with `LC_ALL=C`. `edit` gives back a text that may have line ends, and takes `above: &str`, the lines that can't be changed any more.

- [ ] **Step 1: Write the failing tests.** Through `check` and `whole` together, with this computer's bash:

```rust
for (t, w) in [("echo a", "yes"), ("for i in 1 2", "more"), ("if true; then", "more"), ("echo 'a", "more"), ("echo \"a", "more"), ("echo $(", "more"), ("cat <<E\nx", "more"), ("cat <<E\nx\nE", "yes"),
    ("f() {", "more"), ("echo a \\", "more"), ("echo a \\\\", "yes"), ("echo !(a)", "yes"), ("fi", "wrong"), ("echo )", "wrong"), ("a | | b", "wrong"), ("# '", "yes")] { assert_eq!(said(t), w, "{t}"); }
```

  A `Wrong` text has neither `bash: line` nor a number of a line in front. In a Terminal: a loop typed over three lines runs once, with `...  ` before the second and third; Control+C in the second drops all. Pasted with marks: five lines stand there and nothing runs before Enter; a paste whose last line is `if` with an open end runs nothing, and Control+C drops it; the up key brings the loop back whole. Without bash on the disk a paste becomes one line, as today.
- [ ] **Step 2:** Run. Expected: FAIL. **Step 3:** Implement, as the spec says under "Lines that go on". While `check` runs, the shell is in no `poll` (the spec: nothing waits then). So the text and the answer are files in the folder, the window's terminal has `ISIG` on, `bash -n` stays in the shell's own group, and the shell only waits for that child: Control+C ends it by its signal, and the text is dropped. **Step 4:** Run again. Expected: PASS.
- [ ] **Step 5:** Commit: `118: texts of several lines, typed and pasted`.

### Task 13: History that is kept

**Files:**
- Create: `system/userland/src/bin/shell/history.rs`
- Modify: `main.rs` (`edit`: Control+R; `main`), the table in the spec
- Test: `tests/bash.rs`, `tests/axiom.rs`

**Interfaces:**
- Produces: `pub const MOST: usize = 1000; pub const LARGEST: u64 = 1 << 20; pub fn read(b: &[u8]) -> Vec<String>` (the last `MOST`), `pub fn entry(text: &str) -> Option<String>` (one line with its end; `None` for one that begins with a space or is empty), `pub fn back(all: &[String], from: usize, part: &str) -> Option<usize>`.

- [ ] **Step 1: Write the failing tests.** `read(entry(t))` gives `t` back for `a\nb`, `a\\nb`, `\\`, and a name that isn't text in the shell's own way of keeping it; 1,500 entries give the last 1,000; random bytes do no harm. `history_is_kept` in a window: two Terminals type in turn, then AXIOM is turned off and started again, and the up key in a new Terminal brings all lines in the order in which they were typed; an entry of two lines comes back whole; one with a space before it doesn't; the file's rights are 600; Control+R and `loo` finds the loop, again goes further back, Escape leaves the line as it was. With a file of 2 MB: it is the same byte for byte afterwards, and the up key works for what was typed in this terminal.
- [ ] **Step 2:** Run. Expected: FAIL. **Step 3:** Implement. The file is `/home/.history`, opened anew for each entry with append and mode 600, and written in one call. It is shortened to its last 1,000 only when a terminal opens and it has more than 2,000, by a new file beside it that takes its name. Without bash the same history is kept.
- [ ] **Step 4:** Run again. Expected: PASS. Commit: `118: history outlives the terminal`. Finish stage 3.

---

# Stage 4: scripts and the disc

### Task 14: `#!/bin/bash`, `#!/usr/bin/env`, and the name `sh`

**Files:**
- Modify: `build.rs:109` (the link `/usr/bin/env /bin/busybox`, only with BusyBox), `main.rs` (`main`: the name it was called by)
- Test: `tests/axiom.rs`

- [ ] **Step 1: Write the failing test** `bash_scripts_run_as_they_do_here`: a file of 100 lines with `#!/bin/bash`, a function, an array, a `case` and a here-document, and one with `#!/usr/bin/env bash`, print the same here and in AXIOM, also their exit codes. On a disk without BusyBox, `#!/bin/sh` with a loop runs, and `echo $POSIXLY_CORRECT` in it says `y`. `/axiom/shell FILE` on the first file still reads it line by line.
- [ ] **Step 2:** Run. Expected: FAIL at `env`. **Step 3:** Implement: called as `sh` or `-sh` with bash there, `main` becomes `/bin/bash` with that name and all arguments before it does anything else. **Step 4:** Run again. Expected: PASS.
- [ ] **Step 5:** Commit: `118: scripts for bash run on AXIOM's own disk`.

### Task 15: Bash's source and licence go with the disc

**Files:**
- Modify: `save-build.sh:88-113` (the block for BusyBox), `:150` (details), `:214-222` (the check in AXIOM), `:247`, `:293`, and the last `paths`; `build.rs:111-126` (`axiom/licences/bash.txt` from `/usr/share/doc/bash/copyright`, `axiom/licences/GPL-3.txt` from `/usr/share/common-licenses/GPL-3`)
- Modify, in the website's own repository: `site/builds.ts:52-54`, `site/pages.ts:56`, `:166-169`, `site/test/site.test.ts`

**Interfaces:**
- Produces: `own_source PROGRAM TITLE LICENCE` in `save-build.sh`, used for both programs. `./save-build.sh --sources FOLDER` only gets the two sources, checks them, and ends: the way to test this without making a build.

- [ ] **Step 1:** Write the function out of today's block for BusyBox, whose `README.md` stays word for word, and call it for both. Bash's says version 3 or later, and where its licence lies in the source. Without bash's source no build is saved.
- [ ] **Step 2:** `bash -n save-build.sh`, then `./save-build.sh --sources "$(mktemp -d)"`. Expected: two folders, `busybox-...` and `bash-5.2.21-2ubuntu4`, each with a `.dsc`, an `.orig.tar`, and a `README.md`. `builds/` is unchanged (`git status --short builds`).
- [ ] **Step 3:** The details get `- Bash: VERSION`, the check in AXIOM gets `/bin/bash -c 'echo Bash runs too'`. The image fails without the two licence files once `bin/bash` is there: a test for that beside those in `src/image.rs`.
- [ ] **Step 4:** Bash also brings `libtinfo`, whose package `ncurses` isn't among the sources of today's discs: `--packages` lists only what Brave needs. It has to list what `add_libraries` brings for `bin/bash` too (`src/main.rs:43`, `packages` in `src/image.rs:332`). Test in `src/image.rs`: each library that `bin/bash` needs, and those need, is from a package in that list, and its licence is on the disk.
- [ ] **Step 5:** In `site/`: a page for bash's source beside that of BusyBox, and older builds without a `Bash` line still work. `cd site && bun run test`. Expected: PASS. Commit there, don't publish.
- [ ] **Step 6:** Commit: `118: the source and the licence of bash go with the disc`.

### Task 16: Done when, and the papers

- [ ] **Step 1:** Add `first_lines_are_quick`, `#[ignore]`, to `tests/axiom.rs`: times from Enter to `until_waits` for the first and for 20 later lines of `true`, and from the click in the menu to the first prompt, on a disk with bash and on one with `NO_BASH`. Limits: 100 ms more, 20 ms more, and no difference beyond what two runs of the same disk differ by. Three runs.
- [ ] **Step 2:** Each row of the table in spec 25 at the prompt gives bash's answer: add the four to `the_prompt_speaks_bash`.
- [ ] **Step 3:** With `cargo run -- --add` for this computer's `curl`, paste a known program's own install line into a Terminal with a network, by hand: rustup's first, uv's if that needs something AXIOM lacks. Write down which, and what was missing.
- [ ] **Step 4:** `docs/ARCHITECTURE.md` (two terminals), `docs/EXTENDING.md` ("Shell command": `builtin`, and a function in `start.bash` when bash has a command of that name), `docs/STATUS.md` (what ran; the 13 for a PNG as a known difference), `docs/BUILD_AND_TEST.md`, `AGENTS.md` (the folder, the spec's three rules under "Rules for what comes later", the rule for `PRI` in `poll`, the state), the line in spec 25, the roadmap.
- [ ] **Step 5:** `cargo test`, whole, and once more with `AXIOM_READ_ALL=1`. Expected: PASS. Finish stage 4.
