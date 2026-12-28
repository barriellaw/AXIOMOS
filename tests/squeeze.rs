//! Reads packages with the decoders and readers of `unpack`, without a virtual computer. What this computer's own
//! tools pack has to come back, and nonsense must neither stop the program nor make it take more than it may.
use std::{io::{Read, Write}, process::{Command, Stdio}};

#[path = "../system/userland/src/bin/unpack/squeeze.rs"]
#[allow(dead_code)]
mod squeeze;
#[path = "../system/userland/src/bin/unpack/boxes.rs"]
#[allow(dead_code)]
mod boxes;
mod common;
use boxes::*;
use common::{skip, temp};
use squeeze::*;

type Decoder = fn(&[u8], usize) -> Result<Vec<u8>, &'static str>;

struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
    fn below(&mut self, n: usize) -> usize { (self.next() % n.max(1) as u64) as usize }
}
/// What a tool of this computer makes of some bytes. `None` when it isn't here.
fn through(tool: &str, args: &[&str], input: &[u8]) -> Option<Vec<u8>> {
    let mut c = match Command::new(tool).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn() { Ok(c) => c, Err(_) => { skip(&format!("There's no {tool} on this computer")); return None; } };
    let (mut to, mut out) = (c.stdin.take().unwrap(), vec![]);
    std::thread::scope(|s| { s.spawn(move || { let _ = to.write_all(input); }); c.stdout.take().unwrap().read_to_end(&mut out).unwrap(); });
    assert!(c.wait().unwrap().success(), "{tool} {args:?}");
    Some(out)
}
/// Bytes of the kinds that decoders treat differently: none, one, the same ones, text, a program, noise, and a mix.
fn samples() -> Vec<Vec<u8>> {
    let mut d = Dice(7);
    let noise: Vec<u8> = (0..300_000).map(|_| d.next() as u8).collect();
    let words = ["the ", "package ", "holds ", "a ", "file\n", "żółć ", "0123456789"];
    let text: Vec<u8> = (0..60_000).flat_map(|_| words[d.below(7)].bytes()).collect();
    let program = std::fs::read(std::env::current_exe().unwrap()).unwrap()[..3_000_000].to_vec();
    let mix = [&text[..100_000], &noise[..50_000], &vec![0; 400_000], &text[50_000..150_000], &noise[..50_000]].concat();
    vec![vec![], vec![65], vec![0; 1_000_000], b"abcabcabcabcabcabcabc".to_vec(), text, program, noise, mix]
}
/// Cut, changed, lengthened and random input: an answer each time, and never more than was allowed.
fn nonsense(what: Decoder, packed: &[Vec<u8>], times: usize, seed: u64) {
    let mut d = Dice(seed);
    for _ in 0..times {
        let mut b = packed[d.below(packed.len())].clone();
        match d.below(8) {
            0 => b.truncate(d.below(b.len())),
            1 => { let n = d.below(60); b = (0..n).map(|_| d.next() as u8).collect(); }
            2 => { let at = d.below(b.len()); let n = d.below(40); b.splice(at..at, (0..n).map(|_| d.next() as u8).collect::<Vec<_>>()); }
            _ => for _ in 0..1 + d.below(4) { let i = d.below(b.len()); if !b.is_empty() { b[i] = d.next() as u8; } },
        }
        let limit = d.below(20_000);
        if let Ok(out) = what(&b, limit) { assert!(out.len() <= limit); }
    }
}
/// Small packed pieces to spoil.
fn seeds(tool: &str, args: &[&[&str]]) -> Vec<Vec<u8>> {
    let small: Vec<Vec<u8>> = samples().iter().map(|s| s[..s.len().min(3000)].to_vec()).chain([samples()[4][..9000].to_vec()]).collect();
    args.iter().flat_map(|a| small.iter().filter_map(|s| through(tool, a, s))).collect()
}
/// Everything a decoder promises, for one tool and several ways to call it.
fn gives_back(what: Decoder, tool: &str, args: &[&[&str]]) {
    for s in samples() {
        for a in args {
            let Some(p) = through(tool, a, &s) else { return };
            assert!(what(&p, s.len()).as_ref() == Ok(&s), "{tool} {a:?}, {} bytes: {:?}", s.len(), what(&p, s.len()).map(|v| v.len()));
            if !s.is_empty() { assert_eq!(what(&p, s.len() - 1), Err(BIG), "{tool} {a:?}"); }
            for cut in [0, 1, p.len() / 2, p.len() - 1] { assert!(what(&p[..cut], s.len()).is_err(), "{tool} {a:?} cut at {cut} of {}", p.len()); }
        }
        // One after the other counts as one.
        if let Some(p) = through(tool, args[0], &s) { assert!(what(&[&p[..], &p].concat(), 1 << 30) == Ok([&s[..], &s].concat()), "{tool}, twice"); }
    }
}

