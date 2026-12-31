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
| `system/userland/src/picture/png.rs`, `system/userland/src/picture/jpeg.rs` | Hand out the profile's bytes, and whether the file is grey |
| `system/userland/src/kit/ui.rs`, `tests/kit.rs` | `Seen::again`: other dots at the same place |
| `system/userland/src/bin/viewer.rs` | Shows a film; the space bar |
| `system/kernel/src/exec.rs` | `WebP picture` |
| `tests/pictures.rs` | Each kind, and damaged ones |
| `.github/workflows/test.yml` | `webp`, for `cwebp` and `dwebp`: GitHub's run fails when a tool is missing. **Not confirmed:** that `img2webp` and `webpmux` come with it there, and which ImageMagick GitHub has. Version 6 may lay moving WebP together otherwise than the 7.1 that the comparisons here were tried with |
| `AGENTS.md` | The rule about `Seen`: one for each picture, or one for each film |

## Contracts

### Films

```rust
pub struct Film { .. }
/// Whether there is more than one picture in it. Looks only at the parts' heads.
pub fn moves(b: &[u8]) -> bool
/// `room`: memory besides `b`, as for `read`. The bytes come back when it says no: `read` needs them then, and has the reason.
pub fn film(b: Vec<u8>, room: usize) -> Result<Film, Vec<u8>>
impl Film {
    /// Makes the next picture, and says for how many milliseconds it is to be seen. None: that was the last, and there are no more rounds.
    pub fn next(&mut self) -> Option<u32>
    /// The screen as it is now. Its size never changes.
    pub fn now(&self) -> &Picture
    /// Gives the file's bytes back, for `read`, when the first `next` gave nothing.
    pub fn file(self) -> Vec<u8>
}
```

- **Memory:** `Film` holds the file and the screen; once more the screen, from the first picture on that says "put back what was there"; and for WebP the dots of the picture that is being laid over. The viewer has one more that waits and the one it shows. All five, or six with WebP, have to fit into `room`, and into the 300,000,000 bytes that 35 allows (`MOST`): that is up to 15 million dots. `Film` keeps what is left of `room` for what unpacking needs besides, such as WebP's groups of codes and an `ALPH` that is packed like a picture; one that needs more ends the film like damage. Where there isn't so much, or `film` says no, the viewer shows the first picture with `read`, as today: a GIF that opens now must not stop opening.
- **How long:** the file says it in hundredths of a second. 0 and 1 mean 100 ms, as in every browser: such files were made for programs that couldn't be faster. More than 60 seconds counts as 60.
- **What happens to a picture after its time:** 0 and 1 it stays; 2 its place becomes see-through; 3 what was there before comes back. Anything else is 0. The screen is as large as the first picture and the file say, and doesn't grow later. What lies outside of it is cut.
- **Each picture's own size must pass `fits`,** however little of it is on the screen, or the film ends before it. Otherwise one of 65,535 x 65,535 dots beside a screen of ten takes 1.6 MB of file and 11 seconds, measured with today's `unpack` on 2026-12-31, and it comes again in every round.
- **How often:** `NETSCAPE2.0` in a GIF says how many times *more*: n is n + 1 rounds. 0 is for ever, and no such part is one round. `Film` begins the next round itself, **with a screen that is see-through everywhere,** whatever the last picture said. At the end the last picture stays.
- **Damage:** the first thing that makes no sense is the end of the film; it goes round with the pictures before it, and `whole` is false, so the title says `(incomplete)`. Of a picture that breaks off in the middle the rest shows what lay under it, and it is the last. In the first picture the rest is grey, as in `read`. A file that ends between two pictures without its end mark is whole.
- `read` and `size` are unchanged: the first picture.

**In the viewer** the reading thread makes each picture, the window's thread never does.

- **What the two say:** `Ask::Load(path, n)`: the window counts the files it asks for. `Said::Loaded(n, Result<(Picture, Option<u32>), String>)`: the first picture, and how long it is to be seen, or `None` when it stands still. Where `moves` and `film` say yes it comes from the first `next`; if that gives nothing, from `read`, with the bytes that `Film::file` gives back. `Ask::Next(n)`: the window sends it when it has taken the last one, so at most one waits. `Said::Next(n, Option<(Picture, u32)>)`: a copy, or `None` at the end.
  An answer with an old number is dropped, or a picture would appear under the next file's name. `busy` isn't set for `Next`, because the arrow keys wait for that. The title is made anew when a picture's `whole` changes.
- The window keeps the point in time at which the next picture is due, and asks with `ui.wake_in` for what is left until then, **but only when that picture is there already.** While it is still being made the window asks for nothing, and the other thread's `ring` wakes it: `wake_in(0)` would draw the window again and again, and take the processor from the thread that makes the picture. The app's function runs several times for an event, so counting there would be wrong. When a picture comes late the film gets slower and leaves nothing out.
- `Ui::picture` draws from what `Seen` kept, so a new picture alone would change nothing on the screen. `Seen::again()` says "other dots, the same size": what is in view is worked out anew, and size and place stay as the person chose them. A new `Seen` for each picture would lose them ten times a second.
- The film is let go when the next file is to be read (`Load`), not when it is looked for (`Find`): at the end of a folder there is none, and the film goes on.
- The space bar stops it and lets it go on; `.` shows the next one while it is stopped. The title says `(paused)`. While the window is hidden or behind others the film goes on: AXIOM tells no program about that today (29).

