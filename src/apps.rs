//! Other people's apps for the disk (46): reads what `apps/<name>/recipe.toml` says, checks the packed file it names, and unpacks that for `/apps/<name>/<version>/`.
//! Whoever writes a recipe or packs a file may have made a mistake or mean harm, so nothing is taken that isn't understood, and an app comes whole or not at all.
use crate::image::Files;
use std::{collections::BTreeMap, fs, io::{self, Write}, path::Path, process::{Command, Stdio}};

// The same readers that open packages inside AXIOM.
#[path = "../system/userland/src/squeeze.rs"]
#[allow(dead_code)]
mod squeeze;
#[path = "../system/userland/src/picture/mod.rs"]
#[allow(dead_code)]
mod picture;
#[path = "../system/userland/src/bin/unpack/boxes.rs"]
#[allow(dead_code)]
mod boxes;
#[path = "../system/apps.rs"]
pub mod told;

#[derive(PartialEq)]
enum Kind { Text, List, Yes }
/// Every line there can be. One that isn't here is a mistake: a misspelt `sum` must not count as none.
const KEYS: [(&str, Kind); 25] = [("name", Kind::Text), ("version", Kind::Text), ("released", Kind::Text), ("licence", Kind::Text), ("file", Kind::Text), ("sum", Kind::Text), ("start", Kind::Text),
    ("built", Kind::Text), ("source", Kind::Text), ("tag", Kind::Text), ("commit", Kind::Text), ("chromium", Kind::Text), ("chromium-deps-sum", Kind::Text), ("depot-tools", Kind::Text), ("signed-by", Kind::Text), ("icon", Kind::Text),
    ("opens", Kind::List), ("needs", Kind::List), ("asks", Kind::List), ("reaches", Kind::List), ("sign-in", Kind::List), ("assistant", Kind::Yes), ("assist-safe", Kind::Yes), ("comes", Kind::Yes), ("person", Kind::Yes)];
/// The first so many of them have to be there.
const NEEDED: usize = 7;
/// Brave takes half a gigabyte. A file that says it holds more than this isn't unpacked.
const LARGEST: usize = 2 << 30;
/// More than this in one folder is refused: a folder on the disk holds 65,536 entries, and a long name takes several.
const FOLDER: usize = 10_000;
/// From one day more on, whoever puts an app on a disk is told how old it is.
const FRESH: i64 = 14;

pub struct Recipe { /** The name of its folder */ pub id: String, pub name: String, pub version: String, pub file: String, pub sum: String, /** The whole path of what starts it */ pub start: String, /** The day it came out, counted from 1970 */ pub released: i64, lists: BTreeMap<String, Vec<String>>, yes: Vec<&'static str>, /** Its path in the packed file */ icon: Option<String> }
impl Recipe {
    pub fn list(&self, key: &str) -> &[String] { self.lists.get(key).map_or(&[], |l| l) }
    /// What the desktop is told: the file `App`, as `told` reads it.
    fn told(&self) -> String {
        let opens = self.list("opens").join(" ");
        format!("name {}\nversion {}\nstart {}\n{}{}", self.name, self.version, self.start, if self.yes("person") { "person yes\n" } else { "" }, if self.list("opens").is_empty() { String::new() } else { format!("opens {opens}\n") })
    }
    /// Whether the recipe says `key = true`.
    pub fn yes(&self, key: &str) -> bool { self.yes.contains(&key) }
    pub fn old(&self, today: i64) -> Option<String> {
        let n = today - self.released;
        (n > FRESH).then(|| format!("This version of {} is {n} days old and may have known problems.", self.name))
    }
}
/// The number of a day such as 2026-12-22, counted from 1970.
pub fn day(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 10 || !b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() }) { return None; }
    let (y, m, d) = (s[..4].parse::<i64>().ok()?, s[5..7].parse::<i64>().ok()?, s[8..].parse::<i64>().ok()?);
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let long = match m { 2 => 28 + leap as i64, 4 | 6 | 9 | 11 => 30, 1..=12 => 31, _ => return None };
    if y < 1970 || !(1..=long).contains(&d) { return None; }
    // Years that begin in March have the odd day at their end.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    Some(y * 365 + y / 4 - y / 100 + y / 400 + (m * 153 + 2) / 5 + d - 1 - 719_468)
}
pub fn today() -> i64 { std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_secs() as i64 / 86_400) }
/// `built` is where the packed files lie.
fn is_id(s: &str) -> bool { s != "built" && told::is_id(s) }

