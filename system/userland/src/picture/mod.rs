//! Reads pictures: PNG, JPEG, GIF (the first picture) and BMP. Files come from anywhere and are hostile until read. Nothing here makes a system call, panics, runs on for ever or takes
//! memory because a file states a size: `fits` looks at that first. What is missing in a damaged picture is grey. docs/specs/35-app-kit.md has the rules.
#![forbid(unsafe_code)]
pub mod bmp;
pub mod gif;
pub mod jpeg;
pub mod png;
pub mod show;

pub const DAMAGED: &str = "This picture is damaged.";
pub const BIG: &str = "This picture is too big to show here.";
pub const JPEG: &str = "This kind of JPEG picture can't be shown yet.";
pub const BMP: &str = "This kind of BMP picture can't be shown yet.";
pub const OTHER: &str = "This isn't a picture AXIOM can show.";
pub const FULL: &str = "There isn't enough free memory to show this picture.";

/// The most dots on a side, and altogether.
pub const SIDE: usize = 16384;
pub const DOTS: usize = 8192 * 8192;
/// The most memory that a picture may take while it is read, besides its file.
pub const MOST: usize = 300_000_000;
const GREY: u32 = 0xFF80_8080;

const BLACK: u32 = 0xFF00_0000;

/// `0xAARRGGBB`, from the top left on. `whole`: nothing is missing.
pub struct Picture { pub w: u32, pub h: u32, pub px: Vec<u32>, pub whole: bool }
impl Picture {
    fn new(w: usize, h: usize, room: usize) -> Result<Picture, &'static str> { fits(w, h)?; if w * h * 4 > room { return Err(FULL); } Ok(Picture { w: w as u32, h: h as u32, px: filled(GREY, w * h)?, whole: false }) }
}
fn fits(w: usize, h: usize) -> Result<(), &'static str> { if w == 0 || h == 0 { Err(DAMAGED) } else if w > SIDE || h > SIDE || w * h > DOTS { Err(BIG) } else { Ok(()) } }
/// Memory that may not be there.
fn filled<T: Clone>(v: T, n: usize) -> Result<Vec<T>, &'static str> { let mut a = Vec::new(); a.try_reserve_exact(n).map_err(|_| FULL)?; a.resize(n, v); Ok(a) }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Png, Jpeg, Gif, Bmp }
/// What the first bytes say. 28 are enough. Texts begin with "BM" too, so there it takes more.
pub fn kind(b: &[u8]) -> Option<Kind> {
    if b.starts_with(b"\x89PNG\r\n\x1A\n") { Some(Kind::Png) }
    else if b.starts_with(&[0xFF, 0xD8, 0xFF]) { Some(Kind::Jpeg) }
    else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") { Some(Kind::Gif) }
    else if b.starts_with(b"BM") && matches!(b.get(14..18), Some([12 | 40 | 52 | 56 | 64 | 108 | 124, 0, 0, 0])) && b.get(if b[14] == 12 { 22 } else { 26 }..).is_some_and(|p| p.starts_with(&[1, 0])) { Some(Kind::Bmp) }
    else { None }
}
/// `room`: how much memory there is for it. Asking for it says little: AXIOM refuses only what is more than all there is, gives the rest when it is used, and ends the program when none is left.
pub fn read(b: &[u8], room: usize) -> Result<Picture, String> {
    match kind(b) { Some(Kind::Png) => png::read(b, room), Some(Kind::Jpeg) => jpeg::read(b, room), Some(Kind::Gif) => gif::read(b, room), Some(Kind::Bmp) => bmp::read(b, room), None => Err(OTHER) }.map_err(Into::into)
}
/// How large it will be, without reading it. None: `read` says why.
pub fn size(b: &[u8]) -> Option<(u32, u32)> {
    let (w, h) = match kind(b)? { Kind::Png => png::size(b), Kind::Jpeg => jpeg::head(b).ok().map(|h| if h.turn < 5 { (h.w, h.h) } else { (h.h, h.w) }), Kind::Gif => gif::size(b), Kind::Bmp => bmp::size(b) }?;
    fits(w, h).ok().map(|_| (w as u32, h as u32))
}
