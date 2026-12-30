//! Checks that `docs/` agrees with itself, so that several people can build from it at once. Needs no QEMU.
use std::{collections::{BTreeMap, BTreeSet}, fs, path::{Path, PathBuf}};

const SECTIONS: [&str; 11] = ["Why", "In scope", "Out of scope", "Design", "Where it goes", "Contracts", "Stages", "Done when", "Tests", "Open questions", "Documents to write from"];
/// The files that most stages change. "What can be started now" names them, because two stages in one of them get in each other's way.
const SHARED: [&str; 8] = ["arch.rs", "desktop.rs", "fs.rs", "gui.rs", "mem.rs", "sock.rs", "sys.rs", "task.rs"];

struct Spec { file: String, text: String, status: String, needs: String, needed_by: String }
struct Row { line: String, file: String, needs: String }

fn root() -> &'static Path { Path::new(env!("CARGO_MANIFEST_DIR")) }
fn read(p: &str) -> String { fs::read_to_string(root().join(p)).unwrap_or_else(|e| panic!("{p}: {e}")) }

/// The number of a spec: two digits, or three from 100 on. Stages have one, years four.
fn number(w: &str) -> Option<u8> { (w.len() == 2 || w.len() == 3 && w.starts_with('1')).then(|| w.parse().ok()).flatten() }
/// Every such number standing by itself.
fn numbers(s: &str) -> BTreeSet<u8> { s.split(|c: char| !c.is_alphanumeric()).filter_map(number).collect() }
/// "37 to 45" means all of them.
fn with_ranges(s: &str) -> BTreeSet<u8> {
    let w: Vec<&str> = s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut all = numbers(s);
    for t in w.windows(3) { if let (Some(a), "to", Some(b)) = (number(t[0]), t[1], number(t[2])) { all.extend(a..=b); } }
    all
}
/// What has to be there before stage 1: the part before the first semicolon or full stop.
fn at_once(needs: &str) -> BTreeSet<u8> {
    let s = needs.split(';').next().unwrap().split(". ").next().unwrap();
    if s.trim().starts_with("nothing") || s.trim().starts_with("none") { BTreeSet::new() } else { with_ranges(s) }
}

fn field(text: &str, name: &str) -> String {
    let Some(at) = text.find(&format!("\n**{name}:**")) else { return String::new() };
    let rest = &text[at + name.len() + 6..];
    let end = [rest.find("\n\n"), rest.find("\n**")].into_iter().flatten().min().unwrap_or(rest.len());
    rest[..end].replace('\n', " ").trim().to_string()
}
fn section<'a>(text: &'a str, name: &str) -> &'a str {
    let Some(at) = text.find(&format!("\n## {name}")) else { return "" };
    let rest = &text[at + 4..];
    &rest[..rest.find("\n## ").unwrap_or(rest.len())]
}

