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

**The box for colours is AXIOM's own,** like the one for fonts (`choose` in `fonts.rs`): a dialog of `winrun`'s with ordinary controls, but for the patches of colour, which are a control of their own. It gives back what Windows' would, in the same places.

**The older runtimes are names, not new code.** Most of their functions are in `crt.rs` already, under `msvcrt`. What differs is written down function by function, not guessed.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/winrun/gui.rs` | `Win::undo`; the messages; the menu of a text box; one function for the focus; `colours.rs` among the parts (`#[path]`) and its `table()` in `more` |
| `system/userland/src/bin/winrun/res.rs` | `track` ends when its window has gone |
| `system/userland/src/bin/winrun/kernel.rs` | `end_thread`, `ExitProcess` |
| `system/userland/src/bin/winrun/seh.rs` | Its end after an exception that nobody takes; `_setjmp` and `longjmp` (stage 4) |
| `system/userland/src/bin/winrun/fmt.rs` | The older way to write numbers |
| `system/keys.rs`, `tests/keys.rs` | The menu key: `0xDD` is `0x5D` for Windows. Today `windows` answers 0 |
| `system/userland/src/bin/winrun/colours.rs` | **new**. `ChooseColorW/A` |
| `system/userland/src/bin/winrun/main.rs` | The three runtimes in `BUILT_IN`; which copy counts; the end after the entry point comes back |
| `system/userland/src/bin/winrun/crt.rs` | `flush_at_end`; what the three have and `msvcrt` hasn't |
| `system/samples/src/bin/`, `system/samples/build.rs` | `undoes.rs`, `leaves.rs`, `paints.rs`: **new**. Each needs its line in `build.rs`, or it isn't linked like the others |
| `tests/axiom.rs` | The tests below |

## Contracts

### Undo and the menu

- `Win::undo: Option<Undo>`, with `at` (counted in characters, as `caret` is), `was`, `is`, and `open: Option<How>`, where `How` is typing, Backspace or Delete. One for each box. `was` and `is` are what `Win::replace` took out and put in, after it has cut line ends. Neither can be longer than the box's text was before or after that change.
- **What makes a step:** typing, Backspace, Delete, cutting, pasting, `WM_CLEAR`, and `EM_REPLACESEL` when `w` isn't 0. Letters typed one behind the other are one step, and so are letters taken by Backspace, or by Delete, one behind the other. The step is closed (`open` is None) by a click, an arrow, `EM_SETSEL`, a line end, the loss of the focus and undo itself; whatever comes then begins a new one. `EM_REPLACESEL` with 0 empties it, and so does a new text from the program: that ends in `SetWindowTextA`, not in `control`. In a box that can't be changed `EM_REPLACESEL` changes the text all the same, as today, and empties the step.
- **The loss of the focus** is told to nobody today: `s.focus` is set in four places (two in `gui.rs`, `SetFocus`, and `res.rs`). One function, `focus(&mut State, H)`, takes their place and closes the old box's step.
- **Undo swaps the texts itself,** not through `Win::replace`: that cuts at the first line end in a box of one line, where `SetWindowTextA` may have put a text with several, and it would note a step of its own. It sets `changed` and `dirty`.
- `EM_UNDO` (`0xC7`), `WM_UNDO` (`0x304`), Control+Z and Alt+Backspace swap the two texts, select what came back, and send `EN_CHANGE` (`0x300`) to the parent. The answer is 1, or 0 when there was nothing; in a box of one line always 1, as Microsoft's page says. `control` ends in 0 for every message today. It gets a variable for its answer, given back after `EN_CHANGE` has gone out at its end: returning early would lose that message, and sending it earlier, under the lock, would hang. `EM_CANUNDO` (`0xC6`) says whether there is; `EM_EMPTYUNDOBUFFER` (`0xCD`) forgets it. 13 says that `EM_CANUNDO` answers 0: that sentence there is changed too.
- Not in boxes that can't be changed: nothing happens, and only one of a single line still answers 1. In boxes for passwords undo works and shows nothing. What was there is dropped with the window.
- **The menu:** `WM_CONTEXTMENU` (`0x7B`) with the box in `w` and the place in `l`, as `ClientToScreen` counts it. The box sends it to itself with `send`, after the lock on the state is let go, when the right button is let go over it (`0x205`), and with -1 for the place at Shift+F10 and the menu key. So a program that has put its own function before the box's sees it first. A right click gives the box the focus and leaves the selection alone. If the message gets as far as the box, it shows `Undo`, a line, `Cut`, `Copy`, `Paste`, `Delete`, a line, `Select all`. What can't be done now is grey: `Cut`, `Copy` and `Delete` without a selection,
  the first two in boxes for passwords, `Paste` without a text on the clipboard, everything that changes in a box that can't be changed.
