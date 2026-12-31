# 107. A terminal that programs can rely on

**Status:** Not built.
**Needs first:** nothing.

## Why

AXIOM tells every program that its terminal is an `xterm-256color` (`TERM`, in `task.rs`). Programs believe that and use what such a terminal can do. Read in `term.rs`, `tty.rs` and `desktop.rs` on 2026-12-31, not tried with each program:

- **It never answers.** A program that asks where the cursor is (`CSI 6 n`) or what the terminal is (`CSI c`) waits until its own patience ends. `Tty::out` can only draw.
- **The mouse does nothing in a program.** Modes 1000, 1002, 1003 and 1006 aren't known. The wheel moves AXIOM's own lines, which a program with the whole screen doesn't have.
- **Signs are misread.** `CSI > 4 ; 2 m`, with which `vim` asks about keys, turns on underlining and dim letters, because the `m` arm of `csi` doesn't look at `private`. `CSI ? u` moves the cursor. `CSI < u` ends at the `<` and prints a `u`.
- **Frames come out as letters.** `ESC ( 0` chooses line drawing; AXIOM skips it, and the frame is shown as `lqqqk`.
- **Character 7 does nothing.** Whoever waits for a long build hears and sees nothing. 10 left it for later.
- In line mode Control+W and Control+V do nothing special (`docs/STATUS.md`).

47 wants `vim` and `tmux` to work as at home. Techies judge a system by its terminal first.

## In scope

- Everything above. Slanted and struck-out letters, and drawing all at once (mode 2026).
- Last: finding a text in earlier lines, and tabs.

## Out of scope

- Windows split into parts: `tmux` does that well. Pictures in the terminal (sixel and its kin).
- Selecting and pasting: 13, built. A history that is kept: 25. The volume: 45. Joined letters (Arabic, emoji of several signs): 59.
- Moving the Terminal out of the kernel: 104 keeps it there, because it has to work when nothing else does.
- Remote terminals. What `ssh` runs elsewhere gets the same terminal through the same signs.

## Design

**What AXIOM claims, it does; what it doesn't do, it doesn't claim.** `TERM` stays `xterm-256color`: nearly every program knows it, and every computer that one reaches with `ssh` does. The list of what that name promises is in `terminfo`; stage 1 goes through it once and writes down what is still missing.

**An answer is typed text, and typed text can be a command.** This is the old way to attack a terminal: a file that is only shown (`cat letter.txt`) asks a question, and the answer lands on the shell's line. Three things hold together:

1. Answers have fixed forms made of numbers. Nothing that a program chose ever comes back: no title, no colour's name, no text from the screen.
2. An answer goes only to the program in front that asked itself, in single-key mode: the same rule as for a marked paste (`Tty::marked`). Whoever uses line mode gets none.
3. No answer has an Enter or any other control character but `ESC`.

**Shift gives the mouse back to the person.** When a program has taken the mouse, Shift with a click or the wheel does what AXIOM does otherwise: select, look at earlier lines. That is how other terminals do it.

