# 109. Fonts of every common kind

**Status:** Not built.
**Needs first:** nothing.

## Why

AXIOM reads font files whose letters are TrueType outlines (`glyf`), built in 30. Of the 2,023 font files on the computer that builds AXIOM, counted on 2026-12-31, 63 have PostScript outlines (`CFF `) instead and are refused, 8 (under 22 names) can change their weight and are drawn at one weight only, and one is a font of coloured pictures.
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
| `system/userland/src/typefaces.rs` | A `File` has a weight; fonts of one file share its bytes; more files; finding the font with coloured pictures |
| `system/userland/src/text.rs` | `Which::Coloured`, `signs`; `Letter` can have colours |
| `system/userland/src/kit/canvas.rs`, `system/userland/src/kit/ui.rs` | Go through a text with `signs`; draw a coloured letter |
| `system/userland/src/kit/mod.rs` | Has the coloured font read on a thread of its own |
| `system/userland/src/bin/winrun/fonts.rs` | Goes by `File::weight`; lists a family with a bold one |
| `system/userland/src/bin/winrun/outlines.rs` | Draws and measures through `File`; tells its style and full name |
| `system/kernel/src/exec.rs`, `tests/axiom.rs` | The sentence for such a file, which says today that it can't be shown |
| `tests/kit.rs` | The ink of coloured layers is `kit/look.rs`'s |
| `.github/workflows/test.yml` | Fonts of each kind, and fontTools: GitHub's run fails when something is missing |
| `AGENTS.md` | Where a letter comes from is decided in `source`, and for coloured signs in `signs` |
| `tests/font.rs`, `tests/common/made_font.rs` | Below. The second makes font files for tests today; look where it lies |

## Contracts

### PostScript outlines (`CFF `)

- A file or a font in a `ttcf` that begins with `OTTO` needs `CFF ` in the place of `loca` and `glyf`. The other six tables are needed as before. The sentence `its letters are PostScript outlines, which AXIOM can't read yet` goes from `truetype.rs`, and `identify` in `exec.rs` says of an `OTTO` file what it says of a TrueType one. Which kind of outline counts is said by the tables, not by the first four bytes. Both kinds in one file: `glyf` counts.
- **Tables believed:** the header; the four lists at the beginning; from the first entry of the second one `CharStrings` (17), `Private` (18), `FontMatrix` (12 7), `CharstringType` (12 6, only 2), and for fonts with many signs `ROS` (12 30), `FDArray` (12 36), `FDSelect` (12 37, kinds 0 and 3); from `Private` only `Subrs` (19). Everything else is passed over, names and alphabets included: which sign is which letter says
  `cmap`, how wide it is `hmtx`. More signs in `CharStrings` than `maxp` says don't count; fewer: "no such letter".
