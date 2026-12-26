//! The AXIOM desktop: windows, taskbar, launcher and the built-in apps.
use alloc::{collections::VecDeque, format, rc::Rc, string::{String, ToString}, vec, vec::Vec};
use core::cell::RefCell;
use crate::{log, arch::{self, Global}, exec::{self, Family}, fs, gfx::*, mem, ps2::{self, Event, Key}, task::{self, Proc}, term::Term, tty::{Screen, Tty}};

const TITLE: i32 = 34;
const BAR: i32 = 46;
const PANEL: u32 = 0x151C2F;
const RAISED: u32 = 0x212B45;
const EDGE: u32 = 0x35415F;
const TEXT: u32 = 0xE9EDF8;
const MUTED: u32 = 0x93A0BE;
const ACCENT: u32 = 0x5B8CFF;
const TEAL: u32 = 0x35D0BA;
const RED: u32 = 0xF2667A;

struct Item { name: String, dir: bool, size: u64, about: Option<exec::About> }
enum Body {
    Term { tty: Rc<Tty>, proc: Option<Rc<Proc>>, ended: bool, scroll: usize },
    Files { path: String, items: Vec<Item>, sel: usize, top: usize },
    Notes { path: String, lines: Vec<String>, x: usize, y: usize, top: usize, saved: bool },
    Monitor { sel: i32, last: u64 },
    About,
    Message { lines: Vec<String> },
    /// `asked`: when it was told that the person wants it closed. 0: it wasn't, or it has read that.
    Program { pid: i32, events: VecDeque<[u32; 6]>, asked: u64 },
    /// A question. `from` is the window it is about, which waits for the answer. Enter gives the marked button and
    /// Escape the last one.
    Ask { lines: Vec<String>, buttons: Vec<String>, mark: usize, from: Option<u64>, then: Then },
}
/// What the answer is for.
#[derive(Clone, Copy, PartialEq)]
enum Then { Close(u64), Stop(bool), Stuck(u64) }
struct Win { id: u64, title: String, x: i32, y: i32, w: i32, h: i32, body: Body, hidden: bool, face: Canvas, stale: bool, bare: bool }
#[derive(Clone, PartialEq)]
enum Do { Terminal, Files(String), Notes(String), Monitor, About, Run(String), Restart, Off }
enum Drag { No, Move(u64, i32, i32), Size(u64, i32, i32), Inside(u64) }
struct Desk {
    fb: *mut u32, stride: usize, bgr: bool, w: i32, h: i32, wall: Canvas, back: Canvas,
    wins: Vec<Win>, next: u64, mx: i32, my: i32, buttons: u8, drag: Drag, menu: Option<Vec<(String, Do)>>, dirty: bool, frame: u64,
    minute: u64, click: (u64, i32, i32), quiet: Vec<(Rc<Proc>, Rc<Tty>)>, queue: Vec<Do>,
}
static DESK: Global<Option<Desk>> = Global::new(None);
fn desk() -> &'static mut Desk { DESK.get().as_mut().expect("desktop not started") }

const POINTER: [&str; 19] = ["#", "##", "#.#", "#..#", "#...#", "#....#", "#.....#", "#......#", "#.......#", "#........#", "#.........#", "#......#####", "#...#..#", "#..##..#", "#.#  #..#", "##   #..#", "#     #..#", "      #..#", "       ##"];
fn wallpaper(w: i32, h: i32) -> Canvas {
    let mut c = Canvas::new(w, h);
    for y in 0..h { for x in 0..w {
        // Two soft lights over a deep blue ground, with a little grain against banding.
        let base = mix(0x101A33, 0x070B16, (y * 255 / h) as u32);
        let glow = |cx: i32, cy: i32, r: i32| { let d = ((x - cx) as i64).pow(2) + ((y - cy) as i64).pow(2); let v = 255 - (d * 255 / (r as i64).pow(2)).min(255); (v * v / 255) as u32 };
        let p = mix(base, 0x2E52B8, glow(w * 3 / 4, h / 5, h) * 150 / 255);
        let p = mix(p, 0x138A86, glow(w / 6, h, h * 3 / 4) * 120 / 255);
        c.px[(y * w + x) as usize] = mix(p, 0xFFFFFF, ((x * 7919 + y * 6271) ^ (x * y)) as u32 % 5);
    } }
    // The AXIOM mark: nested peaks.
    let (cx, cy) = (w / 2, h / 2 - 60);
    for k in 0..4 {
        let (s, col) = (90 - k * 22, mix(0x4B74E0, 0x35D0BA, k as u32 * 80));
        for t in 0..3 { c.line(cx - s, cy + s * 4 / 5 + t, cx, cy - s * 4 / 5 + t, mix(col, 0x0B1226, 90)); c.line(cx, cy - s * 4 / 5 + t, cx + s, cy + s * 4 / 5 + t, mix(col, 0x0B1226, 90)); }
    }
    c.centered(&BIG, 0, cy + 92, w, "AXIOM", 0x9DB4EE);
    c
}
pub fn init(fb: *mut u32, w: i32, h: i32, stride: usize, bgr: bool) {
    *DESK.get() = Some(Desk { fb, stride, bgr, w, h, wall: wallpaper(w, h), back: Canvas::new(w, h), wins: Vec::new(), next: 1, mx: w / 2, my: h / 2, buttons: 0, drag: Drag::No,
        menu: None, dirty: true, frame: 0, minute: 0, click: (0, 0, 0), quiet: Vec::new(), queue: Vec::new() });
}
/// Part of the start-up tree, so it has to be there before saved files are put back.
pub fn letter() {
    fs::put("/home/welcome.txt", b"Welcome to AXIOM.\n\nThis system runs programs made for different systems side by side.\n\n- Open Programs on the desktop to see what's on this disk.\n- Open Terminal to type commands: try  help\n- To add your own programs, put them in the project's\n  programs folder and build AXIOM again.\n\nTurn AXIOM off from its menu to keep your files. It says so if they can't be kept.\n".to_vec());
}
pub fn welcome() {
    desk().queue.push(Do::Files("/programs".into()));
}
pub fn screen_size() -> u64 { let d = desk(); (d.w as u64) << 32 | d.h as u64 }

