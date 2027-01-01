//! Recipes in `apps/` and the packed files they name, without a virtual computer. A recipe or an archive that says something wrong ends in one sentence, with nothing for the disk.
use axiom_host::apps::{self, Lack};
use std::{fs, path::Path};
mod common;
use common::temp;

const GOOD: &str = r#"# About it
name = "Some App"
version = "1.2.3"
released = "2026-12-22"
licence = "MPL-2.0"

file = "some-1.2.3.tar.zst"
sum = "SUM"
start = "bin/some"
opens = ["http", "html"]
needs = []
assistant = false
"#;
fn good() -> String { GOOD.replace("SUM", &"0a".repeat(32)) }
fn no(text: &str) -> String { apps::recipe("some", text).err().unwrap_or_else(|| panic!("it was taken:\n{text}")) }

#[test]
fn a_recipe_says_what_it_says() {
    let r = apps::recipe("some", &good()).unwrap();
    assert_eq!((r.name.as_str(), r.version.as_str(), r.file.as_str(), r.start.as_str()), ("Some App", "1.2.3", "some-1.2.3.tar.zst", "/apps/some/1.2.3/bin/some"));
    assert_eq!(r.sum, "0a".repeat(32));
    assert_eq!(r.list("opens"), ["http", "html"]);
    assert!(r.list("needs").is_empty() && r.list("asks").is_empty());
}
#[test]
fn a_recipe_with_a_mistake_names_its_line() {
    let g = good();
    // Whatever is there twice, unknown, of another kind, or not whole.
    for (line, why) in [("name = \"Again\"", "twice"), ("smu = \"x\"", "smu"), ("needs = \"network\"", "needs"), ("built = [\"x\"]", "built"), ("built = true", "built"), ("asks = true", "asks"), ("reaches", ""), ("built = \"x", "built"),
        ("built = x", "built"), ("asks = [\"a\" \"b\"]", "asks"), ("asks = [\"a\",", "asks"), ("built = \"a\" b", "built"), ("built = \"a\\nb\"", "built"), ("built = \"a\"b\"", "built"), ("[table]", ""), ("= \"x\"", ""), ("built = \"a\tb\"", "built")] {
        let e = no(&format!("{g}{line}\n"));
        assert!(e.contains("line 13") && e.contains(why), "{line}: {e}");
    }
    for key in ["name", "version", "released", "licence", "file", "sum", "start"] {
        let without: String = g.lines().filter(|l| !l.starts_with(&format!("{key} "))).map(|l| format!("{l}\n")).collect();
        assert!(no(&without).contains(key), "{key}");
        let empty: String = g.lines().map(|l| if l.starts_with(&format!("{key} ")) { format!("{key} = \"\"\n") } else { format!("{l}\n") }).collect();
        assert!(no(&empty).contains(key), "{key} is empty");
    }
    for (from, to) in [("some-1.2.3.tar.zst", "../some.tar.zst"), ("some-1.2.3.tar.zst", "a/b.tar.zst"), ("some-1.2.3.tar.zst", ".."), ("some-1.2.3.tar.zst", "some.zip"), ("\"bin/some\"", "\"/apps/some/bin/some\""), ("\"bin/some\"", "\"../../../axiom/shell\""), ("\"bin/some\"", "\"bin/\""), ("\"bin/some\"", "\"bin//some\""),
        ("\"1.2.3\"", "\"1/2\""), ("\"1.2.3\"", "\"..\""), ("\"1.2.3\"", "\"1.2 b\""), ("\"1.2.3\"", "\"123456789012345678901234567890123\""), ("Some App", "Some\u{202e}App"), ("Some App", "Some\u{200b}App"), ("Some App", "\u{3164}"), ("Some App", "a\u{115f}"), ("Some App", "a\u{1160}"), ("Some App", "a\u{ffa0}"),
        ("\"1.2.3\"", "\"app\""), ("\"1.2.3\"", "\"icon\""), ("Some App", "An app whose name has one letter too many"), ("sum = ", "signed-by = \"2b\"\nsum = "), ("assistant", "icon = \"../icon\"\nassistant"), ("\"http\"", "\"h ttp\""), ("\"http\"", "\"\""), ("2026-12-22", "2026-13-22"), ("2026-12-22", "2026-02-29"), ("2026-12-22", "22.12.2026"), ("2026-12-22", "2026-12-2"), ("0a0a", "0A0A"), ("0a0a", "0a0"), ("0a0a", "zz0a")] {
        no(&g.replacen(from, to, 1));
    }
    for id in ["", "Some", "a b", "..", "a/b", "ä", "built", "abcdefghijklmnopqrstuvwxyz0123456"] { assert!(apps::recipe(id, &g).is_err(), "{id}"); }
}
#[test]
fn an_old_version_says_so() {
    let r = apps::recipe("some", &good()).unwrap();
    let of = |d: &str| apps::day(d).unwrap();
    assert_eq!((of("1970-01-01"), of("2000-03-01"), of("2026-12-22")), (0, 11017, 20809));
    assert_eq!(r.old(of("2026-12-22")), None);
    assert_eq!(r.old(of("2027-01-05")), None);
    assert_eq!(r.old(of("2027-01-06")).unwrap(), "This version of Some App is 15 days old and may have known problems.");
    // A clock that is wrong.
    assert_eq!(r.old(of("2020-01-01")), None);
}

fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
/// One entry of a tar archive, with any name, kind and size stated.
fn entry(name: &str, kind: u8, says: usize, data: &[u8]) -> Vec<u8> {
    let mut h = vec![0; 512];
    h[..name.len()].copy_from_slice(name.as_bytes());
    h[100..108].copy_from_slice(b"0000755\0");
    h[124..136].copy_from_slice(format!("{says:011o}\0").as_bytes());
    h[156] = kind;
    if b"12".contains(&kind) { h[157..168].copy_from_slice(b"/etc/passwd"); }
    h[257..265].copy_from_slice(b"ustar\x0000");
    h[148..156].fill(b' ');
    let sum: u32 = h.iter().map(|b| *b as u32).sum();
    h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    h.extend(data);
    h.resize(h.len().next_multiple_of(512), 0);
    h
}
fn file(name: &str, data: &[u8]) -> Vec<u8> { entry(name, b'0', data.len(), data) }
/// What zstd makes of something, without packing it: a frame of raw blocks. So these tests need no program for it.
fn packed(b: &[u8]) -> Vec<u8> {
    let mut z = vec![0x28, 0xB5, 0x2F, 0xFD, 0xA0];
    z.extend((b.len() as u32).to_le_bytes());
    let all: Vec<&[u8]> = b.chunks(1 << 17).collect();
    for (i, c) in all.iter().enumerate() { z.extend(&((c.len() as u32) << 3 | (i + 1 == all.len()) as u32).to_le_bytes()[..3]); z.extend(*c); }
    z
}
fn tar(all: &[Vec<u8>]) -> Vec<u8> { packed(&[all.concat(), vec![0; 1024]].concat()) }
fn crc(b: &[u8]) -> u32 { !b.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 })) }
/// A PNG with see-through dots, `0xAARRGGBB`, without packing it.
fn png(w: usize, h: usize, dot: impl Fn(usize, usize) -> u32) -> Vec<u8> {
    let raw: Vec<u8> = (0..h).flat_map(|y| std::iter::once(0).chain((0..w).flat_map(|x| dot(x, y).rotate_left(8).to_be_bytes()).collect::<Vec<_>>())).collect();
    let mut z = vec![0x78, 1];
    let all: Vec<&[u8]> = raw.chunks(0xFFFF).collect();
    for (i, c) in all.iter().enumerate() { z.push((i + 1 == all.len()) as u8); z.extend((c.len() as u16).to_le_bytes()); z.extend((!(c.len() as u16)).to_le_bytes()); z.extend(*c); }
    let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), c| { let a = (a + *c as u32) % 65521; (a, (a + b) % 65521) });
    z.extend((b << 16 | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1A\n".to_vec();
    let head = [&(w as u32).to_be_bytes()[..], &(h as u32).to_be_bytes(), &[8, 6, 0, 0, 0]].concat();
    for (kind, data) in [(b"IHDR", &head), (b"IDAT", &z), (b"IEND", &vec![])] { let all = [&kind[..], data].concat(); out.extend((data.len() as u32).to_be_bytes()); out.extend(&all); out.extend(crc(&all).to_be_bytes()); }
    out
}
/// The same for gzip: stored blocks, and the sum and the length that it ends with.
fn gzipped(b: &[u8]) -> Vec<u8> {
    let mut z = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 3];
    let all: Vec<&[u8]> = b.chunks(0xFFFF).collect();
    for (i, c) in all.iter().enumerate() { z.push((i + 1 == all.len()) as u8); z.extend((c.len() as u16).to_le_bytes()); z.extend((!(c.len() as u16)).to_le_bytes()); z.extend(*c); }
    z.extend(crc(b).to_le_bytes());
    z.extend((b.len() as u32).to_le_bytes());
    z
}
/// A folder like `apps/`, with one recipe and its packed file.
fn folder(name: &str, z: &[u8]) -> std::path::PathBuf {
    let dir = temp(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("some")).unwrap();
    fs::create_dir_all(dir.join("built")).unwrap();
    fs::write(dir.join("some/recipe.toml"), GOOD.replace("SUM", &hex(&common::sha256(z)))).unwrap();
    fs::write(dir.join("built/some-1.2.3.tar.zst"), z).unwrap();
    dir
}
#[test]
fn an_app_gets_on_the_disk_whole_or_not_at_all() {
    let z = tar(&[entry("bin/", b'5', 0, b""), file("bin/some", b"program"), file("text", b"words")]);
    let dir = folder("apps-good", &z);
    let (r, files) = apps::find(&dir, "some").unwrap();
    assert_eq!(r.name, "Some App");
    assert_eq!(files.into_iter().collect::<Vec<_>>(), [("/apps/some/1.2.3/bin/some".to_string(), b"program".to_vec()), ("/apps/some/1.2.3/text".into(), b"words".to_vec()), ("/apps/some/App".into(), b"name Some App\nversion 1.2.3\nstart /apps/some/1.2.3/bin/some\nopens http html\n".to_vec())]);
    assert_eq!(apps::names(&dir).unwrap(), ["some"]);
    // One byte is another one.
    let at = dir.join("built/some-1.2.3.tar.zst");
    let mut bad = z.clone();
    *bad.last_mut().unwrap() ^= 1;
    fs::write(&at, bad).unwrap();
    assert!(matches!(apps::find(&dir, "some"), Err(Lack::Wrong(e)) if e == "apps/built/some-1.2.3.tar.zst isn't the file that the recipe of Some App names. It was changed, or built again."));
    // Nothing in it is looked at before the sum was right: this one can't be unpacked at all.
    fs::write(&at, b"no archive").unwrap();
    assert!(matches!(apps::find(&dir, "some"), Err(Lack::Wrong(e)) if e.contains("isn't the file that the recipe of Some App names")));
    fs::remove_file(&at).unwrap();
    assert!(matches!(apps::find(&dir, "some"), Err(Lack::Missing(e)) if e == "Some App isn't here yet: apps/built/some-1.2.3.tar.zst is missing."));
    fs::write(dir.join("some/build.sh"), "").unwrap();
    assert!(matches!(apps::find(&dir, "some"), Err(Lack::Missing(e)) if e == "Some App isn't here yet: apps/built/some-1.2.3.tar.zst is missing. apps/some/build.sh makes it, which takes hours."));
    // One that is only fetched doesn't take hours.
    fs::rename(dir.join("some/build.sh"), dir.join("some/get.sh")).unwrap();
    assert!(matches!(apps::find(&dir, "some"), Err(Lack::Missing(e)) if e == "Some App isn't here yet: apps/built/some-1.2.3.tar.zst is missing. apps/some/get.sh gets it."));
    fs::write(dir.join("some/recipe.toml"), "smu = \"x\"\n").unwrap();
    assert!(matches!(apps::find(&dir, "some"), Err(Lack::Wrong(e)) if e.contains("apps/some/recipe.toml") && e.contains("line 1")));
    fs::remove_dir_all(dir).unwrap();
}
/// Some makers publish that. Only the packing is another: what may be in it is the same.
#[test]
fn a_gzipped_app_is_read_like_a_zst() {
    let (gz, zst) = (apps::recipe("some", &good().replace(".tar.zst", ".tar.gz")).unwrap(), apps::recipe("some", &good()).unwrap());
    let whole = [entry("bin/", b'5', 0, b""), file("bin/some", b"program"), file("text", &[7; 200_000]), vec![0; 1024]].concat();
    let z = gzipped(&whole);
    assert_eq!(apps::unpack(&gz, &z).unwrap(), apps::unpack(&zst, &packed(&whole)).unwrap());
    // The name says what it is, not the first bytes.
    assert!(apps::unpack(&zst, &z).is_err() && apps::unpack(&gz, &packed(&whole)).is_err());
    for n in [0, 1, 9, 10, 100, z.len() / 2, z.len() - 8, z.len() - 1] { assert!(apps::unpack(&gz, &z[..n]).is_err(), "cut after {n}"); }
    let mut bad = z.clone();
    bad[300] ^= 1;
    assert!(apps::unpack(&gz, &bad).is_err());
    assert!(apps::unpack(&gz, &gzipped(&[file("bin/some", b"program"), entry("evil", b'2', 0, b""), vec![0; 1024]].concat())).unwrap_err().contains("link"));
}
/// The sum of each of these is right: whoever wrote the recipe meant harm, or packed the wrong folder.
#[test]
fn a_harmful_archive_puts_nothing_on_the_disk() {
    let own = || file("bin/some", b"program");
    for (why, all) in [
        ("a link", vec![own(), entry("l", b'2', 0, b"")]), ("a hard link", vec![own(), entry("l", b'1', 0, b"")]), ("a device", vec![own(), entry("d", b'3', 0, b"")]), ("a pipe", vec![own(), entry("p", b'6', 0, b"")]),
        ("out of its folder", vec![own(), file("../other", b"x")]), ("out in the middle", vec![own(), file("a/../../../axiom/shell", b"x")]), ("the same twice", vec![own(), own()]), ("the same in capitals", vec![own(), file("Bin/some", b"x")]), ("a file that is a folder too", vec![own(), file("bin", b"x")]), ("a file that is a folder too, in capitals", vec![own(), file("BIN", b"x")]),
        ("a file beside a folder of its name", vec![own(), entry("text/", b'5', 0, b""), file("text", b"x")]), ("a folder in capitals", vec![own(), entry("BIN/", b'5', 0, b"")]), ("deep down in capitals", vec![own(), file("a/b/c", b"x"), file("a/x", b"x"), file("A/b/d", b"x")]),
        ("an empty folder", vec![own(), entry("empty/", b'5', 0, b"")]), ("an empty folder before the rest", vec![own(), entry("a/", b'5', 0, b"")]), ("something after its end", vec![own(), vec![0; 512], file("more", b"x")]), ("something after its whole end", vec![own(), vec![0; 1024], file("more", b"x")]),
        ("without its start", vec![file("bin/other", b"x")]), ("its start is a folder", vec![entry("bin/some/", b'5', 0, b"")]), ("nothing in it", vec![]), ("larger than it is", vec![own(), entry("big", b'0', 1 << 30, b"x")]), ("a name with a line end", vec![own(), file("a\nb", b"x")]),
    ] {
        let dir = folder("apps-bad", &tar(&all));
        match apps::find(&dir, "some") { Err(Lack::Wrong(e)) => assert!(e.contains("Some App") && !e.contains('\n'), "{why}: {e}"), Err(Lack::Missing(e)) => panic!("{why}: {e}"), Ok(_) => panic!("{why} was taken") }
        fs::remove_dir_all(dir).unwrap();
    }
}
/// An archive that was cut off between two files looks whole but for its end.
#[test]
fn an_archive_without_its_end_is_not_whole() {
    let r = apps::recipe("some", &good()).unwrap();
    let all = [file("bin/some", b"program"), file("text", b"words")].concat();
    for (more, whole) in [(0, false), (512, false), (1024, true), (10_240, true), (1000, false)] {
        assert_eq!(apps::unpack(&r, &packed(&[all.clone(), vec![0; more]].concat())).is_ok(), whole, "{more} zeros at its end");
    }
}
/// One frame that repeats a byte takes four bytes for 128 KB: a small file can say that it holds any amount.
#[test]
fn a_packed_file_cannot_take_all_memory() {
    let r = apps::recipe("some", &good()).unwrap();
    let mut z = vec![0x28, 0xB5, 0x2F, 0xFD, 0x00, 0x38];
    for _ in 0..(2usize << 30 >> 17) + 1 { z.extend(&((1u32 << 17) << 3 | 1 << 1).to_le_bytes()[..3]); z.push(0); }
    z.extend([1, 0, 0]);
    let e = apps::unpack(&r, &z).err().unwrap();
    assert!(e.contains("more than there is room for"), "{e}");
    // Long and deep names that share nothing but their beginning: what is made to compare them may not grow with their depth.
    let deep = "a/".repeat(490);
    let name = |i: usize| { let mut e = format!("{:0>11} path={deep}{i:07}\n", 0).into_bytes(); let n = e.len(); e[..11].copy_from_slice(format!("{n:0>11}").as_bytes()); [entry("x", b'x', n, &e), file("y", b"")].concat() };
    let z = tar(&[vec![file("bin/some", b"program")], (0..9000).map(name).collect()].concat());
    let before = most();
    // The last one is what the desktop is told.
    assert_eq!(apps::unpack(&r, &z).unwrap().len(), 9002);
    assert!(most() - before < 400 << 10, "it took {} MB", (most() - before) >> 10);
    // More things in one folder than a disk's folder can hold.
    let e = apps::unpack(&r, &tar(&[vec![file("bin/some", b"program")], (0..10_001).map(|i| file(&format!("d/{i}"), b"")).collect()].concat())).err().unwrap();
    assert!(e.contains("too many"), "{e}");
}
/// The most memory that this program had so far, in KB.
fn most() -> usize { fs::read_to_string("/proc/self/status").unwrap().lines().find_map(|l| l.strip_prefix("VmHWM:")?.trim().strip_suffix(" kB")?.parse().ok()).unwrap() }

