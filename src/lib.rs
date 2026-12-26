//! The workshop around AXIOM: packing its disk and opening it in a virtual computer.
pub mod image;
pub mod symbol;
use std::{io, path::{Path, PathBuf}, process::Command};

/// Finished system parts, laid out as they appear on the disk.
pub const SYSTEM: &str = env!("AXIOM_SYSTEM");
pub const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// Builds a disk with the system, the `programs` folder and any extra files or folders.
/// `programs/outside` holds programs for the tests; the test that wants them adds them itself.
pub fn make_disk(to: &Path, extra: &[(&str, &Path)]) -> io::Result<()> {
    let mut files = image::Files::new();
    image::add_tree(&mut files, Path::new(SYSTEM), "")?;
    image::add_tree(&mut files, &Path::new(ROOT).join("programs"), "/programs")?;
    files.retain(|at, _| !at.starts_with("/programs/outside/"));
    for (at, from) in extra {
        if from.is_dir() { image::add_folder(&mut files, from, at)?; }
        else { files.insert(at.to_string(), std::fs::read(from).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", from.display())))?); }
    }
    image::add_libraries(&mut files);
    std::fs::write(to, image::build(&files)?)
}

fn firmware() -> io::Result<PathBuf> {
    ["/usr/share/ovmf/OVMF.fd", "/usr/share/OVMF/OVMF.fd", "/usr/share/qemu/OVMF.fd", "/usr/share/edk2-ovmf/x64/OVMF.4m.fd", "/usr/share/edk2/x64/OVMF.4m.fd", "/usr/share/edk2/ovmf/OVMF.fd"]
        .iter().map(PathBuf::from).find(|p| p.exists())
        .ok_or_else(|| io::Error::other("The virtual computer's start-up firmware (package 'ovmf') isn't installed."))
}

/// A virtual computer with AXIOM's disk in it, ready to start.
pub fn computer(disk: &Path) -> io::Result<Command> { computer_with(disk, None) }
/// The same with a second disk, which keeps what AXIOM writes to it. The start-up disk never does.
pub fn computer_with(disk: &Path, data: Option<&Path>) -> io::Result<Command> {
    let mut c = Command::new("qemu-system-x86_64");
    c.args(["-name", "AXIOM OS", "-machine", "q35", "-m", "1024", "-vga", "std", "-net", "none", "-bios"]).arg(firmware()?);
    // Use the processor directly when allowed; otherwise fall back to (slower) emulation.
    if std::fs::OpenOptions::new().read(true).write(true).open("/dev/kvm").is_ok() { c.args(["-accel", "kvm", "-cpu", "host"]); } else { c.args(["-accel", "tcg", "-cpu", "max"]); }
    c.arg("-drive").arg(format!("if=virtio,format=raw,snapshot=on,file={}", plain(disk)));
    if let Some(d) = data { c.arg("-drive").arg(format!("if=virtio,format=raw,file={}", plain(d))); }
    Ok(c)
}
/// QEMU splits its options at commas; two in a row mean one that belongs to the name.
pub fn plain(p: &Path) -> String { p.display().to_string().replace(',', ",,") }

/// The same computer without a window: it runs one script and turns itself off.
/// The caller says where the serial line, which carries everything printed, goes.
pub fn scripted(disk: &Path, script: &Path) -> io::Result<Command> {
    let mut c = computer(disk)?;
    c.args(["-display", "none", "-monitor", "none", "-no-reboot", "-fw_cfg"]).arg(format!("name=opt/axiom/script,file={}", plain(script)));
    Ok(c)
}
