# 13. One clipboard, text selection, and open and save boxes

**Status:** Built 2026-12-29, all four stages. X11 programs joined in with stage 3 of 07, the same day.
**Needs first:** nothing.

## Why

`docs/STATUS.md`: "Windows text boxes have no selection, copy, or open and save boxes. The
clipboard is per program."

- `winrun/gui.rs`, under the comment "Clipboard, kept inside the program":
  `SetClipboardData` stores a handle in the program's own state. Text copied in one program
  cannot be pasted into another.
- The kernel's own apps have no clipboard at all: the text in Notes (`notes.rs`) has a place
  (`x`, `y`) and no selection; `Body::Term` in `desktop.rs` has `scroll` and no selection.
- `GetOpenFileNameW` and `GetSaveFileNameW` are in the list of names in `more()` at the end
  of `winrun/res.rs` that answer "no", so "Open..." and "Save as..." in a Windows program do
  nothing.

Copying a line from a terminal into a text editor is among the first things a person tries.

## In scope

- One system clipboard holding text, reachable by every kind of program.
- Selecting and copying in the Terminal and Notes; pasting into both.
- Selection, cut, copy and paste in Windows text boxes.
- A system file chooser, and the two Windows functions on top of it.

## Out of scope

- Pictures and files on the clipboard. A Windows program can still put other formats on its
  own clipboard for itself, as today. Now 102.
- Drag and drop: 102.
- X11 programs. Spec 07, stage 3, has joined them to this clipboard.
- "Save as" in Notes, and undoing more than one step: 28.
- Choosing folders or several files: 116 for the box, 33 for Windows programs.
- Colour and print boxes (in the list `more()` in `res.rs`). The one for fonts came with stage 3 of 30.
- Asking a person before a program reads the clipboard: 51. **Until then every program can read and
  replace it, also in the background.** `docs/STATUS.md` says so.

## Design

**The clipboard lives in the kernel, as one piece of UTF-8 text.** The desktop owns the
windows and the keyboard, and the kernel's own apps need it without a system call. Programs
reach it through two new calls. It has a count that goes up with every change, so that 07 and `winrun`
can tell whether somebody else copied since. What is on it is never logged, not even with `log_passing!`,
nor written to a disk, and it is gone after a restart.

**The file chooser is the Files window in a second mode.** `Body::Files` already lists a
folder, moves about and selects. A program asks for a file through one call that waits until
the person picks or cancels. Every kind of program then gets the same box, and it looks like
the rest of AXIOM.

**A paste never runs a command that the person didn't see.** Text with line ends is wrapped for programs that
ask for that, and asked about for all others.

In a safe start both work: neither is a driver nor starts by itself.

