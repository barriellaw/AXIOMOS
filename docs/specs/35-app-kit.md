# 35. A kit for AXIOM's own apps, and a picture viewer

**Status:** Built 2026-12-30: reading pictures (`e3cbad8`), the viewer (`cffc167`), the kit, and the guide with its app.
**Needs first:** nothing. 30 gives it letters in every size; until then it uses today's.
29's event 9 lets its windows change size.

## Why

- **There is no way to write an app for AXIOM without building buttons first.**
  `docs/EXTENDING.md` says "Prefer a userland program with a window", but
  `system/userland/src/lib.rs` offers only raw calls: make a window, show an array of dots, read
  an event. So every app so far lives in the kernel (`Body` in `desktop.rs`), where one mistake
  stops the whole computer. Spec 14 puts Settings there and gives this as its reason.
- **Pictures can't be opened.** To `exec::identify` a picture is a "Document" with the answer
  "This file isn't a program.", and `Desk::run` then shows a box saying it can't run. Read in the
  code, not tried.

## In scope

- A small library for windows with text, buttons, lists, text boxes and scrolling.
- A picture viewer built with it: PNG, JPEG, GIF (first picture), BMP.
- A way for the desktop to open a kind of file with an app.

## Out of scope

- Themes, animation, laying out by rules beyond rows and columns.
- Moving Notes, Files or Monitor out of the kernel. Worth doing once the kit has proved itself;
  Files and Monitor would then need new calls. Now 104.
- Changing pictures. Video. SVG. WebP, GIFs that move and colour profiles: 110.
- A kit in C or for programs written elsewhere: 80, which begins with ordinary Linux programs.

## Design

**Draw everything again after each event.** An app is a function that is handed a `Ui` and says
what is there: `if ui.button("Open") { .. }`. The kit keeps only what must outlive a frame:
which control has the keys, scroll places, the caret. A tree of control objects with callbacks
was turned down: more code for the same small apps, and harder in Rust.

**Use an existing Rust toolkit?** Turned down for the kit: they expect a graphics card or a
large set of crates. For reading PNG and JPEG a crate would be sound too, but
`system/userland/Cargo.toml` has none today, and both formats are described well enough to
write, with a comparison on this computer as the check.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/kit/mod.rs` | **new**. `run`: the window, waiting, the clipboard. The only file of the kit with system calls |
| `system/userland/src/kit/ui.rs` | **new**. `Ui`: places, controls, who has the keys. `tests/kit.rs` hands it events on this computer |
| `system/userland/src/kit/canvas.rs` | **new**. Drawing: rectangles, rounded ones, lines, text, pictures. The kernel's `gfx.rs` is the pattern; it can't be shared as it is, because it lives on kernel types |
| `system/userland/src/kit/look.rs` | **new**. Colours and sizes, the same as `desktop.rs` uses |
| `system/userland/src/picture/` | **new**. `mod.rs`, `png.rs`, `jpeg.rs`, `gif.rs`, `bmp.rs`, and `show.rs`: how a picture lies in a window, and the dots for that. Imports nothing but `squeeze`, no system calls, no `unsafe` |
| `system/userland/src/squeeze.rs` | From `bin/unpack/`, because PNG needs it too, with a way to unpack from several pieces and hand on what comes out: a PNG can hold twice its picture |
| `system/userland/src/bin/viewer.rs` | **new**. Put at `/axiom/viewer`, not `/programs`: the tests count menu lines |
| `system/kernel/src/exec.rs` | `Family::Picture`, from the first bytes |
| `system/kernel/src/desktop.rs` | `Desk::run` starts `/axiom/viewer` for it; `badge` |
| `docs/EXTENDING.md`, `system/userland/src/bin/to-do.rs` | "A desktop app" gets the kit first, the kernel second. The app it shows is a file that is built |
| `tests/pictures.rs`, `tests/kit.rs` | **new**. Include `picture` and the kit by `#[path]` |
| `build.rs`, `.github/workflows/test.yml` | The viewer on the disk; `imagemagick` and `libjpeg-turbo-progs` for the tests |

## Contracts

### The kit

