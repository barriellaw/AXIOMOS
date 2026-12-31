# 30. Text at any size, in more alphabets

**Status:** Built 2026-12-29: letters and sizes (`b81df2f`, `cf1d936`, `d151df3`, 2026-12-27), sizes for Windows programs (`e6ea0e1`), font files.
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
- The reader of font files differs from FreeType, both without hinting, by at most 17 of 255 anywhere from 9 to 160 dots; the test allows 20.
- The worst letter that is allowed takes less than 25 ms, one that asks for more ends at once. 300 fonts in `/usr/share/fonts` are looked through in less than half a second inside AXIOM.
- What only a font file can answer is in `winrun/outlines.rs`. `ExtTextOut` is there too.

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

- Chinese, Japanese and Korean in AXIOM's own lettering: thousands of shapes. Windows programs show them with a
  TrueType file that has them (stage 4), such as WenQuanYi or IPA. The Noto fonts for them have PostScript outlines and don't work: 109.
- Right-to-left and joined scripts (Arabic, Hebrew, Hindi). They need text shaping. Spec 59, which
  also has input methods.
- Colour emoji. PostScript outlines (`CFF `) inside font files. Hinting programs, small ready-made pictures and variable shapes in them: of such a font the standard shape is shown. Now 109, but for hinting. Kerning: 59.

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

**TrueType is read in userland only.** A font file is a stranger's bytes, and a mistake in its reader must end one program, not AXIOM.
The desktop, the terminal, and in Windows programs menus and AXIOM's own boxes use AXIOM's letters, whatever files there are.

## Where it goes

| File | Change |
|---|---|
| `system/font/draw.rs` | **new**. Reads the stroke file; draws a letter, box lines and the box; how many cells a letter takes. `no_std` with `alloc` |
| `system/font/font.rs` | `GLYPHS` grows; `MARKS`, `JOINED`; `write_all` also writes `strokes.bin` |
| `system/font/truetype.rs` | **new**. Reads `cmap`, `glyf`, `loca`, `hmtx`, `head`, `hhea`, `maxp`, `name`, `OS/2`, `post`; turns a letter's outline into dots. Imports nothing but `alloc`; whole numbers only |
| `system/userland/src/typefaces.rs` | **new**. Finds, reads and keeps font files, within limits; which file goes with a name. For the kit too |
| `system/kernel/src/gfx.rs` | `Font::glyph` looks in the ready-made pictures, then in what was drawn before |
| `system/kernel/src/term.rs` | Letters that take two cells. `blocks` moves to `draw.rs` |
| `system/kernel/src/tty.rs`, `system/userland/src/bin/shell.rs` | Erasing and the cursor count cells, not letters |
| `system/userland/src/text.rs` | **new**. Stage 2: measuring, drawing and keeping letters at the built-in sizes, for `winrun`. Stages 3 and 4: choosing a font, sizes; for the kit too |
| `system/userland/src/bin/winrun/gui.rs` | `Tool::Font` holds size, weight, slant, name; all text goes through `text.rs` |
| `system/userland/src/bin/winrun/fonts.rs` | **new**. What programs ask about fonts, and `ChooseFont` |
| `system/userland/src/bin/winrun/outlines.rs` | **new**. What only a font file has an answer to: adding and removing, numbers of letters, outlines |
| `system/kernel/src/exec.rs` | `identify` says what a font file is and where it belongs |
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

Stage 4:

- **Adding.** `AddFontResourceW/A`, `AddFontResourceExW/A` and `AddFontMemResourceEx` answer how many fonts the file has, or 0. Adding a file twice counts, and it goes with the second
  `RemoveFontResource…`, which wants the same path and flags. What comes from memory is copied, and is removed by its handle, which isn't one of `DeleteObject`'s. A name with `|` in it (two files for one PostScript font) is refused.
  **Only the program that adds a font sees it,** also where Windows would show it to all. Fonts from memory and those added with 0x20 aren't listed.
- **Removed while it is used:** areas, controls and fonts already made keep it. New ones don't find it.
- **Which file.** AXIOM's two names are never a file's. Then come the program's own files, `/home/fonts`, `/usr/share/fonts`. A name counts without capitals, by its first 31 units: the family's in any language, then the full name.
  A leading `@` (letters for upright columns) is left out. A path is kept whole, so that it means the same file after the program went to another folder. Within a family first the right slant, then the nearest weight; at the same distance the first by path. A name that no file has goes by stage 3.
- **Bold and slanted** are made when the family has neither: bold (asked for 600 or more, and the file has less) is `max(1, letters / 24)` dots wider to the right, slanted leans by 0.2. The advance stays.
- **Height.** `A` and `D` are `usWinAscent` and `usWinDescent`; if both are 0, those of `hhea`; if they are too, 3/4 and 1/4. Below 0 the letters are `-height` high and the line is `(A + D) * letters / unitsPerEm`, rounded; above 0 the largest letters whose line isn't higher. 0 is a line of 20.
  Letters are held to 1 to 200, the line to 1 to 600, one by the other. Width: across it is scaled so that `xAvgCharWidth` (without one, the advance of `x`) is as wide.
- **What a program hears.** `GetTextMetrics`: ascent `A`, descent the rest, internal leading the line without the letters, external leading what `hhea` leaves over, average and widest advance, first and last letter of `OS/2`; weight and slant as drawn; pitch and family 0x27, or 0x36 when all are equally wide.
  `GetTextFace` gives the family's name. `GetCharABCWidthsW/A`: what is free before the ink, the ink (at least 1), and the rest, which make the advance. `GetOutlineTextMetricsW/A`: 232 bytes and the four names, whose places count from the start; with too little room for all, what fits, and no places of names: many programs ask for the 232 bytes alone.
  `GetGlyphOutlineW/A`: measures, one bit, and 5, 17 or 65 greys, in rows of whole four bytes, by letter or by number, never turned. Outlines themselves: -1. `GetGlyphIndicesW/A`, `GetFontData`, `GetFontUnicodeRanges` answer from the file; `GetKerningPairsW/A`: none.
  With AXIOM's own letters all of these say no, as Windows does for a font that isn't TrueType, but for `GetGlyphIndices` and `GetFontUnicodeRanges`: there a letter's number is what it is in UTF-16.
  A letter of two units has no number, as in Windows.