/// Text in quotes at the start, and what follows it. No escapes: none is needed so far, and one that is passed over would be read otherwise than it was meant.
fn quoted(s: &str) -> Option<(&str, &str)> {
    let (text, rest) = s.strip_prefix('"')?.split_once('"')?;
    (!text.contains('\\') && !text.chars().any(char::is_control)).then_some((text, rest.trim_start()))
}
fn listed(s: &str) -> Option<Vec<String>> {
    let mut rest = s.strip_prefix('[')?.trim_start();
    let mut all = Vec::new();
    while !rest.starts_with(']') {
        let (one, more) = quoted(rest)?;
        all.push(one.to_string());
        rest = match more.strip_prefix(',') { Some(r) => r.trim_start(), None if more.starts_with(']') => more, None => return None };
    }
    (rest == "]").then_some(all)
}
/// Reads a recipe. `id` is the name of its folder.
pub fn recipe(id: &str, text: &str) -> Result<Recipe, String> {
    if !is_id(id) { return Err("the name of its folder may only have a to z, digits and -".into()); }
    let (mut texts, mut lists, mut yes, mut seen) = (BTreeMap::new(), BTreeMap::new(), Vec::new(), Vec::new());
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        let at = |why: String| format!("line {}: {why}", i + 1);
        let (key, value) = line.split_once('=').map(|(k, v)| (k.trim_end(), v.trim_start())).ok_or_else(|| at("it isn't of the form key = value".into()))?;
        let Some((key, kind)) = KEYS.iter().find(|k| k.0 == key) else { return Err(at(format!("there is no {key:?} in a recipe"))) };
        if seen.contains(key) { return Err(at(format!("{key} is there twice"))); }
        seen.push(*key);
        match kind {
            Kind::Text => { let (t, _) = quoted(value).filter(|q| q.1.is_empty()).ok_or_else(|| at(format!("{key} needs one text in quotes")))?; texts.insert(*key, t.to_string()); }
            Kind::List => { lists.insert(key.to_string(), listed(value).ok_or_else(|| at(format!("{key} needs a list of texts in quotes")))?); }
            Kind::Yes => match value { "true" => yes.push(*key), "false" => {} _ => return Err(at(format!("{key} needs true or false"))) },
        }
    }
    for (key, _) in &KEYS[..NEEDED] { if texts.get(key).is_none_or(|t| t.is_empty()) { return Err(format!("it doesn't say {key}")); } }
    if texts.get("signed-by").is_some_and(|t| t.len() != 40 || !t.bytes().all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))) { return Err("signed-by has to be 40 digits, 0 to 9 and A to F".into()); }
    let icon = texts.remove("icon");
    if icon.as_ref().is_some_and(|i| boxes::fitting(i.as_bytes()).ok().as_ref() != Some(i) || i.is_empty()) { return Err("icon has to be a file of the app, by its path in the packed file".into()); }
    let mut text = |key| texts.remove(key).unwrap();
    let (name, version, file, sum, start) = (text("name"), text("version"), text("file"), text("sum"), text("start"));
    if !told::is_name(&name) { return Err("name has a letter in it that can't be shown, or more than 40".into()); }
    if !told::is_version(&version) { return Err("version may only have a to z, digits, - and ., and 32 of them, and can't be app or icon".into()); }
    if !boxes::named(&file) || ![".tar.zst", ".tar.gz"].iter().any(|e| file.ends_with(e)) { return Err("file has to be the name of a .tar.zst or a .tar.gz, without a folder".into()); }
    if sum.len() != 64 || !sum.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) { return Err("sum has to be 64 digits, 0 to 9 and a to f".into()); }
    if boxes::fitting(start.as_bytes()).ok().as_deref() != Some(&start) { return Err("start has to be a file of the app, by its path in the packed file".into()); }
    let start = format!("/apps/{id}/{version}/{start}");
    let released = day(&text("released")).ok_or("released has to be a day such as 2026-12-22")?;
    let r = Recipe { id: id.into(), name, version, file, sum, start, released, lists, yes, icon };
    if !r.list("opens").iter().all(|k| told::is_kind(k)) || told::parse(id, r.told().as_bytes()).is_none() { return Err("the desktop couldn't be told about it: opens takes words of a to z and digits, and start can't be that long".into()); }
    Ok(r)
}

