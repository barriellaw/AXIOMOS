# 112. Linux windows that behave

**Status:** Not built.
**Needs first:** nothing for stages 1 and 2; 29 for stages 3 and 4.
**Needed by:** nothing yet.

## Why

Programs with an X11 window tell the desktop how they want to be treated, and expect an answer. AXIOM's X server hears little of it. The first is in `docs/STATUS.md`, the others were found in the code at `4197172`:

- **A terminal can get part of a line.** `fits` in `xserver/tree.rs` reads the least size from `WM_NORMAL_HINTS` and nothing else. Spec 46 says so: "Steps and proportions in the hints are ignored".
- **The middle button never reaches a window.** `Desk::mouse` hands bit 4 of the buttons to Terminal alone, so what is selected in one X11 program can be pasted into another only with Shift+Insert.
- **Nothing that a program asks of the window manager happens.** In `xserver/input.rs`, request 25 (`SendEvent`) ends at once when it goes to the root. That is the way in which programs ask to fill the screen, to be hidden or to be moved.
- **Programs that draw their own title get AXIOM's above it.** `_MOTIF_WM_HINTS` is read nowhere, so there are two titles and two crosses.

## In scope

- Steps, proportions and the greatest size. The middle button, for X11 and Windows programs.
- Filling the area, hiding, moving and resizing when a program asks. Windows without AXIOM's title.

## Out of scope

- The whole screen without the bar (`_NET_WM_STATE_FULLSCREEN`), and windows with no frame that are as large as the screen: 87.
- An outside window manager. The X server goes on refusing whoever wants to be one: AXIOM's desktop places all windows.
- Several desktops, and windows side by side by themselves: 72. Dragging files and pictures: 102.
- The middle button in Terminal, which pastes the clipboard (13), and in programs that run in it (107).
- Moving windows that are higher than the screen: 29's open question.

## Design

**The program proposes, the desktop decides.** A hint is a wish about the window's own size. None can make a window larger than today's rule allows (46), put it somewhere, or keep it in front.

**The rule for sizes stays in one place,** and moves from `fits` to a file of its own, `system/sizes.rs`, which imports nothing, as `system/keys.rs` does. The server asks it when a program wants a size, the kernel when a person drags an edge (stage 3), and a test about any numbers. `fits` is called at the same moments as today. Turned down: following the hints whenever they change. Programs set them before they ask for a size.

**What is named is done.** `_NET_SUPPORTED` lists what the desktop can do, and programs leave out their own way when a name is there. So a name is added in the same commit as what it stands for.

**A window without AXIOM's title still shows whose it is.** It has a thin frame and a place in the bar with its program's name. Turned down: taking the frame away altogether, because nobody would see where it can be dragged. **A plain window can be painted to look like one of AXIOM's questions.** So can a menu today. No frame helps against that; 50 dims the whole screen behind a question that matters, which no program can. Until then it is a line under "Known gaps" in `docs/STATUS.md`.

## Where it goes

| File | Change |
|---|---|
| `system/sizes.rs` | **new**. `Shape`, `sized` |
| `build.rs`, `AGENTS.md` | The new file; in `AGENTS.md` also the rule that `fits` alone decides |
| `system/userland/src/bin/xserver/tree.rs` | `fits` reads the hints and asks `sized`; `map` for a window that is hidden; the names in `_NET_SUPPORTED`; `rules`, which tells the kernel what a window wants |
| `system/userland/src/bin/xserver/input.rs` | Button 2; `asked`, for `SendEvent` to the root; event 9 |
| `system/userland/src/bin/xserver/main.rs` | `Desktop::rules` and `Desktop::pull` |
| `system/kernel/src/desktop.rs` | The middle button in `Desk::mouse`; stages 3 and 4 in 29's functions; `Win::plain` |
| `system/kernel/src/sys.rs` | More in 29's arm `0xA010` |
| `system/userland/src/lib.rs` | The struct for it |
| `system/userland/src/bin/winrun/gui.rs`, `system/userland/src/bin/winrun/res.rs` | The middle button |
| `system/userland/src/bin/hello-x.rs` | A window with hints, and one that asks the root |
| `tests/xserver.rs`, `tests/axiom.rs` | Below |

## Contracts

### Sizes

`WM_NORMAL_HINTS` with 32 bits for each number. Counted from 0: flags 0; least 5, 6; greatest 7, 8; step 9, 10; least proportion 11 over 12, greatest 13 over 14; base 15, 16. Flags: 16 least, 32 greatest, 64 step, 128 proportion, 256 base.

```rust
pub struct Shape { pub least: (i32, i32), pub most: (i32, i32), pub step: (i32, i32), pub base: Option<(i32, i32)>, pub slim: (i32, i32), pub wide: (i32, i32) }
/// The size a window gets that wants `size`, where `free` can be seen. `dragged`: a person pulls at it. No panic, whatever the numbers are.
pub fn sized(size: (i32, i32), free: (i32, i32), s: &Shape, dragged: bool) -> (i32, i32)
```