/// A program that says which loader and libraries it needs, and where they are. Numbers in it can be any.
fn program(loader: &str, libraries: &[&str], folder: &str) -> Vec<u8> {
    let mut b = vec![0u8; 64 + 3 * 56];
    b[..6].copy_from_slice(b"\x7fELF\x02\x01");
    b[18] = 62; b[32] = 64; b[56] = 3;
    let mut text = vec![0u8];
    let mut put = |t: &str| { let at = text.len() as u64; text.extend(t.as_bytes()); text.push(0); at };
    let (loader, folder) = (put(loader), put(folder));
    let mut table: Vec<[u64; 2]> = libraries.iter().map(|l| [1, put(l)]).collect();
    table.extend([[29, folder], [5, 232], [0, 0]]);
    let at = 232 + text.len() as u64;
    for (i, (kind, from, len)) in [(1u32, 0, 1 << 20), (3, 232 + loader, 1), (2, at, table.len() as u64 * 16)].into_iter().enumerate() {
        let p = 64 + i * 56;
        b[p..p + 4].copy_from_slice(&kind.to_le_bytes());
        for (o, v) in [(8, from), (16, from), (32, len)] { b[p + o..p + o + 8].copy_from_slice(&u64::to_le_bytes(v)); }
    }
    b.extend(text);
    for e in table { for v in e { b.extend(v.to_le_bytes()); } }
    b
}
/// What an app's programs need comes from this computer, but never lands anywhere else than where libraries lie.
#[test]
fn an_app_cannot_say_where_libraries_go() {
    let of = |loader: &str, libraries: &[&str], folder: &str| {
        let mut files = axiom_host::image::Files::from([("/apps/some/1/a".to_string(), program(loader, libraries, folder))]);
        axiom_host::image::add_libraries(&mut files);
        files.into_keys().filter(|k| k.contains(".so")).collect::<Vec<_>>()
    };
    const LOADER: &str = "/lib64/ld-linux-x86-64.so.2";
    if !Path::new(LOADER).exists() { println!("SKIPPED: this computer has no {LOADER}"); return; }
    assert!(of(LOADER, &["libc.so.6"], "").contains(&LOADER.to_string()));
    let right = |k: &String| ["/lib64/", "/lib/x86_64-linux-gnu/", "/usr/lib/x86_64-linux-gnu/", "/usr/lib64/"].iter().any(|p| k.starts_with(p)) && !k.contains("/../") && !k.contains("//") && !k.contains("/./");
    for loader in ["/proc/self/root/lib64/ld-linux-x86-64.so.2", "/lib64/../lib64/ld-linux-x86-64.so.2", "/lib64//ld-linux-x86-64.so.2", "/lib64/./ld-linux-x86-64.so.2", "//lib64/ld-linux-x86-64.so.2", "/etc/passwd", "lib64/ld-linux-x86-64.so.2"] {
        assert_eq!(of(loader, &[], ""), [""; 0], "{loader}");
    }
    for folder in ["/proc/self/root/usr/lib/x86_64-linux-gnu", "/usr//lib/x86_64-linux-gnu", "/usr/./lib/x86_64-linux-gnu", "/usr/lib/x86_64-linux-gnu/../x86_64-linux-gnu"] {
        let all = of(LOADER, &["libc.so.6"], folder);
        assert!(!all.is_empty() && all.iter().all(right), "{folder}: {all:?}");
    }
}
#[test]
fn a_program_with_wild_numbers_does_no_harm() {
    let good = program("/lib64/ld-linux-x86-64.so.2", &["libc.so.6"], "/usr/lib");
    let try_it = |b: Vec<u8>| axiom_host::image::add_libraries(&mut axiom_host::image::Files::from([("/apps/some/1/a".to_string(), b)]));
    // Every number of eight bytes in the header and its three parts, and in the table, as large as can be and just about there.
    for at in (0..good.len() - 8).filter(|a| *a >= 24) { for v in [u64::MAX, u64::MAX - 7, 1 << 63, good.len() as u64 - 1] { let mut b = good.clone(); b[at..at + 8].copy_from_slice(&v.to_le_bytes()); try_it(b); } }
}
#[test]
fn damage_at_random_does_no_harm() {
    let (g, z) = (good().into_bytes(), tar(&[file("bin/some", b"program"), file("text", &[7; 3000])]));
    let r = apps::recipe("some", &good()).unwrap();
    let mut dice = 0x2545F4914F6CDD1Du64;
    let mut next = || { dice ^= dice << 13; dice ^= dice >> 7; dice ^= dice << 17; dice as usize };
    for _ in 0..20_000 {
        let (mut a, mut b) = (g.clone(), z.clone());
        for _ in 0..1 + next() % 4 { let (i, j) = (next() % a.len(), next() % b.len()); a[i] = next() as u8; b[j] = next() as u8; }
        if next() % 4 == 0 { a.truncate(next() % a.len()); b.truncate(next() % b.len()); }
        let _ = apps::recipe("some", &String::from_utf8_lossy(&a));
        if let Ok(f) = apps::unpack(&r, &b) { assert!(f.keys().all(|k| (k.starts_with("/apps/some/1.2.3/") || k == "/apps/some/App") && !k.contains("..")), "{:?}", f.keys()); }
    }
}
/// What the desktop is told: these very bytes, because the kernel believes no others.
#[test]
fn an_app_says_what_it_is() {
    let text = good().replace("opens = [\"http\", \"html\"]", "opens = [\"http\", \"https\", \"html\"]\nicon = \"pics/i.png\"\nperson = true");
    let r = apps::recipe("some", &text).unwrap();
    // A red square with see-through corners, and a blue dot in its middle.
    let pic = png(48, 48, |x, y| if (x < 8 || x >= 40) && (y < 8 || y >= 40) { 0x00FF_FFFF } else if (22..26).contains(&x) && (22..26).contains(&y) { 0xFF00_00FF } else { 0xFFFF_0000 });
    let of = |r: &apps::Recipe, pic: &[u8]| apps::unpack(r, &tar(&[file("bin/some", b"program"), file("pics/i.png", pic)]));
    let files = of(&r, &pic).unwrap();
    assert_eq!(String::from_utf8_lossy(&files["/apps/some/App"]), "name Some App\nversion 1.2.3\nstart /apps/some/1.2.3/bin/some\nperson yes\nopens http https html\n");
    let icon: Vec<u32> = files["/apps/some/Icon"].chunks(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
    let at = |x: usize, y: usize| icon[y * 24 + x];
    assert_eq!((icon.len(), at(0, 0) >> 24, at(23, 23) >> 24, at(4, 0), at(0, 4), at(11, 11), at(12, 12), at(10, 10)), (576, 0, 0, 0xFFFF_0000, 0xFFFF_0000, 0xFF00_00FF, 0xFF00_00FF, 0xFFFF_0000));
    // What can't be seen gives none of its colour to what is beside it.
    let half = of(&r, &png(64, 64, |x, _| if x % 2 == 0 { 0x0000_FF00 } else { 0xFFFF_0000 })).unwrap();
    assert!(half["/apps/some/Icon"].chunks(4).all(|b| b[..3] == [0, 0, 0xFF] && (80..180).contains(&b[3])), "{:x?}", &half["/apps/some/Icon"][..16]);
    // One that isn't square keeps its shape, and a small one grows.
    let wide = of(&r, &png(20, 10, |_, _| 0xFF12_3456)).unwrap();
    let wide = &wide["/apps/some/Icon"];
    assert_eq!((&wide[..4], &wide[12 * 24 * 4..][..4], &wide[wide.len() - 1..]), (&[0u8; 4][..], &[0x56, 0x34, 0x12, 0xFF][..], &[0u8][..]));
    // Without one the desktop draws its own dot.
    let files = of(&apps::recipe("some", &good()).unwrap(), &pic).unwrap();
    assert!(!files.contains_key("/apps/some/Icon") && !String::from_utf8_lossy(&files["/apps/some/App"]).contains("person"));
}
#[test]
fn a_wrong_icon_is_refused() {
    let r = apps::recipe("some", &good().replace("needs", "icon = \"i.png\"\nneeds")).unwrap();
    let whole = png(48, 48, |_, _| 0xFF00_0000);
    let with = |pic: &[u8]| apps::unpack(&r, &tar(&[file("bin/some", b"program"), file("i.png", pic)]));
    assert!(with(&whole).is_ok() && with(&png(1024, 4, |_, _| 0)).is_ok());
    for pic in [&b"no picture"[..], b"", &whole[..whole.len() / 2], &png(1025, 4, |_, _| 0), &png(4, 1025, |_, _| 0)] { assert!(with(pic).unwrap_err().contains("icon"), "{} bytes", pic.len()); }
    assert!(apps::unpack(&r, &tar(&[file("bin/some", b"program")])).unwrap_err().contains("icon"));
}
/// Every program can write these files until 50.
#[test]
fn lies_in_an_app_file_are_refused() {
    use apps::told::{parse, App, MOST};
    const TRUE: &str = "name Some App\nversion 1.2.3\nstart /apps/some/1.2.3/bin/some\nperson yes\nopens http html\n";
    let app = App { name: "Some App", version: "1.2.3", start: "/apps/some/1.2.3/bin/some", person: true, opens: "http html" };
    assert_eq!(parse("some", TRUE.as_bytes()), Some(app));
    assert!(app.opens("http") && app.opens("html") && !app.opens("https") && !app.opens("htm") && !app.opens("") && !app.opens("http html"));
    let long = "x".repeat(41);
    for (from, to) in [("/apps/some/1.2.3/bin/some", "/axiom/shell"), ("/apps/some/", "/apps/other/"), ("3/bin", "4/bin"), ("bin/some", "../../../axiom/shell"), ("bin/some", "./some"), ("bin/some", "bin//some"), ("bin/some", "bin/"), ("bin/some", ""), ("start /", "start "), ("start ", "start  "),
        ("name Some App", "name "), ("name Some App", "name"), ("name Some App", "name  Some"), ("name Some App", "name Some "), ("Some App", &long), ("Some App", "So\tme"), ("Some App", "So\u{202e}me"), ("Some App", "So\u{200b}me"), ("Some App", "\u{3164}"), ("Some App", "So\rme"), ("name Some App\n", ""), ("version 1.2.3\n", ""), ("start /apps/some/1.2.3/bin/some\n", ""),
        ("version 1.2.3", "version 1.2.3/bin"), ("version 1.2.3", "version .."), ("person yes", "person no"), ("person yes", "person"), ("person yes", "person yes\nperson yes"), ("opens http html", "opens http  html"), ("opens http html", "opens "), ("opens http html", "opens HTTP"), ("person yes", "admin yes"), ("person yes", ""), ("http html\n", "http html"), ("bin/some", "bin/so\0me")] {
        let lie = TRUE.replacen(from, to, 1);
        assert_ne!(lie, TRUE);
        assert_eq!(parse("some", lie.as_bytes()), None, "{lie}");
    }
    // No app lies deeper than 32 folders, and looking for its program takes that long at most.
    let deep = |n: usize| TRUE.replace("bin/some", &vec!["d"; n].join("/"));
    assert!(parse("some", deep(32).as_bytes()).is_some() && parse("some", deep(33).as_bytes()).is_none());
    for id in ["", "other", "Some", "..", "some/1.2.3", "so me"] { assert_eq!(parse(id, TRUE.as_bytes()), None, "{id}"); }
    let filled = |n: usize| { let more = n - TRUE.len() - 7; format!("{TRUE}").replace("opens ", &format!("opens {} ", "h".repeat(more + 6))) };
    assert!(parse("some", filled(MOST).as_bytes()).is_some() && filled(MOST).len() == MOST && parse("some", filled(MOST + 1).as_bytes()).is_none());
    assert_eq!(parse("some", &[TRUE.as_bytes(), b"\xFF\n"].concat()), None);
    // Cut anywhere, it is either no app or the same one with less to say: `start` is never half of itself.
    for n in 0..TRUE.len() { if let Some(a) = parse("some", &TRUE.as_bytes()[..n]) { assert_eq!((a.name, a.start), (app.name, app.start)); } }
    let mut seed = 1u32;
    for _ in 0..200_000 {
        let mut b = TRUE.as_bytes().to_vec();
        for _ in 0..3 { seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); let n = b.len(); b[seed as usize / 7 % n] = (seed >> 24) as u8; }
        if let Some(a) = parse("some", &b) { assert!(a.start.starts_with("/apps/some/") && !a.start.contains("/../") && a.name.chars().count() <= 40); }
    }
}
/// What lies in this repository.
#[test]
fn our_own_recipes_can_be_read() {
    let dir = Path::new(axiom_host::ROOT).join("apps");
    let all = apps::names(&dir).unwrap();
    assert_eq!(all, ["artcraft-launcher", "brave"]);
    for id in all {
        let r = apps::recipe(&id, &fs::read_to_string(dir.join(&id).join("recipe.toml")).unwrap()).unwrap_or_else(|e| panic!("{id}: {e}"));
        // A year mistyped would silence the sentence about old versions for good.
        assert!(r.released <= apps::today() + 1, "{id} says that it comes out in the future");
        match apps::find(&dir, &id) { Ok((_, files)) => println!("{id}: {} files", files.len()), Err(Lack::Missing(why)) => println!("SKIPPED: {why}"), Err(Lack::Wrong(why)) => panic!("{why}") }
    }
    let r = apps::recipe("artcraft-launcher", &fs::read_to_string(dir.join("artcraft-launcher/recipe.toml")).unwrap()).unwrap();
    assert_eq!((r.version.as_str(), r.sum.as_str()), ("0.21.3", "dba2dc439b95410501832dac1277a22f1694c333d80a975289e5750be225dec9"));
}
/// The workshop's own words, and that nothing is written when an app is missing or wrong.
#[test]
fn the_flag_says_what_it_cannot_do() {
    let run = |args: &[&str]| { let o = std::process::Command::new(std::env::var("CARGO_BIN_EXE_axiom-os").unwrap()).args(args).output().unwrap(); (o.status.code(), String::from_utf8(o.stderr).unwrap()) };
    let to = temp("apps-flag.img");
    let at = to.to_str().unwrap();
    for (args, why) in [(&["--apps", "--cd", "a.iso"][..], "--cd starts a finished disc; --disk, --add and --apps can't be used with it."), (&["--apps", "--iso", at, "--data", at], "--iso only writes a disc; of the other flags, only --about, --add and --apps go with it.")] {
        let (code, said) = run(args);
        assert!(code == Some(2) && said.starts_with(why), "{args:?}: {said}");
    }
    let dir = folder("apps-flag", &tar(&[file("bin/some", b"program")]));
    let with = |dir: &Path| { let o = std::process::Command::new(std::env::var("CARGO_BIN_EXE_axiom-os").unwrap()).args(["--apps", "--disk", at]).env("AXIOM_APPS_FROM", dir).output().unwrap(); (o.status.code(), String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap()) };
    let (code, said) = with(&dir);
    assert!(code == Some(0) && said.contains("days old and may have known problems.") == (apps::today() - apps::day("2026-12-22").unwrap() > 14) && said.contains("Some App 1.2.3 is on the disk"), "{said}");
    assert!(fs::read(&to).unwrap().windows(7).any(|w| w == b"program"));
    fs::remove_file(&to).unwrap();
    // As a disc it says what is on it, and that it isn't for others. `save-build.sh`'s folder is public, by whatever way one gets there.
    let iso = temp("apps-flag.iso");
    let disc = |flag: &str, to: &Path| { let o = std::process::Command::new(std::env::var("CARGO_BIN_EXE_axiom-os").unwrap()).args(["--apps", flag]).arg(to).env("AXIOM_APPS_FROM", &dir).output().unwrap(); (o.status.code(), String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap()) };
    let (code, said) = disc("--iso", &iso);
    assert!(code == Some(0) && said.contains("Some App 1.2.3") && said.contains(" MB") && said.contains("Don't pass this file on: Brave Software hasn't said yes yet."), "{said}");
    let b = fs::read(&iso).unwrap();
    for what in ["With it: Some App 1.2.3\n", "2 GB of memory"] { assert!(b.windows(what.len()).filter(|w| *w == what.as_bytes()).count() == 2, "{what}"); }
    fs::remove_file(&iso).unwrap();
    let disk = temp("apps-flag-full.img");
    let (code, said) = disc("--disk", &disk);
    assert!(code == Some(0) && said.contains("Don't pass this file on: Brave Software hasn't said yes yet."), "{said}");
    fs::remove_file(&disk).unwrap();
    // Nor does either get into git by accident, where one would write it without thinking.
    for f in ["axiom.iso", "axiom.img"] { assert!(std::process::Command::new("git").args(["check-ignore", "-q", f]).current_dir(env!("CARGO_MANIFEST_DIR")).status().unwrap().success(), "{f}"); }
    let public = dir.join("repo/builds");
    fs::create_dir_all(public.join("deeper")).unwrap();
    fs::write(dir.join("repo/save-build.sh"), "").unwrap();
    std::os::unix::fs::symlink(&public, dir.join("way")).unwrap();
    std::os::unix::fs::symlink(public.join("new.iso"), dir.join("one.iso")).unwrap();
    for to in [public.join("a.iso"), public.join("deeper/a.iso"), dir.join("way/a.iso"), dir.join("repo/builds/deeper/../a.iso"), dir.join("one.iso")] {
        for flag in ["--iso", "--disk"] {
            let (code, said) = disc(flag, &to);
            assert!(code == Some(1) && said.contains("The full image can't go into builds/: that folder is public, and Brave Software hasn't allowed passing Brave on yet."), "{flag} {}: {said}", to.display());
        }
    }
    assert!(fs::read_dir(&public).unwrap().count() == 1 && fs::read_dir(public.join("deeper")).unwrap().count() == 0);
    // Every app or none, also when the first one is right, and nobody is told that something is on a disk that was never made.
    let nothing = |why: &str| { let (code, said) = with(&dir); assert!(code == Some(1) && said.contains(why) && !said.contains("is on the disk") && !to.exists(), "{why}: {said}"); };
    let recipe = fs::read_to_string(dir.join("some/recipe.toml")).unwrap();
    fs::write(dir.join("some/recipe.toml"), recipe.replace("2026-12-22", "2020-01-01")).unwrap();
    let (code, said) = with(&dir);
    assert!(code == Some(0) && said.contains("This version of Some App is ") && said.contains(" days old and may have known problems."), "{said}");
    fs::remove_file(&to).unwrap();
    fs::create_dir(dir.join("worse")).unwrap();
    fs::write(dir.join("worse/recipe.toml"), "smu = \"x\"\n").unwrap();
    nothing("apps/worse/recipe.toml can't be used: line 1");
    fs::write(dir.join("worse/recipe.toml"), recipe.replace("0", "1")).unwrap();
    nothing("isn't the file that the recipe of Some App names");
    fs::write(dir.join("worse/recipe.toml"), recipe.replace("some-1.2.3.tar.zst", "other.tar.zst")).unwrap();
    nothing("Some App isn't here yet: apps/built/other.tar.zst is missing.");
    // Nor is a file for AXIOM's own files left behind.
    let data = temp("apps-flag-data.img");
    let script = dir.join("script");
    fs::write(&script, "").unwrap();
    let o = std::process::Command::new(std::env::var("CARGO_BIN_EXE_axiom-os").unwrap()).args(["--apps", "--data", data.to_str().unwrap(), "--script", script.to_str().unwrap()]).env("AXIOM_APPS_FROM", &dir).output().unwrap();
    assert!(o.status.code() == Some(1) && !data.exists(), "{}", String::from_utf8_lossy(&o.stderr));
    fs::remove_dir_all(dir.join("worse")).unwrap();
    fs::remove_dir_all(dir.join("some")).unwrap();
    nothing("There is no recipe in");
    let (code, said) = with(&dir.join("nowhere"));
    assert!(code == Some(1) && said.contains("nowhere"), "{said}");
    fs::remove_dir_all(dir).unwrap();
}

