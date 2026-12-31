# 109. Fonts of every common kind

**Status:** Not built.
**Needs first:** nothing.

## Why

AXIOM reads font files whose letters are TrueType outlines (`glyf`), built in 30. Of the 2,023 font files on the computer that builds AXIOM, counted on 2026-12-31, 63 have PostScript outlines (`CFF `) instead and are refused, 22 can change their weight and are drawn at one weight only, and one is a font of coloured pictures.
63 of 2,023 sounds like little. But they include all four files of Noto CJK, which is what Linux systems mostly bring for Chinese, Japanese and Korean, and the 35 that stand in for Helvetica, Times and their kin. A program asks for `Noto Sans CJK JP`, and gets AXIOM's own letters, which end with an
empty box for each sign.

## In scope

- PostScript outlines: `CFF `, and `CFF2` with stage 2. Fonts with a weight that can be chosen. Coloured emoji in AXIOM's own apps.

## Out of scope

- Joining and moving letters by the font's rules (`GSUB`, `GPOS`), kerning, emoji made of several signs, writing from right to left, and which font helps out when one lacks a letter of some script: 59.
- Hinting. 30 decided that, and PostScript hints are read only to be passed over.
- Font files in the kernel, so also in the Terminal and in Notes: never. Old Type 1 files (`.pfb`), WOFF, bitmap fonts.
- X11 programs. Those that ran draw their own letters with FreeType and are sent as pictures.
- Bringing font files along on AXIOM's disk.

## Design

**One reader, one way of drawing.** `system/font/truetype.rs` stays the only file that believes anything of a font. Each kind of outline ends as what is there already: closed lines in 1/64 of a unit, which `Cover` fills. So size, slant, bold, cutting and counting are the same for all.

**A PostScript letter is a little program.** It has numbers on a stack, calls and jumps back. That is what makes these fonts a favourite of attackers: famous holes were in exactly this. So it runs in a small machine with a hard end to everything, and whatever isn't needed for drawing isn't there at all.

**Colour only where colour is expected.** Windows' older way of drawing text, which is what `winrun` has, draws no coloured letters on Windows either. AXIOM's own apps do.

## Where it goes

| File | Change |
|---|---|
| `system/font/truetype.rs` | `CFF ` and `CFF2` in `describe` and `glyph`; weight; which coloured picture a letter has |
| `system/font/postscript.rs` | **new**. The small machine and its tables. Imports nothing. Included by `truetype.rs`, never by the kernel |
| `system/userland/src/typefaces.rs` | A `File` has a weight; finding a font with coloured pictures |
| `system/userland/src/text.rs` | `Letter` can have colours; `source` knows of the coloured font |
| `system/userland/src/kit/canvas.rs` | Draws a coloured letter |
| `system/userland/src/bin/winrun/fonts.rs` | Listing a family with several weights |
| `tests/font.rs`, `tests/common/made_font.rs` | Below. The second makes font files for tests today; look where it lies |

## Contracts

### PostScript outlines (`CFF `)

- A file or a font in a `ttcf` that begins with `OTTO` needs `CFF ` in the place of `loca` and `glyf`. The other six tables are needed as before. The sentence `its letters are PostScript outlines, which AXIOM can't read yet` goes. Which kind of outline counts is said by the tables, not by the first four bytes: some files lie there. Both kinds in one file: `glyf` counts.
- **Tables believed:** the header; the four lists at the beginning; from the first entry of the second one `CharStrings` (17), `Private` (18), `FontMatrix` (12 7), `CharstringType` (12 6, only 2), and for fonts with many signs `ROS` (12 30), `FDArray` (12 36), `FDSelect` (12 37, kinds 0 and 3); from `Private` only `Subrs` (19). Everything else is passed over, names and alphabets included: which sign is which letter says
  `cmap`, how wide it is `hmtx`. More signs in `CharStrings` than `maxp` says don't count; fewer: "no such letter".
