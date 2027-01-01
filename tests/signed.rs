//! The signature on a list of packages, as `get-brave` checks it (46): made here by GnuPG, with keys that only these tests have. `system/crypto/src/signed.rs` is what is tested, through `knows`.
use std::{fs, path::PathBuf, process::Command};

mod common;
use common::*;

/// Somebody with keys of their own. GnuPG keeps a program running for each folder, which has to end with it.
struct Signer(PathBuf);
impl Drop for Signer { fn drop(&mut self) { let _ = Command::new("gpgconf").arg("--homedir").arg(&self.0).args(["--kill", "all"]).output(); let _ = fs::remove_dir_all(&self.0); } }
impl Signer {
    fn new(name: &str) -> Option<Signer> {
        if Command::new("gpg").arg("--version").output().is_err() { skip("GnuPG is missing"); return None; }
        let at = temp(name);
        fs::create_dir(&at).unwrap();
        fs::set_permissions(&at, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
        Some(Signer(at))
    }
    fn at(&self, f: &str) -> PathBuf { self.0.join(f) }
    fn gpg(&self, more: &[&str]) -> Vec<u8> {
        let o = Command::new("gpg").arg("--homedir").arg(&self.0).args(["--batch", "--yes", "--quiet", "--pinentry-mode", "loopback", "--passphrase", ""]).args(more).output().unwrap();
        assert!(o.status.success(), "gpg {more:?}: {}", String::from_utf8_lossy(&o.stderr));
        o.stdout
    }
    fn key(&self, who: &str, kind: &str) -> Vec<u8> { self.gpg(&["--quick-generate-key", who, kind, "sign", "never"]); self.gpg(&["--export", who]) }
    fn sign(&self, who: &str, text: &str, more: &[&str]) -> String {
        fs::write(self.at("text"), text).unwrap();
        String::from_utf8(self.gpg(&[&["--local-user", who][..], more, &["--clear-sign", "--output", "-", self.at("text").to_str().unwrap()]].concat())).unwrap()
    }
    /// What AXIOM makes of it. None: nothing counts as signed.
    fn says(&self, keys: &[u8], signed: &[u8]) -> Option<String> {
        fs::write(self.at("keys"), keys).unwrap();
        fs::write(self.at("signed"), signed).unwrap();
        let o = Command::new(axiom_host::KNOWS).arg("signed").arg(self.at("keys")).arg(self.at("signed")).output().unwrap();
        let t = String::from_utf8(o.stdout).unwrap();
        assert!(o.stderr.is_empty() && o.status.code().is_some_and(|c| c < 2), "it broke: {:?} {}", o.status, String::from_utf8_lossy(&o.stderr));
        match o.status.success() { true => Some(t.split_once(" keys\n").unwrap().1.into()), false => { assert!(matches!(&t[..], "not signed\n" | "keys none\n"), "{t}"); None } }
    }
}
const TEXT: &str = "Origin: Somebody\nDate: Thu, 01 Jan 2027\n- a line that begins so\n-----BEGIN PGP SIGNATURE-----\n\nFrom ü to \t the end\nSHA256:\n 00ff 12 main/Packages.gz\n";

#[test]
fn only_what_was_signed_counts() {
    let Some(g) = Signer::new("signed") else { return };
    let (ours, theirs) = (g.key("ours", "rsa2048"), g.key("theirs", "rsa3072"));
    let good = g.sign("ours", TEXT, &["--digest-algo", "SHA256"]);
    assert_eq!(g.says(&ours, good.as_bytes()).as_deref(), Some(TEXT));
    // Another key beside it does no harm, and its own doesn't help somebody else.
    assert_eq!(g.says(&[&theirs[..], &ours].concat(), good.as_bytes()).as_deref(), Some(TEXT));
    assert_eq!(g.says(&theirs, good.as_bytes()), None);
    // What comes at the ends of lines on the way isn't covered, and isn't handed on.
    assert_eq!(g.says(&ours, good.replace('\n', "\r\n").as_bytes()).as_deref(), Some(TEXT));
    assert_eq!(g.says(&ours, good.replace("2027\n", "2027 \t\n").as_bytes()).as_deref(), Some(TEXT));
    // With two signatures one that counts is enough.
    let both = g.sign("ours", TEXT, &["--local-user", "theirs", "--digest-algo", "SHA256"]);
    for k in [&ours, &theirs] { assert_eq!(g.says(k, both.as_bytes()).as_deref(), Some(TEXT)); }
    // Several lengths, so that a number with a zero in front comes up now and then.
    for n in 0..12 { let t = format!("{}\n", "x".repeat(n)); assert_eq!(g.says(&ours, g.sign("ours", &t, &["--digest-algo", "SHA256"]).as_bytes()), Some(t)); }

    let bad = |what: &str, t: String| { assert_ne!(t, good, "{what}"); assert_eq!(g.says(&ours, t.as_bytes()), None, "{what}"); };
    bad("another word", good.replace("Somebody", "Somebodi"));
    bad("a line more", good.replace("SHA256:\n", "SHA256:\n more\n"));
    bad("a line less", good.replace("Origin: Somebody\n", ""));
    bad("a line before the text", good.replacen("Hash: SHA256\n", "Hash: SHA256\nOrigin: Me\n", 1));
    bad("text before all of it", format!("Origin: Me\n{good}"));
    bad("text after all of it", format!("{good}Origin: Me\n"));
    bad("no end", good.replace("-----END PGP SIGNATURE-----\n", ""));
    bad("a line that looks like the end of the text", good.replace("- -----BEGIN", "-----BEGIN"));
    bad("another sum", g.sign("ours", TEXT, &["--digest-algo", "SHA512"]));
    bad("a signature that ends some day", g.sign("ours", TEXT, &["--digest-algo", "SHA256", "--default-sig-expire", "1y"]));
    bad("something that nobody here knows and that must be known", g.sign("ours", TEXT, &["--digest-algo", "SHA256", "--sig-notation", "!a@b.test=c"]));
    assert!(g.says(&ours, g.sign("ours", TEXT, &["--digest-algo", "SHA256", "--sig-notation", "a@b.test=c"]).as_bytes()).is_some());
    g.key("curve", "ed25519");
    let curve = g.gpg(&["--export", "curve"]);
    assert_eq!(g.says(&[&ours[..], &curve].concat(), good.as_bytes()), None, "a key of another kind");
    bad("another kind of signature", g.sign("curve", TEXT, &["--digest-algo", "SHA256"]));
    for k in [&b""[..], b"nobody", &ours[..ours.len() / 2], &ours[..100]] { assert_eq!(g.says(k, good.as_bytes()), None, "{} bytes of a key", k.len()); }
}
/// Whatever somebody makes of it: it never counts, and never stops the program.
#[test]
fn damaged_signatures_do_no_harm() {
    let Some(g) = Signer::new("hurt") else { return };
    let ours = g.key("ours", "rsa2048");
    let good = g.sign("ours", "a b\n", &["--digest-algo", "SHA256"]);
    let (g, ours, good) = (&g, &ours, good.as_bytes());
    let changed = |what: &[u8], i: usize, how: u8| { let mut b = what.to_vec(); b[i] = match how { 0 => b[i] ^ 1, 1 => 0, 2 => b'A', _ => 255 }; b };
    std::thread::scope(|s| for t in 0..8 { s.spawn(move || {
        let me = Signer(g.at(&format!("t{t}")));
        fs::create_dir(&me.0).unwrap();
        for i in (t..good.len()).step_by(8) {
            // The last line may lack its end, and nothing else.
            if i < good.len() - 1 && let Some(t) = me.says(ours, &good[..i]) { panic!("cut at {i}, and still: {t}") }
            let b = changed(good, i, (i / 8 % 4) as u8);
            // What isn't covered may change: the sum for telephones, and two bytes of the sum.
            if b != good && let Some(t) = me.says(ours, &b) { assert_eq!(t, "a b\n", "byte {i}"); }
        }
        for i in (t..ours.len()).step_by(8) { let b = changed(ours, i, (i / 8 % 4) as u8); if let Some(t) = me.says(&b, good) { assert_eq!(t, "a b\n", "byte {i} of the key"); } me.says(&ours[..i], good); }
    }); });
}
/// What Brave's server gives out now, and the keys that AXIOM has.
#[test]
#[ignore = "by hand: asks Brave's server"]
fn braves_own_list_is_signed() {
    let g = Signer::new("brave").unwrap();
    let list = Command::new("curl").args(["-sSf", "https://brave-browser-apt-release.s3.brave.com/dists/stable/InRelease"]).output().unwrap().stdout;
    let t = g.says(&fs::read(format!("{}/system/certs/brave/keys.gpg", axiom_host::ROOT)).unwrap(), &list).expect("none of Brave's keys signed it");
    has(&t, &["Origin: Brave Software\n", " main/binary-amd64/Packages.gz\n"]);
}