fn specs() -> BTreeMap<u8, Spec> {
    let mut all = BTreeMap::new();
    for e in fs::read_dir(root().join("docs/specs")).unwrap() {
        let file = e.unwrap().file_name().into_string().unwrap();
        let Some(n) = file.split('-').next().and_then(number) else { continue };
        let text = read(&format!("docs/specs/{file}"));
        let f = |name| field(&text, name);
        let s = Spec { status: f("Status"), needs: f("Needs first"), needed_by: f("Needed by"), file: file.clone(), text };
        assert!(all.insert(n, s).is_none(), "two specs have the number {n:02}: {file}");
    }
    all
}
fn rows() -> BTreeMap<u8, Row> {
    let text = read("docs/ROADMAP.md");
    let mut all = BTreeMap::new();
    for l in text.lines().filter(|l| l.contains("](specs/")) {
        let c: Vec<&str> = l.split('|').map(str::trim).collect();
        let Some(n) = c.get(1).and_then(|n| n.parse().ok()) else { continue };
        let file = c[2].split("](specs/").nth(1).unwrap_or("").trim_end_matches(')').to_string();
        assert!(all.insert(n, Row { line: l.into(), file, needs: c[3].into() }).is_none(), "docs/ROADMAP.md has two rows for {n:02}");
    }
    all
}
fn done(r: &Row) -> bool { r.line.contains("**Built") }
fn check(wrong: Vec<String>) { assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n")); }

/// What people copy is what the tests run (`the_app_that_the_guide_shows`), and it stays small.
#[test]
fn the_guide_shows_the_app_that_runs() {
    let (guide, app) = (read("docs/EXTENDING.md"), read("system/userland/src/bin/to-do.rs"));
    let shown = section(&guide, "A desktop app").split("```rust\n").nth(1).and_then(|s| s.split("```").next()).expect("no app in it");
    assert!(shown == app, "the app in docs/EXTENDING.md isn't the one in to-do.rs");
    assert!(app.lines().count() <= 30, "the app has more than 30 lines");
}
#[test]
fn every_spec_has_its_parts() {
    let mut wrong = vec![];
    for (n, s) in specs() {
        if !s.text.starts_with(&format!("# {n:02}. ")) { wrong.push(format!("{}: the title doesn't start with its number", s.file)); }
        if s.status.is_empty() || s.needs.is_empty() { wrong.push(format!("{}: no Status or no Needs first", s.file)); }
        let mut from = 0;
        // Older specs have no list of documents.
        for name in &SECTIONS[..if n < 37 { 10 } else { 11 }] {
            match s.text[from..].find(&format!("\n## {name}")) { Some(at) => from += at + 1, None => wrong.push(format!("{}: \"## {name}\" is missing or in the wrong place", s.file)) }
        }
        if n >= 37 { for q in section(&s.text, "Open questions").split("\n- ").skip(1).filter(|q| !q.contains("Default")) {
            wrong.push(format!("{}: an open question without a default: {}", s.file, q.lines().next().unwrap_or("")));
        } }
    }
    check(wrong);
}

#[test]
fn tables_are_whole() {
    let mut wrong = vec![];
    for d in ["docs", "docs/specs"] {
        for p in fs::read_dir(root().join(d)).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "md")) {
            let mut code = false;
            for (n, l) in fs::read_to_string(&p).unwrap().lines().enumerate() {
                if l.trim_start().starts_with("```") { code = !code; }
                if !code && l.starts_with('|') && (l.trim_end().len() < 2 || !l.trim_end().ends_with('|')) { wrong.push(format!("{}:{}: a row of a table is broken", p.strip_prefix(root()).unwrap().display(), n + 1)); }
            }
        }
    }
    check(wrong);
}

/// A test that waits for a time instead of a state fails on a slow day, and nobody knows why (101). The number may fall and never rise: where only time will do, `Remote::pass` says why.
#[test]
fn tests_wait_for_states() {
    let n: usize = fs::read_dir(root().join("tests")).unwrap().map(|f| f.unwrap().path()).chain([root().join("tests/common/mod.rs")])
        .filter(|p| p.extension().is_some_and(|e| e == "rs") && !p.ends_with("docs.rs")).map(|p| fs::read_to_string(p).unwrap().matches("thread::sleep").count()).sum();
    assert!(n <= SLEEPS, "there are {n} places in tests/ that sleep, and there were {SLEEPS}");
    assert!(n + 5 > SLEEPS, "there are only {n} left: write that number down as SLEEPS");
}
const SLEEPS: usize = 145;
#[test]
fn links_lead_somewhere() {
    let mut files: Vec<PathBuf> = fs::read_dir(root()).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "md")).collect();
    for d in ["docs", "docs/specs"] { files.extend(fs::read_dir(root().join(d)).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "md"))); }
    let mut wrong = vec![];
    for f in files {
        for l in fs::read_to_string(&f).unwrap().split("](").skip(1) {
            let to = l.split([')', '#', ' ']).next().unwrap();
            if to.is_empty() || to.contains("://") || to.starts_with("mailto:") { continue; }
            if !f.parent().unwrap().join(to).exists() { wrong.push(format!("{}: the link to {to} leads nowhere", f.strip_prefix(root()).unwrap().display())); }
        }
    }
    check(wrong);
}

