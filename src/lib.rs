//! The workshop around AXIOM: packing its disk and opening it in a virtual computer.
pub mod image;
use std::{io, path::{Path, PathBuf}, process::Command};

/// Finished system parts, laid out as they appear on the disk.
pub const SYSTEM: &str = env!("AXIOM_SYSTEM");
pub const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// Builds a disk with the system, the `programs` folder and any extra files.
pub fn make_disk(to: &Path, extra: &[(&str, &Path)]) -> io::Result<()> {
    let mut files = image::Files::new();
    image::add_tree(&mut files, Path::new(SYSTEM), "")?;
    image::add_tree(&mut files, &Path::new(ROOT).join("programs"), "/programs")?;
    for (at, from) in extra { files.insert(at.to_string(), std::fs::read(from)?); }
    image::add_libraries(&mut files);
    std::fs::write(to, image::build(&files)?)
}

fn firmware() -> io::Result<PathBuf> {
    ["/usr/share/ovmf/OVMF.fd", "/usr/share/OVMF/OVMF.fd", "/usr/share/qemu/OVMF.fd", "/usr/share/edk2-ovmf/x64/OVMF.4m.fd", "/usr/share/edk2/x64/OVMF.4m.fd", "/usr/share/edk2/ovmf/OVMF.fd"]
        .iter().map(PathBuf::from).find(|p| p.exists())
        .ok_or_else(|| io::Error::other("The virtual computer's start-up firmware (package 'ovmf') isn't installed."))
}

/// A virtual computer with AXIOM's disk in it, ready to start.
pub fn computer(disk: &Path) -> io::Result<Command> {
    let mut c = Command::new("qemu-system-x86_64");
    c.args(["-name", "AXIOM OS", "-machine", "q35", "-m", "1024", "-vga", "std", "-net", "none", "-snapshot", "-bios"]).arg(firmware()?);
    // Use the processor directly when allowed; otherwise fall back to (slower) emulation.
    if std::fs::OpenOptions::new().read(true).write(true).open("/dev/kvm").is_ok() { c.args(["-accel", "kvm", "-cpu", "host"]); } else { c.args(["-accel", "tcg", "-cpu", "max"]); }
    c.arg("-drive").arg(format!("if=virtio,format=raw,file={}", disk.display().to_string().replace(',', ",,")));
    Ok(c)
}