- A choice does exactly what its message does. The entries go into `State::menus` under a new number, `track` shows them, and they are taken out again. Its place is in the top window, menu bar included, as `TrackPopupMenu` works it out; for -1 it is below the caret. `0x117` goes to the box.
- **`track` looks whether `top` is still in `State::wins`,** the window that gets `0x117`: after sending that, and at the beginning of every round. It ends with 0 if not, closes its own window, and the box's entries are taken out of `State::menus` on this way too. `owner` is the wrong thing to ask for: it is a number of the kernel's, and for a menu inside a menu that of the outer menu, which is never in `State::wins`.
  Today a program that destroys the window in `0x117` gets a menu with a frame and a title, which stays until somebody clicks. If the box is gone when a choice comes, nothing happens. Timers don't run while a menu is open, today and afterwards.
- **Not confirmed** that Windows selects everything that came back after an undo, in boxes of one line and of many: look at the documentation and, if there is one, at a real Windows.

### The end of the first thread

- `flush_at_end` in `crt.rs` writes out what all streams hold. It tries to get the lock on `STREAMS` for 200 ms (`try_lock`, then 5 ms of sleep), takes a lock that a panic left broken, and gives up after that. It has to: `on` holds that lock while it reads, so a thread that waits in `getchar` has it for as long as nobody types. What isn't written then is lost, as today.
- **Every end of a program calls it:** `end_thread` before `std::process::exit`, where the first thread has waited for the others; `ExitProcess`; `quit` (which is `exit`, and what a C program does that comes back from `main`); `_exit`, `_Exit`, `_cexit`, `abort`, `_assert`, `_wassert`; the end after the entry point in `main.rs`; the one in `seh.rs`. In all of them a thread that waits in `getchar` makes the program hang today.
  `flush_all` stays for `fflush(0)`, `_write`, `system` and `_getch`, which go on afterwards and may wait.
- **What stays:** while one thread waits in `getchar`, no other can print with C's functions, because all streams have one lock. That goes into `docs/STATUS.md`. A lock for each stream is a piece of work of its own.
- Functions left with `atexit` are **not** called: `ExitThread` isn't `exit`.
- **Not confirmed:** what the older `msvcrt.dll` does when the last thread ends. If it loses the text, AXIOM writes it all the same: nobody is harmed by text that arrives.

### The box for colours

