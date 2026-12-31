# 111. What small Windows programs still miss

**Status:** Not built.
**Needs first:** nothing for stages 1 to 3; 09 for stage 4.

## Why

Small Windows programs with windows run. Each of these spoils one that otherwise works:

- A text box has no Control+Z and no menu with the right button (`docs/STATUS.md`). Whoever deletes a paragraph by mistake has lost it.
- A program whose first thread leaves with `ExitThread` loses what C's functions still hold back, such as a line that `puts` wrote into a file (`docs/STATUS.md`, found on 2026-12-30). Nothing says so.
- `ChooseColorW` isn't there. The program stops with `needs the Windows function ChooseColorW, which AXIOM doesn't have yet.` in the middle of somebody's work.
- Programs built with Visual C++ 2010 to 2013 ask for `msvcr100.dll`, `msvcr110.dll` or `msvcr120.dll`. Many don't bring them along, because Windows PCs have them. 09 leaves them for later.

## In scope

- Those four.

## Out of scope

- The programs that 15 names, and the controls it builds (tabs, lists with columns, a line of status). Objects shared between programs, `LockFile`: 32. The registry: 31. Components: 33.
- Printing (`PrintDlgW`): 60. Undo in Notes: 28. Text with several fonts in one box (`RichEdit`).
- C++ exceptions: 09. The C++ library of those years (`msvcp100.dll` and its kin): only when the program brings it.
- Programs of 32 bits: 08. Most programs of 2010 are.

## Design

**As Windows does it, also where that is odd.** Undo in a Windows text box goes back one step, and the second press goes forward again. Programs and people count on it.

**The box for colours is AXIOM's own,** like the one for fonts: the same way of making a window, the same keys. It looks like the rest of AXIOM, and gives back exactly what Windows' would.

**The older runtimes are names, not new code.** Most of their functions are in `crt.rs` already, under `msvcrt`. What differs is written down function by function, not guessed.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/winrun/gui.rs` | `Win::undo`; the messages; the menu of a text box |
| `system/userland/src/bin/winrun/res.rs` | A menu that belongs to a control (`track`) |
| `system/userland/src/bin/winrun/kernel.rs` | `end_thread` |
| `system/userland/src/bin/winrun/colours.rs` | **new**. `ChooseColorW/A` |
| `system/userland/src/bin/winrun/main.rs` | The three runtimes in `BUILT_IN`; which copy counts |
| `system/userland/src/bin/winrun/crt.rs` | What they have and `msvcrt` hasn't |
| `system/samples/src/bin/` | `undoes.rs`, `leaves.rs`, `paints.rs`: **new** |
| `tests/axiom.rs` | The tests below |

## Contracts

### Undo and the menu

- `Win::undo: Option<(usize, String, String)>`: where, what was there, what is there now. One for each box, no longer than the box's text.
- **What makes a step:** typing, Backspace, Delete, cutting, pasting, `WM_CLEAR`, and `EM_REPLACESEL` when `w` isn't 0. Letters typed one behind the other are one step, and so are letters taken by Backspace, or by Delete, one behind the other. A click, an arrow, a line end or any other change begins a new one. `WM_SETTEXT` and `EM_REPLACESEL` with 0 empty it.
- `EM_UNDO` (`0xC7`), `WM_UNDO` (`0x304`), Control+Z and Alt+Backspace swap the two texts, select what came back, and send `EN_CHANGE` (`0x300`) to the parent. The answer is 1, or 0 when there was nothing. `EM_CANUNDO` (`0xC6`) says whether there is; `EM_EMPTYUNDOBUFFER` (`0xCD`) forgets it. 13 says that `EM_CANUNDO` answers 0: that sentence there is changed too.
- Not in boxes that can't be changed. In boxes for passwords undo works and shows nothing. What was there is dropped with the window.
- **The menu:** `WM_CONTEXTMENU` (`0x7B`), which the box gets when the right button is let go over it (`0x205`), and, with -1 for the place, from Shift+F10 and the menu key. The program may take the message itself; otherwise the box shows `Undo`, a line, `Cut`, `Copy`, `Paste`, `Delete`, a line, `Select all`. What can't be done now is grey: `Cut`, `Copy` and `Delete` without a selection,
  the first two in boxes for passwords, `Paste` without a text on the clipboard, everything that changes in a box that can't be changed.
- A choice does exactly what its message does. The menu is shown with `track`, and no lock on the state is held meanwhile. If the box or its window is gone when a choice comes, nothing happens.
- **Not confirmed** that Windows selects everything that came back after an undo, in boxes of one line and of many: look at the documentation and, if there is one, at a real Windows.

### The end of the first thread

- `end_thread`, in the branch where the first thread waits until the others are done, calls `crt::flush_all` before `std::process::exit`. Functions left with `atexit` are **not** called: `ExitThread` isn't `exit`.
- The same for the last thread, when the first one left before.
- **Not confirmed:** what the older `msvcrt.dll` does. The newer runtime writes out what it holds when the last thread ends. If they differ, the older one is served as well as the newer: nobody is harmed by text that arrives.
- `flush_all` takes the lock on `STREAMS`. A thread that was ended while it held that would keep the program from ending: `lock` there takes a broken lock too, and after 200 ms the program ends without writing.

