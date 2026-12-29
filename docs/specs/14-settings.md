# 14. Settings: time zone and keyboard layout

**Status:** Stages 1 and 2 built 2026-12-29 (`315990d`, `f1f9a7c`, and the commit after them). Stages 3 and 4, the keyboard and the Settings window, are next.
**Needs first:** nothing to work for one session. 05 (files that last) for a choice to be
remembered. Stages 1 and 2 of 30 (text) before stage 3 here: both are built.

## Why

- **The clock was wrong for most people** until stages 1 and 2. `desktop.rs` (line 1119) formatted the taskbar clock as
  `"{:02}:{:02} UTC"`. `docs/STATUS.md`: "The clock shows UTC." `GetTimeZoneInformation` in
  `winrun/kernel.rs` (line 885) filled its answer with zeros. Linux programs found no
  `/etc/localtime`.
- **Only a US keyboard works.** `ps2.rs` has one pair of tables, `PLAIN` and `SHIFT`, and
  `ps2::Key::ch` is a single byte, so no letter outside ASCII can be typed. The key beside
  the left Shift on European keyboards (scan code `0x56`) produces nothing.
- **Letters outside ASCII can be read since 2026-12-27 (spec 30), but not typed.**
- **There is nowhere to change anything.** `desktop::Do` has `Terminal`, `Files`, `Notes`,
  `Monitor`, `About`, `Run`, `Restart`, `Off`.

## In scope

- A settings file, a call to apply it, and a Settings window.
- Local time on the taskbar, for Linux, Windows and DOS programs, and for the times of services (63).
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

**Time zones use the standard zone files.** Linux programs already know how to read `/etc/localtime`. `gather` copies the zone files from this computer when the disk is
made, and the kernel reads the same file for its own clock.

**The builder's own zone never goes on a disk or an ISO:** disks get shared, and the ISO is public. When a window is opened (`cargo run`), QEMU is told this computer's zone as
`opt/axiom/zone`, so AXIOM's clock matches the clock beside it without anyone choosing. Where nobody says a zone, as from the ISO, in scripts and in tests, it is UTC until a person chooses.
So tests give the same on every computer.

**The settings file decides, and `/etc/localtime` follows it.** Without a valid `zone` line in it `/etc/localtime` itself decides: people used to Linux set it by hand, and the next start may not undo that. It may be a link, a link to a link or a zone file itself, also somebody's own: the kernel goes by what programs find there. Where they find nothing, or no zone, it is UTC for both.

**Layouts are tables in the kernel**, like the two there now, one set per layout.

**The Settings window is one of the kernel's own apps** (`docs/EXTENDING.md`, "A desktop
app"). That section prefers userland programs, but AXIOM has no library for a native
userland program to draw controls with (spec 35 describes one), and Settings needs kernel state
anyway.

## Where it goes