What a program doesn't say is 0, and `None` for the base. `Wants` is the name of something else in `input.rs`.

1. Today's rule first: in each direction what was asked, but no more than the larger of free and least. **This is the most it gets:** nothing below makes it larger again.
2. **Only if rule 1 made it smaller** in at least one direction go on. A size that fits is the program's own affair, also when it breaks its own hints: that is what "told as before" in 46 means, and nothing changes for programs that work today.
3. Proportion, if all four numbers are above 0: make the direction smaller that is too large for it. Products are made in 64 bits. A base that was given is taken off both first, as ICCCM 4.1.2.3 says.
4. Step, where it is above 1, in each direction that is smaller now than what was asked: `base + (size - base) / step * step`. Without a base the least size stands for it. Where the size is below the base, it stays as it is.
5. What 3 and 4 made smaller than the least size becomes the least size, or what rule 1 gave, if that is smaller. Never below 1.

A proportion is exact only as far as the step allows. Numbers below 0 count as not given; so does a hint that is too short. With `dragged`, rule 2 is left out, rule 4 counts in both directions, and no direction gets more than `most`, where that is given. `most` isn't used otherwise.

### The middle button

- **From the kernel:** event 3 with 3 as its fifth number, and event 4 with 3 when it was the only one held. Today: 1 left, 2 right. Only for windows of programs (`Body::Program`); Terminal keeps its own line in `Desk::mouse`. It is sent where a click would have got to the same window: the window comes in front, and one with a question or a box that is open hears nothing (`question`, `young`). While AXIOM's menu is open, and on a title, the bar and the desktop, it does nothing, as today. Beside a program's open menu it closes that, event 8. It is never "double".
  A held middle button makes `Drag::Inside`, as the others do. Event 4 comes when all three are up (`was & 7`, `b & 7`), so that nobody is told of a release twice.
- **X11:** it is button 2, with its bit in the state, grabs and XInput 2 as for the others. In `event`, kind 4 lets go of 1, 2 and 3. What is pasted is the program's own doing: it asks for `PRIMARY`, and `clip.rs` already answers with AXIOM's clipboard when no program holds that.
- **One event 4 for several buttons:** the X server lets go of all. `winrun` doesn't today: with left and right held together it posts one release, the other button stays down, and so does `capture`. Now it remembers which are down and posts a release for each, left first.
- **Windows:** `WM_MBUTTONDOWN` (`0x207`), `WM_MBUTTONUP` (`0x208`), with `MK_MBUTTON` (`0x10`) in `wParam` while it is held. `GetKeyState` and `GetAsyncKeyState` know key 4. Today `gui.rs` takes every button but 2 for the left one: **this has to change in the same commit as the kernel,** or the middle button presses things. In AXIOM's own loops and on the menu bar it does nothing: `res.rs` chooses on event 4, and has to leave out one with 3.
- The kit (`kit/ui.rs`) takes only 1 and 2, and `dosrun` has no mouse: neither changes.
- **What is pasted:** in an X11 program what was marked in another, or AXIOM's clipboard when nobody marked anything. A Windows program that pastes by the middle button gets what was *copied*: marking isn't copying (13).

### `WIN_RULES` (`0xA010`), more than in 29

29 gives it `(window, flags, least, greatest)`. This adds:

- Flag 8: no title (stage 4).
- A fifth argument: 0, or the address of eight `i32`: step, base, least proportion, greatest proportion, two each, as in `Shape`. A base of -1 and -1 is none. The kernel keeps them in `Win` and uses them while a person drags. A step has to be from 1 to 4096 and a base from 0; a proportion may have any numbers from 0 (programs write such as 65536), two zeros are none. All else is error 22.
- **The server** sends 1, 2 and 4 for every window that isn't a menu, without 1 and 2 when least and greatest are the same. It brings least and greatest into 29's limits itself, and leaves a hint out that the kernel would refuse: one odd number mustn't cost the others.
- Bits 8 to 11 of the flags: **do it now.** Then the other bits and arguments must be 0, and no rule changes.

| | Does | When |
|---|---|---|
| 1; 2 to 9 | The person moves the window; drags an edge or corner, clockwise from the upper left | While a button is held that was pressed in this very window (`Drag::Inside` with its number). The press ends for the program: it gets event 4 at once |
| 10; 11 | Fills, as a double click on the title does; back to what it was | Flag 2, and the window is in front and a key or button was pressed in it since it came there, as 87 has it. Or it has never been painted: that is how one begins |
| 12 | Hides | Flag 4, and the same |

  Otherwise error 1. So no program makes its window run after the pointer, or jump about by itself.

### Event 9, more than in 29

State 3: hidden. The event comes also when a person hides a window by its title or the bar, and when it is back, with the state it has then. Width and height are what they were.

### What a program may ask of the root

`SendEvent` to the root with a message (kind 33, 32 bits), for a window of its own without a parent. Anything else there is dropped as today and is no error.

