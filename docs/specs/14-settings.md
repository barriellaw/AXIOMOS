# 14. Settings: time zone and keyboard layout

**Status:** Not built.
**Needs first:** nothing to work for one session. 05 (files that last) for a choice to be
remembered. Stages 1 and 2 of 30 (text) before stage 3 here: both are built.

## Why

- **The clock is wrong for most people.** `desktop.rs` line 557 formats the taskbar clock as
  `"{:02}:{:02} UTC"`. `docs/STATUS.md`: "The clock shows UTC." `GetTimeZoneInformation` in
  `winrun/kernel.rs` (line 826) fills its answer with zeros. Linux programs find no
  `/etc/localtime`.
- **Only a US keyboard works.** `ps2.rs` has one pair of tables, `PLAIN` and `SHIFT`, and
  `ps2::Key::ch` is a single byte, so no letter outside ASCII can be typed. The key beside
  the left Shift on European keyboards (scan code `0x56`) produces nothing.
- **Letters outside ASCII can be read since 2026-12-27 (spec 30), but not typed.**
- **There is nowhere to change anything.** `desktop::Do` has `Terminal`, `Files`, `Notes`,
  `Monitor`, `About`, `Run`, `Restart`, `Off`.

## In scope

- A settings file, a call to apply it, and a Settings window.
- Local time on the taskbar, for Linux programs, and for Windows programs.
- Keyboard layouts beyond US, with the third level reached by the right Alt key.
- The list of extra letters those layouts type. Spec 30 draws them.

## Out of scope

- **Choosing the screen size.** The loader picks the mode from the firmware before the
  kernel starts (`screen` in `system/loader/src/main.rs`), and the kernel has no display
  driver to change it afterwards. The tests also assume 1280 by 800. Until there is a display
  driver, the size is whatever the firmware offers. Spec 42 adds one.
- Dead keys and compose sequences (press `´` then `e`). See open questions.
- Languages for AXIOM's own text. Everything a person sees is English today. Spec 59.
- Right-to-left and East Asian text. Spec 59.
- Wallpaper, colours, pointer shapes, shortcuts of one's own: 72.

## Design

**One small text file, `/etc/axiom/settings`, one `key value` per line.** It is readable and
editable from the shell, is saved by spec 05 like any other file, and needs no format.

**Time zones use the standard zone files.** Linux programs already know how to read
`/etc/localtime`. Copy the zone files from this computer at disk-build time and let the
kernel read the same file for its own clock. The default zone is this computer's, so AXIOM's
clock matches the clock beside it without anyone choosing.

**Layouts are tables in the kernel**, like the two there now, one set per layout.

**The Settings window is one of the kernel's own apps** (`docs/EXTENDING.md`, "A desktop
app"). That section prefers userland programs, but AXIOM has no library for a native
userland program to draw controls with (spec 35 describes one), and Settings needs kernel state
anyway.

## Where it goes

