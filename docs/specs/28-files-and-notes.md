# 28. Files and Notes that are safe to use

**Status:** Stage 1 built 2026-12-26: Notes loses nothing, and closing asks first. Stages 2 to 4 aren't.
**Needs first:** nothing. 13 for "Save as" and for copy and paste of text.

## Why

**Notes loses and changes a person's text.** Run on 2026-12-26 with the mouse and keyboard:

| Done | What happened |
|---|---|
| Typed three letters, pressed Alt+F4 | The window closed at once. No question; the text was gone |
| Typed three letters, chose Turn off | AXIOM turned off. No question; the text was gone |
| Opened a file and pressed Control+S without changing anything | The tab became four spaces; the line end `\r\n` became `\n`; the byte `0xE9` became the three bytes of "unknown character"; a new line was added at the end; the file's mode went from 755 to 644 |

The code: `Desk::close` drops the window whatever `saved` says. `save::may_stop` asks only
whether the save disk works. `Desk::act` opens a file through `from_utf8_lossy`, turning tabs
into spaces and dropping `\r`. `Desk::save` calls `fs::put`, which makes a new file.

**Files can only open things.** Read in the code, not tried: the keys in `Desk::key` for
`Body::Files` move, open and jump to a letter. There is no way to copy, move, rename, delete
or make a folder without the terminal. The list is made once by `list`, so a file created
since doesn't show until the folder is opened again.

**Alt+F4 also closes a program without asking it.** The close button sends event 5, which
lets a Windows program say "Save changes?". Alt+F4 calls `Desk::close` directly.

## In scope

- Notes: nothing lost without a question; a file saved unchanged is unchanged, byte by byte.
- Undo, find, and typing any letter the keyboard gives.
- Files: new folder, rename, copy, move, delete to a bin, and a list that keeps up.

## Out of scope

- Selecting and copying text (spec 13). Dragging files with the mouse: 102.
- Other encodings than UTF-8. Such files open for reading only.
- Previews and pictures (spec 35).

## Design

**Notes keeps the text as it is in the file.** The file's bytes go into lines without change;
how a tab looks is a matter for drawing. What a person didn't touch is written back as it was.

**Deleting moves to a bin.** `/home/.bin` is saved like any other folder. Asking "are you
sure?" and then deleting was turned down: people press Yes without reading.

**Both stay in the kernel** for now, as they are today. Moving them out waits for spec 35.
Their logic goes into files of its own, without kernel imports, so tests on this computer can
reach it.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/notes.rs` | **new**. The text, its line ends, editing, undo, find. No kernel imports |
| `system/kernel/src/desktop.rs` | `Body::Notes` holds a `notes::Text`; `Body::Ask`; `close` asks; Files' commands, buttons and refresh |
| `system/kernel/src/fs.rs` | `Node::replace(&self, Vec<u8>)`: new contents, same file, same mode; raises `ver` through `own` |
| `tests/notes.rs` | **new**. Includes `notes.rs` by `#[path]` |

## What stage 1 does differently

- **"isn't answering"** is asked when a program hasn't *read* event 5 after 5 seconds, not when its window is still
  open. A program that shows its own "Save changes?" for a minute isn't stuck. If it reads the event later, the
  question goes away.
- **`Wait` is what Enter gives** in that question. It comes by itself, perhaps while someone types.
- **`Desk::ask_close` gives nothing back**, because nothing needed the answer. Turning off has its own question,
  `Desk::ask_stop`, and both use `Desk::save`.
- **`save/mod.rs` is unchanged.** `Desk::stop` is the only place that calls `may_stop`, so Notes is asked about there first.
- **`Node::replace` doesn't go through `own`** (now `change`), which copies the old bytes first and raises `ver` even
  when the write then fails. Notes would take that for another program's change.
- A file in `/proc` is read only too: `AXIOM makes this file itself, so it can only be read here.`
- A file that is already open with changes comes to the front instead of opening twice.
- Every question, and why a file can't be opened, is also in the kernel's log, where the tests wait for it. Names and
  titles that programs choose are cut to 40 characters, without line breaks. What programs say in messages isn't logged.

## Contracts

### Opening and saving text

- A line is its bytes and its end: `\n`, `\r\n` or none (only the last). New lines take the
  end that most lines in the file have; `\n` in an empty file.
- A tab draws up to the next multiple of 8 columns. The Tab key types a tab. Today it types
  four spaces; a file of source code needs the real thing.
- A file that isn't valid UTF-8, or is over 4 MB, opens for reading only. The bar says
  `This file isn't plain text AXIOM can write, so it can only be read here.` or
  `This file is too big to change here.` and has no Save button.
- Saving uses `Node::replace` on the file the path leads to **now**. If its version isn't the
  one that was opened, ask `changed` below. If the folder is gone, say so and keep the window.
