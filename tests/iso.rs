//! Starts AXIOM from a disc instead of a disk and uses it.
mod common;
use common::*;
use std::{fs, path::Path, process::{Command, Stdio}};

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
    let t = from_disc(&iso, "cat /axiom/build.txt\ncat /etc/timezone\n/programs/hello-linux\necho kept by the disc > /note\n", &data);
    has(&t, &["This is the disc of the test.\nUTC\n", "Hello from a Linux program!", "script finished with 0"]);
    let t = from_disc(&iso, "cat /note\n", &data);
    has(&t, &["kept by the disc", "script finished with 0"]);
    for f in [iso, data] { fs::remove_file(f).unwrap(); }
}

/// Runs a script in an AXIOM started from the same file, plugged in as a USB stick.
fn from_stick(iso: &Path, script: &str, data: &Path) -> String {
    let (sc, out) = (temp("stick.sh"), temp("stick.txt"));
    fs::write(&sc, script).unwrap();
    let made = axiom_host::scripted(iso, &sc, Some(data)).unwrap();
    let c = as_stick(&made).arg("-serial").arg(format!("file:{}", out.display())).stdin(Stdio::null()).spawn().unwrap();
    finish(c, "a script from a stick", limit(), &out);
    let t = String::from_utf8_lossy(&fs::read(&out).unwrap()).replace('\r', "");
    for f in [sc, out] { let _ = fs::remove_file(f); }
    t
}

#[test]
fn a_stick_starts() {
    if !ready() { return; }
    let (iso, bare, data) = (temp("stick.iso"), temp("stick-bare.iso"), temp("stick-data.img"));
    axiom_host::make_iso(&iso, &[], "This is the stick of the test.\n").unwrap();
    // Without the CD's descriptions only the partition table can lead to the volume.
    let mut b = fs::read(&iso).unwrap();
    b[16 * 2048..19 * 2048].fill(0);
    fs::write(&bare, b).unwrap();
    axiom_host::new_save(&data, 16 << 20).unwrap();
    let t = from_stick(&bare, "/programs/hello-linux\necho kept by the stick > /note\n", &data);
    has(&t, &["Hello from a Linux program!", "script finished with 0"]);
    let t = from_stick(&iso, "cat /axiom/build.txt\ncat /note\n", &data);
    has(&t, &["This is the stick of the test.", "kept by the stick", "script finished with 0"]);
    // A stick is longer than the file, so the table's second copy isn't at its end.
    fs::File::options().write(true).open(&bare).unwrap().set_len(fs::metadata(&iso).unwrap().len() + (64 << 20)).unwrap();
    let t = from_stick(&bare, "cat /note\n", &data);
    has(&t, &["kept by the stick", "script finished with 0"]);
    for f in [iso, bare, data] { fs::remove_file(f).unwrap(); }
}

/// A disc is read whole at the start. With Brave on it, 1 GB isn't enough for a page then.
#[test]
fn a_large_disc_gets_more_memory() {
    if !ready() { return; }
    for (name, size, memory) in [("large.iso", (200 << 20) + 1, "2048"), ("small.iso", 200 << 20, "1024"), ("large.img", 900 << 20, "1024")] {
        let at = temp(name);
        fs::File::create(&at).unwrap().set_len(size).unwrap();
        let c = axiom_host::computer(&at).unwrap();
        let args: Vec<_> = c.get_args().map(|a| a.to_str().unwrap()).collect();
        assert_eq!(args[args.iter().position(|a| *a == "-m").unwrap() + 1], memory, "{name}");
        fs::remove_file(at).unwrap();
    }
}

/// Another program's opinion of the partition table.
#[test]
fn sfdisk_accepts_the_partition_table() {
    let Some(sfdisk) = ["/usr/sbin/sfdisk", "/sbin/sfdisk", "/usr/bin/sfdisk"].into_iter().find(|p| Path::new(p).exists()) else { return skip("sfdisk") };
    let iso = temp("sfdisk.iso");
    axiom_host::make_iso(&iso, &[], "For sfdisk.\n").unwrap();
    let ask = |what: &str| {
        let o = Command::new(sfdisk).arg(what).arg(&iso).env("LC_ALL", "C").output().unwrap();
        let said = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
        assert!(o.status.success(), "{what}: {said}");
        said
    };
    // It exits 0 and says that all is well even when one copy of the table is damaged.
    let said = ask("--verify");
    assert!(said.contains("No errors detected") && !said.contains("corrupt"), "{said}");
    let said = ask("--dump");
    assert!(said.contains("label: gpt") && said.contains("C12A7328-F81F-11D2-BA4B-00A0C93EC93B"), "{said}");
    fs::remove_file(iso).unwrap();
}
