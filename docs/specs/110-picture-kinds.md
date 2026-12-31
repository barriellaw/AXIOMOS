# 110. More kinds of picture

**Status:** Not built.
**Needs first:** nothing.

## Why

AXIOM shows PNG, JPEG, GIF and BMP since 35. Three things are missing that a person meets in the first week (`docs/STATUS.md`): a GIF shows its first picture and stands still, though most GIFs that people keep are little films. A photo from a newer phone or a good camera has a colour profile, which AXIOM ignores, so skin and sky
look pale. And a picture saved from a website is WebP more often than not, and doesn't open at all: `This isn't a picture AXIOM can show.`

## In scope

- GIFs that move. Colour profiles of the common kind, in PNG and JPEG. WebP: without loss, with loss, see-through, moving.

## Out of scope

- **HEIC and AVIF.** Each is a whole video decoder (H.265, AV1) for one picture, ten times the code of all others together; for H.265 there are patents too. A phone's photos reach people as JPEG when they are sent. Again with 66, if it brings such decoders for films.
- **SVG** is a drawing language with text, styles and scripts, and belongs to a browser. **TIFF** is for scanners: 60. Raw files of cameras.
- Editing and saving pictures, and an album: 66. Films: 66.
- What programs from elsewhere show. They bring their own readers.
- Profiles of the screen: 42.

## Design

**The rules of 35 hold for every new kind:** nothing but `squeeze` is imported, no `unsafe`, `fits` and `room` before any memory, what there is of a damaged picture is shown, and it is compared dot for dot with a reader that others trust.

**A moving picture is made while it is shown.** A GIF of 2 MB can have a thousand pictures of a million dots, 4 GB unpacked. Only the current one is in memory, and what is needed to make the next.

**Colours are converted once, when the picture is read,** to what screens are taken for today (sRGB). So nothing else in AXIOM has to know of profiles.

**A profile that isn't understood is ignored, as today.** A picture with colours a little off is better than none.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/picture/mod.rs` | `Kind::Webp`; `Film`; the profile after reading |
| `system/userland/src/picture/gif.rs` | All pictures of a file, one after the other |
| `system/userland/src/picture/colour.rs` | **new**. Reads a profile and converts |
| `system/userland/src/picture/webp.rs` | **new**. The file's parts, and pictures without loss |
| `system/userland/src/picture/vp8.rs` | **new**. Pictures with loss |
| `system/userland/src/picture/png.rs`, `system/userland/src/picture/jpeg.rs` | Hand out the profile's bytes |
| `system/userland/src/bin/viewer.rs` | Shows a film; the space bar |
| `system/kernel/src/exec.rs` | `WebP picture` |
| `tests/pictures.rs` | Each kind, and damaged ones |

## Contracts

### Films

```rust
pub struct Film { .. }
/// None: it is one picture only, and `read` is for that.
pub fn film(b: Vec<u8>, room: usize) -> Result<Option<Film>, String>
impl Film {
    /// Makes the next picture in the place of the last one, and says for how many milliseconds it is to be seen. None: that was the last.
    pub fn next(&mut self) -> Option<u32>
    pub fn now(&self) -> &Picture
}
```

- `Film` holds the file, the screen, and once more the screen when a picture says "put back what was there". `room` counts all three.
- **How long:** the file says it in hundredths of a second. 0 and 1 mean 100 ms, as in every browser: such files were made for programs that couldn't be faster. More than 60 seconds counts as 60.
- **What happens to a picture after its time:** 0 and 1 it stays; 2 its place becomes see-through; 3 what was there before comes back. Anything else is 0. A place outside the screen is cut; the screen is as large as the first picture and the file say, and doesn't grow later.
- **How often:** what `NETSCAPE2.0` says, 0 is for ever; without it once. At the end the last picture stays.
- The first thing that makes no sense is the end of the film. What came before it goes on being shown, and `whole` is false, so the title says `(incomplete)`.
- `read` and `size` are unchanged: the first picture.
- **In the viewer** the reading thread makes each picture and hands it over; the window's thread never does. At most one waits. When making one takes longer than the last one was to be seen, the film gets slower and leaves nothing out. The space bar stops it and lets it go on; `.` shows the next one while it is stopped. The title says
  `(paused)`. While the window is hidden or behind others the film goes on: AXIOM tells no program about that today (29).
- Before the next file is read, the film is let go, as a picture is.

### Colour profiles