Turned down: `winrun` drawing its own box with its own controls. It would be a second file
browser to keep working, and Linux and DOS programs could not use it. Also turned down: commands `copy` and
`paste` inside the shell. A command inside it gets no standard input, `paste` is a standard tool that
joins files, and `copy a b` is how people from DOS copy a file.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/desktop.rs` | The clipboard and its count; selection and a waiting paste in `Body::Term`; the keys and the mouse in Terminal and Notes; `Body::Files` gains `pick: Option<Pick>` |
| `system/kernel/src/term.rs` | Which rows go on in the next; `gone`; the selection, `text(from, to)`, drawing it; mode 2004 |
| `system/kernel/src/notes.rs` | The selection, `selected`, `replace`, one step back |
| `system/kernel/src/tty.rs` | A limit for an unfinished line in windows too; how much a paste may give |
| `system/kernel/src/sys.rs` | Arms `0xA00B`, `0xA00C`, `0xA00D` |
| `system/userland/src/lib.rs` | The three constants, and `clip_set(&str) -> io::Result<u64>`, `clip_get() -> io::Result<(String, u64)>`, `pick_file(..) -> io::Result<Option<PathBuf>>` |
| `system/userland/src/bin/clip.rs` | **new**: the command `clip`, at `/axiom/clip` with a link in `/bin`, as `beep` has |
| `system/userland/src/bin/shell.rs` | Two lines in `HELP`; what `copy` says; pasting while a line is typed |
| `system/userland/src/bin/winrun/clip.rs` | **new**: the clipboard functions, which call the kernel |
| `system/userland/src/bin/winrun/gui.rs` | Text-box selection. `OpenClipboard`, `CloseClipboard` and `IsClipboardFormatAvailable` leave the two lists of names there |
| `system/userland/src/bin/winrun/res.rs` | `GetOpenFileNameW` and `GetSaveFileNameW` leave the list `more()`, or the list hides the new functions; both, their `A` forms and `CommDlgExtendedError` are new |
| `build.rs` | Puts `clip` on the disk |
| `tests/notes.rs`, `tests/font.rs` | The selection in both, without QEMU |
| `docs/ARCHITECTURE.md` | Three rows in the table of AXIOM's own calls |

## Contracts

### Calls

| Number | Name | Arguments | Answer |
|---|---|---|---|
| `0xA00B` | `CLIP_SET` | text address, length | The new count, never 0. Error 22 when longer than 1 MB or not valid UTF-8, 14 for a bad address, 12 without memory. After an error the old text is still there. Length 0 empties it, also without memory |
| `0xA00C` | `CLIP_GET` | buffer address, capacity, address for the count (`u64`; 0 for none) | The clipboard's full length; copies the smaller of that and the capacity, cut at bytes. Capacity 0 just asks |
| `0xA00D` | `PICK_FILE` | mode (0 open, 1 save), request address, buffer address, capacity | Length of the chosen path written to the buffer; 0 when cancelled |

- The request of `PICK_FILE` is six `u64`: title, starting path, suggested name, extension without a dot (each an address,
  or 0 for none), flags (1: capitals don't matter), and 0. Modes and flags that aren't known: 22.
- The title is read with `sys::text`; path, name and extension with `sys::path`. The answer is `name::raw` of the path, and its
  length counts those bytes. The capacity must be at least 4096, else 34 at once.
- "A service" is everything a service started, also when its own parent has ended (`Proc::service`).
- Refusals in this order, so that a test in a script reaches the first ones: all addresses and the capacity; then error 6 for a script or a service, where
  nobody could answer; 16 for a second box of the same program; 24 above 60 windows; 12 without memory.
- `PICK_FILE` waits in a loop on `task::block()` and holds nothing of the desktop meanwhile. **Whatever ends the loop, the box and its question go in one place,
  before the arm returns**; `program_gone` does it as well. After the wait: `mem::room` for the answer, take it, `mem::still(.., true)`, write.
  A signal gives error 4 and closes the box; the call isn't started again by itself.
- Zero bytes are allowed on the clipboard. `clip_get` in `lib.rs` asks again until what it got is whole.

### The command `clip`

`program | clip` copies what it reads; `clip --paste` prints the clipboard as it is. More than 1 MB, or bytes that aren't text: a
message, exit 1, and the clipboard stays as it was. Typing `copy` in the shell says that `cp` copies files and `clip` fills the clipboard.

### Keys and mouse in the kernel's apps

| Where | Action | Result |
|---|---|---|
| Terminal | drag with the left button | selects whole cells, across lines, scrolling when the pointer leaves the top or bottom |
| Terminal | double-click | selects a word |
| Terminal | Control+Shift+C | copies the selection. Nothing selected: does nothing, and never interrupts |
| Terminal | Control+Shift+V, or middle click | pastes |
| Notes | Shift+arrows, Home, End, Page Up and Down; drag; double-click | selects |
| Notes | Control+C, Control+X, Control+V, Control+A | copy, cut, paste, select all |
| Notes | Control+Z | puts back what the last cut, paste or typing over a selection took away, once |

- The copy keys in the Terminal are looked for by `code` (0x2E, 0x2F), before anything else it does with keys: with Control, C is
  character 3 whether Shift is down or not. Control+C alone still sends the interrupt.
- Shift, Control and Alt alone (codes 0x2A, 0x36, 0x1D, 0x9D, 0x38, 0xB8) do nothing in the kernel's own apps: they don't close, scroll or end a selection.
  While something is selected in a terminal whose program has ended, only Escape and Enter close it.
- A drag in Terminal or Notes goes to that window until the button is up. While the pointer is above or below it, `tick` scrolls a line every 50 ms.
- An edge in the second half of a wide letter takes the whole letter.
- **What is selected stays on its text.** `Term` counts the lines it ever dropped (`gone`); a place is a line counted from the first ever, and a cell.
  `text(from, to)` takes any two places in any order, leaves out what is gone, and never indexes without `get`. The selection ends when the size changes, on modes
  47, 1047 and 1049, on `CSI 3 J`, when something is written into one of its lines, and at a scroll that doesn't put its lines into the history.
- Each row remembers whether its text goes on in the next. Such rows are joined as they are, so that a long command is copied as one line; the empty cell left
  where a wide letter didn't fit is left out. Other rows lose the spaces at their end and are joined with `\n`.
- **Cut takes the text out only after the clipboard has it.** Refused, nothing changes, and a message says `This is too much to copy at once.` or
  `There isn't enough free memory to copy this.` Where Notes may not change a text, copying works and nothing else does.
