# 14. Settings: time zone and keyboard layout

**Status:** Stages 1 and 2 built 2026-12-29 (`315990d`, `f1f9a7c`, and the commit after them), and stage 3, UK and German keyboards, the same day (`c6b32c4`, and the commits after it). Stage 4, seven more keyboards and the Settings window, also that day (`4d672e7`, `c5fe01b`, `07b7d52`; what a review found: the commit after it). "Why" says how it was before.
**Needs first:** nothing to work for one session. 05 (files that last) for a choice to be
remembered. Stages 1 and 2 of 30 (text) before stage 3 here: both are built.

## Why

- **The clock was wrong for most people** until stages 1 and 2. `desktop.rs` (line 1119) formatted the taskbar clock as
  `"{:02}:{:02} UTC"`. `docs/STATUS.md`: "The clock shows UTC." `GetTimeZoneInformation` in
  `winrun/kernel.rs` (line 885) filled its answer with zeros. Linux programs found no
  `/etc/localtime`.
- **Only a US keyboard worked** until stage 3. `ps2.rs` had one pair of tables, `PLAIN` and `SHIFT`, and
  `ps2::Key::ch` was a single byte, so no letter outside ASCII could be typed. The key beside
  the left Shift on European keyboards (scan code `0x56`) produced nothing.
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
- Dead keys and compose sequences (press `´` then `e`): 59, stage 4.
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

**Layouts are tables in one file,** `system/keys.rs`, which the kernel and the translators share.

**The Settings window is one of the kernel's own apps** (`docs/EXTENDING.md`, "A desktop
app"). That section prefers userland programs, but AXIOM has no library for a native
userland program to draw controls with (spec 35 describes one), and Settings needs kernel state
anyway.

## Where it goes

