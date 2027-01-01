//! Signatures as Brave makes them for its list of packages (46), by GnuPG, which shares no code with what AXIOM uses. Each run makes its own keys: no secret one is ever kept.
use super::{skip, temp};
use std::{fs, path::PathBuf, process::Command};

/// Somebody with keys of their own. GnuPG keeps a program running for each folder, which has to end with it.
pub struct Signer(pub PathBuf);
impl Drop for Signer { fn drop(&mut self) { let _ = Command::new("gpgconf").arg("--homedir").arg(&self.0).args(["--kill", "all"]).output(); let _ = fs::remove_dir_all(&self.0); } }
impl Signer {
    pub fn new(name: &str) -> Option<Signer> {
        if Command::new("gpg").arg("--version").output().is_err() { skip("GnuPG is missing"); return None; }
        let at = temp(name);
        fs::create_dir(&at).unwrap();
        fs::set_permissions(&at, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
        Some(Signer(at))
    }
    pub fn at(&self, f: &str) -> PathBuf { self.0.join(f) }
    pub fn gpg(&self, more: &[&str]) -> Vec<u8> {
        let o = Command::new("gpg").arg("--homedir").arg(&self.0).args(["--batch", "--yes", "--quiet", "--pinentry-mode", "loopback", "--passphrase", ""]).args(more).output().unwrap();
        assert!(o.status.success(), "gpg {more:?}: {}", String::from_utf8_lossy(&o.stderr));
        o.stdout
    }
    pub fn key(&self, who: &str, kind: &str) -> Vec<u8> { self.gpg(&["--quick-generate-key", who, kind, "sign", "never"]); self.gpg(&["--export", who]) }
    pub fn sign(&self, who: &str, text: &str, more: &[&str]) -> String {
        fs::write(self.at("text"), text).unwrap();
        String::from_utf8(self.gpg(&[&["--local-user", who][..], more, &["--clear-sign", "--output", "-", self.at("text").to_str().unwrap()]].concat())).unwrap()
    }
}
