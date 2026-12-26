# 72. Making it yours

**Status:** Not built.
**Needs first:** 14, 29; 35 for the page. 50 for settings of each person, 56 for apps in a set-up
file.
**Needed by:** none.

## Why

Specs 14 and 29 each leave the same things out: "Wallpaper and colours", "More than one desktop",
"Pointer shapes chosen by programs. Worth a later spec". No spec has shortcuts of one's own. The
wallpaper is drawn by a function with fixed colours (`wallpaper` in `desktop.rs`), and `SetCursor`
in `winrun` does nothing, so an arrow stays an arrow over text and over a window's edge.

For a techie these aren't decoration: they spend the day in windows, and they set up a new computer
from a file. For everyone else, a computer that looks like theirs feels like theirs.

## In scope

- Wallpaper, light and dark, an accent colour.
- Pointer shapes, chosen by programs and by the person's size.
- Several desktops, and windows placed side by side by keys.
- Shortcuts of one's own.
- **The whole set-up as one text file, which can be written, read, kept in git and played back.**

## Out of scope

- Themes by others that change shapes or run code. Animated wallpaper. Widgets.
- Larger text, strong contrast: 58, which wins over everything here.
- Replacing the window manager by a program. AXIOM's desktop is in the kernel, and this spec
  doesn't change that.

## Design

**Few choices, each safe.** Colours are chosen so that text on them can be read; a person can't
make a button vanish.

**Everything is a line in the settings file of 14.** The page writes the same lines a techie types.
So there is one truth, and `setup` can copy it.

**The set-up file says what is wanted, not what to do.** Playing it twice gives the same as once. A
script of commands was turned down: half-way through it leaves something nobody wanted, and nobody
can read what the result will be.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/settings.rs` | From 14. The new lines; a person's own file over the computer's |
| `system/kernel/src/desktop.rs` | `wallpaper` from a picture; colours from one table; desktops; placing; shortcuts |
| `system/kernel/src/gfx.rs` | The pointer from a shape; see-through edges |
| `system/kernel/src/sys.rs` | `0xA020` `POINTER` |
| `system/userland/src/lib.rs` | `POINTER` and names for the shapes |
| `system/userland/src/bin/winrun/gui.rs` | `SetCursor`, `LoadCursorW`, the class's cursor, `WM_SETCURSOR` |
| `system/userland/src/bin/xserver/` | From 07. `CreateCursor`, `CreateGlyphCursor`, a window's cursor |
| `system/userland/src/bin/setup-file.rs` | **new**. `/axiom/setup-file`, found as `setup` in the shell |
| `system/userland/src/wanted.rs` | **new**. Reading a set-up file and working out the differences; tested on the host |
| `system/font/pointers.rs` | **new**. The shapes as pen strokes, like the letters |

## Contracts

### Lines in the settings file

| Line | Values | Default |
|---|---|---|
| `look` | `light`, `dark`, `by-time` (dark from sunset, by the zone's place) | `light` |
| `accent` | `blue`, `green`, `teal`, `purple`, `pink`, `orange`, `red`, `grey` | `blue` |
| `wallpaper` | `axiom`, a colour as `#RRGGBB`, or a path to a picture | `axiom` |
| `pointer-size` | `1` to `4` | `1` |
| `desktops` | `1` to `9` | `1` |
| `key <keys>` | `open <path>`, `run <command>`, one of the desktop's own actions, or `nothing` | below |

- Each accent has one shade for light and one for dark, in one table in `desktop.rs`; text on
  either has a contrast of at least 4.5 to 1. A host test works it out for every pair.
- A wallpaper is read by `/axiom/viewer --wallpaper`, a program, and handed over as dots. **The
  kernel never reads a picture file:** that would put four picture readers where a mistake stops
  everything. Damaged or too large: the usual one, and a notice.
- After 50, `~/.config/axiom/settings` goes over `/etc/axiom/settings` line by line. The sign-in
  screen uses the computer's.
- Programs learn `look` and the accent through the portal's `org.freedesktop.appearance` (51, stage
  4), and Windows programs through `GetSysColor`.

### `POINTER(window, shape, buf, len)` (`0xA020`)

- Shapes: 0 arrow, 1 text, 2 hand, 3 wait, 4 working in the background, 5 cross, 6 move, 7
  left-right, 8 up-down, 9 and 10 the two diagonals, 11 not allowed, 12 help, 13 grab, 14 none, 255
  the program's own: `buf` is `{ w u16, h u16, x u16, y u16, 0xAARRGGBB... }`, at most 64 by 64,
  `x` and `y` inside it.
- Someone else's window: 9. Any other shape, or a size that doesn't fit `len`: 22. The shape counts
  only while the pointer is inside that window.