```rust
pub fn run(title: &str, w: u32, h: u32, mut frame: impl FnMut(&mut Ui)) -> !;
pub fn ring();                                           // from another thread: call the app
impl Ui {
    pub fn row(&mut self, f: impl FnOnce(&mut Ui)); pub fn column(&mut self, f: impl FnOnce(&mut Ui));
    pub fn space(&mut self, px: i32); pub fn fill(&mut self); pub fn margin(&mut self, px: i32);
    pub fn label(&mut self, s: &str); pub fn heading(&mut self, s: &str); pub fn title(&mut self, s: &str);
    pub fn bar(&mut self, part: u64, of: u64);            // how much of something is done
    pub fn button(&mut self, s: &str) -> bool; pub fn check(&mut self, s: &str, on: &mut bool) -> bool;
    pub fn choose(&mut self, s: &str, among: &[&str], at: &mut usize) -> bool;
    pub fn text(&mut self, id: &str, t: &mut String) -> bool;
    pub fn list(&mut self, id: &str, n: usize, at: &mut usize, line: impl Fn(usize) -> String) -> Option<usize>;
    pub fn picture(&mut self, p: &Picture, how: Fit);     // Fit::Whole, or Fit::Seen(&mut Seen): moved by hand
    pub fn key(&mut self, k: Key) -> bool; pub fn again(&self) -> bool;
    pub fn close(&mut self); pub fn wake_in(&mut self, ms: u64); pub fn on_close(&mut self) -> bool;
    pub fn focus(&mut self, id: &str);                    // in an answer: gives the keys to that control
}
```

- `run` waits for events and the bell with `poll` on `WIN_WAIT`. All that waits is heard, 256 events at most, then the window is drawn once.
  Hearing ends sooner when a control is in another place than the person saw it, or is another one: two quick presses of Enter must not answer a question that was never on the screen.
  Nothing is drawn while nothing happens, and a mouse that moves without a button pressed is nothing.
- **The app's function runs up to three times for an event.** It hears it, and only then does a button say yes, with the places
  that the person saw. Then everything is measured, by then with what the event has changed. Then it is drawn. Whatever an app
  does without having been asked to is done several times. One that says something else while it is drawn is measured
  and drawn again, three times at most.
- Things have 10 between them and 16 around them, except beside `space` and `fill`. `fill` shares what is left with lists, text boxes and
  pictures, which grow by themselves. A label goes on in the next line at the window's width.
  A row that is too long takes it from its labels, which end in three dots then: what stands behind a long name can be reached.
- A control is known by its kind and its words, or its `id`; the second with the same words is another one. When the one with the keys is gone,
  what stands in its place has them, so a button that says `Stop` after `Start` keeps them.
- `list` asks only for the lines in view and answers a line that was double-clicked or entered. A text box is one line of 4,096 letters at most, with
  Shift, the mouse, and Ctrl+A, C, X and V. Two clicks choose all of it, also when the mouse moves a little. What the clipboard didn't take isn't cut. `choose` opens a list inside the window, and a click beside it only closes that.
- Tab and Shift+Tab go through controls, Space and Enter press, arrows move in lists. The one
  with the keys has a border in the accent colour. `key` hears what that one has no use for: Enter in a text box, letters beside a button.
  `Key::Char` is what was typed, `Key::Ctrl` goes by the letter on the key, `Key::Place` by the key's number.
- `on_close` is true in the frame after event 5. If the app doesn't call it in that frame, `run`
  ends the program.
- `wake_in` counts once, also in an answer. So a clock says it each time.
- Event 9 (spec 29) changes the size. Without it, sizes are fixed. A picture whose place changes its size keeps how large it is and what is in the middle.
- A window that can't be made: print why and exit 1.

### Pictures

`pub struct Picture { pub w: u32, pub h: u32, pub px: Vec<u32>, pub whole: bool }`, `0xAARRGGBB`.
`pub fn read(b: &[u8], room: usize) -> Result<Picture, String>`; `pub fn size(b: &[u8]) -> Option<(u32, u32)>`, the same size
without reading it, or nothing where `read` says why not; `pub fn kind(b: &[u8]) -> Option<Kind>` from 28 bytes.

**What it may take.** At most 16,384 on a side and 67,108,864 dots (8192 x 8192), checked before any memory is asked
for, and at most 300,000,000 bytes besides the file, the picture itself included. So nothing is unpacked whole, and a
progressive JPEG, whose numbers must be kept to the end, reaches 42 million dots with the usual sampling and 30 million
with all colours. `room` is how much memory there is: asking the kernel says little,
because it refuses only what is more than all there is, gives the rest when it is used, and ends the program when none is left. The viewer takes `MemAvailable` after it
read the file, less 32 MB, and has let go of the old picture by then. Under 2 seconds on this computer. At most 100 scans
of a JPEG are read, and at most 20 million blocks in all of them: 2,000 empty ones fit into a few kilobytes. The packed data of a PNG may
have 500,000 blocks that bring codes of their own, and its pieces are never kept in a list: a file can have ten million.
That many blocks cuts a grainy picture of about 25 million dots or more that was written with zlib's smallest buffers (`memLevel` 1 and 2), which no program we know of does; with the usual 8 it is whole.