| File | Change |
|---|---|
| `system/zone.rs` | The arithmetic of time zones, there since stage 1 of 63. New: `yearly`, the two changes of the rule and both names, for Windows programs. No memory, no imports |
| `system/kernel/src/settings/text.rs` | **new**. The text of the file, the names of zones, and what the clock says. Imports nothing from the kernel; tested by `tests/settings.rs` |
| `system/kernel/src/settings.rs` | **new**. Reading and applying the file; the current values and the zone's bytes in a `Global`; the offset in an atomic |
| `system/kernel/src/main.rs` | `settings::init` after `save::init`, before the first program. Only then the chosen file is there |
| `system/kernel/src/ps2.rs` | Stage 3. `Key::ch` becomes `char`; layout tables; right Alt as the third level; scan code `0x56` |
| `system/kernel/src/desktop.rs` | The clock uses local time, and the minute looks whether the file changed. Stage 3: every user of `Key::ch` takes a `char` (Notes inserts it; the terminal sends its UTF-8 bytes to `Tty::input`; `Body::Program` puts the code point in the event's fourth value, where `k.ch as u32` goes now). Stage 4: `Do::Settings`, `Body::Settings`; an entry in the menu and in `ICONS`/`icon_do` |
| `system/kernel/src/mem.rs`, `task.rs` | `Space::show_time` also writes the zone offset into the time page, and `run_all` calls it before each turn of a program |
| `system/kernel/src/sys.rs` | Arm `0xA00E` |
| `system/kernel/src/fs.rs` | `fs::init` makes `/etc/axiom`, `/etc/localtime` as a link, and `/etc/timezone`, for the zone that QEMU was told or UTC. So they belong to what every start has, and `save` doesn't write them each time |
| `system/font/font.rs` | Nothing here: spec 30 makes the glyphs and the font format that can hold them |
| `system/userland/src/lib.rs` | `SETTINGS` constant; `zone`; `place`, the bytes of `/etc/localtime`, and `place_seen`, which tells whether they may have changed; `here` and `ahead` for `winrun` and `dosrun`, which look again after a second |
| `system/userland/src/bin/winrun/time.rs` | **new**. "Windows programs" below. What `kernel.rs`, `crt.rs` and `extra.rs` had about dates and zones moved here |
| `system/userland/src/bin/dosrun/main.rs` | `now` and the count of ticks since midnight at `40:6C`: DOS knows only local time |
| `system/userland/src/bin/services/` | "Services" below |
| `src/image.rs`, `src/lib.rs` | `gather` adds the zone files. `zone` finds this computer's, and `src/main.rs` tells it to QEMU for a window |
| `src/image.rs` (`tells_nothing`), `save-build.sh` | No disk and no ISO is made with `/etc/localtime`, `/etc/timezone` or `zoneinfo/localtime` on it. AXIOM itself can't tell: it replaces the first two at every start. The script looks in the finished disc for the third |

## Contracts

### The file

```
zone Europe/Lisbon
keys pt
clock 24
```

| Key | Values | Default |
|---|---|---|
| `zone` | A path under `/usr/share/zoneinfo` | Where `/etc/localtime` leads; `UTC` when that is no zone |
| `keys` | `us`, `uk`, `de`, `fr`, `es`, `pt`, `it`, `nordic` | `us` |
| `clock` | `24` or `12` | `24` |

One setting is one line: the first word is the key, the rest the value. Spaces around both, a CR at the end and empty lines don't count, and a line that begins with `#` is a remark. Of two lines with the same key the last
counts. When the file is rewritten (stage 4), every line that isn't known stays as it is, in its place: 72 has keys of two words. No file is made until somebody chooses something.

A value that isn't valid changes nothing; for a zone that means that `/etc/localtime` decides, which leads to the one in use. The kernel logs `[axiom] settings: the zone isn't valid`, once for each change of the file, with the key and never the value: the log can be read by
every program. These lines aren't kept over a restart, or a program could push out what matters. `keys` is taken before stage 3 and does nothing.

**A zone's name** has at most 64 bytes and matches `[A-Za-z0-9_+-]+(/[A-Za-z0-9_+-]+)*`. That isn't enough: a program can put a link into the folder. So the name is looked up with `fs::resolve`, and what it leads to must still lie
under `/usr/share/zoneinfo/`, be an ordinary file of at most 64 KB and begin with `TZif`.

**Reading.** At most 64 KB of either file, with `read_at` into memory asked for first. A larger settings file isn't used. The zone's bytes stay in memory, so nothing waits for a disk later. A read that fails is never taken
for an empty file: what was in use stays.

**When.** At the start; with `SETTINGS`; and when the minute changes, if the settings file, `/etc/localtime` or what that leads to isn't the same as last time (its number and version). So a person can change the file with Notes, and the clock follows within a
minute.

**Applying** sets the layout, takes the zone, draws the taskbar anew, and points `/etc/localtime` at the zone file and writes the name into `/etc/timezone`, each only if it says something else. Only a link or an ordinary file is replaced there:
a folder with something in it would be lost. Whatever else is there stays, and the log says so.

`src/lib.rs` finds this computer's zone by where `/etc/localtime` leads under `zoneinfo/`, which is what its clock follows; then from `/etc/timezone`; otherwise none. A name that doesn't fit the pattern counts as none.
Of the zone files only those are copied that begin with `TZif`, and `zone1970.tab` and `iso3166.tab` for stage 4. Not `posix/`, `right/` and `posixrules`, which repeat the rest, and never `localtime`, which is the builder's own zone.

**The clock** shows `15:05`, or with `clock 12` `3:05 PM`; after midnight that is `12:05 AM`. If the zone is `UTC`, ` UTC` stands behind it, so that nobody takes it for their own time. `last-start.txt` stays in UTC and says so.

### `SETTINGS` (`0xA00E`)

| First argument | Does | Answer |
|---|---|---|
| 0 | Reads `/etc/axiom/settings` again and applies it | 0, also when a value isn't valid. 5 or 12 when a file can't be read: nothing has changed then |
| Anything else | Nothing | Error 22 |

The Settings window writes the file and then does the same. The shell gets no new command.

There is no call that gives the offset: one hour west would be -3600, which is how a call says that it failed. Programs read `/etc/localtime`.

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

This is built. The kernel works the offset out when the minute changes, which is also when clocks change, and keeps it in an atomic: the timer's interrupt reads it for the time page, and may neither calculate nor wait.

`pub fn yearly(zone_file: &[u8]) -> Option<Yearly>` gives the rule in the last line as it stands: both offsets, both changes (month, week, weekday, time) and both names. `None` when there is no such rule or it makes no sense.

### The time page

`Space::show_time` writes at offsets 8, `0x14` and `0x320` of the page Windows programs read.
Add the zone bias at `0x20`, in the same three-word form its `put` closure writes: the
number of 100-nanosecond units to **add to local time to get UTC** (so one hour east is
`-36_000_000_000`).
The page is written when a program gets its turn, too: the timer writes it only while a program calculates, so one that slept would read an old time.

### Windows programs

`winrun` keeps what `place` gives and looks again when a second has passed and `/etc/localtime` has changed, so that a program that runs follows a new zone.

- **The offset now** counts for `GetLocalTime` and `FileTimeToLocalFileTime`, as Microsoft describes it. **Everything that is given a time uses the offset at that time:** a file of July, looked at in
  December, was written in summer time. That is `localtime` and its relatives, `ctime`, `mktime`, and `SystemTimeToTzSpecificLocalTime`, which goes by the zone it is given if there is one.
- `gmtime` and its relatives call `localtime` today, and `SystemTimeToFileTime` calls `mktime`. Both must stay in UTC: they get a function of their own first.
- `mktime` is `zone::moment`. With `tm_isdst` 0 the fields are standard time and above 0 summer time, also on a day when the other holds: noon in July "in standard time" is one o'clock. Below 0 the zone decides, and of an hour that comes twice it is the first. It fills in the day of the week and of the year, and `tm_isdst`; so does `localtime`.
- `GetTimeZoneInformation` and `GetDynamicTimeZoneInformation`: UTC is local time plus `Bias`, in minutes. `Bias` belongs to the smaller of the two offsets, `StandardBias` is 0, `DaylightBias` is minus the difference. In Dublin the second offset is
  the smaller one, so the two change places. The answer is 0 without summer time, 1 in standard time and 2 in summer time. `StandardDate` and `DaylightDate` are both there or neither: a program with a C runtime of its own works out summer time from
  them. Such a date can't say a time beyond 23 hours, which Nuuk, Santiago, Gaza, Cairo and Jerusalem have: there both are this year's dates, with `wYear` set: programs can't put one with a year and one without in order. The names are the abbreviations.
- `FileTimeToLocalFileTime` never says no: a file without a time has 0, which west of UTC becomes a number below it.
- `_tzset` does nothing, `_get_timezone`, `_get_daylight` and `_get_dstbias` answer from the same. The variable `TZ` isn't heeded.

### Services

What 63 waited for. The watcher asks `userland::place_seen` in each round, before it hears a client, and reads the zone with `userland::place` (64 KB at most, never waiting for a pipe) when that changed. Its own `open` follows no links, and `/etc/localtime` is one. `read::next` gets it in both places (`plan` in `watch.rs`, and `services check`). Other bytes than before mean that
the zone has changed: `since` of every job with `at` becomes the present time, and all are planned anew. A file that can't be read keeps the last zone. The state on the disk has a sum of the rule beside each time of day (`03:30-1a2b3c4d`), so that the same holds when the zone changed while AXIOM was off. `services` shows local time, without the word `UTC`. **The logs stay in UTC, and `services log` says so, beside them and not in them, where the zone is another one:**
an hour that comes twice would make their order unreadable.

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

1. **The file, the call, the zone files on the disk, the taskbar clock,** and `/etc/localtime`, which Linux programs read.
2. **Windows and DOS programs and services use local time.** The time page, "Windows programs" and "Services" above.
3. **Keyboard: `char` keys, `uk` and `de`** (the letters come from spec 30).
4. **The Settings window, and the remaining layouts.**

## Done when

- In a window the taskbar shows this computer's local time with no setting made. From an ISO it shows UTC and says so.
- `date` (BusyBox), a Windows and a DOS program that print local time agree with the taskbar, also after clocks change while they run.
- A chosen zone is still there after a restart, and a start in which nothing was chosen writes nothing to the save disk.
- With `keys de`, the keys for `z` and `y` are swapped, `ö` can be typed in Notes and in a
  terminal, and `cat` echoes it back correctly.
- After changing the zone in Settings and restarting (with spec 05 built), the choice is
  still there.

## Tests

- `tests/services.rs` compares the zone reader with `zdump` for every zone of this computer, and throws nonsense at it. `yearly` joins it there: its two changes give what `offset` says, for every zone from 2028 to 2040. Gaza and Hebron are looked at from 2090 to 2095: until 2086 their files list each Ramadan by itself, which no yearly rule can say.
- `tests/settings.rs`, without QEMU: the file's text with everything odd in it, names of zones good and harmful, the clock with 24 and 12 hours at midnight, noon and before both.
- Zone given to QEMU, the computer's clock at 2026-03-29 00:59:30 UTC, Europe/Lisbon: the taskbar goes from `00:59` to `02:00`; `date`, a Windows and a DOS program say the same.
- A Windows sample prints `localtime`, `gmtime` and `mktime` back for a day in January and one in July, `GetTimeZoneInformation`, and a time through `SystemTimeToFileTime` unchanged. In Lisbon, Dublin, Kolkata, Santiago and Cape Verde.
- With a save disk: the zone is chosen in the file, the clock follows; after a restart it is still there, and a third start saves nothing. The same with `ln -sf` on `/etc/localtime` and no file.
- A job at 03:30 in a zone other than UTC runs then; the zone changes, and it is planned anew.
- A disk made here has no zone of this computer on it. The start from an ISO, before and after: there are five times as many files.
- `the_desktop_can_be_used_with_a_mouse` (stage 4): open Settings from the menu and check one pixel of its title.
- `attack`: `SETTINGS` with arguments 1 and `u64::MAX` (error 22). The settings file as 10 MB of one line, as a pipe, as a folder and as a link to itself; a `zone` of `../../axiom/kernel.elf`, of a folder, and of a link inside `zoneinfo` that leads out;
  a zone file that claims a billion changes; `/etc/localtime` as a folder with a file in it, which must still be there, as a pipe and as 10 MB; as a link to a link, to a file of somebody's own, to nowhere and to itself, and gone: the page at `0x7FFE0000` says what programs find. 200 calls with a mistake give one line in the log.

## Known gaps

- Windows programs that work out summer time from the yearly rule are wrong where a file lists each year by itself: Gaza and Hebron until 2086, and Morocco during Ramadan. What asks AXIOM for a given time is right there too.
- Where a change comes outside the hours 0 to 23, the date in `GetTimeZoneInformation` is this year's. A program that keeps it over New Year is wrong until it asks again.
- For years in which a place had other rules than now, Windows programs get the right date and time, but `tm_isdst` and `%z` go by today's rule: Lisbon from 1992 to 1996, for example. Before 1970 `localtime` answers, where Microsoft's is said to say no; not checked.
- `TZ` isn't heeded by Windows and DOS programs.
- A running program follows another zone within a second, the taskbar and the page at `0x7FFE0000` when the minute changes.

## Open questions

- **Dead keys.** Several layouts type `é` as `´` then `e`. Default: leave out at first and
  put the accented letters most used in each language on the third level where the real
  layout has them; add dead keys as a second pass.
- **A program-visible list of zones for Windows** (the registry's zone names). Default: answer
  the standard name as the zone's abbreviation and nothing more.
- **The zone files are this computer's,** so two builds can differ, and an old computer gives old rules. Default: accept it, as with the libraries; the log of a build says which version. Keeping them in the repository, as the certificates are, is
  the way if that ever hurts.

## Documents to write from

- RFC 8536 (the time zone file format).
- The POSIX description of the `TZ` variable for the rule text.
- Published keyboard layout charts for each layout.
- Microsoft's description of `TIME_ZONE_INFORMATION`.