- `CHOOSECOLORW` and `A` are the same 72 bytes: size at 0, window at 8, colour at 24 (`0x00BBGGRR`), a list of 16 colours at 32, flags at 40, a function of the program's at 56. No structure: 0, and `CommDlgExtendedError` says 2; another size: 1; no window to be had: `0xFFFF`; all as in `ChooseFont`. No list at 32: sixteen times white, and nothing is written back. Only the lowest 24 bits of a colour count.
- The window, `Color`: 48 fixed colours in 6 rows of 8, the program's 16 in 2 rows of 8 below, three fields `Red`, `Green`, `Blue` (0 to 255), a patch of the colour as it is now, `OK`, `Cancel`, and `Keep this colour`, which puts it into the next of the 16: the first at the first time, after the last the first again. `CC_RGBINIT` (1) starts with the program's colour, otherwise black.
- **The 48:** the first 40 are eight hues (0, 30, 60, 120, 180, 210, 240, 300 degrees) in five rows: light (saturation 100%, lightness 75%), full (100%, 50%), dull (50%, 50%), dark (100%, 25%), very dark (100%, 13%); the last row is eight greys from black to white in equal steps. Windows' own are others; no program can tell, because only the chosen one comes back.
- **The patches** are one control with a class and a function of its own (`Kind::Plain`, and `0x1_0000` in its style so that Tab stops there), once for the 48 and once for the 16. It draws at `0xF`, takes `0x201` (and calls `SetFocus` there, which a class of one's own doesn't get by itself), and arrows and space at `0x100`; `dialog_key` leaves those to it. All else its function hands to `DefWindowProcW`: a window whose function answers 0 to `0x81` is never made. A second click within the time that a text box takes for a double one counts as such, because `pump` never makes a `0x203`. What a box knows is kept in a list of open ones, as `boxes` in `fonts.rs`.
- The arrows go from colour to colour, Tab from part to part, the space bar or a click chooses, Enter is `OK`, or the button that has the focus, Escape `Cancel`, a double click chooses and ends.
- After `OK` 1 comes back, and the colour is at 24. After `Cancel` 0, and `CommDlgExtendedError` 0. The 16 are written back in both cases. **Not confirmed** for `Cancel`: Microsoft's page says only that they are when a person has changed them.
- A program's own function (`CC_ENABLEHOOK`) and its own form (`CC_ENABLETEMPLATE`) aren't used; `ChooseFont` has the same limit. `CC_FULLOPEN` and `CC_PREVENTFULLOPEN` change nothing: there is one form.
- Not a number, or over 255: the same way as in the box for fonts, `Not a colour`, `Each of the three has to be a number from 0 to 255.` `Keep this colour` says the same.

### The older runtimes

- `msvcr100`, `msvcr110`, `msvcr120` go into `BUILT_IN`. A copy that lies beside the program counts first, as `module` does for `vcruntime140`: its programs fit it best.
- **First a list, then code.** `llvm-objdump -p` over programs that somebody has says which functions are asked for. **Not confirmed** which those are. From the lists of exports that MinGW-w64 publishes for 64 bits (`msvcr100.def.in` and its kin, read on 2026-12-31), these are in the runtimes and not in `winrun`, **among others** (of about 1,580 names in `msvcr100` some 1,260 are missing, many of them for languages and for `Concurrency`): `??2@YAPEAX_K@Z` (new), `??3@YAXPEAX@Z` (delete), `?terminate@@YAXXZ`, `__crt_debugger_hook`, `_set_output_format`,
  `_calloc_crt` and its kin in all three; `__crtUnhandledException`, `__crtTerminateProcess`, `__crtSetUnhandledExceptionFilter` from 110 on; C99's mathematical functions from 120 on. Look each up again before building it: `winrun` grows. Further, in all three:
  - `_ismbblead`, which the start of a program with a window and without `UNICODE` probably calls before anything else (**not confirmed**), `_invoke_watson`, `_strrev`, `_dup`, `_wtof`, `_itow`, `fgetws`, `fputwc`, `_vscprintf`, `_vscwprintf`, and the kind that checks: `swprintf_s`, `_snprintf_s`, `vsprintf_s`, `vswprintf_s`, `_vsnprintf_s`, `_vsnwprintf_s`, `fprintf_s`, `printf_s`, `wcscat_s`.
  - `_setjmp`, `setjmp` and `longjmp`, which 09 doesn't have either. They need their caller's registers as they are: `with_state!` in `seh.rs`, whose `resume` knows `0x80000026` already.
  - **For C++:** `??_U@YAPEAX_K@Z` and `??_V@YAXPEAX@Z` (new and delete for lists); `std::exception` (`??0exception@std@@QEAA@AEBQEBD@Z`, the one that copies, `??1exception@std@@UEAA@XZ`, `?what@exception@std@@UEBAPEBDXZ`, and its table `??_7exception@std@@6B@`), `bad_cast`, `bad_typeid`, `type_info`. 09's `__std_exception_*` are those of `vcruntime140` and don't replace them:
    here it is a class, made of a pointer to its table, a text, and whether the text is its own. It is built in this stage.
  - **Variables.** A name marked `DATA` in those lists is a place in memory, not a function: `_wenviron`, `_pctype`, `_pwctype`, `_wctype`, `__mb_cur_max`, `_mbctype`, `_timezone`, `_daylight`, `_dstbias`, `_tzname`, `_sys_errlist`, `_sys_nerr`, `_pgmptr`, `_wpgmptr`. They go in as cells with a value, as `_iob` and `_acmdln` do at the end of `more` in `crt.rs`.
    A missing one gets a `stand_in` today, whose machine code the program then takes for the value, without a word. For a name in this list that `winrun` lacks, the program is refused at its start with the usual sentence instead.
  Names with `?` and `@` can't be written in `api!`; they go in by hand, as `more` in `res.rs` does.
