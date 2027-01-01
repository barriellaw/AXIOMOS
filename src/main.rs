//! `cargo run` packs AXIOM's disk and opens it in a window. `HELP` lists what else it can do.
use axiom_host::Net;
use std::{io::{self, Read, Write}, path::{Path, PathBuf}, process::{Command, Stdio}};

const HELP: &str = "\
cargo run                      open AXIOM in a window; its files are kept in axiom-data.img
cargo run -- FLAGS
  --log            show the kernel's messages in this terminal
  --log FILE       write the kernel's messages to a file. Without --log, those of the last
                   window are in target/axiom-last.log
  --script FILE    run a script inside AXIOM without a window, and exit with its code;
                   it keeps no files unless --data is given too
  --data FILE      keep AXIOM's files in this file instead; it is made if it isn't there
  --new-data FILE  only make a new, empty file for --data
  --no-data        keep nothing: new and changed files are lost when AXIOM is turned off
  --no-net         start without a network. With one, programs in AXIOM can reach the
                   Internet, your home network, and services on this computer itself
  --add PATH       also put this file or folder in AXIOM's /programs; may repeat
  --apps           also put the apps on the disk, or the disc, that apps/ has recipes for,
                   such as the ArtCraft launcher
  --where ADDRESS  name the kernel function at an address, and start nothing
  --disk FILE      only write the disk image
  --iso FILE       only write AXIOM as a disc (an ISO file)
  --about FILE     with --iso: a text about the disc, put on it as BUILD.TXT
  --packages       only list the packages that the libraries on such a disc come from
  --cd FILE        start AXIOM from this disc, not from the code here";

#[derive(Default)]
struct Want { log: Option<Option<PathBuf>>, script: Option<PathBuf>, add: Vec<PathBuf>, disk: Option<PathBuf>, iso: Option<PathBuf>, apps: bool, about: Option<PathBuf>, cd: Option<PathBuf>, data: Option<PathBuf>, new_data: Option<PathBuf>, no_data: bool, no_net: bool, packages: bool, place: Option<u64> }
fn read(args: Vec<String>) -> Result<Want, String> {
    let (mut w, mut it) = (Want::default(), args.into_iter().peekable());
    while let Some(a) = it.next() {
        let next = it.next_if(|n| !n.starts_with("--"));
        let must = |n: Option<String>, what: &str| n.map(PathBuf::from).ok_or(format!("{a} needs {what} after it."));
        match a.as_str() {
            "--log" => w.log = Some(next.map(PathBuf::from)),
            "--script" => w.script = Some(must(next, "a file")?),
            "--data" => w.data = Some(must(next, "a file")?),
            "--new-data" => w.new_data = Some(must(next, "a file")?),
            "--no-data" => w.no_data = true,
            "--no-net" => w.no_net = true,
            "--apps" => w.apps = true,
            "--packages" => w.packages = true,
            "--add" => w.add.push(must(next, "a file or folder")?),
            "--where" => w.place = Some(next.and_then(|n| u64::from_str_radix(n.trim_start_matches("0x"), 16).ok()).ok_or("--where needs an address such as 0xffffffff80012a40 after it.")?),
            "--disk" => w.disk = Some(must(next, "a file")?),
            "--iso" => w.iso = Some(must(next, "a file")?),
            "--about" => w.about = Some(must(next, "a file")?),
            "--cd" => w.cd = Some(must(next, "an ISO file")?),
            _ => return Err(format!("There's no flag called {a}.")),
        }
    }
    if w.script.is_some() && w.log.is_some() { return Err("--script already shows the kernel's messages, so --log can't be added to it.".into()); }
    if w.disk.is_some() && (w.script.is_some() || w.log.is_some()) { return Err("--disk only writes the disk image; it can't be used with --script or --log.".into()); }
    if w.data.is_some() && w.no_data { return Err("--data and --no-data ask for opposite things.".into()); }
    if w.disk.is_some() && (w.data.is_some() || w.no_data) { return Err("--disk only writes the disk image; it can't be used with --data or --no-data.".into()); }
    if w.iso.is_some() && (w.disk.is_some() || w.cd.is_some() || w.script.is_some() || w.log.is_some() || w.data.is_some() || w.no_data) { return Err("--iso only writes a disc; of the other flags, only --about, --add and --apps go with it.".into()); }
    if w.no_net && (w.disk.is_some() || w.iso.is_some()) { return Err("--no-net is about starting AXIOM; it can't be used with --disk or --iso.".into()); }
    if w.about.is_some() && w.iso.is_none() { return Err("--about describes a disc, so it needs --iso too.".into()); }
    if w.cd.is_some() && (w.disk.is_some() || !w.add.is_empty() || w.apps) { return Err("--cd starts a finished disc; --disk, --add and --apps can't be used with it.".into()); }
    if w.cd.as_ref().is_some_and(|c| !c.extension().is_some_and(|e| e.eq_ignore_ascii_case("iso"))) { return Err("--cd needs a file whose name ends in .iso.".into()); }
    Ok(w)
}