- **`ExtTextOutW/A`** draws by numbers of letters (0x10), puts each letter where the program's distances say, and draws nothing outside of the rectangle with 4, for every font. A distance counts for one unit; grounds and alignment go by their sum.
- **Letters the file lacks** are AXIOM's own, as high (160 at most), as much wider when a width was asked for, on the same baseline; also in what `GetCharABCWidths` and `GetGlyphOutline` say; then the box. No letter number 0. `text.rs` decides that in one place, for drawing and measuring.
- **Listing:** without a name each family once, with one each of its fonts; kind 4 for files. With the alphabets the file says it has; when a program asks for one alphabet, only those that have it.
- **`ChooseFont`** has a third choice beside ordinary and equally wide letters when there are files: a family's name, with buttons for the one before and the one after. The family that came in is chosen, and is what goes back. When a program wants letters of equal width only, only such families are there.
- Fonts are looked for before a lock on the state is taken. Order: the state, then `typefaces.rs`, then what was drawn. Files are read with none of them held.

### Font files

**Finding them.** `/home/fonts` and `/usr/share/fonts`, 4 folders deep, 4,096 entries and 1,024 files each, in the order of their paths. Endings `.ttf`, `.ttc`, `.otf` in any capitals; what the file is, its first bytes say. Names that begin
with a dot aren't looked at, a link to a file is followed, one to a folder isn't. A program looks once, when it first asks for a name that isn't AXIOM's own, for a list, or for the box: then only names and measures are read (64 KB of `name` at most).
What is added later is there for programs started later. A file that can't be used is left out; `AXIOM_TRACE=1` says which and why.

**Reading them.** Never mapped, because a mapped file can change after it was checked. Opened without waiting, only ordinary files, 32 MB at most; 64 MB and 256 fonts in one program, beyond which a name counts as one that no file has.
The file is read when a font is made with it, looked at anew, and given back when nothing uses it; the last four stay.

**What is believed.** `00 01 00 00`, `true`, or `ttcf` with at most 64 fonts. At most 128 tables. All eight but `OS/2` and `post` are needed. `unitsPerEm` from 16 to 16384. `cmap`: (3,10), (0,4), (0,6) in format 12, then (3,1), (0,0) to (0,4) in format 4, then (3,0) in format 4, whose
letters below 256 are also at `F000` and up. Every place is checked against the file's end whenever something is read there, sums can't run over, and nothing is walked that can be halved. What is out of place is "no such letter".

**One letter** has at most 8,192 points, 512 outlines and 256 parts over all its levels, of which there are 8. More is "no such letter". (In 2,036 fonts on the computer that built this: 1,273, 200, 17 and 5.) Parts that are joined by the numbers of points aren't read; none did that.
Its picture is as high as the line and at most four lines to the right and one to the left of its place; ink beyond is cut, as Windows does. An advance is from 0 to four lines, rounded to whole dots, and measuring reads no outline.

**Dots.** How much of each dot is covered, exactly, up to all of it: outlines that go the same way may overlap, one that goes the other way makes a hole. Curves are cut into as many lines as keep them within 1/16 dot, 64 at most. No hinting.

AXIOM ships no font file of its own. A disk with a program that needs `libfontconfig` gets `DejaVuSans.ttf` and its licence from the computer that builds it (`src/image.rs`); nothing else is copied, because some fonts may not be passed on.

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
- Stage 4: Wine's Notepad shows DejaVu Sans, chosen in its font box, and the caret stands where the text ends. A font in a program's own memory is shown by that program. No program that wasn't made for AXIOM and brings its own font is known here: until one ran, `docs/STATUS.md` says so.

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
- Stage 4, in `tests/font.rs`: a TrueType file that the test makes itself (a hole, a curve, outlines that overlap, a joined letter, a letter above `FFFF`, one of a symbol font) against what must come out, worked out by hand; that file and DejaVu Sans at many sizes against FreeType, through `ffmpeg`;
  cut at every length, random bytes in every table, a lie for each number that is believed, a letter that asks for 40^8 parts, each within a time limit.
- Stage 4, with the Windows sample: that font from memory and from a file, what is heard against what is drawn; removed while it is chosen; 2,000 times added and removed in little memory; `/dev/zero`, a pipe, a folder and a damaged file; two families in `/home/fonts` beside a damaged one; the list; the box.
- No new system calls, so no `attack` steps.

## Open questions

- **Old-style X11 text** (`xserver`'s one font, which says it holds ISO 8859-1) still shows `?` above ASCII.
  Default: leave it; it goes into "Known gaps".
- **Fonts from this computer for tests of `truetype.rs`.** Default: use one that is there, and
  print `SKIPPED` otherwise. GitHub's runner has `fonts-dejavu-core` and `ffmpeg`.
- **PostScript outlines.** Most free fonts for Chinese, Japanese and Korean have them. Default: a stage of its own, when a program needs it.

## Documents to write from

- Microsoft's OpenType specification, the table chapters named above.
- The Unicode Standard: chapters on the ranges above, and `EastAsianWidth.txt`.
- Microsoft's pages on `LOGFONTW` and `TEXTMETRICW`.
