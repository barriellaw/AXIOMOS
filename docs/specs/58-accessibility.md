# 58. Accessibility

**Status:** Not built.
**Needs first:** 10, 30, 35, 42.
**Needed by:** 79 in windows, 81 for the welcome picture. 55 uses its voice.

## Why

Someone who can't see the screen, can't hold a mouse, or can't read small grey letters can't use
AXIOM at all. Nothing describes a window to another program. "Anyone" in the goal includes them;
so does the law in many places: the European Accessibility Act has applied since 28 June 2025, and
public bodies there buy by the standard EN 301 549.

## In scope

- A screen reader with a voice, and Braille displays.
- Everything by keyboard; everything by one switch; slow and sticky keys; a keyboard on the
  screen.
- Magnifier, larger text, strong contrast, colours for colour-blind people, less movement.
- The same for Linux and Windows programs, as far as they describe themselves.

## Out of scope

- Voice commands and dictation (they need speech recognition; `docs/ROADMAP.md`, "Deferred"). Eye
  tracking.
- A claim to meet a standard: 62.

## Design

**AXIOM's own programs describe themselves by being made with the kit.** `Ui` (35) knows every
control, its name and state, so it can hand over a tree without the app's author doing anything.
Notes, Files and the desktop itself live in the kernel and get the same by hand, or move to the
kit.

**One reader for all.** Linux programs already speak AT-SPI over D-Bus. The reader listens to that
and to AXIOM's own tree, turned into the same form.

**The voice.** `espeak-ng` is small, speaks over 100 languages and runs as a Linux program.
Writing a voice of our own was turned down: years of work, and people who listen all day want one
they know. It is an app like Brave: its GPL licence stays with it, and none of its code goes into
AXIOM.

**Tested by people who need it,** from the first stage, and paid for it.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/reader.rs` | **new**. The screen reader |
| `system/userland/src/kit/tree.rs` | **new**. The kit's description of a window |
| `system/kernel/src/sys.rs` | `0xA019` `DESCRIBE`; event kind 12 |
| `system/kernel/src/desktop.rs` | Its own tree; magnifier; contrast; the ring round what has the keys |
| `system/kernel/src/ps2.rs`, `system/kernel/src/usb/hid.rs` | Sticky, slow and repeated keys, mouse by number keys, in one place after both |
| `system/userland/src/bin/winrun/gui.rs` | Names and kinds of the controls it draws |
| `apps/espeak-ng/recipe.toml` | **new** |
| `docs/ACCESSIBILITY.md` | **new**. What works, what doesn't, tried by whom |

## Contracts

- **Windows key + Enter, at any moment, also at set-up and at the locked screen, turns the reader
  on or off.** It says `Screen reader on.`
- **`DESCRIBE(op, buf, len)`** (`0xA019`): 0 give my window's tree or what changed in it, 1 read
  another window's (needs `assist`, 51), 2 wait for changes, 3 act on a control (needs `assist`; from inside a try only on the one window it was given, else 1, spec 79;
  the app gets event kind 12). A control: number, parent, kind (button, field, list, line,
  heading, picture, …), name, value, state, place. At most 10,000 for each window, names at most
  1000 bytes.
- **The reader** says name, kind, state, in this order, and stops at any key. Reading by letter,
  word, line, all; by heading and by field; a list of its keys at Windows key + F1. A password
  field says `star` for each letter. Speed 80 to 600 words a minute.
- **Everything by keyboard:** Tab and arrows reach each control, in the order one reads; what has
  the keys has a ring of at least 2 points in a colour that differs 3 to 1; nothing traps.
- **Sizes and colours:** text differs from its ground by at least 4.5 to 1 in the usual look, 7 to
  1 in "strong contrast"; never by colour alone. Text up to 200% without anything cut off. Things
  to press at least 24 by 24 points.
- **Magnifier:** 1.25 to 16 times, follows mouse and keys, whole screen or a part. Windows key and
  plus or minus.
- **Movement** can be turned off; nothing blinks more than 3 times a second, ever.
- **Sounds** have a visible twin, and one ear can get both sides.
- **One switch:** goes round the controls, stops when pressed. The on-screen keyboard works with
  it.
- **Braille:** displays over USB that follow the HID standard for Braille; others through BRLTTY,
  if someone makes it an app.
- **Time:** no question goes away by itself, except 42's 15 seconds and 81's 60, which the reader reads
  out and any key extends.

## Stages

1. **Keyboard for everything** in AXIOM's own windows, with the ring. Contrast, larger text,
   movement.
2. **The tree** from the kit and the desktop.
3. **The reader** with a voice: desktop, Files, Notes, Settings, set-up.
4. **Magnifier; sticky, slow and mouse keys.**
5. **AT-SPI:** Brave and LibreOffice, read aloud.
6. **Windows programs** that use ordinary controls.
7. **Keyboard on the screen, one switch, Braille.**

The first reader user is asked in after stage 3, not at the end.

## Done when

- Gate 2's check: people who use a screen reader, a magnifier and only a keyboard every day each
  do the ten tasks of spec 57. What stops them gets fixed, or is in `docs/ACCESSIBILITY.md`.
- AXIOM can be installed (55) without seeing the screen.

## Tests

- `everything_has_a_name`: walk all of AXIOM's windows; a control without a name fails the test.
- `no_mouse`: the ten tasks by keys alone.
- Contrast counted from screenshots for each pair of colours in `look.rs`.
- What the reader says is compared as text for a fixed walk.
- `attack`: `DESCRIBE` trees that go in circles, names of 4 GB, op 1 without `assist`, reading a
  password field.

## Open questions

- Orca, the Linux reader, instead of our own? Default: own reader for AXIOM's windows, because
  Orca needs GNOME's parts; keep AT-SPI complete enough that Orca could run.
- Better voices? Default: later, as apps, if they work without sending text away.

## Documents to write from

- WCAG 2.2, w3.org. EN 301 549 V3.2.1 (the one the law points to on 2026-12-26) and V4.1.1 (2026).
- AT-SPI2's published interface files (`at-spi2-core`, folder `xml`).
- USB HID Usage Tables 1.5, page 0x41 (Braille).
- WAI-ARIA Authoring Practices, for which key does what.