#[test]
fn the_roadmap_and_the_specs_say_the_same() {
    let (specs, rows, mut wrong) = (specs(), rows(), vec![]);
    for (n, s) in &specs {
        let Some(r) = rows.get(n) else { wrong.push(format!("docs/ROADMAP.md has no row for {}", s.file)); continue };
        if r.file != s.file { wrong.push(format!("docs/ROADMAP.md, row {n:02}, links to {} and not to {}", r.file, s.file)); }
        let (new, told) = (s.status.starts_with("Not built"), r.line.contains("**Built") || (r.line.contains("Stage") && r.line.contains(" built")));
        if new == told { wrong.push(format!("{}: the status is \"{}\", and the roadmap's row says something else", s.file, s.status)); }
        if with_ranges(&s.needs) != with_ranges(&r.needs) { wrong.push(format!("{}: needs \"{}\", but the roadmap says \"{}\"", s.file, s.needs, r.needs)); }
        else if at_once(&s.needs) != at_once(&r.needs) { wrong.push(format!("{}: before stage 1 it needs {:?}, but the roadmap says {:?} (the part before the first semicolon)", s.file, at_once(&s.needs), at_once(&r.needs))); }
        for m in with_ranges(&s.needs) { if m == *n || !specs.contains_key(&m) { wrong.push(format!("{}: needs {m:02}, which can't be", s.file)); } }
        if s.needed_by.starts_with("none") || s.needed_by.starts_with("nothing") { continue; }
        for m in with_ranges(s.needed_by.split(". ").next().unwrap()) {
            if !specs.get(&m).is_some_and(|o| with_ranges(&o.needs).contains(n)) { wrong.push(format!("{}: says {m:02} needs it, but {m:02} doesn't name it under Needs first", s.file)); }
        }
    }
    for n in rows.keys().filter(|n| !specs.contains_key(n)) { wrong.push(format!("docs/ROADMAP.md has a row for {n:02}, and there is no such spec")); }
    let status = read("docs/STATUS.md");
    let left = rows.values().filter(|r| !done(r)).count();
    for w in [format!("full list of {} parts", specs.len()), format!("The other {left} are not")] { if !status.contains(&w) { wrong.push(format!("docs/STATUS.md should say \"{w}\"")); } }
    check(wrong);
}

#[test]
fn nothing_waits_for_itself() {
    let mut left: BTreeMap<u8, BTreeSet<u8>> = specs().iter().map(|(n, s)| (*n, at_once(&s.needs))).collect();
    while let Some(n) = left.iter().find(|(_, needs)| needs.iter().all(|m| !left.contains_key(m))).map(|(n, _)| *n) { left.remove(&n); }
    assert!(left.is_empty(), "these specs wait for each other, or for one that does: {left:?}");
}

