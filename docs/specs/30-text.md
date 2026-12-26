# 30. Text at any size, in more alphabets

**Status:** Not built.
**Needs first:** nothing.
**Needed by:** stage 3 of 14 (letters on other keyboards). 07, 33 and 35 look better with it.

This spec owns AXIOM's lettering and its file format. Spec 14 only lists which letters its
keyboards type.

## Why

- **Nearly everything outside ASCII is drawn as `?`.** `Font::glyph` in `gfx.rs` knows codes 32
  to 126 and a few quotes and dashes, and uses index 31, the question mark, for the rest.
  `glyph` in `winrun/gui.rs` does the same. Seen on 2026-12-26: Notes showed the letter it
  couldn't read as `?`, exactly like a real question mark. Accents, Greek, Cyrillic and box
  lines in terminal programs all look like that.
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
no `std` and no kernel imports. The kernel keeps ready-made pictures of ASCII at its four
sizes, so the terminal stays fast; everything else is drawn once and kept.

**Accented letters are put together**, not drawn one by one: `é` is `e` and a mark placed above.

**TrueType is read in userland only.** A font file is a stranger's bytes; `docs/ROADMAP.md`
decision 4 keeps such readers out of the kernel. The desktop and terminal use AXIOM's own.

## Where it goes

| File | Change |
|---|---|
| `system/font/draw.rs` | **new**. Reads the stroke file; draws a letter at a size. `no_std` with `alloc` |
| `system/font/font.rs` | `GLYPHS` grows; `MARKS`, `JOINED`; `write_all` also writes `strokes.bin` |
| `system/font/truetype.rs` | **new**. `cmap`, `glyf`, `loca`, `hmtx`, `head`, `hhea`, `maxp`, `name` |
| `system/kernel/src/gfx.rs` | `Font::glyph` looks in the ready-made pictures, then in a cache |
| `system/kernel/src/term.rs` | Letters that take two cells; box lines drawn to the cell's edges |
| `system/userland/src/text.rs` | **new**. Choosing a font, measuring, drawing, the cache; for `winrun` and the kit |
| `system/userland/src/bin/winrun/gui.rs` | `Tool::Font` holds size, weight, slant, name; all text goes through `text.rs` |
| `tests/font.rs` | **new**. Includes `draw.rs` and `truetype.rs` |

`build.rs` lists `system/font` in its rerun lines already.

## Contracts

### `strokes.bin`

`AXPEN001`; count `u32`; then for each letter, in order of its code: code `u32`, offset `u32`,
length `u16`, advance `u16`. Then strokes: one byte for the kind and signed 16-bit numbers in
hundredths of a unit. Kinds as in `GLYPHS`: M, L, Q, A, O, and J, "the strokes of another
letter", with its code and a shift. J may not lead to another J. A reader finds a letter by
halving, and treats anything out of place as "no such letter".

`GLYPHS` stays text in the source; `font.rs` turns it into this.

### Drawing

`fn draw(strokes, px: f32, weight: f32, slant: bool) -> Glyph { w, h, left, top, advance, dots }`

- The same formula as `render` has now, so that at the four built-in sizes ASCII is
  byte for byte what it is today. A test holds that still.
- Slant leans by 0.2 of the height. Bold adds to the pen's width: `px * 0.045` more.
- Pens are never thinner than 0.9 pixels.

A letter that isn't there is an empty box, 0.6 of the size wide. Never `?`.

### Which letters

| Range | What |
|---|---|
| `U+00A0..U+017F` | Western, Central and Northern European. Includes spec 14's whole list |
| `U+0370..U+03FF` | Greek, without the old forms |
| `U+0400..U+045F`, `U+0490`, `U+0491` | Cyrillic |
| `U+2010..U+2044`, `U+20AC`, `U+2122` | Dashes, quotes, dots, euro, trade mark |
| `U+2190..U+2193`, `U+2200..U+2265` in part | Arrows; common mathematics |
| `U+2500..U+259F` | Box lines and blocks, drawn by rule and not by pen: they must meet at the edges |

### Windows

- `CreateFontW`, `CreateFontIndirectW` and `ExW` keep height, width, weight, slant, underline,
  strike-out, pitch and name. Height above 0 is the line's height, below 0 the letters'. 0 is
  16. The letters' height is `0.8 *` the line's in AXIOM's own lettering.
- `GetTextMetricsW/A`, `GetTextExtentPoint32W/A`, `GetTextExtentExPointW`, `GetCharWidth32W`,
  `GetCharABCWidthsW`, `GetTextFaceW`, `EnumFontFamiliesExW`, `GetOutlineTextMetricsW` answer
  from the font chosen.
- The default font of a new drawing area stays 20 high, so that programs which ask for nothing
  look as they do now.
- `Courier New`, `Consolas`, `Lucida Console` and any name asked for with fixed pitch use the
  fixed-width letters. Every other name uses the ordinary ones, unless a font file has it.
- `AddFontResourceExW` and `AddFontMemResourceEx` load a TrueType file.

### Font files

Looked for in `/usr/share/fonts` and `/home/fonts`, by the family name inside. The reader
checks every offset against the file's length, takes at most 256 points in one curve and 8
levels of joined letters, and answers "no such letter" for anything else. AXIOM ships no font
file. The build doesn't copy this computer's fonts: some may not be passed on.

### In the terminal

`char` widths: 0 for joining marks (dropped), 2 for the wide East Asian ranges in Unicode's
table, else 1. `Term` marks the second cell as taken. Programs that draw whole screens count the
same way, so a different table would shift their text.

## Stages

1. **`strokes.bin` and `draw.rs`; the box.** Nothing else changes on screen.
2. **More letters**, European first, then box lines, Greek, Cyrillic.
3. **Sizes for Windows programs.**
4. **Font files.**

## Done when

- `printf 'Żółć Ελλάδα Привет ┌─┐\n'` in the terminal shows every letter.
- Wine's Notepad shows a chosen font size of 36, and the caret stands where the text ends.
- A letter nobody drew shows a box in the terminal, in Notes and in a Windows program.

## Tests

- `tests/font.rs`: ASCII at the four sizes equals what `render` made before the change (keep a
  checksum); every letter in the table has strokes that stay inside its cell; every letter in
  spec 14's layouts is there; `truetype.rs` on cut and random files never panics.
- Look at a sheet of all letters at 16, 20 and 40 pixels once by eye: the test writes it to
  `target/letters.png`. Say in the commit that you did.
- `the_desktop_can_be_used_with_a_mouse`: `printf` of a full block `█` and one pixel of it.
- No new system calls, so no `attack` steps.

## Open questions

- **How fast is drawing a letter with strokes?** Today it happens at build time. Default: keep
  the last 2000 pictures; measure a screen full of new letters and aim for under 50 ms.
- **Fonts from this computer for tests of `truetype.rs`.** Default: use one that is there, and
  print `SKIPPED` otherwise.

## Documents to write from

- Microsoft's OpenType specification, the table chapters named above.
- The Unicode Standard: chapters on the ranges above, and `EastAsianWidth.txt`.
- Microsoft's pages on `LOGFONTW` and `TEXTMETRICW`.
