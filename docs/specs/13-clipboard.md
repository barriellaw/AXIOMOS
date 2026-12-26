# 13. One clipboard, text selection, and open and save boxes

**Status:** Not built.
**Needs first:** nothing.

## Why

`docs/STATUS.md`: "Windows text boxes have no selection, copy, or open and save boxes. The
clipboard is per program."

- `winrun/gui.rs`, under the comment "Clipboard, kept inside the program":
  `SetClipboardData` stores a handle in the program's own state. Text copied in one program
  cannot be pasted into another.
- The kernel's own apps have no clipboard at all: `Body::Notes` in `desktop.rs` has a cursor
  (`x`, `y`) and no selection; `Body::Term` has `scroll` and no selection.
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
  own clipboard for itself, as today.
- Drag and drop.
- X11 programs. Spec 07, stage 3, joins them to this clipboard.
- Font, colour and print boxes (`ChooseFontW` and the others in the same `more()` list).

## Design

**The clipboard lives in the kernel, as one piece of UTF-8 text.** The desktop owns the
windows and the keyboard, and the kernel's own apps need it without a system call. Programs
reach it through two new calls.

**The file chooser is the Files window in a second mode.** `Body::Files` already lists a
folder, moves about and selects. A program asks for a file through one call that waits until
the person picks or cancels. Every kind of program then gets the same box, and it looks like
the rest of AXIOM.