- **`FontMatrix`** is written as decimal text (operator 30). A font with several parts has one for all, one for each part, or both. One that is missing counts as 1 if the other is there; if both are missing, the font has one over `unitsPerEm`. (Seven files of Unifont have only the part's. The 0.001 that Adobe names for a missing one would make them a thousandth of their size.) What counts is the product times `unitsPerEm`, in 1/2^30. Within a thousandth of 1 it is 1:
  Loma has 0.000488281 for 1/2048. Beyond 4, or so that it flattens every letter: refused, `the size of its letters makes no sense`.
- **How large the tables may be:** the entry of the first table, a part's entry and a `Private` have at most 4,096 bytes each, and 48 numbers before a sign; a number written as text at most 64 signs; `FDArray` at most 256 parts. `describe` looks at all of that and at each part's matrix; whatever makes no sense refuses the font, or a `Private` that says it has 30 MB would be read for each letter. The matrix's last two numbers, a shift, are ignored. (The most in the 63 files: 86 bytes, 78 bytes, 18 parts.)
- **The machine:** a stack of 48 numbers in 16.16; 10 calls deep; 200,000 steps, 8,192 points and 512 outlines for one letter, together with everything it calls. Run over every letter of the 63 files on 2026-12-31, by a trial program, the most was 48 numbers, 9 calls, 4,304 steps, 2,040 points and 75 outlines. Known: all that move, draw lines and curves, `hflex` and its three kin, the marks for hints and their masks, `callsubr`, `callgsubr`, `return`, `endchar`, and `div`, `neg`,
  `add`, `sub`, `abs`, `drop`, `exch`, `dup`. Any other sign, too few or too many numbers, a call to a list's outside, a number beyond ±32,767: "no such letter", which draws the box.
- **Two things that look like too many numbers and aren't.** The first of a letter's marks, masks, moves or `endchar` may have one number more, in front: how wide the letter is. It is dropped. 778 of the 855 letters of Nimbus Sans have it. And numbers that stand before a mask are vertical marks whose sign was left out: they are counted with the others, or the mask's length is wrong. 57,253 letters of Noto Sans CJK have that.
- `endchar` with four numbers more, an old way to put an accent on a letter, is in none of the 63 files: "no such letter".
- An outline that isn't closed is closed. A curve has two points beside it, not one: `trace` gets a second kind of bend, cut into as many lines as keep it within 1/16 dot, 64 at most, as for the other kind.
- The ink isn't moved to where `hmtx` says that it begins: that rule of `draw` is for `glyf`. These outlines are drawn where they are.
- Their direction is the other way round. `Cover::dots` takes the amount without its sign, so nothing has to be turned.
- **Fonts of one file share its bytes.** Noto Sans CJK has its fonts for Japan, Korea and China in one file of 19 MB, and `Found::load` reads that file again for each. Four of them would pass the 64 MB that one program may hold. A list of 65,535 entries is never walked, only looked into.
- **What a Windows program hears:** the same as for other files. `ntmFlags` gets bit 18 (`NTM_TT_OPENTYPE`) for TrueType outlines, which it lacks today, and bit 17 (`NTM_PS_OPENTYPE`) for these. **Not confirmed** that Windows says kind 4 and 0x27 for such fonts. `GetFontData` gives the bytes of `CFF ` like any other table.

### Weight that can be chosen (`fvar`)

- Believed: `fvar` with at most 16 axes, `avar`, `gvar` for `glyf`, `CFF2`, `HVAR` for how wide letters are. `MVAR`, `cvar` and names of ready-made points on the axes: passed over.
- **An axis counts only when everything for it is there:** `HVAR`, and `gvar` or the list of changes in `CFF2`, each with a head that makes sense. `describe` looks. Otherwise the font is as if it had no axis: letters are made bold as today. All eight files here have all of it.
- **Only the axis `wght` is ever moved.** The others stay where the font puts them. A program asks for a weight from 100 to 900 and gets it, held to what the axis has.
- **`File::weight`** is what this `File` is drawn with; `about.weight` stays what the file says, because all weights share one `About`. By `File::weight` go: whether letters are made bold (`Font::own` and `find` in `winrun/fonts.rs`), `Font::weight`, `ntmFlags`, what is borrowed from AXIOM's lettering (`lent`), and `asked` for a listed font. `Found::live` holds one `File` for each weight, and so does what a program added itself.
- **Outlines and widths are asked of the `File`:** `File::draw` and `File::room` hand the shares of its weight on to `About::draw` and `About::room`, and nobody else calls those two. Today `text.rs` and `winrun/outlines.rs` do: with the weight in the `File` alone, `GetGlyphOutlineW` would measure the ordinary letters while bold ones are drawn. `outlines.rs` also tells programs the style and the full name; both go by the weight.
- **`pick`:** a font whose axis reaches the weight has distance 0. A separate file with exactly that weight wins against it, then the first by its path.
- Two weights of one font share the bytes and have different numbers (`File::id`), so what was drawn is kept apart. At most 9 weights of one font are open in a program; beyond that the nearest one is given.
- In a list such a family has the weight that the file says, under the file's style, and, where the axis reaches 700 and the file's own is below 600, one more: weight 700, style `Bold`, full name the family's and ` Bold`. `pick` knows that full name too, as weight 700 of the family: a program may ask for what the list told it. `ChooseFont` shows the family once.
- **`gvar`:** changes for a letter are sums over sets, each with its share. Points that no set names move with their neighbours by the usual rule, in letters with outlines of their own. **In a letter that is joined from others** the numbers are its parts: a set moves their places, and nothing is worked out for those that it doesn't name. (4,845 of the 6,494 joined letters in the eight files have a part that moves.) After the last point or part come four more, for the letter's edges: read and dropped.
  `draw` moves the ink by two numbers of the file, `hmtx`'s beginning and the letter's own least x: both stay the file's, or the change is undone. Every sum is held to ±32,767. A letter whose changes make no sense is drawn as it lies in the file; its advance stays the changed one, because `advance` can't know.
- **`HVAR`:** `text::advance` reads no outline, as today. The shares of all regions are worked out once, when the `File` is made. **A row, here and in `CFF2`'s list of changes, names at most 512 regions, repeats counted;** one with more changes nothing. A row may name 65,535, the same one again and again, and all letters may share it: `GetCharWidth32W` for all letters would take 3 seconds.
- **`CFF2` is a format of its own,** though its letters look alike: its head is another, there are no lists of names or texts, lists count in 32 bits, the stack has 513 numbers, `FDSelect` has kind 4 too and may be missing with one part, and the list of changes is entry 24 of the first table. `vsindex` and `blend` are 15 and 16 in letters, 22 and 23 in `Private`. There is no `endchar`, no `return` and no width: a letter ends where its bytes end.
  None of the 2,023 files here has it, but fontTools makes one ("Tests"). Built last in its stage. Until then: `it is of a newer kind that AXIOM can't read yet`.
- **What one letter may cost,** with all its parts and sets: 1,000,000 numbers read from `gvar`; 64 sets; lists of point numbers count each time they are read. 512 regions in a font. `vsindex` once in a letter, before the first `blend`. Beyond: the letter as it lies in the file, or no axis when it is the regions. (The format allows 4,095 sets and 32,767 numbers in each, for each of 256 parts: 34 billion steps from a file of a few MB. The most in the files here is 5 sets.)

### Colour

- Believed: `CBLC` with `CBDT` (kinds 17, 18 and 19: a PNG for each sign), `sbix` with `png `, and `COLR` version 0 with `CPAL` (coloured layers of ordinary outlines). `COLR` version 1 and `SVG `: such a letter is drawn from `glyf` or `CFF ` when there is one. `describe` takes a font without outlines when it has `CBLC` and `CBDT`, or `sbix`; today it refuses Noto Color Emoji for that.
- **`CBLC`** leads to a picture by one of five kinds of index, 1 to 5, and all are needed. Pictures of kind 19 don't say their own measures: those are in the index, kinds 2 and 5. (Noto Color Emoji has only index kind 1 and picture kind 17.) Whether a sign has a picture is found once and kept for each sign that was asked about: a window is measured, heard and drawn over and over.
- **Limits:** 64 sizes in `CBLC` and 4,096 lists over all of them together, 64 sizes in `sbix`; 64 layers, which share the points and steps of *one* letter. Layer colour `0xFFFF` means the text's own: it counts as the ink of ordinary text, whatever colour the text has. That is a constant in `text.rs`, which can't name `kit/look.rs`; `tests/kit.rs`, which has both, says that they are the same. What is kept can't know that.
- The PNG goes through `picture::png` (never `picture::read`, which would hand it to the reader for JPEG if it begins like one), with 4 MB of room. It is made smaller by the average of the dots it covers, **each counted by how solid it is,** as in `picture/show.rs`: in Noto's pictures the dots that nobody sees are green, and a plain average would give every sign a green edge. Larger never beyond twice. The set of pictures that is taken is the smallest one that is high enough, else the largest.
- **How large:** the font's ascent and descent together are the line's height. The advance is `hmtx`'s in that measure, so it needs no picture; the picture stands in the middle of it, held to the line's height. In a line of 20 dots a sign of Noto Color Emoji is 21 wide.
- **Which signs:** `Which::Coloured(usize)` is a letter's number in the coloured font. `signs(text)` in `text.rs` walks a text and gives, for each letter, where it begins and its `Which`. A letter becomes `Which::Coloured` when it isn't ASCII, the coloured font has a picture for it, and either AXIOM's own lettering lacks it or `FE0F` follows. So `©` stays a letter and `©` with `FE0F` gets its colour. With `FE0E` behind it a sign is never coloured. Both of these take no room, as today. No list of ranges is needed: ⭐, ⏰ and ⬛ lie outside of the usual ones.
  Every place in `canvas.rs` and `ui.rs` that goes through letters goes through `signs`, over the whole text: how far it is to the caret is asked as "the width of this text up to there", never as the width of a piece, or a caret before an `FE0F` would shift the line.
- **Only the kit makes `Which::Coloured`.** `source` and all that `winrun` calls never look for a coloured font: that would read a file under the lock on its state. A font without outlines isn't listed for Windows programs, and not found by its name either; `AddFontResourceW` answers 0 for it.
- **Which font:** the first by its path that has a coloured picture for `1F600`. So a text font with three coloured signs doesn't hide it.
- **When it is read:** `run` in `kit/mod.rs` starts a thread when a coloured font is wanted for the first time, which looks through the folders and reads the file; then the window is drawn anew. Until then, and if there is none, there is the box. How `run` hears of it: `signs` sets a flag in `text.rs` at a sign that isn't ASCII and that AXIOM's lettering lacks, or that has an `FE0F` behind it (as `©` may), as long as nobody has looked; `run` asks for the flag after drawing. Looking through 2,000 files on the thread that answers the window would be felt.
- **What is kept:** `Letter::colours` is a `0x00RRGGBB` for each dot, not multiplied by anything, empty for ordinary letters. How solid a dot is stands in `dots`, and only there. `Kept` counts both against its 8 MB. The `Look` has the coloured file's number in `file`: with 0 there, sign 65 of that font and AXIOM's own letter 65 would be shown for each other. Selected text shows its signs in their colours on the selection's ground.
- AXIOM brings no such font. Noto Color Emoji may be passed on (its licence is OFL 1.1) and is 10 MB; a person puts it into `/home/fonts`.

### More files

- `look` takes the first 1,024 files by their path and says nothing of the others. All eight fonts with an axis lie behind that here, and a second name of a file counts too. `FILES` becomes 4,096 and `ENTRIES`, which counts folders and other files too, 16,384; second names don't count. (This computer has 2,980 entries for its 2,023 fonts.) `look` ends at `ENTRIES` in whatever order the folder gives them, so it can't say how many it left out. One line under `AXIOM_TRACE=1`: `[axiom] some font files weren't looked at: there are too many in /usr/share/fonts.`
- **Measure how long the first look takes** with 2,000 files in QEMU. A Windows program can't be told "later": `CreateFontW` and `EnumFontFamiliesExW` need the answer before they come back. If it is over half a second, `winrun` begins the look on a thread of its own (`own_thread`) as soon as it starts a program with windows, and whoever asks waits for its end.

## Stages

1. **`CFF `, and more files.** Most of the gain.
2. **Weight,** `CFF2` last.
3. **Colour.**

## Done when

- With this computer's `/usr/share/fonts` in AXIOM, every file but the one of coloured pictures is listed, or `AXIOM_TRACE=1` gives a reason. (`tests/font.rs` does the same without QEMU.)
- A small Windows program that asks for `Noto Sans CJK JP` shows a line of Japanese, compared with the same line drawn by FreeType.
- A family with an axis shows three weights that a person can tell apart, side by side.
- An app made with the kit shows five emoji in colour with Noto Color Emoji in `/home/fonts`, and five boxes without.

## Tests

- `letters_look_as_others_draw_them` gets a made `OTTO` font and, when they are there, `NimbusSans-Regular.otf` and Noto Sans CJK, at the same sizes and with the same distance of 20.
- **Weight:** made fonts have changes that can be worked out by hand: one with a joined letter whose part moves, one with `CFF2`. And two comparisons, both tried on this computer on 2026-12-31: fontTools (`/usr/bin/python3`, 4.46) makes a font with one fixed weight out of each of the eight files (`varLib.instancer`), which `ffmpeg` draws; and it makes a `CFF2` font with an axis (`FontBuilder.setupCFF2`), which is compared through
  `libfreetype.so.6` with `FT_Set_Var_Design_Coordinates`, its prototypes written into the test, because the headers aren't here. What is missing is a `SKIPPED`, and with `AXIOM_NO_SKIP=1` a failure.
- On GitHub only DejaVu is installed today. `fonts-urw-base35`, `fonts-noto-cjk`, `fonts-noto-color-emoji` and `python3-fonttools` are to be added; **not confirmed** that they are called so there, and that one of them has a font with an axis.
- `lies_in_a_font_file_are_refused` gets, for each stage: a list whose places run backwards or past the end; a call to itself; 48 and 49 numbers on the stack; a mask without hints; a width before a sign that has none; a `FontMatrix` of nothing but 0, and one that makes a letter 1,000 times too large; a letter of nothing but calls (10 deep, 200,000 steps); parts that name a part that isn't there; an axis whose least is more than its most; changes for points that don't exist, 32,767 of them in 4,095 sets for 256 parts; 65,535 regions, and one row that names the same region 65,535 times; a `Private` of 30 MB; a number of a million signs; 65,535 parts; a picture that says it has 16,384 dots on
  a side, and one that is a JPEG; 65,535 sizes; 64 layers with the largest letter each.
- `a_damaged_font_file_does_no_harm` with the new made fonts: every byte, every two bytes, and at random. A time for the worst letter, 8,192 points that go from corner to corner: under 50 ms in a line of 20, under 300 ms at 200 dots in a line of 600. (Today's drawing takes 3 to 5 and 132 ms for that. It is `Cover::line`, which both kinds of outline use; `a_letter_has_a_budget` has a kinder letter.)
- `an_app_shows_emoji`: also with the caret before and behind an `FE0F`, and with a letter and a sign of the same number. In the Windows tests one more line for the list of fonts, and a program that asks for Noto Color Emoji by its name and gets AXIOM's digits.
- `tests/font.rs:656` and `tests/axiom.rs:6393` expect the old sentences and are changed.

## Open questions

- Should Windows programs find a letter in another font file when theirs lacks it, as Windows does? Default: no, that is 59's; today AXIOM's own letters are what is shown.
- Emoji in the Terminal and in file names? Default: AXIOM's own strokes for the twenty most used, drawn by hand in `font.rs`, if somebody wants to; not part of this.
- `COLR` version 1, which newer versions of Noto Color Emoji use? Default: not yet. It is a drawing language of its own with colours that run into each other. Again when a system that people copy fonts from has no other.

## Documents to write from

- [30, text](30-text.md), "Font files", for every limit that holds already; [59, languages](59-languages.md), for the border.
- The OpenType specification: `CFF `, `CFF2`, `fvar`, `avar`, `gvar`, `HVAR`, "Font Variations Common Table Formats", `CBDT`, `CBLC`, `sbix`, `COLR`, `CPAL`.
- Adobe Technical Notes 5176 (the format) and 5177 (the letters' programs).
