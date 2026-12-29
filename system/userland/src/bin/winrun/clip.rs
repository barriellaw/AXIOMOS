//! The clipboard of Windows programs: its texts are AXIOM's, one for all programs. Everything else that a program puts there stays with it.
use super::*;

/// `own`: what isn't text, good as long as the count is `mine`. `read`: the texts that were handed out, good while it is `seen`.
/// `old`: memory that the program gave, to be let go when it empties the clipboard, as on Windows. `past`: texts that were handed out and aren't what is there
/// any more. The program may still be reading them, so they go when it opens the clipboard the next time.
#[derive(Default)]
pub struct Clip { open: bool, by: H, owner: H, emptied: bool, refused: bool, making: bool, text: u32, later: Vec<u32>, own: Vec<(u32, usize)>, mine: u64, read: Vec<(u32, usize)>, seen: u64, old: Vec<usize>, past: Vec<usize> }
/// Text as bytes, the same in the old code page, and as UTF-16.
const TEXTS: [u32; 3] = [13, 1, 7];
/// Names that a program registered. Only their memory is surely memory: a picture is a number.
const NAMED: u32 = 0xC000;
/// Lets go of each of these once: a program may have given one of them twice.
fn free(all: &mut Vec<usize>) { all.sort(); all.dedup(); for h in all.drain(..) { unsafe { kernel::release(h); } } }

/// How long the text there is. Forgets what belonged to one that is gone.
fn look(c: &mut Clip) -> usize {
    let mut count = 0u64;
    let n = syscall(CLIP_GET, [0, 0, &mut count as *mut u64 as u64, 0, 0, 0]).max(0) as usize;
    if count != c.mine { c.owner = 0; for (f, h) in c.own.drain(..) { if f >= NAMED { c.old.push(h); } } }
    if count != c.seen { c.past.extend(c.read.drain(..).map(|r| r.1)); c.seen = count; }
    if c.open && c.emptied && c.text == 0 { 0 } else { n }
}
/// Copies a text for all programs. False: it was refused, and the old one is still there.
pub fn copy(c: &mut Clip, owner: H, text: &str) -> bool {
    let Ok(n) = clip_set(text) else { return false };
    (c.mine, c.owner) = (n, owner);
    true
}
/// The same from a text box: whatever else the program had put there belonged to another text.
pub fn alone(c: &mut Clip, owner: H, text: &str) -> bool {
    let did = copy(c, owner, text);
    if did { for (f, h) in c.own.drain(..) { if f >= NAMED { c.old.push(h); } } }
    did
}
/// From memory that a program filled: up to its zero, or its end.
unsafe fn read(f: u32, h: usize) -> String {
    let n = unsafe { kernel::size_of_block(h) };
    let t = unsafe { if f == 13 {
        let u: Vec<u16> = (0..n / 2).map(|i| rd::<u16>(h + i * 2)).take_while(|u| *u != 0).collect();
        String::from_utf16_lossy(&u)
    } else {
        let b = std::slice::from_raw_parts(h as *const u8, n);
        String::from_utf8_lossy(&b[..b.iter().position(|b| *b == 0).unwrap_or(n)]).into_owned()
    } };
    t.replace("\r\n", "\n")
}
fn closed() -> usize { set_error(1418); 0 }

