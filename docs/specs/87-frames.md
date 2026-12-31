# 87. Frames on time

**Status:** Not built.
**Needs first:** 29, 88 (stage 1); 42 (stage 2) and 84 (stage 3) for stage 3 on; 85 for stages 5 and 6.
**Needed by:** 92, 95.

## Why

A game feels good when each picture arrives when it should and shows what the player just did. AXIOM can't do either, or
even measure it:

- `win_paint` in `desktop.rs` copies the window dot by dot, then the desktop copies the whole screen again. A picture of 1024 by 768
  took 31 ms from program to desktop, 49 at worst (`docs/STATUS.md`). At 60 a second there are 16.7.
- Nothing knows the screen's beat, so pictures tear.
- A program isn't told when its picture was shown.

## In scope

- Measuring: when each picture was asked for, ready, and shown, for any window.
- Filling the screen with a window's own picture, without copying it.
- Keeping to the screen's beat, or not, as the person chooses.
- Screens that wait for the picture (variable refresh), and more than 60 a second.
- Colours brighter than white (HDR), last.

## Out of scope

- Drawing the picture: 84. The overlay that shows the numbers: 92. How threads share the processor: 90.
- Making up pictures between real ones. Games bring that themselves; see "Deferred" in the roadmap.
- Several screens as one. A game on each of two screens at once.

## Design

**Measure first.** Stage 1 changes nothing and is what every later claim is checked with. The numbers are open to the
person and to programs of the same family, and never leave the computer.

**The game's picture goes straight to the screen when nothing covers it.** If something does (a notice, the overlay,
a question), the desktop goes back to putting pictures together for as long as that lasts. The change must not be seen.

**Never more than one picture waiting.** A queue of three looks smooth in a test and feels slow in the hand. With `Smooth` the program is
held back until the waiting one is shown; only `Fastest` lets a newer one take its place.

