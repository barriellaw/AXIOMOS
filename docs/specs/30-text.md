# 30. Text at any size, in more alphabets

**Status:** Stages 1 and 2 built 2026-12-27 (`b81df2f`, `cf1d936`, `d151df3`), stage 3 on 2026-12-29 (`e6ea0e1` and those after it). Stage 4 isn't.
**Needs first:** nothing.
**Needed by:** 46, 58, 59 and what follows from them. 33 and 35 look better with it.

This spec owns AXIOM's lettering and its file format. Spec 14 only lists which letters its
keyboards type.

## Where what was built differs

- `draw.rs` has `place`, `places` and `paint` besides: every picture has a number, so what was drawn is kept in a plain list.
- Programs are told that text is UTF-8 (`LANG=C.UTF-8`), and the disk holds the C library's files for that. Without them
  bash and BusyBox count bytes and print `?`. X programs need `en_US.UTF-8/XLC_LOCALE` then.
- Bullets in the terminal are round now. They were squares, all of one size. Round corners (`╭`) still look like square ones.
- The sheet of letters is `target/letters.ppm`: that format needs no code. Looked at on 2026-12-27, all alphabets.
- A screen full of letters never drawn before took 4.3 ms inside AXIOM.
- Fonts have a file of their own, `winrun/fonts.rs`: what a program hears about them, and the box to choose one. `gui.rs` only draws with them.
- Building the box showed that no dialog of a Windows program could be ended by the program: it hung. That is mended, and typing goes on where it was before the dialog. Enter on a box to tick means OK,
  Space ticks it, arrows go between choices, and Shift with Tab goes back.
- Lines and blocks keep strokes of whole dots, so at chosen sizes they are thinner or thicker than the letters beside them.
- The sheet of sizes is `target/sizes.ppm`. Looked at on 2026-12-29, from 11 to 60.

## Why

- **Nearly everything outside ASCII is drawn as `?`.** `Font::glyph` in `gfx.rs` knows codes 32
  to 126 and a few quotes and dashes, and uses index 31, the question mark, for the rest.
  `glyph` in `winrun/gui.rs` does the same. Seen on 2026-12-26: Notes showed the letter it
  couldn't read as `?`, exactly like a real question mark. Accents, Greek and Cyrillic look
  like that everywhere. Box lines do in Notes and in Windows programs; in the terminal, `blocks` in
  `term.rs` draws the common ones by rule.
- **Adding a letter to `GLYPHS` does nothing.** `render` in `system/font/font.rs` loops over
  `32u8..127`, and the file it writes has 95 places and no list of which letter is where.
- **Windows programs get one size.** `CreateFontW` keeps only whether the weight is 600 or
  more; `LINE` is 20, and `GetTextMetricsW` answers fixed numbers. A program that asks for a
  heading of 32 pixels gets 20, and lays out its window by numbers that aren't true.

## In scope

- One font format for the kernel and all programs, holding any set of letters.
- Letters for Western, Central and Northern Europe, Greek, Cyrillic, box lines, arrows and
  common signs. A visible box for a letter that is missing.
- Any size from 6 to 200 pixels, slanted and bold, for Windows programs and the kit (spec 35).
- TrueType fonts that a program brings or a person adds.

## Out of scope

- Chinese, Japanese and Korean in AXIOM's own lettering: thousands of shapes. They work with a
  font file that has them (stage 4), one box each and no input method.
- Right-to-left and joined scripts (Arabic, Hebrew, Hindi). They need text shaping. Spec 59, which
  also has input methods.
- Colour emoji. PostScript outlines (`CFF `) inside font files. Hinting programs.

## Design

**The pen strokes become the font.** `GLYPHS` already describes letters as strokes in units
where a capital is 10 high. Shipping the strokes and drawing them at the size asked gives every
size from one small file. Shipping more bitmaps was turned down: four sizes of 700 letters is
over 3 MB for each program that includes them, and 32 pixels would still be missing.

**One drawing library, compiled into both sides** with `#[path]`, as `bootinfo.rs` is. It has
no `std` and no kernel imports, and **works in whole numbers only**: the kernel has no floating point, and
its target would do it in slow software. So `font.rs` turns curves and arcs into short lines on the
computer that builds AXIOM, and drawing needs nothing harder than a whole-number square root.

