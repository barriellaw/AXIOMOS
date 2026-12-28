//! AXIOM's cryptography without QEMU: published examples, and whether what is built is what was chosen. The crate isn't used by
//! the workshop itself, so that only the nested builds need its libraries; the program `knows` runs the checks.
use std::{collections::BTreeMap, fs, io::{Read, Write}, net::{TcpListener, TcpStream}, path::{Path, PathBuf}, process::{Command, Stdio}, sync::atomic::{AtomicUsize, Ordering::SeqCst}, thread, time::{Duration, SystemTime}};

mod common;
use common::tls::*;

/// Runs one check, or with an empty name all of them.
fn knows(name: &str) -> String {
    let o = Command::new(axiom_host::KNOWS).args((!name.is_empty()).then_some(name)).output().unwrap();
    let t = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(o.status.success() && t.contains(": right"), "{t}{}", String::from_utf8_lossy(&o.stderr));
    t
}

#[test]
fn known_answers() { for n in ["sums", "chacha20"] { knows(n); } }
// The generator of random numbers: `system/crypto/src/known.rs` says what each looks at.
#[test]
fn the_same_gives_the_same() { knows("the_same_gives_the_same"); }
#[test]
fn old_numbers_stay_secret() { knows("old_numbers_stay_secret"); }
#[test]
fn early_numbers() { knows("early_numbers"); }
#[test]
fn not_before_256_bits() { knows("not_before_256_bits"); }
#[test]
fn nothing_counts_for_nothing() { knows("nothing_counts_for_nothing"); }
#[test]
fn time_parts_them() { knows("time_parts_them"); }
#[test]
fn any_length() { knows("any_length"); }
#[test]
fn late_secrets_count() { knows("late_secrets_count"); }
#[test]
fn the_heaps_share_nothing() { knows("the_heaps_share_nothing"); }

// Sealing, signatures and passwords: `system/crypto/src/known_secrets.rs`.
#[test]
fn sealing_as_published() { knows("sealing_as_published"); }
#[test]
fn signatures_as_published() { knows("signatures_as_published"); }
#[test]
fn passwords_as_published() { knows("passwords_as_published"); }
#[test]
fn seals_as_others_do() { knows("seals_as_others_do"); }
#[test]
fn signs_as_others_do() { knows("signs_as_others_do"); }
#[test]
fn passwords_as_others_do() { knows("passwords_as_others_do"); }
#[test]
fn sealed_twice_differs() { knows("sealed_twice_differs"); }
#[test]
fn what_it_is_about_counts() { knows("what_it_is_about_counts"); }
#[test]
fn a_signature_for_one_purpose_is_wrong_for_every_other() { knows("a_signature_for_one_purpose_is_wrong_for_every_other"); }
#[test]
fn weak_keys_are_refused() { knows("weak_keys_are_refused"); }
#[test]
fn damaged_never_opens() { knows("damaged_never_opens"); }
#[test]
fn nonsense_does_no_harm() { knows("nonsense_does_no_harm"); }
#[test]
fn without_random_numbers_nothing_is_made() { knows("without_random_numbers_nothing_is_made"); }
#[test]
fn impossible_costs() { knows("impossible_costs"); }
#[test]
fn same_is_the_same() { knows("same_is_the_same"); }
// This one is in `knows` itself, because it looks at the memory that a program gives back.
#[test]
fn nothing_is_left_behind() { knows("nothing_is_left_behind"); }