**Damage.** What there is, is shown, the rest is `0xFF808080`, and `whole` is false; the viewer says so. With not one
whole line (PNG), group of blocks (JPEG) or dot (GIF, BMP) the picture is damaged. A cut progressive JPEG or interlaced
PNG shows what its rounds gave, coarser where the later ones are missing.

- **PNG:** all colour kinds and depths, interlaced, `PLTE`, `tRNS`. 16 bits become 8 by rounding. A wrong sum in `IHDR`
  or `PLTE`, or a piece nobody knows whose name begins with a capital, is damage. In `IDAT` it is the end of the data.
  Any other piece is passed over, packed or not. The sum at the end of the packed data, a missing `IEND` and data beyond
  the last line don't matter.
- **JPEG:** baseline and progressive, 8 bits, grey and three colours, restarts, and the turn in `Exif` (tag `0x0112` of
  the first list; `size` and `read` both turn). Refused: two or four colours, arithmetic coding, lossless, 12 bits, a
  height that comes later, sampling that isn't a whole ratio. After damage it goes on at the next restart marker.
  Every number is worked out as libjpeg does without options, to the last bit: whole-number transform, and colours
  stored at half the width or height enlarged smoothly (3/4 of the nearer, 1/4 of the farther). Correct readers that
  enlarge in another way differ by up to 97, so "nearly the same" would test nothing.
  JFIF, or Adobe's mark with 1 or 2, means YCbCr, Adobe's 0 or parts called `R`, `G`, `B` mean RGB, anything else YCbCr.
- **GIF:** the first picture, on its screen, which is made larger where that picture lies outside.
  What it doesn't cover is see-through.
- **BMP:** 1, 4, 8, 16, 24, 32 bits, `RLE8`, `RLE4`, either way up; headers of 12, 40, 52, 56, 64, 108 and 124 bytes.
  The fourth byte counts only when a mask names it and it isn't 0 everywhere. Dots passed over have colour 0; what lies behind the end of a cut file is grey.
- A colour number past the end of a palette is black. No palette where one is needed is damage. Colour profiles are ignored.
- Messages: `This picture is damaged.`, `This picture is too big to show here.`,
  `This kind of JPEG picture can't be shown yet.`, `This kind of BMP picture can't be shown yet.` (a JPEG or PNG inside),
  `This isn't a picture AXIOM can show.`, `There isn't enough free memory to show this picture.`

### What a file is

`identify` gives a picture `Family::Picture`, the label `PNG picture`, `JPEG picture`, `GIF picture` or `BMP picture`,
and **always a problem**: `This is a picture, not a program. Double-click it in Files to look at it.` Without one `exec`
would hand it to `/bin/sh`, and in `/programs` it would become a line in the menu. PNG is known by its 8 bytes, JPEG by
`FF D8 FF`, GIF by `GIF87a` or `GIF89a`; BMP by `BM`, one of the header sizes at 14, and one plane (at 22 for size 12,
otherwise at 26), because texts begin with "BM" too, and DOS programs may. All four are asked for before endings are, so
the name doesn't matter. In `desktop.rs` whatever treats `Document` as nothing bad (four places in `redraw`) does so for
`Picture`; the line below the list says `PNG picture, 14 KB. Double-click to look at it.` `Desk::run` looks for `Picture`
before it looks at `problem`. The kernel reads no more of a picture than its first bytes.

### The viewer

`/axiom/viewer PATH`. Words that begin with `--` are kept free (72 needs `--wallpaper`).

- **The window comes first** and says `Opening cat.png...`; for the next pictures its title does, and the old one stays to be seen. A second thread reads and decodes; the first goes on answering
  `WIN_EVENT`. All waiting keys are taken before the next picture is begun, and never more than one is
  decoded at a time: five presses lead to the fifth picture, and a key that is held down shows each in turn. Otherwise people double-click again, a held key makes a queue, and closing brings "isn't answering".
- **Its size** is the first picture's, at least 320 x 240, at most the screen less 40 across and 120 down, and stays when
  another picture comes. The file's first 256 KB say it before there is a window, because one that grows later could reach
  beyond the screen. Where they don't, it is 640 x 480. Programs' windows can't be resized until 29.
- Fits the picture to the window, never above its own size. `+`, `-` and the wheel zoom by 5/4, from fitting up to 32
  times, `0` fits, `1` shows its own size, dragging moves it, Escape closes. `+` (or `=`, the same key without Shift on many keyboards) and `-` go by the letter; `0` and `1` by
  the letter or the key's place, because French keyboards need Shift there. Smaller takes the average of the dots that
  fall together, larger repeats them. When it is dragged only what comes into view is worked out.
