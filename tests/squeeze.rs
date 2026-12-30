//! Reads packages with the decoders and readers of `unpack`, without a virtual computer. What this computer's own
//! tools pack has to come back, and nonsense must neither stop the program nor make it take more than it may.
use std::{io::{Read, Write}, process::{Command, Stdio}};

#[path = "../system/userland/src/bin/unpack/squeeze.rs"]
#[allow(dead_code)]
mod squeeze;
#[path = "../system/userland/src/bin/unpack/boxes.rs"]
#[allow(dead_code)]
mod boxes;
#[path = "../system/userland/src/bin/unpack/squash.rs"]
#[allow(dead_code)]
mod squash;
mod common;
use boxes::*;
use common::{skip, temp};
use squeeze::*;

/// `unxz` with this computer's SHA-256.
fn unxz(b: &[u8], limit: usize) -> Result<Vec<u8>, &'static str> { squeeze::unxz(b, limit, common::sha256) }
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
/// What `gzip` packs, wrapped as zlib does it.
fn zlib(b: &[u8], level: &str) -> Vec<u8> {
    let p = through("gzip", &["-n", level], b).unwrap();
    let (x, y) = b.iter().fold((1u32, 0u32), |(x, y), c| ((x + *c as u32) % 65521, (y + (x + *c as u32) % 65521) % 65521));
    [&[0x78, 0xDA][..], &p[10..p.len() - 8], &(y << 16 | x).to_be_bytes()].concat()
}
#[test]
fn zlib_comes_back() {
    for s in samples() {
        let p = zlib(&s, "-9");
        assert!(unzlib(&p, s.len()).as_ref() == Ok(&s), "{}", s.len());
        if !s.is_empty() { assert_eq!(unzlib(&p, s.len() - 1), Err(BIG)); }
        for cut in [0, 1, 2, p.len() / 2, p.len() - 1] { assert!(unzlib(&p[..cut], s.len()).is_err()); }
        // Nothing may follow, and the sum has to fit.
        assert!(unzlib(&[&p[..], &[0]].concat(), s.len()).is_err());
        let mut bad = p.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert_eq!(unzlib(&bad, s.len()), Err("its checksum doesn't fit"));
    }
    let p = zlib(b"hello", "-9");
    // Another method, a header that doesn't add up, and one that wants a dictionary.
    for h in [[0x77, 0x85], [0x78, 0xDB], [0x78, 0xBB]] { assert!(unzlib(&[&h[..], &p[2..]].concat(), 5).is_err(), "{h:?}"); }
}
#[test]
fn nonsense_in_zlib_does_no_harm() { let s: Vec<Vec<u8>> = samples().iter().map(|s| zlib(&s[..s.len().min(3000)], "-6")).collect(); nonsense(unzlib, &s, 100_000, 6); }
#[test]
fn nonsense_in_gzip_does_no_harm() { nonsense(gunzip, &seeds("gzip", &[&["-1"], &["-9"]]), 200_000, 1); }

