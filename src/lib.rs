//! The workshop around AXIOM: packing its disk and opening it in a virtual computer.
extern crate alloc;
pub mod apps;
pub mod image;
pub mod iso;
/// How a save disk is laid out: the kernel's own file.
#[path = "../system/kernel/src/save/format.rs"]
pub mod save;
#[path = "../system/kernel/src/settings/text.rs"]
pub mod settings;
/// What is said on the line of a driven AXIOM: the kernel's own file.
#[path = "../system/kernel/src/driven/words.rs"]
pub mod words;
pub mod line;
pub mod symbol;
use std::{io, path::{Path, PathBuf}, process::Command};

/// Finished system parts, laid out as they appear on the disk.
pub const SYSTEM: &str = env!("AXIOM_SYSTEM");
/// The program `tests/axiom.rs` runs both here and inside AXIOM to compare how they wait.
pub const WAITS: &str = env!("AXIOM_WAITS");
/// The same for what file calls do.
pub const FILES: &str = env!("AXIOM_FILES");
/// The same for how they talk to each other.
pub const LOCALS: &str = env!("AXIOM_LOCALS");
/// The same for one program that is the terminal of another.
pub const TERMS: &str = env!("AXIOM_TERMS");
pub const JOBS: &str = env!("AXIOM_JOBS");
/// The same for what they ask for themselves.
pub const ASKS: &str = env!("AXIOM_ASKS");
/// The same for memory with seals, numbers opened again and the list of threads.
pub const SEALS: &str = env!("AXIOM_SEALS");
/// The same for a program's filter over its own calls.
pub const FILTERS: &str = env!("AXIOM_FILTERS");
pub const ROOMS: &str = env!("AXIOM_ROOMS");
pub const LIMITS: &str = env!("AXIOM_LIMITS");
pub const RINGS: &str = env!("AXIOM_RINGS");
pub const PAGES: &str = env!("AXIOM_PAGES");
/// The same for how they talk over the Internet.
pub const NETS: &str = env!("AXIOM_NETS");
/// The program that behaves badly on purpose, for the tests of the desktop.
pub const STUCK: &str = env!("AXIOM_STUCK");
/// A service that behaves well or badly on purpose, for the tests of services.
pub const SERVES: &str = env!("AXIOM_SERVES");
/// The program that checks AXIOM's cryptography against published examples.
pub const KNOWS: &str = env!("AXIOM_KNOWS");
pub const UNPACK: &str = env!("AXIOM_UNPACK");
/// A small X11 program, for the tests of windows of Linux programs.
pub const HELLO_X: &str = env!("AXIOM_HELLO_X");
/// The app that `docs/EXTENDING.md` shows.
pub const TO_DO: &str = env!("AXIOM_TO_DO");
/// The program that fetches Brave. It goes on a disk only together with the libraries that Brave needs.
pub const GET_BRAVE: &str = env!("AXIOM_GET_BRAVE");
/// AXIOM's letters of one width, which its X11 server draws with.
pub const MONO: &str = env!("AXIOM_MONO");
/// The Windows program that uses sockets, for the tests.
pub const SOCKETS: &str = env!("AXIOM_SOCKETS");
/// The 32-bit Linux programs, for the tests: one that behaves, and one that doesn't.
pub const HELLO32: &str = env!("AXIOM_HELLO32");
pub const ATTACK32: &str = env!("AXIOM_ATTACK32");
/// The Windows program that writes in several alphabets, for the tests.
pub const LETTERS: &str = env!("AXIOM_LETTERS");
/// The DOS program that uses the speaker, for the tests.
pub const TONES: &str = env!("AXIOM_TONES");
pub const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// Builds a disk with the system, the `programs` folder and any extra files or folders.
/// `programs/outside` holds programs for the tests; the test that wants them adds them itself.
pub fn make_disk(to: &Path, extra: &[(&str, &Path)]) -> io::Result<()> { make_disk_with(to, extra, image::Files::new(), image::Files::new()) }
/// The same with files that are in memory already, such as those of `apps`.
pub fn make_disk_with(to: &Path, extra: &[(&str, &Path)], more: image::Files, browser: image::Files) -> io::Result<()> { std::fs::write(to, image::build(&gather(extra, more, browser)?)?) }
/// The same as a disc. `about` says what is on it: on the disc, and in AXIOM's `/axiom/build.txt`.
pub fn make_iso(to: &Path, extra: &[(&str, &Path)], about: &str) -> io::Result<()> { make_iso_with(to, extra, about, image::Files::new(), image::Files::new()) }
/// The same with files that are in memory already.
pub fn make_iso_with(to: &Path, extra: &[(&str, &Path)], about: &str, more: image::Files, browser: image::Files) -> io::Result<()> {
    let mut files = gather(extra, more, browser)?;
    files.insert("/axiom/build.txt".into(), about.into());
    std::fs::write(to, iso::build(&files, about)?)
}
/// The program that fetches Brave, with what Brave needs: the third part of a disk. Otherwise why this computer can't give it. `public` is for a disc that may be passed on, so it also brings the licences.
pub fn browser(public: bool) -> Result<image::Files, String> {
    let mut files = image::browser_libraries().map_err(|l| format!("this computer lacks {}", l.join(", ")))?;
    if public { let of = image::packages(&files).map_err(|e| e.to_string())?; image::add_licences(&mut files, &of).map_err(|e| e.to_string())?; }
    let certs = Path::new(ROOT).join("system/certs/brave");
    for (at, from) in [("/axiom/get-brave", PathBuf::from(GET_BRAVE)), ("/axiom/brave.keys", certs.join("keys.gpg")), ("/axiom/brave.address", certs.join("address"))] {
        files.insert(at.into(), std::fs::read(&from).map_err(|e| format!("{}: {e}", from.display()))?);
    }
    Ok(files)
}
fn gather(extra: &[(&str, &Path)], mut files: image::Files, browser: image::Files) -> io::Result<image::Files> {
    image::add_tree(&mut files, Path::new(SYSTEM), "")?;
    image::add_tree(&mut files, &Path::new(ROOT).join("programs"), "/programs")?;
    files.retain(|at, _| !at.starts_with("/programs/outside/"));
    for (at, from) in extra {
        if from.is_dir() { image::add_folder(&mut files, from, at)?; }
        else { files.insert(at.to_string(), std::fs::read(from).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", from.display())))?); }
    }
    image::add_zones(&mut files)?;
    image::add_libraries(&mut files);
    // Last, so that whatever another program brought along stays as that one needs it.
    for (at, b) in browser { files.entry(at).or_insert(b); }
    image::tells_nothing(&files)?;
    Ok(files)
}

/// The time zone this computer's clock follows. Only a window is told, never a disk.
pub fn zone() -> Option<String> {
    let linked = std::fs::read_link("/etc/localtime").ok().and_then(|p| Some(p.to_str()?.rsplit_once("zoneinfo/")?.1.to_string()));
    linked.or_else(|| std::fs::read_to_string("/etc/timezone").ok().map(|t| t.trim().to_string())).filter(|z| settings::named(z))
}

fn firmware() -> io::Result<PathBuf> {
    ["/usr/share/ovmf/OVMF.fd", "/usr/share/OVMF/OVMF.fd", "/usr/share/qemu/OVMF.fd", "/usr/share/edk2-ovmf/x64/OVMF.4m.fd", "/usr/share/edk2/x64/OVMF.4m.fd", "/usr/share/edk2/ovmf/OVMF.fd"]
        .iter().map(PathBuf::from).find(|p| p.exists())
        .ok_or_else(|| io::Error::other("The virtual computer's start-up firmware (package 'ovmf') isn't installed."))
}

/// What a virtual computer's network card leads to. `Closed` answers and gives an address but lets nothing
/// through, neither to this computer nor beyond, so programs under test can't reach the Internet.
#[derive(Clone, Copy, PartialEq)]
pub enum Net { None, Closed, Open }
/// Whether QEMU was built with its own network. It refuses to start when asked for one it doesn't have.
pub fn has_network() -> bool {
    static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HAS.get_or_init(|| Command::new("qemu-system-x86_64").args(["-netdev", "help"]).output().is_ok_and(|o| [o.stdout, o.stderr].iter().any(|t| String::from_utf8_lossy(t).lines().any(|l| l.trim() == "user"))))
}

/// Whether QEMU has the sound card that AXIOM knows.
pub fn has_sound() -> bool {
    static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HAS.get_or_init(|| Command::new("qemu-system-x86_64").args(["-device", "help"]).output().is_ok_and(|o| [o.stdout, o.stderr].iter().any(|t| String::from_utf8_lossy(t).contains("\"virtio-sound-pci\""))))
}
/// What to tell QEMU for a sound card. `to` is one of its ways to be heard, with what that needs. Two streams, its own choice, would open this computer's microphone.
pub fn sound(to: &str) -> [String; 4] { ["-audiodev".into(), format!("{to},id=a0"), "-device".into(), "virtio-sound-pci,audiodev=a0,streams=1".into()] }

/// How QEMU can be heard on this computer, for `sound`. It lists what it was built with, and ends at once when a sound server it was told to use isn't there: so each is tried.
pub fn speaker() -> Option<&'static str> {
    let o = Command::new("qemu-system-x86_64").args(["-audiodev", "help"]).output().ok()?;
    let listed = [o.stdout, o.stderr].iter().map(|t| String::from_utf8_lossy(t).into_owned()).collect::<Vec<_>>().join("\n");
    ["pipewire", "pa", "alsa", "sdl"].into_iter().filter(|w| listed.lines().any(|l| l.trim() == *w)).find(|w| starts_with(w))
}
/// Whether a virtual computer with such a sound card starts. It is turned off before it does anything.
pub fn starts_with(way: &str) -> bool {
    let Ok(mut c) = Command::new("qemu-system-x86_64").args(["-machine", "q35", "-m", "16", "-nodefaults", "-display", "none", "-S", "-monitor", "stdio"]).args(sound(way))
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() else { return false };
    if let Some(mut i) = c.stdin.take() { let _ = io::Write::write_all(&mut i, b"quit\n"); }
    // One that hangs would keep AXIOM from starting as well.
    for _ in 0..150 { if let Ok(Some(s)) = c.try_wait() { return s.success(); } std::thread::sleep(std::time::Duration::from_millis(20)); }
    let _ = c.kill();
    let _ = c.wait();
    false
}

/// A virtual computer with AXIOM's disk in it, ready to start.
pub fn computer(disk: &Path) -> io::Result<Command> { computer_with(disk, None) }
/// The same with a second disk, which keeps what AXIOM writes to it. The start-up disk never does.
/// A start-up disk whose name ends in `.iso` goes in as a CD.
pub fn computer_with(disk: &Path, data: Option<&Path>) -> io::Result<Command> { computer_on(Net::Closed, disk, data) }
pub fn computer_on(net: Net, disk: &Path, data: Option<&Path>) -> io::Result<Command> {
    let mut c = Command::new("qemu-system-x86_64");
    let disc = disk.extension().is_some_and(|e| e.eq_ignore_ascii_case("iso"));
    // A disc is read whole at the start, whether it is a CD or a stick. Brave takes half a gigabyte of that, and its pages need more than is left of 1 GB (46 has the numbers).
    let memory = if disc && std::fs::metadata(disk)?.len() > 200 << 20 { "2048" } else { "1024" };
    c.args(["-name", "AXIOM OS", "-machine", "q35", "-m", memory, "-vga", "std", "-bios"]).arg(firmware()?);
    // No start-up program for the card: AXIOM never starts from the network.
    if net == Net::None || !has_network() { c.args(["-net", "none"]); }
    else { c.args(["-netdev", if net == Net::Open { "user,id=n0" } else { "user,id=n0,restrict=on" }, "-device", "virtio-net-pci,netdev=n0,romfile="]); }
    // Use the processor directly when allowed; otherwise fall back to (slower) emulation.
    if std::fs::OpenOptions::new().read(true).write(true).open("/dev/kvm").is_ok() { c.args(["-accel", "kvm", "-cpu", "host"]); } else { c.args(["-accel", "tcg", "-cpu", "max"]); }
    // Random numbers from this computer. AXIOM has others, but would take seconds to have enough of them.
    c.args(["-device", DEVICE]);
    let how = if disc { "media=cdrom,readonly=on" } else { "if=virtio,snapshot=on" };
    c.arg("-drive").arg(format!("{how},format=raw,file={}", plain(disk)));
    if std::env::var_os("AXIOM_READ_ALL").is_some() { c.args(["-fw_cfg", "name=opt/axiom/readall,string=1"]); }
    // Without `werror` a full disk on this computer would freeze AXIOM instead of telling it.
    if let Some(d) = data { c.arg("-drive").arg(format!("if=virtio,format=raw,werror=report,file={}", plain(d))); }
    Ok(c)
}
const DEVICE: &str = "virtio-rng-pci";
/// Sources of random numbers that a virtual computer lacks, for the tests.
#[derive(Clone, Copy, PartialEq)]
pub enum Less { /** no device */ Device, /** nor any from the processor */ Both, /** a device that never answers, and none from the processor */ Silent }
/// The same computer with less to make random numbers from. What QEMU was once told to add can't be taken away by telling it more.
pub fn with_less(c: &Command, less: Less) -> Command {
    let mut n = Command::new(c.get_program());
    let mut args: Vec<String> = c.get_args().map(|a| a.to_str().unwrap().into()).collect();
    let at = args.iter().position(|a| a == DEVICE).unwrap();
    if less == Less::Silent { args.splice(at - 1..=at, ["-chardev", "null,id=nobody", "-object", "rng-egd,id=silent,chardev=nobody", "-device", "virtio-rng-pci,rng=silent"].map(String::from)); }
    else { args.drain(at - 1..=at); }
    if less != Less::Device { let cpu = args.iter().position(|a| a == "-cpu").unwrap() + 1; args[cpu] += ",-rdrand,-rdseed"; }
    n.args(args);
    n
}
/// Makes a new save disk with room for `bytes`. It takes up almost nothing until it is used. Only
/// its owner can read it, and it gets its name when it is complete.
pub fn new_save(path: &Path, bytes: u64) -> io::Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let start = save::fresh(bytes / save::SECTOR as u64).ok_or_else(|| io::Error::other("a save disk needs more room than that"))?;
    let mut part = path.as_os_str().to_owned();
    part.push(format!(".{}.new", std::process::id()));
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&part)?;
    let done = f.write_all(&start).and_then(|_| f.set_len(bytes / 512 * 512)).and_then(|_| f.sync_all())
        // Unlike a rename, a link never takes the place of a file that appeared in the meantime. Some
        // file systems have no links.
        .and_then(|_| std::fs::hard_link(&part, path).or_else(|e| if path.exists() { Err(e) } else { std::fs::rename(&part, path) }));
    let _ = std::fs::remove_file(&part);
    done
}
/// Whether a file is a save disk that AXIOM can use.
pub fn is_save(path: &Path) -> io::Result<bool> {
    let mut b = Vec::new();
    io::Read::read_to_end(&mut io::Read::take(std::fs::File::open(path)?, 2 * save::SECTOR as u64), &mut b)?;
    Ok(save::Header::newest(&b).is_some())
}
/// QEMU splits its options at commas; two in a row mean one that belongs to the name.
pub fn plain(p: &Path) -> String { p.display().to_string().replace(',', ",,") }

/// The same computer without a window: it runs one script and turns itself off.
/// The caller says where the serial line, which carries everything printed, goes.
pub fn scripted(disk: &Path, script: &Path, data: Option<&Path>) -> io::Result<Command> { scripted_on(Net::Closed, disk, script, data) }
pub fn scripted_on(net: Net, disk: &Path, script: &Path, data: Option<&Path>) -> io::Result<Command> {
    let mut c = computer_on(net, disk, data)?;
    c.args(["-display", "none", "-monitor", "none", "-no-reboot", "-fw_cfg"]).arg(format!("name=opt/axiom/script,file={}", plain(script)));
    Ok(c)
}
