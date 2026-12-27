# 35. A kit for AXIOM's own apps, and a picture viewer

**Status:** Not built.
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
  Files and Monitor would then need new calls.
- Changing pictures. Video. WebP and SVG.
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
| `system/userland/src/kit/mod.rs` | **new**. `run`, `Ui`, the controls |
| `system/userland/src/kit/canvas.rs` | **new**. Drawing: rectangles, rounded ones, lines, text, pictures. The kernel's `gfx.rs` is the pattern; it can't be shared as it is, because it lives on kernel types |
| `system/userland/src/kit/look.rs` | **new**. Colours and sizes, the same as `desktop.rs` uses |
| `system/userland/src/picture/` | **new**. `mod.rs`, `png.rs`, `jpeg.rs`, `gif.rs`, `bmp.rs`. No system calls |
| `system/userland/src/bin/viewer.rs` | **new**. Put at `/axiom/viewer`, not `/programs`: the tests count menu lines |
| `system/kernel/src/exec.rs` | `Family::Picture`, from the first bytes |
| `system/kernel/src/desktop.rs` | `Desk::run` starts `/axiom/viewer` for it; `badge` |
| `docs/EXTENDING.md` | "A desktop app" gets the kit first, the kernel second |
| `tests/pictures.rs` | **new**. Includes `picture` by `#[path]` |

## Contracts

### The kit

```rust
pub fn run(title: &str, w: u32, h: u32, mut frame: impl FnMut(&mut Ui)) -> !;
impl Ui {
    pub fn row(&mut self, f: impl FnOnce(&mut Ui)); pub fn column(&mut self, f: impl FnOnce(&mut Ui));
    pub fn space(&mut self, px: i32); pub fn fill(&mut self);
    pub fn label(&mut self, s: &str); pub fn heading(&mut self, s: &str);
    pub fn button(&mut self, s: &str) -> bool; pub fn check(&mut self, s: &str, on: &mut bool) -> bool;
    pub fn choose(&mut self, s: &str, among: &[&str], at: &mut usize) -> bool;
    pub fn text(&mut self, id: &str, t: &mut String) -> bool;
    pub fn list(&mut self, id: &str, n: usize, at: &mut usize, line: impl Fn(usize) -> String) -> Option<usize>;
    pub fn picture(&mut self, p: &Picture, how: Fit);
    pub fn key(&mut self, k: Key) -> bool; pub fn close(&mut self); pub fn wake_in(&mut self, ms: u64);
    pub fn on_close(&mut self) -> bool;
}
```

- `run` waits in `WIN_EVENT`; a frame is drawn after an event, a `wake_in`, or when a frame says
  something changed. Nothing is drawn while nothing happens.
- Places are worked out in a first pass without drawing and used in the second, so a row knows
  its children's widths. `fill` shares what is left.
- `list` draws only the lines in view and answers a line that was double-clicked or entered.
- Tab and Shift+Tab go through controls, Space and Enter press, arrows move in lists. The one
  with the keys has a border in the accent colour.
- `on_close` is true in the frame after event 5. If the app doesn't call it in that frame, `run`
  ends the program.
- Event 9 (spec 29) changes the size. Without it, sizes are fixed.
- A window that can't be made: print why and exit 1.

### Pictures

`pub struct Picture { pub w: u32, pub h: u32, pub px: Vec<u32> }`, `0xAARRGGBB`.
`pub fn read(b: &[u8]) -> Result<Picture, String>`; `pub fn size(b: &[u8]) -> Option<(u32, u32)>`.

- At most 16,384 on a side and 64 million dots, checked **before** any memory is asked for.
- PNG: all colour kinds and depths, interlaced, `PLTE`, `tRNS`; sums checked; other pieces
  skipped. The unpacker stops at the size the header promises.
- JPEG: baseline and progressive, 8 bits, grey and colour, all usual samplings, restarts, and
  the turn in `Exif`. Four colours (print) and arithmetic coding are refused.
- GIF: the first picture. BMP: 1, 4, 8, 16, 24, 32 bits, `RLE8`, `RLE4`, either way up.
- A picture that ends too early gives what there is, with the rest grey, if its header is good.
- Messages: `This picture is damaged.`, `This picture is too big to show here.`,
  `This kind of JPEG picture can't be shown yet.`

### The viewer

`/axiom/viewer PATH`. Fits the picture to the window, never above its own size. `+`, `-` and the
wheel zoom, `0` fits, `1` shows its own size, dragging moves it, left and right go to the next
picture in the folder by name, Escape closes. See-through parts show a chequered ground. The
title is the name and the size: `cat.png  800 x 600`.

## Stages

1. **`picture` with its host test.**
2. **The viewer without the kit**, and double-clicking. A person can look at pictures.
3. **The kit**, with the viewer moved onto it.
4. **`docs/EXTENDING.md`**, with an app of 30 lines that a test builds and runs.

## Done when

- Pictures from this computer's own folders of each kind open with a double-click.
- An app with a list, a text box and two buttons takes under 60 lines.

## Tests

- `tests/pictures.rs`: read files made by a tool on this computer (`magick`, `ffmpeg`,
  `python3`, whichever is there; `SKIPPED` otherwise) and compare: PNG, GIF and BMP the same
  dots, JPEG within 3 for each colour. Then each cut at 200 places and with random bytes
  changed: no panic, no more than 300 MB, under 2 seconds each.
- `the_desktop_can_be_used_with_a_mouse`: a red BMP written by a script; open it from Files; look
  for red.
- `trouble_is_explained_and_stays_contained`: a damaged PNG.
- No new system calls, so no `attack` steps.

## Open questions

- **Should Settings (14) wait for the kit?** Default: no; it needs kernel state. If the kit is
  there first, build Settings with it and its call `SETTINGS`.
- **Alt text for people who can't see the screen.** AXIOM has no way to read a screen aloud.
  Default: controls already carry their names, so keep them reachable for later.

## Documents to write from

- PNG (W3C), third edition; RFC 1950 and 1951. ITU-T T.81 (JPEG); the JFIF and Exif documents.
  GIF89a. Microsoft's "Bitmap Storage".
