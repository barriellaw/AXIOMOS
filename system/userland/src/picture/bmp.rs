//! BMP: 1, 4, 8, 16, 24 and 32 bits, RLE8 and RLE4, either way up. The headers of Windows and the first of OS/2.
use super::{Picture, BLACK, BMP, DAMAGED, GREY};

fn two(b: &[u8], at: usize) -> Option<usize> { Some(u16::from_le_bytes(*b.get(at..)?.first_chunk()?) as usize) }
fn four(b: &[u8], at: usize) -> Option<u32> { Some(u32::from_le_bytes(*b.get(at..)?.first_chunk()?)) }

/// `from`: where the dots begin. `masks`: which bits are red, green, blue and what one can't see through.
struct Head { w: usize, h: usize, up: bool, bits: usize, way: u32, from: usize, masks: [u32; 4], colours: Vec<u32> }
fn head(b: &[u8]) -> Option<Head> {
    let (from, n) = (four(b, 10)? as usize, four(b, 14)? as usize);
    if n == 12 {
        let bits = two(b, 24)?;
        return Some(Head { w: two(b, 18)?, h: two(b, 20)?, up: true, bits, way: 0, from, masks: [0; 4], colours: colours(b, 26, 3, 1 << bits.min(8)) });
    }
    let (w, h, bits, way, used) = (four(b, 18)? as i32, four(b, 22)? as i32, two(b, 28)?, four(b, 30)?, four(b, 46)? as usize);
    let mut masks = match bits { 16 => [0x7C00, 0x3E0, 0x1F, 0], _ => [0xFF_0000, 0xFF00, 0xFF, 0] };
    let mut at = 14 + n;
    if matches!(way, 3 | 6) && matches!(bits, 16 | 32) {
        // They lie behind the short header, and in the longer ones at the same place.
        for (i, m) in masks.iter_mut().enumerate().take(if n >= 56 || way == 6 { 4 } else { 3 }) { *m = four(b, 54 + i * 4)?; }
        if n == 40 { at += if way == 6 { 16 } else { 12 }; }
    }
    let most = 1usize << bits.min(8);
    Some(Head { w: usize::try_from(w).ok()?, h: h.unsigned_abs() as usize, up: h > 0, bits, way, from, masks, colours: if bits > 8 { vec![] } else { colours(b, at, 4, if used == 0 { most } else { used.min(most) }) } })
}
fn colours(b: &[u8], at: usize, each: usize, n: usize) -> Vec<u32> { b.get(at..).unwrap_or(&[]).chunks_exact(each).take(n).map(|c| u32::from_be_bytes([0xFF, c[2], c[1], c[0]])).collect() }
/// The head of one that can be shown.
fn known(b: &[u8]) -> Result<Head, &'static str> {
    let f = head(b).ok_or(DAMAGED)?;
    let ok = match f.way { 0 => matches!(f.bits, 1 | 4 | 8 | 16 | 24 | 32), 1 => f.bits == 8, 2 => f.bits == 4, 3 | 6 => matches!(f.bits, 16 | 32), _ => false } && (f.up || !matches!(f.way, 1 | 2));
    if matches!(f.way, 4 | 5) { Err(BMP) } else if ok { Ok(f) } else { Err(DAMAGED) }
}
pub fn size(b: &[u8]) -> Option<(usize, usize)> { known(b).ok().map(|h| (h.w, h.h)) }

pub fn read(b: &[u8], room: usize) -> Result<Picture, &'static str> {
    let f = known(b)?;
    let mut p = Picture::new(f.w, f.h, room)?;
    let data = b.get(f.from.max(18)..).filter(|d| d.len() >= f.bits.div_ceil(8)).ok_or(DAMAGED)?;
    let place = |y: usize| if f.up { f.h - 1 - y } else { y } * f.w;
    let colour = |i: usize| f.colours.get(i).copied().unwrap_or(BLACK);
    if matches!(f.way, 1 | 2) {
        let (mut x, mut y) = (0, 0);
        // What is passed over has the first colour, and what lies behind the place where a cut file ends is missing.
        p.px.fill(colour(0));
        p.whole = runs(data, &f, &mut p, &place, &colour, &mut x, &mut y).is_some();
        if (x, y) == (0, 0) && !p.whole { return Err(DAMAGED); }
        if !p.whole { for y0 in y..f.h { p.px[place(y0)..][..f.w][if y0 == y { x.min(f.w) } else { 0 }..].fill(GREY); } }
        return Ok(p);
    }
    let wide = (f.w * f.bits).div_ceil(32) * 4;
    // A mask's bits, however many, as 0 to 255.
    let part = |v: u32, m: u32| -> u32 { if m == 0 { return 0; } let (v, most) = (((v & m) >> m.trailing_zeros()) as u64, (m >> m.trailing_zeros()) as u64); ((v * 255 + most / 2) / most).min(255) as u32 };
    let mut seen = 0;
    for (y, line) in data.chunks(wide).take(f.h).enumerate() {
        let row = &mut p.px[place(y)..][..f.w];
        match f.bits {
            24 => for (o, c) in row.iter_mut().zip(line.chunks_exact(3)) { *o = u32::from_be_bytes([0xFF, c[2], c[1], c[0]]); },
            16 | 32 => for (o, c) in row.iter_mut().zip(line.chunks_exact(f.bits / 8)) {
                let v = if f.bits == 16 { u16::from_le_bytes([c[0], c[1]]) as u32 } else { u32::from_le_bytes([c[0], c[1], c[2], c[3]]) };
                let a = part(v, f.masks[3]);
                seen |= a;
                *o = a << 24 | part(v, f.masks[0]) << 16 | part(v, f.masks[1]) << 8 | part(v, f.masks[2]);
            },
            n => for (x, o) in row.iter_mut().enumerate() { let Some(c) = line.get(x * n / 8) else { break }; *o = colour((c >> (8 - n - x * n % 8)) as usize & ((1 << n) - 1)); },
        }
    }
    // Many programs write zeros there and mean nothing by it.
    if matches!(f.bits, 16 | 32) && seen == 0 { for o in &mut p.px { *o |= BLACK; } }
    p.whole = data.len() >= wide * (f.h - 1) + (f.w * f.bits).div_ceil(8);
    Ok(p)
}
/// Ends at the first thing that makes no sense. `x` and `y` say how far it came.
fn runs(b: &[u8], f: &Head, p: &mut Picture, place: &dyn Fn(usize) -> usize, colour: &dyn Fn(usize) -> u32, x: &mut usize, y: &mut usize) -> Option<()> {
    let (mut at, four) = (0, f.way == 2);
    let mut put = |x: &mut usize, y: usize, c: u8| { if *x < f.w { p.px[place(y) + *x] = colour(c as usize); } *x += 1; };
    while *y < f.h {
        let (n, c) = (*b.get(at)? as usize, *b.get(at + 1)?);
        at += 2;
        match (n, c) {
            (0, 0) => (*x, *y) = (0, *y + 1),
            (0, 1) => break,
            (0, 2) => { (*x, *y) = (*x + *b.get(at)? as usize, *y + *b.get(at + 1)? as usize); at += 2; }
            (0, n) => {
                let n = n as usize;
                for i in 0..n { let c = *b.get(at + if four { i / 2 } else { i })?; put(x, *y, if !four { c } else if i % 2 == 0 { c >> 4 } else { c & 15 }); }
                at += if four { n.div_ceil(2) } else { n }.next_multiple_of(2);
            }
            _ => for i in 0..n { put(x, *y, if !four { c } else if i % 2 == 0 { c >> 4 } else { c & 15 }); },
        }
    }
    Some(())
}
