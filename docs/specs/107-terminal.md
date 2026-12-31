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

**What AXIOM claims, it does; what it doesn't do, it doesn't claim.** `TERM` stays `xterm-256color`: nearly every program knows it, and every computer that one reaches with `ssh` does. The list of what that name promises is in `terminfo`; stage 1 goes through it once, builds what costs little, and `docs/STATUS.md` names the rest.

**An answer is typed text, and typed text can be a command.** This is the old way to attack a terminal: a file that is only shown (`cat letter.txt`) asks a question, and the answer lands on the shell's line. Four things hold together:

1. Answers have fixed forms. The only thing in them that a program can choose are digits: the number of a mode, and where the cursor is. No title, no colour's name, no text from the screen ever comes back.
2. An answer goes only to a program that asked itself and that reads single keys: `Tty::may` below. Whoever uses line mode gets none.
3. No answer has an Enter or any other control character but `ESC`.
4. An answer that its program didn't read is gone when another job comes in front.

**And whoever reads single keys must not print what others wrote as it is.** AXIOM's own shell does: it is in front, reads single keys, and prints the current folder's name in its prompt. A folder with `ESC [ 6 n` in its name would make it ask, and ask again at each redraw. So its prompt, its lists of names, and the line that is being typed, into which Tab and earlier lines put names, show such characters as `�`.

**What stays open,** as with every terminal of this kind: `ssh` and `script` print in single-key mode what the other side shows. A file shown there can put an answer on *that* shell's line, up to `11;rgb:0d0d/1212/2020`. It isn't run until the person presses Enter. The same holds for a Windows program that turned line mode off itself. `docs/STATUS.md` says so. For DOS programs it is closed: `dosrun` reads single keys all the time and passes character 27 on today, so a DOS program that shows a file would ask as well. From now on it lets through only what `ANSI.SYS` did on a PC, colours and moving the cursor (`CSI` with only numbers and `;`, ending in `A` to `D`, `H`, `f`, `J`, `K`, `m`, `s` or `u`). Any other 27 is shown as `←`, the sign that DOS has for it.

**Shift gives the mouse back to the person.** When a program has taken the mouse, Shift with a click or the wheel does what AXIOM does otherwise: select, look at earlier lines. That is how other terminals do it.