### Colour profiles

- PNG: `iCCP` (packed, at most 1 MB unpacked), otherwise `sRGB` (then nothing is to be done), otherwise `gAMA`. JPEG: the `APP2` pieces that begin with `ICC_PROFILE`, in their order, at most 1 MB together. WebP: `ICCP`.
- **One profile, once.** Only the first `iCCP` counts, or WebP's first `ICCP`, and it is unpacked after all pieces were gone through: 1 MB of zeros is packed into 1,039 bytes, so a file of 128 MB could have 124,000 of them and take a minute. When it isn't understood, the picture stays as it is, and `gAMA` isn't asked. The `APP2` pieces go by the number written in them; one that is missing, there twice, or says another total: no profile.
- **`gAMA` of 45,455, give or take 100,** without `cHRM` or with sRGB's (its numbers within 0.002), is how programs write "sRGB": nothing is done. Taken as a plain power it would change 216 of the 256 values, by up to 9 steps. Any other `gAMA`, and this one with other colours, is a plain power, with the colours of `cHRM` or else sRGB's. `cHRM` without `gAMA` is ignored.
- Understood: profiles for a screen or an input (`mntr`, `scnr`, `spac`) with colours in `RGB ` or `GRAY`, joined by `XYZ `, with `rXYZ`, `gXYZ`, `bXYZ` and `rTRC`, `gTRC`, `bTRC` (or `kTRC`), whose curves are `curv` or `para` kinds 0 to 4. One that has tables (`A2B0`) as well goes by its curves. One with tables only, or for printers' colours, is ignored, and so is a grey one in a picture with colours or the other way round. A grey one has only its curve.
- **White:** a profile's nine numbers are for D50, so sRGB's have to be those for D50 too (from sRGB's own profile). `cHRM` has a white of its own: it is brought to D50 by the way that is called Bradford. Where a `y` is 0, or the nine numbers of a profile or of `cHRM` can't be turned round or give something that isn't finite, the profile is ignored: `NaN` becomes 0, and a picture that opens today would be black.
- Each value goes through its curve, then one table of nine numbers (the profile's, and back to sRGB with the same white point), then sRGB's curve, and is rounded to 8 bits. What sRGB can't show is held at the edge, each colour by itself.
- **A profile that is sRGB changes nothing, to the last bit:** if all nine numbers are within 0.002 of what sRGB has and each of the 256 values comes out within half a step of what it was, the picture isn't touched. Three common sRGB profiles were tried: at most 0.0004 and 0.03. So the comparison of JPEGs with libjpeg goes on holding for most photos.
- Damaged curves (numbers that fall, a power below 0.1 or above 10): ignored, the whole profile.
- `mod.rs` converts after reading, with 8 bits for each colour. The readers say whether the file is grey (PNG kinds 0 and 4, a JPEG with one part), because the finished picture doesn't show it; a palette and every WebP have colours. **In a film** each picture's dots are converted before they are laid down, never the screen: its old dots would be converted again. PNGs with 16 bits are the exception, see "Open questions".
- Under a third of a second for 12 million dots, beside what reading takes.

### WebP

- The file: `RIFF`, a length, `WEBP`, then `VP8 `, `VP8L`, or `VP8X` with `ALPH`, `ICCP`, `ANIM`, `ANMF`, `EXIF`. The turn in `EXIF` is obeyed, with the same reader as for JPEG (`turned`), which has to take it with and without `Exif\0\0` in front: here it is mostly without. That part comes *behind* the dots, so the viewer, which gives `size` the first 256 KB, may open a window of the wrong shape for a turned picture; `size` says what it can see, and the picture itself is right. Unknown parts are passed over. The length in the head doesn't matter; the file's end does.
- **Without loss (`VP8L`):** all four ways of changing (prediction, colour, green taken off, a palette), the colour cache of up to 11 bits, groups of codes by a small picture. At most 16,384 on a side, which is `SIDE`. Codes: a full set, or exactly one sign, which then takes no bits (8,192 x 8,192 dots of one colour are a file of 38 bytes). None, too few or too many: damaged. A picture of codes may ask for at most as many groups as it has dots, and each is counted against `room`.
- **With loss (`VP8 `):** single pictures as in RFC 6386: both filters, all four sizes of token partitions, segments. Worked out in whole numbers and equal to the last bit in brightness and colour, as the RFC demands. To red, green and blue by the rules below, which gave what `dwebp` gives in all 181,602 dots of 12 files on 2026-12-31; "nearly the same" would test nothing, as 35 says of JPEG.
  - Colours have half the size. Each of U and V for a dot: `(9a + 3b + 3c + d + 8) >> 4`, where `a` is the nearest, `b` the one beside it, `c` the one above or below, `d` the one across. At an edge the nearest one counts again.
  - With `m(v, k) = v * k >> 8`: red `m(Y, 19077) + m(V, 26149) - 14234`, green `m(Y, 19077) - m(U, 6419) - m(V, 13320) + 8708`, blue `m(Y, 19077) + m(U, 33050) - 17685`, each `>> 6` and held to 0 to 255.
- **See-through:** `ALPH` with and without packing, and its four filters. **Moving:** a `Film`. Times are in thousandths of a second; up to 10 count as 100. `ANIM` says how many rounds there are in all, not how many more. Its background colour is ignored: what is empty is see-through. A picture is put in its place or laid over what is there, and its place is made see-through afterwards or not. One that reaches outside of the canvas is damage. `size` is the canvas. A film isn't turned, whatever `EXIF` says.
  In a file that stands still the canvas of `VP8X` and the picture must have the same size, and in each `ANMF` its own and its picture's: otherwise damage, as for `dwebp`.
  **A half see-through dot over another one:** the formula of RFC 9649, 2.7.2, in the file's own numbers and not in linear light, rounded to the nearest after each picture. (The RFC would like linear light; `magick` and browsers don't do it, **not confirmed** for browsers.)

## Stages

1. **GIFs that move.** 2. **Colour profiles.** 3. **WebP without loss.** 4. **WebP with loss,** see-through and moving.

Each is of use alone. 3 before 4, because `ALPH` is packed in the way of 3.

## Done when

- Twenty GIFs, ten photos from phones with a wide profile and twenty WebP files, saved from websites by somebody else than the builder, are opened in AXIOM and compared by eye with this computer.
- The comparisons below pass, and no damaged file takes more than 2 seconds or more memory than `room`, for a film in each call of `next`.

## Tests

- **Films:** every picture against `magick FILE -coalesce`, dot for dot, for files whose first picture has a see-through colour and whose later ones lie at most partly outside: ways 0 to 4 mixed, both orders of rows. (Of 600 such files none differed on 2026-12-31. With others `magick` fills in the background colour, or gives up.) All else, such as pictures quite outside and a first one that is smaller than the screen, against numbers that the test makes itself, as `a_gif_on_its_screen` does. The times; a thousand pictures of a million dots within the memory of five.
- **Profiles:** `magick FILE -profile sRGB.icc` for four profiles (Display P3, Adobe RGB, one with a plain power, a grey one), at most 2 apart in each colour; a trial on 2026-12-31 gave 1. The test writes the profiles itself, a few hundred bytes each. A `magick` without Little CMS (`magick -version` says `lcms`) is a `SKIPPED`. A picture with an sRGB profile is untouched. `magick` doesn't look at `gAMA`, so that is compared with numbers from the test.
- **WebP:** `dwebp` here, dot for dot, for files that `cwebp` made with `-lossless` at each effort, and with loss at five qualities, sharpness and strengths of filter, sizes from 1x1 to 300x200 and one of 16,383. With `ALPH` too. `dwebp` refuses moving ones: those come from `img2webp` and `webpmux`, and are compared with `magick FILE -coalesce` only where every dot is solid or not there at all, and for the second picture of two that are laid over each other. From the third on `magick` counts with numbers it hasn't rounded, and a half see-through dot that is *put* somewhere it makes solid, which is wrong. All that is compared with numbers from the test.
- **Rounds:** the second round of a film is dot for dot the first.
- `lies` for each: 100,000 `iCCP` pieces; a `cHRM` with a `y` of 0, and one with its three colours on a line; a still WebP whose canvas is larger than its picture; a film whose picture says it lies at 65,535, and one of 65,535 x 65,535 beside a small screen; a film of a million pictures without dots; a profile whose parts overlap, are empty or a megabyte of points; codes with no sign, with too few, too full; a palette with 256 colours and dots that name others; token partitions that run past the end; an `ANMF` in an `ANMF`.
- `a_gif_moves` in QEMU: two pictures of the window differ, and after the space bar they don't; made larger, it stays so from picture to picture; with the arrow key the next file comes, also in the middle of a film.
- The tests in `tests/pictures.rs` that count memory (`taken`) run for each new kind.

## Open questions

- PNGs that move (`acTL`)? Default: the first picture. Few people have one. `Film` would take it in an afternoon.
- Should the viewer say that it ignored a profile? Default: no; nobody could do anything about it.
- Pictures with 16 bits and a wide profile lose a little by being rounded before the conversion? Default: `png.rs` gives the profile's curve its 16 bits, if that costs less than a tenth more time; otherwise as all others.

## Documents to write from

- [35, the kit and the viewer](35-app-kit.md), "Pictures", for every rule that holds already.
- The GIF89a specification; RFC 9649 (WebP, its container and pictures without loss); RFC 6386 (VP8).
- ICC.1, "Profile format"; the PNG specification, `iCCP`, `gAMA`, `cHRM`, `sRGB`; IEC 61966-2-1 for sRGB's curve.
