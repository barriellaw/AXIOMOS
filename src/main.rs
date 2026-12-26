//! `cargo run` packs AXIOM's disk and opens it in a window.
//! `cargo run -- --disk FILE` only writes the disk image.
use std::path::PathBuf;

fn main() {
    if let Err(e) = run() { eprintln!("AXIOM couldn't be opened: {e}"); std::process::exit(1); }
}
fn run() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let only = args.iter().position(|a| a == "--disk").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let disk = only.clone().unwrap_or_else(|| std::env::temp_dir().join(format!("axiom-os-{}.img", std::process::id())));
    axiom_host::make_disk(&disk, &[])?;
    if only.is_some() { println!("Wrote {}", disk.display()); return Ok(()); }
    let done = axiom_host::computer(&disk).and_then(|mut c| c.status().map_err(|e| std::io::Error::new(e.kind(), format!("the virtual computer (qemu-system-x86_64) didn't start: {e}"))));
    let _ = std::fs::remove_file(&disk);
    if !done?.success() { return Err(std::io::Error::other("the virtual computer stopped with an error")); }
    Ok(())
}