**Character 7 never frightens and never floods.** A short sound at most once a second, and a mark on the window's button in the bar when it isn't in front.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/term.rs` | Signs told apart by what stands before them; line drawing; slanted and struck out; which modes were asked for (`told`), and the answers to questions (`asked`); finding a text |
| `system/kernel/src/tty.rs` | `Tty::may`, `claims`, `owed`; `front`, the only one that changes `pgrp`; Control+W and Control+V in line mode |
| `system/kernel/src/sys.rs`, `system/kernel/src/task.rs` | `set_modes` is told whose job calls; `Tty::front` in the four places where `pgrp` is set today |
| `system/userland/src/bin/dosrun/main.rs` | After character 27 only what `ANSI.SYS` knew goes out |
| `system/kernel/src/desktop.rs` | Hands out what is owed; the mouse to programs; held drawing; character 7; a fourth row in Settings; the line for finding; tabs |
| `system/kernel/src/ps2.rs` | `Event::Mouse` says whether Shift, Alt and Control were down |
| `system/userland/src/bin/shell.rs` | Names without control characters; passes over `ESC ] …` up to its end |
| `system/kernel/src/snd.rs` | One short sound of the kernel's own |
| `system/kernel/src/settings.rs`, `system/kernel/src/settings/text.rs` | `terminal-sound` |
| `tests/font.rs` | The terminal's cells are tested there already (`after`, `lines`) |
| `tests/axiom.rs` | The tests below; steps in `attack` |
| `system/userland/src/bin/terms.rs` | Asks each question and prints what came, for tests |

## Contracts

### Signs

- In AXIOM's shell, `ESC ]` begins an answer that nobody waits for. It ends at `ESC \`, at 7, at any other control character, which then counts as a key, and after 64 bytes: Alt and `]` sends the same two bytes, and a shell that waited for the end would take no key any more, not even Control+C.
- `private: bool` becomes `before: u8`: 0, `?`, `>`, `=` or `<`, the first such character after `CSI`. `middle: u8` keeps a character from 32 to 47 before the last one. Every arm of `csi` says which `before` and `middle` it is for; one that isn't named does nothing. So `CSI > 4 ; 2 m`, `CSI ? u`, `CSI < u`, `CSI 2 SP q` change nothing until somebody builds them.
- `:` and `;` are told apart: `4:3` is one part, a curly underline, shown as an ordinary one, and `4:0` turns it off; `4;3` is two. `38:2::R:G:B`, `38:2:R:G:B` and `38;2;R;G;B` give the same colour. `58` with what belongs to it, in both forms, is the underline's colour: passed over, numbers and all, or its `2` would dim.
- `ESC ( B`, `ESC ( 0`, `ESC ) B`, `ESC ) 0` choose for the first and the second set; characters 14 and 15 change between them. With `0` chosen, `` ` `` to `~` are the line drawing of the VT100: `j k l m n q t u v w x` are `┘ ┐ ┌ └ ┼ ─ ├ ┤ ┴ ┬ │`, `a` is `▒`, `` ` `` `◆`, `f` `°`, `g` `±`, `~` `·`, `o p r s` `⎺ ⎻ ⎼ ⎽`, `y z` `≤ ≥`, `{` `π`, `|` `≠`, `}` `£`; `b` to `e`, `h` and `i`, pictures of control characters, are blank. A sign that AXIOM's lettering lacks is shown as the nearest it has; `tests/font.rs` says which. `ESC c` and `ESC [ ! p` go back to `B`.
- `ESC P`, `ESC X`, `ESC ^`, `ESC _` begin a text that ends with `ESC \`. All of it is dropped. Today its characters are printed. After 4,096 characters it ends by itself: a shown file with half a one must not swallow what comes later.
- **`ESC` begins a new sign wherever it comes,** also inside another one or in such a text. 24 and 26 end any sign. Today an `ESC` inside `CSI` ends it, and the next character is printed.
- Only what moves the cursor or changes a cell ends the state "the row is full, the next letter goes on below" (`wrap`). Today every sign but `m` does, a question too.
- Built in stage 1 because `terminfo` promises them and they are small: `CSI b` (the last letter again), `CSI Z` (a tab back), `ESC H`, `CSI g`, `CSI 3 g` (tabs), `CSI 4 h` and `l` (letters push others on), `CSI 8 m` and `28` (not shown), F11, F12, and Shift, Control and Alt with arrows, Home, End, PgUp, PgDn and F keys (`ESC [ 1 ; 5 C`).
- `CSI 3 m`, `23`: slanted. `CSI 9 m`, `29`: struck out. `CSI 21 m`: underlined. `CSI 5 m` (blinking) stays without effect. `Cell` is held a thousand lines deep and has one byte to spare today (15 of 16): the new marks go into that byte, and a test says that `size_of::<Cell>()` is still 16.
- **`CSI ? 2026 h` holds back drawing** until `CSI ? 2026 l`, until 150 ms after the first `h` (another `h` doesn't make it longer), or until the window gets another size. `Term` only says that it is held; the clock is in `tick` in `desktop.rs`, because `tests/font.rs` uses `term.rs` without a kernel. `Tty::dirty` stays set meanwhile and `unsettled` counts it. A window that is drawn for another reason, such as coming to the front, shows the cells as they are then.
- `CSI ? 7 l` and `h` turn off and on that a full row goes on in the next.
- `CSI ? 1049 l` also gives back the pen and the chosen sets.

### Answers

`Term::asked` is a list of answers, each made when its question is read, because the cursor may move on within the same write. At most 8 in one call of `write`; more are dropped. `tmux` 3.4 has five questions one behind the other in its program file, `CSI c` first.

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

**Who may ask, and turn on modes.** One rule, in `tty.rs`:

```rust
/// Whether what this job has just printed counts as asked by a program that reads single keys here.
fn may(&self, who: i32) -> bool { self.keys() && who != 0 && who == self.began.get() && (who == self.pgrp.get() || who == self.keyed.get()) }
```

- **`keyed`** is there for programs such as `tmux`: its server, in a session of its own, turns line mode off, prints, asks and reads for the client in front, which does nothing of that (traced on this computer, `tmux` 3.4, 2026-12-31). So the job that turns line mode off with `set_modes` is `keyed`, but **only while the job in front hasn't turned it off itself** since it came to the front; when that does, or line mode comes back, or another job comes to the front, it is 0.
  Without that, a background job could take over from a shell that waits at its prompt: `ask_front` lets it set modes when it ignores signal 22, or when the terminal isn't its own.
- `began` is set as today, and also when a write begins with `ESC`: that is a new sign, whatever somebody else left half done. A file with `ESC [` at its end and a shell that goes on with `6 n` is still refused.
- **`Term` must know before it acts.** Today `csi` carries a mode out inside of `write`, and `Tty::out` looks at `told` afterwards. From now on `out` sets `began`, works out `may`, and gives that to `Term::write`; it can't change within one write. In `tests/font.rs` it is true unless a test says otherwise.
- **Each mode has its own owner.** `Tty::claims` keeps for 2004, 1000, 1002, 1003, 1004 and 1006 which job turned it on. Turning on needs `may`. Turning off needs `may` or to be the owner and `began`: `vim`, `nano` and `tmux` bring line mode back first and turn their modes off after that. Whoever else tries changes nothing. Today one refused claim takes marks away from the program that has them.
- A mode is on while its owner is `pgrp` or `keyed` and `keys()` holds; `CSI ? N $ p` answers from the same. **Marked pastes (2004) are for `pgrp` alone,** as today: a paste of several lines into something that doesn't know marks would run each of them. In `tmux` a person is asked before such a paste, as today.
- **The whole screen (1049, 1047, 47) goes on and off for whoever says so,** as today. Refusing that would leave a person on `vim`'s empty screen, and `reset` couldn't help. `claims` only notes who took it while `may` said yes, for the wheel.
- `ESC c` and `CSI ! p` turn 2004, 1000, 1002, 1003, 1004 and 1006 off when `may` says yes; otherwise they leave these six alone and do the rest. **`ESC c` always leaves the whole screen,** whoever says it: `reset` runs in line mode. Whenever the whole screen goes off, by whatever way, the note in `claims` about it goes too, or the wheel would type arrows on the ordinary screen.
- A window whose program has ended has no owner of anything and nothing owed. Such a program has no shell behind it, so no other job ever comes in front, and nobody could select its last lines.

**How an answer gets there.** `Tty::out` holds the `Term` and knows nothing of windows, and the desktop may be holding the `Tty` already. So it only puts the answer, with its job, into `Tty::owed`: at most 32, more are dropped, and `Tty::flush` empties it. `tick` in `desktop.rs` hands them out when no paste is under way, since in the middle of one an answer would be a part of it: it asks for each whether its job still is `pgrp` or `keyed` and `keys()` holds, puts it into `ready`, and raises `arrived`, without which a program with
edge-triggered `epoll` hangs. It doesn't go through `Tty::input`: it is no key, so `ISIG` and `ECHO` don't see it. `unsettled` counts what is owed.

**What isn't read is dropped.** `ready` holds 16 bits for each byte; one of the free ones marks answers and what the mouse said. When another job comes in front, or line mode comes back, all that has the mark goes. That is done in `Tty::front`, and only when the number really changes: `bash` sets the same one again and again. Otherwise a program that asks and ends would leave its answer to the shell. What a person typed stays, as today.

- A program that doesn't read gets no more: with 4,096 bytes unread in `ready`, what is owed is dropped.
- The serial line (`Screen::Serial`) and a pseudo-terminal (`Screen::Pty`) answer nothing: there the program at the other end is the terminal.

### The mouse

- `CSI ? 1000 h`: buttons. `1002`: also movement with a button down. `1003`: all movement. `1006`: the form `ESC [ < code ; column ; row M`, and `m` when a button is let go. Without 1006, the old form in three bytes, which can't say more than column 223: beyond it nothing is sent.
- Codes: 0 left, 1 middle, 2 right, 3 no button, +32 for movement, 64 wheel up, 65 wheel down, +8 Alt, +16 Control. So movement with no button down is 35 in both forms. Letting go is 3 in the old form; with 1006 it is the button's own code and `m`. Shift belongs to the person and is never sent.
- `ps2::Event::Mouse` gets the state of Shift, Alt and Control as it was at that moment, as keys have it; asked later it may be another one. Each button's press and release goes out by itself; today the desktop looks only whether left and right are both up. A press that a program got is let go there too, also outside of the window (with the nearest cell) and when Shift went down meanwhile.
- **They don't go through `owed`,** or a key typed after a click would come before it: a key goes in as soon as its event is handled, and `AGENTS.md` wants both in their order. What the mouse says goes where that key would go, at that moment: into `ready`, with the mark, past `ISIG` and `ECHO`, and raising `arrived`; or behind a paste that is under way. A movement replaces one that is the last there.
- **Which window:** presses and movement go only to the Terminal in front; the press that brings one there isn't sent. The wheel goes to the one under the pointer, as today. While earlier lines are shown (`scroll` isn't 0), the mouse is the person's: what is under the pointer isn't the program's.
- The modes count for their owner alone (`claims`). When that program ends without turning them off, the person has the mouse back at once, because another job is in front.
- When the program in front took the whole screen itself (`claims` again) and has no mouse mode, the wheel sends three times the arrow up or down, `ESC O A` with `app_keys`, as `xterm` does with `alternateScroll`: so it moves `less` and `man`. By `alt` alone it must not go: a shown file with `CSI ? 1049 h` leaves that on, and the wheel would bring old commands onto the shell's line.
- Movement goes out only when the cell changes. A press or a release is never left out, unless 4,096 bytes wait.
- The middle button pastes as today when no program has the mouse, and with Shift always.

### Character 7

- In `St::Text` only. In a title it ends the title, as today.
- **Heard:** a tone of 800 Hz for 80 ms at a quarter of full strength, mixed with whatever plays, its first and last 5 ms rising and falling. The kernel has no floating point: a table of a quarter of a wave, in whole numbers. A `Voice` takes about 96 KB: with `mem::tight` there is no sound. At most one a second for all terminals together. Never in a safe start, never while no sound card is there. A program that holds the sound card isn't disturbed: there is only one mixer.
- **Seen:** the window's button in the bar gets a dot until the window is in front.
- The Settings window has a line `Sound when a terminal calls`, `On` or `Off`; in `/etc/axiom/settings` it is `terminal-sound yes` or `terminal-sound no`. Without the line, or with anything else there, it is on. That is a fourth row in `ROWS`, and it follows the rules of 14 for a new key. The time and the messages below stand at fixed places today, exactly there: they move down by 48, the window gets 48 higher, the values move right to 220 for all rows, and `take` learns the fourth row. 104 moves that window out of the kernel; whoever builds second takes the row along.

### Line mode

- Control+W (`cc[14]`, 23) rubs out a word as Linux does: first whatever is neither a letter, a digit nor `_`, then those. So of `cp a/b` only the `b` goes. Control+V (`cc[15]`, 22) takes the next key as it is, shown as `^` and a letter. Both only with `IEXTEN`. Control letters that are typed are shown as `^A` with `ECHOCTL`, but for Tab and line ends, and rubbing one out takes two cells (`draw::last` says 1 today). A key that is 0 in `cc` is none.
- Control+R (`cc[12]`, 18) shows the line again, with `IEXTEN` too.
- `stty -a` shows the three keys, and `stty werase` changes one.

### Finding, and tabs

- **Control+Shift+F** opens a line at the lower edge of the window: `Find: `. Letters go there and not to the program. It finds in the earlier lines and the screen, from the bottom up, without looking at capitals unless one was typed. Enter: the next one further up. Shift+Enter: down. Escape: back. What was found is selected, so Control+Shift+C copies it. Nothing found: `Not found.` in the same line.
- **Tabs.** Control+Shift+T opens one, Control+PgUp and Control+PgDn change, Control+Shift+W closes one. With a single tab those keys go to the program. Closing one asks nothing, as closing a Terminal asks nothing today; 103 brings the question, for both.
  - A row of names, 26 dots high, is at the top when there are two or more. When it comes or goes every tab gets a new size, and its job signal 28.
  - `Body::Term` then holds a list. A paste, how far one has scrolled, a question about a paste and the line for finding belong to a tab. Each has its own `Tty`, so every rule about jobs stays as it is.
  - A tab whose program has ended says what a window says today, and a key closes the tab. The last one closes the window. 32 tabs in a window at most.

## Stages

1. **Signs that are misread,** line drawing, texts that are dropped, slanted and struck out, and the list of what `xterm-256color` promises and AXIOM lacks, in `docs/STATUS.md`.
2. **Answers.** 3. **The mouse.** 4. **Character 7.** 5. **Line mode.** 6. **Finding.** 7. **Tabs.**

Each stands alone and is useful by itself. 2 and 3 share the rule about who may ask: whoever builds the second uses the first's.

## Done when

- `vim`, `tmux`, `less`, `htop` and `mc` from this computer are used for ten minutes each by a person who knows them: no stray letters, frames are frames, the mouse works in each that uses it, and `tmux` starts without its pause.
- `docs/STATUS.md` names every entry of `infocmp -1 xterm-256color` that AXIOM doesn't do.
- A file with every question of the table in it, shown with `cat` in AXIOM's shell and in bash: nothing appears on the shell's line. The same for a folder with each question in its name, entered with `cd`. (`bash` 5.2 shows such a name as `^[[6n` in its prompt; tried on 2026-12-31.)

## Tests

- In `tests/font.rs`, without QEMU: each sign of "Signs" with what the cells are afterwards; `CSI > 4 ; 2 m` leaves the pen alone; every string of up to 4 characters after `ESC` from a list of 24 leaves the reader in `St::Text` after `ESC \` and a letter; at random for a second, no panic and no cell outside.
- `a_terminal_answers`: `terms` asks each question in single-key mode and gets exactly the table's answer, also five in one write, in their order; in line mode and from the background it gets none; one that asks and ends at once leaves nothing to the shell; one that waits with edge-triggered `epoll` wakes up.
- `names_ask_nothing`: AXIOM's shell in a folder with `ESC [ 6 n`, with `ESC ] 11 ; ? BEL` and with `ESC [ ? 1003 h` in its name, and Tab beside a file with each, also where it is the only one that fits, and then one more key; the shell's line stays empty, and the mouse is the person's.
- `a_shown_file_types_nothing`: the third point of "Done when", also with half a question at the end of the file and the other half printed by the shell.
- `programs_get_the_mouse`: a click, a drag and the wheel; with Shift the text is selected; after signal 9 to the program the wheel moves the earlier lines again, also when it had taken the whole screen; `cat` of a file with `CSI ? 1049 h` and then the wheel types nothing; a second job in the background that turns the mouse on and off changes nothing for the first; a click and then a key arrive in that order; a program that brings line mode back and then turns everything off, as `vim` does, leaves the old screen, no mouse and no mode; a window whose program has ended can be selected from.
- `a_terminal_calls`: 1,000 times character 7 in a second makes one sound and one dot.
- `a_dos_program_asks_nothing`: one that shows a file with every question and mode in it, and with colours; the colours are there, no key arrives, and the mouse is the person's.
- `words_are_rubbed_out`, `a_text_is_found`, `tabs_are_separate`.
- `attack`: a million questions without reading an answer; a question split over two writes of two programs; mouse modes from the background; mode 2026 turned on and never off; a job in the background that ignores signal 22, and one in a session of its own that still has the terminal open, each turning line mode off and on while a shell waits, and then asking, taking the mouse and turning on 2004; 32 tabs opened and closed while their programs print.

## Open questions

- Which answer to `CSI c`? Default: `? 1 ; 2`. If a program from "Done when" does less than it could because of it, `? 62 ; 22`, and the reason goes into the table.
- Links in the terminal (`OSC 8`)? Default: the text is shown and the address dropped. Opening one is a question for 51.
- Does mode 1004, being told when the window comes to the front, need the same rule as answers? Default: yes, with an owner like the others, and it comes with stage 3.

## Documents to write from

- "XTerm Control Sequences" (invisible-island.net), for every sign and answer here.
- `terminfo(5)`, and `infocmp -1 xterm-256color` on this computer.
- [13, clipboard](13-clipboard.md), "Terminal", for who may turn on marks; [47, developers](47-developers.md), stage 1; [104](104-the-desktops-apps-as-programs.md).
- `termios(3)`: `VWERASE`, `VLNEXT`, `VREPRINT`, `IEXTEN`, `ECHOCTL`.