#[test]
fn shared_numbers_are_given_out_once() {
    let (road, specs, mut wrong) = (read("docs/ROADMAP.md"), specs(), vec![]);
    let mut calls = BTreeMap::new();
    for l in road.lines().filter(|l| l.trim().starts_with("| `0xA0")) {
        let c: Vec<&str> = l.split('|').map(|c| c.trim().trim_matches('`')).collect();
        let (n, spec) = (u32::from_str_radix(&c[1][2..], 16).unwrap(), c[3].parse::<u8>().unwrap());
        if calls.insert(n, c[2].to_string()).is_some() { wrong.push(format!("the call {n:#X} is given out twice")); }
        if !specs[&spec].text.to_uppercase().contains(&format!("0XA0{:02X}", n & 0xFF)) { wrong.push(format!("{} never names its call {}", specs[&spec].file, c[2])); }
    }
    let (first, last) = (*calls.keys().next().unwrap(), *calls.keys().last().unwrap());
    if first != 0xA00B || (last - first + 1) as usize != calls.len() { wrong.push(format!("the calls don't run from 0xA00B without a gap: {:X?}", calls.keys())); }
    if calls.values().collect::<BTreeSet<_>>().len() != calls.len() { wrong.push("two calls have the same name".into()); }
    for (p, t) in [("docs/ROADMAP.md", &road), ("AGENTS.md", &read("AGENTS.md"))] {
        let want = if p == "AGENTS.md" { format!("up to `0x{last:X}`") } else { format!("next free number after `0x{last:X}`") };
        if !t.contains(&want) { wrong.push(format!("{p} should say \"{want}\"")); }
    }
    // "`0xA01F` `REMOTE`" in a spec, and the constants already in the code.
    for s in specs.values() { for t in s.text.split("`0xA0").skip(1) {
        let Some(n) = t.get(..2).and_then(|h| u32::from_str_radix(h, 16).ok()).map(|n| 0xA000 | n) else { continue };
        if n < 0xA00B { continue; }
        let Some(name) = calls.get(&n) else { wrong.push(format!("{}: {n:#X} isn't in the roadmap's table", s.file)); continue };
        if let Some(told) = t.get(2..).and_then(|t| t.strip_prefix("` `")).and_then(|t| t.split(['`', '(']).next()) { if told != name { wrong.push(format!("{}: calls {n:#X} {told}, the roadmap {name}", s.file)); } }
    } }
    for l in read("system/userland/src/lib.rs").lines().filter(|l| l.contains("0xA0")) {
        let (Some(n), Some(name)) = (l.split("0xA0").nth(1).and_then(|h| u32::from_str_radix(h.get(..2)?, 16).ok()), l.split("const ").nth(1).and_then(|l| l.split(':').next())) else { continue };
        if calls.get(&(0xA000 | n)).is_some_and(|c| c != name.trim()) { wrong.push(format!("system/userland/src/lib.rs gives {:#X} to {name}, the roadmap to {}", 0xA000 | n, calls[&(0xA000 | n)])); }
    }
    let mut kinds = BTreeSet::new();
    for l in road.split("| Kind | Event | Spec |").nth(1).unwrap().lines().skip(2).take_while(|l| l.trim().starts_with('|')) {
        for k in l.split('|').nth(1).unwrap().split(',') { if !kinds.insert(k.trim().parse::<u8>().unwrap()) { wrong.push(format!("the window event {k} is given out twice")); } }
    }
    let list = road.split("**Permissions have one list of names**").nth(1).unwrap().split("Spec 51").next().unwrap().split(':').nth(1).unwrap().to_string();
    let mut names = BTreeSet::new();
    for name in list.split('`').skip(1).step_by(2) {
        if !names.insert(name) { wrong.push(format!("the permission {name} is listed twice")); }
        if !specs[&51].text.contains(&format!("`{name}`")) { wrong.push(format!("spec 51 doesn't say what {name} allows")); }
    }
    check(wrong);
    assert!(names.len() >= 16 && kinds.len() >= 12, "the lists in docs/ROADMAP.md have a new shape, so this test reads too little");
}

#[test]
fn files_to_change_are_there() {
    let (specs, mut wrong) = (specs(), vec![]);
    let table = |s: &Spec| section(&s.text, "Where it goes").lines().filter(|l| l.starts_with("| `")).map(|l| {
        let c: Vec<&str> = l.split('|').collect();
        (c[1].split('`').skip(1).step_by(2).map(String::from).collect::<Vec<_>>(), c[2].contains("**new**"))
    }).collect::<Vec<_>>();
    let new: BTreeSet<String> = specs.values().flat_map(&table).filter(|r| r.1).flat_map(|r| r.0).collect();
    for s in specs.values().filter(|s| s.status.starts_with("Not built")) { for (files, fresh) in table(s) { for f in files {
        // Names without a folder belong to the one before them; `<name>` stands for many.
        if fresh || !f.contains('/') || f.contains(['<', '*']) || root().join(&f).exists() || new.iter().any(|n| *n == f || n.starts_with(&f)) { continue; }
        wrong.push(format!("{}: {f} isn't there, and no spec makes it (is **new** missing?)", s.file));
    } } }
    check(wrong);
}