- `Err` from the file system shows a message box with `sys::explain`; the text stays unsaved.

### Questions

`Body::Ask { text, buttons: Vec<String>, then }`: a small window that keeps clicks away from
the one that asked until it is answered. Enter is the first button, Escape the last.

| When | Text | Buttons |
|---|---|---|
| Closing with changes | `<name> has changes that aren't saved.` | `Save`, `Don't save`, `Cancel` |
| Turning off or restarting with changes | `Notes has changes that aren't saved: <names>.` | `Save all`, `Turn off anyway`, `Cancel` |
| Saving over a newer file | `<name> was changed by another program since you opened it.` | `Save mine`, `Cancel` |
| Emptying the bin | `Delete the <n> things in the bin for good?` | `Delete`, `Cancel` |

Close button, Alt+F4 and Turn off all go through one function, `Desk::ask_close(id) -> bool`.
For `Body::Program` it sends event 5. If the program hasn't closed the window 5 seconds after
event 5, ask: `<title> isn't answering.` with `Close it anyway` and `Wait`. "Close it anyway"
sends signal 9 to the process.

The power call `0xA006` is a program's choice (`reboot` in a script) and doesn't ask. Programs other than Notes are asked from 103 on.

### Editing

Control+Z and Control+Y undo and redo, the last 1000 steps; typing without a pause is one
step. Control+F opens a one-line box: Enter for the next match, Escape to leave; capitals
don't matter. Control+N starts a new empty text named `/home/notes-2.txt` and so on, the first
free number. All `char`s from 32 up can be typed once spec 14 makes `Key::ch` a `char`.

### Files

| Key | Button | Does |
|---|---|---|
| F2 | Rename | The name becomes a text box. Refused if empty, `.` or `..`, holds `/`, is over 255 bytes, or is taken: `There's already something called <name> here.` |
| Control+C, Control+X | Copy, Cut | Remembers paths inside the desktop, not on spec 13's clipboard. 102, stage 3 puts them there |
| Control+V | Paste | Copies or moves here. A taken name gets ` 2` before its last dot |
| Delete | Delete | Moves to the bin |
| Control+Shift+N | New folder | `New folder`, then as if F2 was pressed |
| Space | | Marks one more thing; Shift with arrows marks a range |

- Moving uses `Node::take` and `insert`. Copying walks with a list, not by calling itself
  (`AGENTS.md`), at most 200 things or 8 MB in each `tick`, with a bar that shows how far it
  is and `Stop`. Links are copied as links. Pasting a folder into itself is refused.
- `/`, `/proc`, `/dev` and `/axiom` can't be renamed, moved or deleted here:
  `AXIOM needs <name> to run.`
- The bin: `/home/.bin/<number>/<name>`, and `/home/.bin/<number>/.from` with the old path.
  Files shows it as `Bin`, with `Put back` and `Empty`. If the old folder is gone, putting
  back makes it again.
- Refresh: each `Body::Files` keeps a count of changes for its folder. `Node` gets one that
  `insert` and `take` raise. Compare it on each `tick` and rebuild, keeping the selection by
  name.

## Stages

1. **Notes loses nothing.** `Node::replace`, faithful lines, `Body::Ask`, one way to close.
   This stage stops data loss: build it first and alone.
2. **Undo, find, new.**
3. **Files: refresh, rename, new folder, copy, move.**
4. **The bin.**

## Done when

- Each row of the table under "Why" is fixed.
- Opening any file under 4 MB and saving it leaves `cksum` and `stat -c %a` the same.
- A folder of 500 files can be copied and deleted, and put back, with the mouse alone, and the
  pointer moves throughout.

## Tests

- `tests/notes.rs`: open and save for a table of texts: no last new line, `\r\n`, a mix of
  both, tabs, empty, only a new line, three-byte characters. Random edits, then undo them all:
  the start again.
- New test `notes_keeps_what_was_typed` with `Desk`: a file made by a script on the save disk;
  open Notes from the menu (it opens `/home/notes.txt`), Control+S, compare; then type,
  Alt+F4, find the question by one pixel, press Enter, and read the file after a restart.
- `the_desktop_can_be_used_with_a_mouse` and `turning_off_waits_when_something_cannot_be_saved`
  must still pass: they turn off with nothing unsaved.
- No new system calls, so no `attack` steps.

## Open questions

- **Should the bin empty itself?** The save disk holds 256 MB, in two halves. Default: no,
  but when saving fails for lack of room, the message also says how much the bin holds.
- **Files of over 4 MB.** Default: read only, as above.

## Documents to write from

- `docs/ARCHITECTURE.md`, "Desktop". Spec 13 for the save box. Spec 05 for what is saved.