fn main() {
    let w = read(std::env::args().skip(1).collect()).unwrap_or_else(|e| { eprintln!("{e}\n\n{HELP}"); std::process::exit(2) });
    match run(w) { Ok(code) => std::process::exit(code), Err(e) => { eprintln!("AXIOM couldn't be opened: {e}"); std::process::exit(1) } }
}
fn run(w: Want) -> io::Result<i32> {
    if let Some(a) = w.place {
        let name = axiom_host::symbol::symbol(a);
        println!("{}", name.as_deref().unwrap_or("That address isn't in the kernel's instructions."));
        return Ok(if name.is_some() { 0 } else { 1 });
    }
    if let Some(p) = &w.new_data { axiom_host::new_save(p, ROOM).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", p.display())))?; return Ok(0); }
    if w.packages {
        let files = axiom_host::image::browser_libraries().map_err(|l| io::Error::other(format!("this computer lacks {}", l.join(", "))))?;
        for p in axiom_host::image::packages(&files)? { println!("{} {} {} {}", p.name, p.version, p.source, p.source_version); }
        return Ok(0);
    }
    let mut add = Vec::new();
    for p in &w.add {
        let p = p.canonicalize().map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", p.display())))?;
        let name = p.file_name().ok_or_else(|| io::Error::other(format!("{} has no name to use in AXIOM", p.display())))?;
        add.push((format!("/programs/{}", name.to_string_lossy()), p.clone()));
    }
    if let Some(s) = &w.script { std::fs::File::open(s).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", s.display())))?; }
    if let Some(to) = &w.iso {
        let apps = if w.apps { not_public(to)?; apps()? } else { Apps::default() };
        let mut about = match &w.about { Some(f) => std::fs::read_to_string(f).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", f.display())))?, None => "AXIOM OS\n".into() };
        if w.apps { about = format!("{}\n\nWith it: {}\n\nThis disc needs a computer with 2 GB of memory. All of it is read at the start, which takes a while.\n", about.trim_end(), apps.names.join(", ")); }
        axiom_host::make_iso_with(to, &add.iter().map(|(at, p)| (at.as_str(), p.as_path())).collect::<Vec<_>>(), &about, apps.files, browser(true))?;
        print!("{}", apps.said);
        println!("Wrote {}, {} MB", to.display(), std::fs::metadata(to)?.len() / 1_000_000);
        return Ok(0);
    }
    if let Some(cd) = &w.cd {
        std::fs::File::open(cd).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", cd.display())))?;
        return start(&w, cd, keep(&w)?);
    }
    // The disk may hold private files, so it goes in a new folder only this person can open.
    let own = std::env::temp_dir().join(format!("axiom-os-{}-{}", std::process::id(), std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_nanos())));
    if w.disk.is_none() { std::os::unix::fs::DirBuilderExt::mode(&mut std::fs::DirBuilder::new(), 0o700).create(&own)?; }
    let done = open(&w, &w.disk.clone().unwrap_or(own.join("axiom.img")), &add);
    if w.disk.is_none() { let _ = std::fs::remove_dir_all(&own); }
    done
}
fn open(w: &Want, disk: &Path, add: &[(String, PathBuf)]) -> io::Result<i32> {
    // First what can fail for good: an app that is missing leaves nothing behind.
    if let (true, Some(to)) = (w.apps, &w.disk) { not_public(to)?; }
    let apps = if w.apps { apps()? } else { Apps::default() };
    let data = if w.disk.is_some() { None } else { keep(w)? };
    axiom_host::make_disk_with(disk, &add.iter().map(|(at, p)| (at.as_str(), p.as_path())).collect::<Vec<_>>(), apps.files, if w.script.is_some() { Default::default() } else { browser(false) })?;
    print!("{}", apps.said);
    if w.disk.is_some() {
        println!("Wrote {}", disk.display());
        return Ok(0);
    }
    start(w, disk, data)
}
/// Whatever lies in the folder `builds` beside `save-build.sh` is published with the next push. Goes by where a file would really be, after links and `..`.
fn not_public(to: &Path) -> io::Result<()> {
    let mut at = to.to_path_buf();
    // A link that leads to nothing yet is where the file would be made.
    for _ in 0..40 { let Ok(l) = std::fs::read_link(&at) else { break }; at = at.parent().unwrap_or(Path::new("")).join(l); }
    let folder = match at.parent() { Some(p) if !p.as_os_str().is_empty() => p, _ => Path::new(".") };
    let folder = folder.canonicalize().map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", folder.display())))?;
    if folder.ancestors().any(|d| d.file_name().is_some_and(|n| n == "builds") && d.with_file_name("save-build.sh").exists()) {
        return Err(io::Error::other("The full image can't go into builds/: that folder is public, and the apps on it are other people's. Whether each may be passed on has to be settled first."));
    }
    Ok(())
}
/// What lets people install Brave, or nothing and a sentence. AXIOM works without it.
fn browser(public: bool) -> axiom_host::image::Files {
    axiom_host::browser(public).unwrap_or_else(|why| { eprintln!("Brave can't be installed in this AXIOM: {why}."); Default::default() })
}
#[derive(Default)]
struct Apps { files: axiom_host::image::Files, /** Each with its version */ names: Vec<String>, /** What to say about them once they are on the disk */ said: String }
/// Every app that has a recipe, or none: whoever asked for them shouldn't find out inside AXIOM that one is missing.
fn apps() -> io::Result<Apps> {
    // Tests have a folder of their own.
    let from = std::env::var_os("AXIOM_APPS_FROM").map_or(Path::new(axiom_host::ROOT).join("apps"), PathBuf::from);
    let mut all = Apps::default();
    let names = axiom_host::apps::names(&from).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", from.display())))?;
    if names.is_empty() { return Err(io::Error::other(format!("There is no recipe in {}.", from.display()))); }
    for id in names {
        let (r, files) = axiom_host::apps::find(&from, &id).map_err(|e| match e { axiom_host::apps::Lack::Missing(w) | axiom_host::apps::Lack::Wrong(w) => io::Error::other(w) })?;
        all.said += &format!("{} {} is on the disk. It starts with {}\n", r.name, r.version, r.start);
        if let Some(w) = r.old(axiom_host::apps::today()) { all.said += &format!("{w}\n"); }
        all.names.push(format!("{} {}", r.name, r.version));
        all.files.extend(files);
    }
    Ok(all)
}
/// `data` is held until AXIOM is turned off, so that no other AXIOM uses the same file.
fn start(w: &Want, disk: &Path, data: Option<(PathBuf, std::fs::File)>) -> io::Result<i32> {
    let at = data.as_ref().map(|d| d.0.as_path());
    let net = if w.no_net { Net::None } else { Net::Open };
    if net == Net::Open && !axiom_host::has_network() { eprintln!("This QEMU was built without its own network, so AXIOM starts without one."); }
    match &w.script { Some(s) => script(net, disk, s, at), None => window(net, disk, &w.log, at) }
}
/// Brave takes half a gigabyte, twice that while it is updated, and each half of the file has to hold everything. The file takes up only what is used.
const ROOM: u64 = 2560 << 20;
/// For a start with a window or with kept files, which are all in memory: installing Brave needs this much. With more than 2,816, this kind of computer puts some of it where AXIOM doesn't look.
const MEMORY: [&str; 2] = ["-m", "2560"];
/// The file AXIOM keeps its files in, made first when it isn't there. Holding on to it tells
/// another start of AXIOM that it is in use.
fn keep(w: &Want) -> io::Result<Option<(PathBuf, std::fs::File)>> {
    if w.no_data || w.data.is_none() && w.script.is_some() { return Ok(None); }
    let p = w.data.clone().unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("axiom-data.img"));
    let why = |e: io::Error| io::Error::new(e.kind(), format!("{}, where its files are kept: {e}", p.display()));
    if !p.try_exists().map_err(why)? { axiom_host::new_save(&p, ROOM).map_err(why)?; }
    let f = std::fs::OpenOptions::new().read(true).write(true).open(&p).map_err(why)?;
    match f.try_lock() {
        Err(std::fs::TryLockError::WouldBlock) => return Err(io::Error::other(format!("another AXIOM is using {}, where its files are kept. Turn that one off first, or add --no-data to start this one without keeping files.", p.display()))),
        Err(std::fs::TryLockError::Error(e)) => return Err(why(e)),
        Ok(()) => {}
    }
    if !axiom_host::is_save(&p).map_err(why)? { return Err(io::Error::other(format!("{} wasn't made by AXIOM for keeping files, or it is damaged. It hasn't been changed. Use --data with another file name, or --no-data.", p.display()))); }
    Ok(Some((p, f)))
}
fn absent(e: io::Error) -> io::Error { io::Error::new(e.kind(), format!("the virtual computer (qemu-system-x86_64) didn't start: {e}")) }
fn window(net: Net, disk: &Path, log: &Option<Option<PathBuf>>, data: Option<&Path>) -> io::Result<i32> {
    let mut c: Command = axiom_host::computer_on(net, disk, data)?;
    c.args(MEMORY);
    if !axiom_host::has_sound() { eprintln!("This computer's QEMU has no sound card AXIOM can use, so AXIOM will be silent."); }
    else if let Some(way) = axiom_host::speaker() { c.args(axiom_host::sound(way)); }
    else { eprintln!("QEMU found no way to play sound on this computer, so AXIOM will be silent."); c.args(axiom_host::sound("none")); }
    if let Some(z) = axiom_host::zone() { c.args(["-fw_cfg", &format!("name=opt/axiom/zone,string={z}")]); }
    let last = Path::new(axiom_host::ROOT).join("target/axiom-last.log");
    let to = match log {
        Some(to) => to.as_ref().map_or("stdio".into(), |f| format!("file:{}", axiom_host::plain(f))),
        // An older log must not be taken for this one's.
        None => { std::fs::create_dir_all(last.parent().unwrap())?; let _ = std::fs::remove_file(&last); format!("file:{}", axiom_host::plain(&last)) }
    };
    let done = c.arg("-serial").arg(to).status().map_err(absent)?;
    if log.is_none() {
        // The kernel on a finished disc isn't the one built here, so its addresses would get wrong names.
        let ours = !disk.extension().is_some_and(|e| e.eq_ignore_ascii_case("iso"));
        if let Some(m) = axiom_host::symbol::last_words(&String::from_utf8_lossy(&std::fs::read(&last).unwrap_or_default()), ours) { eprint!("{m}"); }
    }
    if !done.success() { return Err(io::Error::other("the virtual computer stopped with an error")); }
    Ok(0)
}
/// Shows what the script prints as it arrives, leaving out what the firmware says first.
fn script(net: Net, disk: &Path, script: &Path, data: Option<&Path>) -> io::Result<i32> {
    let mut c = axiom_host::scripted_on(net, disk, script, data)?.args(if data.is_some() { &MEMORY[..] } else { &[] }).args(["-serial", "stdio"]).stdout(Stdio::piped()).spawn().map_err(absent)?;
    let (mut from, mut all, mut shown, mut buf) = (c.stdout.take().unwrap(), Vec::new(), None, [0u8; 4096]);
    loop {
        let n = from.read(&mut buf)?;
        if n == 0 { break; }
        all.extend_from_slice(&buf[..n]);
        if shown.is_none() { shown = all.windows(14).position(|w| w == b"Starting AXIOM"); }
        if let Some(at) = &mut shown { let mut o = io::stdout().lock(); o.write_all(&all[*at..])?; o.flush()?; *at = all.len(); }
    }
    c.wait()?;
    let text = String::from_utf8_lossy(&all);
    if shown.is_none() { return Err(io::Error::other(format!("AXIOM didn't start. The virtual computer printed:\n{text}"))); }
    // The kernel's own line is the last one; the script may have printed something like it.
    let code = text.rsplit_once("[axiom] script finished with ").and_then(|(_, n)| n.lines().next()?.trim().parse().ok());
    Ok(code.unwrap_or_else(|| { eprint!("The script didn't finish: AXIOM stopped first.\n{}", axiom_host::symbol::explain(&text)); 1 }))
}