**Character 7 never frightens and never floods.** A short sound at most once a second, and a mark on the window's button in the bar when it isn't in front.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/term.rs` | Signs told apart by what stands before them; line drawing; slanted and struck out; mouse modes; held drawing; what was asked (`asked`); finding a text |
| `system/kernel/src/tty.rs` | `Tty::out` gives answers; Control+W and Control+V in line mode |
| `system/kernel/src/desktop.rs` | The mouse to programs; character 7; the line for finding; tabs |
| `system/kernel/src/snd.rs` | One short sound of the kernel's own |
| `system/kernel/src/settings/text.rs` | `terminal-sound` |
| `tests/font.rs` | The terminal's cells are tested there already (`after`, `lines`) |
| `tests/axiom.rs` | The tests below; steps in `attack` |
| `system/userland/src/bin/terms.rs` | Asks each question and prints what came, for tests |

## Contracts

### Signs

- `private: bool` becomes `before: u8`: 0, `?`, `>`, `=` or `<`, the first such character after `CSI`. `middle: u8` keeps a character from 32 to 47 before the last one. Every arm of `csi` says which `before` and `middle` it is for; one that isn't named does nothing. So `CSI > 4 ; 2 m`, `CSI ? u`, `CSI < u`, `CSI 2 SP q` change nothing until somebody builds them.
- `:` and `;` are told apart: `4:3` is one part, a curly underline, shown as an ordinary one; `4;3` is two. `38:2::R:G:B` and `38;2;R;G;B` give the same colour.
- `ESC ( B`, `ESC ( 0`, `ESC ) B`, `ESC ) 0` choose for the first and the second set; characters 14 and 15 change between them. With `0` chosen, `` ` `` to `~` are the line drawing of the VT100: `j k l m n q t u v w x` are `┘ ┐ ┌ └ ┼ ─ ├ ┤ ┴ ┬ │`, `a` is `▒`, `` ` `` `◆`, `f` `°`, `g` `±`, `~` `·`, `o p r s` `⎺ ⎻ ⎼ ⎽`, `y z` `≤ ≥`, `{` `π`, `|` `≠`, `}` `£`. A sign that AXIOM's lettering lacks is shown as the nearest it has; `tests/font.rs` says which. `ESC c` and `ESC [ ! p` go back to `B`.
- `ESC P`, `ESC X`, `ESC ^`, `ESC _` begin a text that ends with `ESC \`. All of it is dropped. Today its characters are printed.
- `CSI 3 m`, `23`: slanted. `CSI 9 m`, `29`: struck out. `CSI 21 m`: underlined. `CSI 5 m` (blinking) stays without effect. `Cell` is held a thousand lines deep and has one byte to spare today (15 of 16): the new marks go into that byte, and a test says that `size_of::<Cell>()` is still 16.
- `CSI ? 2026 h` holds back drawing until `CSI ? 2026 l`, or for 150 ms at most. The cells change meanwhile; the window shows what there was.
- `CSI ? 7 l` and `h` turn off and on that a full row goes on in the next.
- `CSI ? 1049 l` also gives back the pen and the chosen sets.

### Answers

`Term::asked: Option<Ask>` holds the last question of one call of `write`; `Tty::out` takes it, as it takes `told`. At most one answer for each write of a program, the last question's: a program asks and waits. **An exception:** `CSI c` after another question in the same write is how programs find out that the other isn't known, so both are answered, in order. More than those two are dropped.

| Question | Answer |
|---|---|
| `CSI 5 n` | `ESC [ 0 n` |
| `CSI 6 n` | `ESC [ row ; column R`, both from 1 |
| `CSI c`, `CSI 0 c` | `ESC [ ? 1 ; 2 c`: a VT100 with extras. **Not** more, or programs would use what isn't there |
| `CSI > c`, `CSI > 0 c` | `ESC [ > 0 ; 0 ; 0 c` |
| `CSI ? N $ p` (which modes are on) | `ESC [ ? N ; 1 $ y` when on, `2` when off, `0` for a number AXIOM doesn't know |
| `CSI 18 t` | `ESC [ 8 ; rows ; columns t` |
| `OSC 10 ; ? ` and `OSC 11 ; ?` | `ESC ] 10 ; rgb:RRRR/GGGG/BBBB ESC \` with AXIOM's own two colours. Programs choose light or dark by it |
| `CSI 21 t` (the title), `DCS $ q`, `DCS + q`, `OSC 4 ; N ; ?`, `OSC 52` and all else | none, and never |

- It goes out when `keys() && who == pgrp && who == began && who != 0`, word for word the rule for `told`. Otherwise it is dropped, never kept for later.
- It goes into `Tty::ready` directly, not through `Tty::input`: it is no key, so `ISIG` and `ECHO` don't see it. It waits behind a paste that is under way, as keys do (`send` in `Desk::key`): an answer in the middle of a paste would be a part of it. So `Tty::out` hands it to the window, which knows of the paste.
- A program that doesn't read gets no more: with 4,096 bytes unread in `ready` answers are dropped.
- The serial line (`Screen::Serial`) and a pseudo-terminal (`Screen::Pty`) answer nothing: there the program at the other end is the terminal.

### The mouse

- `CSI ? 1000 h`: buttons. `1002`: also movement with a button down. `1003`: all movement. `1006`: the form `ESC [ < code ; column ; row M`, and `m` when a button is let go. Without 1006, the old form in three bytes, which can't say more than column 223: beyond it nothing is sent.
- Codes: 0 left, 1 middle, 2 right, 3 let go (old form only), +32 for movement, 64 wheel up, 65 wheel down, +4 Shift, +8 Alt, +16 Control. Shift is never sent, because it belongs to the person.
- The modes count under the same rule as mode 2004: `Tty::marks` becomes a set of what the program in front turned on itself, in single-key mode. When that program ends without turning them off, the person has the mouse back at the next look, because the job in front is another one.
- With the whole screen taken (`alt`) and no mouse mode, the wheel sends three times the arrow up or down, as `xterm` does with `alternateScroll`: so it moves `less` and `man`.
- Movement goes out only when the cell changes, and only the last one waits when the program is slow. A press or a release is never left out, unless 4,096 bytes wait.
- The middle button pastes as today when no program has the mouse, and with Shift always.

### Character 7

- In `St::Text` only. In a title it ends the title, as today.
- **Heard:** a sine of 800 Hz for 80 ms at a quarter of full strength, made by the kernel, mixed with whatever plays. At most one a second for all terminals together. Never in a safe start, never while no sound card is there. A program that holds the sound card isn't disturbed: there is only one mixer.
- **Seen:** the window's button in the bar gets a dot until the window is in front.
- The Settings window has a line `Sound when a terminal calls`, `On` or `Off`; in `/etc/axiom/settings` it is `terminal-sound = yes`. It follows the rules of 14 for a new key.

### Line mode

- Control+W (`cc[14]`, 23) rubs out the word before the cursor: spaces, then what is no space. Control+V (`cc[15]`, 22) takes the next key as it is, shown as `^` and a letter. Both only with `IEXTEN`, as on Linux. Control letters that are typed are shown as `^A` with `ECHOCTL`, and rubbing one out takes two cells.
- Control+R (`cc[12]`, 18) shows the line again.
- `stty -a` shows the three keys, and `stty werase` changes one.

### Finding, and tabs

- **Control+Shift+F** opens a line at the lower edge of the window: `Find: `. Letters go there and not to the program. It finds in the earlier lines and the screen, from the bottom up, without looking at capitals unless one was typed. Enter: the next one further up. Shift+Enter: down. Escape: back. What was found is selected, so Control+Shift+C copies it. Nothing found: `Not found.` in the same line.
- **Tabs.** Control+Shift+T opens one, Control+PgUp and Control+PgDn change, Control+Shift+W closes one after the question that closing a window asks. A row of names at the top, only when there are two or more; `Body::Term` then holds a list. 32 tabs in a window at most. Each has its own `Tty`, so every rule about jobs stays as it is.

## Stages

1. **Signs that are misread,** line drawing, texts that are dropped, slanted and struck out, and the list of what `xterm-256color` promises and AXIOM lacks, in `docs/STATUS.md`.
2. **Answers.** 3. **The mouse.** 4. **Character 7.** 5. **Line mode.** 6. **Finding.** 7. **Tabs.**

Each stands alone and is useful by itself. 2 and 3 share the rule about who may ask: whoever builds the second uses the first's.

## Done when

- `vim`, `tmux`, `less`, `htop` and `mc` from this computer are used for ten minutes each by a person who knows them: no stray letters, frames are frames, the mouse works in each that uses it, and `tmux` starts without its pause.
- `docs/STATUS.md` names every entry of `infocmp -1 xterm-256color` that AXIOM doesn't do.
- A file with every question of the table in it, shown with `cat` in AXIOM's shell and in bash: nothing appears on the shell's line.

## Tests

- In `tests/font.rs`, without QEMU: each sign of "Signs" with what the cells are afterwards; `CSI > 4 ; 2 m` leaves the pen alone; every string of up to 4 characters after `ESC` from a list of 24 leaves the reader in `St::Text` after `ESC \` and a letter; at random for a second, no panic and no cell outside.
- `a_terminal_answers`: `terms` asks each question in single-key mode and gets exactly the table's answer; in line mode and from the background it gets none.
- `a_shown_file_types_nothing`: the third point of "Done when", also with half a question at the end of the file and the other half printed by the shell.
- `programs_get_the_mouse`: a click, a drag and the wheel; with Shift the text is selected; after signal 9 to the program the wheel moves the earlier lines again.
- `a_terminal_calls`: 1,000 times character 7 in a second makes one sound and one dot.
- `words_are_rubbed_out`, `a_text_is_found`, `tabs_are_separate`.
- `attack`: a million questions without reading an answer; a question split over two writes of two programs; mouse modes from the background; mode 2026 turned on and never off; 32 tabs opened and closed while their programs print.

## Open questions

- Which answer to `CSI c`? Default: `? 1 ; 2`. If a program from "Done when" does less than it could because of it, `? 62 ; 22`, and the reason goes into the table.
- Keys with Shift, Control or Alt and an arrow (`ESC [ 1 ; 5 C`): today the arrow alone is sent. Default: with stage 1, because `terminfo` promises them (`kRIT5` and its kin).
- Links in the terminal (`OSC 8`)? Default: the text is shown and the address dropped. Opening one is a question for 51.
- Does mode 1004, being told when the window comes to the front, need the same rule as answers? Default: yes, and it comes with stage 3.

## Documents to write from

- "XTerm Control Sequences" (invisible-island.net), for every sign and answer here.
- `terminfo(5)`, and `infocmp -1 xterm-256color` on this computer.
- [13, clipboard](13-clipboard.md), "Terminal", for who may turn on marks; [47, developers](47-developers.md), stage 1; [104](104-the-desktops-apps-as-programs.md).
- `termios(3)`: `VWERASE`, `VLNEXT`, `VREPRINT`, `IEXTEN`, `ECHOCTL`.