**The person's choice outranks the game's:** `Smooth` waits for the beat; `Fastest` shows at once and may tear;
`Follow the game` uses variable refresh where the screen has it, and is the default there.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/frames.rs` | **new**. The record, the choice between copying and showing, beats. The rules have no kernel types and are tested on the host |
| `system/kernel/src/desktop.rs` | `win_paint` notes times; which window covers the screen; `paint` steps aside |
| `system/kernel/src/gfx.rs` | Copying whole rows at once |
| `system/kernel/src/screen/` | From 42: show this buffer at the next beat; which beat was last; variable refresh; HDR |
| `system/kernel/src/sys.rs` | `0xA023` `FRAMES` |
| `system/userland/src/lib.rs` | `FRAMES` |
| `system/userland/src/bin/xserver/gl.rs` | From 84: Present through `FRAMES` |
| `system/userland/src/bin/frames.rs` | **new**. `/axiom/frames`: runs beside a game and writes its numbers to a file |
| `tests/frames.rs` | **new**. The rules, without QEMU |

## Contracts

### `FRAMES(op, a, b, c)` (`0xA023`)

| Op | Does |
|---|---|
| 0 read | `a` window, `b` buffer, `c` its length in bytes. Copies the newest records that fit, oldest first; answers how many |
| 1 show | `a` points to a `Show` (below), `b` must be 64 |
| 2 how | `a` window, `b` 0 `Smooth`, 1 `Fastest`, 2 `Follow the game`. For the window's family. What the person chose for this game in 91 outranks it |
| 3 the screen | `a` buffer, `b` length. Lines `name=value`: `beat` (nanoseconds from one picture to the next), `made` (`yes` when that comes from the clock and not from the card), `least`, `most` (pictures a second with variable refresh, 0 without), `peak` (brightness in candela a square metre, 0 without HDR) |
| 4 look | For 92: `a` window, `b` 1 or 0. Answers a buffer's file that holds the newest picture. Needs 51's `screen`. Until 51 is built: 1 for everyone but `/axiom/clips` (92) |
| 5 fill | `a` window, `b` 1 fills the whole screen, 0 goes back. The bar, the title and the frame go; the window gets its new size as an event. Only in front, and after a press of a key or button in that window: else 16 |

**Who may:** op 0 the window's family (88), and `/axiom/frames`, for which `a` = 0 is the window in front. Op 1 and 5: the process that made the window, so for X11 programs the server. Op 2: either. Someone else's window: 9. A length that isn't whole records, or any other op: 22.

**A record** is 40 bytes, five `u64`: the serial; when the program handed the picture over; when it was ready (its fence); when
the screen began to show it; flags (1 copied, 2 straight, 4 torn, 8 never shown). Times are `arch::now_ns`. 1,024 are kept for
each window.

**`Show`**, 64 bytes:

| At | Field |
|---|---|
| 0 | `window` `u64` |
| 8 | `buffer` `i32`, the file of 84. `wait` `i32`, a fence to wait for, -1 for none |
| 16 | `width`, `height`, `stride`, `kind` `u32`; `kind` as in `drm_fourcc.h`: `XR24` or `XR30` |
| 32 | `when` `u64`: not before this time, 0 for as soon as possible |
| 40 | Written by the kernel: `shown` `i32`, `free` `i32`: two fence files, done when the picture is on the screen and when the program may draw into the buffer again |
| 48 | `serial` `u64`, written by the kernel |
| 56 | `flags` `u32`: 1 this picture may take the place of a waiting one. `more` `u32`: 0, or 22. HDR needs a description of the picture: stage 6 makes a second, longer kind of `Show`, told apart by `b` |

`stride` times `height` must lie within the buffer, checked without overflow (22). A buffer that isn't one: 9. A new picture while
one waits: with `Fastest` or flag 1 it takes its place, and the old one gets flag 8 with both its fences done. Else `Show` waits until the first is on the screen, or answers 11 when the
`buffer`'s file says not to wait. Vulkan's `FIFO` promises that every picture is shown, and it is what holds a game to the beat.

### Straight to the screen

All of these: the window fills one screen, is in front, nothing lies over it, no enlarging is needed, the driver says
the layout can be shown, and nobody looks through op 4. The change back happens within one beat, with the picture that was
there. The pointer uses the card's own picture for it.

While a picture is on the screen its buffer counts as in use by `free_now` (84), also when the program is killed.

### Filling the whole screen

`Desk::open` always leaves room for the bar and the title, and 29 fills only what is above the bar. Op 5 is the other kind. The X11 server calls it for `_NET_WM_STATE_FULLSCREEN` and for a window without a frame that
is as large as the screen; `winrun` for the same. The Windows key opens the menu over it, Alt+Tab changes windows, and a question from AXIOM lies on top: after each the window fills the screen again when it comes to the front.
Such a window is left out where the X11 server cuts others to the free part (46, stage 6).

### Beats

- The driver gives the time of the last beat and how long one is, from the card's own counter. Without a driver (the
  firmware's screen, virtio): 60 a second by the clock, and op 3 says so with `made=yes`.
- Variable refresh: only when one window fills the screen and only between the two numbers the screen gives. Below the least,
  a picture is shown twice. Off at once when the game ends.
- HDR: only for a window that hands over `XR30` with its description, only straight to the screen; everything else on that
  screen is drawn at 203 candela a square metre meanwhile.

### Words

`Filling the screen: press the Windows key to get back.` for three seconds, once for each game.

## Stages

1. **The record,** for `WIN_PAINT` too, and `/axiom/frames`. Write today's numbers into `docs/STATUS.md`.
2. **Filling the whole screen** (op 5), **and copying once.** Rows at a time, only what changed (29). Aim: 1024 by 768 in under 4 ms in QEMU.
3. **`Show` with 84's buffers,** still copied by the card or the desktop.
4. **Straight to the screen,** in QEMU (`SET_SCANOUT_BLOB` where offered).
5. **On a real screen:** beats from the card, `Smooth` and `Fastest`, 120 a second and more.
6. **Variable refresh, then HDR.**

## Done when

- On the reference PC, `/axiom/frames` on a fixed scene of a named game: its slowest hundredth takes at most a tenth longer
  than on Linux on the same PC with the same Mesa, and no more than 1 picture in 1,000 misses its beat.
- From button to screen, by a light sensor on the glass: at most 2 ms slower than Linux.
- A notice over a game appears and goes without a black picture.

## Tests

- `tests/frames.rs`: a made-up screen and a made-up game at 30, 60, 144 and uneven speeds; the serials only rise; never two waiting;
  each `free` is done once.
- `a_picture_tells_when_it_was_shown`: a program with a known rhythm; the record has it.
- `attack`: `FRAMES` with a kernel address in each place, a `Show` whose stride wraps, a buffer closed after `Show`, a fence
  that never ends, op 0 on another program's window; the program killed while its buffer is on the screen.
- **By hand, on the reference PC. Not run yet.** The scene against Linux, three times each, in turns; the light sensor; a
  screen with variable refresh.

## Open questions

- **How is the time from button to screen measured without buying a tool?** Default: a phone that films 240 pictures a second, 20
  presses, and say that it is exact to 4 ms only. The 2 ms check needs a sensor.
- **What if a game's own setting says to wait for the beat and the person chose `Fastest`?** Default: the person's choice.
- **A frame limit?** Default: yes, in 91, as `when` in `Show`: it also saves battery.

## Documents to write from

- The Present protocol, x.org. `drm_fourcc.h` (MIT). VESA's public text on Adaptive-Sync. "Vulkan 1.4", the chapters on
  presenting and `VK_EXT_present_timing`.
- ITU-R BT.2408 for the brightness of white beside HDR. CTA-861 for what a screen says about HDR.
- Intel's Tiger Lake manual, "Display Engine" (42).
