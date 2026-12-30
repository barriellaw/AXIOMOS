//! GIF89a and GIF87a: the first picture of them.
use super::{Picture, BLACK, DAMAGED};

fn two(b: &[u8], at: usize) -> Option<usize> { Some(u16::from_le_bytes(*b.get(at..)?.first_chunk()?) as usize) }
fn colours(b: &[u8], at: &mut usize, flags: u8) -> Option<Vec<u32>> {
    if flags & 0x80 == 0 { return None; }
    let v = b.get(*at..)?.chunks_exact(3).take(2 << (flags & 7)).map(|c| u32::from_be_bytes([0xFF, c[0], c[1], c[2]])).collect();
    *at += 6 << (flags & 7);
    Some(v)
}
/// Where the first picture lies, and what is needed to draw it.
struct Frame { screen: (usize, usize), x: usize, y: usize, w: usize, h: usize, lines: bool, colours: Vec<u32>, clear: Option<u8>, at: usize }
fn frame(b: &[u8]) -> Option<Frame> {
    let (mut screen, flags, mut at, mut clear) = ((two(b, 6)?, two(b, 8)?), *b.get(10)?, 13, None);
    let all = colours(b, &mut at, flags);
    loop {
        match *b.get(at)? {
            0x21 => {
                if b.get(at + 1) == Some(&0xF9) && b.get(at + 2) == Some(&4) { clear = (b.get(at + 3)? & 1 == 1).then_some(*b.get(at + 6)?); }
                at += 2;
                while *b.get(at)? != 0 { at += 1 + b[at] as usize; }
                at += 1;
            }
            0x2C => break,
            // Some files have a zero too many.
            0 => at += 1,
            _ => return None,
        }
    }
    let (x, y, w, h, own) = (two(b, at + 1)?, two(b, at + 3)?, two(b, at + 5)?, two(b, at + 7)?, *b.get(at + 9)?);
    at += 10;
    let colours = colours(b, &mut at, own).or(all).filter(|c| !c.is_empty())?;
    // Some files say too little about the screen, or nothing.
    screen = (screen.0.max(x + w), screen.1.max(y + h));
    Some(Frame { screen, x, y, w, h, lines: own & 0x40 != 0, colours, clear, at })
}
pub fn size(b: &[u8]) -> Option<(usize, usize)> { frame(b).map(|f| f.screen) }

pub fn read(b: &[u8], room: usize) -> Result<Picture, &'static str> {
    let f = frame(b).ok_or(DAMAGED)?;
    if f.w == 0 || f.h == 0 { return Err(DAMAGED); }
    let mut p = Picture::new(f.screen.0, f.screen.1, room)?;
    // Around it one sees through. In it what is missing is grey.
    for (y, row) in p.px.chunks_mut(f.screen.0).enumerate() { if y < f.y || y >= f.y + f.h { row.fill(0); } else { row[..f.x].fill(0); row[f.x + f.w..].fill(0); } }
    let mut order: Box<dyn Iterator<Item = usize>> = if f.lines { Box::new([(0, 8), (4, 8), (2, 4), (1, 2)].into_iter().flat_map(move |(a, n)| (a..f.h).step_by(n))) } else { Box::new(0..f.h) };
    let (mut x, mut y, mut n) = (0, order.next(), 0);
    let mut put = |c: u8| -> bool {
        let Some(row) = y else { return false };
        p.px[(f.y + row) * f.screen.0 + f.x + x] = if f.clear == Some(c) { 0 } else { f.colours.get(c as usize).copied().unwrap_or(BLACK) };
        (x, n) = (x + 1, n + 1);
        if x == f.w { (x, y) = (0, order.next()); }
        y.is_some()
    };
    unpack(b, f.at, &mut put);
    p.whole = n == f.w * f.h;
    if n == 0 { Err(DAMAGED) } else { Ok(p) }
}
/// LZW, with codes that grow from `bits` to 12. Ends at the first thing that makes no sense.
fn unpack(b: &[u8], mut at: usize, put: &mut dyn FnMut(u8) -> bool) -> Option<()> {
    let bits = *b.get(at)? as u32;
    if !(1..=11).contains(&bits) { return None; }
    at += 1;
    let clear = 1usize << bits;
    // What a sign adds to which other, and how long it is then.
    let mut signs: Vec<(u16, u8, u16)> = (0..4096).map(|i| (0, i as u8, 1)).collect();
    let (mut n, mut wide, mut last, mut out) = (clear + 2, bits + 1, None::<usize>, Vec::with_capacity(4096));
    let (mut hold, mut have, mut left) = (0u32, 0, 0);
    loop {
        while have < wide {
            if left == 0 { left = *b.get(at)?; at += 1; if left == 0 { return None; } }
            hold |= (*b.get(at)? as u32) << have;
            (at, left, have) = (at + 1, left - 1, have + 8);
        }
        let c = hold as usize & ((1 << wide) - 1);
        (hold, have) = (hold >> wide, have - wide);
        if c == clear { (n, wide, last) = (clear + 2, bits + 1, None); continue; }
        if c == clear + 1 { return Some(()); }
        // A sign can stand for the one that it makes itself.
        if c > n || c == n && last.is_none() || last.is_none() && c > clear { return None; }
        let own = c == n;
        let mut s = if own { last? } else { c };
        out.resize(signs[s].2 as usize, 0);
        for o in out.iter_mut().rev() { *o = signs[s].1; s = signs[s].0 as usize; }
        if own { out.push(out[0]); }
        if let Some(l) = last && n < 4096 {
            signs[n] = (l as u16, out[0], signs[l].2 + 1);
            n += 1;
            if n == 1 << wide && wide < 12 { wide += 1; }
        }
        last = Some(c);
        for c in &out { if !put(*c) { return Some(()); } }
    }
}