// ---- called from programs ----
/// A program's window. With an owner it's a menu: no frame, placed at `x`, `y` in the owner.
pub fn win_create(title: &str, w: i32, h: i32, owner: u64, x: i32, y: i32) -> Result<u64, i32> {
    if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) { return Err(22); }
    let d = desk();
    if d.wins.len() > 60 { return Err(24); }
    let at = if owner != 0 { mine(owner).map(|o| (o.x + x, o.y + y)) } else { None };
    let id = d.open(title, w, h, Body::Program { pid: task::cur().proc.pid, events: VecDeque::new(), asked: 0 });
    if let Some((x, y)) = at { let (sw, sh) = (d.w, d.h - BAR); let n = d.wins.last_mut().unwrap(); (n.bare, n.x, n.y) = (true, x.clamp(0, (sw - w).max(0)), y.clamp(0, (sh - h).max(0))); }
    Ok(id)
}
fn mine(id: u64) -> Option<&'static mut Win> {
    let me = task::cur().proc.pid;
    desk().wins.iter_mut().find(|w| w.id == id && matches!(w.body, Body::Program { pid, .. } if pid == me))
}
pub fn win_bytes(id: u64) -> Result<usize, i32> { mine(id).map(|w| (w.w * w.h * 4) as usize).ok_or(9) }
pub fn win_paint(id: u64, px: &[u8]) -> Result<(), i32> {
    let w = mine(id).ok_or(9)?;
    for (p, c) in w.face.px.iter_mut().zip(px.chunks_exact(4)) { *p = u32::from_le_bytes([c[0], c[1], c[2], 0]); }
    desk().dirty = true;
    Ok(())
}
pub fn win_event(pid: i32) -> Option<[u32; 6]> {
    desk().wins.iter_mut().find_map(|w| match &mut w.body { Body::Program { pid: p, events, asked } if *p == pid => { let e = events.pop_front(); if e.is_some_and(|e| e[1] == 5) { *asked = 0; } e } _ => None })
}
pub fn win_size(id: u64, w: i32, h: i32) -> Result<(), i32> {
    if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) { return Err(22); }
    let n = mine(id).ok_or(9)?;
    (n.w, n.h, n.face) = (w, h, Canvas::new(w, h));
    desk().dirty = true;
    Ok(())
}
pub fn win_close(id: u64) { if mine(id).is_some() { desk().close(id); } }
pub fn win_title(id: u64, t: &str) { if let Some(w) = mine(id) { w.title = t.into(); desk().dirty = true; } }
pub fn program_gone(pid: i32) { let d = desk(); let n = d.wins.len(); d.wins.retain(|w| !matches!(w.body, Body::Program { pid: p, .. } if p == pid)); d.dirty |= n != d.wins.len(); }
pub fn message(title: &str, text: &str) {
    let d = desk();
    let lines = wrap(&UI, text, 400);
    let h = 84 + lines.len() as i32 * 22;
    d.open(title, 450, h, Body::Message { lines });
}

fn list(path: &str) -> Vec<Item> {
    let mut v: Vec<Item> = fs::lookup(path).map(|n| n.list()).unwrap_or_default().into_iter().filter(|(n, _)| !(path == "/programs" && n == "README.txt")).map(|(name, _)| {
        let full = fs::normalize(path, &name);
        let n = fs::lookup(&full).ok();
        let dir = n.as_ref().is_some_and(|n| n.is_dir());
        Item { dir, size: n.as_ref().map_or(0, |n| n.len()), about: n.filter(|n| n.is_file()).map(|n| n.with(|b| exec::identify(&name, b))), name }
    }).collect();
    v.sort_by_key(|i| (!i.dir, i.name.to_ascii_lowercase()));
    if path != "/" { v.insert(0, Item { name: "..".into(), dir: true, size: 0, about: None }); }
    v
}
fn size(n: u64) -> String { if n < 1024 { format!("{n} bytes") } else if n < 1 << 20 { format!("{} KB", n >> 10) } else { format!("{}.{} MB", n >> 20, (n >> 10 & 1023) * 10 / 1024) } }
fn badge(f: Family) -> (&'static str, u32) {
    match f { Family::Linux => ("LX", 0xF2B84B), Family::Windows => ("W", 0x4AA3FF), Family::Dos => ("C:", 0x8C9BC4), Family::Script => ("#!", 0x6FD69A), Family::Mac => ("mac", 0xB9C0D4), Family::Android => ("and", 0x8FD46A), Family::Other => ("?", 0xC58CF5), Family::Document => ("=", 0x5A6684) }
}
fn tile(g: &mut Canvas, x: i32, y: i32, s: i32, col: u32, label: &str) {
    g.round(x, y, s, s, s / 4, col, 255);
    g.round(x, y, s, s / 2, s / 4, 0xFFFFFF, 22);
    g.centered(if s > 24 { &BOLD } else { &UI }, x, y + (s - 20) / 2, s, label, 0x0D1424);
}
fn icon(g: &mut Canvas, x: i32, y: i32, d: &Do) {
    let col = match d { Do::Terminal => 0x2B3654, Do::Files(p) if p == "/programs" => TEAL, Do::Files(_) => 0xF2B84B, Do::Notes(_) => 0xC58CF5, Do::Monitor => 0x6FD69A, _ => ACCENT };
    g.round(x, y, 48, 48, 12, col, 255);
    g.round(x, y, 48, 24, 12, 0xFFFFFF, 20);
    let k = 0x0D1424;
    match d {
        Do::Terminal => { for t in 0..2 { g.line(x + 13, y + 16 + t, x + 21, y + 23 + t, TEAL); g.line(x + 21, y + 23 + t, x + 13, y + 30 + t, TEAL); } g.fill(x + 24, y + 31, 12, 2, TEXT); }
        Do::Files(p) if p == "/programs" => for i in 0..4 { g.round(x + 12 + i % 2 * 13, y + 12 + i / 2 * 13, 11, 11, 3, k, 255); },
        Do::Files(_) => { g.round(x + 11, y + 14, 12, 8, 2, k, 255); g.round(x + 11, y + 17, 26, 18, 3, k, 255); }
        Do::Notes(_) => for i in 0..4 { g.fill(x + 13, y + 14 + i * 6, if i == 3 { 13 } else { 22 }, 2, k); },
        Do::Monitor => { let p = [(11, 28), (18, 28), (22, 16), (27, 34), (31, 24), (37, 24)]; for w in p.windows(2) { for t in 0..2 { g.line(x + w[0].0, y + w[0].1 + t, x + w[1].0, y + w[1].1 + t, k); } } }
        _ => g.centered(&BOLD, x, y + 14, 48, "A", k),
    }
}
fn button(g: &mut Canvas, x: i32, y: i32, w: i32, label: &str, main: bool) {
    g.round(x, y, w, 30, 8, if main { ACCENT } else { RAISED }, 255);
    g.centered(&UI, x, y + 5, w, label, if main { 0xFFFFFF } else { TEXT });
}
/// Where the buttons of a question go: the place and the width of each.
fn buttons(w: i32, labels: &[String]) -> Vec<(i32, i32)> {
    let mut x = w - 20;
    let mut v: Vec<(i32, i32)> = labels.iter().rev().map(|l| { let b = (UI.width(l) + 32).max(84); x -= b + 10; (x + 10, b) }).collect();
    v.reverse();
    v
}
/// A file's name for a sentence, not too long to fit.
fn short(path: &str) -> String { let n = fs::split(path).1; if n.chars().count() > 40 { n.chars().take(37).chain("...".chars()).collect() } else { n.into() } }
const ICONS: [(&str, i32); 5] = [("Programs", 0), ("Terminal", 1), ("Files", 2), ("Notes", 3), ("Monitor", 4)];
fn icon_do(i: i32) -> Do { match i { 0 => Do::Files("/programs".into()), 1 => Do::Terminal, 2 => Do::Files("/home".into()), 3 => Do::Notes(String::new()), _ => Do::Monitor } }