/// What a lock file names: name and version, and the sum of the source it was made with. None: it lies in this repository.
fn locked(part: &str) -> BTreeMap<String, Option<String>> {
    let t = fs::read_to_string(Path::new(axiom_host::ROOT).join("system").join(part).join("Cargo.lock")).unwrap();
    t.split("[[package]]").skip(1).map(|p| {
        let field = |f: &str| p.lines().find_map(|l| l.strip_prefix(f)?.strip_prefix(" = \"")?.strip_suffix('"')).map(String::from);
        (format!("{}-{}", field("name").unwrap(), field("version").unwrap()), field("checksum"))
    }).collect()
}
/// `ring` wants this one for Windows on ARM only. An empty crate of ours takes its place (`system/crypto/nothing`): the real one brings 50 MB along.
const NOTHING: &str = "windows-sys-0.52.0";
/// The kernel, the programs and the crate must all name the same libraries, and those are the ones that are kept here. Whether what is
/// kept is what their makers published takes the network: GitHub compares it, in the job `libraries`.
#[test]
fn one_version_of_each() {
    let root = Path::new(axiom_host::ROOT).join("system");
    let all: BTreeMap<_, _> = locked("crypto").into_iter().filter(|(n, _)| n != "crypto-0.1.0").collect();
    assert!(all.len() > 5 && all.iter().all(|(n, sum)| sum.is_none() == (n == NOTHING)) && all.contains_key(NOTHING), "{all:?}");
    for part in ["kernel", "userland"] {
        let theirs: BTreeMap<_, _> = locked(part).into_iter().filter(|(n, _)| ![format!("{part}-0.1.0"), "crypto-0.1.0".into()].contains(n)).collect();
        // The kernel has only what sums and random numbers need.
        let wanted = if part == "kernel" { all.clone().into_iter().filter(|(n, _)| theirs.contains_key(n)).collect() } else { all.clone() };
        assert_eq!(theirs, wanted, "system/{part}/Cargo.lock has other libraries than system/crypto/Cargo.lock");
        assert_eq!(theirs.keys().any(|n| ["argon2-", "ed25519-", "poly1305-"].iter().any(|l| n.starts_with(l))), part != "kernel", "{part}");
        // These contain assembly and C, and ask the system for random numbers.
        for l in ["ring-", "rustls-"] { assert_eq!(theirs.keys().any(|n| n.starts_with(l)), part != "kernel", "{part}: {l}"); }
        let toml = fs::read_to_string(root.join(part).join("Cargo.toml")).unwrap();
        let direct: Vec<_> = toml.split("[dependencies]\n").nth(1).unwrap().lines().take_while(|l| !l.starts_with('[')).filter(|l| !l.is_empty()).collect();
        assert!(direct.len() == 1 && direct[0].starts_with("crypto = { path = \"../crypto\""), "only system/crypto may name libraries: {direct:?}");
    }
    let mut kept = BTreeMap::new();
    for e in fs::read_dir(root.join("crypto/vendor")).unwrap().flatten() {
        let t = fs::read_to_string(e.path().join(".cargo-checksum.json")).unwrap();
        let sum = t.split("\"package\":\"").nth(1).unwrap().split('"').next().unwrap().to_string();
        kept.insert(e.file_name().into_string().unwrap(), Some(sum));
    }
    let all: BTreeMap<_, _> = all.into_iter().filter(|(n, _)| n != NOTHING).collect();
    assert_eq!(kept, all, "system/crypto/vendor isn't what system/crypto/Cargo.lock names");
    let toml = fs::read_to_string(root.join("crypto/Cargo.toml")).unwrap();
    let direct: Vec<_> = toml.split("[dependencies]\n").nth(1).unwrap().lines().take_while(|l| !l.starts_with('[')).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    assert!(direct.len() > 1 && direct.iter().all(|l| l.contains("version = \"=")), "each version has to be exact: {direct:?}");
}
/// What the licences ask for is on AXIOM's disk.
#[test]
fn licences_are_on_the_disk() {
    let t = fs::read_to_string(Path::new(axiom_host::SYSTEM).join("axiom/licences/crypto.txt")).unwrap();
    for n in locked("crypto").keys().filter(|n| !["crypto-0.1.0", NOTHING].contains(&n.as_str())) { assert!(t.contains(n.as_str()), "{n}"); }
    // Parts that a library took from others, with licences of their own.
    for n in ["ring-0.17.14/third_party/fiat", "ring-0.17.14/src/polyfill/once_cell"] { assert!(t.contains(n), "{n}"); }
    assert!(t.contains("Permission is hereby granted, free of charge") && t.contains("Apache License"));
}

