# 101. An AXIOM that tests and agents can use

**Status:** Stage 1 built 2026-12-30 (`5e0fb22`, `abc68ef`, and the last of it): `again.sh`, and keys and clicks in their order. Stage 2 built 2026-12-30: the line, and tests that ask. Stages 3 to 5 aren't built.
**Needs first:** nothing for stages 1 to 4; 58 for pressing controls of programs by name.

## Why

`docs/STATUS.md` lists tests of the desktop that failed once and then passed 36, 40 or 372 times: `a_shaky_hand_saves_what_is_there`, `a_program_is_asked_to_close`, `the_desktop_can_be_used_with_a_mouse`. "A click in the menu that was missed would explain both. That isn't proven." It can't be: a test sends a click, sleeps 50 ms (`Remote::events` in
`tests/common/mod.rs`), and looks at a picture. Whether AXIOM got the click, or got it and did nothing, nobody can tell. Every agent that builds something is told by such a test that its work is broken, now and then, when it isn't.

**One cause was found while this spec was read for stage 1, and it is AXIOM's:** the pointer's messages waited outside the queue of the keys and were always looked at first (`ps2::event`). When the desktop had no turn for a while, a click overtook the key before it, and that key then closed the menu the click had opened.

And whoever changes something that has a window can't look at it. `--script` reaches the terminal only. To see a button, an agent writes a test, with places counted in dots by hand.

## In scope

