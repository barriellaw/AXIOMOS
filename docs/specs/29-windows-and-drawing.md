# 29. Window handling, and what drawing costs

**Status:** Not built.
**Needs first:** nothing; stage 1 of 28 if both are planned: it changes how windows close.
**Needed by:** 112.

## Why

All of this was read in `desktop.rs`. None of it has been measured or tried by hand, so
stage 1 starts by measuring.

- **Moving the pointer draws the whole screen.** `Desk::mouse` sets `dirty |= moved`, and
  `Desk::paint` then copies the wallpaper, every icon and window, the bar and the pointer, and
  copies all 1,024,000 pixels to the screen. It does this up to 80 times a second, on the one
  processor the programs share.
- **Program windows can't be resized.** `Desk::click` leaves `Body::Program` out of `sizable`.
  A Windows program with a resizable border gets one size for life.
- **Nothing fills the screen.** The title bar has "close" and "hide" only.
- **The menu forgets programs.** `menu_items` stops at 16 entries, 6 of them AXIOM's own, so
  with more than 10 programs the rest are missing without a word. With 16 it is nearly as
  tall as the screen. Any key closes it, so it can't be used without a mouse. Since 46, stage 8, up to six apps from `/apps` come
  first, with their icons (`our_apps`), and take that room from the programs.
- **Alt+Tab goes to the oldest window**, not the last one used: `key` raises `wins.first()`.
- **Monitor cuts its list off** at the bottom of the window.

## In scope

- Drawing only what changed.
- Resizing, filling the screen, half the screen, and the keys for them.
- A menu that holds everything, can be searched and works from the keyboard.
- Switching windows in the order they were used. Scrolling in Monitor.

## Out of scope

- More than one desktop, and changing the wallpaper: 72. Animations.
- A driver for a graphics card: 42, 84 to 86.
- Pointer shapes chosen by programs: 72. `SetCursor` does nothing today.

## Design

**A list of changed rectangles.** Everything that sets `dirty` says where instead. `paint`
draws the scene clipped to each rectangle, back to front as today, and copies only those rows
and columns. Keeping every window's picture apart and joining only changed parts was turned
down: `Win::face` already is that picture. What's missing is the clip.

**The pointer is drawn last, straight onto the screen**, and what was under it is copied back
from `Desk::back`. Then moving it touches two small squares.