- PNG: `iCCP` (packed, at most 1 MB unpacked), otherwise `sRGB` (then nothing is to be done), otherwise `gAMA` with or without `cHRM`. JPEG: the `APP2` pieces that begin with `ICC_PROFILE`, in their order, at most 1 MB together. WebP: `ICCP`.
- Understood: profiles for a screen or an input (`mntr`, `scnr`, `spac`) with colours in `RGB ` or `GRAY`, joined by `XYZ `, with `rXYZ`, `gXYZ`, `bXYZ` and `rTRC`, `gTRC`, `bTRC` (or `kTRC`), whose curves are `curv` or `para` kinds 0 to 4. Everything else, tables (`A2B0`) and printers' colours included, is ignored.
- Each value goes through its curve, then one table of nine numbers (the profile's, and back to sRGB with the same white point), then sRGB's curve, and is rounded to 8 bits. What sRGB can't show is held at the edge, each colour by itself.
- **A profile that is sRGB changes nothing, to the last bit:** if all nine numbers are within 0.002 of what sRGB has and 256 steps of each curve within half a step, the picture isn't touched. So the comparison of JPEGs with libjpeg goes on holding for most photos.
- Damaged curves (numbers that aren't rising, a power below 0.1 or above 10): ignored, the whole profile.
- Under a third of a second for 12 million dots, beside what reading takes.

### WebP

- The file: `RIFF`, a length, `WEBP`, then `VP8 `, `VP8L`, or `VP8X` with `ALPH`, `ICCP`, `ANIM`, `ANMF`, `EXIF`. The turn in `EXIF` is obeyed, with the same reader as for JPEG. Unknown parts are passed over. The length in the head doesn't matter; the file's end does.
- **Without loss (`VP8L`):** all four ways of changing (prediction, colour, green taken off, a palette), the colour cache of up to 11 bits, groups of codes by a small picture. At most 16,384 on a side, which is `SIDE`. Codes: every length checked to be a full set before one is used. A picture of codes may ask for at most as many groups as it has dots, and each is counted against `room`.
- **With loss (`VP8 `):** single pictures as in RFC 6386: both filters, all four sizes of token partitions, segments. Worked out in whole numbers and equal to the last bit in brightness and colour, as the RFC demands. To red, green and blue as `libwebp` does without options, with its smooth way of enlarging colours; "nearly the same" would test nothing, as 35 says of JPEG.
- **See-through:** `ALPH` with and without packing, and its four filters. **Moving:** a `Film`; each picture is laid over or put in the place, its place cleared afterwards or not.
- Damage: what there is, the rest grey, `whole` false. Without one whole row the picture is damaged.
- `kind` knows it by `RIFF` at 0 and `WEBP` at 8, and so does `identify`: label `WebP picture`, and the same sentence as for the others.

## Stages

1. **GIFs that move.** 2. **Colour profiles.** 3. **WebP without loss.** 4. **WebP with loss,** see-through and moving.

Each is of use alone. 3 before 4, because `ALPH` is packed in the way of 3.

## Done when

- Twenty GIFs, ten photos from phones with a wide profile and twenty WebP files, saved from websites by somebody else than the builder, are opened in AXIOM and compared by eye with this computer.
- The comparisons below pass, and no damaged file takes more than 2 seconds or more memory than `room`.

## Tests

- **Films:** every picture against `magick FILE -coalesce`, dot for dot, for files made with each way of going on, places outside, see-through parts and both orders of rows; the times; a thousand pictures of a million dots within the memory of three.
- **Profiles:** `magick FILE -profile sRGB.icc` for four profiles (Display P3, Adobe RGB, one with a plain power, a grey one), at most 2 apart in each colour. **Not confirmed** that `magick` here is built with Little CMS and which way of rounding it takes; look first. A picture with an sRGB profile is untouched.
- **WebP:** `dwebp` here, dot for dot, for files that `cwebp` made with `-lossless` at each effort, and with loss at five qualities, sharpness and strengths of filter, sizes from 1x1 to 300x200 and one of 16,383.
- `lies` for each: a film whose picture says it lies at 65,535; a profile whose parts overlap, are empty or a megabyte of points; codes with one sign, with none, too full; a palette with 256 colours and dots that name others; token partitions that run past the end; an `ANMF` in an `ANMF`.
- `a_gif_moves` in QEMU: two pictures of the window differ, and after the space bar they don't.
- The tests in `tests/pictures.rs` that count memory (`taken`) run for each new kind.

## Open questions

- PNGs that move (`acTL`)? Default: the first picture. Few people have one. `Film` would take it in an afternoon.
- Should the viewer say that it ignored a profile? Default: no; nobody could do anything about it.
- Pictures with 16 bits and a wide profile lose a little by being rounded before the conversion? Default: PNG converts before it rounds, if that costs less than a tenth more time.

## Documents to write from

- [35, the kit and the viewer](35-app-kit.md), "Pictures", for every rule that holds already.
- The GIF89a specification; RFC 9649 (WebP, its container and pictures without loss); RFC 6386 (VP8).
- ICC.1, "Profile format"; the PNG specification, `iCCP`, `gAMA`, `cHRM`, `sRGB`; IEC 61966-2-1 for sRGB's curve.