- A line on which AXIOM says what is on its screen and what it has taken in.
- Tests that wait for a state, never for a time.
- Commands for whoever has only a terminal: look, press, type, see a picture.
- Running one test many times.
- What is found that way and is AXIOM's own fault: keys and clicks stay in their order.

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
| `system/kernel/src/driven.rs`, `system/kernel/src/driven/words.rs` | **new**. Reads a line, answers. `words.rs`, the words and quoting, imports nothing from the kernel |
| `system/kernel/src/tty.rs`, `system/kernel/src/task.rs`, `system/kernel/src/wait.rs` | What `settled` and `windows` ask: whether somebody wanted to read a Terminal and found nothing, and whether a program came back for its next event |
| `system/kernel/src/sys.rs` | What `settled` asks about programs that wait: `poll`, `epoll_wait` and `WIN_EVENT` (`0xA002`) note it, because nothing says it today |
| `system/kernel/src/desktop.rs` | What is asked of it: windows, their buttons, whether everything is drawn; counts |
| `system/kernel/src/ps2.rs` | One queue for keys and pointer, in the order in which they came. Counts of what was handed on, and of what there was no room for |
| `system/kernel/src/main.rs` | The setting; `driven::poll` in the loop |
| `src/lib.rs`, `src/line.rs` | **`line.rs` new:** `Line`, which talks to it, and `line::give`, a function that callers use **after** they gave the log's `-serial`: QEMU numbers them in order, and the log must stay the first. `desk_on` in the tests adds the log's after `more`, so it can't go in there |
| `system/userland/src/kit/mod.rs`, `system/userland/src/kit/ui.rs` | Writes down its controls and text when AXIOM is driven. A control keeps its name then: today `places` gives kind and place, and the number made of the name can't be turned back |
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
| `screen` | `1280 800 frame 5512`: width, height, how many times the screen was drawn (a new count: `d.frame` in `desktop.rs` is a time) |
| `took` | `moves 12 downs 3 ups 3 wheels 0 keys 40 lost 0 at 640 400`: what `ps2::event` has handed on since the start, and where the desktop has the pointer. `moves` are messages with another place than the last, `downs` and `ups` changes of a button, `keys` one for each `Event::Key`, so presses and releases; `lost` is what AXIOM's queue had no room for |
| `settled` | `yes`, as soon as it is so. After 5 seconds `no: "Notes" hasn't taken its events` or what else is missing |
| `windows` | From the back to the front: `7 front x y w h program "Title"`, and `hidden` for one that is put away. A Terminal's line ends with ` waits` when somebody wants to read there and nothing is left to read: the command typed before it is done. While the menu is open the last line is `menu x y w h`. Kinds: the names in `Body`, small. Without a window in front: no `front`. A title is cut after 200 bytes, or 60 windows would fill all 64 KB |
| `controls 7` | `button "Save" x y w h on`, one for each; kinds `button`, `check .. on\|off`, `choose "Name" "value"`, `field`, `list`, and after a list each line of it that is in sight, as `line "name" x y w h`. For the kernel's own windows, the menu (`menu`), the bar (`bar`) and 103's page (`page`). An app made with the kit: what it wrote (below). Any other program's window: `no: this program doesn't say what is in it` until 58 |
| `text 7` | What stands in a Terminal, Notes, a message, 103's page (`text page`) or an app made with the kit, as lines |
| `front` | The number of the window in front |
| `memory` | `free 401 of 512 MB, heap 9 MB` |
| `echo 17` | `17`. After a question that got no answer in time, `Line` sends a number nobody used before and drops all that comes before it. Otherwise each later question would get the answer of the one before it |

- **`settled`** is about the desktop, not about what programs make of a click. It means all of: `ps2`'s queue is empty, and so are the keyboard's own (port `0x64`) and QEMU's for the pointer (`vmware(40, 0)`); no Terminal has keys that its program hasn't read (`Tty::pending`) or a paste that isn't all handed on; no visible window's `events` holds any; every program with a window **waits** for its next event (in `poll`, `select` or `epoll` on its `WIN_WAIT` file, where there is none), or has asked `WIN_EVENT` twice since its last event and found none both times: the kit takes all events first and draws afterwards, and sometimes waits without having asked again; no Terminal's program has just ended; nothing is `dirty`, no visible window is `stale` and no visible Terminal has a `Tty` that is `dirty`; `d.queue` and `d.stopping` are empty; and nothing on the screen is in the time in which it takes no press yet
  (13's chooser, `since` in Settings, 103's page). Questions take a press at once, as today.
- **When it is looked at:** after `run_all`, never before it, because a program may just have printed. It says yes only when a whole round since the last input and the last output has found nothing.
- **Who counts as waiting:** a program in `PICK_FILE`, which has a loop of its own and never asks `WIN_EVENT`, and a stopped program. **What never settles is named:** keys typed to a program that doesn't read, a Terminal that prints without end. `settled but N` leaves out Terminals too. Something that draws all the time, the Monitor or one that is left out, holds up nothing: what was to be drawn when all else was done is in the next drawing, and that is waited for.
- **While AXIOM turns off** (`leaving()`), presses are taken and dropped. Then the answer is `no: AXIOM is turning off`.
- **What it can't tell:** `xserver` and `winrun` empty their queue before their program has looked at anything, and a program that was just started has no window yet. For those a test waits for what it looks for: `until_window("Title")`, `until_text(7, "..")`, `until_picture(..)`. A window that is meant to be deaf, such as `stuck deaf`'s, is left out by name: `settled but 9`.
- It is looked at in the main loop, at most 16 bytes in and 256 out each time round. **It never waits for the port,** as `serial` does for the log: what the port won't take now stays for the next round, up to 64 KB, or an asker who doesn't read would stop every program. Memory is asked about before the only long answer, `windows`; it is `no: there isn't enough free memory to say it` then. The short ones are always given: when memory is low is when somebody asks. While something is left, the round counts as busy: otherwise AXIOM would idle between two pieces.
- The firmware uses that port as a second console, for reading too (`BdsPlatform.c` in edk2, not checked for the one installed here): the loader's text comes out there, and what is sent early counts as typed. The kernel empties it and says `axiom driven 1`. `Line` drops all before that and sends nothing until then, **nor from the moment it expects a restart until the next one.** One that nobody expected shows too: the firmware writes control characters, which no answer has. `Line` always reads, in a thread of its own: when nobody takes what the firmware writes there, the firmware waits for ever, and AXIOM doesn't start. The firmware's text can come in the middle of an answer; `axiom driven 1` ends that answer. It says so once for each start, so **one process has the line from before the kernel starts until AXIOM is off:** the test, or the one that `--drive` leaves behind. Nothing is asked of memory while a program is in the middle of something; a list of windows is made when it is asked for.
- Titles and texts go out on this line and **never into the log**.

### In the tests