impl Win {
    fn redraw(&mut self, focus: bool) {
        let (w, h) = (self.w, self.h);
        let g = &mut self.face;
        match &mut self.body {
            Body::Program { .. } => {}
            Body::Term { tty, scroll, .. } => if let Screen::Window(t) = &tty.screen { t.borrow().draw(g, *scroll, focus) },
            Body::Message { lines } => {
                g.fill(0, 0, w, h, PANEL);
                for (i, l) in lines.iter().enumerate() { g.text(&UI, 24, 20 + i as i32 * 22, l, TEXT); }
                button(g, w - 104, h - 46, 84, "OK", true);
            }
            Body::Ask { lines, buttons: labels, mark, .. } => {
                g.fill(0, 0, w, h, PANEL);
                for (i, l) in lines.iter().enumerate() { g.text(&UI, 24, 20 + i as i32 * 22, l, TEXT); }
                for (i, ((x, bw), l)) in buttons(w, labels).into_iter().zip(labels.iter()).enumerate() { button(g, x, h - 46, bw, l, i == *mark); }
            }
            Body::Files { path, items, sel, top } => {
                g.fill(0, 0, w, h, PANEL);
                g.fill(0, 0, w, 38, RAISED);
                g.text_clip(&BOLD, 16, 9, w - 32, if path == "/programs" { "Programs on this disk" } else { path }, TEXT);
                let rows = ((h - 38 - 92) / 34).max(1) as usize;
                if *sel < *top { *top = *sel; }
                if *sel >= *top + rows { *top = *sel + 1 - rows; }
                for (i, it) in items.iter().enumerate().skip(*top).take(rows) {
                    let y = 42 + (i - *top) as i32 * 34;
                    if i == *sel { g.round(6, y, w - 12, 32, 8, ACCENT, 70); }
                    let (l, c) = if it.dir { ("", 0xF2B84B) } else { it.about.as_ref().map_or(("=", EDGE), |a| badge(a.family)) };
                    let bad = it.about.as_ref().is_some_and(|a| a.problem.is_some() && a.family != Family::Document);
                    if it.dir { g.round(17, y + 6, 12, 8, 3, c, 255); g.round(17, y + 9, 26, 17, 4, c, 255); } else { tile(g, 16, y + 3, 26, if bad { mix(c, PANEL, 130) } else { c }, l); }
                    g.text_clip(&UI, 54, y + 6, w - 250, if it.name == ".." { "Up one folder" } else { &it.name }, if bad { MUTED } else { TEXT });
                    let kind = it.about.as_ref().map_or(if it.dir { "Folder".into() } else { String::new() }, |a| a.label.clone());
                    g.text_clip(&UI, w - 186, y + 6, 176, &kind, MUTED);
                }
                g.fill(0, h - 88, w, 88, 0x111729);
                g.fill(0, h - 88, w, 1, EDGE);
                if let Some(it) = items.get(*sel) {
                    let head = match &it.about { None => "Folder. Double-click to open.".to_string(), Some(a) if a.problem.is_none() => format!("Ready to run  -  {}, {}", a.label, size(it.size)), Some(a) if a.family == Family::Document => format!("{}, {}. Double-click to read.", a.label, size(it.size)), Some(a) => format!("Can't run yet  -  {}", a.label) };
                    let ok = it.about.as_ref().is_none_or(|a| a.problem.is_none() || a.family == Family::Document);
                    g.round(16, h - 72, 10, 10, 5, if ok { TEAL } else { RED }, 255);
                    g.text_clip(&BOLD, 34, h - 77, w - 44, &head, TEXT);
                    if let Some(p) = it.about.as_ref().and_then(|a| if a.family == Family::Document { None } else { a.problem.as_ref() }) {
                        for (i, l) in wrap(&UI, p, w - 50).iter().take(2).enumerate() { g.text(&UI, 34, h - 53 + i as i32 * 21, l, MUTED); }
                    }
                }
            }
            Body::Notes { path, lines, x, y, top, saved } => {
                g.fill(0, 0, w, h, PANEL);
                g.fill(0, 0, w, 38, RAISED);
                g.text_clip(&UI, 16, 9, w - 200, &format!("{path}{}", if *saved { "" } else { "  (not saved)" }), MUTED);
                button(g, w - 94, 4, 84, "Save", !*saved);
                let rows = ((h - 48) / 18).max(1) as usize;
                if *y < *top { *top = *y; }
                if *y >= *top + rows { *top = *y + 1 - rows; }
                let cols = ((w - 28) / 9).max(1) as usize;
                let left = (*x + 1).saturating_sub(cols);
                for (i, l) in lines.iter().enumerate().skip(*top).take(rows) {
                    let py = 44 + (i - *top) as i32 * 18;
                    for (k, c) in l.chars().skip(left).take(cols).enumerate() { g.glyph(&MONO, 14 + k as i32 * 9, py, c, TEXT); }
                    if i == *y { g.fill(14 + (*x - left) as i32 * 9, py + 1, 2, 16, ACCENT); }
                }
            }
            Body::Monitor { sel, .. } => {
                g.fill(0, 0, w, h, PANEL);
                let (free, total) = mem::usage();
                let used = total - free;
                g.text(&BOLD, 20, 14, "Memory", TEXT);
                let s = format!("{} of {} in use", size(used), size(total));
                g.text(&UI, w - 20 - UI.width(&s), 14, &s, MUTED);
                g.round(20, 40, w - 40, 12, 6, RAISED, 255);
                g.round(20, 40, ((w - 40) as u64 * used / total.max(1)).max(12) as i32, 12, 6, TEAL, 255);
                let up = arch::now_ns() / 1_000_000_000;
                g.text(&UI, 20, 60, &format!("On for {} min {} s", up / 60, up % 60), MUTED);
                let s = match crate::net::state() { (Some(a), i, o) => format!("Network: {}, {} in, {} out", crate::net::dotted(a), size(i), size(o)), _ => "No network".into() };
                g.text(&UI, w - 20 - UI.width(&s), 60, &s, MUTED);
                g.text(&BOLD, 20, 92, "Running programs", TEXT);
                let ps = task::procs();
                if ps.is_empty() { g.text(&UI, 20, 120, "Nothing is running.", MUTED); }
                for (i, p) in ps.iter().enumerate() {
                    let y = 118 + i as i32 * 28;
                    if y > h - 80 { break; }
                    if p.pid == *sel { g.round(12, y - 2, w - 24, 26, 7, ACCENT, 70); }
                    g.text_clip(&UI, 20, y, w - 230, &p.name(), TEXT);
                    let c = p.cpu_ns.get() / 10_000_000;
                    g.text(&UI, w - 200, y, &format!("{}.{:02} s", c / 100, c % 100), MUTED);
                    g.text(&UI, w - 100, y, &size(p.rss()), MUTED);
                }
                button(g, w - 144, h - 44, 124, "End program", false);
            }
            Body::About => {
                g.fill(0, 0, w, h, PANEL);
                for k in 0..4 { let s = 34 - k * 8; for t in 0..2 { let c = mix(ACCENT, TEAL, k as u32 * 80); g.line(w / 2 - s, 60 + s * 4 / 5 + t, w / 2, 60 - s * 4 / 5 + t, c); g.line(w / 2, 60 - s * 4 / 5 + t, w / 2 + s, 60 + s * 4 / 5 + t, c); } }
                g.centered(&BIG, 0, 100, w, "AXIOM", TEXT);
                g.centered(&UI, 0, 152, w, "Version 0.1  -  its own kernel, written from scratch in Rust", MUTED);
                for (i, (c, l, t)) in [(0xF2B84B, "LX", "Linux programs: 64-bit command-line programs"), (0x4AA3FF, "W", "Windows programs: simple 64-bit programs"), (0x8C9BC4, "C:", "DOS programs: 16-bit .com and .exe"), (0x5A6684, "...", "macOS and Android: planned for later")].iter().enumerate() {
                    let y = 192 + i as i32 * 34;
                    tile(g, 50, y, 26, *c, l);
                    g.text(&UI, 90, y + 3, t, TEXT);
                }
            }
        }
        self.stale = false;
    }
}