#[test]
fn what_can_be_started_is_listed() {
    let (road, specs, rows, mut wrong) = (read("docs/ROADMAP.md"), specs(), rows(), vec![]);
    let mut told = BTreeSet::new();
    for l in section(&road, "What can be started now").lines() {
        let c: Vec<&str> = l.split('|').map(str::trim).collect();
        let Some(n) = c.get(1).and_then(|n| n.parse::<u8>().ok()) else { continue };
        let Some(s) = specs.get(&n) else { wrong.push(format!("What can be started now: there is no spec {n:02}")); continue };
        told.insert(n);
        let place = section(&s.text, "Where it goes");
        let files: Vec<&str> = SHARED.into_iter().filter(|f| place.contains(&format!("/{f}`")) || place.contains(&format!("`{f}`"))).collect();
        let listed: Vec<&str> = c[3].split('`').skip(1).step_by(2).collect();
        if files != listed { wrong.push(format!("What can be started now, {n:02}: the spec changes {files:?}, the row says {listed:?}")); }
        if s.status.starts_with("Built") && !s.status.contains("not built") { wrong.push(format!("What can be started now: {n:02} is built, take its row out")); }
    }
    for (n, r) in rows.iter().filter(|(_, r)| !done(r)) {
        let waits: Vec<u8> = at_once(&specs[n].needs).into_iter().filter(|m| !done(&rows[m])).collect();
        match (waits.is_empty(), told.contains(n)) {
            (true, false) => wrong.push(format!("What can be started now leaves out {}", r.file)),
            (false, true) => wrong.push(format!("What can be started now: {n:02} still waits for {waits:?}")),
            _ => {}
        }
    }
    check(wrong);
}

#[test]
fn every_main_os_spec_has_a_check() {
    let main = read("docs/MAIN_OS.md");
    let checked: BTreeSet<u8> = main.split("\n## Gate ").skip(1).flat_map(|g| g.split("\n## ").next().unwrap().lines().filter(|l| l.starts_with('|')).filter_map(|l| l.trim_end_matches('|').rsplit('|').next()?.trim().parse().ok()).collect::<Vec<u8>>()).collect();
    check(specs().iter().filter(|(n, _)| **n >= 37 && !checked.contains(n)).map(|(_, s)| format!("docs/MAIN_OS.md has no check for {}", s.file)).collect());
}

/// Not a check. `cargo test --test docs what_to_build_next -- --ignored --nocapture` prints what can be started, and what would follow.
#[test]
#[ignore = "prints a plan, checks nothing"]
fn what_to_build_next() {
    let (specs, rows) = (specs(), rows());
    let waits: BTreeMap<u8, BTreeSet<u8>> = specs.iter().map(|(n, s)| (*n, at_once(&s.needs))).collect();
    // Everything that stands on `n` before its own stage 1, directly or through others.
    let above = |n: u8| { let mut all = BTreeSet::from([n]); loop { let more: Vec<u8> = waits.iter().filter(|(m, w)| !all.contains(m) && w.iter().any(|x| all.contains(x))).map(|(m, _)| *m).collect(); if more.is_empty() { return all.len() - 1; } all.extend(more); } };
    // Those that name `n` for any stage, such as 63, which nothing needs at once and ten need soon.
    let named = |n: u8| specs.values().filter(|s| with_ranges(&s.needs).contains(&n)).count();
    let mut there: BTreeSet<u8> = rows.iter().filter(|(_, r)| done(r)).map(|(n, _)| *n).collect();
    for wave in 1.. {
        let mut now: Vec<(usize, u8)> = waits.iter().filter(|(n, w)| !there.contains(n) && w.is_subset(&there)).map(|(n, _)| (above(*n), *n)).collect();
        if now.is_empty() { break; }
        now.sort_by_key(|(k, n)| (std::cmp::Reverse(*k), *n));
        println!("{}", if wave == 1 { "\nCan be started now. First number: specs that can't begin without it, through others too. Second: specs that name it for any stage.".into() } else { format!("\nWave {wave}, when everything above is built:") });
        for (k, n) in &now { println!("  {n:02}  {k:3} {:3}  {}", named(*n), specs[n].text.lines().next().unwrap().split_once(". ").unwrap().1); }
        there.extend(now.iter().map(|(_, n)| n));
    }
    println!("\nThis counts stage 1 only. docs/ROADMAP.md says which stage to begin with, and what outranks what.");
}
