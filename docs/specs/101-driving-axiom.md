# 101. An AXIOM that tests and agents can use

**Status:** Not built.
**Needs first:** nothing for stages 1 to 4; 58 for pressing controls of programs by name.

## Why

`docs/STATUS.md` lists tests of the desktop that failed once and then passed 36, 40 or 372 times: `a_shaky_hand_saves_what_is_there`, `a_program_is_asked_to_close`, `the_desktop_can_be_used_with_a_mouse`. "A click in the menu that was missed would explain both. That isn't proven." It can't be: a test sends a click, sleeps 50 ms (`Remote::events` in
`tests/common/mod.rs`), and looks at a picture. Whether AXIOM got the click, or got it and did nothing, nobody can tell. Every agent that builds something is told by such a test that its work is broken, now and then, when it isn't.

And whoever changes something that has a window can't look at it. `--script` reaches the terminal only. To see a button, an agent writes a test, with places counted in dots by hand.

## In scope

- A line on which AXIOM says what is on its screen and what it has taken in.
- Tests that wait for a state, never for a time.
- Commands for whoever has only a terminal: look, press, type, see a picture.
- Running one test many times.

## Out of scope

- People who can't see or can't use a mouse: 58. It brings the names of controls in programs, which this uses.
- Another computer's screen: 69. An assistant inside AXIOM that uses programs: 79.
- Comparing pictures with stored ones. Tests ask for what is there, so that a new colour breaks nothing.

## Design

**Clicks go the way they always did; only waiting changes.** The test's click still comes through QEMU's mouse, so the driver and everything behind it is tested. Then the test asks AXIOM on a second line: did it arrive? Is the work done? Putting clicks in by that line was turned down for tests: they would pass while the mouse is broken. For an agent's
commands it is the same way, so there is only one.

**A second serial port.** QEMU makes one from an argument, the kernel needs four lines to use it, and it works in a safe start and before the network. The first one stays the log's. Turned down: the network (tests run without one), and pictures alone (slow, and they can't say what isn't there yet).

**It can't be opened from inside.** The kernel listens on that line only when `opt/axiom/driven` was given from outside, the way `opt/axiom/script` is. On a real PC there is no such thing, so the line is dead there.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/driven.rs` | **new**. Reads a line, answers. The words and quoting import nothing from the kernel |
| `system/kernel/src/tty.rs` | `serial` and `serial_read` for the second port, `0x2F8` |
| `system/kernel/src/desktop.rs` | What is asked of it: windows, their buttons, whether everything is drawn; counts |
| `system/kernel/src/ps2.rs` | Counts of what came in |
| `system/kernel/src/main.rs` | The setting; `driven::poll` in the loop |
| `src/lib.rs` | The second `-serial`; `Line`, which talks to it |
| `src/drive.rs` | **new**. The commands, and writing a PNG |
| `src/main.rs` | `--drive`, `--do` |
| `tests/common/mod.rs`, `tests/axiom.rs` | `Remote` waits by asking. The fixed sleeps go |
| `tests/driven.rs` | **new**. The line's words, without QEMU |
| `again.sh` | **new**. One test, many times |
| `docs/BUILD_AND_TEST.md`, `AGENTS.md` | How to look at one's own work |

## Contracts

### The line

Text in UTF-8, one question a line, at most 4 KB. The answer is lines and then one with only `.`; a line of the answer that begins with `.` gets a second one. What can't be done: `no: <why>` and `.`. Texts stand in `"`, with `\"`, `\\`, `\n` and `\xNN` for what isn't text.

| Question | Answer |
|---|---|
| `screen` | `1280 800 frame 5512`: width, height, how many times the screen was drawn |
| `took` | `moves 12 downs 3 ups 3 keys 40 at 640 400`: what the kernel's input has handed on since the start, and where the pointer is |
| `settled` | `yes`, as soon as it is so. After 5 seconds `no: "Notes" hasn't taken its events` or what else is missing |
| `windows` | From the back to the front: `7 front x y w h program "Title"`. Kinds: the names in `Body`, small. Without a window in front: no `front` |
| `controls 7` | `button "Save" x y w h on`, one for each; kinds `button`, `line`, `field`, `list`. For the kernel's own windows, the menu (`menu`) and the bar (`bar`). A program's window: `no: this program doesn't say what is in it` until 58 |
| `text 7` | What stands in a Terminal, Notes or a message, as lines |
| `front` | The number of the window in front |
| `memory` | `free 401 of 512 MB, heap 9 MB` |

- **`settled`** means all of: `ps2`'s queue is empty; no window's `events` holds any; every program that was given an event has asked again since and found none (`WIN_EVENT` with an empty queue, or a wait on `WIN_WAIT`'s file); no window is `stale`; no question or box is younger than its first half second (13's chooser takes no clicks then); and the screen was
  drawn after all that. **It doesn't mean that a program is done with its work:** one that calculates has taken its event.