impl Desk {
    fn open(&mut self, title: &str, w: i32, h: i32, body: Body) -> u64 {
        let id = self.next;
        self.next += 1;
        let k = (id % 7) as i32 * 26;
        let x = ((self.w - w) / 2 + k - 60).clamp(0, (self.w - w).max(0));
        let y = ((self.h - BAR - h) / 2 + k - 50).clamp(TITLE + 4, (self.h - BAR - h - 4).max(TITLE + 4));
        self.wins.push(Win { id, title: title.into(), x, y, w, h, body, hidden: false, face: Canvas::new(w, h), stale: true, bare: false });
        self.dirty = true;
        id
    }
    fn close(&mut self, id: u64) {
        let Some(i) = self.wins.iter().position(|w| w.id == id) else { return };
        let w = self.wins.remove(i);
        if let Body::Term { tty, proc, .. } = &w.body {
            tty.close();
            if let Some(p) = proc { for q in task::procs() { if q.sid.get() == p.pid || q.pid == p.pid { task::signal_proc(&q, 9); } } }
        }
        self.dirty = true;
    }
    /// Closes a window because a person wants that. One with something to lose asks first, and a program decides itself.
    fn ask_close(&mut self, id: u64) {
        let Some(w) = self.wins.iter_mut().find(|w| w.id == id) else { return };
        match &mut w.body {
            Body::Ask { buttons, .. } => { let last = buttons.len() - 1; self.answer(id, last) }
            Body::Notes { path, saved: false, .. } => { let t = format!("{} has changes that aren't saved.", short(path)); self.ask("Notes", &t, &["Save", "Don't save", "Cancel"], 0, Some(id), Then::Close(id)) }
            Body::Program { pid, .. } => {
                // A menu isn't what they mean, but the window it belongs to.
                let pid = *pid;
                if let Some(w) = self.wins.iter_mut().rev().find(|w| if w.bare { false } else { w.id == id || matches!(w.body, Body::Program { pid: p, .. } if p == pid) })
                    && let Body::Program { events, asked, .. } = &mut w.body && *asked == 0 { *asked = arch::now_ns(); events.push_back([w.id as u32, 5, 0, 0, 0, 0]); }
            }
            _ => self.close(id),
        }
    }
    /// Opens a question in place of an older one about the same thing.
    fn ask(&mut self, title: &str, text: &str, labels: &[&str], mark: usize, from: Option<u64>, then: Then) {
        log!("[axiom] question: {text}");
        self.wins.retain(|w| !matches!(w.body, Body::Ask { from: f, .. } if f == from));
        let lines = wrap(&UI, text, 400);
        let h = 84 + lines.len() as i32 * 22;
        let id = self.open(title, 450, h, Body::Ask { lines, buttons: labels.iter().map(|l| l.to_string()).collect(), mark, from, then });
        self.raise(id);
    }
    fn answer(&mut self, id: u64, n: usize) {
        let Some(Body::Ask { then, .. }) = self.wins.iter().find(|w| w.id == id).map(|w| &w.body) else { return };
        let then = *then;
        self.close(id);
        match (then, n) {
            (Then::Close(w), 0) => { self.save(w); self.close(w) }
            (Then::Close(w), 1) => self.close(w),
            (Then::Stop(restart), 0) => { for id in self.unsaved() { self.save(id); } self.stop(restart) }
            (Then::Stop(restart), 1) => self.stop(restart),
            (Then::Stuck(w), n) => if let Some(Body::Program { pid, asked, .. }) = self.wins.iter_mut().find(|x| x.id == w).map(|w| &mut w.body) {
                if n == 0 { if let Some(p) = task::proc(*pid) { task::signal_proc(&p, 9); } } else { *asked = arch::now_ns(); }
            },
            _ => {}
        }
    }
    /// The windows with text that isn't in a file yet.
    fn unsaved(&self) -> Vec<u64> { self.wins.iter().filter(|w| matches!(w.body, Body::Notes { saved: false, .. })).map(|w| w.id).collect() }
    fn ask_stop(&mut self, restart: bool) {
        let mut names: Vec<String> = self.wins.iter().filter_map(|w| match &w.body { Body::Notes { path, saved: false, .. } => Some(short(path)), _ => None }).collect();
        if names.is_empty() { return self.stop(restart); }
        if names.len() > 6 { let more = names.len() - 5; names.truncate(5); names.push(format!("and {more} more")); }
        self.ask(if restart { "Restart" } else { "Turn off" }, &format!("Notes has changes that aren't saved: {}.", names.join(", ")), &["Save all", if restart { "Restart anyway" } else { "Turn off anyway" }, "Cancel"], 0, None, Then::Stop(restart));
    }
    fn stop(&mut self, restart: bool) { if crate::save::may_stop() { crate::power(restart) } }
    /// Brings a window to the front. A question and the window it is about come together, the question on top.
    fn raise(&mut self, id: u64) {
        let from = self.wins.iter().find(|w| w.id == id).and_then(|w| match w.body { Body::Ask { from, .. } => from, _ => None });
        for id in from { self.lift(id); }
        self.lift(id);
        if let Some(q) = self.question(id) { self.lift(q); }
    }
    /// The question about this window that waits for an answer.
    fn question(&self, id: u64) -> Option<u64> { self.wins.iter().find(|w| matches!(w.body, Body::Ask { from: Some(f), .. } if f == id)).map(|w| w.id) }
    fn lift(&mut self, id: u64) {
        if let Some(i) = self.wins.iter().position(|w| w.id == id) {
            if let Some(l) = self.wins.last_mut() { l.stale = true; }
            let mut w = self.wins.remove(i);
            w.hidden = false;
            w.stale = true;
            self.wins.push(w);
            self.dirty = true;
        }
    }
    fn focused(&self) -> Option<u64> { self.wins.iter().rev().find(|w| !w.hidden).map(|w| w.id) }
    fn terminal(&mut self, path: &str, args: &[String], cwd: &str, title: &str) {
        let (cols, rows) = (88, 26);
        let tty = Tty::new(Screen::Window(RefCell::new(Term::new(cols, rows))), cols as u16, rows as u16);
        match task::spawn(path, args, cwd, &tty) {
            Ok(p) => { self.open(title, cols as i32 * 9 + 12, rows as i32 * 18 + 8, Body::Term { tty, proc: Some(p), ended: false, scroll: 0 }); }
            Err(e) => message(title, &e),
        }
    }
    fn run(&mut self, path: &str) {
        let (dir, name) = fs::split(path);
        let Ok(n) = fs::lookup(path) else { return };
        let a = n.with(|b| exec::identify(name, b));
        match a.problem {
            Some(_) if a.family == Family::Document && n.with(|b| core::str::from_utf8(b).is_ok()) => self.act(Do::Notes(path.into())),
            Some(p) => message(&format!("{name} can't run yet"), &format!("{}. {p}", a.label)),
            None if a.gui => {
                let tty = Tty::new(Screen::Window(RefCell::new(Term::new(400, 40))), 400, 40);
                match task::spawn(path, &[], dir, &tty) { Ok(p) => self.quiet.push((p, tty)), Err(e) => message(name, &e) }
            }
            None => self.terminal(path, &[], dir, name),
        }
    }
    fn act(&mut self, d: Do) {
        match d {
            Do::Terminal => self.terminal("/axiom/shell", &[], "/home", "Terminal"),
            Do::Files(p) => { let items = list(&p); self.open(if p == "/programs" { "Programs" } else { "Files" }, 620, 470, Body::Files { path: p, items, sel: 0, top: 0 }); }
            Do::Notes(p) => {
                let path = if p.is_empty() { "/home/notes.txt".into() } else { p };
                // Each line takes more room here than in the file. An empty window would be worse: saving it would lose the file.
                if let Ok(n) = fs::lookup(&path) && (n.len() > 4 << 20 || crate::mem::tight(n.len() as usize * 64)) { return message("Notes can't open this file", &format!("{path} is too big. Notes opens files of up to 4 MB, when enough memory is free.")); }
                let t = fs::lookup(&path).map(|n| String::from_utf8_lossy(&n.to_vec()).replace('\t', "    ").replace('\r', "")).unwrap_or_default();
                let lines = t.strip_suffix('\n').unwrap_or(&t).split('\n').map(|s| s.to_string()).collect();
                self.open("Notes", 640, 440, Body::Notes { path, lines, x: 0, y: 0, top: 0, saved: true });
            }
            Do::Monitor => { self.open("Monitor", 480, 420, Body::Monitor { sel: 0, last: 0 }); }
            Do::About => { self.open("About AXIOM", 480, 350, Body::About); }
            Do::Run(p) => self.run(&p),
            Do::Restart | Do::Off => self.ask_stop(matches!(d, Do::Restart)),
        }
    }
    fn menu_items(&self) -> Vec<(String, Do)> {
        let mut v: Vec<(String, Do)> = vec![("Terminal".into(), Do::Terminal), ("Programs".into(), Do::Files("/programs".into())), ("Files".into(), Do::Files("/home".into())), ("Notes".into(), Do::Notes(String::new())), ("Monitor".into(), Do::Monitor), ("About AXIOM".into(), Do::About)];
        for i in list("/programs") { if i.about.as_ref().is_some_and(|a| a.problem.is_none()) && v.len() < 16 { v.push((i.name.clone(), Do::Run(format!("/programs/{}", i.name)))); } }
        v.push(("Restart".into(), Do::Restart));
        v.push(("Turn off".into(), Do::Off));
        v
    }
    fn menu_box(&self) -> (i32, i32, i32, i32) { let n = self.menu.as_ref().map_or(0, |m| m.len()) as i32; let h = n * 32 + 20; (8, self.h - BAR - h - 8, 250, h) }
    fn task_x(&self, i: usize) -> (i32, i32) { let n = self.wins.len().max(1) as i32; let w = ((self.w - 116 - 150) / n).min(170); (116 + i as i32 * w, w - 6) }
    /// Taskbar order stays put while windows change places on screen.
    fn by_age(&self) -> Vec<u64> { let mut v: Vec<u64> = self.wins.iter().map(|w| w.id).collect(); v.sort(); v }