- `none` lasts until the pointer leaves the window, or the person moves it while the window isn't
  in front. The system's own questions always show the arrow, so a program can't lead a press
  astray.
- `pointer-size` makes every shape larger, a program's own too.

### Desktops and placing

| Keys | Do |
|---|---|
| Windows with Control and left or right | The desktop beside |
| Windows with Control and 1 to 9 | That desktop; it is made if it isn't there |
| Windows with Control, Shift and a number | Take the window along |
| Windows with an arrow (29), pressed again | Half, then a quarter, then two thirds |
| Windows and T | Put all windows of this desktop side by side, without gaps; again to go back |

- With `desktops 1` nothing on the bar shows that there could be more. Alt+Tab goes through the
  present desktop; with `Windows` and Tab through all.
- A program can't learn or choose which desktop it is on. Its window counts as hidden (43 may let
  it rest) but is told nothing.
- Side by side: the last used window has the left half, the others share the right; a new window
  joins. Windows that can't change size float on top.

### Shortcuts

- `key Win+E = open /home`, `key Win+Shift+N = run ~/bin/note`. Keys are named by the letters on
  the person's keyboard (14).
- Free for people: anything with the Windows key that isn't in use. Shown with what they do in
  Settings, and a new one that is taken says by what. **Not free:** Windows and L, holding Escape
  (69), Control+Alt+Delete, and what 58 uses.
- What a shortcut starts belongs to the person, like a line typed in the terminal (51). An app
  can't add one: `~/.config/axiom` is closed to them (51).

### The set-up file

```
# setup made on 2027-03-02 by AXIOM 27.03
[settings]
zone = "Europe/Lisbon"
keys = "pt"
look = "dark"
"key Win+E" = "open /home"
[apps]
want = ["brave", "libreoffice", "thunderbird"]
[services]
on = ["nightly-notes"]
[files]
"~/.config/git/config" = "git/config"
```

- `setup write FILE` puts down everything that differs from a fresh AXIOM. `setup look FILE` says
  what would change, in sentences. `setup do FILE` shows that with every file and where it goes,
  asks once, does it, and says for each line `done`, `was so already` or `couldn't: <why>`. What
  couldn't be done doesn't stop the rest. A second time everything is `was so already`.
- `[files]`: the right side is beside the set-up file. An existing file that differs is asked about
  and kept as `<name>.before-setup`.
- **Never written into it,** and refused when read: passwords, keys, permissions of apps (51 asks
  again), another person's things. **Refused on the left of `[files]`:** `~/.ssh`,
  `~/.config/axiom` (settings and services have their own parts of the file), `~/.local/state`,
  `.apps`, anything outside the person's folder. **Asked about one by one, with the text shown:**
  `run` shortcuts, services, and every file in a place of 51's list "What runs later". A set-up
  file found on the internet still deserves a look, and the page says so.
- Lines it doesn't know: named and left out. It is the person's counterpart to a company's rules
  (61), and where both speak, the company's rule holds and `setup` says so.
- `setup undo` goes back to before the last `do`, from 74's list.

## Stages

1. **Pointer shapes** for AXIOM's own windows, Windows and X11 programs.
2. **`look`, `accent`, `wallpaper`** and their page.
3. **Shortcuts, `pointer-size`.**
4. **Several desktops; side by side.**
5. **`setup`:** settings first, then services, files and, with 56, apps.

## Done when

- A techie works for a week without the mouse, with windows side by side on four desktops.
- A fresh AXIOM is like the old one after `setup do`, and `setup write` on both gives the same file
  but for the date.
- With each accent, light and dark, the pages of 58 still pass its checks.

## Tests

- Host: contrast of all pairs; `wanted.rs` with random set-ups: doing it twice changes nothing the
  second time; undo gives back the first.
- `the_desktop_can_be_used_with_a_mouse`: the pointer over a text box and over an edge, by dots; a
  window on desktop 2 isn't seen on 1.
- `attack`: `POINTER` for another's window, 65 by 65, a hot spot outside, a length that wraps; a
  wallpaper path of `/dev/zero`; a set-up file of 1 GB and one with `../` in `[files]`.

## Open questions

- Move old settings files of other desktops over? Default: no.
- Rounded corners, distances, fonts of one's own? Default: no at first. Write down what the first
  ten techies ask for and add the three commonest.

## Documents to write from

- WCAG 2.2, success criterion 1.4.3 (contrast). Microsoft's pages on `SetCursor` and
  `WM_SETCURSOR`. The X11 core protocol on cursors.
- XDG Desktop Portal, `org.freedesktop.portal.Settings`.