/// `apps/brave/build.sh` with a stand-in for Docker, which runs the script's own lines on small made-up folders. It deletes and overwrites, so what it may touch counts most.
#[test]
fn the_build_script_keeps_to_its_own() {
    let dir = temp("apps-build");
    let _ = fs::remove_dir_all(&dir);
    let (repo, bin) = (dir.join("repo/apps/brave"), dir.join("bin"));
    for d in [&repo, &bin] { fs::create_dir_all(d).unwrap(); }
    let ours = Path::new(axiom_host::ROOT).join("apps/brave");
    // What is run is written by another program. Were it ever open for writing in here, a program that another test starts at that moment would hold it open too, and Linux runs no file that somebody may write to.
    let place = |from: &Path, to: &Path| assert!(std::process::Command::new("install").args(["-m", "755"]).args([from, to]).status().unwrap().success());
    for f in ["recipe.toml", "unofficial.patch"] { fs::copy(ours.join(f), repo.join(f)).unwrap(); }
    place(&ours.join("build.sh"), &repo.join("build.sh"));
    let write = |at: std::path::PathBuf, text: &str| { fs::create_dir_all(at.parent().unwrap()).unwrap(); fs::write(&at, text).unwrap(); at };
    let tool = |name: &str, text: &str| place(&write(dir.join("text of a tool"), text), &bin.join(name));
    // Takes what is given with -e and -v, and runs the last word with the folders' own names in it. Without a network it says so.
    tool("docker", r##"#!/usr/bin/env bash
echo "$*" | head -1 >> "$SEEN"
while [ $# -gt 1 ]; do case $1 in -e) export "$2"; shift ;; -v) case $2 in *:/build) work=${2%:/build} ;; *:/recipe:ro) recipe=${2%:/recipe:ro} ;; esac; shift ;; esac; shift; done
ln -sfn "$work" "$SEEN.build"; cd "$SEEN.build"; HOME=$SEEN.build/home; script=${1//\/build/$SEEN.build}; exec bash -euo pipefail -c "${script//\/recipe/$recipe}"
"##);
    // Stand-ins for what the source would need: a clone that has the recipe's commit, and a compiler that writes a program.
    tool("git", r##"#!/usr/bin/env bash
case "$*" in clone*) [ ! -e "$BREAK" ] || { mkdir -p "${@: -1}/.git"; exit 1; }; mkdir -p "${@: -1}/.git" ; echo licence > "${@: -1}/LICENSE"; mkdir -p "${@: -1}/app/theme/brave"; echo logo > "${@: -1}/app/theme/brave/product_logo_64.png" ;; "rev-parse HEAD") echo "${HEAD:-$COMMIT}" ;; *depot_tools*rev-parse*) echo "$TOOLS" ;; *describe*) echo "$CHROMIUM" ;; esac
"##);
    tool("pnpm", r##"#!/usr/bin/env bash
[ "$1 $2" = "run build" ] || exit 0
[ ! -e "$BREAK" ] || exit 1
o=../out/Static; mkdir -p $o/locales $o/resources; for f in brave a.pak locales/en.pak resources/r icudtl.dat v8_context_snapshot.bin chrome_crashpad_handler libvk_swiftshader.so vk_swiftshader_icd.json libvulkan.so.1; do echo "${INSIDE:-$f}" > $o/$f; done
"##);
    tool("strip", "#!/bin/sh\n");
    let (seen, broken, home) = (dir.join("seen"), dir.join("broken"), dir.join("home-of-somebody"));
    fs::create_dir_all(&home).unwrap();
    let run = |work: &Path, step: &str, more: &[(&str, &str)]| {
        let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
        let o = std::process::Command::new(repo.join("build.sh")).arg(work).arg(step).env("PATH", path).env("SEEN", &seen).env("BREAK", &broken).env("HOME", &home).envs(more.iter().copied()).current_dir(&dir).output().unwrap();
        (o.status.code() == Some(0), String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr))
    };
    let not = |work: &Path, step: &str, more: &[(&str, &str)], why: &str| { let (done, said) = run(work, step, more); assert!(!done && said.contains(why), "{step} in {}: {said}", work.display()); };
    // A person's own folder: no step takes it, and nothing in it is touched. Nor is a folder made because its name was mistyped.
    let theirs = dir.join("my folder");
    let thesis = write(theirs.join("packed/thesis"), "years of work");
    for step in ["fetch", "compile", "pack"] {
        for at in [theirs.as_path(), Path::new("my folder"), Path::new("/")] { not(at, step, &[], if step == "fetch" { "has something in it already" } else { "isn't a folder that the step fetch has made" }); }
        not(&repo.join("work"), step, &[], "outside this repository");
        not(&dir.join("a:b"), step, &[], "colon");
    }
    for step in ["compile", "pack"] { not(&dir.join("mistyped"), step, &[], "isn't a folder"); }
    assert!(!dir.join("mistyped").exists() && !seen.exists() && fs::read_to_string(&thesis).unwrap() == "years of work");
    // A clone that broke off is begun again.
    let work = dir.join("brave work");
    fs::write(&broken, "").unwrap();
    assert!(!run(&work, "fetch", &[]).0);
    fs::remove_file(&broken).unwrap();
    let all = |step: &str, more: &[(&str, &str)]| { let (done, said) = run(&work, step, more); assert!(done, "{step}: {said}"); said };
    all("fetch", &[]);
    all("fetch", &[]);
    not(&work, "fetch", &[("HEAD", "0")], "is not the commit");
    // Only a compile that came to its end is packed, and only while the recipe and the patch are the same.
    not(&work, "pack", &[], "Start the step compile first");
    not(&work, "compile", &[("HEAD", "0")], "is not the commit");
    all("compile", &[]);
    let said = all("pack", &[]);
    let recipe = fs::read_to_string(repo.join("recipe.toml")).unwrap();
    let file = dir.join("repo/apps/built").join(recipe.lines().find_map(|l| l.strip_prefix("file = \"")?.strip_suffix('"')).unwrap());
    let first = fs::read(&file).unwrap();
    let inside = std::process::Command::new("sh").arg("-c").arg("zstd -dc \"$0\" | tar -xOf - icon.png").arg(&file).output().unwrap();
    assert_eq!(inside.stdout, b"logo\n");
    assert!(said.contains(&format!("sum = \"{}\"", hex(&common::sha256(&first)))) && said.contains(" MB"), "{said}");
    all("pack", &[]);
    fs::write(&broken, "").unwrap();
    not(&work, "compile", &[], "");
    not(&work, "pack", &[], "Start the step compile first");
    fs::remove_file(&broken).unwrap();
    all("compile", &[]);
    fs::write(repo.join("recipe.toml"), recipe.replace("commit = \"7", "commit = \"8")).unwrap();
    not(&work, "pack", &[], "Start the step compile first");
    fs::write(repo.join("recipe.toml"), &recipe).unwrap();
    let patch = fs::read_to_string(repo.join("unofficial.patch")).unwrap();
    fs::write(repo.join("unofficial.patch"), format!("More. {patch}")).unwrap();
    not(&work, "pack", &[], "Start the step compile first");
    // Another build doesn't take the place of the one that was tested.
    all("compile", &[]);
    not(&work, "pack", &[], "is there already and is another one");
    assert!(fs::read(&file).unwrap() == first);
    fs::write(repo.join("unofficial.patch"), patch).unwrap();
    // What is run in there is other people's. It can't make this script write or read anywhere else, by a link where the script's own files would be, or in the place of the packed one.
    let mine = write(home.join("letter"), "private");
    tool("pnpm", &format!("{}[ -z \"$LINK\" ] || for f in .made .axiom-brave; do ln -sfn \"$LINK\" \"$SEEN.build/$f\"; done\n", fs::read_to_string(bin.join("pnpm")).unwrap()));
    tool("zstd", "#!/usr/bin/env bash\n[ -z \"$LINK\" ] || { cat > /dev/null; ln -sfn \"$LINK\" \"${@: -1}\"; exit 0; }\nPATH=${PATH#*:} exec zstd \"$@\"\n");
    all("compile", &[("LINK", mine.to_str().unwrap())]);
    assert_eq!(fs::read_to_string(&mine).unwrap(), "private");
    fs::remove_file(&file).unwrap();
    not(&work, "pack", &[("LINK", mine.to_str().unwrap())], "isn't an ordinary file");
    assert!(!file.exists() && fs::read_to_string(&mine).unwrap() == "private");
    all("pack", &[]);
    // Who built it is found in a file, also in letters of two bytes, and in a file's name.
    for wide in [false, true] {
        if wide { tool("pnpm", &fs::read_to_string(bin.join("pnpm")).unwrap().replace("echo \"${INSIDE:-$f}\"", &format!("printf '{}'", home.to_str().unwrap().chars().map(|c| format!("{c}\\000")).collect::<String>()))); }
        all("compile", &[("INSIDE", home.to_str().unwrap())]);
        not(&work, "pack", &[], "is in what was built");
    }
    // What is run has no network where it says so, and no rights.
    let seen = fs::read_to_string(&seen).unwrap();
    assert!(seen.lines().filter(|l| l.starts_with("run ")).all(|l| l.contains("--cap-drop ALL --security-opt no-new-privileges") && l.contains("--memory ") && l.contains(if l.contains("axiom-brave-fetch") { "--network bridge" } else { "--network none" })), "{seen}");
    fs::remove_dir_all(dir).unwrap();
}