**A program is told its new size and draws again.** The kernel can't stretch a picture well,
and Windows programs expect to be told.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/gfx.rs` | `Canvas::clip`, honoured by `dot`, `tint`, `round`, `blit`, `blit_rounded`, `text`; `struct Area` and `Areas`, which joins overlapping ones |
| `system/kernel/src/desktop.rs` | `dirty: Areas`; `paint`; the pointer; `Win::{kind, before}`; `Desk::used: Vec<u64>`; the menu; Monitor's `top` |
| `system/kernel/src/sys.rs` | Arm `0xA010` |
| `system/userland/src/lib.rs` | `WIN_RULES`; `EVENT_SIZED` |
| `system/userland/src/bin/winrun/gui.rs` | `CreateWindowExW` calls `WIN_RULES` from the window's style; `pump` turns event 9 into messages |
| `docs/ARCHITECTURE.md`, `docs/ROADMAP.md` | The call and the event |

## Contracts

### `WIN_RULES` (`0xA010`)

`(window, flags, least size, greatest size)`. Sizes are `width << 32 | height`; 0 means no
limit. Flags: 1 can be resized, 2 can fill the screen, 4 can be hidden. Others are error 22;
someone else's window is error 9. A window that never calls it stays as today. Least size is
at least 120 by 60, greatest at most 4096 by 4096 (`win_create`'s limit); a least above a
greatest is error 22. 112 adds flag 8, bits 8 to 11, a fifth argument, and state 3 of event 9; until then that argument must be 0.

### Event 9: the window has a new size

`[window, 9, width, height, state, 0]`, state 0 ordinary, 1 fills the screen, 2 half. Only the
last waiting one is kept, as for pointer moves. The kernel has already changed `Win::w`, `h`
and `face` when it sends this, so the next `WIN_PAINT` must have the new size.

`win_bytes` gives the length `sys` reads for `WIN_PAINT`. A program that still paints the old
size would hand over too short a buffer, and could be refused for reading past it. So
`WIN_PAINT` gets a third argument, `width << 32 | height`; 0 keeps today's meaning. When it
isn't the window's size, draw the part that fits.

Until the program paints, show the old picture at the top left and the window colour beside it.

While dragging, send at most one event for each 50 ms, and the last one always.

### Windows

- Style `0x00040000` (thick frame) sets flag 1, `0x00010000` flag 2, `0x00020000` flag 4.
- Event 9 sends `WM_GETMINMAXINFO` (`0x24`) once at creation for the limits, then
  `WM_SIZE` (`0x5`) with 0 or 2 (maximized), then marks the window for painting.
- `ShowWindow` 3 and 9, `IsZoomed`, `GetWindowPlacement` and `SetWindowPlacement` work.

### Keys and mouse

| Do | Result |
|---|---|
| Drag any edge or corner, 6 pixels wide | Resize |
| Double-click the title, or the new middle button | Fill the screen above the bar, or back |
| Drag the title to the left or right screen edge | That half |
| Windows key with up, down, left, right | Fill, back, left half, right half |
| Alt+Tab, held; Shift for backwards | Goes through windows, last used first; shows their names; lets go to choose |
| Windows key alone | Opens or closes the menu |

`ps2.rs` doesn't name the Windows key. It arrives as extended `0x5B` and `0x5C`. Programs don't
get it.

### The menu

- Fixed places first, then programs, then Restart and Turn off, which stay in view.
- At most 14 programs are shown; the wheel, arrows and Page keys scroll. Nothing is left out.
- Letters typed go into a search line. It matches any part of a name, capitals or not.
  Enter starts the marked one; Escape empties the line, then closes.
- When nothing matches, the menu says `Nothing here is called "<text>".`

**The tests count menu lines from the bottom** (`Desk::menu` in `tests/axiom.rs`: 0 is Turn
off, 12 is Terminal). Keep that layout for up to 14 programs.

### Drawing

- `Areas` holds at most 16 rectangles; more are joined, nearest first.
- Shadows reach 8 pixels beyond a window and 12 below: `Win::outer()` gives the full rectangle,
  and every change to a window's place adds the old and the new one.
- `stale` for a terminal adds only the window's inside.
- A setting `opt/axiom/paintcheck` (read like the ones in `main.rs`) also draws the whole
  screen each time into a second canvas and logs `[axiom] the picture differs at X,Y` when the
  two disagree.

## Stages

1. **Measure, then draw only what changed.** Put the share of time `paint` takes into Monitor
   first, and write the number before and after into `docs/STATUS.md`.
2. **Resizing and event 9**, with `clicker.exe` drawing its new size.
3. **Filling the screen, halves, Alt+Tab.**
4. **The menu, and Monitor's scrolling.**

## Done when

- Moving the pointer over an idle desktop copies under 4,000 pixels for each move.
- Wine's Notepad can be resized and its text wraps to the new width.
- A disk with 40 programs shows all 40 in the menu, and each can be started without a mouse.

## Tests

- `the_desktop_can_be_used_with_a_mouse` with `paintcheck` on; assert the log has no
  "differs". Add: drag a corner of `clicker.exe` and look at a pixel in the new part.
- New test `the_menu_holds_every_program`: a disk with 40 copies of `hello-linux`; open the
  menu, type the name of the last, Enter, and look for its window.
- A host test of `Areas` by `#[path]`: random rectangles; every pixel of each is covered.
- `attack`: `WIN_RULES` on another program's window, with flags `u64::MAX`, with a least size
  above the greatest; `WIN_PAINT` with a size of `u64::MAX` and one bigger than its buffer.

## Open questions

- **Should an old program that ignores event 9 still be resizable?** Default: no. Only a
  window that asked with `WIN_RULES` can be resized.
- **A window that is higher than the screen,** such as an old program's box of settings: its buttons
  can't be reached. Default: Alt and dragging moves any window, also above the upper edge.
- **Does drawing in pieces show a half-drawn picture?** The screen has no "wait for the end of
  the picture". Default: accept it, as today.

## Documents to write from

- Microsoft's pages on `WM_SIZE`, `WM_GETMINMAXINFO`, window styles and `WINDOWPLACEMENT`.
- `docs/ARCHITECTURE.md`, "Desktop". Published tables of keyboard scan codes, set 1.