- **How numbers are written goes by the function, not by the library:** all built-in libraries share one table from name to address, so `printf` can't know through which it was found. `printf`, `sprintf` and their kin under their own names are what `msvcrt` and these three have; programs for `ucrtbase` call `__stdio_common_vfprintf` and its kin. So the first kind gets the old way and the second keeps today's:
  an exponent has at least three digits (`1e+005`), what isn't finite is `1.#INF`, `-1.#INF`, `1.#QNAN`, `-1.#IND`, cut and padded like a number, and `_set_output_format(1)` makes it two digits for the whole program. That changes what programs for `msvcrt` print today, to what they print on Windows; tests that have the old text are changed with it.
  **Not confirmed**, and to be compared with a program that ran on Windows: how `1.#INF` is cut when a precision is given. 
- **`_snprintf`, `_vsnprintf`, `_snwprintf`, `_vsnwprintf`** answer -1 when the text doesn't fit, and put no zero behind it; when it fits exactly, its length, and no zero either. Today they do what `snprintf` does, and a program that makes its room larger as long as the answer is negative takes half a text for all of it. `snprintf` stays as it is. For the wide ones **not confirmed**.
- `%S` means the other width than the function's own, in both kinds. `%n` writes, as today; Microsoft turned it off, and a program that uses it would stop there.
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
- `a_text_box_has_a_menu`: by the right button, by Shift+F10 and by the menu key; in a dialog too; a program that takes `WM_CONTEXTMENU` itself sees no menu; a program that destroys the box, and one that destroys the window, when `0x117` comes.
- The test with `pad` that expects `undo: 0` after a Backspace expects 1 from then on.
- `the_last_words_are_written`: `leaves` writes a line without its end into a file with `fputs`, and its first thread leaves with `ExitThread`, once with another thread that goes on for 100 ms and once alone. A third time a second thread waits in `getchar` and the first calls `ExitProcess`, a fourth time `exit`: the program ends within a second. There the first writes before it starts the second, and calls nothing of C's afterwards, or it would hang by itself. Samples have no C library; this one names `msvcrt` as the others name `kernel32`.
- `a_colour_is_chosen`: `paints` prints what came back for a click, for the three fields, for Escape, with a wrong size, without a structure, without a list; and the 16.
- `numbers_are_written_the_old_way`: `printf` and `__stdio_common_vfprintf` side by side; `_snprintf` with one place too few, just enough and one more, beside `snprintf`.
- `attack` isn't touched: nothing here is in the kernel.

## Open questions

- More than one step of undo? Default: one, as on Windows. Programs with more keep it themselves.
- `ReplaceTextW` and `FindTextW` answer no today (`more` in `res.rs`). Do they belong here? Default: with the first program that somebody wants and that uses them; they need messages to a window that isn't in front.
- `msvcr90` and `msvcr80`? Default: no. They come from a folder of Windows' own with rules for versions, and nearly all of their programs have 32 bits.
- Should the box show the colour by its name for people who can't tell colours apart? Default: the three numbers are enough here; 58 has the rest.

## Documents to write from

- Microsoft Learn: "Edit Control", `EM_UNDO`, `EM_CANUNDO`, `WM_CONTEXTMENU`, `ChooseColorW`, `CHOOSECOLORW`, `ExitThread`, "C runtime (CRT) and C++ standard library (STL) .lib files".
- [13, clipboard](13-clipboard.md), "Windows"; [30, text](30-text.md), `ChooseFont`; [09, the runtime](09-vc-runtime.md); [15](15-windows-failures.md).