- See-through parts show a chequered ground. The title is the name and the size: `cat.png  800 x 600`, with
  `(incomplete)` behind it when not `whole`. A name is shown without control characters and with at most 60 letters.
- **Left and right** go to the next picture in the folder. Names are listed anew at each press and sorted as Files does,
  then by their bytes. Files are opened one after another, without waiting (a pipe waits for ever) and only ordinary
  ones, until the first bytes are a picture's. At either end it stays.
- A file that isn't there: `There is no such file.` One the disk doesn't give: `This file can't be read.`
- **What can't be shown** leaves the window open with the sentence in its middle, and the same goes to the error output as
  `cat.png: This picture is damaged.` The arrow keys go on. It ends with 1 only when it can't make a window or got no name.
- A file is read whole, never mapped, and closed: a picture that is replaced meanwhile isn't mixed with the new one. One
  over 128 MB is refused before it is read.

## Stages

1. **`picture` with its host test.** Then `system/userland` has it, and nothing shows it yet.
2. **The viewer without the kit**, and double-clicking. A person can look at pictures.
3. **The kit**, with the viewer moved onto it.
4. **`docs/EXTENDING.md`**, with an app of 30 lines that a test builds and runs.

## Done when

- Pictures from this computer's own folders of each kind open with a double-click.
- An app with a list, a text box and two buttons takes under 60 lines.

## Tests

- **The same dots.** What `magick` (`convert` in older versions) and `cjpeg` make is read by `picture` and by `magick`, and
  no dot differs, except in what can't be seen: PNG in all kinds and depths, plain and interlaced; JPEG baseline and
  progressive, grey, RGB, restarts, every sampling, every turn, one scan for each colour; GIF; BMP in all depths; sizes
  from 1 x 1 on. `SKIPPED` without the tools.
- **Made by the test itself,** so that the right dots are known without any tool: a GIF whose picture is smaller than its
  screen or outside, BMP with masks, top-down and with runs that skip, palettes that are too short, `tRNS` with 16 bits.
- **Cuts:** what is above the cut is right, below it is grey, and it isn't `whole`. After damage a JPEG goes on at the marker.
- **Changed bytes,** 800 for each of 13 kinds of file, and 400 cuts: no panic, never more than the memory above (counted for each thread, as in
  `tests/xserver.rs`), under 2 seconds each. For a PNG the sums are made right again afterwards, or nothing behind them is
  ever reached.
- **Lies:** too large, 0 on a side, each refused having asked for less than 1 MB; 2,000 scans; a PNG in a million pieces, and one of 4 million blocks with codes of their own.
- `a_picture_opens_with_a_double_click`: a BMP with four colours in its corners, in `/home`, because other tests count
  lines in `/programs`. Each colour is where it belongs. Right shows a damaged PNG's sentence, right again a JPEG; a pipe
  lies between. Escape closes.
- `a_picture_that_memory_is_too_small_for`: 50 million dots in 60 bytes with 256 MB, which would just fit and leave nothing: the sentence, and the next one opens.
- In a window, without QEMU: averages, see-through parts, the middle stays when zooming, and a dragged picture is dot for
  dot what a new one would be, 4,800 times at random.
- `a_picture_is_told_from_a_text`: a text that begins with "BMW" opens in Notes, and a `.com` that begins with `BM` runs.
- `trouble_is_explained_and_stays_contained`: a picture that is typed as a program, and `/axiom/viewer` with a damaged one.
- `tests/kit.rs`, without QEMU: places, each control with keys and mouse, a list of 1,000,000,000 lines that is asked for six, and 18,000 events at random
  in 300 made-up apps, some of which never say the same twice: no panic, and what is drawn is what would be drawn anew. The colours are the desktop's.
- `an_app_made_with_the_kit`: the time, another thread's bell, the clipboard, the question before the end, and rest while nothing happens.
- `the_app_that_the_guide_shows` uses the app of 29 lines with a list, a text box and two buttons, and `the_guide_shows_the_app_that_runs` compares it with the guide, word for word.
- No new system calls, so no `attack` steps.

## Open questions

- **Should Settings (14) wait for the kit?** Default: no; it needs kernel state. If the kit is
  there first, build Settings with it and its call `SETTINGS`.
- **Alt text for people who can't see the screen.** AXIOM has no way to read a screen aloud.
  Default: controls already carry their names, so keep them reachable for later.

## Documents to write from

- PNG (W3C), third edition; RFC 1950 and 1951. ITU-T T.81 (JPEG); the JFIF and Exif documents.
  GIF89a. Microsoft's "Bitmap Storage".
