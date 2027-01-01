//! Packs files into a startable disk image: one FAT32 partition, as UEFI firmware expects.
#[path = "../system/list.rs"]
pub mod list;
use std::{collections::{BTreeMap, HashSet}, fs, io, path::{Path, PathBuf}};

/// What goes on the disk: path on the disk to contents.
pub type Files = BTreeMap<String, Vec<u8>>;
pub const SECTOR: usize = 512;
pub const START: usize = 2048; // first sector of the partition
const RESERVED: usize = 32;

enum Tree<'a> { Dir(BTreeMap<String, Tree<'a>>), File(&'a [u8]) }

/// `places` says in which cluster each file begins, 0 for an empty one.
struct Fat { fat: Vec<u32>, data: Vec<u8>, cluster: usize, places: BTreeMap<String, (u32, usize)> }
impl Fat {
    fn store(&mut self, bytes: &[u8]) -> u32 {
        let first = self.fat.len() as u32;
        for (i, c) in bytes.chunks(self.cluster).enumerate() {
            self.data.extend_from_slice(c);
            self.data.resize(self.data.len().next_multiple_of(self.cluster), 0);
            let last = (i + 1) * self.cluster >= bytes.len();
            self.fat.push(if last { 0x0FFF_FFFF } else { first + i as u32 + 1 });
        }
        if bytes.is_empty() { 0 } else { first }
    }
    fn dir(&mut self, d: &BTreeMap<String, Tree>, at: &str, parent: Option<u32>) -> u32 {
        let mut out = Vec::new();
        if parent.is_none() { out.extend(entry(*b"AXIOM      ", 8, 0, 0)); }
        // The directory's own number is only known once it is stored, so `.` and `..`
        // are given placeholders; nothing that reads this disk follows them.
        else { out.extend(entry(*b".          ", 0x10, 0, 0)); out.extend(entry(*b"..         ", 0x10, parent.unwrap(), 0)); }
        for (n, (name, t)) in d.iter().enumerate() {
            let (attr, first, len) = match t { Tree::Dir(d) => (0x10, self.dir(d, &format!("{at}/{name}"), Some(0)), 0), Tree::File(b) => { let first = self.store(b); self.places.insert(format!("{at}/{name}"), (first, b.len())); (0x20, first, b.len()) } };
            // Every file gets a generated short name; the real one is in the long entries.
            // The firmware looks for its two fixed names, so those stay as they are.
            let short = match name.as_str() { "EFI" => *b"EFI        ", "BOOT" => *b"BOOT       ", "BOOTX64.EFI" => *b"BOOTX64 EFI", _ => { let mut s = *b"AX~00000   "; s[3..8].copy_from_slice(format!("{n:05X}").as_bytes()); s } };
            let sum = short.iter().fold(0u8, |s, c| s.rotate_right(1).wrapping_add(*c));
            let mut long: Vec<u16> = name.encode_utf16().collect();
            let parts = long.len().div_ceil(13);
            if long.len() % 13 != 0 { long.push(0); }
            long.resize(parts * 13, 0xFFFF);
            for p in (0..parts).rev() {
                let mut e = [0u8; 32];
                e[0] = p as u8 + 1 | if p + 1 == parts { 0x40 } else { 0 };
                (e[11], e[13]) = (0x0F, sum);
                for (i, c) in long[p * 13..(p + 1) * 13].iter().enumerate() {
                    let o = if i < 5 { 1 + i * 2 } else if i < 11 { 14 + (i - 5) * 2 } else { 28 + (i - 11) * 2 };
                    e[o..o + 2].copy_from_slice(&c.to_le_bytes());
                }
                out.extend(e);
            }
            out.extend(entry(short, attr, first, len as u32));
        }
        self.store(&out)
    }
}
fn entry(name: [u8; 11], attr: u8, first: u32, len: u32) -> [u8; 32] {
    let mut e = [0u8; 32];
    e[..11].copy_from_slice(&name);
    e[11] = attr;
    e[20..22].copy_from_slice(&((first >> 16) as u16).to_le_bytes());
    e[24..26].copy_from_slice(&0x5C21u16.to_le_bytes());
    e[26..28].copy_from_slice(&(first as u16).to_le_bytes());
    e[28..32].copy_from_slice(&len.to_le_bytes());
    e
}

/// The loader leaves these out too.
fn listed(p: &str) -> bool { !p.split('/').find(|p| !p.is_empty()).is_some_and(|p| p.eq_ignore_ascii_case("EFI") || p == "NvVars") }
/// A disk to start from, with a list of its files, so that they can be read when they are needed.
pub fn build(files: &Files) -> io::Result<Vec<u8>> {
    if let Some(p) = files.keys().find(|p| p.len() > list::LONGEST) { return Err(io::Error::other(format!("{p}: a name with all its folders can't be longer than {} bytes", list::LONGEST))); }
    // Where things lie is known only when everything has its place, so the list gets room first and is written last.
    let room = vec![0; list::size(files.keys().filter(|p| listed(p)).map(|p| &p[..]))];
    if files.contains_key(list::PATH) { return Err(io::Error::other(format!("{} is AXIOM's own list of files", list::PATH))); }
    lay_out(files, Some(&room))
}
/// The same without the list: for a disc, where the kernel can't read files itself.
pub fn build_plain(files: &Files) -> io::Result<Vec<u8>> { lay_out(files, None) }
fn lay_out(files: &Files, room: Option<&[u8]>) -> io::Result<Vec<u8>> {
    let mut root = BTreeMap::new();
    let mut seen = HashSet::new();
    for (path, data) in files.iter().map(|(p, d)| (&p[..], &d[..])).chain(room.map(|r| (list::PATH, r))) {
        // FAT treats A and a as the same name; losing a file silently would be worse than stopping.
        if !seen.insert(path.to_lowercase()) { return Err(io::Error::other(format!("two files differ only in capital letters: {path}"))); }
        if data.len() as u64 >= u32::MAX as u64 { return Err(io::Error::other(format!("{path} is too big (4 GB or more)"))); }
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        let mut d = &mut root;
        for p in &parts[..parts.len() - 1] {
            match d.entry(p.to_string()).or_insert_with(|| Tree::Dir(BTreeMap::new())) { Tree::Dir(n) => d = n, Tree::File(_) => return Err(io::Error::other(format!("{path}: a file is in the way"))) }
        }
        d.insert(parts[parts.len() - 1].to_string(), Tree::File(data));
    }
    let total: usize = files.values().map(|d| d.len() + 4096).sum();
    let per = if total < 200 << 20 { 1 } else { 8 };
    let mut f = Fat { fat: vec![0x0FFF_FFF8, 0x0FFF_FFFF], data: Vec::new(), cluster: per * SECTOR, places: BTreeMap::new() };
    let first = f.dir(&root, "", None);
    // FAT32 needs at least 65525 clusters to be recognised as such.
    let clusters = (f.fat.len() + 1000).max(66_000);
    // Two entries come before the first cluster's.
    let fat_sectors = ((clusters + 2) * 4).div_ceil(SECTOR);
    let sectors = RESERVED + fat_sectors * 2 + clusters * per;
    let mut serial = 0xA210_2026u32;
    if let Some(r) = room {
        let place = |c: u32| if c == 0 { 0 } else { (RESERVED + fat_sectors * 2 + (c as usize - 2) * per) as u64 };
        let mut own = vec![0; r.len()];
        // The same files give the same number, on every computer.
        let mut contents = std::hash::DefaultHasher::new();
        for d in files.values() { std::hash::Hasher::write(&mut contents, d); }
        serial = list::write(&mut own, std::hash::Hasher::finish(&contents), files.keys().filter_map(|p| f.places.get(p).filter(|_| listed(p)).map(|&(c, len)| list::File { path: p, sector: place(c), len: len as u64 })));
        let at = (f.places[list::PATH].0 as usize - 2) * f.cluster;
        f.data[at..at + own.len()].copy_from_slice(&own);
    }
    let mut img = vec![0u8; (START + sectors) * SECTOR];
    // Partition table with one EFI system partition.
    img[446 + 4] = 0xEF;
    img[446 + 8..446 + 12].copy_from_slice(&(START as u32).to_le_bytes());
    img[446 + 12..446 + 16].copy_from_slice(&(sectors as u32).to_le_bytes());
    img[510..512].copy_from_slice(&[0x55, 0xAA]);
    let p = &mut img[START * SECTOR..];
    p[..11].copy_from_slice(b"\xEB\x58\x90AXIOM1.0");
    p[11..13].copy_from_slice(&(SECTOR as u16).to_le_bytes());
    p[13] = per as u8;
    p[14..16].copy_from_slice(&(RESERVED as u16).to_le_bytes());
    (p[16], p[21], p[24], p[26]) = (2, 0xF8, 63, 255);
    p[28..32].copy_from_slice(&(START as u32).to_le_bytes());
    p[32..36].copy_from_slice(&(sectors as u32).to_le_bytes());
    p[36..40].copy_from_slice(&(fat_sectors as u32).to_le_bytes());
    p[44..48].copy_from_slice(&first.to_le_bytes());
    (p[48], p[50], p[64], p[66]) = (1, 6, 0x80, 0x29);
    p[67..71].copy_from_slice(&serial.to_le_bytes());
    p[71..90].copy_from_slice(b"AXIOM      FAT32   ");
    p[510..512].copy_from_slice(&[0x55, 0xAA]);
    let info = &mut p[SECTOR..SECTOR * 2];
    info[..4].copy_from_slice(b"RRaA");
    info[484..488].copy_from_slice(b"rrAa");
    info[488..496].fill(0xFF);
    info[510..512].copy_from_slice(&[0x55, 0xAA]);
    let boot = p[..SECTOR].to_vec();
    p[6 * SECTOR..7 * SECTOR].copy_from_slice(&boot);
    for copy in 0..2 {
        let o = (RESERVED + copy * fat_sectors) * SECTOR;
        for (i, v) in f.fat.iter().enumerate() { p[o + i * 4..o + i * 4 + 4].copy_from_slice(&v.to_le_bytes()); }
    }
    let o = (RESERVED + fat_sectors * 2) * SECTOR;
    p[o..o + f.data.len()].copy_from_slice(&f.data);
    Ok(img)
}

/// Adds every file under `dir` to the disk at `at`.
pub fn add_tree(files: &mut Files, dir: &Path, at: &str) -> io::Result<()> {
    let Ok(list) = fs::read_dir(dir) else { return Ok(()) };
    for e in list {
        let e = e?;
        let name = format!("{at}/{}", e.file_name().to_string_lossy());
        let meta = fs::metadata(e.path());
        if meta.as_ref().is_ok_and(|m| m.is_dir()) { add_tree(files, &e.path(), &name)?; }
        else if meta.is_ok() { files.insert(name, fs::read(e.path())?); }
    }
    Ok(())
}

/// Adds a folder someone named. Links in it are followed only to files in that same folder, so a
/// folder from elsewhere can't bring in other files of this computer. Says which it left out.
pub fn add_folder(files: &mut Files, dir: &Path, at: &str) -> io::Result<()> {
    fn walk(files: &mut Files, root: &Path, dir: &Path, at: &str) -> io::Result<()> {
        for e in fs::read_dir(dir)? {
            let (e, kind) = { let e = e?; let k = e.file_type()?; (e, k) };
            let name = format!("{at}/{}", e.file_name().to_string_lossy());
            if kind.is_dir() { walk(files, root, &e.path(), &name)?; }
            else if kind.is_file() || kind.is_symlink() && e.path().canonicalize().is_ok_and(|p| p.is_file() && p.starts_with(root)) { files.insert(name, fs::read(e.path())?); }
            else { eprintln!("Left out {}: it isn't a file in that folder.", e.path().display()); }
        }
        Ok(())
    }
    walk(files, &dir.canonicalize()?, dir, at)
}

/// What names the driver that lets the processor draw for Vulkan. Mesa calls it the one or the other, also within one Ubuntu.
const DRIVER: [&str; 2] = ["/usr/share/vulkan/icd.d/lvp_icd.json", "/usr/share/vulkan/icd.d/lvp_icd.x86_64.json"];
/// The shared libraries a Linux program asks for, found the way Linux finds them.
fn needed(b: &[u8]) -> Option<(Option<String>, Vec<String>, Vec<String>)> {
    // Every number here is the file's own word, and can be any.
    let u = |o: usize, n: usize| b.get(o..o.checked_add(n)?).map(|s| s.iter().rev().fold(0u64, |v, c| v << 8 | *c as u64));
    if !b.starts_with(b"\x7fELF\x02\x01") || u(18, 2)? != 62 { return None; }
    let (ph, n) = (u(32, 8)? as usize, u(56, 2)? as usize);
    let seg: Vec<[u64; 4]> = (0..n).filter_map(|i| { let p = ph.checked_add(i * 56).filter(|p| *p < b.len())?; Some([u(p, 4)?, u(p + 8, 8)?, u(p + 16, 8)?, u(p + 32, 8)?]) }).collect();
    let file = |va: u64| seg.iter().find(|s| s[0] == 1 && va >= s[2] && va - s[2] < s[3]).and_then(|s| (va - s[2]).checked_add(s[1])).map(|o| o as usize);
    // No name of a file is longer.
    let text = |o: usize| b.get(o..).map(|s| String::from_utf8_lossy(s[..s.len().min(4096)].split(|c| *c == 0).next().unwrap_or(&[])).into_owned());
    let interp = seg.iter().find(|s| s[0] == 3).and_then(|s| text(s[1] as usize));
    let (mut names, mut paths, mut table) = (vec![], vec![], 0);
    if let Some(d) = seg.iter().find(|s| s[0] == 2) {
        let e: Vec<(u64, u64)> = (0..(d[3] / 16).min(4096)).map_while(|i| { let o = d[1].checked_add(i * 16).filter(|o| *o < b.len() as u64)? as usize; Some((u(o, 8)?, u(o + 8, 8)?)) }).take_while(|e| e.0 != 0).collect();
        for (k, v) in &e { if *k == 5 { table = file(*v)?; } }
        for (k, v) in &e { match k { 1 => names.push(text(table.checked_add(*v as usize)?)?), 15 | 29 => paths.extend(text(table.checked_add(*v as usize)?)?.split(':').map(String::from)), _ => {} } }
    }
    Some((interp, names, paths))
}
const ZONES: &str = "/usr/share/zoneinfo";
/// Brings along this computer's files of time zones, those that are links as links. **Never which zone this computer is in:** disks get shared. `localtime` is that in some
/// systems and `posixrules` can be, so they stay here, and so does whatever leads out of the folder. `posix` and `right` repeat the rest.
/// Disks are shared and the ISO is public: none may have the time zone of whoever made it.
pub fn tells_nothing(files: &Files) -> io::Result<()> {
    let links = files.get("/axiom/links").map(|b| String::from_utf8_lossy(b)).unwrap_or_default();
    for n in ["/etc/localtime", "/etc/timezone", "/usr/share/zoneinfo/localtime"] {
        if files.contains_key(n) || links.lines().any(|l| l.split_once(' ').is_some_and(|l| l.0 == n)) { return Err(io::Error::other(format!("{n} would tell everyone where this disk was made"))); }
    }
    Ok(())
}
pub fn add_zones(files: &mut Files) -> io::Result<()> {
    fn walk(files: &mut Files, links: &mut String, at: &str) -> io::Result<()> {
        let Ok(list) = fs::read_dir(at) else { return Ok(()) };
        let mut list: Vec<_> = list.map(|e| Ok(e?.path())).collect::<io::Result<_>>()?;
        list.sort();
        for p in list {
            let Some(name) = p.to_str().filter(|p| !p.contains(char::is_whitespace)) else { continue };
            let last = name.rsplit('/').next().unwrap();
            if matches!(last, "localtime" | "posixrules") || at == ZONES && matches!(last, "posix" | "right") { continue; }
            if let Ok(to) = fs::read_link(&p) {
                let inside = to.is_relative() && p.canonicalize().is_ok_and(|p| p.starts_with(ZONES) && p.is_file() && fs::read(p).is_ok_and(|b| b.starts_with(b"TZif")));
                if inside && let Some(to) = p.canonicalize()?.to_str() { links.push_str(&format!("{name} {to}\n")); }
            } else if p.is_dir() { walk(files, links, name)?; }
            else {
                let Ok(b) = fs::read(&p) else { continue };
                if b.starts_with(b"TZif") || at == ZONES && matches!(last, "zone.tab" | "zone1970.tab" | "iso3166.tab") { files.entry(name.into()).or_insert(b); }
            }
        }
        Ok(())
    }
    let mut links = String::new();
    walk(files, &mut links, ZONES)?;
    files.entry("/axiom/links".into()).or_default().extend(links.into_bytes());
    Ok(())
}
/// Brings along the system libraries the programs on the disk need, copied from this computer.
pub fn add_libraries(files: &mut Files) {
    const PLACES: [&str; 4] = ["/lib/x86_64-linux-gnu", "/usr/lib/x86_64-linux-gnu", "/lib64", "/usr/lib64"];
    // A program decides what it asks for, so only libraries in the usual places are handed out.
    let allowed: Vec<PathBuf> = PLACES.iter().filter_map(|p| Path::new(p).canonicalize().ok()).collect();
    let library = |p: &Path| p.canonicalize().is_ok_and(|p| p.is_file() && allowed.iter().any(|a| p.starts_with(a)));
    // Where a program says something lies is also where it goes on the disk. So the path itself has to be in one of those places, without a way round.
    let plain = |p: &str| PLACES.iter().any(|a| p.strip_prefix(a).is_some_and(|r| r.is_empty() || r.starts_with('/'))) && p.split('/').skip(1).all(|c| !matches!(c, "" | "." | ".."));
    let mut todo: Vec<(String, Vec<u8>)> = files.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    while let Some((at, data)) = todo.pop() {
        let Some((interp, mut names, paths)) = needed(&data) else { continue };
        // ALSA, most programs' way to sound, plays through /dev/dsp with this one: /etc/asound.conf says so. It does nothing without its own settings.
        if at.ends_with("/libasound.so.2") { for at in ["/usr/lib/x86_64-linux-gnu/alsa-lib/libasound_module_pcm_oss.so", "/usr/share/alsa/alsa.conf"] {
            if !files.contains_key(at) && let Ok(b) = fs::read(at) { files.insert(at.into(), b.clone()); todo.push((at.into(), b)); }
        } }
        // Programs made with winit, as most in Rust with a window are, load what they need for it by name, and have it in no list.
        let says = |n: &str| data.windows(n.len()).any(|w| w == n.as_bytes());
        if !at.rsplit('/').next().unwrap().contains(".so") && !names.iter().any(|n| n.starts_with("libxkbcommon")) && says("libxkbcommon-x11.so.0") {
            names.extend(["libX11.so.6", "libX11-xcb.so.1", "libXcursor.so.1", "libXi.so.6", "libxkbcommon.so.0", "libxkbcommon-x11.so.0"].map(String::from));
            // It starts AppImages. Those bring what they need, but leave the library for sound to the system, and stop without it.
            if says(".AppImage") { names.push("libasound.so.2".into()); }
            // The name of Vulkan's library isn't there in one piece, but this one is. It draws through drivers, which files in a folder name.
            // This one lets the processor draw: there is no graphics card here. It is large, so whoever only has the library in its list, as GTK 4, does without.
            if says("vkGetInstanceProcAddr") {
                names.push("libvulkan.so.1".into());
                for at in DRIVER.into_iter().chain(["/lib/x86_64-linux-gnu/libvulkan_lvp.so"]) {
                    if !files.contains_key(at) && (at.ends_with("json") || library(Path::new(at))) && let Ok(b) = fs::read(at) { files.insert(at.into(), b.clone()); todo.push((at.into(), b)); }
                }
            }
        }
        // Chromium loads this one by name, and the program that draws for it crashes without it.
        if !at.rsplit('/').next().unwrap().contains(".so") && !names.iter().any(|n| n == "libX11-xcb.so.1") && says("libX11-xcb.so.1") { names.push("libX11-xcb.so.1".into()); }
        // This one, for keys and certificates, does all its work through others, and says only while it runs that they are missing.
        if names.iter().any(|n| n == "libnss3.so") { names.extend(["libsoftokn3.so", "libfreebl3.so", "libfreeblpriv3.so", "libnssckbi.so"].map(String::from)); }
        let dir = at.rsplit_once('/').map_or("", |d| d.0);
        for name in interp.into_iter().filter(|i| plain(i)).chain(names.into_iter().filter(|n| !n.contains('/'))) {
            let places: Vec<PathBuf> = if name.starts_with('/') { vec![PathBuf::from(&name)] } else { PLACES.iter().map(|p| Path::new(p).join(&name)).collect() };
            let beside = paths.iter().map(|p| p.replace("$ORIGIN", dir).replace("${ORIGIN}", dir)).any(|p| files.contains_key(&format!("{}/{name}", p.trim_end_matches('/'))));
            if beside { continue; }
            // Some libraries have others in a folder of their own, and say where: PulseAudio's does.
            let own = paths.iter().map(|p| p.trim_end_matches('/')).filter(|p| plain(p)).map(|p| format!("{p}/{name}")).find(|p| library(Path::new(p)));
            let Some(found) = own.as_ref().map(PathBuf::from).or_else(|| places.into_iter().find(|p| library(p))) else { continue };
            // The dynamic loader looks in /lib/x86_64-linux-gnu by default.
            let to = if name.starts_with('/') { name.clone() } else { own.unwrap_or_else(|| format!("/lib/x86_64-linux-gnu/{name}")) };
            if files.contains_key(&to) { continue; }
            if let Ok(b) = fs::read(found) && b.starts_with(b"\x7fELF") { files.insert(to.clone(), b.clone()); todo.push((to, b)); }
            // Qt opens windows through this one, looks for it here, and has it in no list. It needs libraries of its own.
            const WINDOWS: &str = "/usr/lib/x86_64-linux-gnu/qt5/plugins/platforms/libqxcb.so";
            if name == "libQt5Gui.so.5" && !files.contains_key(WINDOWS) && library(Path::new(WINDOWS)) && let Ok(b) = fs::read(WINDOWS) { files.insert(WINDOWS.into(), b.clone()); todo.push((WINDOWS.into(), b)); }
        }
    }
    // What C libraries know about letters: without it, programs take text for bytes. Programs that bring their C library along
    // look here too, and so does the kernel.
    let places = ["/usr/lib/locale/C.utf8", "/usr/lib/locale/C.utf8/LC_MESSAGES"].map(fs::read_dir);
    for f in places.into_iter().filter(|_| files.contains_key("/axiom/shell")).collect::<Vec<_>>().into_iter().flatten().flatten().flatten() {
        let at = f.path().display().to_string();
        if !files.contains_key(&at) && let Ok(b) = fs::read(f.path()) { files.insert(at, b); }
    }
    // The library for windows looks up languages in files of its own, and complains without them.
    if files.keys().any(|k| k.contains("/libX11.so")) {
        for f in ["locale.alias", "locale.dir", "compose.dir", "C/XLC_LOCALE", "en_US.UTF-8/XLC_LOCALE"] {
            let at = format!("/usr/share/X11/locale/{f}");
            if !files.contains_key(&at) && let Ok(b) = fs::read(&at) { files.insert(at, b); }
        }
    }
    // This one starts only where its folder is, although an X server tells it all about the keyboard.
    if files.keys().any(|k| k.contains("/libxkbcommon.so")) { files.entry("/usr/share/X11/xkb/README".into()).or_insert_with(|| b"AXIOM's keyboards are in its X server.\n".to_vec()); }
    add_gtk(files, &library);
    // The library that finds letters needs to know where, and something to find. One kind of them: every file on the disk takes memory.
    if files.keys().any(|k| k.contains("/libfontconfig.so")) {
        files.entry("/etc/fonts/fonts.conf".into()).or_insert_with(|| FONTS.into());
        for at in ["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/doc/fonts-dejavu-core/copyright"] {
            if !files.contains_key(at) && let Ok(b) = fs::read(at) { files.insert(at.into(), b); }
        }
    }
}
/// What Brave asks a system for, by name, in the list of its program or while it runs. Brave itself isn't here: `/axiom/get-brave` fetches it.
const BROWSER: [&str; 31] = ["libgtk-3.so.0", "libnss3.so", "libnssutil3.so", "libsmime3.so", "libnspr4.so", "libX11.so.6", "libX11-xcb.so.1", "libxcb.so.1", "libXrandr.so.2", "libXfixes.so.3", "libXext.so.6", "libXdamage.so.1",
    "libXcomposite.so.1", "libxkbcommon.so.0", "libudev.so.1", "libpango-1.0.so.0", "libgobject-2.0.so.0", "libgio-2.0.so.0", "libglib-2.0.so.0", "libgbm.so.1", "libexpat.so.1", "libdbus-1.so.3", "libcups.so.2", "libcairo.so.2",
    "libatspi.so.0", "libatk-bridge-2.0.so.0", "libatk-1.0.so.0", "libasound.so.2", "libgcc_s.so.1", "libdl.so.2", "libpthread.so.0"];
/// The libraries a browser needs, from this computer, or the names of what this computer lacks. GTK's reader of SVG pictures stays out: it would double the size, and only check marks in GTK's own windows use it.
pub fn browser_libraries() -> Result<Files, Vec<String>> { libraries_for(&BROWSER) }
fn libraries_for(names: &[&str]) -> Result<Files, Vec<String>> {
    let mut files = Files::from([(LOADERS.to_string(), b"# No pictures but those GTK reads by itself.\n".to_vec())]);
    for n in names { if let Ok(b) = fs::read(format!("/usr/lib/x86_64-linux-gnu/{n}")) { files.insert(format!("/lib/x86_64-linux-gnu/{n}"), b); } }
    add_libraries(&mut files);
    let there: std::collections::BTreeSet<&str> = files.keys().map(|k| k.rsplit('/').next().unwrap()).collect();
    let asked = files.values().filter_map(|b| needed(b)).flat_map(|n| n.1).chain(names.iter().chain(&["libsoftokn3.so", "libfreebl3.so", "libfreeblpriv3.so", "libnssckbi.so", "libasound_module_pcm_oss.so", "alsa.conf", "mime.cache", "gschemas.compiled", "DejaVuSans.ttf", "ld-linux-x86-64.so.2"]).map(|n| n.to_string()));
    let lacks: std::collections::BTreeSet<String> = asked.filter(|n| !there.contains(n.as_str())).collect();
    if lacks.is_empty() { Ok(files) } else { Err(lacks.into_iter().collect()) }
}
/// A package of this computer's Linux that something on a disk comes from.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Package { pub name: String, pub version: String, pub source: String, pub source_version: String }
/// The packages that `browser_libraries` come from, for a disc that is passed on: their licences ask for their text and their source to go along.
pub fn packages(files: &Files) -> io::Result<Vec<Package>> {
    let ask = |args: &[&str], of: &[String]| -> io::Result<String> {
        let o = std::process::Command::new("dpkg-query").args(args).args(of).env("LC_ALL", "C").output().map_err(|e| io::Error::new(e.kind(), format!("dpkg-query, which knows the packages of a Debian or Ubuntu, didn't start: {e}")))?;
        if !o.status.success() { return Err(io::Error::other(format!("not everything is from a package: {}", String::from_utf8_lossy(&o.stderr).trim()))); }
        Ok(String::from_utf8_lossy(&o.stdout).into_owned())
    };
    // Those that are made here are made from a file of a package.
    let from = files.keys().filter(|k| !matches!(k.as_str(), LOADERS | "/etc/fonts/fonts.conf" | "/usr/share/X11/xkb/README")).map(|k| match k.as_str() {
        MIME => "/usr/share/mime/packages/freedesktop.org.xml", SCHEMAS => "/usr/share/glib-2.0/schemas/org.gtk.Settings.FileChooser.gschema.xml", k => k });
    let from = from.map(|k| Path::new(k).canonicalize().map(|p| p.display().to_string()).map_err(|e| io::Error::new(e.kind(), format!("{k}: {e}")))).collect::<io::Result<Vec<_>>>()?;
    let mut names: Vec<String> = ask(&["-S"], &from)?.lines().filter(|l| !l.starts_with("diversion by")).filter_map(|l| l.split_once(": ")).flat_map(|l| l.0.split(", ")).map(String::from).collect();
    names.sort();
    names.dedup();
    let mut all: Vec<Package> = ask(&["-W", "-f", "${Package} ${Version} ${source:Package} ${source:Version}\n"], &names)?.lines().filter_map(|l| { let mut w = l.split(' ').map(String::from); Some(Package { name: w.next()?, version: w.next()?, source: w.next()?, source_version: w.next()? }) }).collect();
    all.sort();
    all.dedup();
    Ok(all)
}
/// Puts the licences of these packages on the disk, where Debian and Ubuntu have them.
pub fn add_licences(files: &mut Files, of: &[Package]) -> io::Result<()> {
    let read = |at: &str| fs::read(at).map_err(|e| io::Error::new(e.kind(), format!("{at}: {e}")));
    for p in of { let at = format!("/usr/share/doc/{}/copyright", p.name); let b = read(&at)?; files.insert(at, b); }
    // Most of them name one of these instead of repeating it.
    for f in fs::read_dir("/usr/share/common-licenses")? { let at = f?.path().display().to_string(); let b = read(&at)?; files.insert(at, b); }
    Ok(())
}
/// GTK, and the library with which it reads pictures, end a program that lacks these files. This computer's own tables have a line for everything that is installed here, and disks get shared:
/// so they are made anew, from what belongs to every system. Without the tools for it there are none.
fn add_gtk(files: &mut Files, library: &dyn Fn(&Path) -> bool) {
    let has = |files: &Files, n: &str| files.keys().any(|k| k.rsplit('/').next() == Some(n));
    let (pictures, three) = (has(files, "libgdk_pixbuf-2.0.so.0"), has(files, "libgtk-3.so.0"));
    if pictures && !files.contains_key(MIME) && let Some(b) = made(Path::new("/usr/share/mime/packages"), &["freedesktop.org.xml"], "update-mime-database", "mime.cache") { files.insert(MIME.into(), b); }
    if (three || has(files, "libgtk-4.so.1")) && !files.contains_key(SCHEMAS)
        && let Some(b) = made(Path::new("/usr/share/glib-2.0/schemas"), &["org.gtk.Settings.", "org.gtk.gtk4.Settings."], "/usr/lib/x86_64-linux-gnu/glib-2.0/glib-compile-schemas", "gschemas.compiled") { files.insert(SCHEMAS.into(), b); }
    if three && !files.contains_key(LOADERS) && !files.contains_key(SVG) && library(Path::new(SVG)) && let (Ok(b), Ok(list)) = (fs::read(SVG), fs::read_to_string(LOADERS)) {
        let Some(own) = svg_lines(&list) else { return };
        files.insert(LOADERS.into(), own.into_bytes());
        files.insert(SVG.into(), b);
        // It needs libraries of its own.
        add_libraries(files);
    }
}
/// What the list of what reads pictures says of SVG. It has a piece for each, which begins with the file's place and ends with an empty line.
fn svg_lines(list: &str) -> Option<String> {
    let list: String = list.split_inclusive('\n').filter(|l| !l.starts_with('#')).collect();
    list.split("\n\n").map(|p| p.trim_start_matches('\n')).find(|p| p.starts_with(&format!("\"{SVG}\"\n"))).map(|p| format!("{p}\n\n"))
}
/// What a tool makes of the files in a folder whose names begin like this, in a new folder where nothing else is.
fn made(from: &Path, names: &[&str], tool: &str, what: &str) -> Option<Vec<u8>> {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let at = std::env::temp_dir().join(format!("axiom-made-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    // One that is there already isn't ours to delete.
    fs::create_dir(&at).ok()?;
    let run = || {
        fs::create_dir(at.join("packages")).ok()?;
        // One tool looks into `packages`, the other into the folder itself.
        let to = if what == "mime.cache" { at.join("packages") } else { at.clone() };
        let mut some = false;
        for f in fs::read_dir(from).ok()?.flatten() {
            let name = f.file_name().into_string().unwrap_or_default();
            if name.ends_with(".xml") && names.iter().any(|n| name.starts_with(n)) { fs::copy(f.path(), to.join(&name)).ok()?; some = true; }
        }
        // It says that nobody will look for its table here, and would wait for the disk after each of a thousand small files.
        let o = std::process::Command::new(tool).arg(&at).env("PKGSYSTEM_ENABLE_FSYNC", "0").output().ok()?;
        if !some || !o.status.success() { return None; }
        fs::read(at.join(what)).ok()
    };
    let got = run();
    let _ = fs::remove_dir_all(&at);
    got
}
/// What GTK looks for by itself: which kinds of files there are, its own settings, and what reads SVG pictures.
const MIME: &str = "/usr/share/mime/mime.cache";
const SCHEMAS: &str = "/usr/share/glib-2.0/schemas/gschemas.compiled";
const LOADERS: &str = "/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache";
const SVG: &str = "/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-svg.so";
/// For the library that finds letters. DejaVu Sans is on every disk that needs one; the others count when somebody brings them.
const FONTS: &str = r#"<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <dir>/usr/share/fonts</dir>
  <dir>/home/fonts</dir>
  <cachedir>/var/tmp/fontconfig</cachedir>
  <!-- Names that Word files have, for typefaces with the same widths. -->
  <alias binding="same"><family>Arial</family><accept><family>Liberation Sans</family></accept></alias>
  <alias binding="same"><family>Times New Roman</family><accept><family>Liberation Serif</family></accept></alias>
  <alias binding="same"><family>Courier New</family><accept><family>Liberation Mono</family></accept></alias>
  <!-- The usual names, and any that isn't there. -->
  <match><test name="family"><string>sans</string></test><edit name="family" mode="assign" binding="same"><string>sans-serif</string></edit></match>
  <match>
    <test name="family" qual="all" compare="not_eq"><string>sans-serif</string></test>
    <test name="family" qual="all" compare="not_eq"><string>serif</string></test>
    <test name="family" qual="all" compare="not_eq"><string>monospace</string></test>
    <edit name="family" mode="append_last"><string>sans-serif</string></edit>
  </match>
  <alias><family>sans-serif</family><prefer><family>DejaVu Sans</family></prefer></alias>
  <alias><family>serif</family><prefer><family>DejaVu Serif</family><family>Liberation Serif</family></prefer></alias>
  <alias><family>monospace</family><prefer><family>DejaVu Sans Mono</family><family>Liberation Mono</family></prefer></alias>
  <!-- Bold letters for a typeface that has none. -->
  <match target="font">
    <test name="weight" compare="less_eq"><const>medium</const></test>
    <test target="pattern" name="weight" compare="more_eq"><const>bold</const></test>
    <edit name="embolden" mode="assign"><bool>true</bool></edit>
    <edit name="weight" mode="assign"><const>bold</const></edit>
  </match>
</fontconfig>
"#;

#[cfg(test)]
mod tests {
    use super::*;
    /// Programs for windows need files that no list in them names.
    #[test]
    fn zones_come_along_but_not_this_computers() {
        let mut f = Files::from([("/axiom/links".into(), b"/bin/sh /axiom/shell\n".to_vec()), ("/usr/share/zoneinfo/Etc/UTC".into(), b"mine".to_vec())]);
        add_zones(&mut f).unwrap();
        let links = String::from_utf8(f.remove("/axiom/links").unwrap()).unwrap();
        if !f.contains_key("/usr/share/zoneinfo/Europe/Lisbon") { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "there are no time zones"); return println!("SKIPPED: there are no time zones"); }
        assert_eq!(f["/usr/share/zoneinfo/Etc/UTC"], b"mine");
        assert!(links.starts_with("/bin/sh /axiom/shell\n"));
        let zones = |n: &str| f.contains_key(n) || links.lines().any(|l| l.split_once(' ').unwrap().0 == n);
        for n in ["UTC", "Asia/Kolkata", "America/Argentina/Buenos_Aires", "Etc/GMT+5", "zone.tab", "zone1970.tab", "iso3166.tab"] { assert!(zones(&format!("{ZONES}/{n}")), "{n}"); }
        for n in ["localtime", "posixrules", "posix/UTC", "right/UTC", "tzdata.zi", "leapseconds"] { assert!(!zones(&format!("{ZONES}/{n}")), "{n}"); }
        assert!(f.keys().all(|k| k.starts_with(&format!("{ZONES}/"))) && !links.contains("localtime"));
        // No link leads to nowhere, and none to another one.
        for l in links.lines().skip(1) { let (_, to) = l.split_once(' ').unwrap(); assert!(f.contains_key(to), "{l}"); }
        println!("{} zones, {} links", f.len(), links.lines().count() - 1);
    }
    #[test]
    fn nothing_may_tell_where_a_disk_was_made() {
        for n in ["/etc/localtime", "/etc/timezone", "/usr/share/zoneinfo/localtime"] {
            for f in [Files::from([(n.into(), b"x".to_vec())]), Files::from([("/axiom/links".into(), format!("/bin/sh /axiom/shell\n{n} /usr/share/zoneinfo/UTC\n").into_bytes())])] {
                assert!(tells_nothing(&f).is_err_and(|e| e.to_string().contains(n)), "{n}");
            }
        }
        assert!(tells_nothing(&Files::from([("/usr/share/zoneinfo/UTC".into(), vec![]), ("/axiom/links".into(), b"/bin/sh /axiom/shell\n".to_vec())])).is_ok());
    }
    /// The same, the way every disk and ISO is made.
    #[test]
    fn no_disc_is_made_that_tells_it() {
        let (iso, zone) = (std::env::temp_dir().join(format!("axiom-tells-{}.iso", std::process::id())), Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")));
        let e = crate::make_iso(&iso, &[("/etc/localtime", zone)], "").unwrap_err();
        assert!(e.to_string().contains("/etc/localtime") && !iso.exists(), "{e}");
    }
    #[test]
    fn qt_and_letters_come_along() {
        let with = |p: &str| {
            let Ok(b) = fs::read(p) else { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "{p} is missing"); println!("SKIPPED: {p} is missing"); return None };
            let mut files = Files::from([("/programs/p".into(), b)]);
            add_libraries(&mut files);
            Some(files)
        };
        let plain = |f: &Files| !f.keys().any(|k| k.contains("libqxcb") || k.contains("font") || k.contains("machine-id"));
        if let Some(f) = with("/bin/bash") { assert!(plain(&f), "{:?}", f.keys()); }
        if let Some(f) = with("/usr/bin/kcalc") {
            assert!(f.contains_key("/usr/lib/x86_64-linux-gnu/qt5/plugins/platforms/libqxcb.so"));
            // Only that one names this library.
            assert!(f.contains_key("/lib/x86_64-linux-gnu/libQt5XcbQpa.so.5"));
            assert!(f["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"].starts_with(&[0, 1, 0, 0]));
            assert!(f["/etc/fonts/fonts.conf"].windows(16).any(|w| w == b"/usr/share/fonts"));
            assert!(!f.keys().any(|k| k.contains("machine-id")));
        }
        if let Some(f) = with("/usr/bin/aplay") {
            assert!(f["/usr/share/alsa/alsa.conf"].starts_with(b"#"));
            assert!(f.contains_key("/usr/lib/x86_64-linux-gnu/alsa-lib/libasound_module_pcm_oss.so"));
        }
        // It needs a library that lies in a folder of PulseAudio's.
        if let Some(f) = with("/usr/bin/ffplay") { assert!(f.keys().any(|k| k.contains("/pulseaudio/libpulsecommon-")), "{:?}", f.keys()); }
    }
    const LIBS: &str = "/usr/lib/x86_64-linux-gnu";
    /// A disk with this library of this computer on it, and all it brings along.
    fn disk_with(library: &str) -> Option<Files> {
        let Ok(b) = fs::read(format!("{LIBS}/{library}")) else { println!("SKIPPED: {library} is missing"); return None };
        let mut f = Files::from([(format!("/lib/x86_64-linux-gnu/{library}"), b)]);
        add_libraries(&mut f);
        Some(f)
    }
    fn contains(b: &[u8], n: &str) -> bool { b.windows(n.len()).any(|w| w == n.as_bytes()) }
    /// GTK ends a program that lacks these files. They are made for the disk: this computer's own would tell what is installed on it.
    #[test]
    fn gtk_finds_its_files_and_they_tell_nothing() {
        let there = |p: &str| Path::new(p).exists();
        if !there("/usr/bin/update-mime-database") || !there("/usr/share/mime/packages/freedesktop.org.xml") || !there(&format!("{LIBS}/glib-2.0/glib-compile-schemas")) { println!("SKIPPED: the tools for GTK's files are missing"); return; }
        let Some(f) = disk_with("libgtk-3.so.0") else { return };
        let mime = f.get(MIME).expect("no table of kinds of files");
        assert!(contains(mime, "image/png") && contains(mime, "image/svg+xml"));
        // Kinds that only other programs of this computer brought here.
        let types = |b: &str| -> std::collections::BTreeSet<String> { b.split("<mime-type ").skip(1).filter_map(|t| t.split("type=\"").nth(1)?.split('"').next().map(String::from)).collect() };
        let base = fs::read_to_string("/usr/share/mime/packages/freedesktop.org.xml").unwrap();
        let mut others = 0;
        for p in fs::read_dir("/usr/share/mime/packages").unwrap().flatten() {
            // Some of them are second names in the one that belongs to every system.
            for t in types(&String::from_utf8_lossy(&fs::read(p.path()).unwrap())).iter().filter(|t| !base.contains(&format!("\"{t}\""))) { others += 1; assert!(!contains(mime, &format!("{t}\0")), "{t}, of {:?}", p.path()); }
        }
        println!("{others} kinds of files are known only here");
        let schemas = f.get(SCHEMAS).expect("no descriptions of settings");
        assert!(contains(schemas, "org.gtk.Settings.FileChooser") && !contains(schemas, "org.gnome.") && !contains(schemas, "org.freedesktop."));
        // The list of what reads pictures names the one that is there, and no other.
        if there(SVG) {
            let l = String::from_utf8(f.get(LOADERS).expect("no list of what reads pictures").clone()).unwrap();
            assert_eq!(l.lines().filter(|l| l.contains(".so\"")).collect::<Vec<_>>(), [format!("\"{SVG}\"")]);
            assert!(l.contains("\"image/svg+xml\"") && f.contains_key(SVG) && f.keys().any(|k| k.contains("/librsvg-2.so")));
        }
        // What somebody put there stays.
        let mut f = f;
        for n in [MIME, SCHEMAS, LOADERS] { f.insert(n.into(), b"mine".to_vec()); }
        add_libraries(&mut f);
        for n in [MIME, SCHEMAS, LOADERS] { assert_eq!(f[n], b"mine", "{n}"); }
        // The library for pictures alone needs to know kinds of files, and nothing else. A disk without either gets nothing.
        if let Some(f) = disk_with("libgdk_pixbuf-2.0.so.0") { assert_eq!([MIME, SCHEMAS, LOADERS].map(|n| f.contains_key(n)), [true, false, false]); }
        if let Some(f) = disk_with("libX11.so.6") { assert!(![MIME, SCHEMAS, LOADERS].iter().any(|n| f.contains_key(*n))); }
    }
    /// All of a browser's libraries or none: one that is missing would only be noticed once somebody has fetched the browser.
    #[test]
    fn a_browser_finds_its_libraries() {
        let lacks = libraries_for(&["libX11.so.6", "libnowhere.so.1"]).unwrap_err();
        assert!(lacks.contains(&"libnowhere.so.1".into()) && !lacks.contains(&"libX11.so.6".into()), "{lacks:?}");
        let mut f = match browser_libraries() { Ok(f) => f, Err(w) => { println!("SKIPPED: {} is missing", w.join(", ")); return; } };
        let size = |f: &Files| f.values().map(|b| b.len()).sum::<usize>() >> 20;
        assert!(size(&f) < 55, "{} MB", size(&f));
        assert!(!f.contains_key(SVG) && !f.keys().any(|k| k.contains("librsvg")) && f[LOADERS].starts_with(b"#"));
        tells_nothing(&f).unwrap();
        // Somebody's own program with GTK on the same disk keeps the reader that it has now.
        if Path::new(SVG).exists() && let Some(mut own) = disk_with("libgtk-3.so.0") {
            let lines = own[LOADERS].clone();
            for (at, b) in f.clone() { own.entry(at).or_insert(b); }
            assert!(own[LOADERS] == lines && own.contains_key(SVG));
        }
        let of = match packages(&f) { Ok(p) => p, Err(e) => { println!("SKIPPED: {e}"); return; } };
        let named = |n: &str| of.iter().any(|p| p.source == n && !p.version.is_empty() && !p.source_version.is_empty());
        for n in ["gtk+3.0", "nss", "glibc", "shared-mime-info", "fonts-dejavu", "alsa-plugins"] { assert!(named(n), "{n} in {of:?}"); }
        add_licences(&mut f, &of).unwrap();
        assert!(contains(&f["/usr/share/doc/libnss3/copyright"], "MPL") && f.contains_key("/usr/share/common-licenses/LGPL-2.1"));
        println!("{} files from {} packages, {} MB", f.len(), of.len(), size(&f));
    }
    /// The list begins with remarks, and no empty line parts them from the first piece.
    #[test]
    fn svg_is_found_wherever_it_stands_in_the_list() {
        let (head, svg, other) = ("# GdkPixbuf Image Loader Modules file\n# Automatically generated file, do not edit\n#\n", format!("\"{SVG}\"\n\"svg\" 6 \"gdk-pixbuf\" \"Scalable Vector Graphics\" \"LGPL\"\n\"image/svg+xml\" \"\"\n\n"), "\"/usr/lib/other.so\"\n\"wmf\" 4 \"\"\n\n");
        for list in [format!("{head}{svg}"), format!("{head}{svg}{other}"), format!("{head}{other}{svg}\n"), format!("{head}{other}{svg}{other}")] { assert_eq!(svg_lines(&list).as_ref(), Some(&svg), "{list}"); }
        for list in ["".into(), head.into(), format!("{head}{other}")] { assert_eq!(svg_lines(&list), None); }
    }
    /// Which typeface a program gets for a usual name, asked of this computer's fontconfig with AXIOM's settings.
    #[test]
    fn usual_names_of_typefaces_lead_somewhere() {
        let at = std::env::temp_dir().join(format!("axiom-fonts-{}", std::process::id()));
        let form = |fonts: &[&str], name: &str, form: &str| {
            let _ = fs::remove_dir_all(&at);
            fs::create_dir_all(at.join("f")).unwrap();
            for f in fonts { fs::copy(format!("/usr/share/fonts/truetype/{f}"), at.join("f").join(f.rsplit('/').next().unwrap())).unwrap(); }
            fs::write(at.join("c"), FONTS.replace("/usr/share/fonts", &at.join("f").display().to_string()).replace("/home/fonts", "/nowhere").replace("/var/tmp/fontconfig", &at.join("k").display().to_string())).unwrap();
            let o = std::process::Command::new("fc-match").args(["-f", form, name]).env("FONTCONFIG_FILE", at.join("c")).output().unwrap();
            assert!(o.status.success() && o.stderr.is_empty(), "{}", String::from_utf8_lossy(&o.stderr));
            String::from_utf8(o.stdout).unwrap()
        };
        let ask = |fonts: &[&str], name: &str| form(fonts, name, "%{family[0]}");
        let all = ["dejavu/DejaVuSans.ttf", "liberation/LiberationMono-Regular.ttf", "liberation/LiberationMono-Bold.ttf", "liberation/LiberationSerif-Regular.ttf", "liberation/LiberationSerif-Bold.ttf", "liberation/LiberationSans-Bold.ttf"];
        if std::process::Command::new("fc-match").arg("--version").output().is_err() || all.iter().any(|f| !Path::new("/usr/share/fonts/truetype").join(f).exists()) { println!("SKIPPED: fc-match or a typeface is missing"); return; }
        for (name, got) in [
            ("sans-serif", "DejaVu Sans"), ("sans-serif:bold", "DejaVu Sans"), ("Sans:bold", "DejaVu Sans"), ("serif", "Liberation Serif"), ("serif:bold", "Liberation Serif"), ("monospace", "Liberation Mono"),
            ("Cantarell:bold", "DejaVu Sans"), ("No Such Name", "DejaVu Sans"), ("Liberation Mono:bold", "Liberation Mono"), ("Liberation Sans:bold", "Liberation Sans"),
            ("Arial:bold", "Liberation Sans"), ("Times New Roman", "Liberation Serif"), ("Courier New:bold", "Liberation Mono"),
        ] { assert_eq!(ask(&all, name), got, "{name}"); }
        // `sans` is the same as `sans-serif`, also when another usual name follows.
        assert_eq!(ask(&all, "sans,monospace"), "DejaVu Sans");
        // With AXIOM's one typeface all names lead there.
        for name in ["sans-serif:bold", "serif", "monospace", "Arial", "No Such Name:bold"] { assert_eq!(ask(&all[..1], name), "DejaVu Sans", "{name}"); }
        // One without bold letters gets them made, and no other does.
        for (name, got) in [("sans-serif:bold", "True"), ("sans-serif", ""), ("monospace:bold", ""), ("Arial:bold", "")] { assert_eq!(form(&all, name, "%{embolden}"), got, "{name}"); }
        let _ = fs::remove_dir_all(&at);
    }
    /// A program that loads what it needs for a window by name has it in no list. Its own words say so.
    #[test]
    fn what_a_program_loads_by_name_comes_along() {
        let Ok(plain) = fs::read("/bin/bash") else { println!("SKIPPED: /bin/bash is missing"); return };
        let with = |at: &str, more: &str| { let mut b = plain.clone(); b.extend(more.as_bytes()); let mut f = Files::from([(at.to_string(), b)]); add_libraries(&mut f); f };
        let has = |f: &Files, n: &str| f.contains_key(&format!("/lib/x86_64-linux-gnu/{n}"));
        let here = |n: &str| Path::new("/usr/lib/x86_64-linux-gnu").join(n).exists();
        let all = ["libX11.so.6", "libX11-xcb.so.1", "libXcursor.so.1", "libXi.so.6", "libxkbcommon.so.0", "libxkbcommon-x11.so.0"];
        let f = with("/programs/p", "libxkbcommon-x11.so.0");
        for n in all { assert_eq!(has(&f, n), here(n), "{n}"); }
        // What those need themselves, and the folder without which one of them doesn't start.
        if here(all[5]) { assert!(has(&f, "libxcb-xkb.so.1") && f.contains_key("/usr/share/X11/xkb/README")); }
        assert!(!has(&f, "libvulkan.so.1") && !f.keys().any(|k| k.contains("vulkan")));
        let f = with("/programs/p", "libxkbcommon-x11.so.0 vkGetInstanceProcAddr");
        assert_eq!(has(&f, "libvulkan.so.1"), here("libvulkan.so.1"));
        // It draws through a driver that a file names. Without that, the program would find nothing to draw with.
        if here("libvulkan.so.1") && here("libvulkan_lvp.so") {
            assert!(has(&f, "libvulkan_lvp.so") && f.keys().any(|k| k.contains("libLLVM")));
            let says: Vec<_> = f.iter().filter(|(k, _)| k.contains("/icd.d/")).collect();
            assert!(!says.is_empty() && says.iter().all(|(k, b)| DRIVER.contains(&k.as_str()) && b.windows(16).any(|w| w == b"libvulkan_lvp.so")), "{:?}", f.keys());
        }
        // Also when another program brought the library itself along before.
        if here("libvulkan.so.1") && here("libvulkan_lvp.so") {
            let mut f = with("/programs/p", "libxkbcommon-x11.so.0 vkGetInstanceProcAddr");
            f.retain(|k, _| !k.contains("lvp"));
            add_libraries(&mut f);
            assert!(has(&f, "libvulkan_lvp.so"));
        }
        // GTK 4 has the library in its list and draws without it. The driver would only take 140 MB.
        if let Ok(b) = fs::read("/usr/bin/zenity") { let mut f = Files::from([("/programs/p".into(), b)]); add_libraries(&mut f); assert!(!f.keys().any(|k| k.contains("lvp") || k.contains("libLLVM"))); }
        // Chromium's way: this one alone. A library that names it, as those of X11 do, gets nothing because of that.
        let one = |at: &str| { let f = with(at, "libX11-xcb.so.1"); (has(&f, all[1]), has(&f, all[2])) };
        assert_eq!((one("/apps/some/1/p"), one("/apps/some/1/p.so.1")), ((here(all[1]), false), (false, false)));
        // The library for keys and certificates says only while it runs that it finds no others: Brave has it in its list, and so has `curl` of some systems.
        if let Ok(b) = fs::read("/usr/lib/x86_64-linux-gnu/libsmime3.so") {
            let mut f = Files::from([("/programs/p.so".into(), b)]);
            add_libraries(&mut f);
            for n in ["libnss3.so", "libsoftokn3.so", "libfreebl3.so", "libfreeblpriv3.so", "libnssckbi.so"] { assert_eq!(has(&f, n), here(n), "{n}"); }
        }
        // One that starts AppImages: those leave the library for sound to the system, and nobody but this computer has it. Another program doesn't ask for it.
        assert!(!has(&with("/programs/p", "libxkbcommon-x11.so.0"), "libasound.so.2") && !has(&with("/programs/p", ".AppImage"), "libasound.so.2"));
        let f = with("/programs/p", "libxkbcommon-x11.so.0 .AppImage");
        assert_eq!(has(&f, "libasound.so.2"), here("libasound.so.2"));
        if here("libasound.so.2") { assert_eq!(f.contains_key("/usr/share/alsa/alsa.conf"), Path::new("/usr/share/alsa/alsa.conf").exists()); }
        // Others, and libraries that carry the name, bring nothing.
        // Its own name counts, not that of a folder.
        if here(all[5]) { assert!(has(&with("/programs/my.software/p", "libxkbcommon-x11.so.0"), all[5])); }
        for (at, more) in [("/programs/p", "vkGetInstanceProcAddr"), ("/lib/libp.so.1", "libxkbcommon-x11.so.0")] { let f = with(at, more); assert!(!has(&f, all[5]) && !f.keys().any(|k| k.contains("xkb") || k.contains("vulkan")), "{at}"); }
    }
    #[test]
    fn only_what_was_offered_goes_on_the_disk() {
        let d = std::env::temp_dir().join(format!("axiom-image-{}", std::process::id()));
        fs::create_dir_all(d.join("in/sub")).unwrap();
        fs::write(d.join("secret"), "private").unwrap();
        fs::write(d.join("in/sub/a"), "a").unwrap();
        for (to, at) in [("sub/a", "good"), ("../secret", "bad"), ("..", "up"), (".", "round")] { std::os::unix::fs::symlink(to, d.join("in").join(at)).unwrap(); }
        let mut files = Files::new();
        add_folder(&mut files, &d.join("in"), "/x").unwrap();
        assert_eq!(files.keys().collect::<Vec<_>>(), ["/x/good", "/x/sub/a"]);
        // A program that asks for a file of this computer as if it were a library.
        let mut b = vec![0u8; 512];
        b[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        (b[18], b[32], b[56]) = (62, 64, 3);
        let mut seg = |i: usize, kind: u8, at: u64, size: u64| { let p = 64 + i * 56; b[p] = kind; for (o, v) in [(8, at), (16, at), (32, size)] { b[p + o..p + o + 8].copy_from_slice(&v.to_le_bytes()); } };
        seg(0, 1, 0, 512); seg(1, 2, 240, 48); seg(2, 3, 300, 64);
        for (i, v) in [5u64, 300, 1, 100, 0, 0].iter().enumerate() { b[240 + i * 8..248 + i * 8].copy_from_slice(&v.to_le_bytes()); }
        b[300..311].copy_from_slice(b"/etc/passwd");
        let up = b"../../../etc/passwd";
        b[400..400 + up.len()].copy_from_slice(up);
        assert_eq!(needed(&b), Some((Some("/etc/passwd".into()), vec!["../../../etc/passwd".into()], vec![])));
        let mut files = Files::from([("/programs/p".into(), b)]);
        add_libraries(&mut files);
        assert_eq!(files.len(), 1);
        fs::remove_dir_all(d).unwrap();
    }
    /// The table of clusters has two entries before the first cluster's own.
    #[test]
    fn the_table_has_an_entry_for_every_cluster() {
        for n in 70_035..=70_038 {
            let d = build_plain(&Files::from([("/a".to_string(), vec![0; n * SECTOR])])).unwrap();
            let number = |o: usize| u32::from_le_bytes(d[START * SECTOR + o..][..4].try_into().unwrap()) as usize;
            let (all, table) = (number(32), number(36));
            let clusters = all - RESERVED - 2 * table;
            assert!(table * SECTOR / 4 >= clusters + 2, "{clusters} clusters, {} entries", table * SECTOR / 4);
        }
    }
}