- It is looked at in the main loop, at most 16 bytes in and 256 out each time round, so that a talkative line doesn't slow what is tested. Nothing is asked of memory while a program is in the middle of something; a list of windows is made when it is asked for.
- Titles and texts go out on this line and **never into the log**.

### In the tests

- `Remote::click(x, y, times)`: point; ask `took` until the pointer is there; press; ask until `downs` has gone up; let go; the same; then `settled`. After 5 seconds one of two sentences, which is what this spec is for: `the click never reached AXIOM (took: ..)` or `AXIOM took the click at 40, 780, and then: <settled's answer>`.
- `Remote::press("Turn off")` looks the control up by name and clicks its middle. No name, or two: it fails with the list. `Remote::type_text` the same with `keys`.
- `Remote::wait` stays for what only the screen can show. A test that needs a time to pass (a clock, 13's half second) says `pass(ms, why)`. **`tests/docs.rs` counts `thread::sleep` in `tests/`:** the number may fall and never rise.
- When a test of the desktop fails, it prints `windows`, `took`, and where the picture is, before the log.

### For whoever has only a terminal

```
cargo run -- --drive                  starts AXIOM without a window, and comes back when the desktop is there
cargo run -- --do windows             any question of the line
cargo run -- --do 'click 40 780'      also: double, right, drag X Y X Y, wheel N
cargo run -- --do 'press "Save"'      a button, a line of a menu or a list, by name, in the window in front
cargo run -- --do 'type "ls /home\n"'
cargo run -- --do 'key ctrl+s'
cargo run -- --do 'picture out.png'   the screen; 'picture 7 out.png' one window
cargo run -- --do 'log 50'            the last lines of the kernel's log
cargo run -- --do stop
```

- Every one of them ends when AXIOM has settled, prints what `windows` says is in front, and ends with 0, or with 1 and one sentence. `type` and `press` say no when nothing has the keys or the name isn't there.
- `--drive` keeps the virtual computer in the background: its sockets and log are in `target/drive/`. A second one: `AXIOM is already running. Stop it with: cargo run -- --do stop`. It ends by itself after 30 minutes without a question, so that nothing is left behind. `--add` and `--data` work with it; without `--data` nothing is kept. **Never `axiom-data.img` unless it is named.**
- `--do` doesn't build anything: a change is seen after `stop` and `--drive`.
- The PNG is written by `src/drive.rs`: eight bits, no filter, `deflate` blocks that aren't packed. A crate was turned down for 60 lines.

### Many times

`./again.sh NAME 50 8` builds the tests, runs `NAME` 50 times, 8 at once, and says `50 runs: 49 passed, 1 failed`, and where the output of the failed ones is. Each run is a process of its own, because the tests' files are named after the process (`temp` in `tests/common/mod.rs`). `NAME` must fit exactly one test.
A fourth word `busy` keeps every processor of this computer at work beside it, since most of STATUS's cases came on a busy one. It ends with 1 when one failed.

## Stages

1. **Many times.** First, so that the next stages have a number to be measured by: each test that STATUS calls unexplained, 200 times, busy.
2. **The line:** `screen`, `took`, `settled`, `windows`, `front`, `memory`. `Remote::click` and `type_text` ask.
3. **`controls`, `text`, `press`.** Tests that count dots go over to names, a few at a time, as they are touched.
4. **`--drive` and `--do`.**
5. **Controls of programs,** through 58's tree, once that is built.

## Done when

- The tests named under "Why" pass 1,000 times each on a busy computer; or what they failed by is known, and it wasn't the test.
- The sleeps in `tests/common/mod.rs` that follow an event are gone, and `cargo test` is no slower.
- Somebody who has never seen the code opens Notes, writes a line, saves it under a new name and shows a picture of it, with `--do` alone and the page in `docs/BUILD_AND_TEST.md`.

## Tests

- `tests/driven.rs`: quoting there and back with every byte; lines that are too long, cut, or nonsense.
- `the_line_is_dead_without_its_setting`: bytes on the second port change nothing and nothing answers.
- `settled_tells_the_truth`: `stuck`, which takes no events, is named. A click whose window takes 300 ms to draw isn't settled before.
- `a_lost_click_is_told_apart`: a test's setting makes the kernel drop the third press: the sentence is the first; a button that does nothing: the second.
- `--drive` and `--do` against each other in one test, `stop` included; the PNG read by AXIOM's own `picture/png.rs`.
- `attack`: a program inside finds no way to that port: `ioperm` (173) and `iopl` (172) stay refused.

## Open questions

- Let QEMU take the picture, as now, or the kernel? Default: QEMU: it shows what a person would see, also when the kernel is wrong about it.
- May agents use this on the owner's own files? Default: only with `--data axiom-data.img` typed out.

## Documents to write from

- QEMU Machine Protocol reference: `input-send-event`, `screendump`; QEMU's manual on `-serial` and `-fw_cfg`.
- PC16550D data sheet: line status and data registers.
- PNG specification, third edition; RFC 1950 and 1951, stored blocks.