| File | Change |
|---|---|
| `system/zone.rs` | There since stage 1 of 63. The arithmetic of time zones, for the kernel and for programs. No memory, no imports |
| `system/kernel/src/settings.rs` | **new**. Reading and writing the file; the current values in a `Global`; zone-file reading |
| `system/kernel/src/ps2.rs` | `Key::ch` becomes `char`; layout tables; right Alt as the third level; scan code `0x56` |
| `system/kernel/src/desktop.rs` | `Do::Settings`, `Body::Settings`; an entry in the menu and in `ICONS`/`icon_do`; the clock uses local time; every user of `Key::ch` takes a `char` (Notes inserts it; the terminal sends its UTF-8 bytes to `Tty::input`; `Body::Program` puts the code point in the event's fourth value, where `k.ch as u32` goes now) |
| `system/kernel/src/mem.rs` | `Space::show_time` also writes the zone offset into the time page |
| `system/kernel/src/sys.rs` | Arm `0xA00E` |
| `system/kernel/src/fs.rs` | `fs::init` makes `/etc/axiom`, and `/etc/localtime` as a link once the zone is known |
| `system/font/font.rs` | Nothing here: spec 30 makes the glyphs and the font format that can hold them |
| `system/userland/src/lib.rs` | `SETTINGS` constant; `local_offset() -> i32` |
| `system/userland/src/bin/winrun/kernel.rs` | `GetTimeZoneInformation`, `GetDynamicTimeZoneInformation`, `FileTimeToLocalFileTime`, `GetLocalTime`, `SystemTimeToTzSpecificLocalTime` use the offset |
| `system/userland/src/bin/winrun/crt.rs` | `localtime`, `_localtime64`, `_tzset`, `_get_timezone` and friends, where present, use it too |
| `src/image.rs`, `src/lib.rs` | `make_disk` adds `/usr/share/zoneinfo` from this computer (skipping its `posix` and `right` folders) and writes `/etc/timezone` with this computer's zone name |

## Contracts

### The file

```
zone Europe/Lisbon
keys pt
clock 24
```

| Key | Values | Default |
|---|---|---|
| `zone` | A path under `/usr/share/zoneinfo` | The text of `/etc/timezone`; `UTC` when that is missing |
| `keys` | `us`, `uk`, `de`, `fr`, `es`, `pt`, `it`, `nordic` | `us` |
| `clock` | `24` or `12` | `24` |

Unknown keys are kept when the file is rewritten. A value that is not valid is ignored and
the default used; the kernel logs which.

`make_disk` finds this computer's zone from `/etc/timezone`, or from where `/etc/localtime`
links to under `zoneinfo/`. A zone name is accepted only if it matches
`[A-Za-z0-9_+-]+(/[A-Za-z0-9_+-]+)*`, so it can never point outside the zone folder.

### `SETTINGS` (`0xA00E`)

| First argument | Does | Answer |
|---|---|---|
| 0 | Reads `/etc/axiom/settings` again and applies it | 0 |
| 1 | Nothing | Seconds east of UTC right now, as a signed number |

Applying: set the layout; point `/etc/localtime` at the zone file; work out the offset.
The Settings window writes the file and then does the same as argument 0. The shell gets no
new command: `echo 'zone Asia/Tokyo' > /etc/axiom/settings` followed by any program calling
`SETTINGS` 0 is enough, and the Settings window is the normal way.

### Reading a zone file

`pub fn offset(zone_file: &[u8], unix_seconds: i64) -> i32`, never panicking on bad bytes:

1. The file starts `TZif`, a version byte, 15 unused bytes, then six big-endian `u32`
   counts: UTC flags, standard flags, leap seconds, transitions, types, name bytes.
2. Version 2 and later files repeat the whole block with 8-byte transition times after the
   first. Use the second block. A version 1 file has only the first, with 4-byte times and no rule text.
3. Find the last transition at or before the time; its type index selects a 6-byte record
   whose first 4 bytes are the offset in seconds (signed, big-endian). Before the first transition it is type 0, as RFC 8536 says.
4. After the last transition, use the rule text in the file's last line, between two
   newlines: `STDoffset[DST[offset][,start[/time],end[/time]]]`, with start and end in the
   `Mm.w.d` form (month, week, weekday). Note that the sign is reversed: `CET-1` is one
   hour east. Support the `Mm.w.d` form and no daylight rule; for the rarer `Jn` and `n`
   forms fall back to the standard offset. A name may stand in `< >`. A time may be from -167 to 167 hours: zones in use
   today have -1, 24, 26 and 50. Start may come after end (the south), and the second offset may be the smaller one. Without
   rule text the last transition goes on. A rule longer than 256 bytes is an inconsistency: the
   kernel asks with interrupts off, and the file may be anybody's.
5. On any inconsistency, answer 0.

Work the offset out at most once a minute (`Desk::minute` already ticks) and keep it.

### The time page

`Space::show_time` writes at offsets 8, `0x14` and `0x320` of the page Windows programs read.
Add the zone bias at `0x20`, in the same three-word form its `put` closure writes: the
number of 100-nanosecond units to **add to local time to get UTC** (so one hour east is
`-36_000_000_000`).

### Keyboard

- A layout is three tables of 90 `char`s indexed by scan code: plain, shifted, and third
  level (right Alt, which arrives as extended `0x38`; `ps2::event` already tracks `ext`).
  `'\0'` means no character.
- Caps Lock applies to any character where `char::to_uppercase` differs.
- Control combinations stay as they are, computed from the US position of the key, so
  Control+C is the same key on every layout.
- `Key::ch` as `char`: the terminal encodes it as UTF-8 for `Tty::input`. `Tty` already
  treats continuation bytes correctly when erasing (`c & 0xC0 != 0x80` in `tty.rs`).
- Layout tables come from the published layout charts for each keyboard. Start with `uk` and
  `de` and add the rest in the same change only once those two are right.

### Glyphs

Spec 30 owns the lettering. Adding to `GLYPHS` alone changes nothing on screen: `render` in
`system/font/font.rs` and `Font::glyph` in `gfx.rs` handle only codes 32 to 126. Its set must hold
every character that appears in a layout table, at least:
`£ € § ° ´ ¨ ß ä ö ü Ä Ö Ü é è ê ë á à â ã å í ì î ï ó ò ô õ ú ù û ñ ç Ç Ñ Å Æ Ø æ ø ¡ ¿ « »`.
A character with no glyph draws as an empty box.

### The Settings window

Three rows, each a label and the current value; clicking a value opens a list to choose
from. Time zone: first the region (`Europe`), then the place. Below the rows, the current
local time, so the choice can be seen to have worked. Changes apply at once and are written
to the file.

When spec 05 is not built or there is no save disk, show under the rows:
`These choices last until AXIOM is turned off.`

## Stages

1. **The file, the call, the zone reader, the taskbar clock.**
2. **Linux and Windows programs see local time.** `/etc/localtime`, the time page, the
   `winrun` functions.
3. **Keyboard: `char` keys, `uk` and `de`** (the letters come from spec 30).
4. **The Settings window, and the remaining layouts.**

## Done when

- The taskbar shows this computer's local time with no setting made.
- `date` (BusyBox) and a Windows program that prints local time agree with the taskbar.
- With `keys de`, the keys for `z` and `y` are swapped, `ö` can be typed in Notes and in a
  terminal, and `cat` echoes it back correctly.
- After changing the zone in Settings and restarting (with spec 05 built), the choice is
  still there.

## Tests

- A host-side unit test includes the zone reader by `#[path]` (keep it free of kernel
  imports, as `dosrun/cpu.rs` is) and checks, against this computer's own zone files: a
  northern zone in January and July, a southern zone, a zone with no daylight rule, an empty
  file, and a file of random bytes behind a valid header.
- `linux_windows_and_dos_programs_run`: build the disk with `/etc/timezone` forced to
  `Asia/Kolkata` (offset 5:30, no daylight rule, so the answer never changes); run
  `date +%z`; assert `+0530`.
- `the_desktop_can_be_used_with_a_mouse`: open Settings from the menu and check one pixel of
  its title.
- `attack`: `SETTINGS` with arguments 2 and `u64::MAX` (error 22). A settings file of 10 MB
  of one line; a `zone` of `../../axiom/kernel.elf`; a zone file that claims a billion
  transitions. None may panic or read outside the zone folder.

## Open questions

- **Dead keys.** Several layouts type `é` as `´` then `e`. Default: leave out at first and
  put the accented letters most used in each language on the third level where the real
  layout has them; add dead keys as a second pass.
- **A program-visible list of zones for Windows** (the registry's zone names). Default: answer
  the standard name as the zone's abbreviation and nothing more.
- **The size of the zone files.** About 400 files. Default: copy them all; drop `posix/` and
  `right/`, which repeat the rest.

## Documents to write from

- RFC 8536 (the time zone file format).
- The POSIX description of the `TZ` variable for the rule text.
- Published keyboard layout charts for each layout.
- Microsoft's description of `TIME_ZONE_INFORMATION`.