const XZ: &[&[&str]] = &[&["-c"], &["-0"], &["-9"], &["-9e", "-C", "crc32"], &["-1", "-C", "none"], &["-T2", "--block-size=70000"], &["--x86", "--lzma2=preset=6"], &["--lzma2=preset=1,lc=0,lp=3,pb=0"], &["--lzma2=preset=6,lc=1,lp=2,pb=4"], &["-2", "-C", "sha256"]];
const ZSTD: &[&[&str]] = &[&["-c", "-q"], &["-q", "-1", "--no-check"], &["-q", "-19"], &["-q", "--ultra", "-22"], &["-q", "--fast=5"], &["-q", "-3", "--long=27"]];
#[test]
fn xz_comes_back() {
    gives_back(unxz, "xz", XZ);
    for (args, why) in [(&["--delta=dist=4", "--lzma2"][..], "it uses a filter AXIOM doesn't have")] { if let Some(p) = through("xz", args, b"hello") { assert_eq!(unxz(&p, 100), Err(why)); } }
    for sum in ["crc32", "crc64", "sha256"] {
        let Some(mut p) = through("xz", &["-C", sum], &samples()[6][..5000]) else { return };
        p[2000] ^= 1; // noise is stored as it is, so only the checksum can tell
        assert_eq!(unxz(&p, 5000), Err("its checksum doesn't fit"), "{sum}");
    }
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
/// What `rpmbuild` packs comes out as `rpm2cpio` and `cpio` see it.
#[test]
fn rpm_packages_are_read_as_rpm_writes_them() {
    let dir = temp("rpm");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let spec = "Name: made\nVersion: 1.0^git2\nRelease: 3\nEpoch: 2\nSummary: x\nLicense: x\nRequires: libone, (a if b)\nProvides: own\nRequires: own\n%description\nx\n%install\nmkdir -p %{buildroot}/usr/share/made/empty; cd %{buildroot}/usr/share/made\n\
        seq 1 40000 > a; ln a b; ln a z; : > none; printf 123 > odd; ln none none2; ln -s ../a link; echo x > 'Źdźbło 世'; echo ghost > ghost; cp /bin/true run; chmod 4755 run\n%files\n%ghost /usr/share/made/ghost\n%attr(4755,root,root) /usr/share/made/run\n\
        %dir /usr/share/made\n%dir /usr/share/made/empty\n/usr/share/made/a\n/usr/share/made/b\n/usr/share/made/z\n/usr/share/made/n*\n/usr/share/made/odd\n/usr/share/made/link\n/usr/share/made/Ź*\n";
    std::fs::write(dir.join("made.spec"), spec).unwrap();
    for (way, name) in [("w9.gzdio", ""), ("w6.xzdio", ""), ("w7T0.xzdio", ""), ("w19.zstdio", ""), ("w.ufdio", ""), ("w9.bzdio", "bzip2"), ("w9.lzdio", "lzma")] {
        let top = dir.join(way);
        let o = Command::new("rpmbuild").arg("-bb").arg(dir.join("made.spec")).env("HOME", &dir).args(["--define", &format!("_topdir {}", top.display()), "--define", &format!("_binary_payload {way}"), "--define", "debug_package %{nil}", "--define", "__os_install_post %{nil}", "--define", "_build_id_links none", "--target", "x86_64-linux"]).output();
        let Ok(o) = o else { return skip("There's no rpmbuild on this computer") };
        assert!(o.status.success(), "{way}: {}", String::from_utf8_lossy(&o.stderr));
        let file = top.join("RPMS/x86_64/made-1.0^git2-3.x86_64.rpm");
        let to = top.join("ours");
        let (ok, said) = unpack(&["--to".as_ref(), to.as_os_str(), file.as_os_str()]);
        if !name.is_empty() { assert!(!ok && said.ends_with(&format!("is packed in a way AXIOM can't open yet ({name}).\n")), "{way}: {said}"); continue; }
        assert!(ok && said.starts_with("made 2:1.0^git2-3: 9 files added to "), "{way}: {said}");
        let theirs = top.join("theirs");
        std::fs::create_dir(&theirs).unwrap();
        let o = Command::new("sh").args(["-c", "rpm2cpio \"$0\" | cpio -idm --quiet"]).arg(&file).current_dir(&theirs).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let look = |d: &std::path::Path| { let o = Command::new("sh").args(["-c", "find . -mindepth 1 -printf '%P %y %l ' -a \\( -type f -printf '%m %T@ %n ' -exec md5sum {} \\; -o -printf '\n' \\) | sort"]).current_dir(d).output().unwrap(); String::from_utf8(o.stdout).unwrap() };
        let (a, b) = (look(&to), look(&theirs));
        // What asks for another person's rights is never kept.
        assert_eq!(a, b.replace(" 4755 ", " 755 "), "{way}");
        assert!(a.contains("Źdźbło 世") && a.contains("/z f  644") && !a.contains("ghost") && a.lines().count() == 13, "{a}");
        // A changed byte anywhere in the payload is noticed, whatever it is packed with.
        let mut bad = std::fs::read(&file).unwrap();
        let n = bad.len();
        bad[n - 3000] ^= 1;
        std::fs::write(&file, bad).unwrap();
        let (ok, said) = unpack(&["--list".as_ref(), file.as_os_str()]);
        assert!(!ok && said.ends_with("is damaged: its checksum doesn't fit.\n"), "{way}: {said}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn an_rpm_says_what_it_is() {
    use common::rpm_of;
    let all: Vec<(u32, u32, &[&str])> = vec![(1000, 6, &["made"]), (1001, 6, &["1.0^a"]), (1002, 6, &["2"]), (1021, 6, &["linux"]), (1022, 6, &["noarch"]), (1009, 4, &["5000"]), (1047, 8, &["made", "lib.so.1()(64bit)"]),
        (1049, 8, &["/bin/sh", "rpmlib(X)", "config(made)", "rtld(GNU_HASH)", "(a if b)", "lib.so.1()(64bit)", "libc.so.6(GLIBC_2.34)(64bit)", "libc.so.6()(64bit)", "bash", "../../x"]), (1125, 6, &["gzip"])];
    let with = |tag: u32, kind: u32, v: &'static [&'static str]| { let mut t: Vec<_> = all.iter().filter(|t| t.0 != tag).copied().collect(); t.push((tag, kind, v)); rpm_of(&t, b"\x1f\x8b") };
    let without = |tag: u32| rpm_of(&all.iter().filter(|t| t.0 != tag).copied().collect::<Vec<_>>(), b"");
    let b = with(1125, 6, &["gzip"]);
    let r = rpm(&b).unwrap();
    assert_eq!((r.says.name.as_str(), r.says.version.as_str(), r.says.made_for.as_str(), r.says.size, r.system.as_str(), r.source, r.ending.as_str(), r.packed), ("made", "1.0^a-2", "noarch", 5000, "linux", false, ".gz", &b"\x1f\x8b"[..]));
    assert_eq!(r.says.needs, ["libc.so.6", "bash"]);
    assert_eq!(rpm(&with(1003, 4, &["0"])).unwrap().says.version, "1.0^a-2");
    assert_eq!(rpm(&with(1003, 4, &["7"])).unwrap().says.version, "7:1.0^a-2");
    assert!(rpm(&with(1106, 4, &["1"])).unwrap().source);
    let mut lead = b.clone();
    lead[7] = 1;
    assert!(rpm(&lead).unwrap().source);
    for (way, ending) in [(&b"\x28\xb5\x2f\xfd"[..], ".zst"), (b"\xfd7zXZ\0", ".xz"), (b"070701", ""), (b"BZh", ".gzip")] { assert_eq!(rpm(&rpm_of(&all, way)).unwrap().ending, ending); }
    // A name for each byte of the file would take 16 in memory. Of a list only the first counts where one text is wanted.
    let many = vec![""; MANY + 1];
    let mut t = all.clone();
    t.retain(|t| t.0 != 1049);
    t.push((1049, 8, &many[..MANY]));
    assert!(rpm(&rpm_of(&t, b"\x1f\x8b")).is_ok());
    t.pop();
    t.push((1049, 8, &many));
    assert!(matches!(rpm(&rpm_of(&t, b"\x1f\x8b")), Err(Bad::Damaged(_))));
    for tag in [1000, 1001, 1002, 1021, 1022] { assert!(matches!(rpm(&without(tag)), Err(Bad::Damaged(_))), "{tag}"); }
    for (tag, kind, v) in [(1000, 6, &["../x"][..]), (1000, 6, &[".x"]), (1001, 6, &["1/2"]), (1022, 6, &["a b"])] { assert_eq!(rpm(&with(tag, kind, v)).err(), Some(Bad::Unsafe(NAMELESS)), "{tag} {v:?}"); }
    // Of another kind than it must be, and an archive of another kind.
    for (tag, kind, v) in [(1000, 4, &["7"][..]), (1003, 6, &["7"]), (1049, 4, &["1"]), (1124, 6, &["drpm"])] { assert!(matches!(rpm(&with(tag, kind, v)), Err(Bad::Damaged(_))), "{tag} {kind}"); }
    // Counts, sizes and places that lie. The second header begins behind the first, which is padded to 8.
    let at = 96 + common::rpm_header(&[(1000, 4, &["77"]), (1004, 6, &["x"])]).len().next_multiple_of(8);
    for (i, v) in [(8, u32::MAX), (8, 65536), (12, u32::MAX), (12, 1 << 30), (16 + 8, u32::MAX), (16 + 8, 1 << 20), (16 + 12, 0)] {
        let mut l = b.clone();
        l[at + i..][..4].copy_from_slice(&u32::to_be_bytes(v));
        assert!(matches!(rpm(&l), Err(Bad::Damaged(_))), "{i} {v}");
    }
    // A text without an end, and a list that says it has more than there are.
    let end = |tags: &[(u32, u32, &[&str])]| { let mut h = common::rpm_header(tags); h.pop(); [&b[..at], &h[..]].concat() };
    let mut last = all.clone();
    last.push((1106, 6, &["x"]));
    assert!(rpm(&[&b[..at], &common::rpm_header(&last)[..]].concat()).is_ok());
    let needs: Vec<_> = all.iter().filter(|t| t.0 != 1049).chain(all.iter().filter(|t| t.0 == 1049)).copied().collect();
    let mut short = end(&needs);
    assert!(rpm(&short).is_err());
    short = [&b[..at], &common::rpm_header(&needs)[..]].concat();
    assert!(rpm(&short).is_ok());
    let count = at + 16 + 16 * (needs.len() - 1) + 12;
    short[count..count + 4].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(rpm(&short).is_err());
}
/// One file with several names has its data at the last, and `plan` wants it at the first.
#[test]
fn cpio_archives_are_read() {
    use common::cpio_of;
    let t = cpio_of(&[(b'5', "./usr/", 0o755, "", b""), (b'0', "./usr/a", 0o4755, "", b"data!"), (b'0', "usr/none", 0o600, "", b""), (b'1', "./usr/b", 0o644, "./usr/a", b""), (b'2', "./usr/l", 0o777, "../a", b""), (b'1', "./usr/c", 0o644, "./usr/a", b""), (b'1', "usr/none2", 0o600, "usr/none", b"")]);
    let all = cpio(&t).unwrap();
    let see: Vec<String> = all.iter().map(|e| format!("{} {:o} {} {}", e.path, e.mode & 0o7777, e.time, match &e.what { What::Folder => "folder".into(), What::File(b) => format!("file {}", String::from_utf8_lossy(b)), What::Link(t) => format!("link {t}"), What::Hard(t) => format!("hard {t}") })).collect();
    assert_eq!(see, ["usr 755 1000000000 folder", "usr/a 4755 1000000000 file data!", "usr/none 600 1000000000 file ", "usr/b 644 1000000000 hard usr/a", "usr/l 777 1000000000 link ../a", "usr/c 644 1000000000 hard usr/a", "usr/none2 600 1000000000 hard usr/none"]);
    // Everything after the archive's end is ignored; without the end it was cut off.
    assert!(cpio(&[&t[..], b"junk"].concat()).is_ok());
    for cut in [0, 5, 109, 112, t.len() - 124, t.len() - 1 - 120] { assert!(cpio(&t[..cut]).is_err(), "{cut}"); }
    let one = cpio_of(&[(b'0', "x", 0o644, "", b"y")]);
    let change = |at: usize, to: &[u8]| { let mut b = one.clone(); b[at..at + to.len()].copy_from_slice(to); cpio(&b).map(|v| v.len()) };
    assert_eq!(change(0, b"070702"), Ok(1));
    assert_eq!(change(0, b"07070X"), Err(Bad::Unknown("rpm 6")));
    // A sign, a blank and a letter aren't digits. Names: none, too long, without an end, with a zero inside.
    for (at, to) in [(6, &b"+0000001"[..]), (6, b" 0000001"), (54, b"0000000g"), (54, b"FFFFFFFF"), (94, b"00000000"), (94, b"00001001"), (94, b"FFFFFFFF"), (111, b"x"), (14, b"0000C1A4"), (0, b"070703")] { assert!(change(at, to).is_err(), "{at} {to:?}"); }
    assert_eq!(change(14, b"000021A4"), Err(Bad::Unsafe(STRANGE)));
    // Two names that both have data, but not the same.
    let two = |a: &[u8], b: &[u8]| { let mut t = cpio_of(&[(b'0', "x", 0o644, "", a), (b'0', "y", 0o644, "", b)]); let second = 112 + a.len().next_multiple_of(4); for at in [0, second] { t[at + 6..at + 14].copy_from_slice(b"00000009"); t[at + 38..at + 46].copy_from_slice(b"00000002"); } cpio(&t).map(|v| matches!(v[1].what, What::Hard(_))) };
    assert_eq!((two(b"one", b"one"), two(b"one", b"")), (Ok(true), Ok(true)));
    assert!(two(b"one", b"two").is_err());
    // Some tools give every file the same number, and each has one name.
    let mut t = cpio_of(&[(b'0', "x", 0o644, "", b"one"), (b'0', "y", 0o644, "", b"two")]);
    t[116 + 6..116 + 14].copy_from_slice(b"00000001");
    assert!(matches!(cpio(&t).unwrap()[1].what, What::File(b"two")));
}
/// A list of all there is in a folder, with sums of the contents.
fn look(d: &std::path::Path) -> String {
    let o = Command::new("sh").args(["-c", "find . -mindepth 1 \\( -type f -printf '%P f %m %Ts %n %s ' -exec md5sum {} \\; -o -type l -printf '%P l %l\n' -o -printf '%P %y\n' \\) | sort"]).current_dir(d).output().unwrap();
    String::from_utf8(o.stdout).unwrap()
}
/// A tree of all kinds of things, packed by `mksquashfs` in every way that differs for a reader, comes out as it was.
#[test]
fn app_images_are_read_as_mksquashfs_writes_them() {
    let dir = temp("squash");
    let _ = std::fs::remove_dir_all(&dir);
    let tree = dir.join("tree");
    std::fs::create_dir_all(tree.join("many")).unwrap();
    std::fs::create_dir_all(tree.join("empty/deeper")).unwrap();
    let put = |p: &str, b: &[u8]| std::fs::write(tree.join(p), b).unwrap();
    for i in 0..1500 { put(&format!("many/{}-{i}", "n".repeat(i % 60)), format!("this is number {i}").repeat(i % 9).as_bytes()); }
    for (i, s) in samples().iter().enumerate() { put(&format!("sample{i}"), s); }
    // As long as one block, or a byte more or less.
    for n in [4095, 4096, 4097, 131071, 131072, 131073] { put(&format!("size{n}"), &samples()[4][..n]); }
    put("Źdźbło 世", b"x");
    std::fs::File::create(tree.join("sparse")).unwrap().set_len(3_000_001).unwrap();
    std::fs::hard_link(tree.join("sample5"), tree.join("again")).unwrap();
    std::fs::hard_link(tree.join("Źdźbło 世"), tree.join("empty/same")).unwrap();
    std::os::unix::fs::symlink("../elsewhere", tree.join("empty/link")).unwrap();
    assert!(Command::new("sh").args(["-c", "chmod 4751 sample1; chmod 600 sample2; chmod 444 sample3"]).current_dir(&tree).status().unwrap().success());
    let want = look(&tree).replace(" 4751 ", " 751 ");
    assert_eq!(want.lines().count(), 1500 + 8 + 6 + 8);
    let ways: &[&[&str]] = &[&["-comp", "gzip"], &["-comp", "gzip", "-b", "4K", "-no-fragments"], &["-comp", "gzip", "-b", "1M", "-always-use-fragments"], &["-comp", "xz"], &["-comp", "xz", "-Xbcj", "x86", "-b", "1M"], &["-comp", "zstd"], &["-comp", "zstd", "-b", "4K"], &["-comp", "zstd", "-noI", "-noD", "-noF"], &["-comp", "gzip", "-no-exports", "-no-xattrs", "-no-sparse"], &["-comp", "lz4"], &["-comp", "lzo"]];
    std::thread::scope(|s| for (i, w) in ways.iter().enumerate() {
        let (dir, tree, want) = (&dir, &tree, &want);
        s.spawn(move || {
            let (fs, file, to) = (dir.join(format!("{i}.fs")), dir.join(format!("{i}.AppImage")), dir.join(format!("{i}")));
            let Ok(o) = Command::new("mksquashfs").arg(tree).arg(&fs).args(*w).args(["-noappend", "-quiet", "-no-progress"]).output() else { return skip("There's no mksquashfs on this computer") };
            assert!(o.status.success(), "{w:?} {}", String::from_utf8_lossy(&o.stderr));
            std::fs::write(&file, common::app_image(&std::fs::read(&fs).unwrap())).unwrap();
            let (ok, said) = unpack(&["--to".as_ref(), to.as_os_str(), file.as_os_str()]);
            if matches!(w[1], "lz4" | "lzo") { assert!(!ok && said.ends_with(&format!("is packed in a way AXIOM can't open yet ({}).\n", w[1])), "{said}"); return; }
            assert!(ok && said.starts_with(&format!("{i}.AppImage: 1519 files added to ")), "{w:?} {said}");
            assert!(look(&to) == *want, "{w:?}");
            // Only into a folder with nothing in it.
            let (ok, said) = unpack(&["--to".as_ref(), to.as_os_str(), file.as_os_str()]);
            assert!(!ok && said.ends_with("isn't empty. An AppImage is unpacked only into a new folder or an empty one.\n"), "{said}");
            let (ok, said) = unpack(&["--list".as_ref(), file.as_os_str()]);
            assert!(ok && said.lines().count() == want.lines().count() && said.contains("\nempty/link -> ../elsewhere\n") && said.contains("many/\n"), "{said}");
        });
    });
    std::fs::remove_dir_all(dir).unwrap();
}
/// Opens a file system in memory, and writes out all of it.
fn squashed(b: &[u8], most: u64) -> Result<Vec<(String, Vec<u8>)>, Bad> {
    let read = |at: u64, to: &mut [u8]| usize::try_from(at).ok().and_then(|at| b.get(at..at.checked_add(to.len())?)).map(|s| to.copy_from_slice(s)).is_some();
    let mut i = squash::Image::open(&read, 0, b.len() as u64, most, common::sha256)?;
    if i.size > most { return Err(Bad::Damaged(BIG)); }
    let all = std::mem::take(&mut i.all);
    let mut out = vec![];
    for t in &all {
        let mut v = vec![];
        if let squash::Kind::File(f) = &t.what { assert!(i.write(f, &mut |b| { v.extend_from_slice(b); true })?); assert_eq!(v.len() as u64, f.size); }
        out.push((t.path.clone(), v));
    }
    Ok(out)
}
#[test]
fn a_harmful_file_system_is_refused() {
    use common::{BLOCK, Thing::*, inode, squash_of, words32};
    let good = || vec![("AppRun", File(0o755, b"#!/bin/sh\n")), ("a", File(0o644, &[7; BLOCK + 5])), ("b", Again(1)), ("l", Link("a"))];
    let b = squash_of(&good());
    assert_eq!(squashed(&b, 1 << 30).unwrap().iter().map(|t| (t.0.as_str(), t.1.len())).collect::<Vec<_>>(), [("AppRun", 10), ("a", BLOCK + 5), ("b", 0), ("l", 0)]);
    // Two names for one file are one file.
    let read = |at: u64, to: &mut [u8]| { to.copy_from_slice(&b[at as usize..][..to.len()]); true };
    let i = squash::Image::open(&read, 0, b.len() as u64, 1 << 30, common::sha256).unwrap();
    assert!(matches!(i.all[2].what, squash::Kind::Hard(1)));
    // Each name counts whole, in pages of 4,096 bytes, and 1,024 more.
    assert_eq!(i.size, 4096 + 2 * 8192 + 4 * 1024);
    let no = |what: &str, b: &[u8], why: Option<Bad>| { let start = std::time::Instant::now(); let r = squashed(b, 1 << 30); assert!(r.is_err(), "{what}"); if let Some(w) = why { assert_eq!(r.unwrap_err(), w, "{what}"); } assert!(start.elapsed().as_secs() < 3, "{what}"); };
    // The file is cut anywhere.
    for n in (0..b.len()).step_by(7) { assert!(squashed(&b[..n], 1 << 30).is_err(), "{n}"); }
    // Numbers at the front: size of blocks, its log2, versions, the first folder, and where the tables and the end are.
    let put = |at: usize, v: &[u8]| { let mut c = b.clone(); c[at..at + v.len()].copy_from_slice(v); c };
    for (at, v) in [(0, &b"hsqx"[..]), (12, &[0; 4]), (12, &[0, 8, 0, 0]), (12, &[1, 16, 0, 0]), (12, &[0, 0, 32, 0]), (22, &[13, 0]), (28, &[3, 0]), (30, &[1, 0]), (32, &[0xFF; 8]), (32, &[0, 0, 1, 0, 0, 0, 0, 0]), (32, &[0; 8]), (40, &[0xFF; 8]), (40, &[96, 0, 0, 0, 0, 0, 0, 0]), (64, &[0xFF; 8]), (64, &[0; 8]), (72, &[0xFE; 8]), (16, &[0xFF; 4])] { no(&format!("{at} {v:?}"), &put(at, v), None); }
    for (n, name) in [(2, "lzma"), (3, "lzo"), (5, "lz4")] { no(name, &put(20, &[n, 0]), Some(Bad::Unknown(name))); }
    // A folder that lies in itself, one in two places, and a kind that nobody unpacks.
    let folder = |size: u16| inode(1, 0o755, &[&words32(&[0, 2]), &size.to_le_bytes(), &[0; 2], &words32(&[1])]);
    let own = 12 + 8 + 1 + 3;
    no("in itself", &squash_of(&[("d", Raw(folder(own)))]), Some(Bad::Damaged("a folder in it is in two places")));
    no("twice", &squash_of(&[("d", Raw(folder(3))), ("e", Again(0))]), Some(Bad::Damaged("a folder in it is in two places")));
    for kind in [4, 5, 6, 7, 11, 14] { no("device", &squash_of(&[("d", Raw(inode(kind, 0o644, &[&[0; 40]])))]), Some(Bad::Unsafe(STRANGE))); }
    no("kind 0", &squash_of(&[("d", Raw(inode(0, 0o644, &[&[0; 40]])))]), None);
    // Names.
    for n in ["a/b", "..", ".", "a\0b"] { no(n, &squash_of(&[(n, File(0o644, b""))]), Some(Bad::Damaged("a name in it makes no sense"))); }
    no("alike", &squash_of(&[("a", File(0o644, b"")), ("a", File(0o644, b"x"))]), Some(Bad::Damaged(TWICE)));
    no("line", &squash_of(&[("a\nb", File(0o644, b""))]), Some(Bad::Unsafe(UNSHOWN)));
    no("long", &squash_of(&[(&"x".repeat(256), File(0o644, b""))]), Some(Bad::Unsafe(LONG)));
    no("target", &squash_of(&[("a", Link("b\nc"))]), Some(Bad::Unsafe(UNSHOWN)));
    no("nowhere", &squash_of(&[("a", Link(""))]), None);
    no("target without end", &squash_of(&[("a", Raw(inode(3, 0o777, &[&words32(&[1, u32::MAX])])))]), None);
    // Only the last piece of a table may be short: what follows this one is another table.
    no("into the next table", &squash_of(&[("a", Raw(inode(3, 0o777, &[&words32(&[1, 40])])))]), Some(Bad::Damaged("it ends too early")));
    // Sizes: 1 TB of nothing, and one that the list of blocks can't have.
    let file = |size: u64, rest: &[u32]| inode(9, 0o644, &[&96u64.to_le_bytes(), &size.to_le_bytes(), &[0; 8], &words32(&[1, u32::MAX, 0, u32::MAX]), &words32(rest)]);
    no("1 TB", &squash_of(&[("a", Raw(file(1 << 40, &[0; 4])))]), Some(Bad::Damaged(BIG)));
    no("all there is", &squash_of(&[("a", Raw(file(u64::MAX, &[0; 4])))]), Some(Bad::Damaged(BIG)));
    no("no blocks", &squash_of(&[("a", Raw(file(1 << 29, &[0; 4])))]), None);
    assert_eq!(squashed(&squash_of(&[("a", Raw(file(BLOCK as u64 * 2, &[0; 2])))]), 1 << 20).unwrap()[0].1, vec![0; BLOCK * 2]);
    // A block that is too long, too short, too far away, or not packed at all.
    for v in [BLOCK as u32 + 1 | 1 << 24, 5 | 1 << 24, 0xFF_FFFF, 200] { no(&format!("block {v:x}"), &squash_of(&[("a", Raw(file(BLOCK as u64, &[v])))]), None); }
    // What is packed is never longer than what comes out, or one long block that gives a single byte could be unpacked for each of many files.
    no("long for a byte", &squash_of(&[("a", Raw(file(1, &[200]))), ("b", File(0o644, &[0; 300]))]), Some(Bad::Damaged("its list of files makes no sense")));
    // The kernel copies a file to make it longer, so it has to fit into memory twice, beside those that are there already.
    let b2 = squash_of(&[("a", Raw(file(BLOCK as u64 * 256, &[0; 256])))]);
    let read2 = |at: u64, to: &mut [u8]| { to.copy_from_slice(&b2[at as usize..][..to.len()]); true };
    let i2 = squash::Image::open(&read2, 0, b2.len() as u64, 1 << 30, common::sha256).unwrap();
    assert_eq!((i2.size, i2.peak), (BLOCK as u64 * 256 + 1024, 2 * BLOCK as u64 * 256));
    // Four billion pieces that all lie in one place.
    let mut c = b.clone();
    let list = c.len() as u64;
    let piece = c.len() as u64 + 8;
    c.extend(piece.to_le_bytes());
    c.extend((8192u16 | 0x8000).to_le_bytes());
    c.extend([words32(&[96, 0, 5 | 1 << 24, 0])].concat().repeat(512));
    c[16..20].copy_from_slice(&[0xFF; 4]);
    c[80..88].copy_from_slice(&list.to_le_bytes());
    let used = c.len() as u64;
    c[40..48].copy_from_slice(&used.to_le_bytes());
    no("many pieces", &c, Some(Bad::Unsafe(CROWD)));
    // 512 that share the same 4,000 bytes: together more than the whole file system has.
    c[16..20].copy_from_slice(&512u32.to_le_bytes());
    let at = c.len() - 512 * 16;
    for e in c[at..].chunks_mut(16) { e.copy_from_slice(&words32(&[96, 0, 4000, 0])); }
    no("pieces in each other", &c, Some(Bad::Damaged("its list of files makes no sense")));
    // A rest in a piece that isn't there.
    no("fragment", &squash_of(&[("a", Raw(inode(2, 0o644, &[&words32(&[96, 0, 0, 5])])))]), None);
}
#[test]
fn nonsense_in_a_file_system_does_no_harm() {
    let dir = temp("squashes");
    std::fs::create_dir_all(dir.join("t/d")).unwrap();
    for i in 0..40 { std::fs::write(dir.join(format!("t/d/{i}")), [i; 100]).unwrap(); }
    std::fs::write(dir.join("t/large"), &samples()[4][..9000]).unwrap();
    std::os::unix::fs::symlink("large", dir.join("t/l")).unwrap();
    let mut seeds = vec![common::squash_of(&[("AppRun", common::Thing::File(0o755, b"#!/bin/sh\n")), ("b", common::Thing::Again(0)), ("l", common::Thing::Link("a"))])];
    // Not packed, so that what is changed gets as far as the readers; and packed.
    for (i, w) in [&["-noI", "-noF", "-noD"][..], &["-noI", "-noF", "-noD", "-no-fragments"], &[]].iter().enumerate() {
        let f = dir.join(format!("{i}.fs"));
        let Ok(o) = Command::new("mksquashfs").arg(dir.join("t")).arg(&f).args(*w).args(["-b", "4K", "-nopad", "-noappend", "-quiet", "-no-progress"]).output() else { skip("There's no mksquashfs on this computer"); break };
        assert!(o.status.success());
        seeds.push(std::fs::read(f).unwrap());
    }
    std::fs::remove_dir_all(&dir).unwrap();
    for s in &seeds { assert!(squashed(s, 1 << 20).is_ok()); }
    let mut d = Dice(9);
    for _ in 0..150_000 {
        let mut b = seeds[d.below(seeds.len())].clone();
        // The tables are at the end.
        for _ in 0..1 + d.below(4) { let i = if d.below(3) == 0 { d.below(96) } else { b.len() - 1 - d.below(b.len().min(2500)) }; b[i] = if d.below(2) == 0 { d.next() as u8 } else { [0, 1, 2, 3, 8, 9, 10, 0x7F, 0x80, 0xFF][d.below(10)] }; }
        if d.below(8) == 0 { let n = d.below(b.len()); b.truncate(n); }
        if let Ok(all) = squashed(&b, 1 << 20) { assert!(all.iter().map(|a| a.1.len()).sum::<usize>() <= 1 << 20); }
    }
}
/// Where the files begin is said by the program in front of them, in either of two ways.
#[test]
fn the_files_are_found_behind_the_program() {
    let whole = |b: &[u8]| { let read = |at: u64, to: &mut [u8]| usize::try_from(at).ok().and_then(|at| b.get(at..at.checked_add(to.len())?)).map(|s| to.copy_from_slice(s)).is_some(); squash::behind(&read, b.len() as u64) };
    let b = common::app_image(&[0; 1000]);
    assert_eq!(whole(&b), Ok(128));
    let section = |kind: u32, at: u64, size: u64| { let mut b = b.clone(); b[68..72].copy_from_slice(&kind.to_le_bytes()); b[88..96].copy_from_slice(&at.to_le_bytes()); b[96..104].copy_from_slice(&size.to_le_bytes()); whole(&b) };
    assert_eq!((section(1, 200, 100), section(8, 200, 100), section(1, 10, 20)), (Ok(300), Ok(128), Ok(128)));
    assert!(section(1, u64::MAX, 2).is_err() && section(1, 200, 1 << 40).is_err());
    let put = |at: usize, v: &[u8]| { let mut c = b.clone(); c[at..at + v.len()].copy_from_slice(v); whole(&c) };
    for (at, v) in [(58, &[63, 0][..]), (60, &[0, 0]), (60, &[0xFF, 0xFF]), (40, &[0xFF; 8]), (4, &[1])] { assert!(put(at, v).is_err(), "{at}"); }
    for n in [0, 63, 100] { assert!(whole(&b[..n]).is_err()); }
}
/// That AXIOM lacks something isn't the file's fault, and a program that isn't an AppImage isn't damaged.
#[test]
fn what_isnt_damaged_isnt_called_that() {
    assert_eq!((Bad::of(FILTER), Bad::of(KIND), Bad::of(BIG)), (Bad::Unknown("an xz filter"), Bad::Unknown("an xz checksum"), Bad::Damaged(BIG)));
    let file = temp("not-one");
    let said = |b: &[u8]| { std::fs::write(&file, b).unwrap(); let (ok, said) = unpack(&["--list".as_ref(), file.as_os_str()]); assert!(!ok); said.replace(file.file_name().unwrap().to_str().unwrap(), "X") };
    let app = common::app_image(&[0; 1000]);
    let with = |all: &[(usize, u8)]| { let mut b = app.clone(); for (at, v) in all { b[*at] = *v; } b };
    let none = "There's nothing to unpack in X: it's a program, not an AppImage.\n";
    // No table of sections: with the mark it was one, without it is any program.
    assert_eq!(said(&with(&[(8, 0), (9, 0), (60, 0)])), none);
    assert_eq!(said(&with(&[(8, 0), (9, 0)])), none);
    assert_eq!(said(&with(&[(60, 0)])), "X is damaged: its program makes no sense.\n");
    assert_eq!(said(&with(&[(4, 1)])), "X: It was made for 32-bit computers. AXIOM runs 64-bit Linux programs so far.\n");
    std::fs::remove_file(file).unwrap();
}
/// When an AppImage turns out to be damaged on the way, only what came from it goes.
#[test]
fn a_failed_appimage_takes_nothing_else_along() {
    use common::{BLOCK, Thing::*, inode, squash_of, words32};
    let file = |blocks: &[u32]| inode(9, 0o644, &[&96u64.to_le_bytes(), &(blocks.len() as u64 * BLOCK as u64).to_le_bytes(), &[0; 8], &words32(&[1, u32::MAX, 0, u32::MAX]), &words32(blocks)]);
    let (app, dir) = (temp("late"), temp("late-in"));
    std::fs::write(&app, common::app_image(&squash_of(&[("a", File(0o644, &[1; 10])), ("large", Raw(file(&[0; 1900]))), ("late", Raw(file(&[5 | 1 << 24])))]))).unwrap();
    let mut met = 0;
    for _ in 0..30 {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut c = Command::new(axiom_host::UNPACK).args(["--to".as_ref(), dir.as_os_str(), app.as_os_str()]).stderr(std::process::Stdio::null()).spawn().unwrap();
        // While the large one is being written, somebody saves a letter there.
        let there = loop { if dir.join("large").exists() { break true; } if c.try_wait().unwrap().is_some() { break false; } };
        if there { std::fs::write(dir.join("letter"), "mine").unwrap(); }
        assert!(!c.wait().unwrap().success());
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, if there { vec!["letter"] } else { vec![] });
        met += there as usize;
    }
    assert!(met > 0, "the letter never came in time");
    std::fs::remove_dir_all(dir).unwrap();
    std::fs::remove_file(app).unwrap();
}
/// One folder by two names, as /usr/lib64 leads to /usr/lib in AXIOM and Fedora's packages use both.
#[test]
fn a_folder_by_two_names_is_one() {
    let (dir, file) = (temp("both"), temp("both.rpm"));
    let run = |all: &[common::Piece]| {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        std::os::unix::fs::symlink("lib", dir.join("lib64")).unwrap();
        std::fs::write(&file, common::rpm("both", "1", all)).unwrap();
        unpack(&["--to".as_ref(), dir.as_os_str(), file.as_os_str()])
    };
    let (ok, said) = run(&[(b'5', "./lib/py", 0o755, "", b""), (b'5', "./lib/py/site", 0o755, "", b""), (b'5', "./lib64/py", 0o755, "", b""), (b'0', "./lib64/py/os", 0o644, "", b"os"), (b'0', "./lib64/new/x", 0o644, "", b"x"), (b'0', "./lib/new/y", 0o644, "", b"y")]);
    assert!(ok, "{said}");
    for f in ["lib/py/site", "lib/py/os", "lib/new/x", "lib/new/y"] { assert!(dir.join(f).exists(), "{f}"); }
    for other in [(b'0', "./lib64/x", 0o644, "", &b"2"[..]), (b'5', "./lib64/x", 0o755, "", b"")] {
        let (ok, said) = run(&[(b'0', "./lib/x", 0o644, "", b"1"), other]);
        assert!(!ok && said.ends_with("isn't safe to unpack: two things in it would get the same place.\n"), "{said}");
    }
    std::fs::remove_dir_all(dir).unwrap();
    std::fs::remove_file(file).unwrap();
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
fn nonsense_in_rpm_does_no_harm() {
    let pieces: &[common::Piece] = &[(b'5', "d", 0o755, "", b""), (b'0', "d/f", 0o644, "", b"text"), (b'1', "d/g", 0o644, "d/f", b""), (b'2', "l", 0o777, "d/f", b"")];
    let (file, list) = (common::rpm("a", "1", pieces), common::cpio_of(pieces));
    let mut d = Dice(5);
    for _ in 0..200_000 {
        let (mut r, mut c) = (file.clone(), list.clone());
        for _ in 0..1 + d.below(4) { let i = 96 + d.below(500); r[i] = if d.below(2) == 0 { d.next() as u8 } else { [0, 1, 4, 6, 8, 9, 255][d.below(7)] }; }
        for _ in 0..1 + d.below(3) { let i = d.below(c.len()); c[i] = if d.below(3) == 0 { d.next() as u8 } else { b"0123456789abcdefFX"[d.below(18)] }; }
        if d.below(4) == 0 { let n = d.below(r.len()); r.truncate(n); let n = d.below(c.len()); c.truncate(n); }
        let _ = (rpm(&r).map(|r| r.packed.len()), cpio(&c));
    }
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
