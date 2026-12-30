# 102. Copying and dragging pictures and files

**Status:** Not built.
**Needs first:** nothing for stages 1 and 2; 28, stage 3 (Files' own copying) for stages 3 to 5, and its stage 4 for a drop on the bin; 51 for what an app gets by a drop.

## Why

The clipboard holds text, up to 1 MB (`clip_set` in `desktop.rs`). 13 leaves pictures, files and dragging out and names nobody who would do them. Yet 66 puts a picture of the screen "on the clipboard", 28 keeps copied files on a list inside the desktop that no program sees, and 51 and 73
already say what happens to a file "dropped on the app's window", which nothing can do. A person who copies a picture in a browser and pastes it into a letter finds out in the first hour.

## In scope

- Several forms of one thing on the clipboard: text, formatted text, a picture, files.
- Dragging within AXIOM's desktop: files onto windows, and things from one program to another.
- What Windows and X11 programs, the kit and Files make of both.

## Out of scope

- Remembering what was copied before (a history): a list of everything somebody copied, passwords among it. Not planned.
- To and from other computers: 69 and 71. Windows' OLE objects, such as a table that stays alive in a letter.
- Dragging in the taskbar and windows into halves: 29.

## Design

**One thing in several forms, all given at once.** Whoever copies hands over all forms and is done. Letting programs promise a form and make it when asked was turned down for the kernel: the program may have ended by then, and whoever pastes would wait for a stranger. X11 and Windows programs do promise; `xserver` and `winrun` take what matters at once, as they do with text today.

**Four forms, by name, and nobody translates in the kernel.** The kernel keeps bytes and names. Turning a Windows bitmap into a PNG is done by `winrun`, which knows bitmaps.

**A drag is a second clipboard that lives as long as the button is down.** So whoever can paste can take a drop, with the same code. Text that somebody copied an hour ago is still there afterwards.

**The kernel leads the drag.** It has the mouse and all windows. The one it comes from and the one it goes to never speak with each other, and neither learns who the other is.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/desktop.rs` | The clipboard as a list of forms; the drag; Files as where it begins and ends |
| `system/kernel/src/sys.rs` | `0xA026` `CLIP_KINDS` |
| `system/userland/src/lib.rs` | `CLIP_KINDS` and helpers |
| `system/userland/src/picture/write.rs` | **new**. Writes a PNG. 66 uses this one for pictures of the screen, not a second one in `png.rs` |
| `system/userland/src/kit/mod.rs`, `system/userland/src/kit/ui.rs` | `Event::Drop`, `ui.dropped()`, pictures on the clipboard |
| `system/userland/src/bin/winrun/clip.rs`, `system/userland/src/bin/winrun/gui.rs` | Bitmaps, file lists, `WM_DROPFILES` |
| `system/userland/src/bin/xserver/clip.rs`, `system/userland/src/bin/xserver/main.rs` | The forms as targets; XDND |
| `system/userland/src/bin/clip.rs` | `clip --kinds`, `clip --picture FILE` |
| `tests/pictures.rs`, `tests/xserver.rs`, `tests/kit.rs` | PNG there and back; XDND; drops. The part of `tests/xserver.rs` in which a copied picture empties the clipboard (07) turns round: now it is on it |

## Contracts

### Forms

| Name | Bytes |
|---|---|
| `text/plain` | UTF-8. What `CLIP_SET` and `CLIP_GET` have always meant |
| `text/html` | UTF-8, a piece of a page |
| `image/png` | One PNG |
| `axiom/files` | `c` for copy or `x` for cut, then paths as the kernel has them, each ended by a zero byte. At most 1 MB and 4,000 paths, else 27 |

Other names are kept as they are: 1 to 64 letters of `a-z 0-9 / . + -`. At most 8 forms at once, each name once. **All together at most 64 MB, and never more than a quarter of what is free;** text at most 1 MB as before. More is refused with 27, and the kit, `winrun` and Files say `This picture is too large to copy.`; what was there stays.

`CLIP_SET` puts up text alone and takes every other form away. `CLIP_GET` gives `text/plain`, or length 0 where there is none; for files that is right too: a terminal would otherwise paste paths that nobody asked for. The count goes up with each change, whichever call made it. Nothing of this is ever logged. Memory is asked for first, with what is kept for each path; then the forms are copied in pieces of 1 MB with `snd::poll` between them, while nothing is borrowed.

### `CLIP_KINDS(op, a, b, c, who)` (`0xA026`)

**`who` says for whom:** 0 for the caller, or the file number of the X11 server's socket to that program, as in 90's `PLAY` op 1. The kernel takes the program from the socket (from 88 on by its family; until then by `peer_pid`, and only while the very process that connected still runs, or its number could have been given to another), so nobody can lie about it. All X11 programs' windows belong to one process, `xserver`; without this, what one of them may read all could. It is taken only from the X11 server that the desktop started, else 1; what isn't a connected local socket is 9. Everything below that says "that program" means `who`.

| op | Does |
|---|---|
| 0 | Puts up `b` forms; `a` leads to that many of `{ name, name length, bytes, length }`, four `u64` each. Everything is checked and copied before the old goes. Answers the new count |
| 1 | What there is: lines `name<TAB>length`, into `a`, room `b`. Answers the full length. `c`: 0 the clipboard, 1 the drag |
| 2 | One form. `a` leads to `{ name, name length, room's address, room, count }`. With a count other than 0 that isn't the present one: 11. No such form: 2. Answers the full length. `c` as above |
| 3 | Begins a drag out of window `c` with `b` forms at `a`, as op 0. Only while the left button is down and was pressed in that window, else 11; another's window: 1. With `b` 0 it ends one's own drag |
| 4 | The answer to event 14: over window `a` this program would `b`: 0 nothing, 1 copy, 2 move. After a drop: 3 has copied it and is done, 4 has moved it and is done |

22 for what isn't named, 12 without memory, 14 for bad addresses. A script and a service get 6 for ops 3 and 4.

### A drag, step by step

Event 14: `[window, 14, step, x, y, forms]`. `forms` has a bit for each of the four names, in the table's order, and `0x10` when there are others.

1. It begins by op 3, or by the desktop when somebody moves a marked thing in Files by more than 4 dots. Beside the pointer: the first line of the text, the name of the file, `3 files`, or `Picture`. The kernel can't show the picture itself: it reads none.
   From op 3 on the window it came from hears nothing more of the mouse (2, 4) until step 4, but step 5 instead.
2. **Step 1, over:** to the window under the pointer, when it comes and then at most every 30 ms. The program answers with op 4. Until it does, and for a program that never does, the pointer has the sign for "no". **It learns the forms and not the contents:** ops 1 and 2 with `c` 1 answer 1 until something is dropped there.
3. **Step 2, gone:** the pointer left, or Escape was pressed.
4. **Step 3, dropped:** only to a window that said 1 or 2. From now on that program, and no other, can read the drag, for 10 seconds or until op 4 with 3 or 4. Then it is wiped.
5. **Step 5, how it stands,** to the window it came from, when it changes: `x` is what the window under the pointer last answered (0, 1, 2), `y` is 1 once the button is up. A program that draws its own pointer or, like `xserver`, speaks for another needs it.
6. **Step 4, over with,** to the program it came from: `x` is 0 nothing, 1 copied, 2 moved. Whoever dragged files never deletes them.

A waiting step 1 or 5 is replaced by the next, as moves are. Steps 2, 3 and 4 are never dropped, however many events wait; there is at most one of each for a drag. All go through `tell`.

- **Only Files moves files.** For every other program a drop, and a paste after a cut, is a copy: with 51 it gets the file and not the right to take it out of its folder. **So `winrun` and `xserver` always tell others `copy`,** or a program would delete what it can't, or what Files still has on its list. They do take `cut` from a program and pass it on as `x`, for Files. Control held in Files makes it a copy, Shift a move. Without either, files move within one disk and are copied to another.
- A window whose program waits for an answer (a question, the box for a file) gets no drag. Neither do windows without a frame.
- The window it came from may close and its program end: the drag goes on, since the kernel has the bytes. When it isn't over after 2 minutes it ends.

### Who may read a file that was dropped

Today every program reads every file. With 51 a dropped or pasted path in `axiom/files` **gives that program that file,** as the box for files does (51: "chosen in the box or dropped on the app's window"). So:

- Only what **the desktop or a program that may itself open the file** put up counts for that. For every other path the program gets the name and no right.
- **The kernel remembers the file, not its path:** its node, when the forms are put up, by a reference that doesn't keep it: a file that was deleted gives no right. The right is for that file alone. When the path leads to another one by the time of the drop or paste, there is no right; otherwise a program could put up a file of its own and then lay a link to somebody's key in its place. 51's list "What runs later, or lets someone in" holds for a drop as for everything else.
- **Reading at all:** from 51 on, within a second after a key or a press of the mouse in that program's window; else op 2, and `CLIP_GET` with room, answer 1. For `axiom/files` that gives the names. The count and op 1 are always answered: `xserver` asks at every wake.
- **The right to the files only after Control+V or Shift+Insert** in that window within the last second. A press of the mouse isn't enough: the menus of programs are drawn by them, and the kernel can't tell `Paste` from any other place. From a menu a program gets the names, and asks by the box for files.
- **Files keeps to this too, though it may do everything itself:** a path that whoever put it up may not open is left out, and a line says how many. `x` counts as `c` unless they may also change the folder it lies in. When it would move files and the list isn't from Files, it asks first: `Move 3 files here? Another program put them on the clipboard.` Otherwise a program without any right could have a person's next Control+V carry their letters into a folder that it can read.
- **Tries (73):** ops 0 to 2 answer as 73 says for its clipboard; a drop goes in through its layer, by its own rule.

### Files, Terminal, Notes

- Control+C and Control+X in Files put up `axiom/files`. **This replaces the list inside the desktop that 28 describes.** After a cut and a paste in Files the clipboard is empty; a paste elsewhere leaves it.
- A drop on a folder, in the list or as a window, does what 28's paste does, with its bar and `Stop`. Onto a program's file: starts it with that. On the bin: what `Delete` does (28, stage 4).
- Terminal takes files as text: each path in single quotes, a `'` in it as `'\''`, and a space behind. Never double quotes: a shell runs `$( )` in them. **A name with a control character in it, a line end above all, or that isn't text, is left out,** and a line says how many. It goes in through `Paste`, like all text that comes by itself.
- Notes takes a text file by opening it, and text by putting it in. It gives a drag of marked text: a press on what is marked begins no new marking until the button comes up again without 4 dots of movement.

### Windows programs (`winrun`)

| Windows | Here |
|---|---|
| Formats 8 (`CF_DIB`), 17 (`CF_DIBV5`), 2 (`CF_BITMAP`), and the registered `PNG` | `image/png`, both ways. 24 and 32 bits, and palettes; a height below 0 stands upright |
| 15 (`CF_HDROP`), with the registered `Preferred DropEffect` | `axiom/files`. A path that Windows can't write is left out |
| The registered `HTML Format` | `text/html`, with its header of offsets made and read. Offsets are checked before anything is cut |
| `DragAcceptFiles`, `WM_DROPFILES` (`0x233`), `DragQueryFileA/W`, `DragQueryPoint`, `DragFinish` | Event 14, for `axiom/files` only |
| `RegisterDragDrop`, `DoDragDrop` | Not yet: they answer that it didn't work, and are counted in `axiom-missing.txt` |

- **Everything goes up once, in `CloseClipboard`,** with op 0. Today `SetClipboardData` puts text up at once, which would wipe a bitmap given before it, and others would see halves. It still answers 0 with error 8 for a text that is too long; more it can't know there.

### X11 programs (`xserver`)

- Targets: `image/png`, `text/html`, `text/uri-list` (each path as `file://` with `%`, lines ended by `\r\n`) and `x-special/gnome-copied-files` (`copy` or `cut`, then the same).
- **Giving large ones in pieces (INCR) is new work:** today only taking does that, and `write` in `clip.rs` puts a whole text into one property. Above 256 KB, in pieces of 64 KB, each when the last was deleted; 5 seconds without that and it is given up.
- **Taking:** when an X11 program copies, the server asks for `TARGETS`, then for text, `text/uri-list`, `image/png` and `text/html`, in this order, one after the other, as 07 has one question at a time for each program. 30 seconds for all together. The clipboard is changed once, at the end, with what came; until then others paste what was there.
- **XDND, version 5, and the server plays the other side always,** also between two X11 programs. They can't see each other: a message to another's window is an error here, and so is reading its properties (07, and 51 wants that).
  So a program that begins a drag finds one window under the pointer, wherever it is: the root window, whose `XdndProxy` and `XdndAware` lead to a window of the server's. Until step 4 the server tells it a place that lies in none of its own windows, or it would find one of those.
  - **When it takes `XdndSelection` and sends its first `XdndEnter`, the server asks it for the forms at once,** as when it copies, and calls op 3 with them. At `XdndDrop` it would be too late: op 3 wants a button that is down. If the button is up when all have come, there is no drag.
  - `XdndStatus` and the button's release are made from step 5, `XdndFinished` from step 4. A program that ends or takes `XdndSelection` away: op 3 with 0 forms.
  - `XdndSelection` has an owner and questions of its own beside `CLIPBOARD`, which is the only one the server keeps today.
- **As a source** it sends `XdndEnter`, `XdndPosition`, `XdndLeave` and `XdndDrop` to a window with `XdndAware` that lies under the pointer, with a window of its own as the source; `XdndStatus` becomes op 4.
- The program's own answers are `Lent` questions in the sense of `AGENTS.md`: never an error for the one who is asked, and a limit on the time.

### The kit

`ui.dropped() -> Option<Drop>` with `Drop { files: Vec<PathBuf>, text: Option<String>, picture: Option<Picture> }`, true in `Pass::Hear` for the window's whole inside. Calling it is what makes the window say 1. `ui.copy_picture(&Picture)`. The viewer takes a picture that is dropped on it, and Control+C copies the one it shows.

### Writing a PNG

`write::png(w, h, px: &[u32]) -> Option<Vec<u8>>`: eight bits, with see-through only where there is any; for each line the filter with the smallest sum; `deflate` with fixed codes and matches up to 32 KB back. None for 0 or more than `fits` allows. No system calls, no `unsafe`, no panic, as `picture/` wants.

## Stages

1. **Forms:** `CLIP_KINDS` ops 0 to 2, `clip --kinds`, writing PNGs, the viewer.
2. **Pictures and formatted text** for Windows and X11 programs.
3. **Files:** `axiom/files` in Files, `winrun` and `xserver`.
4. **Dragging:** ops 3 and 4, event 14, Files, Terminal, Notes, the kit, `WM_DROPFILES`.
5. **XDND.**

## Done when

- A picture copied in a Linux program is pasted into a Windows one and the other way round, dot for dot.
- Three files dragged from Files into `yad`'s or `zenity`'s drop field, onto a folder, and into the Terminal, do what is written above.
- Copying text is as it was: every test of 13 passes unchanged.

## Tests

- `tests/pictures.rs`: 2,000 pictures written, read by `png.rs` and by ImageMagick, the same dots; sizes 1 by 1 and as large as `fits` allows.
- `the_clipboard_has_forms`: four forms, `CLIP_SET` over them, count, 8 and 9 forms, 64 MB and one byte more, 4,001 paths, no memory: the old ones are still there.
- `files_can_be_dragged`, with the mouse: each kind of target; Escape; a program that never answers; one that ends in the middle; a window that closes under the pointer.
- `tests/xserver.rs`: XDND with a source and a target of the test's own, also ones that send messages in the wrong order, stop halfway, or name a window that is gone.
- `xclip -t image/png`, there and back, and a Windows sample that puts up a `CF_DIB` whose header lies about its size.
- `a_name_can_t_type`: files named `$(reboot)`, `'; ls`, with a line end and with an escape sign, dropped on a Terminal: what bash gets is the names, and nothing runs.
- A Windows sample that gives a bitmap and then text: both are there, and the count went up once.
- `attack`: with 51, a program without rights that puts up `x` and somebody's letters, and Control+V in Files; each op with addresses and lengths that lie; `who` from a program that isn't the server; reading a drag that isn't one's own, before and after the drop; op 3 without a button; 100,000 op 4; with 51, a link laid in the place of a file between putting up and pasting.

## Open questions

- Should a password copied from a keeper be marked, so that nothing keeps it? Default: yes, a form named `axiom/secret` with no bytes; 67 sets it and wipes after 30 seconds. Nobody else here has to look at it.
- Middle click, X11's second clipboard, between programs of different kinds? Default: no; inside X11 it works today.
- Pasting a picture into Files as a new file? Default: yes, `Picture 2026-12-30 at 14.05.09.png`, in stage 3.

## Documents to write from

- Microsoft Learn: "Standard Clipboard Formats", "HTML Clipboard Format", "Shell Clipboard Formats", `DragQueryFileW`, `BITMAPV5HEADER`.
- freedesktop.org: "Drag-and-Drop Protocol for the X Window System", version 5; the ICCCM on selections. RFC 8089 for `file:`.
- **Not confirmed:** the exact text of `x-special/gnome-copied-files`; look at what a file manager on this computer puts up, with `xclip`.
- PNG specification, third edition; RFC 1951, fixed codes.