    fn click(&mut self, right: bool) {
        let (x, y) = (self.mx, self.my);
        let now = arch::now_ns();
        let double = now - self.click.0 < 450_000_000 && (x - self.click.1).abs() < 6 && (y - self.click.2).abs() < 6;
        self.click = if double { (0, 0, 0) } else { (now, x, y) };
        self.dirty = true;
        if let Some(m) = self.menu.take() {
            self.menu = Some(m);
            let (bx, by, bw, bh) = self.menu_box();
            let m = self.menu.take().unwrap();
            if x >= bx && x < bx + bw && y >= by + 10 && y < by + bh - 10 { if let Some((_, d)) = m.into_iter().nth(((y - by - 10) / 32) as usize) { self.queue.push(d); } return; }
            if y >= self.h - BAR && x < 110 { return; }
        }
        if y >= self.h - BAR {
            if x < 110 { self.menu = Some(self.menu_items()); return; }
            for (i, id) in self.by_age().into_iter().enumerate() {
                let (bx, bw) = self.task_x(i);
                if x >= bx && x < bx + bw {
                    if self.focused() == Some(id) { if let Some(w) = self.wins.iter_mut().find(|w| w.id == id && !matches!(w.body, Body::Ask { .. })) { w.hidden = true; } if let Some(w) = self.wins.iter_mut().rev().find(|w| !w.hidden) { w.stale = true; } } else { self.raise(id); }
                }
            }
            return;
        }
        // A click beside an open program menu only closes the menu.
        if let Some(w) = self.wins.last_mut() && w.bare && !(x >= w.x && x < w.x + w.w && y >= w.y && y < w.y + w.h) && let Body::Program { events, .. } = &mut w.body { events.push_back([w.id as u32, 8, (x - w.x) as u32, (y - w.y) as u32, 0, 0]); return; }
        let hit = self.wins.iter().rev().find(|w| !w.hidden && x >= w.x - 4 && x < w.x + w.w + 4 && y >= w.y - TITLE && y < w.y + w.h + 4).map(|w| w.id);
        let Some(id) = hit else {
            for (_, i) in ICONS { let (ix, iy) = (24, 24 + i * 92); if x >= ix - 10 && x < ix + 68 && y >= iy - 6 && y < iy + 76 && double { self.queue.push(icon_do(i)); } }
            return;
        };
        self.raise(id);
        // A window with a question waits for the answer.
        if self.question(id).is_some() { return; }
        let w = self.wins.last_mut().unwrap();
        let (lx, ly) = (x - w.x, y - w.y);
        if ly < 0 {
            if lx >= w.w - 34 { self.ask_close(id); }
            else if lx >= w.w - 66 && !matches!(w.body, Body::Ask { .. }) { w.hidden = true; }
            else { self.drag = Drag::Move(id, lx, ly); }
            return;
        }
        let sizable = !matches!(w.body, Body::Program { .. } | Body::Message { .. } | Body::Ask { .. } | Body::About);
        if sizable && lx > w.w - 14 && ly > w.h - 14 { self.drag = Drag::Size(id, w.w - lx, w.h - ly); return; }
        self.drag = Drag::Inside(id);
        let (ww, hh) = (w.w, w.h);
        match &mut w.body {
            Body::Program { events, .. } => events.push_back([id as u32, 3, lx as u32, ly as u32, if right { 2 } else { 1 }, double as u32]),
            Body::Message { .. } => if lx > ww - 104 && ly > hh - 50 { self.close(id) },
            Body::Ask { buttons: labels, .. } => if (hh - 46..hh - 16).contains(&ly) && let Some(n) = buttons(ww, labels).iter().position(|(x, w)| (*x..x + w).contains(&lx)) { self.answer(id, n) },
            Body::Files { items, sel, top, .. } => {
                let rows = ((hh - 130) / 34).max(1);
                if ly >= 42 && ly < 42 + rows * 34 { let i = *top + ((ly - 42) / 34) as usize; if i < items.len() { *sel = i; if double { self.enter(id); } } }
            }
            Body::Notes { lines, x, y, top, .. } => {
                if ly < 38 { if lx > ww - 94 { self.save(id) } }
                else { *y = (*top + ((ly - 44).max(0) / 18) as usize).min(lines.len() - 1); *x = (((lx - 10).max(0)) / 9).min(lines[*y].chars().count() as i32) as usize; }
            }
            Body::Monitor { sel, .. } => {
                if ly > hh - 46 && lx > ww - 146 { if let Some(p) = task::proc(*sel) { task::signal_proc(&p, 9); } }
                else if ly >= 116 { if let Some(p) = task::procs().get(((ly - 116) / 28) as usize) { *sel = p.pid; } }
            }
            _ => {}
        }
    }
    fn enter(&mut self, id: u64) {
        let Some(w) = self.wins.iter_mut().find(|w| w.id == id) else { return };
        let Body::Files { path, items, sel, top } = &mut w.body else { return };
        let Some(it) = items.get(*sel) else { return };
        let full = fs::normalize(path, &it.name);
        if it.dir { let from = path.clone(); *items = list(&full); *top = 0; *sel = items.iter().position(|i| fs::normalize(&full, &i.name) == from).unwrap_or(0); w.title = if full == "/programs" { "Programs".into() } else { "Files".into() }; *path = full; w.stale = true; }
        else { self.queue.push(Do::Run(full)); }
    }
    fn save(&mut self, id: u64) {
        let Some(w) = self.wins.iter_mut().find(|w| w.id == id) else { return };
        if let Body::Notes { path, lines, saved, .. } = &mut w.body { fs::put(path, (lines.join("\n") + "\n").into_bytes()); *saved = true; w.stale = true; }
    }
    fn mouse(&mut self, abs: bool, x: i32, y: i32, b: u8, wheel: i32) {
        let old = (self.mx, self.my);
        (self.mx, self.my) = if abs { ((x as i64 * self.w as i64 / 65535) as i32, (y as i64 * self.h as i64 / 65535) as i32) } else { (self.mx + x, self.my + y) };
        (self.mx, self.my) = (self.mx.clamp(0, self.w - 1), self.my.clamp(0, self.h - 1));
        let moved = old != (self.mx, self.my);
        let was = core::mem::replace(&mut self.buttons, b);
        self.dirty |= moved || was != b;
        let (mx, my, bar) = (self.mx, self.my, self.h - BAR);
        if moved {
            match self.drag {
                Drag::Move(id, dx, dy) => if let Some(w) = self.wins.iter_mut().find(|w| w.id == id) { w.x = mx - dx; w.y = (my - dy).clamp(TITLE, bar - 4); },
                Drag::Size(id, dx, dy) => if let Some(w) = self.wins.iter_mut().find(|w| w.id == id) {
                    w.w = (mx - w.x + dx).clamp(320, 3000);
                    w.h = (my - w.y + dy).clamp(220, 2000);
                    if let Body::Term { tty, proc, .. } = &w.body && let Screen::Window(t) = &tty.screen {
                        let (c, r) = (((w.w - 12) / 9) as usize, ((w.h - 8) / 18) as usize);
                        t.borrow_mut().resize(c, r);
                        tty.size.set((r as u16, c as u16));
                        if proc.is_some() { task::signal_group(tty.pgrp.get(), 28); }
                    }
                    w.face = Canvas::new(w.w, w.h);
                    w.stale = true;
                },
                _ => {
                    let inside = if let Drag::Inside(id) = self.drag { Some(id) } else { None };
                    let top = self.wins.iter_mut().rev().find(|w| !w.hidden && (inside == Some(w.id) || inside.is_none() && mx >= w.x && mx < w.x + w.w && my >= w.y - TITLE && my < w.y + w.h));
                    if let Some(w) = top && let Body::Program { events, .. } = &mut w.body && (inside.is_some() || my >= w.y) {
                        let e = [w.id as u32, 2, (mx - w.x) as u32, (my - w.y) as u32, b as u32, 0];
                        // Only the latest position matters to a program that is behind.
                        match events.back_mut() { Some(l) if l[1] == 2 => *l = e, _ => if events.len() < 256 { events.push_back(e) } }
                    }
                }
            }
        }
        if b & 1 != 0 && was & 1 == 0 { self.click(false); }
        if b & 2 != 0 && was & 2 == 0 { self.click(true); }
        if was & 3 != 0 && b & 3 == 0 {
            if let Drag::Inside(id) = self.drag && let Some(w) = self.wins.iter_mut().find(|w| w.id == id) && let Body::Program { events, .. } = &mut w.body {
                events.push_back([id as u32, 4, (mx - w.x) as u32, (my - w.y) as u32, if was & 2 != 0 { 2 } else { 1 }, 0]);
            }
            self.drag = Drag::No;
        }
        if wheel != 0 && let Some(w) = self.wins.iter_mut().rev().find(|w| !w.hidden && mx >= w.x && mx < w.x + w.w && my >= w.y && my < w.y + w.h) {
            w.stale = true;
            self.dirty = true;
            match &mut w.body {
                Body::Term { tty, scroll, .. } => if let Screen::Window(t) = &tty.screen { *scroll = (*scroll as i32 - wheel * 3).clamp(0, t.borrow().back.len() as i32) as usize },
                Body::Files { items, sel, .. } => *sel = (*sel as i32 + wheel).clamp(0, items.len() as i32 - 1) as usize,
                Body::Notes { lines, x, y, .. } => { *y = (*y as i32 + wheel * 3).clamp(0, lines.len() as i32 - 1) as usize; *x = (*x).min(lines[*y].chars().count()) }
                Body::Program { events, .. } => events.push_back([w.id as u32, 7, wheel as u32, 0, 0, 0]),
                _ => {}
            }
        }
    }
    fn key(&mut self, k: Key) {
        if k.down { self.dirty = true; }
        if k.down && k.alt && k.code == 0x0F { if let Some(w) = self.wins.first() { let id = w.id; self.raise(id); } return; }
        if k.down && k.alt && k.code == 0x3E { if let Some(id) = self.focused() { self.ask_close(id); } return; }
        if k.down && k.ctrl && k.alt && k.code == 0x14 { self.queue.push(Do::Terminal); return; }
        if k.down && self.menu.is_some() { self.menu = None; return; }
        let Some(id) = self.focused() else { return };
        let w = self.wins.iter_mut().find(|w| w.id == id).unwrap();
        if let Body::Program { events, .. } = &mut w.body {
            if events.len() < 256 { events.push_back([id as u32, if k.down { 1 } else { 6 }, k.code as u32, k.ch as u32, k.shift as u32 | (k.ctrl as u32) << 1 | (k.alt as u32) << 2, 0]); }
            return;
        }
        if !k.down { return; }
        w.stale = true;
        let step = |v: usize, max: usize, up: usize, down: usize| match k.code { ps2::UP => v.saturating_sub(1), ps2::DOWN => (v + 1).min(max), ps2::PGUP => v.saturating_sub(up), ps2::PGDN => (v + down).min(max), _ => v };
        match &mut w.body {
            Body::Term { tty, ended, scroll, .. } => {
                if *ended { self.close(id); return; }
                let app = matches!(&tty.screen, Screen::Window(t) if t.borrow().app_keys);
                if k.shift && matches!(k.code, ps2::PGUP | ps2::PGDN) && let Screen::Window(t) = &tty.screen {
                    *scroll = if k.code == ps2::PGUP { (*scroll + 12).min(t.borrow().back.len()) } else { scroll.saturating_sub(12) };
                    return;
                }
                *scroll = 0;
                let arrow = |c: u8| [27, if app { b'O' } else { b'[' }, c];
                match k.code {
                    ps2::UP => tty.input(&arrow(b'A')), ps2::DOWN => tty.input(&arrow(b'B')), ps2::RIGHT => tty.input(&arrow(b'C')), ps2::LEFT => tty.input(&arrow(b'D')),
                    ps2::HOME => tty.input(&arrow(b'H')), ps2::END => tty.input(&arrow(b'F')), ps2::PGUP => tty.input(b"\x1b[5~"), ps2::PGDN => tty.input(b"\x1b[6~"),
                    ps2::DEL => tty.input(b"\x1b[3~"), ps2::INS => tty.input(b"\x1b[2~"),
                    c @ 0x3B..=0x3E => tty.input(&[27, b'O', b'P' + c - 0x3B]),
                    c @ 0x3F..=0x44 => tty.input([&b"\x1b[15~"[..], b"\x1b[17~", b"\x1b[18~", b"\x1b[19~", b"\x1b[20~", b"\x1b[21~"][c as usize - 0x3F]),
                    _ if k.ch != 0 || k.ctrl && k.code == 0x39 => { if k.alt { tty.input(&[27]); } tty.input(&[k.ch]) }
                    _ => {}
                }
            }
            Body::Message { .. } => if matches!(k.ch, b'\r' | 27 | b' ') { self.close(id) },
            Body::Ask { buttons, mark, .. } => {
                let (n, m) = (buttons.len(), *mark);
                match (k.code, k.ch) { (_, b'\r') => self.answer(id, m), (_, 27) => self.answer(id, n - 1), (ps2::LEFT, _) => *mark = (m + n - 1) % n, (ps2::RIGHT, _) => *mark = (m + 1) % n, (_, b'\t') => *mark = (m + if k.shift { n - 1 } else { 1 }) % n, _ => {} }
            }
            Body::Files { items, sel, path, .. } => {
                *sel = step(*sel, items.len().saturating_sub(1), 10, 10);
                if k.ch == b'\r' { self.enter(id) } else if k.ch == 0x7F && path != "/" { *sel = 0; self.enter(id) }
                else if k.ch.is_ascii_alphanumeric() && let Some(i) = items.iter().position(|i| i.name.to_ascii_lowercase().as_bytes()[0] == k.ch.to_ascii_lowercase()) { *sel = i; }
            }
            Body::Notes { lines, x, y, saved, .. } => {
                let at = |l: &str, x: usize| l.char_indices().nth(x).map_or(l.len(), |c| c.0);
                match (k.code, k.ch) {
                    (_, 19) => { self.save(id); return }
                    (ps2::LEFT, _) => if *x > 0 { *x -= 1 } else if *y > 0 { *y -= 1; *x = lines[*y].chars().count() },
                    (ps2::RIGHT, _) => if *x < lines[*y].chars().count() { *x += 1 } else if *y + 1 < lines.len() { *y += 1; *x = 0 },
                    (ps2::HOME, _) => *x = 0,
                    (ps2::END, _) => *x = lines[*y].chars().count(),
                    (_, b'\r') => { let i = at(&lines[*y], *x); let t = lines[*y].split_off(i); lines.insert(*y + 1, t); *y += 1; *x = 0; *saved = false }
                    (_, 0x7F) => { if *x > 0 { let i = at(&lines[*y], *x - 1); lines[*y].remove(i); *x -= 1; } else if *y > 0 { let l = lines.remove(*y); *y -= 1; *x = lines[*y].chars().count(); lines[*y] += &l; } *saved = false }
                    (ps2::DEL, _) => { let i = at(&lines[*y], *x); if i < lines[*y].len() { lines[*y].remove(i); } else if *y + 1 < lines.len() { let l = lines.remove(*y + 1); lines[*y] += &l; } *saved = false }
                    (_, b'\t') => { let i = at(&lines[*y], *x); lines[*y].insert_str(i, "    "); *x += 4; *saved = false }
                    (_, c @ 32..=126) => { let i = at(&lines[*y], *x); lines[*y].insert(i, c as char); *x += 1; *saved = false }
                    _ => { *y = step(*y, lines.len() - 1, 20, 20); *x = (*x).min(lines[*y].chars().count()) }
                }
            }
            _ => {}
        }
    }