Turned down: `winrun` drawing its own box with its own controls. It would be a second file
browser to keep working, and Linux and DOS programs could not use it.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/desktop.rs` | `CLIP: Global<Vec<u8>>`; `clip_set`, `clip_get`; selection state in `Body::Term` and `Body::Notes`; `Body::Files` gains `pick: Option<Pick>`; `pub fn pick_start`, `pick_result` |
| `system/kernel/src/term.rs` | `pub fn text(&self, from: (usize, usize), to: (usize, usize)) -> String` reading cells including scrollback; draw selected cells inverted in `draw` |
| `system/kernel/src/sys.rs` | Arms `0xA00B`, `0xA00C`, `0xA00D` |
| `system/userland/src/lib.rs` | The three constants, and `clip_set(&str)`, `clip_get() -> String`, `pick_file(..) -> Option<String>` |
| `system/userland/src/bin/winrun/gui.rs` | Clipboard functions call the kernel; text-box selection |
| `system/userland/src/bin/winrun/res.rs` | `GetOpenFileNameA/W`, `GetSaveFileNameA/W` move out of the `more()` list into real functions |
| `system/userland/src/bin/shell.rs` | Builtins `copy` (standard input to the clipboard) and `paste`; add to `HELP` |
| `docs/ARCHITECTURE.md` | Three rows in the table of AXIOM's own calls |

## Contracts

### Calls

| Number | Name | Arguments | Answer |
|---|---|---|---|
| `0xA00B` | `CLIP_SET` | text address, length | 0. Error 22 when longer than 1 MB or not valid UTF-8 |
| `0xA00C` | `CLIP_GET` | buffer address, capacity | The clipboard's full length; copies the smaller of that and the capacity. Capacity 0 just asks the length |
| `0xA00D` | `PICK_FILE` | mode (0 open, 1 save), title address, starting path address (0 for `/home`), suggested name address (0 for none), buffer address, capacity | Length of the chosen path written to the buffer; 0 when cancelled. Error 34 when the path does not fit |

- Read text with `mem::user`, titles and paths with `sys::text`, write with `mem::user_mut`.
- `PICK_FILE` waits with `task::block()` in a loop, like `0xA002` does, and checks the output
  buffer with `mem::still` after waiting. If the waiting program is ended, close the chooser
  window (`desktop::program_gone` already runs for every ending program; extend it).
- One chooser per program at a time; a second call while one is open answers 16.

### Keys and mouse in the kernel's apps

| Where | Action | Result |
|---|---|---|
| Terminal | drag with the left button | selects whole cells, across lines, scrolling when the pointer leaves the top or bottom |
| Terminal | double-click | selects a word |
| Terminal | Control+Shift+C | copies the selection |
| Terminal | Control+Shift+V, or middle click | pastes through `Tty::input` |
| Notes | Shift+arrows, drag | selects |
| Notes | Control+C, Control+X, Control+V, Control+A | copy, cut, paste, select all |

- A copied terminal selection has trailing spaces removed from each line and lines joined
  with `\n`.
- Pasting into the terminal turns `\n` into `\r` and drops other control characters below
  32 except tab. `term.rs` does not track the "bracketed paste" mode (there is no handling of
  mode 2004), so nothing is wrapped.
- Control+C alone in the terminal still sends the interrupt, as now.

### The chooser

`Body::Files { .., pick: Some(Pick { pid, save, name }) }`:

- Title from the call. A row of two buttons at the bottom: `Open` or `Save`, and `Cancel`.
- Open mode: double-clicking a file, or selecting one and pressing Enter or `Open`, answers
  its path. Folders are entered, as now.
- Save mode: a one-line name box above the buttons, filled with the suggested name. `Save`
  answers the current folder plus the name. If that file exists, ask once in a message box:
  title `Replace this file?`, text `<name> is already here. Saving will replace it.`, buttons
  `Replace` and `Cancel`.
- Closing the window is Cancel.

### Windows

- `OpenClipboard`, `CloseClipboard`, `EmptyClipboard`, `SetClipboardData`,
  `GetClipboardData`, `IsClipboardFormatAvailable`, `CountClipboardFormats`,
  `EnumClipboardFormats`, `GetClipboardOwner`, `RegisterClipboardFormatA/W`.
- Formats 1 (text in the program's code page), 7 (the same, older set) and 13 (UTF-16):
  setting any of them converts to UTF-8 and calls `CLIP_SET`. Getting any of them calls
  `CLIP_GET`, converts, and returns a movable memory handle the program must not free, as
  Windows documents. `\n` becomes `\r\n` on the way in to a Windows program and the reverse
  on the way out.
- Other formats stay in the program's own state (`st().clip` today becomes a map from format
  to handle).
- Text boxes (the `Edit` class in `gui.rs`): a selection as two positions; Shift+arrows,
  Shift+Home/End, drag, double-click for a word; Control+C/X/V/A; the messages
  `EM_GETSEL` `0xB0`, `EM_SETSEL` `0xB1`, `EM_REPLACESEL` `0xC2`, `WM_CUT` `0x300`,
  `WM_COPY` `0x301`, `WM_PASTE` `0x302`, `WM_CLEAR` `0x303`, `EM_CANUNDO` `0xC6` (answer 0).
  Typing replaces the selection.
- `GetOpenFileNameW(p)` and `GetSaveFileNameW(p)`: read the structure (on 64-bit: file
  buffer pointer at offset 48, its size in characters at 56, starting folder at 80, title at
  88, flags at 96, default extension at 104), call `PICK_FILE`, convert the answer with
  `windows_path` (`winrun/base.rs`), write it to the file buffer, set the two offsets at
  100 and 102 (file name start, extension start), return 1; return 0 on cancel with
  `CommDlgExtendedError` answering 0. In save mode add the default extension when the name
  has none. The `A` forms convert and call the `W` forms.
- Check the offsets against Microsoft's description of `OPENFILENAMEW` before relying on
  them.

## Stages

1. **The clipboard calls and the shell builtins.** `echo hi | copy; paste` prints `hi`.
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

- `linux_windows_and_dos_programs_run`: `echo across | copy; paste`, assert `across`. Add to
  `clicker.exe` (`system/samples/src/bin/clicker.rs`) or a new Windows sample a mode that
  reads the clipboard as format 13 and prints it; run it after `copy` and assert the text.
- `the_desktop_can_be_used_with_a_mouse`: a step that drags across known text in a terminal,
  presses the copy keys through `Remote` (it needs a `key` method; QEMU's control socket has
  `send-key`), opens Notes, pastes, and checks a pixel that only the pasted text would light.
- `attack`: `CLIP_SET` with a kernel address, with length `1 << 40`; `CLIP_GET` into a kernel
  address; `PICK_FILE` with each of its four addresses in the kernel in turn; `PICK_FILE`
  then unmap the buffer from a second thread while the chooser is open, then cancel.

## Open questions

- **A second selection that pastes with the middle button, as on Linux desktops.** Default:
  no; one clipboard, and middle click in the terminal pastes it.
- **File filters in the chooser** (`*.txt`). Default: show everything; add later.
- **Should `PICK_FILE` be offered to DOS programs?** Default: no; nothing in DOS asks.

## Documents to write from

- Microsoft's documentation: "Clipboard", "Edit Control Messages", `OPENFILENAMEW`,
  `GetOpenFileName`.