- `notes::Text::replace` puts a whole text in at once, asks for its memory first (`growth`), splits at `\r\n`, `\n` and `\r`, and gives new lines the file's usual end. A text that would pass 4 MB is refused.

### Pasting into the terminal

- `\r\n` and `\n` become `\r`. Every other control character is dropped: below 32 except tab, 127, and U+0080 to U+009F.
- `term.rs` keeps mode 2004. When it is on, the text goes between `ESC [200~` and `ESC [201~`; no text can end that early, because ESC was dropped.
  When it goes off in the middle, the rest is dropped: the shell would run it. It counts only when a job in front turned it on, all of the sign itself, and only while that
  job is still in front, and only when the terminal gave it single keys then and does now (`Tty::marked`): otherwise a file that is shown, also by the shell itself, or a job in the background could turn it on, and a shell that doesn't know it would run every line without a question.
- When it is off, one line end at the very end is dropped, and a text that still has line ends is asked about: `This text has <n> lines. The program may run each as a
  command.`, its first line through `brief`, buttons `Paste` and `Cancel`, `Cancel` marked for Enter.
- AXIOM's shell turns 2004 on while it waits for a line and off before it starts a program. A pasted text goes into the line without running; its line ends and tabs become spaces.
- A marked paste begins only when the program has read what was typed before: Enter could have started another one. If that one knows no marks, the paste is looked at again.
- A paste waits in the window (`Body::Term`), one at a time, not in the `Tty`: each `tick` gives at most 4 KB, and only while fewer than 4 KB wait unread. Control+C, Control+Z
  and closing the window drop the rest (a program with mode 2004 still gets the `ESC [201~`, or it would take all that follows for more of the paste); other keys wait behind it. A second paste meanwhile does nothing. `mem::tight` is asked first: `There isn't enough free memory to paste this.`
- `LINE_MAX` holds for windows too. When an unfinished line is full the rest of the paste is dropped, and a message says so.

### The chooser

`Body::Files { .., pick: Some(Pick { .. }) }`:

- The first line in the box is the kernel's: `<program> asks for a file to open.` or `<program> asks for a place to save.` A program can still draw a window that looks like the box. It gains
  nothing by that today, because every program reads every file; 51 needs an answer to it.
- For its first half second it takes no keys and no clicks. It opens in front only when a window or the terminal of that program is in front; otherwise behind, with its button in the bar.
- **While it is open, all windows of that program wait for it,** as a window waits for its question: a click or a close brings the box to the front and does nothing else, and nobody says that the
  program isn't answering.
- `enter` never starts a file here and never changes the title; nothing is hidden; names are drawn with `name::shown`. One function gives the rows for drawing and for clicking.
- Buttons at the bottom: `Open` or `Save`, and `Cancel`. Closing the window and Escape are Cancel.
- Open mode: double-clicking a file, or selecting one and pressing Enter or `Open`, answers its path. Folders are entered. Only plain files are answered, not devices or pipes.
- Save mode: a one-line name box above the buttons, filled with the suggested name. Letters and Backspace go there, arrows move in the list, and choosing a file puts its name in the box.
  When capitals don't matter, the program is a Windows program: names with `\ : * ? " < > |` are refused too, and an extension with such a sign, or with a `/`, counts as none.
  A name is refused, with a line saying why, when it is empty, `.` or `..`, has a `/` or a control character, or is over 255 bytes. The name of a folder enters it.