    fn paint(&mut self) {
        let focus = self.focused();
        for w in &mut self.wins { if w.stale && !w.hidden { w.redraw(focus == Some(w.id)); } }
        let g = &mut self.back;
        g.px.copy_from_slice(&self.wall.px);
        for (label, i) in ICONS { let y = 24 + i * 92; icon(g, 24, y, &icon_do(i)); g.centered(&UI, 1, y + 53, 96, label, 0x05080F); g.centered(&UI, 0, y + 52, 96, label, TEXT); }
        let front = self.wins.iter().rev().find(|w| !w.hidden && !w.bare).map(|w| w.id);
        for w in self.wins.iter().filter(|w| !w.hidden) {
            if w.bare { for i in 0..6 { g.round(w.x - 6 + i, w.y - 4 + i, w.w + 12 - 2 * i, w.h + 12 - 2 * i, 10 - i, 0, 20); } g.blit(&w.face, w.x, w.y); continue; }
            let on = front == Some(w.id);
            for i in 0..8 { g.round(w.x - 8 + i, w.y - TITLE - 4 + i, w.w + 16 - 2 * i, w.h + TITLE + 16 - 2 * i, 16 - i, 0, if on { 16 } else { 8 }); }
            g.round(w.x - 1, w.y - TITLE, w.w + 2, w.h + TITLE + 1, 10, if on { 0x1C2640 } else { 0x161D30 }, 255);
            g.text_clip(&BOLD, w.x + 14, w.y - TITLE + 7, w.w - 90, &w.title, if on { TEXT } else { MUTED });
            let (cx, cy) = (w.x + w.w - 18, w.y - TITLE / 2);
            g.round(cx - 11, cy - 11, 22, 22, 11, if on { RED } else { EDGE }, if on { 210 } else { 160 });
            for t in 0..1 { g.line(cx - 4, cy - 4 + t, cx + 3, cy + 3 + t, 0xFFFFFF); g.line(cx + 3, cy - 4 + t, cx - 4, cy + 3 + t, 0xFFFFFF); }
            if !matches!(w.body, Body::Ask { .. }) { g.round(cx - 43, cy - 11, 22, 22, 11, EDGE, 190); g.fill(cx - 37, cy, 10, 2, TEXT); }
            g.blit_rounded(&w.face, w.x, w.y, 9);
            g.outline(w.x - 1, w.y - TITLE, w.w + 2, w.h + TITLE + 1, 10, if on { 0x4A5C8C } else { EDGE }, 255);
        }
        let y = self.h - BAR;
        g.tint(0, y, self.w, BAR, 0x0B101E, 235);
        g.tint(0, y, self.w, 1, EDGE, 200);
        g.round(8, y + 7, 100, 32, 9, if self.menu.is_some() { 0x86A9FF } else { ACCENT }, 255);
        g.centered(&BOLD, 8, y + 13, 100, "AXIOM", 0xFFFFFF);
        let mut ids: Vec<(u64, usize)> = self.wins.iter().enumerate().filter(|(_, w)| !w.bare).map(|(i, w)| (w.id, i)).collect();
        ids.sort();
        let tw = ((self.w - 116 - 150) / ids.len().max(1) as i32).min(170);
        for (k, (id, i)) in ids.iter().enumerate() {
            let x = 116 + k as i32 * tw;
            let on = focus == Some(*id);
            g.round(x, y + 7, tw - 6, 32, 8, if on { 0x2C3A60 } else { 0x182036 }, 255);
            if on { g.round(x + 10, y + 36, tw - 26, 3, 1, TEAL, 255); }
            g.text_clip(&UI, x + 10, y + 13, tw - 26, &self.wins[*i].title, if self.wins[*i].hidden { MUTED } else { TEXT });
        }
        let s = fs::unix_ns() / 1_000_000_000;
        let clock = format!("{:02}:{:02} UTC", s / 3600 % 24, s / 60 % 60);
        g.text(&UI, self.w - 16 - UI.width(&clock), y + 13, &clock, TEXT);
        if self.menu.is_some() {
            let (x, y, w, h) = self.menu_box();
            let g = &mut self.back;
            for i in 0..6 { g.round(x - 6 + i, y - 4 + i, w + 12 - 2 * i, h + 12 - 2 * i, 16 - i, 0, 24); }
            g.round(x, y, w, h, 12, 0x18203A, 255);
            g.outline(x, y, w, h, 12, EDGE, 255);
            for (i, (l, d)) in self.menu.as_ref().unwrap().iter().enumerate() {
                let iy = y + 10 + i as i32 * 32;
                if self.mx >= x && self.mx < x + w && self.my >= iy && self.my < iy + 32 { g.round(x + 6, iy, w - 12, 32, 8, ACCENT, 90); }
                g.round(x + 18, iy + 12, 8, 8, 4, match d { Do::Run(_) => TEAL, Do::Off | Do::Restart => RED, _ => ACCENT }, 255);
                g.text_clip(&UI, x + 38, iy + 6, w - 50, l, TEXT);
            }
        }
        let g = &mut self.back;
        for (y, r) in POINTER.iter().enumerate() { for (x, c) in r.bytes().enumerate() { match c { b'#' => g.dot(self.mx + x as i32, self.my + y as i32, 0x0A0E1A, 255), b'.' => g.dot(self.mx + x as i32, self.my + y as i32, 0xFFFFFF, 255), _ => {} } } }
        for y in 0..self.h as usize {
            let row = &self.back.px[y * self.w as usize..][..self.w as usize];
            unsafe {
                let to = self.fb.add(y * self.stride);
                if self.bgr { core::ptr::copy_nonoverlapping(row.as_ptr(), to, row.len()); }
                else { for (x, c) in row.iter().enumerate() { to.add(x).write((c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF); } }
            }
        }
    }
}

/// One round of desktop work: input, housekeeping, and a new picture when something changed.
pub fn tick() {
    let d = desk();
    for _ in 0..64 { match ps2::event() { Some(Event::Mouse { abs, x, y, buttons, wheel }) => d.mouse(abs, x, y, buttons, wheel), Some(Event::Key(k)) => d.key(k), None => break } }
    for a in core::mem::take(&mut d.queue) { d.act(a); }
    let now = arch::now_ns();
    if now < d.frame { return; }
    if fs::unix_ns() / 60_000_000_000 != d.minute { d.minute = fs::unix_ns() / 60_000_000_000; d.dirty = true; }
    let mut again = false;
    for w in d.wins.iter_mut() {
        match &mut w.body {
            Body::Term { tty, proc, ended, .. } => {
                if let Some(p) = proc && p.exited.get().is_some() {
                    if p.exe.borrow().as_str() == "/axiom/shell" && p.exited.get() == Some(0) { *ended = true; again = true; }
                    else { *ended = true; tty.write("\r\n\x1b[2mThe program has finished. Press any key to close.\x1b[0m".as_bytes()); }
                    *proc = None;
                }
                if let Screen::Window(t) = &tty.screen && let Some(t) = t.borrow_mut().title.take() { w.title = t; d.dirty = true; }
                if tty.dirty.replace(false) { w.stale = true; }
            }
            Body::Monitor { last, .. } => if now - *last > 1_000_000_000 { *last = now; w.stale = true; },
            _ => {}
        }
        if w.stale && !w.hidden { d.dirty = true; }
    }
    if again { let gone: Vec<u64> = d.wins.iter().filter(|w| matches!(&w.body, Body::Term { proc: None, ended: true, .. }) && w.title == "Terminal").map(|w| w.id).collect(); for id in gone { d.close(id); } }
    // A program that doesn't even read that it should close is stuck. One that reads it later isn't, and then the question goes.
    let waits = |d: &Desk, id: u64| d.wins.iter().any(|w| w.id == id && matches!(w.body, Body::Program { asked, .. } if asked != 0));
    let over: Vec<u64> = d.wins.iter().filter(|w| match w.body { Body::Ask { then: Then::Stuck(id), .. } => !waits(d, id), Body::Ask { from: Some(id), .. } => !d.wins.iter().any(|w| w.id == id), _ => false }).map(|w| w.id).collect();
    for id in over { d.close(id); }
    let stuck: Vec<(u64, String)> = d.wins.iter().filter(|w| matches!(w.body, Body::Program { asked, .. } if asked != 0 && now > asked + 5_000_000_000) && d.question(w.id).is_none()).map(|w| (w.id, w.title.clone())).collect();
    for (id, title) in stuck { d.ask(&title, &format!("{} isn't answering.", if title.is_empty() { "The program" } else { &title }), &["Close it anyway", "Wait"], 1, Some(id), Then::Stuck(id)); }
    let mut i = 0;
    while i < d.quiet.len() {
        let Some(code) = d.quiet[i].0.exited.get() else { i += 1; continue };
        let (p, tty) = d.quiet.remove(i);
        // An app without a console that fails says so instead of vanishing. Ending it from
        // the Monitor is no failure.
        let ended = code & 127 == 9 && p.story.borrow().is_empty();
        if code != 0 && !ended && let Screen::Window(t) = &tty.screen {
            let t = t.borrow();
            let said: Vec<String> = t.cells.chunks(t.cols).map(|r| r.iter().map(|c| c.c).collect::<String>().trim_end().to_string()).filter(|l| !l.is_empty()).collect();
            let story = p.story.borrow();
            message(&format!("{} stopped", p.name()), if !said.is_empty() { said.join("\n") } else if story.is_empty() { "The program ended with an error and didn't say why.".into() } else { story.clone() }.as_str());
        }
    }
    if d.dirty { d.dirty = false; d.paint(); d.frame = arch::now_ns() + 12_000_000; }
}
pub fn panic_screen(why: &str) {
    let Some(d) = DESK.get().as_mut() else { return };
    let g = &mut d.back;
    g.fill(0, 0, d.w, d.h, 0x1A1020);
    g.text(&BIG, 60, 60, "AXIOM had to stop", 0xFFFFFF);
    g.text(&UI, 62, 130, "Something went wrong inside the system itself. Restart to carry on.", 0xD9C9E0);
    let mut y = 170;
    for l in why.split('\n') { let mut s = l; while !s.is_empty() { let n = s.len().min(110); g.text(&MONO, 62, y, &s[..n], 0xA895B5); s = &s[n..]; y += 20; } }
    for y in 0..d.h as usize { unsafe { core::ptr::copy_nonoverlapping(d.back.px[y * d.w as usize..].as_ptr(), d.fb.add(y * d.stride), d.w as usize) } }
}