- `Remote::click(x, y, times)`: point; ask `took` until the pointer is there, give or take one dot; press; ask until `downs` has gone up; let go; the same; then `settled`. For a double click all four go out one right after the other, and then `downs` has to be two higher: it must come within 450 ms. They are four commands: QEMU tells only the last state of the buttons at the end of each. **And the other way round:** without the sleeps two clicks at one place would become a double click, so `Remote` knows its last click and waits until 450 ms are over. Tests give places on a screen of 1280 by 800; where the pointer then has to be is worked out with the size `screen` says.
- **What is said when it fails:** `the click never reached AXIOM (took: ..)`, `AXIOM took the click at 40, 780, and then: <settled's answer>`, or `AXIOM doesn't answer`, when the line is silent. The time for each is a fifth of `limit()`, at least twice the 5 seconds after which `settled` itself says no; it is asked again until then. When AXIOM is gone after a click or a key, that is a failure too, unless the test has said so (`last_click`, `ends`).
- **A click that was taken and did nothing leaves everything settled,** and that is the very case under "Why". So `Remote` keeps the last one with what `took`, `settled` and `windows` said before and after, and **every later failure of that test prints it:** `the last click, at 40, 780, was taken; before it the menu was open, after it too`.
- **Turning off and restarting:** the menu acts on the press, and AXIOM can be gone before the button is let go. `last_click(..)` is for that: it sends both at once, and a line that has closed or belongs to the firmware again is no failure. `appears(n)` waits for the next start, and `off` for the end.
- **A question costs AXIOM a round,** and with a thousand programs calculating a round is a third of a second. So `Remote` remembers the last counts while nothing was sent, and a key goes out together with its release and what is held with it, up to what the keyboard's own queue holds. Asked before and after each, one line took 26 seconds to type.
- `Remote::press("Settings")` looks the control up by name, in the open menu, then in the window in front, then in the bar, and clicks its middle. No name, or two: it fails with the list. `Remote::type_text` the same with `keys`.
- **A key only goes to a window that is there.** Alt+F4 before the program has its window closes the Terminal, and the program is never asked: that fits what STATUS says of `a_program_is_asked_to_close`. So after starting something a test waits with `until_window(..)` before it types, and after a command in the Terminal with `until_waits()`, before it turns AXIOM off.
- `Remote::wait` stays for what only the screen can show. A test that needs a time to pass (a clock, 13's half second) says `pass(ms, why)`. **`tests/docs.rs` counts `thread::sleep` in `tests/`:** the number may fall and never rise.
- When a test of the desktop fails, it prints `windows`, `took`, and where the picture is, before the log.
- **Apps made with the kit** get `AXIOM_DRIVEN=1` from the desktop when the setting is there. Then after each drawing that changed something the kit writes `/run/driven/<window>`: its controls (`Ui::places`) with their names, and the text of its long fields, in the form of the answers above, **before it waits again**. `Check` is `check`, `Choose` is `choose`, `Text` is `field`; a picture is left out. `controls` and `text` read that. **It is a program's word:** any program can write there. The kernel reads only an ordinary file, follows no link, takes at most 64 KB and only lines of the forms above, and doubles a `.` at the beginning. 104 needs it: the desktop's own apps leave the kernel there.

### For whoever has only a terminal

```
cargo run -- --drive                        starts AXIOM without a window, and comes back when the desktop is there
target/debug/axiom-os --do windows          any question of the line
                      --do 'click 40 780'   also: double, right, drag X Y X Y, wheel N
                      --do 'press "Save"'   a button, a line of a menu or a list, by name; also: double "notes.txt"
                      --do 'type "ls /home\n"'
                      --do 'key ctrl+s'
                      --do 'picture out.png'   the screen; 'picture 7 out.png' one window
                      --do 'log 50'         the last lines of the kernel's log
                      --do stop
```

- Every one of them ends when AXIOM has settled, prints what `windows` says is in front, and ends with 0, or with 1 and one sentence. `type` and `press` say no when nothing has the keys or the name isn't there.
- **A process stays behind** that has started QEMU, holds the lock on the `--data` file and the folder with the disk, as the workshop does today until AXIOM is off, and counts the time. It has a session of its own, and its output goes to a file: a shell that reads until the end of the output would otherwise wait until AXIOM is off. `--do` hands its command to it through a socket in `target/drive/`, a folder only its owner can open, one after the other; it alone talks to AXIOM. The log is there too. A second one: `AXIOM is already running. Stop it with: target/debug/axiom-os --do stop`.
- `stop`, and 30 minutes without a question, turn AXIOM off as a person would. A question in the way is said: `AXIOM asks: Save changes to notes.txt? Answer it, or: --do 'stop now'`. After the 30 minutes and 5 more it is `stop now`: that presses `Turn off anyway` (103; before it, the button of today's question that throws away) and waits until AXIOM is off, because files are written up to 30 seconds after they were saved. QEMU is ended only when the line has been silent for 30 seconds, and then it says `AXIOM didn't answer and was ended. The last changes may be missing.` `--add` and `--data` work with it; without `--data` nothing is kept. **Never `axiom-data.img` unless it is named.**
- `--do` is asked of the finished program, as above, because `cargo run` would build first. A change is seen after `stop` and `--drive`.
- The PNG is written by `src/drive.rs`: eight bits, no filter, `deflate` blocks that aren't packed. A crate was turned down for 60 lines.

### Many times

`./again.sh NAME 50 8` builds the tests, runs `NAME` 50 times, 8 at once, and says `50 runs: 49 passed, 1 failed`, and where the output of the failed ones is. It runs behind this computer's other programs (`nice`). Each run is a process of its own, because the tests' files are named after the process (`temp` in `tests/common/mod.rs`). `NAME` is a test's name, or a part that fits only one.
A fourth word `busy` keeps every processor of this computer at work beside it, since most of STATUS's cases came on a busy one. `limit()` is then four times as long. **A lost click looks exactly like a slow computer:** the test waits until its time is over. So every run that didn't pass counts as failed, and the first line of what each one said is shown. From stage 2 on the test itself says which of the two it was. It ends with 1 when one failed. `AXIOM_NO_SKIP=1` is always on. Each run has a folder of its own as `TMPDIR`, and what a test keeps for looking at it later goes there too, not into one place in `target/` that eight runs would share.

## Stages

1. **Many times.** First, so that the next stages have a number to be measured by: each test of the desktop that STATUS calls unexplained, 200 times, busy. That is only the first number, and STATUS has it; "Done when" asks for 1,000. Also the order of keys and clicks. **Built.**
2. **The line:** `screen`, `took`, `settled`, `windows`, `front`, `memory`. `Remote::click` and `keys` ask. **Built.**
3. **`controls`, `text`, `press`.** Tests that count dots go over to names, a few at a time, as they are touched.
4. **`--drive` and `--do`.**
5. **Controls of programs,** through 58's tree, once that is built.

## Done when

- The tests named under "Why" pass 1,000 times each on a busy computer; or what they failed by is known, and it wasn't the test.
- The sleeps in `tests/common/mod.rs` that follow an event are gone, and `cargo test` is no slower.
- Somebody who has never seen the code makes a file in the Terminal, opens it in Notes, writes a line, saves it and shows a picture of it, with `--do` alone and the page in `docs/BUILD_AND_TEST.md`.

## Tests

- `tests/driven.rs`: quoting there and back with every byte; lines that are too long, cut, or nonsense.
- `the_line_is_dead_without_its_setting`: bytes on the second port change nothing and nothing answers. The same bytes are answered with the setting, and in both cases they are sent only after `kernel ready`.
- `keys_and_clicks_keep_their_order`: a program keeps the desktop from its turn for seconds; a key, a click on the button for the menu, two keys, 600 movements, a press there that is let go of elsewhere, two keys: the first key after each click closes the menu, all others are typed. **Built.** A key straight after a click isn't tested: when both come between two looks of the kernel at its devices, the key counts first, and nobody can tell any more.
- `settled_tells_the_truth`: `stuck deaf`, which takes no events, is named, and left out when asked. A program of the kit that takes 300 ms to draw isn't settled before, also when a control has moved: the picture at the `yes` shows the new drawing. A program that has just printed, and one with the box for files open. A hidden Monitor keeps nobody waiting.
  While a command runs, and while a program only looks at its terminal, `waits` isn't said.
- `a_lost_click_is_told_apart`: a test's setting makes the kernel drop the third press: the sentence is the first; a button that does nothing: what the test then waits for doesn't come, and the failure names the click and that it was taken.
- `--drive` and `--do` against each other in one test, `stop` included; the PNG read by AXIOM's own `picture/png.rs`.
- `attack`: a program inside finds no way to that port: `ioperm` (173) and `iopl` (172) stay refused, and `out` to `0x2F8` ends the program that tries. A program that writes lies, a pipe, a link and 1 GB into `/run/driven`.

## Open questions

- Let QEMU take the picture, as now, or the kernel? Default: QEMU: it shows what a person would see, also when the kernel is wrong about it.
- May agents use this on the owner's own files? Default: only with `--data axiom-data.img` typed out.

## Documents to write from

- QEMU Machine Protocol reference: `input-send-event`, `screendump`; QEMU's manual on `-serial` and `-fw_cfg`.
- PC16550D data sheet: line status and data registers.
- PNG specification, third edition; RFC 1950 and 1951, stored blocks.