/// Whether all names fit beside each other on a disk that doesn't tell capitals apart. In order, whatever shares a folder is next to each other, so two neighbours at a time are enough,
/// and nothing is made for each folder on the way: names can be deep.
fn fit(all: &[boxes::Entry]) -> Result<(), &'static str> {
    // A slash comes before every letter then, and a folder right before what is in it.
    let mut names: Vec<(String, &boxes::Entry)> = all.iter().map(|e| (e.path.to_lowercase().replace('/', "\0"), e)).collect();
    names.sort_by(|a, b| a.0.cmp(&b.0));
    // How many things there are so far in each folder on the way to the present name.
    let mut many: Vec<usize> = Vec::new();
    for i in 0..names.len() {
        let (small, e) = &names[i];
        let parts = small.split('\0').count();
        let mut same = 0;
        if i > 0 {
            let (before, b) = &names[i - 1];
            for ((x, y), (p, q)) in before.split('\0').zip(small.split('\0')).zip(b.path.split('/').zip(e.path.split('/'))) {
                if x != y { break; }
                if p != q { return Err(boxes::TWICE); }
                same += 1;
            }
            if same == parts { return Err(boxes::TWICE); }
            let inside = same == before.split('\0').count();
            match b.what { boxes::What::Folder if !inside => return Err("it holds an empty folder"), boxes::What::Folder => {} _ if inside => return Err(boxes::MEET), _ => {} }
        }
        many.truncate(same + 1);
        if same < many.len() { many[same] += 1; if many[same] > FOLDER { return Err("there are too many files in one of its folders"); } }
        many.resize(parts, 1);
    }
    if names.last().is_some_and(|n| matches!(n.1.what, boxes::What::Folder)) { return Err("it holds an empty folder"); }
    Ok(())
}
/// What is in the packed file, by the place where it goes on the disk. Only for a file whose sum was right.
pub fn unpack(r: &Recipe, packed: &[u8]) -> Result<Files, String> {
    let wrong = |why: &str| format!("The packed file of {} can't be used: {why}.", r.name);
    let tar = if r.file.ends_with(".gz") { squeeze::gunzip(packed, LARGEST) } else { squeeze::unzstd(packed, LARGEST) }.map_err(wrong)?;
    let (all, end) = boxes::tar_until(&tar).map_err(|b| match b { boxes::Bad::Damaged(w) | boxes::Bad::Unsafe(w) | boxes::Bad::Unknown(w) => wrong(w) })?;
    // Two empty blocks or more end an archive. With less it was cut off, and what follows them nobody would ever see.
    if tar.len() - end < 1024 || tar.len() % 512 != 0 || tar[end..].iter().any(|b| *b != 0) { return Err(wrong("it doesn't end where its last file does")); }
    fit(&all).map_err(wrong)?;
    let mut files = Files::new();
    for e in all {
        match e.what {
            boxes::What::Folder => {}
            boxes::What::File(b) => if files.insert(format!("/apps/{}/{}/{}", r.id, r.version, e.path), b.to_vec()).is_some() { return Err(wrong(boxes::TWICE)); },
            boxes::What::Link(_) | boxes::What::Hard(_) => return Err(wrong("it holds a link")),
        }
    }
    if !files.contains_key(&r.start) { return Err(wrong("the program that starts it isn't in it")); }
    if let Some(at) = &r.icon {
        let b = files.get(&format!("/apps/{}/{}/{at}", r.id, r.version)).ok_or_else(|| wrong("its icon isn't in it"))?;
        let b = small(b).map_err(|e| wrong(&format!("its icon isn't a picture for the menu: {}", e.trim_end_matches('.'))))?;
        files.insert(format!("/apps/{}/Icon", r.id), b);
    }
    files.insert(format!("/apps/{}/App", r.id), r.told().into_bytes());
    Ok(files)
}
/// A picture as the menu draws it, in its own shape in the middle of a square. The kernel reads no pictures, so this is done here.
fn small(b: &[u8]) -> Result<Vec<u8>, String> {
    const MOST: u32 = 1024;
    if picture::size(b).is_some_and(|(w, h)| w > MOST || h > MOST) { return Err(format!("it has more than {MOST} dots on a side")); }
    let p = picture::read(b, (MOST * MOST * 4) as usize)?;
    if !p.whole { return Err(picture::DAMAGED.into()); }
    let (w, h, side) = (p.w as usize, p.h as usize, told::SIDE);
    let all = w.max(h);
    // Measured in parts of a dot, `side` to one of the picture's and `all` to one of the icon's, so that whole numbers are enough.
    let (left, top) = ((all - w) * side / 2, (all - h) * side / 2);
    // Which of the picture's dots lie under this one of the icon's, and how much of each.
    let under = |i: usize, off: usize, n: usize| {
        let (from, to) = (i * all, (i + 1) * all);
        (from.saturating_sub(off) / side..n).map(move |k| (k, (k * side + side + off).min(to).saturating_sub((k * side + off).max(from)))).take_while(move |(k, _)| k * side + off < to).filter(|u| u.1 > 0)
    };
    let mut out = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            // A dot counts for its colour as much as it can be seen.
            let (mut seen, mut c) = (0u64, [0u64; 3]);
            for (py, high) in under(y, top, h) { for (px, wide) in under(x, left, w) {
                let [b, g, r, a] = p.px[py * w + px].to_le_bytes();
                let much = (high * wide) as u64 * a as u64;
                seen += much;
                for (c, v) in c.iter_mut().zip([b, g, r]) { *c += much * v as u64; }
            } }
            let whole = (all * all) as u64;
            out.extend(if seen == 0 { [0; 4] } else { let [b, g, r] = c.map(|c| ((c + seen / 2) / seen) as u8); [b, g, r, ((seen + whole / 2) / whole) as u8] });
        }
    }
    Ok(out)
}