**ASCII at the four built-in sizes keeps its ready-made pictures**, so the terminal stays fast and
nothing a person sees today moves. Everything else is drawn at first use and kept: in the kernel, which has four
sizes, one place for each letter and size, never thrown out. Letters AXIOM doesn't have share one box, so a program
can't make that store grow past the number of letters in the file. Programs can ask for any size, so what they keep has a limit ("Memory").

**Letters with a mark are put together** by `font.rs`, not drawn one by one: `é` is `e` and a mark placed
above. Only 1.3 units are free above a capital in the terminal, and a mark needs about 2.5, so the capital
under a mark is drawn at 0.8 of its height. So are tall small letters (`ĥ`, `ĺ`).

**TrueType is read in userland only.** A font file is a stranger's bytes; `docs/ROADMAP.md`
decision 4 keeps such readers out of the kernel. The desktop and terminal use AXIOM's own.

## Where it goes

| File | Change |
|---|---|
| `system/font/draw.rs` | **new**. Reads the stroke file; draws a letter, box lines and the box; how many cells a letter takes. `no_std` with `alloc` |
| `system/font/font.rs` | `GLYPHS` grows; `MARKS`, `JOINED`; `write_all` also writes `strokes.bin` |
| `system/font/truetype.rs` | **new**. `cmap`, `glyf`, `loca`, `hmtx`, `head`, `hhea`, `maxp`, `name` |
| `system/kernel/src/gfx.rs` | `Font::glyph` looks in the ready-made pictures, then in what was drawn before |
| `system/kernel/src/term.rs` | Letters that take two cells. `blocks` moves to `draw.rs` |
| `system/kernel/src/tty.rs`, `system/userland/src/bin/shell.rs` | Erasing and the cursor count cells, not letters |
| `system/userland/src/text.rs` | **new**. Stage 2: measuring, drawing and keeping letters at the built-in sizes, for `winrun`. Stages 3 and 4: choosing a font, sizes; for the kit too |
| `system/userland/src/bin/winrun/gui.rs` | `Tool::Font` holds size, weight, slant, name; all text goes through `text.rs` |
| `system/userland/src/bin/winrun/fonts.rs` | **new**. What programs ask about fonts, and `ChooseFont` |
| `tests/font.rs` | **new**. Includes `draw.rs`, `gfx.rs`, `term.rs` and later `truetype.rs` |

`build.rs` lists `system/font` in its rerun lines already.

## Contracts

### `strokes.bin`

All numbers little-endian. `AXPEN001`; count `u32`; then for each letter, in order of its code: code `u32`,
offset of its first point from the file's start `u32`, number of points `u16`, advance `u16` (thousandths of a
unit). Then the points, 5 bytes each: a byte, 0 to move the pen there and 1 to draw there, then across and down
as `i16`, in thousandths of a unit. A letter with no points is blank. A reader finds a letter by halving, and
treats anything out of place as "no such letter". Thousandths, because hundredths are off by 4 of 255 at the largest size.

`GLYPHS` stays text in the source; `font.rs` turns it into this.

### Drawing

```
find(data, char) -> Option<Letter>       draw(&Letter, &Face) -> Glyph { advance, dots }
missing(&Face) -> Glyph                  rule(char, w, h) -> Option<Glyph>
cells(char) -> usize
```

- `Face` holds the width and height of the picture, the scale, the pen's width, and whether all letters are
  equally wide; lengths in 1/4096 pixel. The four built-in ones use the numbers `write_all` gives `render`.
- ASCII still comes from `render` at the four built-in sizes; a test holds its bytes still. `draw` stays
  within 3 of 255 of it, with the same advance.
- **Any size.** With `h` for the line's height, in 1/4096 pixel: ordinary letters have the unit `4669 * h / 20` and the pen `5530 * h / 20`, those of
  equal width `4588 * h / 18`, `5530 * h / 18` and a cell of `(h + 1) / 2`. Bold adds `2662 * h / 20` to the pen, which is never thinner than 3686
  (0.9 pixels). At 20 and 18 these are exactly `UI`, `BOLD` and `MONO`.
- **Slanted**: across moves by 0.2 of the way up from the baseline, so the baseline stays where it is. Lines, blocks and the box for a missing letter don't slant.
- A picture may begin before its letter (`Glyph::left`) and end after its advance, or slanted and bold letters would be cut. At a chosen size it is as wide as its
  letter needs. No ink touches its sides: a test holds that for all sizes from 6 to 200.

A letter that isn't there is an empty box, 6 units wide and 10 high; 12 wide if it takes two cells. Never `?`. Bytes that
aren't UTF-8 show one box for each broken sequence. Joining marks show nothing, wherever text is drawn.