/// `apps/artcraft-launcher/get.sh`, with a folder in the place of the release and keys made for this. What it takes is run by people who trust it, and it writes where the tested files lie.
#[test]
fn get_sh_believes_only_the_right_key() {
    if std::process::Command::new("gpg").arg("--version").output().is_err() { return common::skip("gpg is missing"); }
    let dir = temp("apps-get");
    let _ = fs::remove_dir_all(&dir);
    let (app, from, built) = (dir.join("repo/apps/some"), dir.join("from"), dir.join("repo/apps/built"));
    for d in [&app, &from] { fs::create_dir_all(d).unwrap(); }
    fs::copy(Path::new(axiom_host::ROOT).join("apps/artcraft-launcher/get.sh"), app.join("get.sh")).unwrap();
    // Main key and a second one that signs, as in the real one. gpg's helper can't be reached by a long path.
    let gpg = |home: &Path, args: &[&str]| { let o = std::process::Command::new("gpg").arg("--homedir").arg(home).args(["--batch", "--yes", "--pinentry-mode", "loopback", "--passphrase", ""]).args(args).output().unwrap(); assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr)); String::from_utf8(o.stdout).unwrap() };
    let homes = [0, 1].map(|i| std::path::PathBuf::from(format!("/tmp/ax-gpg-{}-{i}", std::process::id())));
    let prints = homes.each_ref().map(|h| {
        fs::create_dir_all(h).unwrap();
        fs::set_permissions(h, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
        gpg(h, &["--quick-gen-key", "Some Maker", "ed25519", "cert", "never"]);
        let main = gpg(h, &["--with-colons", "--list-keys"]).lines().find_map(|l| l.strip_prefix("fpr:").map(|l| l.trim_matches(':').to_string())).unwrap();
        gpg(h, &["--quick-add-key", &main, "ed25519", "sign", "never"]);
        main
    });
    let text = |at: &Path| at.to_str().unwrap().to_string();
    let key = app.join("release-signing-key.asc");
    gpg(&homes[0], &["--armor", "--output", &text(&key), "--export"]);
    let (name, b) = ("some-1.2.3.tar.gz", gzipped(b"an archive"));
    let sign = |who: usize, list: &str| { fs::write(from.join("SHA256SUMS.txt"), list).unwrap(); gpg(&homes[who], &["--armor", "--output", &text(&from.join("SHA256SUMS.txt.asc")), "--detach-sign", &text(&from.join("SHA256SUMS.txt"))]); };
    let list = |sum: &str| format!("{}  other.tar.gz\n{sum}  {name}\n{}  {name}.asc\n", "1".repeat(64), "2".repeat(64));
    let sum = hex(&common::sha256(&b));
    let recipe = |sum: &str, by: &str| fs::write(app.join("recipe.toml"), format!("name = \"Some App\"\nversion = \"1.2.3\"\nsource = \"https://example.com/some\"\nfile = \"{name}\"\nsum = \"{sum}\"\nsigned-by = \"{by}\"\n")).unwrap();
    let run = || { let o = std::process::Command::new("bash").arg(app.join("get.sh")).arg(&from).env("HOME", &dir).output().unwrap(); (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr)) };
    let nothing = |why: &str| {
        let (done, said) = run();
        assert!(!done && said.contains(why), "{why}: {said}");
        assert!(fs::read_dir(&built).map_or(true, |mut d| d.next().is_none()), "{why}: something was left behind");
    };
    let good = || { fs::write(from.join(name), &b).unwrap(); sign(0, &list(&sum)); recipe(&sum, &prints[0]); };
    good();
    sign(1, &list(&sum));
    nothing("isn't signed with the key");
    // The right list, and the signature of another one.
    good();
    fs::write(from.join("SHA256SUMS.txt"), list(&"3".repeat(64))).unwrap();
    nothing("isn't signed with the key");
    // Signed by whoever put another key beside the recipe: its fingerprint is in the recipe.
    good();
    recipe(&sum, &prints[1]);
    nothing("isn't signed with the key");
    // Two keys in the file, of which the other one signed.
    good();
    let one = fs::read(&key).unwrap();
    let two = gpg(&homes[1], &["--armor", "--export"]);
    fs::write(&key, [&one[..], two.as_bytes()].concat()).unwrap();
    sign(1, &list(&sum));
    nothing("isn't signed with the key");
    fs::write(&key, &one).unwrap();
    // Everything is signed, but the archive is another one than the list or the recipe says.
    good();
    fs::write(from.join(name), gzipped(b"another archive")).unwrap();
    nothing("isn't the file");
    good();
    sign(0, &list(&"3".repeat(64)));
    nothing("isn't the one in the recipe");
    for wrong in [format!("{sum}  other.tar.gz\n"), format!("{}{}", list(&sum), list(&sum))] { good(); sign(0, &wrong); nothing("names it"); }
    good();
    fs::remove_file(from.join("SHA256SUMS.txt.asc")).unwrap();
    nothing("SHA256SUMS.txt.asc");
    // What lies in its place already stays, whatever it is.
    good();
    let at = built.join(name);
    fs::create_dir_all(&built).unwrap();
    fs::write(&at, "tested").unwrap();
    let (done, said) = run();
    assert!(!done && said.contains("is there already and is another one") && fs::read(&at).unwrap() == b"tested", "{said}");
    fs::remove_file(&at).unwrap();
    let letter = dir.join("letter");
    fs::write(&letter, "private").unwrap();
    std::os::unix::fs::symlink(&letter, &at).unwrap();
    let (done, said) = run();
    assert!(!done && said.contains("isn't an ordinary file") && fs::read(&letter).unwrap() == b"private", "{said}");
    fs::remove_file(&at).unwrap();
    for _ in 0..2 {
        let (done, said) = run();
        assert!(done && said.contains(name), "{said}");
        assert!(fs::read(&at).unwrap() == b && fs::read_dir(&built).unwrap().count() == 1);
    }
    for h in &homes { let _ = std::process::Command::new("gpgconf").arg("--homedir").arg(h).args(["--kill", "all"]).output(); fs::remove_dir_all(h).unwrap(); }
    fs::remove_dir_all(dir).unwrap();
}
