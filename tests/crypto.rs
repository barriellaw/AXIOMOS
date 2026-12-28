//! AXIOM's cryptography without QEMU: published examples, and whether what is built is what was chosen. The crate isn't used by
//! the workshop itself, so that only the nested builds need its libraries; the program `knows` runs the checks.
use std::{collections::BTreeMap, fs, io::Write, path::{Path, PathBuf}, process::{Command, Stdio}};

mod common;
use common::skip;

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
    if Command::new("openssl").arg("version").output().is_err() { return skip("OpenSSL isn't on this computer"); }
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
