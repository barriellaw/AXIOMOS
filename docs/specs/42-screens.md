# 42. Screens and graphics

**Status:** Not built.
**Needs first:** 37.
**Needed by:** 58 (scale and magnifying).

## Why

The loader takes one screen mode from the firmware (`screen` in `system/loader/src/main.rs`) and
that is what a person gets until they turn off. On a laptop with a sharp screen, AXIOM's 1x
lettering is tiny. A projector or second screen stays black. Brightness can't be changed. Programs
that ask for 3D get nothing.

## In scope

- Fast drawing on the firmware's screen on a real PC.
- Scale: everything at 100% to 300%, sharp.
- Choosing sizes and using several screens, in QEMU and on the reference PC.
- Brightness, and night colours.
- OpenGL for Linux programs, drawn by the processor.

## Out of scope

- 3D by the graphics chip, video decoding by it, other makers' chips. Vulkan, DirectX
  (`docs/ROADMAP.md`, "Deferred").
- HDR, more than four screens, screens over the network.
- Text itself: 30. How the desktop draws only what changed: 29.

## Design

**Three steps, each useful alone.** Scale needs no driver and helps everyone. The virtio card
needs a small driver and lets the desktop learn about several screens in tests. Intel's own is
last and largest.

**The firmware's screen always works.** It stays as the way back. A driver that fails before its
first picture must leave that screen alone.

**The desktop thinks in points, screens in dots.** One point is one dot at 100%. Windows keep
their size in points when they move between screens.

**3D by the processor, with an existing library.** Mesa's software drawing runs as part of a Linux
program, not as part of AXIOM, so no rule is bent. Brave was seen to open its window on Linux with
the display's 3D extension off, so this is for programs that insist, not for the browser.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/screen/mod.rs` | **new**. Screens, modes, showing a finished picture, the pointer |
| `system/kernel/src/screen/virtio.rs` | **new**. The virtio graphics card |
| `system/kernel/src/screen/intel.rs` | **new**. The reference PC's display engine |
| `system/kernel/src/screen/edid.rs` | **new**. What a screen says about itself. No hardware access |
| `system/kernel/src/mem.rs` | Memory of kind "write combining" for the screen |
| `system/kernel/src/gfx.rs`, `desktop.rs` | Points and scale; a picture for each screen; windows across two |
| `system/kernel/src/sys.rs` | `0xA012` `SCREENS`; event kind 10 |
| `tests/edid.rs` | **new**. Damaged descriptions, without QEMU |

## Contracts

- **Drawing:** the desktop draws into ordinary memory and copies changed parts to the screen,
  which is mapped "write combining" (set through the PAT register). Reading from screen memory is
  never done: it is hundreds of times slower on a real PC.
- **Scale** in steps of 25% from 100 to 300. Default from the screen's size in its description:
  100% below 110 dots an inch, 150% to 160, 200% above. No size known: 100% up to 1920 across,
  else 200%.
- A window that doesn't know about scale is drawn at 100% and enlarged by the desktop; one that
  called `WIN_RULES` (spec 29) with "I scale" gets dots and event kind 10 with the new scale times
  100. X11 programs learn it from `Xft.dpi` and the screen's size in millimetres (spec 07).
- **`SCREENS(op, buf, len)`** (`0xA012`): 0 list, one line each:
  `number<TAB>name<TAB>modes<TAB>present<TAB>place<TAB>scale<TAB>brightness`. 1 try a change, in
  the same form: **it goes back by itself after 15 seconds** unless op 2 confirms. The question:
  `Can you read this? Keep this setting?` Buttons `Keep`, `Go back`. 3 brightness, 1 to 100, never
  0.
- **Descriptions (EDID):** 128 bytes and extensions, at most 4; sum checked; modes with impossible
  numbers skipped. Names cleaned as in spec 38.
- **virtio graphics:** PCI number `0x1050`. Only the 2D commands: display info, create, attach
  pages, set scanout, transfer, flush, and the pointer queue. Pages are the driver's own.
- **Intel, Tiger Lake only:** checked by PCI number; any other chip keeps the firmware's screen.
  First take over the mode the firmware set, then change sizes, then second screens over HDMI and
  DisplayPort. Each step has a limit and a way back to the first.
- **Closing the lid** with a second screen: windows move to it. Taking a screen away: its windows
  come to the one that is left, inside its edges.

## Stages

1. **Scale**, and write combining.
2. **virtio graphics:** sizes chosen from inside AXIOM; `SCREENS`.
3. **Several screens** in QEMU (`max_outputs=2`).
4. **Intel: take over and brightness.**
5. **Intel: sizes, then a second screen.**
6. **OpenGL by the processor:** the GLX part of spec 07's server that hands finished pictures
   over; Mesa as a support file from this computer (spec 11). `glxgears`, then a real program.
7. **Night colours:** warmer from sunset or a set time, by the display's colour table when a
   driver has one.

## Done when

- On the reference PC, the desktop at 150% is sharp and moving a window doesn't tear or lag.
- A projector is plugged in, used and pulled out, five times, without losing a window.
- A setting that shows nothing is undone by waiting 15 seconds.

## Tests

- Screenshots at 100%, 150% and 200% through QEMU, compared by the places of known things.
- `two_screens`: a window moved across; one screen taken away; the window is still reachable.
- `tests/edid.rs`: 20 real descriptions, then each byte wrong in turn.
- The existing mouse tests stay at 1280 by 800, 100%.
- `attack`: `SCREENS` with wrapping lengths and modes that don't exist.
- **On the reference PC, by hand. Not run yet.** Its own screen; HDMI; USB-C to DisplayPort; two
  at once; the lid with and without a second screen; sleep with one plugged in and taken out (43);
  brightness keys.

## Open questions

- Is the display engine manual for Tiger Lake enough to set a mode on this laptop's panel?
  Default: assume yes, because the display engine has its own volume; if stage 5 fails on the
  panel, keep its firmware mode and change sizes on outside screens only.
- Tear-free drawing: wait for the screen's own beat? Default: yes when a driver gives it, else
  copy at once.

## Documents to write from

- Intel Open Source Graphics Programmer's Reference Manual for 11th Generation Core (Tiger Lake),
  above all "Display Engine", intel.com.
- Virtual I/O Device (VIRTIO) Version 1.2, section 5.7 (GPU device).
- VESA E-EDID Standard, release A2; HDMI's and VESA's public timing tables (CVT 1.2).
- Intel Software Developer's Manual, volume 3, memory cache control (PAT).
- The GLX protocol, x.org.
