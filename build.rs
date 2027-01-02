//! Compiles AXIOM's parts (boot loader, kernel, programs) and lays them out as they will
//! appear on the disk. Each part targets a different kind of machine, so each gets its own
//! cargo run and its own target folder; they run side by side.
use std::{collections::BTreeMap, env, fs, path::{Path, PathBuf}, process::Command, thread};
#[path = "system/font/font.rs"]
mod font;

/// One folder with links to the source of every library, for cargo: ours, and those of Rust's own `core`, which most parts build
/// too. Cargo looks for all of them in one place. Nothing is taken from the network.
fn libraries(root: &Path, out: &Path) -> PathBuf {
    let rustc = Command::new(env::var("RUSTC").unwrap()).args(["--print", "sysroot"]).output().unwrap();
    let own = Path::new(String::from_utf8_lossy(&rustc.stdout).trim()).join("lib/rustlib/src/rust/library/vendor");
    if !own.is_dir() { eprintln!("AXIOM needs the source of Rust's own libraries, and it isn't in {}. This gets it: rustup component add rust-src", own.display()); std::process::exit(1); }
    let all = out.join("libraries");
    let _ = fs::remove_dir_all(&all);
    fs::create_dir_all(&all).unwrap();
    for from in [own, root.join("system/crypto/vendor")] {
        for e in fs::read_dir(&from).unwrap_or_else(|e| panic!("{}: {e}", from.display())).flatten() { let _ = std::os::unix::fs::symlink(e.path(), all.join(e.file_name())); }
    }
    all
}
/// The licences of the libraries for cryptography, each text once, with the names of those it is for. Some took parts from others: their folder is named too.
fn licences(vendor: &Path) -> String {
    let mut texts: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for lib in fs::read_dir(vendor).unwrap().flatten() {
        let (mut found, mut folders) = (false, vec![lib.path()]);
        while let Some(d) = folders.pop() {
            for f in fs::read_dir(&d).unwrap().flatten().map(|f| f.path()) {
                let n = f.file_name().unwrap().to_string_lossy().to_uppercase();
                if f.is_dir() { folders.push(f); } else if n.starts_with("LICEN") || n.starts_with("COPYING") {
                    found |= d == lib.path();
                    let names = texts.entry(fs::read_to_string(&f).unwrap().trim().into()).or_default();
                    let name = d.strip_prefix(vendor).unwrap().to_string_lossy().into_owned();
                    if !names.contains(&name) { names.push(name); }
                }
            }
        }
        assert!(found, "{} has no licence text", lib.path().display());
    }
    let mut all: Vec<_> = texts.into_iter().map(|(t, mut n)| { n.sort(); (n.join(", "), t) }).collect();
    all.sort();
    let line = "=".repeat(80);
    all.iter().fold("AXIOM's cryptography uses these libraries by others. This is what they ask to be kept with them.\n".into(), |s, (n, t)| format!("{s}\n{line}\n{n}\n{line}\n\n{t}\n"))
}