### The box for colours

- `CHOOSECOLORW` and `A` are the same 72 bytes: size at 0, window at 8, colour at 24 (`0x00BBGGRR`), a list of 16 colours at 32, flags at 40, a function of the program's at 56. Another size: 0, and `CommDlgExtendedError` says 1, as `ChooseFont` does.
- The window: 48 fixed colours in 6 rows of 8, the program's 16 in 2 rows of 8 below, three fields `Red`, `Green`, `Blue` (0 to 255), a patch of the colour as it is now, `OK`, `Cancel`, and `Keep this colour`, which puts it into the next of the 16. `CC_RGBINIT` (1) starts with the program's colour, otherwise black.
- The arrows go from colour to colour, Tab from part to part, the space bar or a click chooses, Enter is `OK`, Escape `Cancel`, a double click chooses and ends.
- After `OK` 1 comes back, and the colour is at 24. The 16 are written back in both cases, as Windows does. After `Cancel` 0, and `CommDlgExtendedError` 0.
- A program's own function (`CC_ENABLEHOOK`) and its own form (`CC_ENABLETEMPLATE`) aren't used; `ChooseFont` has the same limit. `CC_FULLOPEN` and `CC_PREVENTFULLOPEN` change nothing: there is one form.
- Not a number, or over 255: the same way as in the box for fonts, `Not a colour`, `Each of the three has to be a number from 0 to 255.`

### The older runtimes

- `msvcr100`, `msvcr110`, `msvcr120` go into `BUILT_IN`. A copy that lies beside the program counts first, as `module` does for `vcruntime140`: its programs fit it best.
- **First a list, then code.** `llvm-objdump -p` or `winrun`'s own reader, over programs that somebody has, says which functions are asked for. **Not confirmed** which those are. Known to differ from `msvcrt`: `_except1`, `__crtUnhandledException`, `__crtTerminateProcess`, `_crt_debugger_hook`, `_calloc_crt` and its kin, `_lock` and `_unlock`, `__clean_type_info_names_internal`; from 120 on the mathematical functions of C99.
- `printf` and its family in these print an exponent with three digits (`1e+005`) and `%S`, `%n` in the old way; `ucrtbase` with two. `fmt.rs` gets that as a choice that goes with the library through which the function was found, not as a switch for the whole program.
- The block of a stream is 48 bytes in all three, as in `msvcrt` (`Blocks` in `crt.rs`), and `__iob_func` gives the first of three.
- C++ exceptions go through `__CxxFrameHandler3`, which 09 builds. Without it such a program starts, and stops at its first exception.

## Stages

1. **Undo and the menu** in text boxes. 2. **The end of the first thread.** 3. **Colours.** 4. **The older runtimes,** after 09.

They share nothing but `winrun`, and can be built in any order or by different people.

## Done when

- In a small Windows editor a deleted paragraph comes back with Control+Z and goes with the next one, and the same by the menu, with the mouse alone and with the keys alone.
- One program from elsewhere that asks for a colour, and one built with each of Visual C++ 2010, 2012 and 2013, run from `tests/outside/`. Until somebody has such programs, `docs/STATUS.md` says that only AXIOM's own samples ran.

## Tests

- `a_windows_text_box_goes_back`: `undoes` prints the text and `EM_CANUNDO` after each of 30 steps; typing, Backspace, pasting, undo twice, a password, a box that can't be changed.
- `a_text_box_has_a_menu`: by the right button and by Shift+F10; a program that takes `WM_CONTEXTMENU` itself sees no menu; a box that a timer destroys while its menu is open.
- `the_last_words_are_written`: `leaves` writes a line without its end into a file with `fputs`, and its first thread leaves with `ExitThread`, once with another thread that goes on for 100 ms and once alone.
- `a_colour_is_chosen`: `paints` prints what came back for a click, for the three fields, for Escape, with a wrong size; and the 16.
- `attack` isn't touched: nothing here is in the kernel.

## Open questions

- More than one step of undo? Default: one, as on Windows. Programs with more keep it themselves.
- `ReplaceTextW` and `FindTextW` answer no today (`more` in `res.rs`). Do they belong here? Default: with the first program that somebody wants and that uses them; they need messages to a window that isn't in front.
- `msvcr90` and `msvcr80`? Default: no. They come from a folder of Windows' own with rules for versions, and nearly all of their programs have 32 bits.
- Should the box show the colour by its name for people who can't tell colours apart? Default: the three numbers are enough here; 58 has the rest.

## Documents to write from

- Microsoft Learn: "Edit Control", `EM_UNDO`, `EM_CANUNDO`, `WM_CONTEXTMENU`, `ChooseColorW`, `CHOOSECOLORW`, `ExitThread`, "C runtime (CRT) and C++ standard library (STL) .lib files".
- [13, clipboard](13-clipboard.md), "Windows"; [30, text](30-text.md), `ChooseFont`; [09, the runtime](09-vc-runtime.md); [15](15-windows-failures.md).