- `FontMatrix`: only where it is there and isn't one over `unitsPerEm`; in a font with several parts both are multiplied. Limits: each number from -4 to 4 per unit, or the font is refused with `the size of its letters makes no sense`.
- **The machine:** a stack of 48 numbers in 16.16; 10 calls deep; 200,000 steps, 8,192 points and 512 outlines for one letter, together with everything it calls. Known: all that move, draw lines and curves, `hflex` and its three kin, the marks for hints and their masks (counted, because the mask's length depends on them), `callsubr`, `callgsubr`, `return`, `endchar`, and `div`, `neg`,
  `add`, `sub`, `abs`, `drop`, `exch`, `dup`. Any other sign, too few or too many numbers, a call to a list's outside, a number beyond ±32,767: "no such letter", which draws the box.
- `endchar` with four numbers more, an old way to put an accent on a letter: "no such letter". Stage 1 counts in how many of the 63 fonts it occurs; if in any, it is built, with both parts at the first level only.
- An outline that isn't closed is closed. A curve has two points beside it, not one: `trace` gets a second kind of bend, cut into as many lines as keep it within 1/16 dot, 64 at most, as for the other kind.
- The ink isn't moved to where `hmtx` says that it begins: that rule of `draw` is for `glyf`. These outlines are drawn where they are.
- Their direction is the other way round. `Cover::dots` takes the amount without its sign, so nothing has to be turned.
- A font with 65,535 signs in a file of 19 MB (Noto Sans CJK) fits into the limits of `typefaces.rs` (32 MB a file, 64 MB in one program). A list of so many entries is never walked, only looked into.
- **What a Windows program hears:** the same as for other files, kind 4 and 0x27. **Not confirmed** what Windows says in `ntmFlags` for such fonts; look it up. `GetFontData` gives the bytes of `CFF ` like any other table.

### Weight that can be chosen (`fvar`)

- Believed: `fvar` with at most 16 axes, `avar`, `gvar` for `glyf`, the changes inside `CFF2` (`blend`, `vsindex`), `HVAR` for how wide letters are. `MVAR`, `cvar` and names of ready-made points on the axes: passed over.
- **Only the axis `wght` is ever moved.** The others stay where the font puts them. A program asks for a weight from 100 to 900 and gets it, held to what the axis has. Then letters aren't made bold (`Size::bold` is 0) unless the axis ends below 600.
- A `File` is a font's bytes and a place on the axis. Two weights of one font share the bytes and have different numbers (`File::id`), so what was drawn is kept apart. At most 9 weights of one font are open in a program; beyond that the nearest one is given.
- In a list such a family has its ordinary weight and, where the axis reaches 700, a bold one. `ChooseFont` shows it once.
- `gvar`: at most 4,096 sets of changes for a letter; points that no set names move with their neighbours by the usual rule; every sum is held to ±32,767. Without `gvar` or with one that is damaged: the letter as it lies in the file.
- `HVAR` and the outline must agree: an advance is changed by the same place on the axis or not at all. `text::advance` reads no outline, as today.

### Colour

- Believed: `CBLC` with `CBDT` (kinds 17, 18 and 19: a PNG for each sign), `sbix` with `png `, and `COLR` version 0 with `CPAL` (coloured layers of ordinary outlines, 64 for a letter at most). `COLR` version 1 and `SVG `: such a letter is drawn from `glyf` or `CFF ` when there is one.
- The PNG goes through `picture::read`, with `room` of 4 MB. It is made smaller by the average of the dots it covers, and larger never beyond twice; it is as high as the line. The set of pictures that is taken is the smallest one that is high enough, else the largest.
- A font without `glyf` and `CFF ` isn't in any list for Windows programs.
- **Which font:** the first by its path that has one of the three, looked for once in a program and only when a letter of the kind is needed. A letter counts as such when AXIOM's own lettering lacks it and it lies in `1F000` to `1FAFF` or `2600` to `27BF`, or `FE0F` follows. `FE0F` itself takes no room.
- `source` in `text.rs` decides it, as it decides everything of that sort, so that measuring and drawing agree. `Letter::colours: Option<...>`, `0xAARRGGBB` for each dot. Text in one colour stays in one colour; a coloured letter keeps its own, and selected text shows it on the selection's ground.
- Without such a font: the box, as today. AXIOM brings none. Noto Color Emoji may be passed on (its licence is OFL 1.1) and is 10 MB; a person puts it into `/home/fonts`, or 56 offers it.

## Stages

1. **`CFF `.** Most of the gain.
2. **Weight,** with `CFF2`.
3. **Colour.**

## Done when

- Of the font files on this computer all but the one of coloured pictures are listed, and `AXIOM_TRACE=1` gives a reason for each that isn't.
- A small Windows program that asks for `Noto Sans CJK JP` shows a line of Japanese, compared with the same line drawn by FreeType.
- A family with an axis shows three weights that a person can tell apart, side by side.
- An app made with the kit shows five emoji in colour with Noto Color Emoji in `/home/fonts`, and five boxes without.

## Tests

- `letters_look_as_others_draw_them` gets a made `OTTO` font and, when they are there, `NimbusSans-Regular.otf` and Noto Sans CJK, at the same sizes and with the same distance of 20.
- **Weight:** `ffmpeg` draws such a font at its ordinary weight only. A made font has changes that can be worked out by hand. **Not confirmed** what else to compare with: when this computer has FreeType's headers, a few lines of C that call `FT_Set_Var_Design_Coordinates`.
- `lies_in_a_font_file_are_refused` gets, for each stage: a list whose places run backwards or past the end; a call to itself; 48 and 49 numbers on the stack; a mask without hints; a letter of nothing but calls (10 deep, 200,000 steps); parts that name a part that isn't there; an axis whose least is more than its most; changes for points that don't exist; a picture that says it has 16,384 dots on
  a side; layers that name themselves.
- `a_damaged_font_file_does_no_harm` with the new made fonts: every byte, every two bytes, and at random. A time for the worst letter: under 50 ms.
- `an_app_shows_emoji`, and in the Windows tests one more line for the list of fonts.

## Open questions

- Should Windows programs find a letter in another font file when theirs lacks it, as Windows does? Default: no, that is 59's; today AXIOM's own letters are what is shown.
- Emoji in the Terminal and in file names? Default: AXIOM's own strokes for the twenty most used, drawn by hand in `font.rs`, if somebody wants to; not part of this.
- `COLR` version 1, which newer versions of Noto Color Emoji use? Default: not yet. It is a drawing language of its own with colours that run into each other. Again when a system that people copy fonts from has no other.

## Documents to write from

- [30, text](30-text.md), "Font files", for every limit that holds already; [59, languages](59-languages.md), for the border.
- The OpenType specification: `CFF `, `CFF2`, `fvar`, `avar`, `gvar`, `HVAR`, "Font Variations Common Table Formats", `CBDT`, `CBLC`, `sbix`, `COLR`, `CPAL`.
- Adobe Technical Notes 5176 (the format) and 5177 (the letters' programs).