**Memory.** In the kernel, what was drawn is kept once per font: 747 places, filled as they are needed. When `mem::tight`, a letter is drawn and
not kept. One size of 200 would take 28 MB, and all sizes 1.5 GB, so in programs all that was drawn shares 8 MB: when they are full, the font that wasn't used for longest goes
whole. Measuring a text draws nothing. The screen that says why AXIOM stopped draws ASCII only, because nothing may ask for memory there.

### Which letters

| Range | What |
|---|---|
| `U+00A0..U+017F`, `U+0218..U+021B`, `U+1E9E` | Western, Central and Northern European, Romanian, the capital `ẞ`. Includes spec 14's whole list |
| `U+037E..U+03CE` in part, `U+03F3` | Greek as it is written today, and `Ϳ` and `ϳ` |
| `U+0400..U+045F`, `U+0490`, `U+0491` | Cyrillic |
| `U+2010..U+2044`, `U+20AC`, `U+2122` | Dashes, quotes, dots, euro, trade mark |
| `U+2190..U+2193`, `U+2200..U+2265` in part | Arrows; common mathematics |
| `ƒ ₧ ⌐ ⌠ ⌡ ⁿ ■ ► ▶ ◄ ◀ ▲ ▼` | What DOS programs and the terminal use besides |
| `U+2500..U+259F` | Box lines and blocks, drawn by rule and not by pen: they must meet at the edges |

### Windows

Stage 3:

- `CreateFontW/A`, `CreateFontIndirectW/A` and `ExW` keep all that was asked, and `GetObjectW/A` give it back: 92 bytes, or 60 with a name of single bytes. At most 31
  letters of the name are read, whether it ends there or not.
- **Height.** Above 0 it is the line's, below 0 that of the letters as Windows counts it (the line without `tmInternalLeading`, not that of a capital): then the line is
  `(5 * height + 2) / 4`. 0 is 20, as for a program that asks for nothing. The line is held to 6 to 200.
- **Width.** 0 is what goes with the height. Anything else scales across only, so that `x` is as wide; held to 1 to twice the line.
- **Drawn besides:** underline `max(1, h / 16)` thick, `h / 12` below the baseline; strike-out as thick, `0.28 h` above it. Turned text is drawn straight: a known gap.
- `Courier`, `Courier New`, `Consolas`, `Lucida Console`, `Fixedsys`, `Terminal` and any name asked for with fixed pitch use the letters of equal width. Every other name uses the ordinary ones,
  until a font file has it (stage 4). Ready-made fonts 10, 11 and 16 are of equal width and 18 high, the others ordinary and 20.