fn part(dir: &Path, out: &Path, fonts: &Path, target: &str, flags: &str, std_parts: &str, libraries: &Path) -> Result<PathBuf, String> {
    let name = dir.file_name().unwrap().to_string_lossy().into_owned();
    let target_dir = out.join(format!("target-{name}"));
    let mut c = Command::new(env::var("CARGO").unwrap());
    c.current_dir(dir).args(["build", "--release", "--target", target, "--target-dir"]).arg(&target_dir);
    c.args(["--locked", "--offline", "--config", "source.crates-io.replace-with='axiom'", "--config"]).arg(format!("source.axiom.directory={:?}", libraries.display().to_string()));
    if !std_parts.is_empty() { c.arg(format!("-Zbuild-std={std_parts}")).arg("-Zbuild-std-features=compiler-builtins-mem"); }
    for v in ["CARGO_ENCODED_RUSTFLAGS", "CARGO_TARGET_DIR", "CARGO_BUILD_TARGET", "RUSTC_WORKSPACE_WRAPPER"] { c.env_remove(v); }
    // Programs carry the names of their source files. This keeps the builder's own folders out of
    // them; rustc uses the last match, and RUSTFLAGS can't hold a folder with a space in its name.
    let mut flags = flags.to_string();
    for (dir, name) in [(env::var("HOME").unwrap_or_default(), "/home"), (env::var("CARGO_MANIFEST_DIR").unwrap(), "/axiom-os")] { if dir.len() > 1 && !dir.contains(' ') { flags += &format!(" --remap-path-prefix={dir}={name}"); } }
    c.env("RUSTFLAGS", flags).env("RUSTC_BOOTSTRAP", "1").env("AXIOM_FONTS", fonts).env("CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER", "rust-lld");
    let r = c.output().map_err(|e| format!("{name}: {e}"))?;
    if !r.status.success() { return Err(format!("AXIOM's {name} didn't compile:\n{}", String::from_utf8_lossy(&r.stderr))); }
    Ok(target_dir.join(target).join("release"))
}

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let sys = root.join("system");
    for p in ["system/apps.rs", "system/list.rs", "system/zone.rs", "system/keys.rs", "system/services", "system/crypto/src", "system/crypto/vendor", "system/crypto/nothing", "system/certs", "system/crypto/Cargo.toml", "system/crypto/Cargo.lock", "system/kernel/Cargo.lock", "system/userland/Cargo.lock", "system/kept.rs", "system/loader/src", "system/loader/Cargo.toml", "system/kernel/src", "system/kernel/Cargo.toml", "system/kernel/link.ld", "system/userland/src", "system/userland/Cargo.toml", "system/samples/src", "system/samples/Cargo.toml", "system/samples/build.rs", "system/font", "system/bootinfo.rs", "system/dos/src", "system/dos/Cargo.toml", "system/dos/com.ld", "system/linux32/src", "system/linux32/Cargo.toml", "system/linux32/Cargo.lock", "build.rs"] { println!("cargo:rerun-if-changed={p}"); }
    let fonts = out.join("fonts");
    font::write_all(&fonts).unwrap();
    let libraries = libraries(&root, &out);
    // Frame pointers let a kernel panic say who called whom, and the older way of writing names
    // is the one src/symbol.rs reads.
    // The two last ones keep the libraries for cryptography from the registers that belong to programs.
    let ld = format!("-Crelocation-model=static -Ccode-model=kernel -Cforce-frame-pointers=yes -Zunstable-options -Csymbol-mangling-version=legacy -Clink-arg=-T{} --cfg chacha20_backend=\"soft\" --cfg sha2_backend=\"soft\"", sys.join("kernel/link.ld").display());
    let jobs = [
        ("loader", "x86_64-unknown-uefi", String::new(), "core,alloc,compiler_builtins"),
        ("kernel", "x86_64-unknown-none", ld, "core,alloc,compiler_builtins"),
        ("userland", "x86_64-unknown-linux-gnu", "-Ctarget-feature=+crt-static".into(), ""),
        ("samples", "x86_64-pc-windows-msvc", String::new(), "core,compiler_builtins"),
        ("dos", "x86_64-unknown-none", format!("-Crelocation-model=static -Clink-arg=-T{}", sys.join("dos/com.ld").display()), "core,compiler_builtins"),
        // The compiler's own linker, because this computer's C compiler may have nothing for 32 bits.
        ("linux32", "i686-unknown-linux-gnu", "-Ctarget-feature=+crt-static -Crelocation-model=static -Clinker=rust-lld -Clinker-flavor=ld.lld".into(), "core,compiler_builtins"),
    ];
    let built: Vec<Result<PathBuf, String>> = thread::scope(|s| {
        let h: Vec<_> = jobs.iter().map(|(n, t, f, l)| { let (sys, out, fonts, libs) = (&sys, &out, &fonts, &libraries); s.spawn(move || part(&sys.join(n), out, fonts, t, f, l, libs)) }).collect();
        h.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut dirs = Vec::new();
    for b in built { match b { Ok(d) => dirs.push(d), Err(e) => { eprintln!("{e}"); std::process::exit(1); } } }

    let disk = out.join("system");
    let _ = fs::remove_dir_all(&disk);
    let put = |from: PathBuf, to: &str| { let to = disk.join(to); fs::create_dir_all(to.parent().unwrap()).unwrap(); fs::copy(&from, &to).unwrap_or_else(|e| panic!("{}: {e}", from.display())); };
    put(dirs[0].join("loader.efi"), "EFI/BOOT/BOOTX64.EFI");
    put(dirs[1].join("kernel"), "axiom/kernel.elf");
    for p in ["shell", "winrun", "dosrun", "xserver", "unpack", "services", "fetch", "beep", "clip", "viewer", "as-person", "file-box", "open"] { put(dirs[2].join(p), &format!("axiom/{p}")); }
    for f in fs::read_dir(sys.join("services")).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "service")) { let to = format!("axiom/services.d/{}", f.file_name().unwrap().to_string_lossy()); put(f, &to); }
    put(dirs[2].join("hello-linux"), "programs/hello-linux");
    for p in ["hello-windows", "clicker"] { put(dirs[3].join(format!("{p}.exe")), &format!("programs/{p}.exe")); }
    let mut links = String::new();
    // BusyBox is a well-known bundle of Linux commands. When this computer has it, AXIOM
    // gets an unmodified copy; without it AXIOM's own shell still covers the basics.
    if let Some(b) = ["/usr/bin/busybox", "/bin/busybox"].iter().map(Path::new).find(|p| p.exists()) {
        println!("cargo:rerun-if-changed={}", b.display());
        put(b.to_path_buf(), "bin/busybox");
        if let Ok(o) = Command::new(b).arg("--list").output() { for a in String::from_utf8_lossy(&o.stdout).lines().filter(|a| *a != "busybox") { links += &format!("/bin/{a} /bin/busybox\n"); } }
    }
    links += "/bin/sh /axiom/shell\n/bin/axiom /axiom/shell\n/bin/winrun /axiom/winrun\n/bin/dosrun /axiom/dosrun\n/bin/unpack /axiom/unpack\n/bin/services /axiom/services\n/bin/fetch /axiom/fetch\n/bin/beep /axiom/beep\n/bin/clip /axiom/clip\n/usr/local/bin/zenity /axiom/file-box\n/usr/local/bin/xdg-open /axiom/open\n/usr/local/bin/x-www-browser /axiom/open\n/usr/lib/ssl/certs /etc/ssl/certs\n";
    // Fedora's packages have their libraries there, and the loader from this computer doesn't look there.
    links += "/usr/lib64 /usr/lib\n";
    fs::write(disk.join("axiom/links"), links).unwrap();
    fs::create_dir_all(disk.join("axiom/licences")).unwrap();
    fs::write(disk.join("axiom/licences/crypto.txt"), licences(&sys.join("crypto/vendor"))).unwrap();
    // Whom to trust on the Internet: Mozilla's list, as system/certs keeps it. Never this computer's own, which may have
    // private ones added, because AXIOM's disk gets shared. AXIOM's own programs do without those Mozilla limits.
    let certs = sys.join("certs");
    let limited = fs::read_to_string(certs.join("limited")).unwrap();
    let mut roots: Vec<_> = fs::read_dir(certs.join("mozilla")).unwrap().flatten().map(|e| (e.file_name().into_string().unwrap(), fs::read(e.path()).unwrap())).collect();
    roots.sort();
    assert!(!roots.is_empty(), "system/certs/mozilla is empty: AXIOM would trust nobody on the Internet");
    let put_text = |to: &str, b: Vec<u8>| { let to = disk.join(to); fs::create_dir_all(to.parent().unwrap()).unwrap(); fs::write(to, b).unwrap(); };
    for (name, b) in &roots { put_text(&format!("etc/ssl/certs/{name}"), b.clone()); }
    put_text("etc/ssl/certs/ca-certificates.crt", roots.iter().flat_map(|(_, b)| b.clone()).collect());
    // Most Linux programs ask ALSA for sound. Its standard device is /dev/dsp here, and `plug` converts what they have.
    put_text("etc/asound.conf", b"pcm.!default { type plug slave.pcm \"axiom\" }\npcm.axiom { type oss device /dev/dsp }\n".to_vec());
    put_text("axiom/roots.pem", roots.iter().filter(|(n, _)| !limited.lines().any(|l| l.split(' ').next() == Some(n))).flat_map(|(_, b)| b.clone()).collect());
    put_text("axiom/licences/certificates.txt", ["The list of whom to trust on the Internet comes from the Common CA Database (CCADB), ccadb.org, under this licence.\n\n".into(), fs::read(certs.join("LICENSE")).unwrap()].concat());
    for p in ["hello-dos", "colours"] { put(dirs[4].join(p), &format!("programs/{p}.com")); }
    println!("cargo:rustc-env=AXIOM_SYSTEM={}", disk.display());
    // Only tests need these, so they stay out of AXIOM's menu.
    println!("cargo:rustc-env=AXIOM_WAITS={}", dirs[2].join("waits").display());
    println!("cargo:rustc-env=AXIOM_FILES={}", dirs[2].join("files").display());
    println!("cargo:rustc-env=AXIOM_LOCALS={}", dirs[2].join("locals").display());
    println!("cargo:rustc-env=AXIOM_TERMS={}", dirs[2].join("terms").display());
    println!("cargo:rustc-env=AXIOM_JOBS={}", dirs[2].join("jobs").display());
    println!("cargo:rustc-env=AXIOM_LIMITS={}", dirs[2].join("limits").display());
    println!("cargo:rustc-env=AXIOM_RINGS={}", dirs[2].join("rings").display());
    println!("cargo:rustc-env=AXIOM_PAGES={}", dirs[2].join("pages").display());
    println!("cargo:rustc-env=AXIOM_NETS={}", dirs[2].join("nets").display());
    println!("cargo:rustc-env=AXIOM_STUCK={}", dirs[2].join("stuck").display());
    println!("cargo:rustc-env=AXIOM_SERVES={}", dirs[2].join("serves").display());
    println!("cargo:rustc-env=AXIOM_ASKS={}", dirs[2].join("asks").display());
    println!("cargo:rustc-env=AXIOM_SEALS={}", dirs[2].join("seals").display());
    println!("cargo:rustc-env=AXIOM_FILTERS={}", dirs[2].join("filters").display());
    println!("cargo:rustc-env=AXIOM_ROOMS={}", dirs[2].join("rooms").display());
    println!("cargo:rustc-env=AXIOM_KNOWS={}", dirs[2].join("knows").display());
    println!("cargo:rustc-env=AXIOM_UNPACK={}", dirs[2].join("unpack").display());
    println!("cargo:rustc-env=AXIOM_HELLO_X={}", dirs[2].join("hello-x").display());
    println!("cargo:rustc-env=AXIOM_TO_DO={}", dirs[2].join("to-do").display());
    println!("cargo:rustc-env=AXIOM_GET_BRAVE={}", dirs[2].join("get-brave").display());
    println!("cargo:rustc-env=AXIOM_MONO={}", fonts.join("mono.bin").display());
    println!("cargo:rustc-env=AXIOM_FONTS={}", fonts.display());
    println!("cargo:rustc-env=AXIOM_SOCKETS={}", dirs[3].join("sockets.exe").display());
    println!("cargo:rustc-env=AXIOM_TONES={}", dirs[4].join("tones").display());
    println!("cargo:rustc-env=AXIOM_HELLO32={}", dirs[5].join("hello-linux32").display());
    println!("cargo:rustc-env=AXIOM_ATTACK32={}", dirs[5].join("attack32").display());
    println!("cargo:rustc-env=AXIOM_LETTERS={}", dirs[3].join("letters.exe").display());
}