#[test]
fn gzip_comes_back() {
    gives_back(gunzip, "gzip", &[&["-c"], &["-1"], &["-9"]]);
    let mut p = through("gzip", &["-c"], b"hello, hello, hello").unwrap();
    let n = p.len();
    p[n - 6] ^= 1;
    assert_eq!(gunzip(&p, 100), Err("its checksum doesn't fit"));
}
#[test]
fn nonsense_in_gzip_does_no_harm() { nonsense(gunzip, &seeds("gzip", &[&["-1"], &["-9"]]), 200_000, 1); }

const XZ: &[&[&str]] = &[&["-c"], &["-0"], &["-9"], &["-9e", "-C", "crc32"], &["-1", "-C", "none"], &["-T2", "--block-size=70000"], &["--x86", "--lzma2=preset=6"], &["--lzma2=preset=1,lc=0,lp=3,pb=0"], &["--lzma2=preset=6,lc=1,lp=2,pb=4"]];
const ZSTD: &[&[&str]] = &[&["-c", "-q"], &["-q", "-1", "--no-check"], &["-q", "-19"], &["-q", "--ultra", "-22"], &["-q", "--fast=5"], &["-q", "-3", "--long=27"]];
#[test]
fn xz_comes_back() {
    gives_back(unxz, "xz", XZ);
    for (args, why) in [(&["-C", "sha256"][..], "it uses a kind of checksum AXIOM doesn't have"), (&["--delta=dist=4", "--lzma2"], "it uses a filter AXIOM doesn't have")] { if let Some(p) = through("xz", args, b"hello") { assert_eq!(unxz(&p, 100), Err(why)); } }
    let Some(mut p) = through("xz", &["-C", "crc32"], &samples()[6][..5000]) else { return };
    p[2000] ^= 1; // noise is stored as it is, so only the checksum can tell
    assert_eq!(unxz(&p, 5000), Err("its checksum doesn't fit"));
}
#[test]
fn zstd_comes_back() {
    gives_back(unzstd, "zstd", ZSTD);
    let Some(mut p) = through("zstd", &["-q"], &samples()[6][..5000]) else { return };
    // Something to be skipped may stand in front.
    assert_eq!(unzstd(&[&[0x50, 0x2A, 0x4D, 0x18, 3, 0, 0, 0, 1, 2, 3][..], &p].concat(), 5000).unwrap(), samples()[6][..5000]);
    p[2000] ^= 1;
    assert_eq!(unzstd(&p, 5000), Err("its checksum doesn't fit"));
}
#[test]
fn nonsense_in_xz_does_no_harm() { let s = seeds("xz", XZ); if !s.is_empty() { nonsense(unxz, &s, 100_000, 2); } }
#[test]
fn nonsense_in_zstd_does_no_harm() { let s = seeds("zstd", ZSTD); if !s.is_empty() { nonsense(unzstd, &s, 200_000, 4); } }
/// The same, ten million times each. `cargo test --test squeeze ten_million -- --ignored`
#[test]
#[ignore = "keeps every processor busy for 20 seconds; for whoever changes a decoder"]
fn ten_million_pieces_of_nonsense_do_no_harm() {
    let n = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    for (what, s) in [(gunzip as Decoder, seeds("gzip", &[&["-1"], &["-9"]])), (unxz, seeds("xz", XZ)), (unzstd, seeds("zstd", ZSTD))] {
        std::thread::scope(|t| for i in 0..n { let s = &s; t.spawn(move || nonsense(what, s, 10_000_000 / n + 1, 1000 + i as u64)); });
    }
}