// Whom programs trust on the Internet: `system/certs`.
const CERTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/system/certs");
/// Every root that Mozilla trusts for websites, by file name.
fn roots() -> Vec<PathBuf> {
    let mut all: Vec<_> = fs::read_dir(format!("{CERTS}/mozilla")).unwrap().flatten().map(|e| e.path()).collect();
    all.sort();
    all
}
fn together(of: &[PathBuf]) -> Vec<u8> { of.iter().flat_map(|f| fs::read(f).unwrap()).collect() }
fn on_disk(at: &str) -> Vec<u8> { fs::read(Path::new(axiom_host::SYSTEM).join(at)).unwrap_or_else(|e| panic!("{at}: {e}")) }
fn sha256(b: &[u8]) -> String {
    let mut c = Command::new("sha256sum").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(b).unwrap();
    String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap()[..64].into()
}
#[test]
fn the_roots_are_the_ones_in_the_readme() {
    let (all, readme) = (roots(), fs::read_to_string(format!("{CERTS}/README.md")).unwrap());
    let says = |what: &str| readme.lines().find_map(|l| l.strip_prefix(&format!("- {what}: "))).unwrap_or_else(|| panic!("README.md doesn't say: {what}")).to_string();
    assert!(all.len() > 50);
    assert_eq!(says("Roots"), all.len().to_string());
    assert_eq!(says("SHA-256 of all files, in the order of their names"), sha256(&together(&all)));
    // Linux programs get them all, in one file and one by one.
    assert!(on_disk("etc/ssl/certs/ca-certificates.crt") == together(&all), "the disk has other roots than system/certs");
    for f in &all { assert!(on_disk(&format!("etc/ssl/certs/{}", f.file_name().unwrap().to_str().unwrap())) == fs::read(f).unwrap(), "{}", f.display()); }
    assert_eq!(fs::read_dir(Path::new(axiom_host::SYSTEM).join("etc/ssl/certs")).unwrap().count(), all.len() + 1);
    assert!(String::from_utf8(on_disk("axiom/links")).unwrap().contains("\n/usr/lib/ssl/certs /etc/ssl/certs\n"));
    let licence = String::from_utf8(on_disk("axiom/licences/certificates.txt")).unwrap();
    assert!(licence.contains("Common CA Database") && licence.contains("Community Data License Agreement - Permissive - Version 2.0"));
}
/// OpenSSL finds a root in the folder by the hash of its name, so a wrong file name means that it isn't there.
#[test]
fn each_root_has_its_name() {
    if !openssl() { return; }
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for f in roots() {
        let o = Command::new("openssl").args(["x509", "-noout", "-subject_hash", "-in"]).arg(&f).output().unwrap();
        let hash = String::from_utf8(o.stdout).unwrap().trim().to_string();
        let n = seen.entry(hash.clone()).or_default(); // two names may have the same one
        assert_eq!(f.file_name().unwrap().to_str().unwrap(), format!("{hash}.{n}"));
        *n += 1;
    }
}
/// A plain list can't say what Mozilla limits a root to, so AXIOM's own programs do without those that have a limit.
#[test]
fn our_own_list_leaves_out_the_limited() {
    let limited = fs::read_to_string(format!("{CERTS}/limited")).unwrap();
    let limited: Vec<&str> = limited.lines().map(|l| l.split(' ').next().unwrap()).collect();
    let (out, ours): (Vec<_>, Vec<_>) = roots().into_iter().partition(|f| limited.contains(&f.file_name().unwrap().to_str().unwrap()));
    assert!(!limited.is_empty() && out.len() == limited.len(), "{limited:?}");
    assert!(on_disk("axiom/roots.pem") == together(&ours));
}