- **What a program hears.** `GetTextMetricsW/A`: ascent `3h / 4`, or `47h / 60` with equal widths, whose letters stand a little lower, descent the rest, average the advance of `x`, maximum the widest advance, no overhang; pitch and family 0x23, or 0x32 with equal
  widths (Windows' bit for "fixed" says the opposite), never TrueType. `GetTextExtentPoint32W/A`, `GetTextExtentPointW/A`, `GetTextExtentExPointW/A` (its places count UTF-16 units, or bytes),
  `GetCharWidth32W/A`, `GetCharWidthW/A` and `GetTextFaceW/A` answer from the font chosen. `EnumFontFamiliesExW/A` and the two older ones list `AXIOM` and `AXIOM Mono`, the names of AXIOM's own lettering:
  never a name such as Arial, which isn't there.
- `GetCharABCWidthsW` and `GetOutlineTextMetricsW` are for TrueType only and answer 0 until stage 4.
- A drawing area and a control keep the font itself, so deleting it changes nothing there. `SelectObject` with a handle that is nothing answers 0 and changes nothing. `SaveDC` and `RestoreDC`
  work, at most 64 deep: a font chosen between them would otherwise stay.
- Text can stand on the baseline or on the line's bottom (`SetTextAlign` with 24 and 8), for sizes that are mixed in one line.
- **Controls** take a font with `WM_SETFONT` (0 is the default) and give its handle back with `WM_GETFONT`. In a text box rows, paging, the slide sideways, what is selected, the caret and the place under
  the mouse go by it.
- **`ChooseFontW/A`** is AXIOM's own box: size in points, bold, slanted, ordinary or of equal width, and a sample; underlined and crossed out when asked for (`CF_EFFECTS`). It goes by
  `CF_INITTOLOGFONTSTRUCT`, `CF_LIMITSIZE` and `CF_FIXEDPITCHONLY`, fills in the `LOGFONT`, `iPointSize` and `nFontType`, and takes no notice of hooks and templates. 36 points are a height of -48, a line of 60.
  Sizes go from 4 to 120, or as far as the program allows. A size left alone keeps the height it came with; width, angles and in-between weights are reset. All of it works without a mouse.
- The font that a dialog names in its template is still ignored: the box and all in it are measured for 8 by 20.
- No lock is held while a program's own function is called, and what a program points at is read before one is taken.

Stage 4: `AddFontResourceExW` and `AddFontMemResourceEx` load a TrueType file.

### Font files

Looked for in `/usr/share/fonts` and `/home/fonts`, by the family name inside. The reader
checks every offset against the file's length, takes at most 256 points in one curve and 8
levels of joined letters, and answers "no such letter" for anything else. AXIOM ships no font
file. The build doesn't copy this computer's fonts: some may not be passed on.

### In the terminal

Built with stage 2. `cells` answers 0 for joining marks and signs nobody sees (`Mn`, `Me`, most of `Cf`, and Korean vowels and ends that join), 2 for
what `EastAsianWidth.txt` calls wide, else 1. Programs that draw whole screens count the same way, so a different table would shift their text: a test
compares it with this computer's `wcwidth`.

- With one cell left in a line, that cell is cleared and the letter goes down whole. Nothing is ever written past the line.
- `Cell::half` marks the second cell. It is no letter, so no program can forge it. Whatever changes one half clears the other: writing over it,
  taking out, putting in, clearing, a narrower window.
- Grounds are drawn before letters, so the second cell's ground doesn't cover the letter. The cursor covers both cells.
- Erasing a letter of n cells sends n times back, n spaces and n times back.
- `walk` in `draw.rs` says where the cursor ends up. The shell's line editing uses it, and a test compares it with `Term`.

## Stages

1. **`strokes.bin` and `draw.rs`; the box.** Nothing changes on screen yet: until stage 2 a box would only replace `?`.
2. **More letters**, European first, then box lines, Greek, Cyrillic; shown by the kernel, the terminal and
   Windows programs at the sizes there are now.
3. **Sizes for Windows programs.**
4. **Font files.**

## Done when

- `printf 'Żółć Ελλάδα Привет ┌─┐\n'` in the terminal shows every letter.
- Wine's Notepad shows a font size of 36 chosen in its menu, and the caret stands where the text ends. Wine's Clock, showing figures, fills its window with them.
- A letter nobody drew shows a box in the terminal, in Notes and in a Windows program.

## Tests

- `tests/font.rs`: the four ready-made files are what they were before the change (keep a checksum); `draw`
  is within 3 of 255 of them; every letter in the table has strokes that stay inside its cell; every letter in
  spec 14's layouts is there; no two letters of one alphabet look the same, but for those that are meant to (`Ð` and `Đ`); cut and random files never panic,
  neither `strokes.bin` nor, later, a TrueType file; two-cell letters in the kernel's own `term.rs`.
- Look at a sheet of all letters at 16, 20 and 40 pixels once by eye: the test writes it to
  `target/letters.ppm`. Say in the commit that you did.
- `letters_of_other_alphabets_are_shown` in `tests/axiom.rs`: the same line in Terminal, Notes and Files,
  letter by letter against what `draw` makes on this computer. A Windows sample that only a test uses.
- Stage 3, in `tests/font.rs`: the faces for 20, 20 bold and 18 of equal width are the ready ones; all sizes, bold, slanted and of equal width: no panic, no ink at the sides, no letter without an advance.
- Stage 3, with a Windows sample that only tests use: what it hears about each font, letter by letter against `draw` on the screen; a text box in large letters, with its caret, a click and Page Down; a font
  deleted while it is used; 2,000 fonts, each drawn with, in little memory; absurd numbers; a listing whose function draws; the box for fonts.
- No new system calls, so no `attack` steps.

## Open questions

- **Old-style X11 text** (`xserver`'s one font, which says it holds ISO 8859-1) still shows `?` above ASCII.
  Default: leave it; it goes into "Known gaps".
- **Fonts from this computer for tests of `truetype.rs`.** Default: use one that is there, and
  print `SKIPPED` otherwise.

## Documents to write from

- Microsoft's OpenType specification, the table chapters named above.
- The Unicode Standard: chapters on the ranges above, and `EastAsianWidth.txt`.
- Microsoft's pages on `LOGFONTW` and `TEXTMETRICW`.