api! {
    OpenClipboard(h: H) -> i32 { let mut s = st(); let c = &mut s.clip; if c.open && c.by != h { drop(s); set_error(5); return 0; } if !c.open { free(&mut c.past); (c.open, c.by, c.emptied, c.refused, c.text) = (true, h, false, false, 0); } 1 }
    EmptyClipboard() -> i32 {
        let mut s = st();
        let c = &mut s.clip;
        if !c.open { drop(s); return closed() as i32; }
        look(c);
        for (f, h) in c.own.drain(..) { if f >= NAMED { c.old.push(h); } }
        free(&mut c.old);
        c.later.clear();
        (c.emptied, c.refused, c.text, c.owner) = (true, false, 0, c.by);
        1
    }
    SetClipboardData(f: u32, h: usize) -> usize {
        let mut s = st();
        let c = &mut s.clip;
        if !c.open { drop(s); return closed(); }
        if h == 0 { if !c.later.contains(&f) { c.later.push(f); } set_error(0); return 0; }
        // One that it got here belongs to it again, or it would be let go twice.
        c.read.retain(|r| r.1 != h);
        c.past.retain(|p| *p != h);
        if !TEXTS.contains(&f) {
            look(c);
            if let Some(i) = c.own.iter().position(|o| o.0 == f) { let (_, h) = c.own.remove(i); if f >= NAMED { c.old.push(h); } }
            c.own.push((f, h));
            c.mine = c.seen;
            return h;
        }
        // The same text in a form that can say less.
        if c.text == 0 || f == 13 || f == c.text {
            let by = c.by;
            if !copy(c, by, &read(f, h)) { c.refused = true; drop(s); set_error(8); return 0; }
            c.text = f;
        }
        c.old.push(h);
        h
    }
    CloseClipboard() -> i32 {
        let (by, mut later) = { let mut s = st(); let c = &mut s.clip; if !c.open { drop(s); return closed() as i32; } if c.making { return 1; } c.making = true; (c.by, std::mem::take(&mut c.later)) };
        // What was only promised is asked for now: later, nobody could answer another program. The text once, in its best form.
        later.sort_by_key(|f| TEXTS.iter().position(|t| t == f).unwrap_or(3));
        for f in later { if !TEXTS.contains(&f) || st().clip.text == 0 { send(by, 0x305, f as usize, 0); } }
        let mut s = st();
        let c = &mut s.clip;
        if c.emptied && c.text == 0 && !c.refused { let by = c.by; copy(c, by, ""); }
        c.later.clear();
        (c.open, c.making) = (false, false);
        1
    }
    GetClipboardData(f: u32) -> usize {
        let mut s = st();
        let c = &mut s.clip;
        if !c.open { drop(s); return closed(); }
        let n = look(c);
        if let Some(o) = c.own.iter().chain(&c.read).find(|o| o.0 == f) && (n > 0 || !TEXTS.contains(&f)) { return o.1; }
        if n == 0 || !TEXTS.contains(&f) { drop(s); set_error(0); return 0; }
        let Ok((t, count)) = clip_get() else { drop(s); set_error(8); return 0 };
        let t = t.replace("\r\n", "\n").replace('\n', "\r\n");
        let b: Vec<u8> = if f == 13 { wide(&t).iter().flat_map(|u| u.to_le_bytes()).collect() } else { t.bytes().chain([0]).collect() };
        let h = kernel::alloc(b.len(), false);
        if h == 0 { drop(s); set_error(8); return 0; }
        std::ptr::copy_nonoverlapping(b.as_ptr(), h as *mut u8, b.len());
        // Somebody copied something else in between: the older ones aren't the same text any more.
        if count != c.seen { look(c); }
        c.read.push((f, h));
        h
    }
    IsClipboardFormatAvailable(f: u32) -> i32 { let mut s = st(); let c = &mut s.clip; let n = look(c); (if TEXTS.contains(&f) { n > 0 } else { c.own.iter().any(|o| o.0 == f) }) as i32 }
    CountClipboardFormats() -> i32 { let mut s = st(); let c = &mut s.clip; (if look(c) > 0 { 3 } else { 0 }) + c.own.len() as i32 }
    EnumClipboardFormats(f: u32) -> u32 {
        let mut s = st();
        let c = &mut s.clip;
        if !c.open { drop(s); return closed() as u32; }
        let n = look(c);
        let all: Vec<u32> = TEXTS.into_iter().filter(|_| n > 0).chain(c.own.iter().map(|o| o.0)).collect();
        drop(s);
        set_error(0);
        if f == 0 { all.first().copied() } else { all.iter().skip_while(|x| **x != f).nth(1).copied() }.unwrap_or(0)
    }
    GetClipboardOwner() -> H { let mut s = st(); look(&mut s.clip); s.clip.owner }
    RegisterClipboardFormatW(n: W) -> u32 { res::RegisterWindowMessageW(n) }
    RegisterClipboardFormatA(n: A) -> u32 { res::RegisterWindowMessageA(n) }
}
fn more() -> Vec<(&'static str, usize)> { vec![] }