// Secure connections: `system/crypto/src/web.rs`. The other side is OpenSSL.
fn now() -> u64 { SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() }
/// Gets `/answer` from this computer the way AXIOM's own programs do, and says what came of it.
fn asks(port: u16, name: &str, trust: &Path, now: u64) -> String {
    let o = Command::new(axiom_host::KNOWS).args(["web", &format!("127.0.0.1:{port}"), name]).arg(trust).args([&now.to_string(), "2"]).output().unwrap();
    assert!(o.status.code().is_some_and(|c| c < 2) && o.stderr.is_empty(), "it broke: {:?} {}", o.status, String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap().trim().into()
}
/// Whoever connects, within ten seconds.
fn caller(l: &TcpListener) -> TcpStream {
    l.set_nonblocking(true).unwrap();
    for _ in 0..1000 {
        if let Ok((s, _)) = l.accept() { s.set_nonblocking(false).unwrap(); s.set_read_timeout(Some(Duration::from_secs(10))).unwrap(); return s; }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("nobody connected");
}
const NAME: &str = "right.test";
/// `root` signs `middle`, which signs `leaf`. What is served is in `answer`; the second is what somebody who got all of it says.
fn chain(at: &str, kind: &[&str], size: usize) -> (Folder, String) {
    let d = Folder::new(at);
    d.make("root", kind, None, MAY_SIGN);
    d.make("middle", kind, Some("root"), MAY_SIGN);
    d.make("leaf", kind, Some("middle"), &server(NAME));
    let answer: Vec<u8> = (0..size as u32).flat_map(|i| i.wrapping_mul(2654435761).to_le_bytes()).take(size).collect();
    fs::write(d.at("answer"), &answer).unwrap();
    (d, format!("sure {size} {}", sha256(&answer)))
}
const MIDDLE: [&str; 2] = ["-cert_chain", "middle.pem"];

#[test]
fn the_shipped_roots_can_be_read() {
    let count = |at: &Path| String::from_utf8(Command::new(axiom_host::KNOWS).arg("roots").arg(at).output().unwrap().stdout).unwrap();
    let (shipped, limited) = (Path::new(axiom_host::SYSTEM).join("axiom/roots.pem"), fs::read_to_string(format!("{CERTS}/limited")).unwrap().lines().count());
    assert_eq!(count(&shipped), format!("roots {}\n", roots().len() - limited));
    // One that can't be read, or none, is no list at all.
    let bad = common::temp("bad-roots");
    let good = fs::read_to_string(&shipped).unwrap();
    for b in ["", "nobody", &good.replacen("MII", "MIJ", 1), &good[..good.len() - 40]] { fs::write(&bad, b).unwrap(); assert_eq!(count(&bad), "roots none\n"); }
    let _ = fs::remove_file(bad);
}
#[test]
fn sure_of_the_right_one() {
    if !openssl() { return; }
    for (n, kind) in [P256, RSA, ED25519].into_iter().enumerate() {
        let (d, sure) = chain(&format!("right-{n}"), kind, 100_000);
        for version in ["-tls1_2", "-tls1_3"] {
            let s = d.serve("leaf", &[&MIDDLE[..], &[version]].concat());
            assert_eq!(asks(s.port, NAME, &d.at("root.pem"), now()), sure, "{kind:?} {version}");
        }
    }
}
#[test]
fn unsure_of_others() {
    if !openssl() { return; }
    let (d, sure) = chain("others", P256, 100);
    let (root, year) = (d.at("root.pem"), 365 * 24 * 3600);
    let s = d.serve("leaf", &MIDDLE);
    assert_eq!(asks(s.port, NAME, &root, now()), sure);
    for (name, trust, at, why) in [
        ("wrong.test", &root, now(), "Name"), ("sub.right.test", &root, now(), "Name"), ("right.tes", &root, now(), "Name"), ("127.0.0.1", &root, now(), "Name"),
        (NAME, &root, now() + year, "Time"), (NAME, &root, now() - year, "Time"), (NAME, &root, 0, "Time"),
        (NAME, &Path::new(axiom_host::SYSTEM).join("axiom/roots.pem"), now(), "Stranger"),
    ] { assert_eq!(asks(s.port, name, trust, at), format!("unsure {why}"), "{name} at {at}"); }
    // It doesn't show who vouches for whoever vouches for it.
    assert_eq!(asks(d.serve("leaf", &[]).port, NAME, &root, now()), "unsure Stranger");
    // The commonest ones: made by whoever runs the server. OpenSSL makes the first kind if it isn't told otherwise.
    d.make("self", P256, None, &format!("basicConstraints=critical,CA:TRUE\nsubjectAltName=DNS:{NAME}\n"));
    d.make("self-plain", P256, None, &server(NAME));
    d.make("client", P256, Some("root"), &server(NAME).replace("serverAuth", "clientAuth"));
    // Whoever has a certificate for one website can't make them for others.
    d.make("by-leaf", P256, Some("leaf"), &server(NAME));
    fs::write(d.at("both.pem"), [text(&d.at("leaf.pem")), text(&d.at("middle.pem"))].concat()).unwrap();
    for (cert, more, why) in [("self", &[][..], "Stranger"), ("self-plain", &[], "Stranger"), ("client", &[], "Broken"), ("by-leaf", &["-cert_chain", "both.pem"], "Broken")] {
        assert_eq!(asks(d.serve(cert, more).port, NAME, &root, now()), format!("unsure {why}"), "{cert}");
    }
    // Trusting that very certificate makes no difference to what it may be used for.
    assert_ne!(asks(d.serve("client", &[]).port, NAME, &d.at("client.pem"), now()), sure);
}
/// What AXIOM's programs say first, taken apart: the versions they offer.
#[test]
fn only_1_2_and_1_3_are_offered() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let hears = thread::spawn(move || {
        let (mut s, mut head) = (caller(&l), [0; 5]);
        s.read_exact(&mut head).unwrap();
        let mut b = vec![0; u16::from_be_bytes([head[3], head[4]]) as usize];
        s.read_exact(&mut b).unwrap();
        b
    });
    asks(port, NAME, &Path::new(axiom_host::SYSTEM).join("axiom/roots.pem"), now());
    let b = hears.join().unwrap();
    let two = |at: usize| u16::from_be_bytes([b[at], b[at + 1]]) as usize;
    assert_eq!((b[0], two(4)), (1, 0x0303));
    let mut at = 4 + 2 + 32;
    at += 1 + b[at] as usize; // the number of an earlier connection
    at += 2 + two(at); // ways to encrypt
    at += 1 + b[at] as usize; // ways to compress
    at += 2;
    let mut versions = None;
    while at < b.len() { if two(at) == 43 { versions = Some(b[at + 5..at + 4 + two(at + 2)].to_vec()); } at += 4 + two(at + 2); }
    let mut versions: Vec<_> = versions.unwrap().chunks(2).map(|v| [v[0], v[1]]).collect();
    versions.sort();
    assert_eq!(versions, [[3, 3], [3, 4]]);
}
#[derive(Clone, Copy)]
enum Harm { None, /** changes this byte */ Change(usize), /** ends the connection after so many */ Cut(usize) }
/// Passes on what two say to each other, and does harm to what the server says. How much that was comes back.
fn between(to: u16, harm: Harm) -> (u16, thread::JoinHandle<usize>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    (port, thread::spawn(move || {
        let (mut a, mut b) = (caller(&l), TcpStream::connect(("127.0.0.1", to)).unwrap());
        let (mut from, mut into) = (a.try_clone().unwrap(), b.try_clone().unwrap());
        thread::spawn(move || { let _ = std::io::copy(&mut from, &mut into); let _ = into.shutdown(std::net::Shutdown::Both); });
        let (mut seen, mut buf) = (0, [0; 4096]);
        while let Ok(mut n) = b.read(&mut buf) {
            if n == 0 { break; }
            if let Harm::Change(at) = harm && (seen..seen + n).contains(&at) { buf[at - seen] ^= 1 << (at % 8); }
            if let Harm::Cut(at) = harm { n = n.min(at - seen); }
            seen += n;
            if a.write_all(&buf[..n]).is_err() || matches!(harm, Harm::Cut(at) if at == seen) { break; }
        }
        let _ = a.shutdown(std::net::Shutdown::Both);
        seen
    }))
}
#[test]
fn a_changed_byte_is_never_sure() {
    if !openssl() { return; }
    let (d, sure) = chain("changed", P256, 600);
    for version in ["-tls1_2", "-tls1_3"] {
        let (next, refused) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let args = [&MIDDLE[..], &[version]].concat();
        let s = d.serve("leaf", &args);
        let (port, all) = between(s.port, Harm::None);
        assert_eq!(asks(port, NAME, &d.at("root.pem"), now()), sure);
        let all = all.join().unwrap();
        drop(s);
        // A changed length makes the other side wait, and a server serves one at a time: so eight of them.
        thread::scope(|t| for _ in 0..8 { t.spawn(|| {
            let s = d.serve("leaf", &args);
            loop {
                let n = next.fetch_add(1, SeqCst);
                if n >= 150 { break; }
                let at = n * all / 150;
                let said = asks(between(s.port, Harm::Change(at)).0, NAME, &d.at("root.pem"), now());
                if said != sure { assert!(!said.starts_with("sure"), "byte {at} of {all}: {said}"); refused.fetch_add(1, SeqCst); }
            }
        }); });
        let refused = refused.into_inner();
        assert!(refused >= 140, "{version}: only {refused} of 150 were noticed");
    }
}
#[test]
fn nonsense_instead_of_a_connection() {
    let roots = Path::new(axiom_host::SYSTEM).join("axiom/roots.pem");
    let answers = |b: Vec<u8>, stay: bool| {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        thread::spawn(move || { let mut s = caller(&l); let _ = s.read(&mut [0; 4096]); let _ = s.write_all(&b); if stay { thread::sleep(Duration::from_secs(20)); } });
        asks(port, NAME, &roots, now())
    };
    assert_eq!(answers(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n".to_vec(), true), "speech");
    assert_eq!(answers(vec![], false), "speech");
    assert_eq!(answers(vec![], true), "silent");
    let mut x = 88172645463325252u64;
    for n in 0..200 {
        let mut b: Vec<u8> = (0..n * 7 % 900).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x as u8 }).collect();
        // Half of them look like the start of a real answer.
        if n % 2 == 0 { b.splice(..0, [22, 3, 3, 0, 200, 2, 0, 0, 196, 3, 3]); }
        assert_eq!(answers(b, false), "speech");
    }
}
/// Whoever can cut the line can't pass off a part for the whole.
#[test]
fn a_cut_line_is_never_the_end() {
    if !openssl() { return; }
    let (d, sure) = chain("cut", P256, 600);
    for version in ["-tls1_2", "-tls1_3"] {
        let args = [&MIDDLE[..], &[version]].concat();
        let s = d.serve("leaf", &args);
        let (port, all) = between(s.port, Harm::None);
        assert_eq!(asks(port, NAME, &d.at("root.pem"), now()), sure);
        let all = all.join().unwrap();
        for n in 0..60 {
            let at = n * all / 60;
            // A server doesn't always outlive that, so each time another one.
            let s = d.serve("leaf", &args);
            let said = asks(between(s.port, Harm::Cut(at)).0, NAME, &d.at("root.pem"), now());
            assert!(said == "speech" || said.starts_with("cut after "), "{version}, after {at} of {all} bytes: {said}");
        }
    }
}