/// The names, kinds and contents `tar` puts in come out, in each of its three forms.
#[test]
fn archives_are_read_as_tar_writes_them() {
    let dir = temp("tar");
    let _ = std::fs::remove_dir_all(&dir);
    let long = "l".repeat(120);
    let deep = [&"d".repeat(90)[..], &"e".repeat(90), &"f".repeat(90)].join("/");
    std::fs::create_dir_all(dir.join(&deep)).unwrap();
    let put = |p: &str, b: &[u8]| std::fs::write(dir.join(p), b).unwrap();
    (put("a", b"one"), put("empty", b""), put("Źdźbło 世", &[7; 1000]), put(&format!("{deep}/x"), b"deep"), put(&long, b"long"));
    std::os::unix::fs::symlink("../elsewhere/a", dir.join("link")).unwrap();
    std::os::unix::fs::symlink(&deep, dir.join("longlink")).unwrap();
    std::fs::hard_link(dir.join("a"), dir.join("b")).unwrap();
    Command::new("chmod").arg("4751").arg(dir.join("a")).status().unwrap();
    for form in ["gnu", "pax", "ustar"] {
        let mut c = Command::new("tar");
        c.arg("-C").arg(&dir).args(["--sort=name", "--mtime=@1000000000", &format!("--format={form}"), "-c"]);
        if form == "ustar" { c.args(["--no-recursion", "./a", "./b", "./empty", "./link", &format!("./{}", &deep[..181])]); } else { c.arg("."); }
        let t = c.output().unwrap();
        assert!(t.status.success(), "{}", String::from_utf8_lossy(&t.stderr));
        let all = tar(&t.stdout).unwrap();
        let get = |p: &str| all.iter().find(|e| e.path == p).unwrap_or_else(|| panic!("{form}: no {p}"));
        assert!(matches!(get("a").what, What::File(b"one")) && get("a").mode == 0o4751 && get("a").time == 1_000_000_000, "{form}");
        assert!(matches!(&get("b").what, What::Hard(t) if t == "a"), "{form}");
        assert!(matches!(get("empty").what, What::File(b"")), "{form}");
        assert!(matches!(&get("link").what, What::Link(t) if t == "../elsewhere/a"), "{form}");
        if form != "ustar" {
            assert!(matches!(get("Źdźbło 世").what, What::File(b) if b == [7; 1000]), "{form}");
            assert!(matches!(get(&long).what, What::File(b"long")), "{form}");
            assert!(matches!(&get("longlink").what, What::Link(t) if *t == deep), "{form}");
            assert!(matches!(get(&format!("{deep}/x")).what, What::File(b"deep")), "{form}");
            assert_eq!(all.len(), 11, "{form}: {all:?}"); // the folder itself has no name and isn't one of them
        }
        else { assert!(matches!(get(&deep[..181]).what, What::Folder)); }
        // A changed header is noticed; so is an archive cut inside a file.
        let mut bad = t.stdout.clone();
        bad[3] ^= 1;
        assert_eq!(tar(&bad).unwrap_err(), Bad::Damaged("a checksum in it doesn't fit"));
        let at = t.stdout.windows(4).position(|w| w == b"one\0").unwrap();
        assert!(tar(&t.stdout[..at + 1]).is_err());
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
/// The longest path a package may have must come back from the record too, or it could never be taken out.
#[test]
fn a_record_holds_the_longest_path() {
    let r = Record { name: "a".into(), version: "1".into(), finished: true, lines: vec![Line::Folder(format!("/{}", "x".repeat(1000)))] };
    assert_eq!(Record::read(&r.write()), Some(r));
}
#[test]
fn names_are_cleaned_or_refused() {
    for (a, b) in [("./a", "a"), ("/a", "a"), ("a//b/", "a/b"), ("././a/./b", "a/b"), (".", ""), ("./", ""), ("a/..b", "a/..b"), ("Źdźbło", "Źdźbło")] { assert_eq!(clean(a.as_bytes()).as_deref(), Ok(b)); }
    for a in ["..", "../a", "a/../b", "a/..", "/../a"] { assert_eq!(clean(a.as_bytes()), Err(Bad::Unsafe(OUTSIDE)), "{a}"); }
    // 1000 bytes in all, and 255 for each part, as the kernel keeps them. A record may have longer parts: an older AXIOM took them, and they have to be deleted.
    for n in [1000, 1001] { assert_eq!(clean(&"x/".repeat(500).as_bytes().iter().copied().chain([b'x']).take(n).collect::<Vec<_>>()).is_ok(), n == 1000); }
    for (n, ok) in [(255, true), (256, false)] { for a in [format!("a/{}", "x".repeat(n)), format!("{}/a", "x".repeat(n))] { assert_eq!(fitting(a.as_bytes()).is_ok(), ok, "{n}"); } }
    assert_eq!(fitting("Ź".repeat(128).as_bytes()), Err(Bad::Unsafe(LONG)));
    for a in [&b"a\nb"[..], b"a\tb", b"a\x7f", b"\x1b[2J", b"a\xff", "a\u{85}b".as_bytes()] { assert_eq!(clean(a), Err(Bad::Unsafe(UNSHOWN)), "{a:?}"); }
}
/// `unpack` itself, on this computer. What it said, and whether all went well.
fn unpack(args: &[&std::ffi::OsStr]) -> (bool, String) {
    let o = Command::new(axiom_host::UNPACK).args(args).output().unwrap();
    (o.status.success(), String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).into_owned())
}
#[test]
fn unpacking_into_a_folder_leaves_what_is_there() {
    let (dir, file) = (temp("into"), temp("into.deb"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (n, b) in [(".part", "mine"), (".part0", "mine too"), ("a", "a file, not a folder")] { std::fs::write(dir.join(n), b).unwrap(); }
    std::fs::write(&file, common::deb("x", "1", &[(b'0', "a/b/c", 0o644, "", b"c"), (b'5', "a/b/d", 0o755, "", b""), (b'0', ".part1", 0o644, "", b"its own"), (b'0', "z", 0o644, "", b"z")])).unwrap();
    let (ok, said) = unpack(&["--to".as_ref(), dir.as_os_str(), file.as_os_str()]);
    assert!(ok && said.contains("2 files added") && said.contains("2 were already there and were left alone."), "{said}");
    let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(names, [".part", ".part0", ".part1", "a", "z"]);
    for (n, b) in [(".part", "mine"), (".part0", "mine too"), (".part1", "its own"), ("a", "a file, not a folder")] { assert_eq!(std::fs::read_to_string(dir.join(n)).unwrap(), b); }
    std::fs::remove_dir_all(dir).unwrap();
    std::fs::remove_file(file).unwrap();
}
/// Inside AXIOM the file already takes its size in memory once. The program may take it once more, not twice.
#[test]
fn a_large_package_is_read_once() {
    let file = temp("large.deb");
    std::fs::write(&file, common::deb_of("Package: x\nVersion: 1\nArchitecture: all\n", &vec![7; 64 << 20], ".rar")).unwrap();
    let o = Command::new("sh").args(["-c", "ulimit -v 100000; exec \"$0\" --list \"$1\""]).arg(axiom_host::UNPACK).arg(&file).output().unwrap();
    std::fs::remove_file(&file).unwrap();
    let said = String::from_utf8_lossy(&o.stderr);
    assert!(said.ends_with("is packed in a way AXIOM can't open yet (rar).\n"), "{said}");
}
/// A few hundred kB of names must not keep the program busy for minutes.
#[test]
fn many_needs_are_read_quickly() {
    let t = format!("Package: a\nVersion: 1\nArchitecture: all\nDepends: {}\n", (0..300_000).map(|i| format!("lib{i}")).collect::<Vec<_>>().join(","));
    let start = std::time::Instant::now();
    assert_eq!(control(t.as_bytes()).unwrap().needs.len(), 300_000);
    assert!(start.elapsed().as_secs() < 3, "{:?}", start.elapsed());
}
/// Before `tar` had a kind for folders, a slash at the end said it.
#[test]
fn an_old_folder_is_a_folder() {
    for kind in [b'0', 0] { let t = common::tar_of(&[(kind, "old/", 0o755, "", b"")]); assert!(matches!(tar(&t).unwrap()[..], [Entry { what: What::Folder, .. }]), "{kind}"); }
}
#[test]
fn a_package_says_what_it_is() {
    let c = control(b"Package: hello-package\nVersion: 1:2.0~rc1-3\nArchitecture: amd64\nInstalled-Size: 1500\nDepends: libc6 (>= 2.35), libc6 (>= 2.17), perl:any,\n libvulkan1 | libegl1 (>= 1), libx11-6\nDescription: x\n Depends: not this\n").unwrap();
    assert_eq!((c.name.as_str(), c.version.as_str(), c.made_for.as_str(), c.size), ("hello-package", "1:2.0~rc1-3", "amd64", 1500 << 10));
    assert_eq!(c.needs, ["libc6", "perl", "libvulkan1 or libegl1", "libx11-6"]);
    for name in ["../../x", ".hidden", "", "a/b", "a b", &"x".repeat(101)] { assert_eq!(control(format!("Package: {name}\nVersion: 1\nArchitecture: all\n").as_bytes()).err(), Some(Bad::Unsafe(NAMELESS)), "{name}"); }
    assert_eq!(control(b"Package: a\nVersion: 1/../2\nArchitecture: all\n").err(), Some(Bad::Unsafe(NAMELESS)));
    assert!(control(b"Package: a\n").is_err());
    let start = |s: &str| starter(s.as_bytes());
    assert_eq!(start("[Desktop Entry]\nName=x\nExec=/opt/x/run %U\n").as_deref(), Some("/opt/x/run"));
    assert_eq!(start("[Desktop Entry]\nExec=\"/opt/My App/run\" --now\n").as_deref(), Some("/opt/My App/run"));
    assert_eq!(start("[Desktop Action new]\nExec=other\n[Desktop Entry]\nExec = mine\n[More]\nExec=third\n").as_deref(), Some("mine"));
    assert_eq!(start("[Desktop Entry]\nName=x\n"), None);
}
#[test]
fn a_record_reads_back() {
    let r = Record { name: "a".into(), version: "1".into(), finished: true, lines: vec![Line::Folder("/usr/share/a b".into()), Line::File("/usr/bin/ź".into(), 12, 0xABCDEF), Line::Link("/usr/bin/y".into(), "ź".into())] };
    assert_eq!(Record::read(&r.write()), Some(r));
    let text = String::from_utf8(Record { name: "a".into(), version: "1".into(), finished: false, lines: vec![Line::File("/f".into(), 1, 2)] }.write()).unwrap();
    assert!(!Record::read(text.as_bytes()).unwrap().finished);
    for bad in [text.replace("/f", "f"), text.replace("/f", "/../f"), text.replace("/f", "/a//f"), text.replace("f\t", "q\t"), text[..text.len() - 1].into(), text.replace("package 1", "package 2"), String::new()] { assert_eq!(Record::read(bad.as_bytes()), None, "{bad}"); }
}
/// An `ar` as `dpkg-deb` makes it, with a stranger in it.
#[test]
fn members_are_found() {
    let one = |name: &str, b: &[u8]| { let mut v = format!("{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n", 0, 0, 0, 100644, b.len()).into_bytes(); v.extend(b); if b.len() % 2 == 1 { v.push(b'\n'); } v };
    let deb = [b"!<arch>\n".to_vec(), one("debian-binary", b"2.0\n"), one("control.tar/", b"abc"), one("_gpgorigin", b"?"), one("data.tar.xz", b"defg")].concat();
    let m = members(&deb).unwrap();
    assert_eq!(m, [("debian-binary", &b"2.0\n"[..]), ("control.tar", b"abc"), ("_gpgorigin", b"?"), ("data.tar.xz", b"defg")]);
    assert!(members(&deb[..deb.len() - 1]).is_err() && members(b"!<arch>\nxx").is_err() && members(b"nothing").is_err());
}
#[test]
fn nonsense_in_boxes_does_no_harm() {
    let dir = temp("boxes");
    std::fs::create_dir_all(dir.join("d")).unwrap();
    std::fs::write(dir.join("d/f"), "text").unwrap();
    std::fs::write(dir.join("n".repeat(130)), "more").unwrap();
    let seeds: Vec<Vec<u8>> = ["gnu", "pax", "ustar"].iter().map(|f| Command::new("tar").arg("-C").arg(&dir).args([&format!("--format={f}")[..], "-c", if *f == "ustar" { "d" } else { "." }]).output().unwrap().stdout).collect();
    std::fs::remove_dir_all(&dir).unwrap();
    let mut d = Dice(3);
    // A checksum that fits again after the change lets the nonsense in.
    let sum = |b: &mut [u8]| if b.len() >= 512 { b[148..156].fill(b' '); let s: u32 = b[..512].iter().map(|c| *c as u32).sum(); b[148..156].copy_from_slice(format!("{s:06o}\0 ").as_bytes()); };
    let rec = Record { name: "a".into(), version: "1".into(), finished: true, lines: vec![Line::File("/f".into(), 1, 2), Line::Link("/l".into(), "f".into())] }.write();
    for _ in 0..200_000 {
        let mut b = seeds[d.below(3)][..].to_vec();
        for _ in 0..1 + d.below(3) { let i = d.below(4) * 512 + [d.below(512), 124 + d.below(12), 156][d.below(3)]; if i < b.len() { b[i] = if d.below(2) == 0 { d.next() as u8 } else { b"012567LKxgS\x80\xff"[d.below(13)] }; } }
        for block in b.chunks_mut(512).take(4) { sum(block); }
        let n = d.below(b.len()); if d.below(4) == 0 { b.truncate(n); }
        let _ = tar(&b);
        let mut r = rec.clone();
        for _ in 0..3 { let i = d.below(r.len()); r[i] = d.next() as u8; }
        let _ = (Record::read(&r), control(&r), starter(&r), members(&[b"!<arch>\n", &r[..]].concat()));
    }
}
