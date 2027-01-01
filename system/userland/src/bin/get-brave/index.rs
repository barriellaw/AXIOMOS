//! What Brave's package archive says, and what of it `get-brave` believes (46). Its list of files is signed, and names the sum of the list of packages, which names the sum of each package.
//! No system calls. Nothing here may panic, loop for ever or take memory because of what a server says: a signature says who made it, not that it is right.

pub const MB: u64 = 1 << 20;
/// Where the two lists are, from the archive's address on.
pub const RELEASE: &str = "dists/stable/InRelease";
pub const PACKAGES: &str = "main/binary-amd64/Packages.gz";
/// The most that the first may have, the second while it is packed, and the second then. A hundred versions take 400 KB.
pub const MOST: [u64; 3] = [MB, 8 * MB, 64 * MB];

/// A file as a list names it.
#[derive(Clone, PartialEq, Debug)]
pub struct Named { pub size: u64, pub sum: [u8; 32] }
/// One version of Brave: where its package is, and what it takes once it is unpacked.
#[derive(Clone, PartialEq, Debug)]
pub struct Brave { pub version: String, pub at: String, pub package: Named, pub takes: u64 }

fn number(s: &str) -> Option<u64> { (!s.is_empty() && s.len() <= 15 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok())? }
fn sum(s: &str) -> Option<[u8; 32]> {
    let (b, mut all) = (s.as_bytes(), [0; 32]);
    if b.len() != 64 { return None; }
    for (to, two) in all.iter_mut().zip(b.as_chunks::<2>().0) { let [a, b] = two.map(|c| (c as char).to_digit(16)); *to = (a? << 4 | b?) as u8; }
    Some(all)
}
/// What the list of files says of one, by its SHA-256. Twice, or with too much in it: nothing.
pub fn named(release: &str, file: &str, most: u64) -> Option<Named> {
    let mut lines = release.lines().skip_while(|l| *l != "SHA256:").skip(1).take_while(|l| l.starts_with(' ')).filter(|l| l.split_ascii_whitespace().nth(2) == Some(file));
    let (line, None) = (lines.next()?, lines.next()) else { return None };
    let mut w = line.split_ascii_whitespace();
    let n = Named { sum: sum(w.next()?)?, size: number(w.next()?)? };
    (w.count() == 1 && n.size <= most).then_some(n)
}
/// Only numbers with dots between them, as all of Brave's are: it becomes a folder's name, and has to be compared.
fn parts(version: &str) -> Option<Vec<u64>> {
    if version.len() > 32 { return None; }
    let all: Option<Vec<u64>> = version.split('.').map(|p| number(p).filter(|n| p.len() <= 9 && (p.len() == 1 || !p.starts_with('0')) && *n < 1 << 30)).collect();
    all.filter(|a| (2..=5).contains(&a.len()))
}
pub fn is_version(s: &str) -> bool { parts(s).is_some() }
/// Whether the first is a later version than the second. One that isn't a version is never later, and any version is later than it.
pub fn later(a: &str, b: &str) -> bool { parts(a).is_some_and(|a| parts(b).is_none_or(|b| a > b)) }
/// A path in the archive, that leads nowhere else and has nothing in it that means something in an address.
fn plain(p: &str) -> bool { p.len() <= 300 && p.ends_with(".deb") && p.split('/').all(|s| !s.is_empty() && !s.starts_with('.')) && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"/._-+~".contains(&b)) }
/// The latest Brave in a list of packages. Whatever isn't said as Brave's list says it doesn't count.
pub fn latest(packages: &str) -> Option<Brave> {
    let mut best: Option<Brave> = None;
    for p in packages.split("\n\n") {
        // A word that comes twice counts as none: others could read the other one.
        let get = |k: &str| { let mut all = p.lines().filter_map(|l| l.strip_prefix(k)?.strip_prefix(": ")); all.next().filter(|_| all.next().is_none()) };
        if get("Package") != Some("brave-browser") || get("Architecture") != Some("amd64") { continue; }
        let read = || {
            let b = Brave { version: get("Version")?.into(), at: get("Filename")?.into(), package: Named { size: number(get("Size")?)?, sum: sum(get("SHA256")?)? }, takes: number(get("Installed-Size")?)? << 10 };
            (parts(&b.version).is_some() && plain(&b.at) && (1..=1024 * MB).contains(&b.package.size) && b.takes <= 4096 * MB).then_some(b)
        };
        if let Some(b) = read() && best.as_ref().is_none_or(|o| later(&b.version, &o.version)) { best = Some(b); }
    }
    best
}
/// In MB as Files and `unpack` count them, and never none.
pub fn mb(n: u64) -> u64 { n.div_ceil(MB).max(1) }
/// What it says before it has asked Brave's server: about what a package has, and what Brave takes then.
pub const ABOUT: (u64, u64) = (155 * MB, 490 * MB);
/// What is missing for a package of this size that takes so much when it is unpacked, if `kept` bytes can be kept where apps are and `memory` are free.
/// While it is unpacked the package is there twice, and what is in it once as one piece. Then its files come: the kernel gives one a third of what is free at most, and Brave's largest has two thirds of them all.
pub fn lacks((size, takes): (u64, u64), kept: u64, memory: u64, lasts: bool) -> Option<String> {
    let (room, needs) = (takes + 32 * MB, 2 * size + takes + takes * 9 / 4);
    // No more can be kept than there is memory for, so `kept` may be about memory too.
    if lasts && kept < room && kept + 32 * MB < memory { return Some(format!("Brave needs {} MB on the save disk, and there is room for {} MB.", mb(room), kept / MB)); }
    (memory < needs).then(|| format!("Brave needs {} MB of free memory while it is installed, and there are {} MB.", mb(needs), memory / MB))
}
