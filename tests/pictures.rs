//! Reads pictures with `picture`, without a virtual computer. What this computer's own tools make has to come out the same to the last dot, and
//! nonsense must neither stop the program nor make it take more memory or time than it may.
use std::{alloc::{GlobalAlloc, Layout, System}, cell::Cell, path::{Path, PathBuf}, process::Command, time::Duration};

#[path = "../system/userland/src/squeeze.rs"]
#[allow(dead_code)]
mod squeeze;
#[path = "../system/userland/src/picture/mod.rs"]
#[allow(dead_code)]
mod picture;
mod common;
use common::{skip, temp};
use picture::{BIG, BMP, DAMAGED, FULL, JPEG, OTHER};

/// Counts what this thread has, and the most that it had.
struct Count;
thread_local! { static HAS: Cell<(usize, usize)> = const { Cell::new((0, 0)) }; }
fn more(n: isize) { let _ = HAS.try_with(|h| { let now = h.get().0.saturating_add_signed(n); h.set((now, now.max(h.get().1))); }); }
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { more(l.size() as isize); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { more(-(l.size() as isize)); unsafe { System.dealloc(p, l) } }
}
#[global_allocator]
static COUNT: Count = Count;

/// Reads a picture, and checks what is always true: how much memory that takes, and that `size` knew.
fn read(b: &[u8]) -> Result<picture::Picture, String> {
    let had = HAS.with(|h| { h.set((h.get().0, h.get().0)); h.get().0 });
    let size = picture::size(b);
    let r = picture::read(b, usize::MAX);
    let took = HAS.with(|h| h.get().1) - had;
    match &r {
        Ok(p) => {
            assert_eq!(p.px.len(), p.w as usize * p.h as usize);
            assert_eq!(size, Some((p.w, p.h)));
            assert!(took < 300_000_000, "{took} bytes for {} x {}", p.w, p.h);
        }
        Err(_) if size.is_some() => assert!(took < 300_000_000, "{took} bytes for a picture that is damaged"),
        Err(_) => assert!(took < 1 << 20, "{took} bytes for a picture that is refused"),
    }
    r
}
/// The most memory that reading it took with little room.
fn taken(b: &[u8], room: usize) -> usize { let had = HAS.with(|h| { h.set((h.get().0, h.get().0)); h.get().0 }); let _ = picture::read(b, room); HAS.with(|h| h.get().1) - had }
/// How long this thread has worked. The other tests run at the same time, so a clock would tell of them.
fn worked() -> Duration { Duration::from_nanos(std::fs::read_to_string("/proc/thread-self/schedstat").unwrap().split(' ').next().unwrap().parse().unwrap()) }
/// The tool is `magick`, or `convert` in older versions.
fn magick() -> Option<&'static str> { ["magick", "convert"].into_iter().find(|t| Command::new(t).arg("-version").output().is_ok_and(|o| o.status.success())) }
fn run(tool: &str, args: &[&str]) -> Vec<u8> {
    let o = Command::new(tool).args(args).output().unwrap_or_else(|e| panic!("{tool}: {e}"));
    assert!(o.status.success(), "{tool} {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    o.stdout
}
struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
    fn below(&mut self, n: usize) -> usize { (self.next() % n.max(1) as u64) as usize }
}
/// Smooth parts, sharp edges and noise.
fn sample(w: usize, h: usize) -> Vec<u8> {
    let (mut b, mut d) = (format!("P6 {w} {h} 255\n").into_bytes(), Dice(5));
    for (y, x) in (0..h).flat_map(|y| (0..w).map(move |x| (y, x))) {
        let round = (2 * x).abs_diff(w).pow(2) + (2 * y).abs_diff(h).pow(2) < (w.min(h) * 2 / 3).pow(2);
        b.extend([if (x / 5 + y / 7) % 2 == 0 { (x * 255 / w) as u8 } else { (x * 7 + y * 3) as u8 }, (y * 255 / h) as u8, if round { 255 } else { d.below(60) as u8 }]);
    }
    b
}
/// What `magick` says these are, one after the other, and what `picture` says.
fn same(tool: &str, files: &[PathBuf]) {
    assert!(!files.is_empty());
    for some in files.chunks(200) {
        let names: Vec<&str> = some.iter().map(|f| f.to_str().unwrap()).collect();
        let all = run(tool, &[&names[..], &["-auto-orient", "-depth", "16", "-endian", "MSB", "rgba:-"]].concat());
        let sizes = String::from_utf8(run(tool, &[&names[..], &["-auto-orient", "-format", "%w %h\n", "info:"]].concat())).unwrap();
        assert_eq!(sizes.lines().count(), some.len());
        let mut at = 0;
        for (f, size) in some.iter().zip(sizes.lines()) {
            let p = read(&std::fs::read(f).unwrap()).unwrap_or_else(|e| panic!("{f:?}: {e}"));
            assert!(p.whole, "{f:?} isn't whole");
            assert_eq!(format!("{} {}", p.w, p.h), size, "{f:?}");
            let theirs = &all.get(at..at + p.px.len() * 8).unwrap_or_else(|| panic!("{f:?} isn't {} x {}", p.w, p.h));
            at += theirs.len();
            // Older versions repeat the 5 or 6 bits of these instead of rounding. `bmps_of_all_kinds` has the right numbers.
            let off = if ["6.bmp", "7.bmp"].iter().any(|n| f.ends_with(n)) { 1 } else { 0 };
            for (i, (o, t)) in p.px.iter().zip(theirs.chunks(8)).enumerate() {
                // Rounded here: older versions are one off with what one can see through.
                let v = |i: usize| ((u16::from_be_bytes([t[2 * i], t[2 * i + 1]]) as u64 * 510 + 65535) / 131070) as u8;
                let t = u32::from_be_bytes([v(3), v(0), v(1), v(2)]);
                // What one can't see has no colour.
                assert!(*o == t || o >> 24 == 0 && t >> 24 == 0 || o.to_be_bytes().iter().zip(t.to_be_bytes()).all(|(o, t)| o.abs_diff(t) <= off), "{f:?}: dot {i} of {} x {} is {o:08x}, and {t:08x} for {tool}", p.w, p.h);
            }
        }
        assert_eq!(at, all.len(), "the sizes differ");
    }
}
const SIZES: [(usize, usize); 10] = [(1, 1), (2, 3), (3, 2), (4, 9), (5, 17), (8, 8), (16, 16), (17, 33), (100, 75), (131, 64)];
/// Makes files of every size at once, each in a folder of its own, and gives back their names.
fn make(name: &str, each: impl Fn(&Path, &str) + Sync) -> (PathBuf, Vec<PathBuf>) {
    let dir = temp(name);
    std::thread::scope(|s| for (w, h) in SIZES { let (dir, each) = (dir.join(format!("{w}x{h}")), &each); s.spawn(move || {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("from.ppm"), sample(w, h)).unwrap();
        each(&dir, dir.join("from.ppm").to_str().unwrap());
    }); });
    let mut all: Vec<PathBuf> = SIZES.iter().flat_map(|(w, h)| std::fs::read_dir(dir.join(format!("{w}x{h}"))).unwrap()).map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e != "ppm" && e != "txt")).collect();
    all.sort();
    (dir, all)
}
/// How a camera was held, as it writes that, in both orders of bytes.
fn exif(turn: u16, big: bool) -> Vec<u8> {
    let two = |v: u16| if big { v.to_be_bytes() } else { v.to_le_bytes() };
    let four = |v: u32| if big { v.to_be_bytes() } else { v.to_le_bytes() };
    let list = [&b"Exif\0\0"[..], if big { b"MM\0*" } else { b"II*\0" }, &four(8), &two(2), &two(0x10F), &two(2), &four(1), b"a\0\0\0", &two(0x112), &two(3), &four(1), &two(turn), &[0; 6]].concat();
    [&[0xFF, 0xE1][..], &(list.len() as u16 + 2).to_be_bytes(), &list].concat()
}
#[test]
fn jpegs_are_what_they_are_elsewhere() {
    let Some(tool) = magick() else { return skip("ImageMagick isn't here") };
    if Command::new("cjpeg").arg("-version").output().is_err() { return skip("cjpeg isn't here"); }
    let (dir, all) = make("jpegs", |dir, from| {
        let mut n = 0;
        let mut one = |args: &[&str]| { n += 1; let to = dir.join(format!("{n:03}{}.jpg", args.concat().replace(['/', ',', ' '], "_").chars().rev().take(60).collect::<String>().chars().rev().collect::<String>())); (Command::new("cjpeg").args(args).arg("-outfile").arg(&to).arg(from).output().unwrap().status.success(), to) };
        for s in ["1x1", "2x1", "1x2", "2x2", "4x1", "1x4", "4x2", "2x4", "2x2,1x2,2x1", "2x2,2x1,1x1", "1x1,2x2,1x1", "3x1,1x1,1x1", "2x1,1x2,1x1"] {
            for more in [&[][..], &["-progressive"], &["-restart", "1"], &["-restart", "3B", "-optimize"], &["-progressive", "-restart", "2B", "-quality", "30"], &["-quality", "100"]] {
                // It doesn't write what it couldn't read itself.
                let (ok, to) = one(&[&["-sample", s], more].concat());
                if !ok { let _ = std::fs::remove_file(to); }
            }
        }
        for a in [&["-grayscale"][..], &["-grayscale", "-sample", "2x2"], &["-grayscale", "-progressive"], &["-rgb"], &["-rgb", "-progressive"], &["-quality", "1"], &["-quality", "3", "-baseline"]] { assert!(one(a).0, "{a:?}"); }
        for (i, s) in ["0;\n1;\n2;\n", "0;\n1,2;\n"].iter().enumerate() {
            let list = dir.join(format!("scans{i}.txt"));
            std::fs::write(&list, s).unwrap();
            assert!(one(&["-sample", "2x2", "-scans", list.to_str().unwrap()]).0);
        }
        let b = std::fs::read(dir.join("001-sample1x1.jpg")).unwrap();
        for (turn, big) in (0..10).flat_map(|t| [(t, true), (t, false)]) { std::fs::write(dir.join(format!("turn{turn}{big}.jpg")), [&b[..2], &exif(turn, big), &b[2..]].concat()).unwrap(); }
    });
    assert!(all.len() > 800, "{}", all.len());
    same(tool, &all);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn pngs_gifs_and_bmps_are_what_they_are_elsewhere() {
    let Some(tool) = magick() else { return skip("ImageMagick isn't here") };
    let (dir, all) = make("others", |dir, from| {
        let one = |args: &[&str], to: String| { run(tool, &[&[from], args, &[&to]].concat()); };
        let at = |name: String| dir.join(name).to_str().unwrap().to_string();
        for (kind, depth) in [(0, 1), (0, 2), (0, 4), (0, 8), (0, 16), (2, 8), (2, 16), (3, 1), (3, 2), (3, 4), (3, 8), (4, 8), (4, 16), (6, 8), (6, 16)] {
            for lines in ["none", "PNG"] {
                let (k, d, few) = (format!("png:color-type={kind}"), format!("png:bit-depth={depth}"), (1usize << depth.min(8)).min(200).to_string());
                let mut a = vec![];
                if kind >= 4 { a.extend(["-alpha", "set", "-channel", "A", "-fx", "0.2+0.8*i/w", "+channel"]); }
                if kind == 3 { a.extend(["-colors", &few]); }
                a.extend(["-interlace", lines, "-define", &k, "-define", &d]);
                one(&a, at(format!("{kind}-{depth}-{lines}.png")));
            }
        }
        for (i, a) in [&["-interlace", "none"][..], &["-interlace", "GIF"], &["-colors", "2"], &["-colors", "7"], &["-transparent", "white"]].iter().enumerate() { one(a, at(format!("{i}.gif"))); }
        for (i, a) in [&["-type", "TrueColor"][..], &["-type", "Palette", "-colors", "200", "-compress", "none"], &["-type", "Palette", "-colors", "20", "-compress", "RLE"], &["-type", "Palette", "-colors", "16", "-compress", "none"], &["-monochrome"],
            &["-alpha", "set", "-channel", "A", "-evaluate", "set", "50%", "+channel"], &["-define", "bmp:subtype=RGB565"], &["-define", "bmp:subtype=RGB555"]].iter().enumerate() {
            // The old version writes too many dots into a row of runs, and then reads them wrongly itself.
            if i == 2 && tool == "convert" { continue; }
            for v in if i < 5 { &["", "BMP2:", "BMP3:"][..] } else { &[""] } { one(a, format!("{v}{}", at(format!("{i}{}.bmp", v.trim_end_matches(':'))))); }
        }
    });
    assert_eq!(all.len(), SIZES.len() * (30 + 5 + if tool == "convert" { 15 } else { 18 }));
    same(tool, &all);
    std::fs::remove_dir_all(dir).unwrap();
}

// ---- made here, so that the right dots are known ----

fn piece(kind: &[u8; 4], b: &[u8]) -> Vec<u8> { let k = [&kind[..], b].concat(); [&(b.len() as u32).to_be_bytes()[..], &k, &squeeze::crc32(&k).to_be_bytes()].concat() }
fn png_head(w: usize, h: usize, depth: u8, kind: u8, lines: bool) -> Vec<u8> { [b"\x89PNG\r\n\x1A\n".to_vec(), piece(b"IHDR", &[&(w as u32).to_be_bytes()[..], &(h as u32).to_be_bytes(), &[depth, kind, 0, 0, lines as u8]].concat())].concat() }
/// zlib without packing anything.
fn zlib(b: &[u8]) -> Vec<u8> {
    let n = b.len().div_ceil(65535).max(1);
    let mut z = vec![0x78, 1];
    for i in 0..n { let c = &b[i * 65535..b.len().min((i + 1) * 65535)]; z.push((i + 1 == n) as u8); z.extend((c.len() as u16).to_le_bytes()); z.extend((!(c.len() as u16)).to_le_bytes()); z.extend(c); }
    // The sum isn't looked at.
    [z, vec![0; 4]].concat()
}
fn png(w: usize, h: usize, depth: u8, kind: u8, more: &[Vec<u8>], rows: &[u8]) -> Vec<u8> { [png_head(w, h, depth, kind, false), more.concat(), piece(b"IDAT", &zlib(rows)), piece(b"IEND", b"")].concat() }
fn colour(x: usize, y: usize) -> u32 { 0xFF00_0000 | (x as u32 * 9 % 256) << 16 | (y as u32 * 5 % 256) << 8 | (x as u32 ^ y as u32) & 255 }
/// The rows of a picture made of `colour`, with each way to write a row in turn, and where each round begins.
fn rows(w: usize, h: usize, lines: bool) -> (Vec<u8>, Vec<usize>) {
    let rounds = if lines { vec![(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)] } else { vec![(0, 0, 1, 1)] };
    let (mut out, mut begins) = (vec![], vec![]);
    for (x0, y0, dx, dy) in rounds {
        begins.push(out.len());
        let mut before = vec![0u8; w * 3 + 3];
        if x0 >= w { continue; }
        for (i, y) in (y0..h).step_by(dy).enumerate() {
            let row: Vec<u8> = (x0..w).step_by(dx).flat_map(|x| colour(x, y).to_be_bytes()[1..].to_vec()).collect();
            let how = i % 5;
            out.push(how as u8);
            for (k, v) in row.iter().enumerate() {
                let (a, b, c) = (if k < 3 { 0 } else { row[k - 3] } as i32, before[k] as i32, if k < 3 { 0 } else { before[k - 3] } as i32);
                let p = a + b - c;
                let near = [a, b, c].into_iter().min_by_key(|v| (p - v).abs()).unwrap();
                out.push(v.wrapping_sub([0, a, b, (a + b) / 2, near][how] as u8));
            }
            before[..row.len()].copy_from_slice(&row);
        }
    }
    (out, begins)
}
const GREY: u32 = 0xFF80_8080;
#[test]
fn a_cut_png_shows_what_there_is() {
    let (w, h) = (61, 47);
    let full: Vec<u32> = (0..h).flat_map(|y| (0..w).map(move |x| colour(x, y))).collect();
    let made = |lines: bool| { let (r, begins) = rows(w, h, lines); let z = zlib(&r); (png_head(w, h, 8, 2, lines), z, begins) };
    for lines in [false, true] {
        let (head, z, begins) = made(lines);
        // Also in pieces of odd lengths, some of them empty, and without an end.
        for n in [z.len(), 1000, 7, 1] {
            let p = read(&[head.clone(), z.chunks(n).flat_map(|c| [piece(b"IDAT", c), piece(b"IDAT", b"")].concat()).collect()].concat()).unwrap();
            assert!(p.whole && p.px == full, "{lines} {n}");
        }
        // The file ends inside its data. 7 bytes come before the rows.
        for part in [if lines { begins[3] } else { 20 * (1 + 3 * w) }, z.len() - 200] {
            let b = [&head[..], &(z.len() as u32).to_be_bytes(), b"IDAT", &z[..7 + part]].concat();
            let p = read(&b).unwrap();
            assert!(!p.whole);
            for (i, d) in p.px.iter().enumerate() {
                let (x, y) = (i % w, i / w);
                if !lines { assert_eq!(*d, if y < part / (1 + 3 * w) { full[i] } else { GREY }, "{x} {y}"); }
                else if part == begins[3] { assert_eq!(*d, full[(y - y % 4) * w + x - x % 4], "{x} {y}"); }
                else { assert_ne!(*d, GREY); }
            }
        }
        // A wrong sum ends the data, and with nothing before it there is no picture.
        let mut bad = [head.clone(), piece(b"IDAT", &z[..3000]), piece(b"IDAT", &z[3000..])].concat();
        let last = bad.len() - 1;
        bad[last] ^= 1;
        assert!(!read(&bad).unwrap().whole);
        let mut bad = [head, piece(b"IDAT", &z)].concat();
        let last = bad.len() - 1;
        bad[last] ^= 1;
        assert_eq!(read(&bad).err().as_deref(), Some(DAMAGED));
    }
}
#[test]
fn what_a_png_says_beside_its_dots() {
    let is = |b: Vec<u8>, px: &[u32]| { let p = read(&b).unwrap(); assert_eq!(p.px, px); assert!(p.whole); };
    let three = piece(b"PLTE", &[1, 2, 3, 4, 5, 6]);
    is(png(4, 1, 2, 3, &[three.clone()], &[0, 0b00_01_10_11]), &[0xFF010203, 0xFF040506, 0xFF000000, 0xFF000000]);
    is(png(2, 1, 8, 3, &[three.clone(), piece(b"tRNS", &[7])], &[0, 0, 1]), &[0x07010203, 0xFF040506]);
    is(png(3, 1, 8, 0, &[piece(b"tRNS", &[0, 9])], &[0, 8, 9, 10]), &[0xFF080808, 0x00090909, 0xFF0A0A0A]);
    // With 16 bits both bytes count, and the rest is rounded.
    is(png(3, 1, 16, 0, &[piece(b"tRNS", &[9, 1])], &[0, 9, 1, 9, 0, 9, 200]), &[0x00090909, 0xFF090909, 0xFF0A0A0A]);
    is(png(2, 1, 8, 2, &[piece(b"tRNS", &[0, 1, 0, 2, 0, 3])], &[0, 1, 2, 3, 1, 2, 4]), &[0x00010203, 0xFF010204]);
    // Something nobody has to know, also with a wrong sum.
    let mut text = piece(b"tEXt", b"a\0b");
    is(png(1, 1, 8, 0, &[text.clone()], &[0, 5]), &[0xFF050505]);
    text[8] ^= 1;
    is(png(1, 1, 8, 0, &[text], &[0, 5]), &[0xFF050505]);
    let mut lost = piece(b"tRNS", &[7]);
    lost[9] ^= 1;
    is(png(1, 1, 8, 3, &[three.clone(), lost], &[0, 0]), &[0xFF010203]);
    let mut wrong = three.clone();
    wrong[9] ^= 1;
    for b in [png(1, 1, 8, 3, &[], &[0, 0]), png(1, 1, 8, 3, &[wrong], &[0, 0]), png(1, 1, 8, 0, &[piece(b"ABCD", b"")], &[0, 5]), png(1, 1, 8, 0, &[], &[9, 5]), png(1, 1, 8, 0, &[], &[0]),
        png(1, 1, 3, 0, &[], &[0, 5]), png(1, 1, 16, 3, &[three], &[0, 0, 0]), png_head(1, 1, 8, 0, false)] { assert_eq!(read(&b).err().as_deref(), Some(DAMAGED)); }
}
/// A GIF with 7 bits for each dot. Every code is a byte, as long as the table is emptied in time.
fn gif(screen: (u16, u16), at: [u16; 4], colours: &[u8], clear: Option<u8>, dots: &[u8]) -> Vec<u8> {
    let mut b = [&b"GIF89a"[..], &screen.0.to_le_bytes(), &screen.1.to_le_bytes(), &[if colours.is_empty() { 0 } else { 0x80 + (colours.len() / 3).ilog2() as u8 - 1 }, 0, 0], colours].concat();
    b.extend([0x21, 0xFE, 2, b'h', b'i', 0]);
    if let Some(c) = clear { b.extend([0x21, 0xF9, 4, 1, 0, 0, c, 0]); }
    b.push(0x2C);
    b.extend(at.iter().flat_map(|v| v.to_le_bytes()));
    b.extend([0, 7]);
    for c in dots.chunks(100) { b.push(c.len() as u8 + 1); b.push(0x80); b.extend(c); }
    [b, vec![1, 0x81, 0, 0x3B]].concat()
}
#[test]
fn a_gif_on_its_screen() {
    let c = [1, 2, 3, 4, 5, 6];
    let is = |b: Vec<u8>, w: u32, px: &[u32]| { let p = read(&b).unwrap(); assert_eq!((p.w, &p.px[..]), (w, px)); p.whole };
    assert!(is(gif((3, 2), [1, 1, 2, 1], &c, None, &[0, 1]), 3, &[0, 0, 0, 0, 0xFF010203, 0xFF040506]));
    assert!(is(gif((2, 1), [0, 0, 2, 1], &c, Some(1), &[0, 1]), 2, &[0xFF010203, 0]));
    // Half outside, and a screen of nothing.
    assert!(is(gif((1, 1), [1, 0, 2, 1], &c, None, &[0, 1]), 3, &[0, 0xFF010203, 0xFF040506]));
    assert!(is(gif((0, 0), [0, 0, 2, 1], &c, None, &[1, 9]), 2, &[0xFF040506, 0xFF000000]));
    assert!(!is(gif((3, 1), [0, 0, 3, 1], &c, None, &[1, 0]), 3, &[0xFF040506, 0xFF010203, GREY]));
    let many: Vec<u8> = (0..2000).map(|i| (i % 2) as u8).collect();
    assert!(read(&gif((50, 40), [0, 0, 50, 40], &c, None, &many)).unwrap().px.iter().enumerate().all(|(i, d)| *d == [0xFF010203, 0xFF040506][i % 2]));
    // A table that is full and is never emptied: from then on every code has 12 bits.
    let (dots, mut bits, mut b) = ((0..9000).map(|i| i % 2).collect::<Vec<u32>>(), (0u32, 0), gif((90, 100), [0, 0, 90, 100], &c, None, &[]));
    b.truncate(b.len() - 4);
    let mut data = vec![];
    for (i, code) in [128].iter().chain(&dots).chain(&[129]).enumerate() {
        // One entry comes with each code after the first dot.
        let have = 130 + i.saturating_sub(2);
        bits = (bits.0 | code << bits.1, bits.1 + (have as u32 + 1).next_power_of_two().ilog2().clamp(8, 12));
        while bits.1 >= 8 { data.push(bits.0 as u8); bits = (bits.0 >> 8, bits.1 - 8); }
    }
    data.push(bits.0 as u8);
    for d in data.chunks(255) { b.push(d.len() as u8); b.extend(d); }
    b.extend([0, 0x3B]);
    let p = read(&b).unwrap();
    assert!(p.whole && p.px.iter().enumerate().all(|(i, d)| *d == [0xFF010203, 0xFF040506][i % 2]));
    for b in [gif((2, 1), [0, 0, 2, 1], &[], None, &[0, 1]), gif((2, 1), [0, 0, 0, 1], &c, None, &[]), gif((2, 1), [0, 0, 2, 1], &c, None, &[])] { assert_eq!(read(&b).err().as_deref(), Some(DAMAGED)); }
}
/// `rest`: what follows the first 40 bytes of the second header, up to the dots.
fn bmp(size: u32, w: i32, h: i32, bits: u16, way: u32, rest: &[u8], dots: &[u8]) -> Vec<u8> {
    [&b"BM"[..], &[0; 8], &(54 + rest.len() as u32).to_le_bytes(), &size.to_le_bytes(), &w.to_le_bytes(), &h.to_le_bytes(), &[1, 0], &bits.to_le_bytes(), &way.to_le_bytes(), &[0; 20], rest, dots].concat()
}
#[test]
fn bmps_of_all_kinds() {
    let is = |b: Vec<u8>, w: u32, px: &[u32]| { let p = read(&b).unwrap(); assert_eq!(p.px.iter().map(|d| format!("{d:08X}")).collect::<Vec<_>>(), px.iter().map(|d| format!("{d:08X}")).collect::<Vec<_>>()); assert_eq!(p.w, w); p.whole };
    let (a, b, c, d) = (0xFF010203, 0xFF040506, 0xFF070809, 0xFF0A0B0C);
    let dots = [3, 2, 1, 6, 5, 4, 0, 0, 9, 8, 7, 12, 11, 10, 0, 0];
    // From the bottom up, unless its height is below 0.
    assert!(is(bmp(40, 2, 2, 24, 0, &[], &dots), 2, &[c, d, a, b]));
    assert!(is(bmp(40, 2, -2, 24, 0, &[], &dots), 2, &[a, b, c, d]));
    // The bytes that fill up the last row may be missing, but no dots.
    assert!(is(bmp(40, 2, 2, 24, 0, &[], &dots[..14]), 2, &[c, d, a, b]));
    assert!(!is(bmp(40, 2, 2, 24, 0, &[], &dots[..13]), 2, &[c, GREY, a, b]));
    let masks = |m: &[u32]| m.iter().flat_map(|m| m.to_le_bytes()).collect::<Vec<u8>>();
    // The fourth byte: nothing by itself, something where a mask names it, and solid when it is 0 everywhere.
    assert!(is(bmp(40, 2, 1, 32, 0, &[], &[3, 2, 1, 7, 6, 5, 4, 0]), 2, &[a, b]));
    let four = masks(&[0xFF0000, 0xFF00, 0xFF, 0xFF000000]);
    assert!(is(bmp(56, 2, 1, 32, 3, &four, &[3, 2, 1, 7, 6, 5, 4, 0]), 2, &[0x07010203, 0x00040506]));
    assert!(is(bmp(56, 2, 1, 32, 3, &four, &[3, 2, 1, 0, 6, 5, 4, 0]), 2, &[a, b]));
    assert!(is(bmp(40, 1, 1, 32, 3, &masks(&[0xFF, 0xFF00, 0xFF0000]), &[1, 2, 3, 0]), 1, &[a]));
    // 5 and 6 bits, and masks that say nothing or all.
    assert!(is(bmp(40, 2, 1, 16, 0, &[], &[0xFF, 0x7F, 3, 0]), 2, &[0xFFFFFFFF, 0xFF000019]));
    assert!(is(bmp(40, 2, 1, 16, 3, &masks(&[0xF800, 0x7E0, 0x1F]), &[0, 0xF8, 0x20, 0]), 2, &[0xFFFF0000, 0xFF000400]));
    assert!(is(bmp(40, 1, 1, 32, 3, &masks(&[0, !0, 0x8000_0001]), &[255; 4]), 1, &[0xFF00FFFF]));
    let two = [3, 2, 1, 0, 6, 5, 4, 0];
    // Too few colours, and rows of 4 bytes each.
    let few = |bits, dots: &[u8]| { let mut f = bmp(40, 3, 1, bits, 0, &two, dots); f[46] = 2; f };
    assert!(is(few(8, &[0, 1, 2, 0]), 3, &[a, b, 0xFF000000]));
    assert!(is(few(4, &[0x01, 0x20, 0, 0]), 3, &[a, b, 0xFF000000]));
    assert!(is(few(1, &[0b0100_0000, 0, 0, 0]), 3, &[a, b, a]));
    let runs = |bits, way, dots: &[u8]| { let mut f = bmp(40, 4, 2, bits, way, &two, dots); f[46] = 2; f };
    // Two alike, one as it is, the next row, one passed over, and an end that comes early.
    assert!(is(runs(8, 1, &[2, 1, 0, 3, 0, 1, 1, 0, 0, 0, 0, 2, 1, 0, 9, 1, 0, 1]), 4, &[a, b, b, b, b, b, a, b]));
    assert!(is(runs(4, 2, &[3, 0x10, 0, 0, 0, 3, 0x01, 0x10, 1, 0x10, 0, 1]), 4, &[a, b, b, b, b, a, b, a]));
    // Cut: what lies behind the last place is missing, and what was passed over isn't.
    assert!(!is(runs(8, 1, &[2, 1, 0]), 4, &[GREY, GREY, GREY, GREY, b, b, GREY, GREY]));
    assert!(!is(runs(8, 1, &[1, 1, 0, 0, 0, 2, 2, 0, 1, 1]), 4, &[a, a, b, GREY, b, a, a, a]));
    for f in [runs(8, 1, &[2]), runs(8, 1, &[0, 3]), bmp(40, 1, 1, 24, 0, &[], &[1]), bmp(40, 1, 1, 32, 0, &[], &[1, 2, 3])] { assert_eq!(read(&f).err().as_deref(), Some(DAMAGED)); }
    // Nobody is told a size that `read` then refuses.
    for way in [4, 5, 9] { assert_eq!(picture::size(&bmp(40, 1, 1, 24, way, &[], &dots)), None); }
    // OS/2's: 12 bytes, and colours of 3.
    assert!(is([&b"BM"[..], &[0; 8], &[32, 0, 0, 0, 12, 0, 0, 0, 2, 0, 1, 0, 1, 0, 1, 0, 3, 2, 1, 6, 5, 4, 0x40, 0, 0, 0]].concat(), 2, &[a, b]));
    for f in [bmp(40, 1, i32::MIN, 24, 0, &[], &dots), bmp(40, 1, 1 << 14 | 1, 24, 0, &[], &dots)] { assert_eq!(read(&f).err().as_deref(), Some(BIG)); }
    for f in [bmp(40, -1, 1, 24, 0, &[], &dots), bmp(40, 1, 0, 24, 0, &[], &dots), bmp(40, 1, 1, 24, 0, &[], &[]), bmp(40, 1, 1, 5, 0, &[], &dots), bmp(40, 1, 1, 24, 1, &[], &dots), bmp(40, 4, -2, 8, 1, &two, &dots), bmp(40, 1, 1, 24, 9, &[], &dots)] { assert_eq!(read(&f).err().as_deref(), Some(DAMAGED)); }
    assert_eq!(read(&bmp(40, 1, 1, 0, 5, &[], &dots)).err().as_deref(), Some(BMP));
}

// ---- damage ----

/// A grey progressive JPEG with as many rounds as one wants. In the first all blocks are the same, and the others say in a few bytes that nothing changes.
fn grey(side: u16, rounds: usize) -> Vec<u8> {
    let part = |kind: u8, b: &[u8]| [&[0xFF, kind][..], &(b.len() as u16 + 2).to_be_bytes(), b].concat();
    let table = |which: u8, sign: u8| part(0xC4, &[&[which, 1][..], &[0; 15], &[sign]].concat());
    let blocks = (side as usize).div_ceil(8).pow(2);
    let s = side.to_be_bytes();
    let mut b = [&[0xFF, 0xD8][..], &part(0xDB, &[&[0][..], &[1; 64]].concat()), &part(0xC2, &[8, s[0], s[1], s[0], s[1], 1, 1, 0x11, 0]), &table(0, 0), &table(0x10, 0xE0), &part(0xDA, &[1, 1, 0, 0, 0, 0]), &vec![0; blocks.div_ceil(8)]].concat();
    // 15 bits for 32,767 blocks: a zero, and how many more there are than 16,384.
    let mut bits: Vec<u8> = (0..blocks.div_ceil(32767)).flat_map(|_| (0..15).map(|i| (1..14).contains(&i) as u8)).collect();
    bits.resize(bits.len().next_multiple_of(8), 0);
    let nothing: Vec<u8> = bits.chunks(8).map(|c| c.iter().fold(0, |a, b| a << 1 | b)).flat_map(|v| if v == 0xFF { vec![v, 0] } else { vec![v] }).collect();
    for _ in 0..rounds { b.extend(part(0xDA, &[1, 1, 0, 1, 63, 0x10])); b.extend(&nothing); }
    [b, vec![0xFF, 0xD9]].concat()
}
#[test]
fn a_jpeg_of_thousands_of_rounds_ends() {
    let p = read(&grey(64, 3)).unwrap();
    assert!(p.whole && p.px.iter().all(|d| *d == GREY));
    // How long that takes goes by the computer, and GitHub's are twice as fast on some days as on others. So it is compared with the same picture in ten rounds, which are usual. The large one is
    // stopped by how many blocks were looked at, after 26 rounds, and the small one after 100. That one is over too soon to be measured once.
    for (side, rounds, times, most) in [(7000, 2000, 1, 4), (640, 5000, 20, 14)] {
        let took = |rounds: usize, whole: bool| {
            let (b, t) = (grey(side, rounds), worked());
            for _ in 0..times { let p = read(&b).unwrap(); assert!(p.whole == whole && p.w == side as u32); }
            worked() - t
        };
        let (few, many) = (took(10, true), took(rounds, false));
        println!("{side}: {few:?} for ten rounds, {many:?} for {rounds}");
        assert!(many < few * most, "{side}: {few:?} for ten rounds, {many:?} for {rounds}");
    }
}
#[test]
fn lies_about_the_size_cost_nothing() {
    let part = |w: u16, h: u16, n: u8, kind: u8| [&[0xFF, 0xD8, 0xFF, 0xDB, 0, 67, 0][..], &[1; 64], &[0xFF, kind, 0, 8 + 3 * n, 8], &h.to_be_bytes(), &w.to_be_bytes(), &[n], &[1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0, 4, 0x11, 0][..3 * n as usize], &[0xFF, 0xDA, 0, 8, 1, 1, 0, 0, if kind == 0xC2 { 0 } else { 63 }, 0, 0]].concat();
    for (w, h, why) in [(16385, 1, BIG), (1, 16385, BIG), (16384, 16384, BIG), (8193, 8192, BIG), (u32::MAX, u32::MAX, BIG), (0, 5, DAMAGED), (5, 0, DAMAGED)] {
        let no = |b: Vec<u8>, why| { assert_eq!(picture::size(&b), None); assert_eq!(read(&b).err().as_deref(), Some(why), "{w} x {h}"); };
        no(png(w as usize, h as usize, 8, 0, &[], &[0, 0]), why);
        if w < i32::MAX as u32 { no(bmp(40, w as i32, h as i32, 24, 0, &[], &[0; 9]), why); }
        if let (Ok(w), Ok(h)) = (w.try_into(), h.try_into()) {
            if w > 0 { no(gif((w, h), [0, 0, w, h], &[0; 6], None, &[0]), why); }
            no(part(w, h, 1, 0xC0), if h == 0 { JPEG } else { why });
        }
    }
    // A progressive one needs more. Nothing here is asked for that isn't there either.
    for b in [part(8000, 8000, 3, 0xC2), part(8000, 8000, 3, 0xC0)] { assert_eq!(read(&b).err().as_deref(), Some(BIG)); }
    // The rows that are worked on count too: this one stays below the limit only without them.
    let mut b = part(16384, 1824, 3, 0xC2);
    for i in [82, 85, 88] { b[i] = 0x44; }
    assert_eq!(read(&b).err().as_deref(), Some(BIG));
    for (n, kind) in [(2, 0xC0), (4, 0xC0), (1, 0xC3), (1, 0xC9), (3, 0xCA)] { assert_eq!(read(&part(8, 8, n, kind)).err().as_deref(), Some(JPEG), "{n} {kind:x}"); }
    let b = png(100, 100, 8, 0, &[], &[0; 10100]);
    assert_eq!(picture::read(&b, 39999).err().as_deref(), Some(FULL));
    assert!(picture::read(&b, 40000).is_ok());
    let b = grey(800, 1);
    assert_eq!(picture::read(&b, 800 * 800 * 6 - 1).err().as_deref(), Some(FULL));
    assert!(picture::read(&b, 800 * 800 * 6).is_ok());
    // Two letters and a number that fits aren't enough.
    let mut text = bmp(40, 1, 1, 24, 0, &[], &[0; 4]);
    text[26] = b' ';
    for b in [&text[..], b"", b"BM", b"BMW is a maker of cars, and this is a text about it.", b"\x89PNG", b"GIF88a", b"\xFF\xD8"] { assert_eq!(read(b).err().as_deref(), Some(OTHER)); }
    for b in [&b"\x89PNG\r\n\x1A\n"[..], b"GIF89a", b"\xFF\xD8\xFF", b"\xFF\xD8\xFF\xD9"] { assert_eq!(read(b).err().as_deref(), Some(DAMAGED)); }
}
/// A PNG whose rows were really packed, as `n` times the same.
fn packed(head: Vec<u8>, row: Vec<u8>, n: usize) -> Vec<u8> {
    use std::{io::Write, process::Stdio};
    let mut c = Command::new("gzip").args(["-6", "-c"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut i = c.stdin.take().unwrap();
    std::thread::spawn(move || for _ in 0..n { i.write_all(&row).unwrap(); });
    // gzip has 10 bytes in front, zlib 2.
    [head, piece(b"IDAT", &[&[0x78, 1], &c.wait_with_output().unwrap().stdout[10..]].concat())].concat()
}
/// Two ways to make a small file cost much: very many pieces, and very many blocks that each bring their own codes and give nothing, or one byte.
#[test]
fn a_png_in_a_million_pieces() {
    let (head, z) = (png_head(1, 1, 8, 2, false), zlib(&[0, 1, 2, 3]));
    let b = [head, z.chunks(1).flat_map(|c| [piece(b"IDAT", c), piece(b"IDAT", b"").repeat(50_000)].concat()).collect(), piece(b"IDAT", &[0]).repeat(1_000_000)].concat();
    assert_eq!(read(&b).unwrap().px, [0xFF010203]);
    let took = taken(&b, 1 << 20);
    assert!(took < 1 << 20, "{took}");
}
#[test]
fn a_png_of_a_million_blocks() {
    for gives in [false, true] {
        let mut bits = Vec::new();
        let mut put = |v: u32, n: u32| for i in 0..n { bits.push(v >> i & 1); };
        // 257 codes and 1 for places. Of the codes for lengths only 0, 1 and 18 are there: 1 bit for "many zeros", 2 for the others.
        let block = |put: &mut dyn FnMut(u32, u32)| {
            for (v, n) in [(0, 1), (2, 2), (0, 5), (0, 5), (14, 4)] { put(v, n); }
            for sign in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1] { put(match sign { 18 => 1, 0 | 1 => 2, _ => 0 }, 3); }
            // The byte 0 and the end have a bit each: one, 255 zeros, one, and one zero for places.
            for (v, n) in [(3, 2), (0, 1), (127, 7), (0, 1), (106, 7), (3, 2), (1, 2)] { put(v, n); }
            if gives { put(0, 1); }
            put(1, 1);
        };
        for _ in 0..8 { block(&mut put); }
        let eight: Vec<u8> = bits.chunks(8).map(|c| c.iter().enumerate().fold(0, |a, (i, b)| a | (*b as u8) << i)).collect();
        assert_eq!(bits.len() % 8, 0);
        let b = [png_head(8000, 8000, 8, 0, false), piece(b"IDAT", &[&[0x78, 1][..], &eight.repeat(500_000)].concat())].concat();
        let t = worked();
        let r = read(&b);
        let t = worked() - t;
        println!("{} MB in {t:?}", b.len() >> 20);
        // Something came out of the first ones, or the blocks aren't what they should be.
        assert_eq!(r.map(|p| (p.whole, p.px[0])).ok(), gives.then_some((false, 0xFF00_0000)));
        assert!(t < Duration::from_secs(4), "{t:?}");
    }
}
/// The largest there is, and nothing is taken for it that isn't needed.
#[test]
fn the_largest_one_fits() {
    let p = read(&packed(png_head(8192, 8192, 16, 6, false), vec![0; 8192 * 8 + 1], 8192)).unwrap();
    assert!(p.whole && p.px.iter().all(|d| *d == 0));
}
#[test]
fn a_row_is_repeated_from_far_back() {
    let mut d = Dice(7);
    let row: Vec<u8> = (0..30001).map(|i| if i == 0 { 0 } else { d.next() as u8 }).collect();
    let b = packed(png_head(10000, 40, 8, 2, false), row.clone(), 40);
    assert!(b.len() < 100_000, "nothing was repeated");
    let p = read(&b).unwrap();
    assert!(p.whole && p.px.iter().enumerate().all(|(i, d)| d.to_be_bytes()[1..] == row[1 + i % 10000 * 3..][..3]));
}
#[test]
fn cut_and_changed_files_do_no_harm() {
    let (w, h) = (61, 47);
    let mut all = vec![("lines", [png_head(w, h, 8, 2, true), piece(b"IDAT", &zlib(&rows(w, h, true).0))].concat()), ("rows", [png_head(w, h, 8, 2, false), piece(b"IDAT", &zlib(&rows(w, h, false).0))].concat()),
        ("gif", gif((70, 50), [3, 3, 61, 47], &[9; 384], Some(3), &(0..61 * 47).map(|i| (i % 128) as u8).collect::<Vec<_>>())),
        ("bmp", bmp(40, 61, 47, 24, 0, &[], &vec![7; 184 * 47])), ("runs", bmp(40, 90, 9, 8, 1, &[5; 1024], &[9, 1, 0, 3, 1, 2, 3, 0, 0, 0, 0, 2, 3, 1].repeat(12))), ("rounds", grey(200, 9))];
    let dir = temp("hurt");
    if let Some(tool) = magick() && Command::new("cjpeg").arg("-version").output().is_ok() {
        std::fs::create_dir_all(&dir).unwrap();
        let from = dir.join("from.ppm");
        std::fs::write(&from, sample(100, 75)).unwrap();
        for a in [&["-sample", "2x2"][..], &["-restart", "2B"], &["-progressive"], &["-progressive", "-restart", "3B", "-sample", "2x1"]] { all.push(("jpeg", run("cjpeg", &[a, &[from.to_str().unwrap()]].concat()))); }
        for a in ["gif:-", "png:-", "bmp:-"] { all.push((a, run(tool, &[from.to_str().unwrap(), "-colors", "50", a]))); }
        std::fs::remove_dir_all(&dir).unwrap();
    } else { skip("ImageMagick or cjpeg isn't here"); }
    let mut d = Dice(88172645463325252);
    for (name, b) in &all {
        let (whole, mut shown) = (read(b).unwrap(), 0);
        assert!(whole.whole, "{name}");
        for i in 0..1200 {
            let mut c = b.clone();
            match i % 3 {
                0 => c.truncate(d.below(b.len())),
                // Anywhere, or in the first bytes, which say most.
                k => { let n = if k == 1 { c.len() } else { c.len().min(700) }; for _ in 0..1 + d.below(5) { let at = d.below(n); c[at] = d.next() as u8; } }
            }
            // The sums of a PNG are made right again, or nothing behind them is ever looked at.
            let mut at = 8;
            while i % 3 != 0 && c.starts_with(b"\x89PNG") && at + 12 <= c.len() {
                let n = u32::from_be_bytes(c[at..at + 4].try_into().unwrap()) as usize;
                if at + 12 + n > c.len() { break; }
                let s = squeeze::crc32(&c[at + 4..at + 8 + n]).to_be_bytes();
                c[at + 8 + n..at + 12 + n].copy_from_slice(&s);
                at += 12 + n;
            }
            let t = worked();
            if let Ok(p) = read(&c) { shown += 1; if i % 3 == 0 { assert_eq!((p.w, p.h), (whole.w, whole.h)); } }
            let t = worked() - t;
            assert!(t < Duration::from_secs(2), "{name} took {t:?}");
        }
        assert!(shown > 300, "{name}: only {shown} of 1200 were shown");
    }
}
#[test]
fn a_damaged_jpeg_goes_on_at_the_next_marker() {
    if Command::new("cjpeg").arg("-version").output().is_err() { return skip("cjpeg isn't here"); }
    let from = temp("marks.ppm");
    std::fs::write(&from, sample(96, 80)).unwrap();
    let make = |a: &[&str]| run("cjpeg", &[a, &["-sample", "1x1", from.to_str().unwrap()]].concat());
    // One marker for each row of blocks, of which there are ten.
    let b = make(&["-restart", "1"]);
    let marks: Vec<usize> = b.windows(2).enumerate().filter(|(_, w)| w[0] == 0xFF && (0xD0..0xD8).contains(&w[1])).map(|m| m.0).collect();
    assert_eq!(marks.len(), 9);
    let good = read(&b).unwrap().px;
    let row = |px: &[u32], r: usize| px[r * 8 * 96..(r + 1) * 8 * 96].to_vec();
    // The end of the third row is lost, then its marker too, then two rows whole.
    for (cut, lost) in [(marks[2] - 20..marks[2], 2..3), (marks[2] - 20..marks[2] + 2, 2..4), (marks[1] + 2..marks[3], 2..4)] {
        let mut c = b.clone();
        c.drain(cut.clone());
        let p = read(&c).unwrap();
        assert!(!p.whole);
        for r in 0..10 { assert_eq!(row(&p.px, r) == row(&good, r), !lost.contains(&r), "row {r} without {cut:?}"); }
    }
    // Without markers what follows is grey, and what came before is as it was.
    let b = make(&[]);
    let p = read(&b[..b.len() / 2]).unwrap();
    assert!(!p.whole && row(&p.px, 0) == good[..768] && row(&p.px, 9).iter().all(|d| *d == GREY));
    // In rounds everything is there at once, only less of it.
    let b = make(&["-progressive"]);
    let p = read(&b[..b.len() / 2]).unwrap();
    assert!(!p.whole && !p.px.contains(&GREY) || p.px.iter().filter(|d| **d == GREY).count() < 100);
    assert!(read(&b[..b.len() - 2]).is_ok_and(|p| !p.whole && p.px == good));
    // A table that comes later is for others: this colour has begun with the one before.
    let last = b.windows(2).rposition(|w| w == [0xFF, 0xDA]).unwrap();
    assert!(read(&[&b[..last], &[0xFF, 0xDB, 0, 67, 0], &[1; 64], &b[last..]].concat()).is_ok_and(|p| p.whole && p.px == good));
    std::fs::remove_file(from).unwrap();
}

// ---- in a window ----

use picture::{Picture, show::{self, View}};
const BESIDE: u32 = 0x123456;
fn shown(p: &Picture, v: &View) -> Vec<u32> { let mut o = vec![7; (v.w * v.h) as usize]; show::draw(p, v, [0, 0, v.w, v.h], BESIDE, &mut o); o }
#[test]
fn a_picture_fits_its_window() {
    let of = |w: u32, h: u32| Picture { w, h, px: (0..w * h).map(|i| colour((i % w) as usize, (i / w) as usize)).collect(), whole: true };
    // Smaller than the window: as it is, in the middle.
    let (p, plain) = (of(4, 2), |x: usize, y: usize| colour(x, y) & 0xFF_FFFF);
    let v = View::new(8, 6, &p);
    assert_eq!((v.x, v.y, v.size()), (2, 2, (4, 2)));
    for (i, d) in shown(&p, &v).iter().enumerate() { let (x, y) = (i % 8, i / 8); assert_eq!(*d, if (2..6).contains(&x) && (2..4).contains(&y) { plain(x - 2, y - 2) } else { BESIDE }, "{x} {y}"); }
    // Larger: the average of what falls together, and the whole width is used.
    let p = Picture { w: 4, h: 4, px: [0xFF000000, 0xFF000004, 0xFF100000, 0xFF100000, 0xFF000008, 0xFF000004, 0xFF100000, 0xFF100000].into_iter().chain([0xFFFFFFFF; 8]).collect(), whole: true };
    assert_eq!(shown(&p, &View::new(2, 2, &p)), [0x000004, 0x100000, 0xFFFFFF, 0xFFFFFF]);
    // What one can see through has no say in the colour, and there are squares behind it.
    let p = Picture { w: 2, h: 1, px: vec![0xFF_FF0000, 0x00_00FF00], whole: true };
    assert_eq!(shown(&p, &View::new(1, 1, &p)), [0xD85858]);
    let p = Picture { w: 9, h: 1, px: vec![0; 9], whole: true };
    assert_eq!(shown(&p, &View::new(9, 1, &p)), [[0xB0B0B0; 8].as_slice(), &[0x808080]].concat());
    // Twice as large around the middle, and no further than 32 times; back again it fits.
    let p = of(4, 4);
    let mut v = View::new(4, 4, &p);
    v.zoom(2.0);
    assert_eq!((v.x, v.y, v.size()), (-2, -2, (8, 8)));
    assert_eq!(shown(&p, &v)[..4], [plain(1, 1), plain(1, 1), plain(2, 1), plain(2, 1)]);
    assert_eq!(v.drag(-100, 1), (-2, 1));
    assert_eq!((v.x, v.y), (-4, -1));
    v.zoom(1000.0);
    assert_eq!(v.size(), (128, 128));
    v.zoom(0.0);
    assert_eq!((v.x, v.y, v.size()), (0, 0, (4, 4)));
}
#[test]
fn a_moved_picture_is_the_same_as_a_new_one() {
    let mut d = Dice(99);
    for i in 0..400 {
        let (w, h) = (1 + d.below(90) as u32, 1 + d.below(90) as u32);
        let p = Picture { w, h, px: (0..w * h).map(|_| d.next() as u32).collect(), whole: true };
        let mut v = View::new(1 + d.below(60) as i32, 1 + d.below(60) as i32, &p);
        let mut o = shown(&p, &v);
        for _ in 0..12 {
            if d.below(3) == 0 { v.zoom([0.8, 1.25, 3.0, 0.1][d.below(4)]); o = shown(&p, &v); }
            let far = [5, 200][d.below(2)];
            let by = v.drag(d.below(2 * far + 1) as i32 - far as i32, d.below(2 * far + 1) as i32 - far as i32);
            show::moved(&p, &v, by, BESIDE, &mut o);
            assert!(o == shown(&p, &v), "{i}: {v:?} by {by:?}");
            let (tw, th) = v.size();
            assert!(tw <= v.w as i64 || v.x <= 0 && v.x as i64 + tw >= v.w as i64);
            assert!(th <= v.h as i64 || v.y <= 0 && v.y as i64 + th >= v.h as i64);
        }
    }
    // The largest one, as small as it gets.
    let p = Picture { w: 16384, h: 4096, px: vec![0x80FF_FFFF; 1 << 26], whole: true };
    let (v, t) = (View::new(1240, 680, &p), worked());
    let o = shown(&p, &v);
    println!("the largest: {:?}", worked() - t);
    assert!(o.iter().all(|d| [BESIDE, 0xD8D8D8, 0xC0C0C0].contains(d)));
}