- **The question is about the file that will really be written.** The kernel first adds the extension it was given, when the name has no dot. When capitals don't matter and there is no file of exactly that name, it looks for
  one that differs only in capitals. If there is a file, it asks once: title `Replace this file?`, text `<name> is already here. Saving will replace it.`, buttons `Replace` and `Cancel`, `Cancel` marked for Enter; and it answers
  with that file's name. If another file has come in its place meanwhile, or somebody wrote to it, it asks again. The caller adds and changes nothing afterwards.
- Of a suggestion with a `/` only the last part is used. A starting path counts from the program's current folder; if it isn't a folder, the nearest one above it, else `/home`.

### Windows

- `OpenClipboard`, `CloseClipboard`, `EmptyClipboard`, `SetClipboardData`,
  `GetClipboardData`, `IsClipboardFormatAvailable`, `CountClipboardFormats`,
  `EnumClipboardFormats`, `GetClipboardOwner`, `RegisterClipboardFormatA/W`.
- Formats 1 and 7 (text in the program's code page, which is UTF-8 in `winrun`) and 13 (UTF-16):
  setting any of them converts to UTF-8 and calls `CLIP_SET`. Getting any of them calls
  `CLIP_GET`, converts, and returns a movable memory handle the program must not free, as
  Windows documents; the same one until the count changes, and good to read until the program opens the clipboard the next time. On the way in to a Windows program `\r\n` and lone `\n` both become `\r\n`; on the way out `\r\n` becomes `\n`.
  A text ends at its zero or at the end of its memory (`GlobalSize`). Half letters become U+FFFD. When a program gives several of them, 13 counts, or else the first.
- `SetClipboardData(format, 0)` promises text for later: `winrun` sends `WM_RENDERFORMAT` (0x305) at `CloseClipboard` and takes it then.
- `EmptyClipboard` empties the system's clipboard only when `CloseClipboard` comes without new text and no `SetClipboardData` was refused since. A refused one answers 0.
- Other formats stay in the program's own state, and are forgotten when the count isn't the one that the program's own last `CLIP_SET` answered.
- Whether Shift or Control is down is what it was when the message was made (`GetKeyState`), not what it is now: a program that is slow would miss a quick Control+V.
- Text boxes (the `Edit` class in `gui.rs`): a selection as two positions; Shift+arrows,
  Shift+Home/End, drag, double-click for a word; Control+C/X/V/A; the messages
  `EM_GETSEL` `0xB0`, `EM_SETSEL` `0xB1`, `EM_REPLACESEL` `0xC2` (an `A` and a `W` form), `WM_CUT` `0x300`,
  `WM_COPY` `0x301`, `WM_PASTE` `0x302`, `WM_CLEAR` `0x303`, `EM_CANUNDO` `0xC6` (answer 0).
  Typing replaces the selection.
- The keys are handled on `0x100` by key. On `0x102` their characters go on doing nothing, or a program with Control+V in its own menu would paste twice.
- Boxes that can't be changed (`0x800`) copy only. Boxes for passwords (`0x20`) show dots and refuse copy and cut. A box of one line takes a text up to its first line end. With nothing selected, copy and cut leave the clipboard alone.
- Positions that a program gives or gets (`EM_GETSEL`, `EM_SETSEL`, `EM_LINEINDEX`, `EM_LINEFROMCHAR`) count UTF-16 units of the text as `WM_GETTEXT` gives it, `\r\n` as two. `EM_SETSEL(0, -1)` selects all; a start of -1 selects nothing.
- `GetOpenFileNameW(p)` and `GetSaveFileNameW(p)` read the structure (on 64-bit: file
  buffer pointer at offset 48, its size in characters at 56, file title pointer at 64, its size at 72, starting folder at 80, title at
  88, flags at 96, default extension at 104), call `PICK_FILE` with "capitals don't matter" and without holding `winrun`'s state, convert the answer with
  `windows_path` (`winrun/base.rs`), write it to the file buffer, set the two offsets at
  100 and 102 (file name start, extension start), return 1; return 0 on cancel with
  `CommDlgExtendedError` answering 0. The `A` forms convert and call the `W` forms.
  - The file buffer holds the suggested name, perhaps with a folder, which goes before the starting folder. One with `*` or `?` says what the program wants to see (Wine's Notepad gives `*.txt`): no name is suggested then. Names are read with `wname` and `aname`.
  - Buffer too small: answer 0, the needed size in its first two bytes, `CommDlgExtendedError` 0x3003.
  - The extension starts after the last dot of the last part; 0 when there is none.
  - A chosen path that isn't text, or has a `\` in it, is refused with a message in the words of `userland::words`, and the box opens again.
  - One file also with `OFN_ALLOWMULTISELECT`; the current folder never changes; hooks and templates are ignored.
- The offsets were checked on 2026-12-29: order and types on Microsoft's page for `OPENFILENAMEW`, the bytes with a C compiler, the fields with the crates `windows-sys` and `winapi`.

## Stages

1. **The clipboard calls and `clip`.** `echo hi | clip; clip --paste` prints `hi`.
2. **Terminal and Notes.**
3. **Windows clipboard and text-box selection.**
4. **The chooser and the two Windows functions.**

## Done when

- Text selected in the Terminal can be pasted into Notes and into Wine's Notepad, and text
  copied in Notepad can be pasted into the Terminal.
- Wine's Notepad opens a file through "Open..." and saves through "Save as...". Record it
  in `docs/STATUS.md`.
- The `attack` steps are refused.

## Tests

- Calls: 1 MB is taken, a byte more and wrong UTF-8 are refused with the old text still there. A Windows program reads what `clip` set, and sets another that `clip --paste` prints.
- `tests/font.rs`: a command that wrapped, wide letters at an edge and at a row's end, 1,100 lines printed while something is selected, random output, sizes and places. `tests/notes.rs`: `replace` and the step back.
- With the mouse: a drag over known text in a terminal, the copy keys, paste into Notes, Control+S, and the file compared. A paste of several lines runs nothing at AXIOM's prompt and is asked about elsewhere. 1 MB into a program that doesn't read.
- A Windows sample with a text box and a menu with shortcuts: positions after two lines and a letter outside the basic plane, Control+V once, a password box, the structure's fields after a choice.
- The chooser: `letter` with `letter.txt` there, `Notes.txt` with `notes.txt` there, Enter on the question, and the old contents afterwards; a name that isn't text; closing the asking program's window; the program ended or signalled meanwhile.
  A buffer unmapped by a second thread, then a file **chosen**: Cancel writes nothing, and would hide a missing check.
- `attack`: `CLIP_SET` with a kernel address and length 16, and with a length that runs past the program's memory; `CLIP_GET` into the kernel with something on the clipboard, for the buffer and for the count; `PICK_FILE` with each address in the kernel in turn, all others good.

## Open questions

- **A second selection that pastes with the middle button, as on Linux desktops.** Default:
  no; one clipboard, and middle click in the terminal pastes it. 07 gives the same text for both names while no X11 program has selected something.
  Once a program in the terminal has the mouse (107), the middle button is that program's, and pastes with Shift.
- **File filters in the chooser** (`*.txt`). Default: show everything; add later.
- **Should `PICK_FILE` be offered to DOS programs?** Default: no; nothing in DOS asks.
- **Line ends pasted at AXIOM's prompt.** Default: spaces, while a line there is one line.
- **How much of an extension is added.** Microsoft's page says the first three letters. Default: all of it, or `page` with `html` would become `page.htm`.

## Documents to write from

- Microsoft's documentation: "Clipboard", "Edit Control Messages", `OPENFILENAMEW`,
  `GetOpenFileName`.
