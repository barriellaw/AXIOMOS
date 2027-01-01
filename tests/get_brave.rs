//! What `get-brave` makes of the lists in Brave's package archive (46), without a network. They are signed, but that only says who wrote them. The rest of it is in `tests/axiom/get_brave.rs`.
#[path = "../system/userland/src/bin/get-brave/index.rs"]
#[allow(dead_code)]
mod index;
use index::*;

const SUM: &str = "b42cd44a50005c4bae9779ce6376051336722da3de0672fb5260d9c472a0cb25";
fn package(name: &str, kind: &str, version: &str) -> String {
    format!("Package: {name}\nPriority: optional\nInstalled-Size: 500872\nArchitecture: {kind}\nVersion: {version}\nDepends: a, b (>= 2:1.0~x)\nFilename: pool/main/b/{name}/{name}_{version}_{kind}.deb\nSize: 160326596\nSHA1: 00\nSHA256: {SUM}\nDescription: The web browser from Brave\n Version: 9.9.9 is only talked about here.\n")
}
#[test]
fn the_latest_brave_is_found() {
    let all = [package("brave-browser", "amd64", "1.99.57"), package("brave-browser", "amd64", "1.101.68"), package("brave-browser", "amd64", "1.101.67"), package("brave-origin", "amd64", "1.102.1"), package("brave-browser", "arm64", "1.103.1"), package("brave-keyring", "all", "9.1")].join("\n");
    let b = latest(&all).unwrap();
    assert_eq!((&b.version[..], &b.at[..], b.package.size, b.takes), ("1.101.68", "pool/main/b/brave-browser/brave-browser_1.101.68_amd64.deb", 160326596, 500872 << 10));
    assert_eq!(b.package.sum[..3], [0xb4, 0x2c, 0xd4]);
    assert_eq!(latest(""), None);
    assert_eq!(latest(&package("brave-keyring", "amd64", "1.2.3")), None);
}
#[test]
fn versions_are_numbers() {
    for (a, b) in [("1.101.68", "1.101.67"), ("1.101.68", "1.99.100"), ("2.0", "1.101.68"), ("1.101.68.1", "1.101.68"), ("1.10", "1.9"), ("1.0", ""), ("1.0", "nightly")] { assert!(later(a, b) && !later(b, a), "{a} {b}"); }
    for v in ["", "1", "1.", ".1", "1..2", "1.01", "1.-2", "1.+2", "1.2-3", "1.2~rc1", "2:1.2", "1.2 ", "1.a", "../1.2", "1.2/3", "1.9999999999", "1.2.3.4.5.6", "1.٣"] { assert!(!later(v, "0.1") && !later(v, v), "{v}"); }
    assert!(!later("1.101.68", "1.101.68"));
}
/// A version becomes a folder's name and a path a part of an address. Whatever is odd about them is as if it weren't there, and the one before it counts.
#[test]
fn odd_packages_dont_count() {
    let good = package("brave-browser", "amd64", "1.1.1");
    let new = package("brave-browser", "amd64", "1.2.2");
    for (from, to) in [
        ("Version: 1.2.2", "Version: 1.2.2/../../etc"), ("Version: 1.2.2", "Version: app"), ("Version: 1.2.2", "Version: "), ("Version: 1.2.2\n", ""), ("Version: 1.2.2\n", "Version: 1.2.2\nVersion: 1.2.3\n"),
        ("Filename: pool/", "Filename: /pool/"), ("Filename: pool/", "Filename: ../pool/"), ("Filename: pool/", "Filename: pool/../"), ("Filename: pool/", "Filename: pool//"), ("Filename: pool/", "Filename: https://a.test/"), ("Filename: pool/", "Filename: pool/?a=b&/"), ("Filename: pool/", "Filename: pool/a b/"), ("_amd64.deb", "_amd64.deb#x"), ("_amd64.deb", "_amd64.rpm"),
        ("Size: 160326596", "Size: 0"), ("\nSize: 160326596", "\nSize: 99999999999"), ("\nSize: 160326596", "\nSize: -1"), ("\nSize: 160326596", "\nSize: 99999999999999999999999999"), ("Installed-Size: 500872", "Installed-Size: 999999999999999"), ("Installed-Size: 500872", "Installed-Size: many"),
        ("SHA256: b4", "SHA256: b"), ("SHA256: b4", "SHA256: bg"), ("SHA256: b4", "SHA256: +4"), ("SHA256: b4", "SHA256: b4b4"), ("SHA256", "SHA-256"), ("Package: brave-browser", "Package: brave-browser\nPackage: brave-browser"), ("Architecture: amd64", "Architecture: amd64 arm64"),
    ] {
        let odd = new.replacen(from, to, 1);
        assert_ne!(odd, new, "{from}");
        for all in [format!("{good}\n{odd}"), format!("{odd}\n{good}")] { assert_eq!(latest(&all).map(|b| b.version).as_deref(), Some("1.1.1"), "{to}"); }
        assert_eq!(latest(&odd), None, "{to}");
    }
}
#[test]
fn the_list_of_files_names_the_list_of_packages() {
    let old = "a".repeat(40);
    let list = format!("Origin: Brave Software\nSHA1:\n {old} 49612 {PACKAGES}\nSHA256:\n {SUM}    53076 Contents-amd64\n {SUM}    49612 {PACKAGES}\n {SUM}   370949 main/binary-amd64/Packages\nSHA512:\n {old} 7 {PACKAGES}\n");
    assert_eq!(named(&list, PACKAGES, MOST[1]).unwrap().size, 49612);
    assert_eq!(named(&list, PACKAGES, 49611), None);
    assert_eq!(named(&list, "main/binary-arm64/Packages.gz", MB), None);
    for (from, to) in [("SHA256:", "SHA255:"), ("SHA256:\n", "SHA256:\nDate: x\n"), ("49612 main", "49612 x main"), (" 49612 main", " -1 main"), ("SHA256:\n", &format!("SHA256:\n {SUM} 1 {PACKAGES}\n")[..])] {
        let at = list.find("SHA256:").unwrap();
        let odd = format!("{}{}", &list[..at], list[at..].replacen(from, to, 1));
        assert_ne!(odd, list);
        assert_eq!(named(&odd, PACKAGES, MOST[1]), None, "{to}");
    }
}
#[test]
fn what_is_missing_is_said_before_anything_is_fetched() {
    let says = |kept: u64, memory: u64, lasts| lacks(ABOUT, kept * MB, memory * MB, lasts);
    assert_eq!(says(1200, 2300, true), None);
    assert_eq!(says(0, 2300, false), None);
    assert_eq!(says(110, 2300, true).unwrap(), "Brave needs 522 MB on the save disk, and there is room for 110 MB.");
    assert_eq!(says(1200, 1000, true).unwrap(), "Brave needs 1903 MB of free memory while it is installed, and there are 1000 MB.");
}
/// Whatever is cut off or changed: an answer, or none, and always soon.
#[test]
fn damaged_lists_do_no_harm() {
    let all = [package("brave-browser", "amd64", "1.1.1"), package("brave-browser", "amd64", "1.2.2")].join("\n");
    for i in 0..all.len() {
        latest(&all[..i]);
        for c in ["\0", "\n", " ", ":", "9", "ü"] { let t = format!("{}{c}{}", &all[..i], &all[i + 1..]); latest(&t); named(&t, PACKAGES, MB); }
    }
    let long = format!("SHA256:\n{}", " a b c\n".repeat(200_000));
    assert_eq!(named(&long, PACKAGES, MB), None);
    assert_eq!(latest(&"Package: brave-browser\n\n".repeat(200_000)), None);
}
