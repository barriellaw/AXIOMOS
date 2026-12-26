//! Starts AXIOM from a disc instead of a disk and uses it.
mod common;
use common::*;
use std::{fs, path::Path, process::Stdio};

/// Runs a script in an AXIOM started from the disc.
fn from_disc(iso: &Path, script: &str, data: &Path) -> String {
    let (sc, out) = (temp("iso.sh"), temp("iso.txt"));
    fs::write(&sc, script).unwrap();
    let c = axiom_host::scripted(iso, &sc, Some(data)).unwrap().arg("-serial").arg(format!("file:{}", out.display())).stdin(Stdio::null()).spawn().unwrap();
    finish(c, "a script from a disc", limit(), &out);
    let t = String::from_utf8_lossy(&fs::read(&out).unwrap()).replace('\r', "");
    for f in [sc, out] { let _ = fs::remove_file(f); }
    t
}

#[test]
fn a_disc_starts_describes_itself_and_files_are_kept() {
    if !ready() { return; }
    let (iso, data) = (temp("disc.iso"), temp("disc-data.img"));
    axiom_host::make_iso(&iso, &[], "This is the disc of the test.\n").unwrap();
    axiom_host::new_save(&data, 16 << 20).unwrap();
    let t = from_disc(&iso, "cat /axiom/build.txt\n/programs/hello-linux\necho kept by the disc > /note\n", &data);
    has(&t, &["This is the disc of the test.", "Hello from a Linux program!", "script finished with 0"]);
    let t = from_disc(&iso, "cat /note\n", &data);
    has(&t, &["kept by the disc", "script finished with 0"]);
    for f in [iso, data] { fs::remove_file(f).unwrap(); }
}