/// Why an app doesn't come along: it was never made here, or something about it is wrong.
#[derive(Debug)]
pub enum Lack { Missing(String), Wrong(String) }
/// The apps that have a recipe in this folder, in order.
pub fn names(apps: &Path) -> io::Result<Vec<String>> {
    let mut all = Vec::new();
    for e in fs::read_dir(apps)? { let e = e?; if e.path().join("recipe.toml").exists() { all.push(e.file_name().to_string_lossy().into_owned()); } }
    all.sort();
    Ok(all)
}
/// One app of this folder: its recipe, and its files for the disk.
pub fn find(apps: &Path, id: &str) -> Result<(Recipe, Files), Lack> {
    let at = format!("apps/{id}/recipe.toml");
    let text = fs::read_to_string(apps.join(id).join("recipe.toml")).map_err(|e| Lack::Wrong(format!("{at}: {e}")))?;
    let r = recipe(id, &text).map_err(|e| Lack::Wrong(format!("{at} can't be used: {e}.")))?;
    let packed = match fs::read(apps.join("built").join(&r.file)) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let how = [("build.sh", "makes it, which takes hours"), ("get.sh", "gets it")].iter().find(|h| apps.join(id).join(h.0).exists()).map_or(String::new(), |h| format!(" apps/{id}/{} {}.", h.0, h.1));
            return Err(Lack::Missing(format!("{} isn't here yet: apps/built/{} is missing.{how}", r.name, r.file)));
        }
        Err(e) => return Err(Lack::Wrong(format!("apps/built/{}: {e}", r.file))),
    };
    // Before anything in it is looked at.
    if sum(&packed).map_err(|e| Lack::Wrong(format!("The sum of apps/built/{} can't be made with sha256sum: {e}", r.file)))? != r.sum {
        return Err(Lack::Wrong(format!("apps/built/{} isn't the file that the recipe of {} names. It was changed, or built again.", r.file, r.name)));
    }
    let files = unpack(&r, &packed).map_err(Lack::Wrong)?;
    Ok((r, files))
}
/// The SHA-256 of these very bytes: they were read once, so nobody can put others in their place between the check and the use.
fn sum(b: &[u8]) -> io::Result<String> {
    let mut c = Command::new("sha256sum").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    c.stdin.take().unwrap().write_all(b)?;
    let out = c.wait_with_output()?;
    let text = String::from_utf8_lossy(&out.stdout);
    match text.split(' ').next() { Some(s) if out.status.success() && s.len() == 64 => Ok(s.into()), _ => Err(io::Error::other("it gave no sum")) }
}