| File | Change |
|---|---|
| `system/zone.rs` | The arithmetic of time zones, there since stage 1 of 63. New: `yearly`, the two changes of the rule and both names, for Windows programs. No memory, no imports |
| `system/kernel/src/settings/text.rs` | **new**. The text of the file, the names of zones, and what the clock says. Stage 4: `change` and `places`. Imports nothing from the kernel; tested by `tests/settings.rs` |
| `system/kernel/src/settings.rs` | **new**. Reading and applying the file; the current values and the zone's bytes in a `Global`; the offset in an atomic. Stage 4: `now`, `places` and `choose` for the window |
| `system/kernel/src/save/mod.rs` | Stage 4. `keeps`: whether a change made now outlives turning off |
| `system/kernel/src/main.rs` | `settings::init` after `save::init`, before the first program. Only then the chosen file is there |
| `system/keys.rs` | **new**, stage 3. The layouts, what a key gives, and its number for Windows. No memory, no imports, never panics; tested by `tests/keys.rs`. A `rerun-if-changed` line in `build.rs`. USB keyboards (38) use it too. Stage 4: a fourth sign for each key, the other layouts, their names for a person and for the bar, and which have dead keys. These lists have the length of `NAMES`: one that is too short doesn't build |
| `system/kernel/src/ps2.rs` | Stage 3. `Key::ch` becomes `char`, from `system/keys.rs`; both sides of Shift, Control and Alt |
| `system/kernel/src/tty.rs` | Stage 3. `Tty::input` takes a letter whole or not at all |
| `system/userland/src/bin/xserver/`, `winrun/gui.rs`, `res.rs`, `dosrun/main.rs` | Stage 3. "Keyboard" below |
| `system/kernel/src/desktop.rs` | The clock uses local time, and the minute looks whether the file changed. Stage 3: every user of `Key::ch` takes a `char` (Notes inserts it; the terminal sends its UTF-8 bytes to `Tty::input`; `Body::Program` puts the code point in the event's fourth value, where `k.ch as u32` goes now); the layout beside the clock. Stage 4: `Do::Settings`, `Body::Settings`; an entry in the menu and in `ICONS`/`icon_do`; the menu and the icons fit on small screens |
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
| `keys` | `us`, `uk`, `de`; from stage 4 on also `fr`, `es`, `pt`, `it`, `se` (Swedish and Finnish, which are the same), `dk`, `no` | `us` |
| `clock` | `24` or `12` | `24` |

One setting is one line: the first word is the key, the rest the value. Spaces around both, a CR at the end and empty lines don't count, and a line that begins with `#` is a remark. Of two lines with the same key the last
counts. No file is made until somebody chooses something.

**Rewriting it** (stage 4) changes one value: the line that counts for that key, which is the last one, becomes `key value`. Every other byte stays, also earlier lines with the same key, remarks, line ends from Windows, lines that aren't text and
what nobody knows: 72 has keys of two words. Without such a line one is added at the end, after a line end if the last line has none. What would become larger than 64 KB isn't written: the next start wouldn't read it.

A value that isn't valid changes nothing; for a zone that means that `/etc/localtime` decides, which leads to the one in use. The kernel logs `[axiom] settings: the zone isn't valid`, once for each change of the file, with the key and never the value: the log can be read by
every program. These lines aren't kept over a restart, or a program could push out what matters. `keys` that aren't valid leave the layout in use: `[axiom] settings: the keyboard isn't valid`. Without the line, or the file, it is `us`. The
layout is set only after everything that can fail.

**A zone's name** has at most 64 bytes and matches `[A-Za-z0-9_+-]+(/[A-Za-z0-9_+-]+)*`. That isn't enough: a program can put a link into the folder. So the name is looked up with `fs::resolve`, and what it leads to must still lie
under `/usr/share/zoneinfo/`, be an ordinary file of at most 64 KB and begin with `TZif`.

**Reading.** At most 64 KB of either file, with `read_at` into memory asked for first. A larger settings file isn't used. The zone's bytes stay in memory, so nothing waits for a disk later. A read that fails is never taken
for an empty file: what was in use stays.

**When.** At the start; with `SETTINGS`; and when the minute changes, if the settings file, `/etc/localtime` or what that leads to isn't the same as last time (its number and version). So a person can change the file with Notes, and the clock follows within a
minute.

**Applying** sets the layout, takes the zone, draws the taskbar anew, and points `/etc/localtime` at the zone file and writes the name into `/etc/timezone`, each only if it says something else. Only a link or an ordinary file is replaced there:
a folder with something in it would be lost. Whatever else is there stays, and the log says so.

`src/lib.rs` finds this computer's zone by where `/etc/localtime` leads under `zoneinfo/`, which is what its clock follows; then from `/etc/timezone`; otherwise none. A name that doesn't fit the pattern counts as none.
Of the zone files only those are copied that begin with `TZif`, and `zone.tab`, `zone1970.tab` and `iso3166.tab`. Not `posix/`, `right/` and `posixrules`, which repeat the rest, and never `localtime`, which is the builder's own zone.

**The clock** shows `15:05`, or with `clock 12` `3:05 PM`; after midnight that is `12:05 AM`. If the zone is `UTC`, ` UTC` stands behind it, so that nobody takes it for their own time. `last-start.txt` stays in UTC and says so.

### `SETTINGS` (`0xA00E`)

| First argument | Does | Answer |
|---|---|---|
| 0 | Reads `/etc/axiom/settings` again and applies it | 0, also when a value isn't valid. 5 or 12 when a file can't be read: nothing has changed then |
| 1 | Nothing (stage 3) | The number of the layout in use |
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

**One place says what a key gives,** `system/keys.rs`, for the kernel, `xserver` and `winrun`. `dosrun` gets characters from the kernel. X11 programs look a key up in a table of their server's and never see what the kernel made of it: with two tables, the key labelled Z would
type `z` in Terminal and `y` in `kcalc`.

- A layout has a character for each key by its number (scan code of set 1), plain and with Shift, and a third level, reached by right Alt. No character is `'\0'`. The number pad has the same on all levels; its `/` and Enter are the same on
  every layout. Everything that isn't in the lists below is as on `us`. On `us` the key 0x56 gives `<` and `>`.
- **Every layout reaches all of ASCII,** or somebody could be locked out of repairing it.
- **Shift, Control and Alt are kept for each side by itself.** What they mean is worked out at each key, with the layout then in use: letting go of one doesn't let go of the other, and a change of layout leaves nothing stuck.
- **Right Alt** is Alt on `us`. On a layout with a third level it is never Alt. If the key has a character on the third level, that is text: Control and Alt count as up for it. So a false Control, which some remote desktops send with right Alt, does
  no harm either. A key that has none types nothing. Escape, Backspace, Tab, Enter, Space and the number pad don't heed right Alt, or `| ` typed quickly would lose its space. Left Control and Alt together aren't the third level.
- **A letter's capital** counts here only if it is that letter's one capital and the letter is that capital's one small letter. So `ä` has one, `ß` and `µ` have none.
- **Shift with the third level** gives that letter's capital if it has one, otherwise the same character. `de` 0x0C is the exception: U+1E9E.
- **Caps Lock** does what Shift does where that gives the letter's capital, on the third level too, and undoes Shift there. Digits stay digits, as in X11.
- **Control goes by the letter on the key,** as on every other system: if the plain character is a letter from a to z, that letter's control character, with Shift or without. Otherwise, if the character for the present level is `@` to `_`, that one's.
  Otherwise the same question about what the key is on `us`, unless that is a letter: on `fr` the comma is where `us` has M, and Control with it may not be Enter. Otherwise the character itself. So undo is on the key labelled Z on `de` too, and Control with `ü`, `#` and `+` gives 27, 28 and 29 there, as Windows does.
- **Dead keys** type their sign at once until 59 builds them: `^`, `´`, `¨`, `~` and the backtick, wherever a chart has them as dead.

`uk`, plain, Shift, third level:

| Key | | Key | | Key | |
|---|---|---|---|---|---|
| 0x03 | `2` `"` | 0x04 | `3` `£` | 0x05 | `4` `$` `€` |
| 0x28 | `'` `@` | 0x29 | backtick `¬` `¦` | 0x2B | `#` `~` |
| 0x56 | `\` `\|` | 0x12, 0x16, 0x17, 0x18, 0x1E | third: `é` `ú` `í` `ó` `á` | | |

`de`:

| Key | | Key | | Key | |
|---|---|---|---|---|---|
| 0x02 | `1` `!` | 0x03 | `2` `"` `²` | 0x04 | `3` `§` `³` |
| 0x05 | `4` `$` | 0x06 | `5` `%` | 0x07 | `6` `&` |
| 0x08 | `7` `/` `{` | 0x09 | `8` `(` `[` | 0x0A | `9` `)` `]` |
| 0x0B | `0` `=` `}` | 0x0C | `ß` `?` `\` | 0x0D | `´` backtick |
| 0x10 | `q` `Q` `@` | 0x12 | `e` `E` `€` | 0x15 | `z` `Z` |
| 0x1A | `ü` `Ü` | 0x1B | `+` `*` `~` | 0x27 | `ö` `Ö` |
| 0x28 | `ä` `Ä` | 0x29 | `^` `°` | 0x2B | `#` `'` |
| 0x2C | `y` `Y` | 0x32 | `m` `M` `µ` | 0x33 | `,` `;` |
| 0x34 | `.` `:` | 0x35 | `-` `_` | 0x53 | `,` |
| 0x56 | `<` `>` `\|` | | | | |

The layouts of stage 4, only where they differ from `us`: the key's number, then plain, Shift, third level, and that with Shift. A dot is nothing.

```
fr  02 &1  03 é2~~  04 "3##  05 '4{{  06 (5[[  07 -6||  08 è7``  09 _8\\  0a ç9^^  0b à0@@  0c )°]]  0d =+}}  10 aA  11 zZ  12 eE€€  1a ^¨  1b $£¤¤  1e qQ  27 mM  28 ù%  29 ².  2b *µ  2c wW  32 ,?  33 ;.  34 :/  35 !§
es  02 1!||  03 2"@@  04 3·##  05 4$~~  06 5%€€  07 6&¬¬  08 7/  09 8(  0a 9)  0b 0=  0c '?  0d ¡¿  12 eE€€  1a `^[[  1b +*]]  27 ñÑ  28 ´¨{{  29 ºª\\  2b çÇ}}  33 ,;  34 .:  35 -_
pt  03 2"@@  04 3#££  05 4$§§  06 5%€€  07 6&  08 7/{{  09 8([[  0a 9)]]  0b 0=}}  0c '?  0d «»  12 eE€€  1a +*¨¨  1b ´`]]  27 çÇ  28 ºª  29 \|  2b ~^  33 ,;  34 .:  35 -_
it  03 2"  04 3£  06 5%€€  07 6&  08 7/  09 8(  0a 9)  0b 0=  0c '?``  0d ì^~~  12 eE€€  1a èé[{  1b +*]}  27 òç@@  28 à°##  29 \|  2b ù§  33 ,;  34 .:  35 -_
se  03 2"@@  04 3#££  05 4¤$$  06 5%€€  07 6&  08 7/{{  09 8([[  0a 9)]]  0b 0=}}  0c +?\\  0d ´`  12 eE€€  1a åÅ  1b ¨^~~  27 öÖ  28 äÄ  29 §½  2b '*  32 mMµµ  33 ,;  34 .:  35 -_  53 ,,  56 <>||
dk  03 2"@@  04 3#££  05 4¤$$  06 5%€€  07 6&  08 7/{{  09 8([[  0a 9)]]  0b 0=}}  0c +?  0d ´`||  12 eE€€  1a åÅ  1b ¨^~~  27 æÆ  28 øØ  29 ½§  2b '*  32 mMµµ  33 ,;  34 .:  35 -_  53 ,,  56 <>\\
no  03 2"@@  04 3#££  05 4¤$$  06 5%€€  07 6&  08 7/{{  09 8([[  0a 9)]]  0b 0=}}  0c +?  0d \`´´  12 eE€€  1a åÅ  1b ¨^~~  27 øØ  28 æÆ  29 |§  2b '*  32 mMµµ  33 ,;  34 .:  35 -_  53 ,,
```

They are Microsoft's, read from the files at kbdlayout.info (KBDFR, SP, PO, IT, SW, DA, NO; KBDFI has the same as KBDSW). One thing isn't: Microsoft's `it` has neither `~` nor a backtick, which would break the rule about ASCII. They are where X11 has them,
on the third level of 0x0D and 0x0C. `it` is also the only one with a fourth sign of its own, `{` and `}`. One `nordic` for all is impossible: the three have `ö`, `ø` and `æ` on the same key, and `\` and `|` elsewhere.

**The event for a program's window** (kinds 1 and 6): third value the key's number, fourth the character's code point, fifth 1 Shift, 2 Control, 4 Alt, 8 right Alt as third level, 16 Caps Lock is on; sixth the layout's number: 0 `us`, 1 `uk`, 2 `de`, 3 `fr`, 4 `es`, 5 `pt`, 6 `it`, 7 `se`, 8 `dk`, 9 `no`.

**A terminal** gets the character as UTF-8. `Tty::input` takes a letter whole or not at all when the line is full.

**X11** (07): four signs for each key, plain, Shift, third, Shift and third; the last two are empty where a key has no third level. X11's rules then take the first two, so there such a key types its plain sign with right Alt. Up to U+00FF the keysym is the code, for `€` it is 0x20AC, for others 0x01000000 and the code; the German pad's comma is `KP_Separator`. On a layout with a third level key 108 is
`Mode_switch`, alone on Mod5: the libraries of GTK and Qt look for that when there is no XKEYBOARD. With it, since stage 2 of 46, they get `ISO_Level3_Shift`. On `us` it stays `Alt_R` on Mod1. `xserver` asks `SETTINGS` for the layout when it starts. When an event says another one, every client gets
`MappingNotify`, for the keys and the modifiers, before that key.

**Windows**: `WM_CHAR` has the character. The numbers of keys (`VK_`) come from the key and the layout, never from the character, and what was sent when a key went down is sent when it comes up. Right Alt as third level is
`VK_CONTROL` and `VK_MENU`, as Windows does it; programs know by both that `@` is no Control+Q. What is let go of while a menu is open is told when it closes, and a key that came up without a word, because the layout changed or there were too many events, is told before the next one. Numbers of the sign keys that differ from `us`:
`uk` 0x28 C0, 0x29 DF, 0x2B DE, 0x56 DC; `de` 0x0C DB, 0x0D DD, 0x1A BA, 0x1B BB, 0x27 C0, 0x28 DE, 0x29 DC, 0x2B BF, 0x35 BD, 0x56 E2; `es` and `it` the same as `de`; `pt` too, but 0x1A BB and 0x1B BA; `se`, `dk` and `no` too, but 0x0C BB, 0x0D DB, 0x1A DD and 0x1B BA;
`fr` 0x0C DB, 0x1A DD, 0x1B BA, 0x28 C0, 0x29 DE, 0x32 BC, 0x33 BE, 0x34 BF, 0x35 DF, and M, which is on 0x27, has its letter's number like every other.

**DOS** programs get the character in code page 437, in a window and in a terminal. One that isn't there, such as `€`, types nothing. That is for what is typed: input from a file or a pipe is bytes, and those from 0x80 up are handed on as they are, as on a PC. What a DOS program printed into a file is UTF-8, so it reads that back wrong.

**Notes, Files and the box for a name** take every character that isn't a control character.

**The taskbar** shows the layout's name in capitals beside the clock, `UK` or `DE`, and nothing on `us`. Nothing else tells a person that a program has changed it.

After a crash and in the loader keys go by their number alone. The layout counts in a safe start too: it is only a table, and without it somebody couldn't type the repair.

### Glyphs

Spec 30 owns the lettering. Adding to `GLYPHS` alone changes nothing on screen: `render` in
`system/font/font.rs` and `Font::glyph` in `gfx.rs` handle only codes 32 to 126. Its set must hold
every character that appears in a layout table (`tests/font.rs` looks), at least:
`£ € § ° ´ ¨ ß ä ö ü Ä Ö Ü é è ê ë á à â ã å í ì î ï ó ò ô õ ú ù û ñ ç Ç Ñ Å Æ Ø æ ø ¡ ¿ « »`.
A character with no glyph draws as an empty box.

### The Settings window

One `Body::Settings`, 480 by 370, so that it fits on the smallest screen of a safe start (640 by 480), and that can't be made larger. Opening it again brings the one there is to the front. Three rows, `Time zone`, `Clock` and `Keyboard`, each a label and the value **in use**, asked of the kernel each time and not of the file: a mistake in the file changes nothing, and the
window may not say otherwise. Below them the local time in large letters, so the choice can be seen to have worked. It is drawn anew after every `apply` and when the minute changes. 63 and 72 add pages of their own later.

- **A click on a row opens its list in the same window,** with a button `Back` above it. The value in use is marked when the list opens, and a list begins at its top, or as far down as it takes to see that line: never where the one before was scrolled to. A thin bar at the right shows how much more there is. One click chooses; the choice applies at once, is written to the file, and the three rows are there again.
  Clicks within 450 ms after the page has changed do nothing, or whoever clicks twice or three times on a row would choose the line that lies under the pointer.
- **Keys:** up, down, Page Up and Page Down move the mark, Enter does what a click on it does, Escape and Backspace go one step back, and close nothing. A letter goes to the next line that begins with it, and from the last of them to the first: `America` has more than 140 places. The wheel moves the mark, as in Files.
- **Time zone:** first the region, then the place. `UTC` is a line among the regions and is chosen at once. The list is `zone.tab`, with a country from `iso3166.tab` beside each place: `Oslo`, `Norway`. `zone1970.tab` won't do: it has one name for all places with the same time since 1970, so Oslo, Stockholm,
  Copenhagen and Amsterdam aren't in it. A place is shown with spaces for `_`, and written as it is called in the file. Both are sorted.
- **Clock:** `24 hours, like 15:05` and `12 hours, like 3:05 PM`. **Keyboard:** `US`, `UK`, `German`, `French`, `Spanish`, `Portuguese`, `Italian`, `Swedish and Finnish`, `Danish`, `Norwegian`.
- Somebody's own zone in `/etc/localtime`, which has no name, is shown as `your own file`. That, or a zone in use that isn't in `zone.tab`, such as `US/Eastern`, is the first line among the regions and is marked; choosing it goes back and changes nothing. Whoever picks another zone gives up a file of their own in `/etc/localtime`: a link takes its place. On a layout with dead keys a line below the time says what is missing: `Letters that take two keys, like ê, can't be typed yet.`

**The tables may be anybody's.** `places` in `settings/text.rs` takes at most 1,000 lines that have a country's two letters and a name that `named` allows, with a region before the first `/`; it leaves the others out. A country without a name shows its two letters. The names are read when the list is opened, with the limits of "Reading" above,
and let go when it closes. If there is none: `The list of places can't be read.`

**Choosing** reads the settings file anew, changes the one line ("Rewriting it"), and then does the same as `SETTINGS 0`. A zone is looked up first, and one that isn't there writes nothing. It writes nothing either when the file says so already. A file is made only if there is none; `/etc/axiom` is made too if it is gone.
A link is followed, as Notes does: what it leads to is changed, and it stays a link. Where the file can't be read or is a folder, a pipe or larger than 64 KB, or memory is short, nothing is written and nothing changes, and the reason stands in red under the time until the next key or click: `/etc/axiom/settings is no ordinary file, so nothing was changed.`,
`The settings file is too large, so nothing was changed.`, otherwise what `explain` says. A link that leads nowhere counts as no ordinary file: a new one would take its place.
If the line is written and then something can't be read that the settings need, the window says that: `This is in the settings file now, but not all of it could be read. AXIOM tries again every minute.`

If `/etc/localtime` is a folder or a pipe, the clock follows the choice and programs can't: `Programs keep their old time: /etc/localtime is no file.`

The choice is carried out by `tick`, never while the desktop's windows are borrowed: `apply` asks for the desktop itself. Opening the window, the list of places and the new text of the file each ask `mem::tight` first.

When there is no save disk, or it is full or can't be written any more (`save::keeps`), show at the bottom:
`These choices last until AXIOM is turned off.`

**The menu** has Settings between Monitor and About AXIOM. It lists programs only as far as the screen has room, 18 lines with everything at most: on 640 by 480, which a safe start may have, its first line lay above the screen. Settings is the sixth **icon**; icons that don't fit above the bar go into a second column.
It works in a safe start too: that needs no driver.

## Stages

1. **The file, the call, the zone files on the disk, the taskbar clock,** and `/etc/localtime`, which Linux programs read.
2. **Windows and DOS programs and services use local time.** The time page, "Windows programs" and "Services" above.
3. **Keyboard: `char` keys, `uk` and `de`** (the letters come from spec 30).
4. **The Settings window, and the remaining layouts.**

## Done when

- In a window the taskbar shows this computer's local time with no setting made. From an ISO it shows UTC and says so.
- `date` (BusyBox), a Windows and a DOS program that print local time agree with the taskbar, also after clocks change while they run.
- A chosen zone is still there after a restart, and a start in which nothing was chosen writes nothing to the save disk.
- With `keys de`, the keys for `z` and `y` are swapped, `ö` and `@` can be typed in Notes, a terminal, a Windows, an X11 and a DOS program, `cat` echoes them back correctly, and undo is Control and the key labelled Z.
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
- `tests/keys.rs`, without QEMU: every character of ASCII and every control character can be typed on each layout; `us` is what it was; the rules above one by one; all numbers with all modifiers never panic; plain and shifted compared with X11's own
  tables (`ckbcomp` or `xkbcli`) where this computer has them.
- `tests/xserver.rs`: the table, the modifiers and the state for `us` and `de`; `MappingNotify` once, before the first key after a change; Caps Lock.
- With `keys de` and QEMU's keys: `z`, `ö`, `@`, `|` in Terminal, in Notes with undo, in a file's name in the box; in `kcalc`, `yad` and a Windows text box, where right Alt and Q runs no command; in a DOS program. Control let go before the letter, right Alt
  before Q, one of two Alts, and a false Control: nothing stays down.
- `tests/settings.rs` (stage 4): rewriting, with everything odd in the file: all other bytes are the same, `read` finds the new value, and a second time changes nothing. `places`: this computer's tables give every line of theirs, sorted, with a country; nonsense, 100,000 lines and lines without tabs do no harm.
- `tests/keys.rs` (stage 4): Control with a key gives Enter, Tab, Backspace or Escape only where the key has that letter or sign.
- With the mouse and a save disk (stage 4): Settings from the menu, by the words in it (`shows`), not by a pixel; the zone, the clock and the keyboard are chosen, the bar and the time in the window follow, a remark and a key of two words are still in the file, and after a restart all three still count. Opening it and going back writes nothing. With keys alone the same. Without a save disk it says so. A folder in the
  file's place is still there with what is in it, and so are 10 MB, and the window says why. A letter typed in Terminal afterwards comes from the chosen layout. A safe start at 640 by 480 shows the whole menu.
- `attack`: `SETTINGS` with arguments 2 and `u64::MAX` (error 22). `keys` with 60 KB, with bytes that aren't text, `../de` and `nordic`: the layout stays. The settings file as 10 MB of one line, as a pipe, as a folder and as a link to itself; a `zone` of `../../axiom/kernel.elf`, of a folder, and of a link inside `zoneinfo` that leads out;
  a zone file that claims a billion changes; `/etc/localtime` as a folder with a file in it, which must still be there, as a pipe and as 10 MB; as a link to a link, to a file of somebody's own, to nowhere and to itself, and gone: the page at `0x7FFE0000` says what programs find. 200 calls with a mistake give one line in the log.

## Known gaps

- Windows programs that work out summer time from the yearly rule are wrong where a file lists each year by itself: Gaza and Hebron until 2086, and Morocco during Ramadan. What asks AXIOM for a given time is right there too.
- Where a change comes outside the hours 0 to 23, the date in `GetTimeZoneInformation` is this year's. A program that keeps it over New Year is wrong until it asks again.
- For years in which a place had other rules than now, Windows programs get the right date and time, but `tm_isdst` and `%z` go by today's rule: Lisbon from 1992 to 1996, for example. Before 1970 `localtime` answers, where Microsoft's is said to say no; not checked.
- Any program can change the layout through the file, as with the zone, and so make a password come out wrong. 50 and 51 end that. The bar shows it.
- Letters that need a dead key come with 59: on `de` no `é`, on `pt` no `ã`, on `fr` no `ê`. On `fr` Caps Lock doesn't give digits, as it does on Windows, and Control with the key 0x1A is 30, not 27. `ø`, `ã`, `õ` and `¤` aren't in code page 437, so DOS programs get nothing for them.
- Num Lock does nothing. Windows programs in a terminal that read single keys get letters outside ASCII as two (`ReadConsoleInputW`, `_getch`), and `MapVirtualKey`, `ToUnicode`, `VkKeyScan` and `GetKeyboardLayout` aren't there. `setxkbmap` and
  `xmodmap` change nothing. DOS programs that read the keyboard's port themselves see a US one, as on a PC without `KEYB`.
- A shortcut of a Qt program on a sign of the third level doesn't work: `²` or `[` in `kcalc`. It was put down to `Mode_switch`. With `ISO_Level3_Shift` (46, stage 2) `²` still does nothing, also not from the key `²` on `fr`, which needs no third level: the cause isn't known. As text those signs arrive in Qt, GTK 3 and GTK 4.
- Every Windows program gets a letter's number in Unicode with `WM_CHAR`, also one that asked for the old kind (`RegisterClassA`), which expects code page 1252: right for `ö` and `£`, wrong for `€`.
- A DOS program that reads a pipe gets the bytes of an arrow key (`ESC [ A`) as that key and 0x7F as Backspace when they are there early, and as they are when they come late or from a file.
- `TZ` isn't heeded by Windows and DOS programs.
- In the Settings window a list is scrolled with the wheel or keys only: its bar can't be dragged. A file of one's own in `/etc/localtime` isn't kept beside when another zone is chosen.
- On `fr` and `it`, Caps Lock leaves `é`, `è`, `à`, `ç`, `ù` and `ò` small, as on Windows. So do Qt programs and the ArtCraft launcher since stage 2 of 46. GTK 3 and GTK 4 make `É` and `Ù` of them all the same.
- A running program follows another zone within a second, the taskbar and the page at `0x7FFE0000` when the minute changes.

## Open questions

- **A program-visible list of zones for Windows** (the registry's zone names). Default: answer
  the standard name as the zone's abbreviation and nothing more.
- **The zone files are this computer's,** so two builds can differ, and an old computer gives old rules. Default: accept it, as with the libraries; the log of a build says which version. Keeping them in the repository, as the certificates are, is
  the way if that ever hurts.

## Documents to write from

- RFC 8536 (the time zone file format).
- The POSIX description of the `TZ` variable for the rule text.
- Published keyboard layout charts for each layout: Microsoft's (KBDUK, KBDGR, KBDFR, KBDSP, KBDPO, KBDIT, KBDSW, KBDDA, KBDNO), which is what is printed on the keys. X11's `gb` and `de` have the same without and with Shift.
- Microsoft's description of `TIME_ZONE_INFORMATION`.