| Message | Numbers | Does |
|---|---|---|
| `_NET_WM_STATE` | 0 off, 1 on, 2 the other; one or two names | `_NET_WM_STATE_MAXIMIZED_VERT` with `_NET_WM_STATE_MAXIMIZED_HORZ`: 10 or 11. One of them alone, or another name: nothing |
| `WM_CHANGE_STATE` | 3 | 12 |
| `_NET_WM_MOVERESIZE` | x, y, way, button | Way 0 to 7 drags an edge or corner, 8 moves: 2 to 9 and 1. 9 to 11: nothing |
| `_NET_ACTIVE_WINDOW` | | As `win_raise` already decides for X11's own way: once for each key or click |

- After event 9 the server sets `_NET_WM_STATE` and `WM_STATE` on the window (1 shown, 3 hidden), changes its size and tells it. The state is what the kernel said, never what was asked.
- **A hidden window stays `mapped`** in the server. A program that wants it back sends `MapWindow`, which ends at once today for one that is mapped: for a hidden one it asks `win_raise`.
- **The new size costs the window's own program** (`costs` with its number), as if it had asked for it. When there is no memory for the new picture, the old one stays and shows with the window colour beside it, and the program is told the new size all the same.
- **`fits` leaves a window alone that fills.** It is higher than `free_size` allows, and the program's next `ConfigureWindow` would shrink it.
- `_NET_FRAME_EXTENTS`: left, right, upper, lower width of the frame, set when a window is first shown and when flag 8 changes.
- A program that sets `_NET_WM_STATE` **before** it is shown wants to begin that way.

### A window with its own title

`_MOTIF_WM_HINTS`, five numbers of 32 bits: with flag 2 and the third number 0 a program wants no title. Then the server sets flag 8, when the window is shown and when the property changes.

- `Win::plain` in the kernel, **not** `Win::bare`: that is a menu, which has an owner, closes at a click beside it and has no place in the bar.
- The frame is 1 pixel in the title's colour; the shadow stays. The edges drag as with any window.
- Event 5 comes by Alt+F4, as before; the bar only hides and shows. So a program without a cross of its own can be closed.
- **AXIOM's questions and boxes are never plain,** and no plain window hides one: `under_its_box` and the order of windows don't change.
- A plain window that is moved stays where its upper edge can be reached: the rule for titles holds for its first 34 pixels.

## Stages

1. **Sizes:** `sized`, and `fits` with it.
2. **The middle button,** in the kernel, `xserver` and `winrun`, in one commit.
3. **Asking the root,** dragging by steps, and the names in `_NET_SUPPORTED`.
4. **Programs with their own title.**

## Done when

- `xterm` from Ubuntu's package, opened in AXIOM: too large for the screen, it ends with a whole line; dragged by a corner, it goes from line to line.
- A word marked in one X11 program is pasted by the middle button into another. A Windows program hears the button.
- A GTK 4 program shows one title, can be moved by it, and fills the area with a double click on it.

## Tests

- `tests/xserver.rs`, `sized`: a table of cases worked out by hand from ICCCM, among them 50 by 2000 with least 100 by 10 and 1280 by 712 free, which gives 50 by 712, and 6000 wide with base 5000 and step 18, which gives 1280. And 100,000 at random with numbers up to the ends of `i32`. Always: not larger than today's rule gives, at least 1, and the same when asked again with the answer.
- There too: each message to the root, also cut short, for another program's window, a window that is gone, and the same one 100,000 times: it costs only its sender.
- `hello-x` with `sizes`: wants 2000 by 2000 with base 10 and step 16 by 19; prints what it got. In `a_window_fits_the_screen` that is 1274 by 694.
- `hello-x` prints `button 2`, `clicker.exe` draws `middle` in its window, where its clicks stand today. Left down, middle down, left up, middle up: each press has its release. A left click before and after does what it does today. `the_desktop_can_be_used_with_a_mouse` has a middle press on a title, on the bar, beside a menu, and in Terminal, which still pastes the clipboard.
- `attack`: `WIN_RULES` with the fifth argument in the kernel, at the end of memory, with steps of 0, -1 and `i32::MAX`; "pull now" without a button, for another's window, and with other arguments; 10 to 12 from behind, and in front without a key or click.

## Open questions

- Should a size that breaks the program's own steps be rounded although it fits? Default: no; see rule 2.
- Shadows that programs draw themselves (`_GTK_FRAME_EXTENTS`)? Default: the name isn't offered, so GTK draws a plain edge. **Not confirmed** for GTK 4.
- Chromium's own title? Default: leave its setting alone. It chooses by itself, and offers "Use system title bar".

## Documents to write from

- "Inter-Client Communication Conventions Manual" 2.0, 4.1.2.3 and 4.1.4, x.org.
- "Extended Window Manager Hints" 1.5, freedesktop.org.
- `_MOTIF_WM_HINTS`: the page `MwmUtil` of the Motif manual (flags, functions, decorations, input mode, status).
- Microsoft's pages on `WM_MBUTTONDOWN` and `WM_MBUTTONUP`. [29](29-windows-and-drawing.md) and "A window fits the screen" in [46](46-browser-and-office.md).
