//! The AXIOM desktop: windows, taskbar, launcher and the built-in apps.
use alloc::{collections::VecDeque, format, rc::Rc, string::{String, ToString}, vec, vec::Vec};
use core::cell::RefCell;
use crate::{apps, log, log_passing, arch::{self, Global}, driven::quoted, exec::{self, Family}, fs, gfx::*, mem, keys, notes::{self, Edit, Text, breaks}, ps2::{self, Event, Key}, settings, signal::Told, task::{self, Proc}, term::{Term, pasted}, tty::{Screen, Tty}};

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
    Term { tty: Rc<Tty>, proc: Option<Rc<Proc>>, ended: bool, scroll: usize, paste: Option<Paste> },
    /// `pick`: a program waits for the file that a person chooses here.
    Files { path: String, items: Vec<Item>, sel: usize, top: usize, pick: Option<Pick> },
    /// `seen` is the file and its version when it was last read or written; None: there was no file. `only` says why the
    /// text can't be changed. `top` and `left` are the first line and column in sight.
    Notes { path: String, text: Text, seen: Option<(u64, u64)>, mode: u32, only: Option<&'static str>, top: usize, left: usize },
    Monitor { sel: i32, last: u64 },
    /// `sel` and `top` are lines of what `offers` gives for this page. `places` is empty unless they are in sight. `why`: what the last choice met.
    /// `since`: when this page came.
    Settings { page: Page, places: Vec<(String, String)>, sel: usize, top: usize, why: &'static str, since: u64 },
    About,
    /// `until`: no key closes it before then, and each one puts that off.
    Message { lines: Vec<String>, until: u64 },
    /// `asked`: when it was told that the person wants it closed. 0: it wasn't, or it has read that.
    Program { pid: i32, /** For which program it is: its maker, until the X server says otherwise. */ of: i32, events: VecDeque<[u32; 6]>, asked: u64 },
    /// A question. `from` is the window it is about, which waits for the answer. Enter gives the marked button and
    /// Escape the last one.
    Ask { lines: Vec<String>, buttons: Vec<String>, mark: usize, from: Option<u64>, then: Then },
}
/// What the Settings window shows: its three rows, or the list behind one of them. `Places` has the region.
#[derive(Clone, PartialEq)]
enum Page { Rows, Regions, Places(String), Clock, Keys }
/// A line there: what it says, what stands at its right, and what it does.
struct Offer { label: String, more: String, to: To }
enum To { Page(Page), Choose(&'static str, String) }
fn offers(page: &Page, places: &[(String, String)]) -> Vec<Offer> {
    const HOURS: [(&str, &str); 2] = [("24 hours, like 15:05", "24"), ("12 hours, like 3:05 PM", "12")];
    let one = |label: &str, more: &str, to: To| Offer { label: label.replace('_', " "), more: more.into(), to };
    match page {
        // What is in use, not what the file says: a mistake in it changes nothing.
        Page::Rows => { let (zone, twelve) = settings::now(); vec![
            one("Time zone", &named(zone), To::Page(Page::Regions)),
            one("Clock", HOURS[twelve as usize].0, To::Page(Page::Clock)),
            one("Keyboard", keys::TITLES[settings::layout() as usize], To::Page(Page::Keys)),
        ] }
        Page::Regions => {
            let zone = settings::now().0;
            let mut v = vec![one("UTC", "", To::Choose("zone", "UTC".into()))];
            // Somebody's own file, or a name that isn't in the list, such as US/Eastern. Whoever only looks and presses Enter keeps it.
            if zone != "UTC" && !places.iter().any(|p| p.0 == zone) { v.insert(0, one(&named(zone), "", To::Page(Page::Rows))); }
            let mut last = "";
            for r in places.iter().filter_map(|p| Some(p.0.split_once('/')?.0)) { if r != last { v.push(one(r, "", To::Page(Page::Places(r.into())))); last = r; } }
            v
        }
        Page::Places(r) => places.iter().filter_map(|(z, c)| Some(one(z.strip_prefix(r.as_str())?.strip_prefix('/')?, c, To::Choose("zone", z.clone())))).collect(),
        Page::Clock => HOURS.iter().map(|(l, v)| one(l, "", To::Choose("clock", (*v).into()))).collect(),
        Page::Keys => keys::TITLES.iter().zip(keys::NAMES).map(|(l, v)| one(l, "", To::Choose("keys", v.into()))).collect(),
    }
}
fn named(zone: &str) -> String { if zone.is_empty() { "your own file".into() } else { zone.replace('_', " ") } }
/// The line that is in use, or that leads there. The first, if none is.
fn in_use(offers: &[Offer]) -> usize {
    let (zone, twelve) = settings::now();
    offers.iter().position(|o| match &o.to {
        To::Page(Page::Places(r)) => zone.split_once('/').is_some_and(|z| z.0 == r),
        To::Page(p) => *p == Page::Rows,
        To::Choose("zone", z) => z == zone,
        To::Choose("clock", c) => settings::text::twelve(c) == Some(twelve),
        To::Choose(_, k) => keys::number(k) == Some(settings::layout()),
    }).unwrap_or(0)
}
/// In that window: where a list begins, the height of its lines and how many there are; and the same of the three rows.
const LIST: (i32, i32, usize) = (44, 29, 11);
const ROWS: (i32, i32, usize) = (14, 48, 3);
/// What is on its way into a terminal, a piece at a time: the paste up to `end`, and what was typed after it. `marked`: the program wanted
/// to be told where it begins and ends.
struct Paste { text: Vec<u8>, at: usize, end: usize, marked: bool }
const PIECE: usize = 4096;
/// `says`: what the first line tells, which is the kernel's. `loose`: capitals don't matter to the program. `first`: the name it suggested. `list`: Enter
/// means what is selected in the list, and not the name. `sure`: the file they are asked about,
/// its number and its version.
struct Pick { pid: i32, /** To whose windows it belongs. */ of: i32, /** Who started `file-box`, or 0: the box goes when that one ends, or the program itself. */ starter: i32, says: String, save: bool, loose: bool, ending: String, name: String, first: String, list: bool, why: String, sure: (String, u64, u64), born: u64 }
/// How long the answer may be, in bytes. A program couldn't use a longer path.
pub const LONGEST: usize = 4096;
/// What the answer is for. `Paste`: into which window, and the count of the clipboard they were asked about.
#[derive(Clone, Copy, PartialEq)]
enum Then { Close(u64), Over(u64, After), Stop(bool), Stuck(u64), Paste(u64, u64), Replace(u64) }
/// What goes on once a text is saved.
#[derive(Clone, Copy, PartialEq)]
enum After { Nothing, Close, Stop(bool) }
struct Win { id: u64, title: String, x: i32, y: i32, w: i32, h: i32, body: Body, hidden: bool, face: Canvas, stale: bool, /** A menu: no frame. The window it belongs to is `owner`. */ bare: bool, owner: u64, /** How often a person had pressed something when its program last brought it forward. */ raised: u64 }
#[derive(Clone, PartialEq)]
enum Do { Terminal, /** Whether AXIOM has just started. Then it shows a window only if there is something to ask. */ GetBrave(bool), /** One under `/apps`: its name, what starts it, and whether `/axiom/as-person` does that. */ App(String, String, bool), Files(String), Notes(String), Monitor, Settings, About, Run(String), Restart, Off, /** In the settings file, a line's key and its new value. */ Choose(&'static str, String) }
enum Drag { No, Move(u64, i32, i32), Size(u64, i32, i32), Inside(u64) }
/// A line of the menu. An app has its picture there, others a dot.
struct Line { name: String, does: Do, icon: Option<Vec<u8>> }
struct Desk {
    fb: *mut u32, stride: usize, bgr: bool, w: i32, h: i32, wall: Canvas, back: Canvas,
    wins: Vec<Win>, next: u64, mx: i32, my: i32, buttons: u8, drag: Drag, menu: Option<Vec<Line>>, dirty: bool, frame: u64, /** How often the screen was drawn. */ drawn: u64,
    minute: u64, keeps: bool, click: (u64, i32, i32), /** And what stands over the message if it fails, where its file's name would tell a person nothing. */ quiet: Vec<(Rc<Proc>, Rc<Tty>, Option<String>)>, queue: Vec<Do>, stopping: Option<bool>,
    /// Which window each key that is down was pressed in.
    held: Vec<(u8, u64)>,
    /// When a selection that is pulled over the edge of its window goes on.
    pull: u64,
    /// Files that were chosen, for the programs that wait for them.
    picked: Vec<(u64, String)>,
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
        menu: None, dirty: true, frame: 0, drawn: 0, minute: 0, keeps: false, click: (0, 0, 0), quiet: Vec::new(), queue: Vec::new(), held: Vec::new(), stopping: None, pull: 0, picked: Vec::new() });
}
/// Part of the start-up tree, so it has to be there before saved files are put back.
pub fn letter() {
    fs::put("/home/welcome.txt", b"Welcome to AXIOM.\n\nThis system runs programs made for different systems side by side.\n\n- Open Programs on the desktop to see what's on this disk.\n- Open Terminal to type commands: try  help\n- To add your own programs, put them in the project's\n  programs folder and build AXIOM again.\n\nTurn AXIOM off from its menu to keep your files. It says so if they can't be kept.\n".to_vec());
}
pub fn welcome() {
    // Linux programs open their windows through this one. It has no window, and says so if it stops.
    let tty = Tty::new(Screen::Window(RefCell::new(Term::new(400, 40))), 400, 40);
    match task::spawn("/axiom/xserver", &[], "/", Some(&tty)) { Ok(p) => desk().quiet.push((p, tty, None)), Err(e) => log_passing!("[axiom] Linux programs can't open windows: {e}") }
    desk().queue.push(Do::Files("/programs".into()));
    // After that window, or it would lie over this one.
    if !crate::safe() && has_get_brave() { desk().queue.push(Do::GetBrave(true)); }
}
/// Fetches a web browser from its makers (46). It is on a disk only together with the libraries that the browser needs.
const GET_BRAVE: &str = "/axiom/get-brave";
fn has_get_brave() -> bool { fs::resolve(GET_BRAVE, true).is_ok_and(|n| n.0.is_file()) }
pub fn screen_size() -> u64 { let d = desk(); (d.w as u64) << 32 | d.h as u64 }
/// How large the inside of a window can be that is seen whole: where `Desk::open` puts one, between the title above it and the bar.
pub fn free_size() -> u64 { let d = desk(); (d.w as u64) << 32 | (d.h - BAR - TITLE - 8).max(1) as u64 }

// ---- called from programs ----
/// A program's window. With an owner it's a menu: no frame, placed at `x`, `y` in the owner.
pub fn win_create(title: &str, w: i32, h: i32, owner: u64, x: i32, y: i32) -> Result<u64, i32> {
    if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) { return Err(22); }
    let d = desk();
    if d.wins.len() > 60 { return Err(24); }
    if mem::tight((w * h * 4) as usize) { return Err(12); }
    let at = if owner != 0 { mine(owner).map(|o| (o.x + x, o.y + y)) } else { None };
    let id = d.open(title, w, h, Body::Program { pid: task::cur().proc.pid, of: task::cur().proc.pid, events: VecDeque::new(), asked: 0 });
    if let Some((x, y)) = at { let (sw, sh) = (d.w, d.h - BAR); let n = d.wins.last_mut().unwrap(); (n.bare, n.owner, n.x, n.y) = (true, owner, x.clamp(0, (sw - w).max(0)), y.clamp(0, (sh - h).max(0))); }
    d.under_its_box(id);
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
/// Everything a program's window is told goes through here. Programs that wait with epoll are woken by the count.
fn tell(events: &mut VecDeque<[u32; 6]>, e: [u32; 6]) { events.push_back(e); *SEEN.get() += 1; }
/// What was copied last, for all programs and windows, and a count that goes up with every change. It is always text. Never log it.
static CLIP: Global<(Vec<u8>, u64)> = Global::new((Vec::new(), 1));
pub const CLIP_MAX: usize = 1 << 20;
/// After an error the old text is still there.
pub fn clip_set(b: &[u8]) -> Result<u64, i32> {
    if b.len() > CLIP_MAX || core::str::from_utf8(b).is_err() { return Err(22); }
    // Taking away what is there needs nothing, and it may be a password.
    if !b.is_empty() && mem::tight(mem::heap_cost(b.len()) as usize) { return Err(12); }
    let c = CLIP.get();
    *c = (b.to_vec(), c.1 + 1);
    Ok(c.1)
}
pub fn clip_get() -> &'static (Vec<u8>, u64) { CLIP.get() }
static SEEN: Global<u64> = Global::new(0);
pub fn events_seen() -> u64 { *SEEN.get() }
pub fn has_event(pid: i32) -> bool { desk().wins.iter().any(|w| matches!(&w.body, Body::Program { pid: p, events, .. } if *p == pid && !events.is_empty())) }
pub fn win_event(pid: i32) -> Option<[u32; 6]> {
    desk().wins.iter_mut().find_map(|w| match &mut w.body { Body::Program { pid: p, events, asked, .. } if *p == pid => { let e = events.pop_front(); if e.is_some_and(|e| e[1] == 5) { *asked = 0; } e } _ => None })
}
/// One that grows stays on the screen, as far as it was there. What a person has pushed off it stays off, and nothing moves under a button that is held: whoever pulls at a corner would chase it.
pub fn win_size(id: u64, w: i32, h: i32) -> Result<(), i32> {
    if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) { return Err(22); }
    let (sw, sh, held) = { let d = desk(); (d.w, d.h, matches!(d.drag, Drag::Inside(i) if i == id)) };
    let n = mine(id).ok_or(9)?;
    if mem::tight((w * h * 4) as usize) { return Err(12); }
    if n.owner == 0 && !held {
        // By how much it reaches beyond the end now, less what it did before, but not beyond the beginning.
        let back = |at: i32, old: i32, new: i32, first: i32, end: i32| at - ((at + new - end).max(0) - (at + old - end).max(0)).clamp(0, (at - first).max(0));
        (n.x, n.y) = (back(n.x, n.w, w, 0, sw), back(n.y, n.h, h, TITLE + 4, sh - BAR - 4));
    }
    (n.w, n.h, n.face) = (w, h, Canvas::new(w, h));
    desk().dirty = true;
    Ok(())
}
pub fn win_close(id: u64) { if mine(id).is_some() { desk().close(id); } }
pub fn win_title(id: u64, t: &str) { if let Some(w) = mine(id) { w.title = t.into(); desk().dirty = true; } }
pub fn program_gone(p: &Proc) {
    let (d, pid) = (desk(), p.pid);
    let its = |w: &Win| matches!(w.body, Body::Program { of, .. } if of == pid);
    // AXIOM closed it, and its window goes from under somebody's hands. What the terminal says lies behind other windows, or there is none. The desktop tells of those it started itself.
    let shown = d.wins.iter().any(its) && !d.quiet.iter().any(|q| q.0.pid == pid);
    if shown && !p.story.borrow().is_empty() && !crate::alone(p) { reason(&format!("{} stopped", p.name()), &p.story.borrow()); }
    let d = desk();
    let n = d.wins.len();
    d.wins.retain(|w| !matches!(w.body, Body::Program { pid: p, .. } if p == pid)); d.dirty |= n != d.wins.len();
    // The boxes in which it asked, or in which AXIOM's stand-in for `zenity` asked for it: nobody is left to take the answer.
    while let Some(id) = desk().wins.iter().find(|w| matches!(&w.body, Body::Files { pick: Some(p), .. } if p.pid == pid || p.starter == pid)).map(|w| w.id) { unpick(id); }
}
/// The X server makes the windows of others, and says here for whom. That decides only which windows a box for a file belongs to.
pub fn win_for(id: u64, whose: impl FnOnce() -> Result<i32, i32>) -> Result<(), i32> {
    let Some(Win { body: Body::Program { of, .. }, .. }) = mine(id) else { return Err(9) };
    *of = whose()?;
    desk().under_its_box(id);
    Ok(())
}
/// Keys and buttons so far.
fn presses() -> u64 { let t = ps2::took(); t.keys + t.downs }
/// A program brings its own window to the front: a browser that got another page while something lay over it. It may open a new window there at any time, so this gives it nothing new.
/// Once for each key or click, or two that both want to be in front would fight without end.
pub fn win_raise(id: u64) -> Result<(), i32> {
    if mine(id).is_none() { return Err(9); }
    let (now, d) = (presses(), desk());
    if d.wins.last().is_some_and(|w| w.id == id && !w.hidden) { return Ok(()); }
    let Some(w) = d.wins.iter_mut().find(|w| w.id == id && w.raised != now) else { return Ok(()) };
    w.raised = now;
    d.raise(id);
    Ok(())
}
/// The program to whose windows a box belongs that this one asks for: the nearest that has one, from itself upwards through those that started it. A launcher
/// further up has nothing to do with it. One that has ended leads nowhere: whoever took over its children didn't start them.
fn belongs(d: &Desk, p: &Rc<Proc>) -> i32 {
    let started = core::iter::successors(Some(p.clone()), |p| task::proc(p.starter)).take(64).take_while(|p| p.exited.get().is_none());
    started.map(|p| p.pid).find(|n| d.wins.iter().any(|w| matches!(w.body, Body::Program { of, .. } if of == *n))).unwrap_or(p.pid)
}
/// Opens the box in which a person chooses a file for this program.
pub fn pick(save: bool, loose: bool, title: &str, start: &str, name: &str, ending: &str) -> Result<u64, i32> {
    let (p, d, (w, h)) = (&task::cur().proc, desk(), (620, 470));
    if crate::alone(p) { return Err(6); }
    // AXIOM's stand-in for `zenity` asks for whoever started it. Named is the program that ran in it before: mostly that very one, but one may also become `zenity` itself.
    let asks = if p.exe.borrow().as_str() == "/axiom/file-box" && p.starter != 0 { Some(task::proc(p.starter).filter(|s| s.exited.get().is_none()).ok_or(3)?) } else { None };
    let of = belongs(d, p);
    if d.picks(of).is_some() || d.wins.iter().any(|w| matches!(&w.body, Body::Files { pick: Some(q), .. } if q.pid == p.pid)) { return Err(16); }
    if d.wins.len() > 60 { return Err(24); }
    // The nearest folder that is there. Nobody means the root when they name one that is gone.
    let mut path = if start.is_empty() { "/home".into() } else { fs::normalize(&task::cur().base().cwd.borrow().text, start) };
    let folder = |p: &str| fs::lookup(p).is_ok_and(|n| n.is_dir());
    if path != "/" { while !folder(&path) { path = fs::split(&path).0.into(); } if path == "/" { path = "/home".into(); } }
    let there = fs::lookup(&path).map_or(0, |n| n.list().len());
    if mem::tight((w * h * 4) as usize + there * 256) { return Err(12); }
    // No longer than one may be: it is drawn at every key.
    let name = &fs::split(name).1.chars().take(crate::name::LONGEST).collect::<String>()[..];
    let items = list(&path, true);
    let sel = if save { 0 } else { items.iter().position(|i| i.name == name).unwrap_or(0) };
    let who = if asks.is_some() { brief(&p.was.borrow()) } else { brief(&p.name()) };
    let says = format!("{} asks for a {}", if who.is_empty() { "A program" } else { &who }, if save { "place to save." } else { "file to open." });
    log_passing!("[axiom] {says}");
    // In front only when that program is, apart from messages: whoever does something else goes on with it.
    let front = d.wins.iter().rposition(|w| !w.hidden && !matches!(w.body, Body::Message { .. }));
    let ours = front.is_some_and(|i| match &d.wins[i].body { Body::Program { of: o, .. } => *o == of, Body::Term { tty, .. } => p.tty.borrow().as_ref().is_some_and(|t| Rc::ptr_eq(t, tty)), _ => false });
    let title = if title.is_empty() { if save { "Save as" } else { "Open" } } else { title };
    // An ending that isn't one could lead to another folder than the box shows.
    let ending = if ending.chars().any(|c| odd(c, loose)) { "" } else { ending };
    let pick = Pick { pid: p.pid, of, starter: asks.map_or(0, |s| s.pid), says, save, loose, ending: ending.into(), name: name.into(), first: name.into(), list: false, why: String::new(), sure: (String::new(), 0, 0), born: arch::now_ns() };
    let id = d.open(title, w, h, Body::Files { path, items, sel, top: 0, pick: Some(pick) });
    let win = d.wins.pop().unwrap();
    d.wins.insert(if ours { front.unwrap() + 1 } else { 0 }, win);
    for w in &mut d.wins { w.stale = true; }
    Ok(id)
}
/// What came of a box: nothing yet, or the file, or that there is none.
pub fn picked(id: u64) -> Option<Option<String>> {
    let d = desk();
    if d.wins.iter().any(|w| w.id == id) { return None; }
    Some(d.picked.iter().find(|p| p.0 == id).map(|p| p.1.clone()))
}
/// Takes a box away with everything that belongs to it.
pub fn unpick(id: u64) {
    let d = desk();
    d.wins.retain(|w| w.id != id && !matches!(w.body, Body::Ask { from: Some(f), .. } if f == id));
    d.picked.retain(|p| p.0 != id);
    if let Some(w) = d.wins.iter_mut().rev().find(|w| !w.hidden) { w.stale = true; }
    d.dirty = true;
}
/// The same from a program, which could say more than there is room for.
pub fn program_says(title: &str, text: &str) -> Result<(), i32> {
    let cut = |s: &str, most: usize| s.chars().take(most).collect::<String>();
    if desk().wins.len() > 60 { return Err(24); }
    if mem::tight(450 * (84 + LINES * 22) * 4) { return Err(12); }
    message(&cut(title, 200), &cut(text, 4000));
    Ok(())
}
/// Why AXIOM closed a program. Nobody waits for that, and somebody may be typing: it comes in front only when that program was there, and takes no key before they pause.
/// Of one program that is started again and again, the last one's is enough.
fn reason(title: &str, text: &str) {
    take_back(title);
    if program_says(title, text).is_err() { return; }
    let d = desk();
    let mut w = d.wins.pop().unwrap();
    if let Body::Message { until, .. } = &mut w.body { *until = arch::now_ns() + PAUSE; }
    // Behind the front window. When that is the program's own it goes now, and this is in front.
    let at = d.wins.iter().rposition(|w| !w.hidden).unwrap_or(d.wins.len());
    d.wins.insert(at, w);
    for w in &mut d.wins { w.stale = true; }
}
const PAUSE: u64 = 1_000_000_000;
pub fn message(title: &str, text: &str) {
    let d = desk();
    let mut lines = wrap(&UI, text, 400);
    lines.truncate(LINES);
    let h = 84 + lines.len() as i32 * 22;
    // Below the last one that is still open, if there is room: both have something to say.
    let y = d.wins.iter().rfind(|w| !w.hidden && matches!(w.body, Body::Message { .. })).map(|w| w.y + w.h + TITLE + 8);
    d.open(title, 450, h, Body::Message { lines, until: 0 });
    if let (Some(y), Some(w)) = (y, d.wins.last_mut()) && y + h <= d.h - BAR - 4 { w.y = y; }
}

/// Closes a message that isn't true any more.
pub fn take_back(title: &str) { let d = desk(); let ids: Vec<u64> = d.wins.iter().filter(|w| w.title == title && matches!(w.body, Body::Message { .. })).map(|w| w.id).collect(); for id in ids { d.close(id); } }

/// Whether a file is text, without taking all of it into memory. `old`: also in other alphabets' old encodings, which have no zeros.
fn is_text(n: &fs::Node, old: bool) -> Result<bool, i32> {
    let (mut b, mut at, mut kept, mut utf8, mut zero) = (alloc::vec![0; 1 << 16], 0, 0, true, false);
    loop {
        let k = n.read_at(at, &mut b[kept..])?;
        if k == 0 { return Ok(utf8 && kept == 0 || old && !zero); }
        at += k as u64;
        let end = kept + k;
        zero |= b[kept..end].contains(&0);
        // A letter of several bytes may go on in the next piece.
        kept = match core::str::from_utf8(&b[..end]) { Ok(_) => 0, Err(e) => { utf8 &= e.error_len().is_none(); end - e.valid_up_to() } };
        if !utf8 { if zero || !old { return Ok(false); } kept = 0; }
        // Notes needs all of it at once. A file can also claim to be endless without taking any room.
        if mem::tight(n.len() as usize) { return Err(12); }
        b.copy_within(end - kept..end, 0);
    }
}

/// `all`: also what is there only for whoever builds AXIOM.
fn list(path: &str, all: bool) -> Vec<Item> {
    let mut v: Vec<Item> = fs::lookup(path).map(|n| n.list()).unwrap_or_default().into_iter().filter(|(n, _)| all || !(path == "/programs" && n == "README.txt")).map(|(name, _)| {
        let full = fs::normalize(path, &name);
        let n = fs::lookup(&full).ok();
        let dir = n.as_ref().is_some_and(|n| n.is_dir());
        Item { dir, size: n.as_ref().map_or(0, |n| n.len()), about: n.filter(|n| n.is_file()).map(|n| exec::identify(&name, &n, &fs::Eyes::KERNEL)), name }
    }).collect();
    v.sort_by_key(|i| (!i.dir, i.name.to_ascii_lowercase()));
    if path != "/" { v.insert(0, Item { name: "..".into(), dir: true, size: 0, about: None }); }
    v
}
/// A small file of an app, if it is an ordinary one of a length that it can have. Through the folder itself: a path would follow links.
fn small(dir: &fs::Node, name: &str, least: usize, most: usize) -> Option<Vec<u8>> {
    let n = dir.get(name).filter(|n| n.is_file())?;
    let len = n.len() as usize;
    if len < least || len > most { return None; }
    let mut b = vec![0; len];
    (n.read_at(0, &mut b) == Ok(len)).then_some(b)
}
/// Whether an app's program is there, an ordinary file in the app's own folder. No link is followed: a thousand long chains of them would take seconds, in which nobody else has a turn.
fn has_program(dir: &fs::NodeRef, id: &str, start: &str) -> bool {
    let Some(way) = start.strip_prefix("/apps/").and_then(|s| s.strip_prefix(id)).and_then(|s| s.strip_prefix('/')) else { return false };
    way.split('/').try_fold(dir.clone(), |at, part| at.get(part)).is_some_and(|n| n.is_file())
}
/// Every app under `/apps` (46), in no order. Every program can write there until 50: whatever isn't what the workshop writes doesn't count, and nothing there may take long or much memory.
fn each_app(mut f: impl FnMut(&str, apps::App, &fs::Node)) {
    const THINGS: usize = 1000;
    let Ok((dir, _)) = fs::resolve("/apps", false) else { return };
    // A thousand names and icons.
    if mem::tight(4 << 20) { return; }
    if dir.count() > THINGS { return log!("[axiom] there are more than {THINGS} things in /apps, so no app there is shown or opened"); }
    let mut wrong = 0;
    for (id, n) in dir.list() {
        if !n.is_dir() { continue; }
        match small(&n, "App", 1, apps::MOST).as_deref().and_then(|b| apps::parse(&id, b)) {
            Some(a) if has_program(&n, &id, a.start) => f(&id, a, &n),
            _ => wrong += 1,
        }
    }
    if wrong > 0 { log!("[axiom] {wrong} of the folders in /apps say nothing about an app that is there"); }
}
/// The first so many of them, in the order of their names, as lines of the menu.
fn our_apps(most: usize) -> Vec<Line> {
    let mut all = Vec::new();
    each_app(|id, a, n| all.push((a.name.to_lowercase(), String::from(id), Line { name: a.name.into(), does: Do::App(a.name.into(), a.start.into(), a.person), icon: small(n, "Icon", DOTS, DOTS) })));
    const DOTS: usize = apps::SIDE * apps::SIDE * 4;
    all.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    all.into_iter().take(most).map(|a| a.2).collect()
}
/// For which word in an app's `opens` a file is, by its name alone.
fn for_an_app(name: &str) -> Option<&'static str> { let n = name.to_ascii_lowercase(); [(".html", "html"), (".htm", "html"), (".pdf", "pdf")].iter().find(|e| n.ends_with(e.0)).map(|e| e.1) }
fn size(n: u64) -> String { if n < 1024 { format!("{n} bytes") } else if n < 1 << 20 { format!("{} KB", n >> 10) } else { format!("{}.{} MB", n >> 20, (n >> 10 & 1023) * 10 / 1024) } }
/// Not a program, and nothing is wrong with that.
fn opens(f: Family) -> bool { matches!(f, Family::Document | Family::Picture) }
fn badge(f: Family) -> (&'static str, u32) {
    match f { Family::Linux => ("LX", 0xF2B84B), Family::Windows => ("W", 0x4AA3FF), Family::Dos => ("C:", 0x8C9BC4), Family::Script => ("#!", 0x6FD69A), Family::Mac => ("mac", 0xB9C0D4), Family::Android => ("and", 0x8FD46A), Family::Package => ("deb", 0xE58FB0), Family::Other => ("?", 0xC58CF5), Family::Document => ("=", 0x5A6684), Family::Picture => ("img", 0x6FC3DF) }
}
fn tile(g: &mut Canvas, x: i32, y: i32, s: i32, col: u32, label: &str) {
    g.round(x, y, s, s, s / 4, col, 255);
    g.round(x, y, s, s / 2, s / 4, 0xFFFFFF, 22);
    g.centered(if s > 24 { &BOLD } else { &UI }, x, y + (s - 20) / 2, s, label, 0x0D1424);
}
fn icon(g: &mut Canvas, x: i32, y: i32, d: &Do) {
    let col = match d { Do::Terminal => 0x2B3654, Do::Files(p) if p == "/programs" => TEAL, Do::Files(_) => 0xF2B84B, Do::Notes(_) => 0xC58CF5, Do::Monitor => 0x6FD69A, Do::Settings => 0x8FA6D6, _ => ACCENT };
    g.round(x, y, 48, 48, 12, col, 255);
    g.round(x, y, 48, 24, 12, 0xFFFFFF, 20);
    let k = 0x0D1424;
    match d {
        Do::Terminal => { for t in 0..2 { g.line(x + 13, y + 16 + t, x + 21, y + 23 + t, TEAL); g.line(x + 21, y + 23 + t, x + 13, y + 30 + t, TEAL); } g.fill(x + 24, y + 31, 12, 2, TEXT); }
        Do::Files(p) if p == "/programs" => for i in 0..4 { g.round(x + 12 + i % 2 * 13, y + 12 + i / 2 * 13, 11, 11, 3, k, 255); },
        Do::Files(_) => { g.round(x + 11, y + 14, 12, 8, 2, k, 255); g.round(x + 11, y + 17, 26, 18, 3, k, 255); }
        Do::Notes(_) => for i in 0..4 { g.fill(x + 13, y + 14 + i * 6, if i == 3 { 13 } else { 22 }, 2, k); },
        Do::Monitor => { let p = [(11, 28), (18, 28), (22, 16), (27, 34), (31, 24), (37, 24)]; for w in p.windows(2) { for t in 0..2 { g.line(x + w[0].0, y + w[0].1 + t, x + w[1].0, y + w[1].1 + t, k); } } }
        Do::Settings => for (i, at) in [26, 14, 21].into_iter().enumerate() { let y = y + 14 + i as i32 * 10; g.fill(x + 11, y, 26, 2, k); g.round(x + at, y - 3, 8, 8, 4, k, 255); },
        _ => g.centered(&BOLD, x, y + 14, 48, "A", k),
    }
}
/// Whether a new file for a program can't have this in its name. `windows`: for a Windows program these signs mean something else.
fn odd(c: char, windows: bool) -> bool { c == '/' || c.is_control() || windows && matches!(c, '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') }
/// Whether a box has only just come: what is typed or clicked now was meant for something else.
fn young(p: &Pick) -> bool { arch::now_ns() < p.born + 500_000_000 }
impl Pick {
    /// They went to this one in the list. A file gives its name.
    fn mean(&mut self, it: &Item) { self.list = true; if self.save && !it.dir { self.name = it.name.clone(); } }
}
fn button(g: &mut Canvas, x: i32, y: i32, w: i32, label: &str, main: bool) {
    g.round(x, y, w, 30, 8, if main { ACCENT } else { RAISED }, 255);
    g.centered(&UI, x, y + 5, w, label, if main { 0xFFFFFF } else { TEXT });
}
/// Where the list of files begins, how many lines of it there are, and how much is below it. For drawing and for clicking.
fn rows(h: i32, pick: Option<&Pick>) -> (i32, usize, i32) {
    let (top, foot) = match pick { None => (42, 88), Some(p) => (76, if p.save { 124 } else { 84 }) };
    (top, ((h - top - foot) / 34).max(1) as usize, foot)
}
fn choices(p: &Pick) -> [String; 2] { [if p.save { "Save" } else { "Open" }.into(), "Cancel".into()] }
/// Where the buttons of a question go: the place and the width of each.
fn buttons(w: i32, labels: &[String]) -> Vec<(i32, i32)> {
    let mut x = w - 20;
    let mut v: Vec<(i32, i32)> = labels.iter().rev().map(|l| { let b = (UI.width(l) + 32).max(84); x -= b + 10; (x + 10, b) }).collect();
    v.reverse();
    v
}
/// The most lines of text in a message or a question. Programs choose some of the words, and the buttons have to stay in sight.
const LINES: usize = 24;
const SAFELY: &str = "Safe start";
/// How wide a window's place in the bar is, on a screen this wide. The menu's button is on its left, and on its right what the bar says.
fn task_width(w: i32, windows: usize) -> i32 { ((w - 116 - if crate::safe() { 250 } else { 150 }) / windows.max(1) as i32).min(170) }
const MUCH: &str = "This is too much to copy at once.";
const FULL: &str = "There isn't enough free memory to write more. Save what you have, and close something.";
/// Puts a text in place of what is selected, if there is memory for it. Taking out works with less, but then Control+Z can't bring it back.
fn put(text: &mut Text, s: &str) -> bool {
    let keep = !mem::tight(text.cost_of(s, mem::heap_cost) as usize);
    let can = keep || s.is_empty() && !mem::tight(text.least(mem::heap_cost) as usize);
    if can { text.replace(s, keep); }
    can
}
/// Gives a terminal the next piece of a paste, as long as its program keeps up. False: a line got so full that the rest was left out.
fn feed(tty: &Tty, paste: &mut Option<Paste>) -> bool {
    let Some(p) = paste.as_mut() else { return true };
    // It doesn't wait for a paste any more, and would take the rest for what a person typed.
    if p.marked && p.at < p.end && !tty.marked() { p.at = p.end; }
    if tty.pending() >= PIECE { return true; }
    for _ in 0..PIECE {
        let Some(&b) = p.text.get(p.at) else { *paste = None; return true };
        if p.at < p.end && b != b'\r' && tty.full(b) { p.at = p.end; return false; }
        tty.input(&[b]);
        p.at += 1;
    }
    true
}
/// A name for a sentence or the log. Programs choose names, so one could be long or look like more lines.
fn brief(n: &str) -> String {
    let mut s: String = crate::name::shown(n).chars().filter(|c| !c.is_control()).take(41).collect();
    if s.chars().count() > 40 { s = s.chars().take(37).chain("...".chars()).collect(); }
    s
}
fn short(path: &str) -> String { brief(fs::split(path).1) }
/// Why a text can't be opened or saved.
pub fn trouble(e: i32) -> &'static str { if matches!(e, 5 | 12 | 20 | 21 | 28 | 36) { crate::sys::explain(e) } else { "The file can't be used." } }
const ICONS: [(&str, i32); 6] = [("Programs", 0), ("Terminal", 1), ("Files", 2), ("Notes", 3), ("Monitor", 4), ("Settings", 5)];
/// Where one is, on a screen this high. Those that would lie under the bar are in a second column.
fn icon_at(h: i32, i: i32) -> (i32, i32) { let n = ((h - BAR - 24) / 92).max(1); (24 + i / n * 96, 24 + i % n * 92) }
fn icon_do(i: i32) -> Do { match i { 0 => Do::Files("/programs".into()), 1 => Do::Terminal, 2 => Do::Files("/home".into()), 3 => Do::Notes(String::new()), 4 => Do::Monitor, _ => Do::Settings } }

impl Win {
    fn redraw(&mut self, focus: bool) {
        let (w, h) = (self.w, self.h);
        let g = &mut self.face;
        match &mut self.body {
            Body::Program { .. } => {}
            Body::Term { tty, scroll, .. } => if let Screen::Window(t) = &tty.screen { t.borrow().draw(g, *scroll, focus) },
            Body::Message { lines, .. } => {
                g.fill(0, 0, w, h, PANEL);
                for (i, l) in lines.iter().enumerate() { g.text(&UI, 24, 20 + i as i32 * 22, l, TEXT); }
                button(g, w - 104, h - 46, 84, "OK", true);
            }
            Body::Ask { lines, buttons: labels, mark, .. } => {
                g.fill(0, 0, w, h, PANEL);
                for (i, l) in lines.iter().enumerate() { g.text(&UI, 24, 20 + i as i32 * 22, l, TEXT); }
                for (i, ((x, bw), l)) in buttons(w, labels).into_iter().zip(labels.iter()).enumerate() { button(g, x, h - 46, bw, l, i == *mark); }
            }
            Body::Files { path, items, sel, top, pick } => {
                g.fill(0, 0, w, h, PANEL);
                let (first, rows, foot) = rows(h, pick.as_ref());
                if let Some(p) = pick { g.text_clip(&UI, 16, 8, w - 32, &p.says, MUTED); }
                g.fill(0, first - 42, w, 38, RAISED);
                g.text_clip(&BOLD, 16, first - 33, w - 32, &if path == "/programs" && pick.is_none() { "Programs on this disk".into() } else { crate::name::shown(path) }, TEXT);
                if *sel < *top { *top = *sel; }
                if *sel >= *top + rows { *top = *sel + 1 - rows; }
                for (i, it) in items.iter().enumerate().skip(*top).take(rows) {
                    let y = first + (i - *top) as i32 * 34;
                    if i == *sel && pick.as_ref().is_none_or(|p| p.list || !p.save) { g.round(6, y, w - 12, 32, 8, ACCENT, 70); }
                    let (l, c) = if it.dir { ("", 0xF2B84B) } else { it.about.as_ref().map_or(("=", EDGE), |a| badge(a.family)) };
                    let bad = it.about.as_ref().is_some_and(|a| a.problem.is_some() && !opens(a.family));
                    if it.dir { g.round(17, y + 6, 12, 8, 3, c, 255); g.round(17, y + 9, 26, 17, 4, c, 255); } else { tile(g, 16, y + 3, 26, if bad { mix(c, PANEL, 130) } else { c }, l); }
                    g.text_clip(&UI, 54, y + 6, w - 250, &if it.name == ".." { "Up one folder".into() } else { crate::name::shown(&it.name) }, if bad && pick.is_none() { MUTED } else { TEXT });
                    let kind = it.about.as_ref().map_or(if it.dir { "Folder".into() } else { String::new() }, |a| a.label.clone());
                    g.text_clip(&UI, w - 186, y + 6, 176, &kind, MUTED);
                }
                g.fill(0, h - foot, w, foot, 0x111729);
                g.fill(0, h - foot, w, 1, EDGE);
                if let Some(p) = pick {
                    if p.save {
                        g.text(&UI, 16, h - 111, "Name", MUTED);
                        g.round(72, h - 116, w - 92, 30, 6, RAISED, 255);
                        // The end of a long name is where the next letter goes.
                        let (name, mut left) = (crate::name::shown(&p.name), w - 116);
                        let from = name.char_indices().rev().take_while(|(_, c)| { left -= UI.advance(*c); left >= 0 }).last().map_or(name.len(), |(i, _)| i);
                        let name = &name[from..];
                        g.text(&UI, 82, h - 111, name, TEXT);
                        if !p.list { g.fill(83 + UI.width(name), h - 110, 2, 18, ACCENT); }
                    }
                    g.text_clip(&UI, 16, h - 76, w - 32, &p.why, RED);
                    let labels = choices(p);
                    for (i, ((x, bw), l)) in buttons(w, &labels).into_iter().zip(&labels).enumerate() { button(g, x, h - 46, bw, l, i == 0); }
                } else if let Some(it) = items.get(*sel) {
                    let head = match &it.about { None => "Folder. Double-click to open.".to_string(), Some(a) if a.problem.is_none() => format!("Ready to run  -  {}, {}", a.label, size(it.size)), Some(a) if opens(a.family) => format!("{}, {}. Double-click to {}.", a.label, size(it.size), if a.family == Family::Picture { "look at it" } else { "read" }), Some(a) => format!("Can't run yet  -  {}", a.label) };
                    let ok = it.about.as_ref().is_none_or(|a| a.problem.is_none() || opens(a.family));
                    g.round(16, h - 72, 10, 10, 5, if ok { TEAL } else { RED }, 255);
                    g.text_clip(&BOLD, 34, h - 77, w - 44, &head, TEXT);
                    if let Some(p) = it.about.as_ref().and_then(|a| if opens(a.family) { None } else { a.problem.as_ref() }) {
                        for (i, l) in wrap(&UI, p, w - 50).iter().take(2).enumerate() { g.text(&UI, 34, h - 53 + i as i32 * 21, l, MUTED); }
                    }
                }
            }
            Body::Notes { path, text, only, top, left, .. } => {
                g.fill(0, 0, w, h, PANEL);
                g.fill(0, 0, w, 38, RAISED);
                if let Some(why) = only { g.text_clip(&UI, 16, 9, w - 32, why, MUTED); } else {
                    g.text_clip(&UI, 16, 9, w - 200, &format!("{path}{}", if text.changed { "  (not saved)" } else { "" }), MUTED);
                    button(g, w - 94, 4, 84, "Save", text.changed);
                }
                let rows = ((h - 48) / 18).max(1) as usize;
                *top = (*top).clamp((text.y + 1).saturating_sub(rows), text.y);
                let cols = ((w - 28) / 9).max(1) as usize;
                let at = notes::column(&text.lines[text.y].text, text.x);
                *left = (*left).clamp((at + 1).saturating_sub(cols), at);
                let chosen = text.span();
                for (i, l) in text.lines.iter().enumerate().skip(*top).take(rows) {
                    let py = 44 + (i - *top) as i32 * 18;
                    let mut col = 0;
                    if let Some((a, b)) = chosen && i >= a.0 && i <= b.0 {
                        // The end of a line that is selected with it shows as one cell more.
                        let from = if i == a.0 { notes::column(&l.text, a.1) } else { 0 };
                        let to = if i == b.0 { notes::column(&l.text, b.1) } else { notes::column(&l.text, usize::MAX) + 1 };
                        let (from, to) = (from.clamp(*left, *left + cols) - *left, to.clamp(*left, *left + cols) - *left);
                        g.fill(14 + from as i32 * 9, py, (to - from) as i32 * 9, 18, 0x35508F);
                    }
                    for c in l.text.chars() {
                        if col >= *left + cols { break; }
                        if c != '\t' && col >= *left { g.glyph(&MONO, 14 + (col - *left) as i32 * 9, py, c, TEXT); }
                        col = notes::after(col, c);
                    }
                    if i == text.y { g.fill(14 + (at - *left) as i32 * 9, py + 1, 2, 16, ACCENT); }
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
                let s = match crate::net::state() { (Some(a), i, o) => format!("Network: {}, {} in, {} out", crate::net::dotted(a), size(i), size(o)), _ if crate::safe() => "No network: this is a safe start".into(), _ => "No network".into() };
                g.text(&UI, w - 20 - UI.width(&s), 60, &s, MUTED);
                g.text(&BOLD, 20, 92, "Running programs", TEXT);
                let ps = task::procs();
                if ps.is_empty() { g.text(&UI, 20, 120, "Nothing is running.", MUTED); }
                for (i, p) in ps.iter().enumerate() {
                    let y = 118 + i as i32 * 28;
                    if y > h - 80 { break; }
                    if p.pid == *sel { g.round(12, y - 2, w - 24, 26, 7, ACCENT, 70); }
                    g.text_clip(&UI, 20, y, w - 230, &p.name(), TEXT);
                    let c = p.used() / 10_000_000;
                    g.text(&UI, w - 200, y, &if p.stopped.get() != 0 { "stopped".into() } else { format!("{}.{:02} s", c / 100, c % 100) }, MUTED);
                    g.text(&UI, w - 100, y, &size(p.rss()), MUTED);
                }
                button(g, w - 144, h - 44, 124, "End program", false);
            }
            Body::Settings { page, places, sel, top, why, .. } => {
                g.fill(0, 0, w, h, PANEL);
                let all = offers(page, places);
                *sel = (*sel).min(all.len().saturating_sub(1));
                if *page == Page::Rows {
                    for (i, o) in all.iter().enumerate() {
                        let y = ROWS.0 + i as i32 * ROWS.1;
                        g.round(14, y, w - 28, ROWS.1 - 8, 8, RAISED, 255);
                        if i == *sel { g.round(14, y, w - 28, ROWS.1 - 8, 8, ACCENT, 70); }
                        g.text(&BOLD, 28, y + 10, &o.label, TEXT);
                        g.text_clip(&UI, 160, y + 10, w - 200, &o.more, TEXT);
                        for t in 0..2 { g.line(w - 34, y + 17 + t, w - 29, y + 22 + t, MUTED); g.line(w - 29, y + 22 + t, w - 24, y + 17 + t, MUTED); }
                    }
                    g.text(&UI, 28, 162, "The time now", MUTED);
                    g.text(&BIG, 28, 180, &settings::clock(), TEXT);
                    let mut y = 244;
                    for (s, c) in [(*why, RED), (if keys::has_dead(settings::layout()) { "Letters that take two keys, like ê, can't be typed yet." } else { "" }, MUTED), (if crate::save::keeps() { "" } else { "These choices last until AXIOM is turned off." }, MUTED)] {
                        if !s.is_empty() { for l in wrap(&UI, s, w - 56) { g.text(&UI, 28, y, &l, c); y += 22; } y += 4; }
                    }
                } else {
                    *top = (*top).clamp((*sel + 1).saturating_sub(LIST.2), *sel);
                    g.fill(0, 39, w, 1, EDGE);
                    g.text_clip(&BOLD, 20, 9, w - 124, match page { Page::Places(r) => r, Page::Clock => "Clock", Page::Keys => "Keyboard", _ => "Time zone" }, TEXT);
                    button(g, w - 94, 4, 84, "Back", false);
                    for (i, o) in all.iter().enumerate().skip(*top).take(LIST.2) {
                        let y = LIST.0 + (i - *top) as i32 * LIST.1;
                        if i == *sel { g.round(6, y, w - 12, LIST.1 - 2, 8, ACCENT, 70); }
                        g.text_clip(&UI, 20, y + 4, w / 2 - 20, &o.label, TEXT);
                        g.text_clip(&UI, w / 2 + 10, y + 4, w / 2 - 26, &o.more, MUTED);
                    }
                    // How much more there is, and where this is in it.
                    if all.len() > LIST.2 {
                        let (high, n) = (LIST.1 * LIST.2 as i32 - 2, all.len() as i32);
                        let part = (high * LIST.2 as i32 / n).max(16);
                        g.round(w - 5, LIST.0 + (high - part) * *top as i32 / (n - LIST.2 as i32), 3, part, 1, MUTED, 255);
                    }
                }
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
        self.wins.push(Win { id, title: title.into(), x, y, w, h, body, hidden: false, face: Canvas::new(w, h), stale: true, bare: false, owner: 0, raised: presses() });
        self.dirty = true;
        id
    }
    fn close(&mut self, id: u64) {
        let Some(i) = self.wins.iter().position(|w| w.id == id) else { return };
        let w = self.wins.remove(i);
        if let Body::Term { tty, proc, .. } = &w.body {
            tty.close();
            if let Some(p) = proc { for q in task::procs() { if q.sid.get() == p.pid || q.pid == p.pid { task::signal_proc(&q, 9, Told::SYSTEM); } } }
        }
        self.dirty = true;
    }
    /// Closes a window because a person wants that. One with something to lose asks first, and a program decides itself.
    fn ask_close(&mut self, id: u64) {
        // A menu isn't what they mean, but the window it belongs to. A menu's owner can be a menu too.
        let mut id = id;
        while let Some(o) = self.wins.iter().find(|w| w.id == id && w.bare).map(|w| w.owner).filter(|o| self.wins.iter().any(|w| w.id == *o)) { id = o; }
        let Some(w) = self.wins.iter_mut().find(|w| w.id == id) else { return };
        let (program, early) = (matches!(w.body, Body::Program { .. }), matches!(&w.body, Body::Files { pick: Some(p), .. } if young(p)));
        // A program that waits for an answer can't close.
        if program && let Some(q) = self.question(id) { return self.raise(q); }
        if early { return; }
        let Some(w) = self.wins.iter_mut().find(|w| w.id == id) else { return };
        match &mut w.body {
            Body::Ask { buttons, .. } => { let last = buttons.len() - 1; self.answer(id, last) }
            Body::Notes { path, text, .. } if text.changed => { let t = format!("{} has changes that aren't saved.", short(path)); self.ask("Notes", &t, &["Save", "Don't save", "Cancel"], 0, Some(id), Then::Close(id)) }
            Body::Program { events, asked, .. } => if *asked == 0 { *asked = arch::now_ns(); tell(events, [id as u32, 5, 0, 0, 0, 0]); },
            _ => self.close(id),
        }
    }
    /// Opens a question in place of an older one about the same thing.
    fn ask(&mut self, title: &str, text: &str, labels: &[&str], mark: usize, from: Option<u64>, then: Then) {
        // Behind the first line may be what somebody copied, which is nobody else's business.
        log_passing!("[axiom] question: {}", text.lines().next().unwrap_or(""));
        self.wins.retain(|w| !matches!(w.body, Body::Ask { from: f, .. } if f == from));
        let mut lines = wrap(&UI, text, 400);
        lines.truncate(LINES);
        let h = 84 + lines.len() as i32 * 22;
        let id = self.open(title, 450, h, Body::Ask { lines, buttons: labels.iter().map(|l| l.to_string()).collect(), mark, from, then });
        self.raise(id);
    }
    fn answer(&mut self, id: u64, n: usize) {
        let Some(Body::Ask { then, .. }) = self.wins.iter().find(|w| w.id == id).map(|w| &w.body) else { return };
        let then = *then;
        self.close(id);
        match (then, n) {
            (Then::Close(w), 0) => if self.save(w, After::Close, false) { self.go_on(After::Close, w) },
            (Then::Over(w, after), 0) => if self.save(w, after, true) { self.go_on(after, w) },
            (Then::Close(w), 1) => self.close(w),
            (Then::Paste(w, count), 0) => self.paste(w, Some(count)),
            (Then::Replace(w), 0) => self.choose(w, true),
            (Then::Stop(restart), 0) => self.go_on(After::Stop(restart), 0),
            (Then::Stop(restart), 1) => self.stop(restart),
            (Then::Stuck(w), n) => if let Some(Body::Program { pid, asked, .. }) = self.wins.iter_mut().find(|x| x.id == w).map(|w| &mut w.body) {
                // Even when ended it has a moment left, in which it shouldn't be asked about again.
                *asked = arch::now_ns();
                if n == 0 && let Some(p) = task::proc(*pid) { task::signal_proc(&p, 9, Told::SYSTEM); }
            },
            _ => {}
        }
    }
    /// A text is saved now. When turning off, the first one that can't be saved keeps AXIOM on.
    fn go_on(&mut self, after: After, id: u64) {
        match after {
            After::Nothing => {}
            After::Close => self.close(id),
            After::Stop(restart) => {
                let all: Vec<u64> = self.wins.iter().filter(|w| matches!(&w.body, Body::Notes { text, .. } if text.changed)).map(|w| w.id).collect();
                if all.into_iter().all(|id| self.save(id, after, false)) { self.stop(restart) }
            }
        }
    }
    fn ask_stop(&mut self, restart: bool) {
        let mut names: Vec<String> = self.wins.iter().filter_map(|w| match &w.body { Body::Notes { path, text, .. } if text.changed => Some(short(path)), _ => None }).collect();
        if names.is_empty() { return self.stop(restart); }
        if names.len() > 6 { let more = names.len() - 5; names.truncate(5); names.push(format!("and {more} more")); }
        self.ask(if restart { "Restart" } else { "Turn off" }, &format!("Notes has changes that aren't saved: {}.", names.join(", ")), &["Save all", if restart { "Restart anyway" } else { "Turn off anyway" }, "Cancel"], 0, None, Then::Stop(restart));
    }
    /// Turning off draws on the screen itself, so it waits for `tick` to be done with the desktop.
    fn stop(&mut self, restart: bool) { if crate::save::may_stop() { self.stopping = Some(restart) } }
    /// Brings a window to the front. A question and the window it is about come together, the question on top.
    fn raise(&mut self, id: u64) {
        let from = self.wins.iter().find(|w| w.id == id).and_then(|w| match w.body { Body::Ask { from, .. } => from, _ => None });
        for id in from { self.lift(id); }
        self.lift(id);
        let mut at = id;
        while let Some(q) = self.question(at) { self.lift(q); at = q; }
    }
    /// A new window of a program whose box for a file waits for an answer: the box stays in front of it.
    fn under_its_box(&mut self, id: u64) { if self.wins.last().is_some_and(|w| w.id == id) && self.question(id).is_some() { self.raise(id); } }
    /// The question about this window that waits for an answer, or the box for a file that its program waits for.
    fn question(&self, id: u64) -> Option<u64> {
        let of = self.wins.iter().find(|w| w.id == id).and_then(|w| match w.body { Body::Program { of, .. } => Some(of), _ => None });
        self.wins.iter().find(|w| matches!(w.body, Body::Ask { from: Some(f), .. } if f == id)).map(|w| w.id).or_else(|| self.picks(of?))
    }
    /// The box in which somebody chooses a file for the program with these windows.
    fn picks(&self, of: i32) -> Option<u64> { self.wins.iter().find(|w| matches!(&w.body, Body::Files { pick: Some(p), .. } if p.of == of)).map(|w| w.id) }
    /// The answer to a program that asked for a file.
    fn chosen(&mut self, id: u64, path: String) { unpick(id); self.picked.push((id, path)); }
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
        match task::spawn(path, args, cwd, Some(&tty)) {
            Ok(p) => { self.open(title, cols as i32 * 9 + 12, rows as i32 * 18 + 8, Body::Term { tty, proc: Some(p), ended: false, scroll: 0, paste: None }); }
            Err(e) => message(title, &e),
        }
    }
    fn run(&mut self, path: &str) {
        let (dir, name) = fs::split(path);
        let Ok(n) = fs::lookup(path) else { return };
        if !n.is_file() { return message(name, "It isn't a file with text in it."); }
        // A page goes to the app for it, whatever is in it. Without one, everything is as if there were no apps.
        if let Some(kind) = for_an_app(name) {
            let mut there = false;
            each_app(|_, a, _| there |= a.opens(kind));
            if there { return self.known("/axiom/open", &[path.into()], dir, name, format!("{name} wasn't opened")); }
        }
        // Text in other alphabets' old encodings can be looked at. A picture can't: it has zeros in it.
        let a = exec::identify(name, &n, &fs::Eyes::KERNEL);
        let text = if a.family == Family::Document { is_text(&n, a.label == "Document") } else { Ok(false) };
        match a.problem {
            _ if a.family == Family::Picture => self.hidden("/axiom/viewer", &[path.into()], dir, name),
            _ if text == Err(12) => message(name, "There isn't enough free memory to open this. Close something and try again."),
            _ if text.is_err() => message(name, trouble(5)),
            Some(_) if text == Ok(true) => self.notes(path),
            Some(p) => message(&format!("{name} can't run yet"), &format!("{}. {p}", a.label)),
            None if a.gui => self.hidden(path, &[], dir, name),
            None => self.terminal(path, &[], dir, name),
        }
    }
    /// Starts a program that has a window of its own. What it says is shown if it fails.
    fn hidden(&mut self, path: &str, args: &[String], dir: &str, name: &str) {
        let tty = Tty::new(Screen::Window(RefCell::new(Term::new(400, 40))), 400, 40);
        match task::spawn(path, args, dir, Some(&tty)) { Ok(p) => self.quiet.push((p, tty, None)), Err(e) => message(name, &e) }
    }
    /// The same with other words over that.
    fn known(&mut self, path: &str, args: &[String], dir: &str, name: &str, over: String) {
        let before = self.quiet.len();
        self.hidden(path, args, dir, name);
        if let Some(q) = self.quiet.get_mut(before) { q.2 = Some(over); }
    }
    fn notes(&mut self, path: &str) {
        let cant = |why: &str| { log_passing!("[axiom] Notes can't open {}: {why}", short(path)); message("Notes can't open this file", why) };
        let file = match fs::resolve(path, true) { Ok(f) => Some(f), Err(2) => None, Err(e) => return cant(trouble(e)) };
        if let Some((n, _)) = &file && !n.is_file() { return cant(if n.is_dir() { trouble(21) } else { "It isn't a file with text in it." }); }
        let seen = file.as_ref().map(|(n, _)| (n.ino, n.ver.get()));
        // Two windows with one file would save over each other. Changes that are in neither the file nor this look come first.
        let open = self.wins.iter().find_map(|w| match &w.body { Body::Notes { path: p, text, seen: s, .. } if p == path || s.is_some_and(|s| seen.is_some_and(|n| n.0 == s.0)) => Some((w.id, text.changed)), _ => None });
        if let Some((id, true)) = open { return self.raise(id); }
        let (text, mode, only) = match &file {
            None => (Text::open(b""), 0o644, None),
            Some((n, real)) => {
                // The lines take more room here than in the file. An empty window would be worse than none: saving it would lose the file.
                let read = n.read(|b| (!mem::tight(Text::cost(b, mem::heap_cost) as usize)).then(|| (Text::open(b), core::str::from_utf8(b).is_ok())));
                if read.as_ref().is_err_and(|e| *e == 5) { return cant(trouble(5)); }
                let Ok(Some((text, utf8))) = read else { return cant(&format!("There isn't enough free memory to open {}. Close something and try again.", short(path))) };
                (text, n.mode.get(), if real.starts_with("/proc/") { Some("AXIOM makes this file itself, so it can only be read here.") }
                    else if n.len() > 4 << 20 { Some("This file is too big to change here.") }
                    else if !utf8 { Some("This file isn't plain text AXIOM can write, so it can only be read here.") } else { None })
            }
        };
        let title = if only.is_some() { format!("{} - Notes", short(path)) } else { "Notes".into() };
        let body = Body::Notes { path: path.into(), text, seen, mode, only, top: 0, left: 0 };
        match open {
            Some((id, _)) => { if let Some(w) = self.wins.iter_mut().find(|w| w.id == id) { (w.body, w.title) = (body, title); } self.raise(id) }
            None => { self.open(&title, 640, 440, body); }
        }
    }
    fn act(&mut self, d: Do) {
        match d {
            Do::Terminal => self.terminal("/axiom/shell", &[], "/home", "Terminal"),
            Do::Files(p) => { let items = list(&p, false); self.open(if p == "/programs" { "Programs" } else { "Files" }, 620, 470, Body::Files { path: p, items, sel: 0, top: 0, pick: None }); }
            Do::Notes(p) => self.notes(if p.is_empty() { "/home/notes.txt" } else { &p }),
            Do::Monitor => { self.open("Monitor", 480, 420, Body::Monitor { sel: 0, last: 0 }); }
            Do::Settings => {
                if let Some(id) = self.wins.iter().find(|w| matches!(w.body, Body::Settings { .. })).map(|w| w.id) { return self.raise(id); }
                if mem::tight(480 * 370 * 4) { return message("Settings", trouble(12)); }
                self.open("Settings", 480, 370, Body::Settings { page: Page::Rows, places: Vec::new(), sel: 0, top: 0, why: "", since: 0 });
            }
            // `tick` does this one: the desktop may not be borrowed then.
            Do::Choose(..) => {}
            Do::About => { self.open("About AXIOM", 480, 350, Body::About); }
            Do::Run(p) => self.run(&p),
            // It has a window of its own, which comes by itself: a Terminal beside it would only be in the way.
            Do::App(name, start, person) => {
                let over = format!("{name} stopped");
                if person { self.known("/axiom/as-person", &[start], "/home", &name, over) } else { self.known(&start, &[], "/home", &name, over) }
            }
            Do::GetBrave(first) => {
                let there = self.quiet.iter().find(|q| *q.0.exe.borrow() == GET_BRAVE && q.0.exited.get().is_none()).map(|q| q.0.pid);
                if let Some(id) = self.wins.iter().find(|w| matches!(w.body, Body::Program { pid, .. } if Some(pid) == there)).map(|w| w.id) { return self.raise(id); }
                let how: &[String] = if first { &["--start".into()] } else { &[] };
                self.known(GET_BRAVE, how, "/home", "Get Brave", "Get Brave stopped".into());
            }
            Do::Restart | Do::Off => self.ask_stop(matches!(d, Do::Restart)),
        }
    }
    fn menu_items(&self) -> Vec<Line> {
        let line = |name: &str, does| Line { name: name.into(), does, icon: None };
        let own = [line("Terminal", Do::Terminal), line("Programs", Do::Files("/programs".into())), line("Files", Do::Files("/home".into())), line("Notes", Do::Notes(String::new())), line("Monitor", Do::Monitor), line("Settings", Do::Settings), line("About AXIOM", Do::About)];
        // As many apps and programs as the screen has room for: AXIOM's own lines and the two below always have to be in sight.
        let most = ((self.h - BAR - 28) / 32).min(18) as usize - 2;
        let mut brave = !has_get_brave();
        each_app(|id, _, _| brave |= id == "brave");
        let mut v = our_apps(most.saturating_sub(own.len() + !brave as usize).min(6));
        if !brave { v.push(line("Get Brave", Do::GetBrave(false))); }
        v.extend(own);
        for i in list("/programs", false) { if i.about.as_ref().is_some_and(|a| a.problem.is_none()) && v.len() < most { v.push(line(&i.name, Do::Run(format!("/programs/{}", i.name)))); } }
        v.push(line("Restart", Do::Restart));
        v.push(line("Turn off", Do::Off));
        v
    }
    fn menu_box(&self) -> (i32, i32, i32, i32) { let n = self.menu.as_ref().map_or(0, |m| m.len()) as i32; let h = n * 32 + 20; (8, self.h - BAR - h - 8, 250, h) }
    fn task_x(&self, i: usize) -> (i32, i32) { let w = task_width(self.w, self.by_age().len()); (116 + i as i32 * w, w - 6) }
    /// Taskbar order stays put while windows change places on screen. A program's menus have no place there.
    fn by_age(&self) -> Vec<u64> { let mut v: Vec<u64> = self.wins.iter().filter(|w| !w.bare).map(|w| w.id).collect(); v.sort(); v }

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
            if x >= bx && x < bx + bw && y >= by + 10 && y < by + bh - 10 { if let Some(l) = m.into_iter().nth(((y - by - 10) / 32) as usize) { self.queue.push(l.does); } return; }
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
        if let Some(w) = self.wins.last_mut() && w.bare && !(x >= w.x && x < w.x + w.w && y >= w.y && y < w.y + w.h) && let Body::Program { events, .. } = &mut w.body { tell(events, [w.id as u32, 8, (x - w.x) as u32, (y - w.y) as u32, 0, 0]); return; }
        let hit = self.wins.iter().rev().find(|w| !w.hidden && x >= w.x - 4 && x < w.x + w.w + 4 && y >= w.y - TITLE && y < w.y + w.h + 4).map(|w| w.id);
        let Some(id) = hit else {
            for (_, i) in ICONS { let (ix, iy) = icon_at(self.h, i); if x >= ix - 10 && x < ix + 68 && y >= iy - 6 && y < iy + 76 && double { self.queue.push(icon_do(i)); } }
            return;
        };
        self.raise(id);
        // A window with a question waits for the answer, and a box that has only just come isn't what they clicked at.
        if self.question(id).is_some() || matches!(&self.wins.last().unwrap().body, Body::Files { pick: Some(p), .. } if young(p)) { return; }
        let w = self.wins.last_mut().unwrap();
        let (lx, ly) = (x - w.x, y - w.y);
        if ly < 0 {
            if lx >= w.w - 34 { self.ask_close(id); }
            else if lx >= w.w - 66 && !matches!(w.body, Body::Ask { .. }) { w.hidden = true; }
            else { self.drag = Drag::Move(id, lx, ly); }
            return;
        }
        let sizable = !matches!(w.body, Body::Program { .. } | Body::Message { .. } | Body::Ask { .. } | Body::About | Body::Settings { .. });
        if sizable && lx > w.w - 14 && ly > w.h - 14 { self.drag = Drag::Size(id, w.w - lx, w.h - ly); return; }
        // Whoever clicks twice may move a little, and still means the word.
        self.drag = if double && matches!(w.body, Body::Term { .. } | Body::Notes { .. }) { Drag::No } else { Drag::Inside(id) };
        let (ww, hh) = (w.w, w.h);
        match &mut w.body {
            Body::Program { events, .. } => tell(events, [id as u32, 3, lx as u32, ly as u32, if right { 2 } else { 1 }, double as u32]),
            Body::Message { .. } => if lx > ww - 104 && ly > hh - 50 { self.close(id) },
            Body::Ask { buttons: labels, .. } => if (hh - 46..hh - 16).contains(&ly) && let Some(n) = buttons(ww, labels).iter().position(|(x, w)| (*x..x + w).contains(&lx)) { self.answer(id, n) },
            Body::Files { items, sel, top, pick, .. } => {
                let (first, rows, foot) = rows(hh, pick.as_ref());
                if ly >= first && ly < (first + rows as i32 * 34).min(hh - foot) { let i = *top + ((ly - first) / 34) as usize; if i < items.len() { *sel = i; if let Some(p) = pick { p.mean(&items[i]); } if double { self.enter(id); } } }
                else if let Some(p) = pick {
                    if (hh - 46..hh - 16).contains(&ly) && let Some(n) = buttons(ww, &choices(p)).iter().position(|(x, w)| (*x..x + w).contains(&lx)) { if n == 0 { self.enter(id) } else { self.close(id) } }
                    else if p.save && (hh - 116..hh - 86).contains(&ly) { p.list = false; }
                }
            }
            Body::Notes { text, top, left, .. } => {
                // Only a press in the text selects something.
                if ly < 38 { self.drag = Drag::No; if lx > ww - 94 { self.save(id, After::Nothing, false); } }
                else if !right {
                    text.begin(false);
                    text.put(*top + ((ly - 44).max(0) / 18) as usize, *left + ((lx - if double { 14 } else { 10 }).max(0) / 9) as usize);
                    if double { text.word(); } else { text.begin(true); }
                }
            }
            Body::Term { tty, scroll, .. } => if !right && let Screen::Window(t) = &tty.screen {
                let t = &mut *t.borrow_mut();
                let at = t.place(lx, ly, *scroll);
                t.sel = if double { t.word(t.place(lx - 4, ly, *scroll)) } else { Some((at, at)) };
            }
            Body::Monitor { sel, .. } => {
                if ly > hh - 46 && lx > ww - 146 { if let Some(p) = task::proc(*sel) { task::signal_proc(&p, 9, Told::SYSTEM); } }
                else if ly >= 116 { if let Some(p) = task::procs().get(((ly - 116) / 28) as usize) { *sel = p.pid; } }
            }
            // Whoever clicks twice at a row, or three times, didn't mean what lies there once the list is open.
            Body::Settings { page, places, sel, top, why, since } => if !right && !just_opened(*since) {
                *why = "";
                let (first, high, n) = if *page == Page::Rows { ROWS } else { LIST };
                if *page != Page::Rows && ly < 38 { if lx > ww - 94 { self.back(id); } }
                else if ly >= first && ((ly - first) / high) < n as i32 {
                    let i = if *page == Page::Rows { 0 } else { *top } + ((ly - first) / high) as usize;
                    if i < offers(page, places).len() { *sel = i; self.take(id); }
                }
            }
            _ => {}
        }
    }
    /// Does what the marked line of the Settings window says.
    fn take(&mut self, id: u64) {
        let Some(w) = self.wins.iter_mut().find(|w| w.id == id) else { return };
        let Body::Settings { page, places, sel, top, why, since } = &mut w.body else { return };
        w.stale = true;
        *why = "";
        match offers(page, places).into_iter().nth(*sel).map(|o| o.to) {
            Some(To::Page(p)) => {
                if p == Page::Regions { *places = settings::places(); if places.is_empty() { *why = "The list of places can't be read."; return; } }
                if p == Page::Rows { *places = Vec::new(); }
                (*page, *top, *since) = (p, 0, arch::now_ns());
                *sel = in_use(&offers(page, places));
            }
            Some(To::Choose(key, value)) => {
                *sel = match page { Page::Clock => 1, Page::Keys => 2, _ => 0 };
                (*page, *places, *since) = (Page::Rows, Vec::new(), arch::now_ns());
                self.queue.push(Do::Choose(key, value));
            }
            None => {}
        }
    }
    /// One step back there. From the three rows there is none.
    fn back(&mut self, id: u64) {
        let Some(w) = self.wins.iter_mut().find(|w| w.id == id) else { return };
        let Body::Settings { page, places, sel, top, since, .. } = &mut w.body else { return };
        w.stale = true;
        (*top, *since) = (0, arch::now_ns());
        match core::mem::replace(page, Page::Rows) {
            Page::Places(r) => { *page = Page::Regions; *sel = offers(page, places).iter().position(|o| matches!(&o.to, To::Page(Page::Places(p)) if *p == r)).unwrap_or(0); }
            Page::Rows => {}
            p => { *sel = match p { Page::Clock => 1, Page::Keys => 2, _ => 0 }; *places = Vec::new(); }
        }
    }
    /// Copies what is selected in a window. True: it is on the clipboard now.
    fn copy(&mut self, id: u64) -> bool {
        const FEW: &str = "There isn't enough free memory to copy this.";
        let text = match self.wins.iter().find(|w| w.id == id).map(|w| &w.body) {
            Some(Body::Term { tty, .. }) => { let Screen::Window(t) = &tty.screen else { return false }; let t = t.borrow(); if t.sel.is_none() { Ok(None) } else if mem::tight(8 * (t.back.len() + t.rows) * t.cols) { Err(FEW) } else { Ok(t.selected()) } }
            Some(Body::Notes { text, .. }) if text.span().is_some() => if text.chosen() > CLIP_MAX { Err(MUCH) } else if mem::tight(mem::heap_cost(text.chosen() + 1) as usize) { Err(FEW) } else { Ok(Some(text.selected())) },
            _ => Ok(None),
        };
        match text.map(|t| t.map(|t| clip_set(t.as_bytes()))) {
            Ok(None) => false,
            Ok(Some(Ok(_))) => true,
            Ok(Some(Err(e))) => { message("Not copied", if e == 12 { FEW } else { MUCH }); false }
            Err(why) => { message("Not copied", why); false }
        }
    }
    /// Pastes into a window. `sure`: they said yes to the question about it, when the clipboard had this count.
    fn paste(&mut self, id: u64, sure: Option<u64>) {
        let (clip, count) = clip_get();
        let clip = core::str::from_utf8(clip).unwrap_or("");
        if clip.is_empty() { return; }
        let Some(w) = self.wins.iter_mut().find(|w| w.id == id) else { return };
        w.stale = true;
        match &mut w.body {
            Body::Term { tty, ended: false, paste: paste @ None, scroll, .. } => {
                let Screen::Window(t) = &tty.screen else { return };
                if mem::tight(3 * mem::heap_cost(clip.len() + 64) as usize) { return message("Not pasted", "There isn't enough free memory to paste this."); }
                let marked = tty.marked();
                let mut s = pasted(clip);
                if !marked && s.ends_with('\r') { s.pop(); }
                let n = s.matches('\r').count() + 1;
                if !marked && n > 1 && sure != Some(*count) {
                    let t = format!("This text has {n} lines. The program may run each as a command.\nIt begins with: {}", brief(clip.lines().next().unwrap_or("")));
                    return self.ask("Terminal", &t, &["Paste", "Cancel"], 1, Some(id), Then::Paste(id, *count));
                }
                *scroll = 0;
                let text = if marked { [b"\x1b[200~", s.as_bytes(), b"\x1b[201~"].concat() } else { s.into_bytes() };
                *paste = Some(Paste { end: text.len(), text, at: 0, marked });
            }
            Body::Notes { text, only: None, .. } => {
                if text.would_be(clip) > 4 << 20 { return message("Not pasted", "With this the text would be longer than 4 MB, which is too much for Notes."); }
                if !put(text, clip) { message("Not pasted", "There isn't enough free memory to paste this."); }
            }
            _ => {}
        }
    }
    /// Takes the end of a selection to where the pointer is. `on`: over the edge it goes on by a line.
    fn pull(&mut self, on: bool) {
        let Drag::Inside(id) = self.drag else { return };
        if self.buttons & 1 == 0 { return; }
        let (mx, my) = (self.mx, self.my);
        let Some(w) = self.wins.iter_mut().find(|w| w.id == id) else { return };
        let (x, y) = (mx - w.x, my - w.y);
        let over = if y < 0 { -1 } else if y >= w.h { 1 } else { 0 };
        if on && over == 0 { return; }
        match &mut w.body {
            Body::Term { tty, scroll, .. } => if let Screen::Window(t) = &tty.screen {
                let t = &mut *t.borrow_mut();
                if on { *scroll = if over < 0 { (*scroll + 1).min(t.back.len()) } else { scroll.saturating_sub(1) }; }
                // Something else may be written there by now, and then nothing is selected any more.
                let at = t.place(x, y, *scroll);
                if let Some(s) = &mut t.sel { s.1 = at; }
            },
            Body::Notes { text, top, left, .. } if text.mark.is_some() => {
                let rows = ((w.h - 48) / 18).max(1);
                let line = if on { (text.y as i32 + over).max(0) as usize } else { *top + ((y - 44).max(0) / 18).min(rows - 1) as usize };
                text.put(line, *left + ((x - 10).max(0) / 9) as usize);
            }
            _ => return,
        }
        w.stale = true;
        self.dirty = true;
    }
    fn enter(&mut self, id: u64) {
        let Some(w) = self.wins.iter_mut().find(|w| w.id == id) else { return };
        let Body::Files { path, items, sel, pick, .. } = &mut w.body else { return };
        if pick.is_some() { return self.choose(id, false); }
        let Some(it) = items.get(*sel) else { return };
        let full = fs::normalize(path, &it.name);
        if it.dir { w.title = if full == "/programs" { "Programs".into() } else { "Files".into() }; self.go(id, full); }
        else { self.queue.push(Do::Run(full)); }
    }
    /// Shows another folder in a window with files.
    fn go(&mut self, id: u64, full: String) {
        let Some(w) = self.wins.iter_mut().find(|w| w.id == id) else { return };
        let Body::Files { path, items, sel, top, pick } = &mut w.body else { return };
        let from = core::mem::replace(path, full);
        *items = list(path, pick.is_some());
        *top = 0;
        *sel = items.iter().position(|i| fs::normalize(path, &i.name) == from).unwrap_or(0);
        if let Some(p) = pick { p.list = false; }
        w.stale = true;
    }
    /// The person means this file, or this name. Never starts anything. `yes`: they said that the file they were asked about may be replaced.
    fn choose(&mut self, id: u64, yes: bool) {
        let Some(w) = self.wins.iter_mut().find(|w| w.id == id) else { return };
        let Body::Files { path, items, sel, pick: Some(p), .. } = &mut w.body else { return };
        w.stale = true;
        p.why.clear();
        let far = |full: &str| crate::name::len(full) >= LONGEST;
        const FAR: &str = "This is inside too many folders for a program to find it.";
        if let Some(it) = items.get(*sel).filter(|i| !p.save || p.list && i.dir) {
            let full = fs::normalize(path, &it.name);
            match fs::lookup(&full) {
                Ok(n) if n.is_dir() => return self.go(id, full),
                Ok(n) if n.is_file() && !far(&full) => return self.chosen(id, full),
                Ok(n) => p.why = if n.is_file() { FAR } else { "Only a file with something in it can be opened here." }.into(),
                Err(_) => p.why = "This isn't there any more.".into(),
            }
            return;
        }
        if !p.save { return; }
        let Ok(folder) = fs::lookup(path) else { p.why = "This folder isn't there any more.".into(); return };
        // The name as it is written there, if it is there.
        let real = |name: &str| if fs::lookup(&fs::normalize(path, name)).is_ok() { Some(name.to_string()) } else { folder.list().into_iter().map(|i| i.0).find(|n| p.loose && n.to_lowercase() == name.to_lowercase()) };
        let mut name = p.name.clone();
        if name.is_empty() { p.why = "Type a name for the file first.".into(); return; }
        if let Some(c) = name.chars().find(|c| odd(*c, p.loose)) { p.why = if c == '/' { "A name can't have / in it.".into() } else if c.is_control() { "A name can't have a sign in it that nobody sees.".into() } else { format!("This program can't use a name with {c} in it.") }; return; }
        // Many programs cut it off, and would write to another file than the one that was asked about here.
        if name.ends_with(char::is_whitespace) { p.why = "A name can't end with a space.".into(); return; }
        if matches!(&name[..], "." | "..") { p.why = "This name means a folder.".into(); return; }
        if let Some(n) = real(&name) && fs::lookup(&fs::normalize(path, &n)).is_ok_and(|n| n.is_dir()) { p.name = p.first.clone(); let full = fs::normalize(path, &n); return self.go(id, full); }
        if !name.contains('.') && !p.ending.is_empty() { name = format!("{name}.{}", p.ending); }
        if crate::name::len(&name) > crate::name::LONGEST { p.why = "This name is too long.".into(); return; }
        let name = real(&name).unwrap_or(name);
        let full = fs::normalize(path, &name);
        if far(&full) { p.why = FAR.into(); return; }
        match fs::lookup(&full) {
            Ok(n) if n.is_dir() => self.go(id, full),
            Ok(n) if n.is_file() => {
                // Another file may have come in its place while they thought, or somebody wrote to it. That one they know nothing of.
                let this = (full, n.ino, n.ver.get());
                if yes && p.sure == this { return self.chosen(id, this.0); }
                p.sure = this;
                self.ask("Replace this file?", &format!("{} is already here. Saving will replace it.", brief(&name)), &["Replace", "Cancel"], 1, Some(id), Then::Replace(id));
            }
            Ok(_) => p.why = "What has this name isn't a file with something in it.".into(),
            Err(_) => self.chosen(id, full),
        }
    }
    /// Puts a text in its file. False: it isn't there, and a message says why or a question asks what to do, which
    /// then goes on with `after`. `over`: they said yes to that question.
    fn save(&mut self, id: u64, after: After, over: bool) -> bool {
        let Some(Body::Notes { path, text, seen, mode, only: None, .. }) = self.wins.iter_mut().find(|w| w.id == id).map(|w| &mut w.body) else { return true };
        let file = fs::lookup(path);
        if !text.changed && file.is_ok() { return true; }
        let name = short(path);
        if let Ok(n) = &file && !over && n.is_file() && *seen != Some((n.ino, n.ver.get())) {
            self.ask("Notes", &format!("{name} was changed by another program since you opened it."), &["Save mine", "Cancel"], 0, Some(id), Then::Over(id, after));
            return false;
        }
        let done = if mem::tight(mem::heap_cost(text.len()) as usize) { Err(trouble(12)) } else {
            match file {
                Ok(n) => n.replace(text.bytes()).map(|_| n).map_err(trouble),
                // The file is gone, or there never was one. Its folder isn't made again: they may have deleted it on purpose.
                Err(2) => match fs::create(path, fs::Node::new(fs::Kind::File(fs::Data::Own(text.bytes())), *mode)) {
                    Ok(n) => Ok(n),
                    Err(36) => Err(trouble(36)),
                    Err(_) => Err("The folder it was in isn't there any more."),
                },
                Err(e) => Err(trouble(e)),
            }
        };
        match done {
            Ok(n) => { *seen = Some((n.ino, n.ver.get())); text.changed = false; if let Some(w) = self.wins.iter_mut().find(|w| w.id == id) { w.stale = true; } self.dirty = true; true }
            Err(why) => { message(&format!("{name} isn't saved"), &format!("{why} What you wrote is still in its window.")); false }
        }
    }
    fn mouse(&mut self, abs: bool, x: i32, y: i32, b: u8, wheel: i32) {
        let old = (self.mx, self.my);
        (self.mx, self.my) = if abs { ((x as i64 * self.w as i64 / 65535) as i32, (y as i64 * self.h as i64 / 65535) as i32) } else { (self.mx + x, self.my + y) };
        (self.mx, self.my) = (self.mx.clamp(0, self.w - 1), self.my.clamp(0, self.h - 1));
        let moved = old != (self.mx, self.my);
        let was = core::mem::replace(&mut self.buttons, b);
        self.dirty |= moved || was != b;
        let (mx, my, bar) = (self.mx, self.my, self.h - BAR);
        // Programs that wait for a file hear of nothing else meanwhile, but that a button was let go.
        let busy: Vec<i32> = self.wins.iter().filter_map(|w| match &w.body { Body::Files { pick: Some(p), .. } => Some(p.of), _ => None }).collect();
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
                        if proc.is_some() { task::signal_group(tty.pgrp.get(), 28, Told::SYSTEM); }
                    }
                    w.face = Canvas::new(w.w, w.h);
                    w.stale = true;
                },
                _ => {
                    let inside = if let Drag::Inside(id) = self.drag { Some(id) } else { None };
                    let top = self.wins.iter_mut().rev().find(|w| !w.hidden && (inside == Some(w.id) || inside.is_none() && mx >= w.x && mx < w.x + w.w && my >= w.y - TITLE && my < w.y + w.h));
                    if let Some(w) = top && let Body::Program { events, of, .. } = &mut w.body && !busy.contains(of) && (inside.is_some() || my >= w.y) {
                        let e = [w.id as u32, 2, (mx - w.x) as u32, (my - w.y) as u32, b as u32, 0];
                        // Only the latest position matters to a program that is behind.
                        match events.back_mut() { Some(l) if l[1] == 2 => { *l = e; *SEEN.get() += 1; } _ => if events.len() < 256 { tell(events, e) } }
                    }
                }
            }
        }
        if moved { self.pull(false); }
        if b & 1 != 0 && was & 1 == 0 { self.click(false); }
        if b & 4 != 0 && was & 4 == 0 && self.menu.is_none() && let Some(id) = self.wins.iter().rev().find(|w| !w.hidden && mx >= w.x && mx < w.x + w.w && my >= w.y - TITLE && my < w.y + w.h).filter(|w| my >= w.y && my < bar && matches!(w.body, Body::Term { .. })).map(|w| w.id) {
            self.raise(id);
            if self.question(id).is_none() { self.paste(id, None); }
        }
        if b & 2 != 0 && was & 2 == 0 { self.click(true); }
        if was & 3 != 0 && b & 3 == 0 {
            if let Drag::Inside(id) = self.drag && let Some(w) = self.wins.iter_mut().find(|w| w.id == id) && let Body::Program { events, .. } = &mut w.body {
                tell(events, [id as u32, 4, (mx - w.x) as u32, (my - w.y) as u32, if was & 2 != 0 { 2 } else { 1 }, 0]);
            }
            self.drag = Drag::No;
        }
        if wheel != 0 && let Some(w) = self.wins.iter_mut().rev().find(|w| !w.hidden && mx >= w.x && mx < w.x + w.w && my >= w.y && my < w.y + w.h) {
            w.stale = true;
            self.dirty = true;
            match &mut w.body {
                Body::Term { tty, scroll, .. } => if let Screen::Window(t) = &tty.screen { *scroll = (*scroll as i32 - wheel * 3).clamp(0, t.borrow().back.len() as i32) as usize },
                Body::Files { items, sel, .. } => *sel = (*sel as i32 + wheel).clamp(0, items.len() as i32 - 1) as usize,
                Body::Settings { page, places, sel, .. } => *sel = (*sel as i32 + wheel).clamp(0, offers(page, places).len() as i32 - 1) as usize,
                Body::Notes { text, .. } => { text.begin(matches!(self.drag, Drag::Inside(id) if id == w.id)); text.go((text.y as i32 + wheel * 3).max(0) as usize) }
                Body::Program { events, of, .. } => if !busy.contains(of) { tell(events, [w.id as u32, 7, wheel as u32, 0, 0, 0]) },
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
        // The window a key was pressed in hears that it is let go, even if another is in front by then. Otherwise it goes on as if
        // Alt were down after Alt+Tab.
        let was = self.held.iter().position(|h| h.0 == k.code).map(|i| self.held.swap_remove(i).1);
        if k.down { self.held.push((k.code, id)); }
        let id = was.filter(|was| !k.down && self.wins.iter().any(|w| w.id == *was)).unwrap_or(id);
        // Shift, Control or Alt alone may be the beginning of Alt+F4, which means this window and not what would come in front of it.
        let alone = matches!(k.code, 0x2A | 0x36 | 0x1D | 0x9D | 0x38 | 0xB8);
        if k.down && self.wins.iter().any(|w| w.id == id && matches!(w.body, Body::Program { of, .. } if self.picks(of).is_some())) { if !alone { self.raise(id); } return; }
        let w = self.wins.iter_mut().find(|w| w.id == id).unwrap();
        if let Body::Program { events, .. } = &mut w.body {
            if events.len() < 256 { tell(events, [id as u32, if k.down { 1 } else { 6 }, k.code as u32, k.ch as u32, k.shift as u32 | (k.ctrl as u32) << 1 | (k.alt as u32) << 2 | (k.third as u32) << 3 | (k.caps as u32) << 4, k.layout as u32]); }
            return;
        }
        // Shift, Control and Alt alone mean nothing here.
        if !k.down || alone { return; }
        w.stale = true;
        let step = |v: usize, max: usize, up: usize, down: usize| match k.code { ps2::UP => v.saturating_sub(1), ps2::DOWN => (v + 1).min(max), ps2::PGUP => v.saturating_sub(up), ps2::PGDN => (v + down).min(max), _ => v };
        match &mut w.body {
            Body::Term { tty, ended, scroll, paste, .. } => {
                // With Control, C is the same character whether Shift is down or not.
                if k.ctrl && k.shift && k.code == 0x2E { self.copy(id); return; }
                if k.ctrl && k.shift && k.code == 0x2F { return self.paste(id, None); }
                let app = matches!(&tty.screen, Screen::Window(t) if t.borrow().app_keys);
                if k.shift && matches!(k.code, ps2::PGUP | ps2::PGDN) && let Screen::Window(t) = &tty.screen {
                    *scroll = if k.code == ps2::PGUP { (*scroll + 12).min(t.borrow().back.len()) } else { scroll.saturating_sub(12) };
                    return;
                }
                if *ended {
                    if matches!(k.ch, '\r' | '\x1b') || !matches!(&tty.screen, Screen::Window(t) if t.borrow().sel.is_some_and(|(a, b)| a != b)) { self.close(id); }
                    return;
                }
                *scroll = 0;
                // The program still has to hear that the paste is over, or it would take all that follows for a part of it.
                if matches!(k.ch, '\x03' | '\x1a') && paste.take().is_some_and(|p| p.marked && p.at > 0 && p.at < p.end) { tty.input(b"\x1b[201~"); }
                // What is typed while something is pasted comes after it.
                let mut send = |b: &[u8]| match paste { Some(p) => if p.text.len() < p.end + PIECE { p.text.extend_from_slice(b) }, None => tty.input(b) };
                let arrow = |c: u8| [27, if app { b'O' } else { b'[' }, c];
                match k.code {
                    ps2::UP => send(&arrow(b'A')), ps2::DOWN => send(&arrow(b'B')), ps2::RIGHT => send(&arrow(b'C')), ps2::LEFT => send(&arrow(b'D')),
                    ps2::HOME => send(&arrow(b'H')), ps2::END => send(&arrow(b'F')), ps2::PGUP => send(b"\x1b[5~"), ps2::PGDN => send(b"\x1b[6~"),
                    ps2::DEL => send(b"\x1b[3~"), ps2::INS => send(b"\x1b[2~"),
                    c @ 0x3B..=0x3E => send(&[27, b'O', b'P' + c - 0x3B]),
                    c @ 0x3F..=0x44 => send([&b"\x1b[15~"[..], b"\x1b[17~", b"\x1b[18~", b"\x1b[19~", b"\x1b[20~", b"\x1b[21~"][c as usize - 0x3F]),
                    _ if k.ch != '\0' || k.ctrl && k.code == 0x39 => { let mut b = [27; 5]; let n = k.ch.encode_utf8(&mut b[1..]).len(); send(&b[!k.alt as usize..=n]) }
                    _ => {}
                }
            }
            Body::Message { until, .. } if arch::now_ns() < *until => *until = arch::now_ns() + PAUSE,
            Body::Message { .. } => if matches!(k.ch, '\r' | '\x1b' | ' ') { self.close(id) },
            Body::Ask { buttons, mark, .. } => {
                let (n, m) = (buttons.len(), *mark);
                match (k.code, k.ch) { (_, '\r') => self.answer(id, m), (_, '\x1b') => self.answer(id, n - 1), (ps2::LEFT, _) => *mark = (m + n - 1) % n, (ps2::RIGHT, _) => *mark = (m + 1) % n, (_, '\t') => *mark = (m + if k.shift { n - 1 } else { 1 }) % n, _ => {} }
            }
            Body::Files { pick: Some(p), .. } if young(p) => {}
            Body::Files { items, sel, pick: Some(p), .. } if k.ch == '\x1b' || p.save && k.ch != '\r' => {
                if k.ch == '\x1b' { return self.close(id); }
                let to = step(*sel, items.len().saturating_sub(1), 10, 10);
                if to != *sel { *sel = to; p.mean(&items[to]); }
                match k.ch { '\x7f' => { p.name.pop(); } c if !c.is_control() && !k.alt => if p.name.len() + c.len_utf8() <= 2 * crate::name::LONGEST { p.name.push(c) }, _ => return }
                p.list = false;
                p.why.clear();
            }
            Body::Files { items, sel, path, .. } => {
                *sel = step(*sel, items.len().saturating_sub(1), 10, 10);
                if k.ch == '\r' { self.enter(id) } else if k.ch == '\x7f' && path != "/" { *sel = 0; self.enter(id) }
                else if k.ch.is_alphanumeric() && let Some(i) = items.iter().position(|i| i.name.chars().next().is_some_and(|c| c.to_lowercase().eq(k.ch.to_lowercase()))) { *sel = i; }
            }
            Body::Settings { page, places, sel, why, .. } => {
                *why = "";
                match k.ch {
                    '\r' => return self.take(id),
                    '\x1b' | '\x7f' => return self.back(id),
                    c if c.is_alphabetic() && !k.alt => {
                        let begins: Vec<bool> = offers(page, places).iter().map(|o| o.label.chars().next().is_some_and(|l| l.to_lowercase().eq(c.to_lowercase()))).collect();
                        if let Some(i) = (1..=begins.len()).map(|i| (*sel + i) % begins.len()).find(|i| begins[*i]) { *sel = i; }
                    }
                    _ => *sel = step(*sel, offers(page, places).len().saturating_sub(1), LIST.2, LIST.2),
                }
            }
            Body::Notes { text, only, .. } => {
                let edge = text.span().filter(|_| !k.shift);
                let mut moves = |f: &dyn Fn(&mut Text)| { text.begin(k.shift); f(text) };
                let e = match (k.code, k.ch) {
                    (_, '\x13') => { self.save(id, After::Nothing, false); return }
                    (_, '\x01') => return text.all(),
                    (_, '\x03') => { self.copy(id); return }
                    (_, '\x16') => return self.paste(id, None),
                    // First it has to be on the clipboard, or it would be lost.
                    (_, '\x18') => {
                        if only.is_none() && self.copy(id) && let Some(Body::Notes { text, .. }) = self.wins.iter_mut().find(|w| w.id == id).map(|w| &mut w.body) && !put(text, "") { message("Notes", FULL); }
                        return;
                    }
                    (_, '\x1a') => {
                        if only.is_some() { return; }
                        if mem::tight(text.cost_back(mem::heap_cost) as usize) { return message("Notes", FULL); }
                        return text.back();
                    }
                    // Without Shift these two first go to that end of what is selected.
                    (ps2::LEFT, _) => return moves(&|t| if let Some((a, _)) = edge { (t.y, t.x) = a } else { t.left() }),
                    (ps2::RIGHT, _) => return moves(&|t| if let Some((_, b)) = edge { (t.y, t.x) = b } else { t.right() }),
                    (ps2::HOME, _) => return moves(&|t| t.home()),
                    (ps2::END, _) => return moves(&|t| t.end()),
                    (ps2::UP | ps2::DOWN | ps2::PGUP | ps2::PGDN, _) => return moves(&|t| t.go(step(t.y, t.lines.len() - 1, 20, 20))),
                    (_, '\r') => Edit::Enter,
                    (_, '\x7f') => Edit::Back,
                    (ps2::DEL, _) => Edit::Delete,
                    (_, c) if c == '\t' || !c.is_control() => Edit::Type(c),
                    _ => return,
                };
                if only.is_some() { return; }
                if text.span().is_some() && matches!(e, Edit::Back | Edit::Delete) { if !put(text, "") { message("Notes", FULL); } return; }
                let need = text.growth(e, mem::heap_cost);
                if need > 0 && mem::tight(need as usize) { return message("Notes", FULL); }
                text.edit(e);
            }
            _ => {}
        }
    }

    fn paint(&mut self) {
        let focus = self.focused();
        for w in &mut self.wins { if w.stale && !w.hidden { w.redraw(focus == Some(w.id)); } }
        let g = &mut self.back;
        g.px.copy_from_slice(&self.wall.px);
        for (label, i) in ICONS { let (x, y) = icon_at(self.h, i); icon(g, x, y, &icon_do(i)); g.centered(&UI, x - 23, y + 53, 96, label, 0x05080F); g.centered(&UI, x - 24, y + 52, 96, label, TEXT); }
        let front = self.wins.iter().rev().find(|w| !w.hidden && !w.bare).map(|w| w.id);
        for w in self.wins.iter().filter(|w| !w.hidden) {
            if w.bare { for i in 0..6 { g.round_but(w.x - 6 + i, w.y - 4 + i, w.w + 12 - 2 * i, w.h + 12 - 2 * i, 10 - i, 0, 20, [w.x, w.y, w.w, w.h]); } g.blit(&w.face, w.x, w.y); continue; }
            let on = front == Some(w.id);
            // The frame lies over all of its shadow but the edge. Its first and last ten rows have the round corners.
            let under = [w.x - 1, w.y - TITLE + 10, w.w + 2, w.h + TITLE - 19];
            for i in 0..8 { g.round_but(w.x - 8 + i, w.y - TITLE - 4 + i, w.w + 16 - 2 * i, w.h + TITLE + 16 - 2 * i, 16 - i, 0, if on { 16 } else { 8 }, under); }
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
        let tw = task_width(self.w, ids.len());
        for (k, (id, i)) in ids.iter().enumerate() {
            let x = 116 + k as i32 * tw;
            let on = focus == Some(*id);
            g.round(x, y + 7, tw - 6, 32, 8, if on { 0x2C3A60 } else { 0x182036 }, 255);
            if on { g.round(x + 10, y + 36, tw - 26, 3, 1, TEAL, 255); }
            g.text_clip(&UI, x + 10, y + 13, tw - 26, &self.wins[*i].title, if self.wins[*i].hidden { MUTED } else { TEXT });
        }
        let clock = crate::settings::clock();
        g.text(&UI, self.w - 16 - UI.width(&clock), y + 13, &clock, TEXT);
        // Nothing else tells a person that a program has changed what their keys give.
        let keys = (crate::keys::BAR[crate::settings::layout() as usize], self.w - 40 - UI.width(&clock));
        let left = if keys.0.is_empty() { keys.1 } else { keys.1 - UI.width(keys.0) };
        g.text(&UI, left, y + 13, keys.0, MUTED);
        if crate::safe() { g.text(&UI, if keys.0.is_empty() { left } else { left - 24 } - UI.width(SAFELY), y + 13, SAFELY, TEXT); }
        if self.menu.is_some() {
            let (x, y, w, h) = self.menu_box();
            let g = &mut self.back;
            for i in 0..6 { g.round(x - 6 + i, y - 4 + i, w + 12 - 2 * i, h + 12 - 2 * i, 16 - i, 0, 24); }
            g.round(x, y, w, h, 12, 0x18203A, 255);
            g.outline(x, y, w, h, 12, EDGE, 255);
            for (i, l) in self.menu.as_ref().unwrap().iter().enumerate() {
                let iy = y + 10 + i as i32 * 32;
                if self.mx >= x && self.mx < x + w && self.my >= iy && self.my < iy + 32 { g.round(x + 6, iy, w - 12, 32, 8, ACCENT, 90); }
                match &l.icon {
                    Some(b) => for (i, p) in b.chunks_exact(4).enumerate() { let c = u32::from_le_bytes(p.try_into().unwrap()); g.dot(x + 10 + (i % apps::SIDE) as i32, iy + 4 + (i / apps::SIDE) as i32, c & 0xFF_FFFF, c >> 24); },
                    None => g.round(x + 18, iy + 12, 8, 8, 4, match l.does { Do::Run(_) | Do::App(..) => TEAL, Do::Off | Do::Restart => RED, _ => ACCENT }, 255),
                }
                g.text_clip(&UI, x + 42, iy + 6, w - 54, &l.name, TEXT);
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
/// Something that the bar and the Settings window show has changed.
pub fn redraw() { let d = desk(); d.dirty = true; for w in &mut d.wins { w.stale |= matches!(w.body, Body::Settings { .. }); } }
pub fn tick() {
    let d = desk();
    // While AXIOM turns off only the pointer moves and what is held down can be let go.
    let deaf = crate::leaving();
    for _ in 0..64 {
        match ps2::event() {
            Some(Event::Mouse { abs, x, y, buttons, wheel }) => { let b = if deaf { d.buttons & buttons } else { buttons }; d.mouse(abs, x, y, b, if deaf { 0 } else { wheel }) }
            Some(Event::Key(k)) => if !deaf || !k.down { d.key(k) },
            None => break,
        }
    }
    for a in core::mem::take(&mut d.queue) {
        let Do::Choose(key, value) = &a else { desk().act(a); continue };
        let no = settings::choose(key, value).err();
        for w in &mut desk().wins { if let Body::Settings { why, .. } = &mut w.body { (*why, w.stale) = (no.unwrap_or(""), true); } }
    }
    let d = desk();
    if let Some(restart) = d.stopping.take() { crate::leave(restart, true); }
    let now = arch::now_ns();
    if now < d.frame { return; }
    let minute = fs::unix_ns() / 60_000_000_000;
    if minute != d.minute { settings::minute(); redraw(); }
    let keeps = crate::save::keeps();
    if keeps != desk().keeps { desk().keeps = keeps; redraw(); }
    let d = desk();
    if minute != d.minute { (d.minute, d.dirty) = (minute, true); }
    if now >= d.pull { d.pull = now + 50_000_000; d.pull(true); }
    let (mut again, mut full, mut late) = (false, false, None);
    for w in d.wins.iter_mut() {
        match &mut w.body {
            Body::Term { tty, proc, ended, paste, .. } => {
                // What was typed before it can start another program, which may not know of marks. Then it is looked at again.
                match paste { Some(p) if p.marked && p.at == 0 && tty.pending() > 0 => {} Some(p) if p.marked && p.at == 0 && !tty.marked() => { late = paste.take().map(|p| (w.id, p)); } _ => full |= !feed(tty, paste) }
                if let Some(p) = proc && p.exited.get().is_some() {
                    *paste = None;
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
    if let Some((id, p)) = late {
        d.paste(id, None);
        // What was typed after it isn't lost with it.
        let typed = &p.text[p.end..];
        if let Some(w) = d.wins.iter_mut().find(|w| w.id == id) && let Body::Term { tty, paste, .. } = &mut w.body { match paste { Some(p) => p.text.extend_from_slice(typed), None => tty.input(typed) } }
    }
    if full { log_passing!("[axiom] the rest of a paste was left out"); message("Not all of it was pasted", "The program takes no longer line than this. The rest of what you pasted was left out."); }
    if again { let gone: Vec<u64> = d.wins.iter().filter(|w| matches!(&w.body, Body::Term { proc: None, ended: true, .. }) && w.title == "Terminal").map(|w| w.id).collect(); for id in gone { d.close(id); } }
    // A program that doesn't even read that it should close is stuck. One that reads it later isn't, and then the question goes.
    let waits = |d: &Desk, id: u64| d.wins.iter().any(|w| w.id == id && matches!(w.body, Body::Program { asked, .. } if asked != 0));
    let over: Vec<u64> = d.wins.iter().filter(|w| match w.body { Body::Ask { then: Then::Stuck(id), .. } => !waits(d, id), Body::Ask { from: Some(id), .. } => !d.wins.iter().any(|w| w.id == id), _ => false }).map(|w| w.id).collect();
    for id in over { d.close(id); }
    let stuck: Vec<(u64, String)> = d.wins.iter().filter(|w| matches!(w.body, Body::Program { asked, .. } if asked != 0 && now > asked + 5_000_000_000) && d.question(w.id).is_none()).map(|w| (w.id, w.title.clone())).collect();
    for (id, title) in stuck { let name = brief(&title); d.ask(&name, &format!("{} isn't answering.", if name.is_empty() { "The program" } else { &name }), &["Close it anyway", "Wait"], 1, Some(id), Then::Stuck(id)); }
    let mut i = 0;
    while i < d.quiet.len() {
        let Some(code) = d.quiet[i].0.exited.get() else { i += 1; continue };
        let (p, tty, known) = d.quiet.remove(i);
        // An app without a console that fails says so instead of vanishing. Ending it from
        // the Monitor is no failure.
        let ended = code & 127 == 9 && p.story.borrow().is_empty();
        if code != 0 && !ended && let Screen::Window(t) = &tty.screen {
            let t = t.borrow();
            let said: Vec<String> = t.cells.chunks(t.cols).map(|r| r.iter().filter(|c| !c.half).map(|c| c.c).collect::<String>().trim_end().to_string()).filter(|l| !l.is_empty()).collect();
            let story = p.story.borrow();
            message(&known.unwrap_or_else(|| format!("{} stopped", p.name())), if !said.is_empty() { said.join("\n") } else if story.is_empty() { "The program ended with an error and didn't say why.".into() } else { story.clone() }.as_str());
        }
    }
    if d.dirty { d.dirty = false; d.paint(); d.drawn += 1; d.frame = arch::now_ns() + 12_000_000; crate::tty::state(crate::kept::DESKTOP); }
}
/// Whether a list in Settings opened so recently that a press isn't meant for what lies in it. 0: none has opened yet.
fn just_opened(since: u64) -> bool { since != 0 && arch::now_ns() <= since + 450_000_000 }
/// What the line to the outside tells (101).
pub fn screen() -> String { let d = desk(); format!("{} {} frame {}", d.w, d.h, d.drawn) }
pub fn drawn() -> u64 { desk().drawn }
pub fn pointer() -> (i32, i32) { let d = desk(); (d.mx, d.my) }
pub fn front() -> Option<u64> { desk().focused() }
/// One line for each window, from the back to the front, and one for the menu when it is open. `waits`: a program in this Terminal has nothing to read and wants something. A title is cut, or many windows would be more than one answer holds.
pub fn windows() -> String {
    let d = desk();
    let front = d.focused();
    let mut out = String::new();
    for w in &d.wins {
        let kind = match &w.body {
            Body::Term { .. } => "term", Body::Files { .. } => "files", Body::Notes { .. } => "notes", Body::Monitor { .. } => "monitor", Body::Settings { .. } => "settings",
            Body::About => "about", Body::Message { .. } => "message", Body::Program { .. } => "program", Body::Ask { .. } => "ask",
        };
        let how = if w.hidden { " hidden" } else if front == Some(w.id) { " front" } else { "" };
        // A shell waits for keys when what was typed before is done.
        let waits = if matches!(&w.body, Body::Term { proc: Some(_), tty, .. } if tty.looked.get() == crate::driven::round()) { " waits" } else { "" };
        out += &format!("{}{how} {} {} {} {} {kind} {}{waits}\n", w.id, w.x, w.y, w.w, w.h, quoted(&w.title.as_bytes()[..w.title.len().min(200)]));
    }
    if d.menu.is_some() { let (x, y, w, h) = d.menu_box(); out += &format!("menu {x} {y} {w} {h}\n"); }
    out
}
/// What isn't done yet of all that came in, in words. None: everything was handled and drawn. The windows in `but` may do what they like.
pub fn unsettled(but: &[u64]) -> Option<String> {
    let d = desk();
    if ps2::waits() || !d.queue.is_empty() || d.stopping.is_some() { return Some("what was typed or clicked last isn't handled yet".into()); }
    let picking = |of: i32| d.picks(of).is_some();
    for w in d.wins.iter().filter(|w| !w.hidden && !but.contains(&w.id)) {
        let why = match &w.body {
            Body::Term { proc: Some(p), .. } if p.exited.get().is_some() => "has a program that has just ended",
            Body::Term { proc: Some(_), tty, .. } if tty.pending() > 0 => "has keys that its program hasn't read",
            Body::Term { paste: Some(_), .. } => "hasn't taken all that was pasted",
            // It has a loop of its own while its box is open, and asks for no events. Nor does one that was stopped.
            Body::Program { pid, of, .. } if picking(*of) || task::proc(*pid).is_none_or(|p| p.stopped.get() != 0) => continue,
            Body::Program { events, .. } if !events.is_empty() => "hasn't taken its events",
            Body::Program { pid, .. } if task::proc(*pid).is_some_and(|p| p.heard.get() < 2) => "hasn't finished with its last event",
            Body::Files { pick: Some(p), .. } if young(p) => "takes no press yet",
            Body::Settings { since, .. } if just_opened(*since) => "takes no press yet",
            Body::Message { until, .. } if arch::now_ns() < *until => "takes no key yet",
            Body::Term { tty, .. } if tty.dirty.get() => "isn't drawn yet",
            _ if w.stale => "isn't drawn yet",
            _ => continue,
        };
        return Some(format!("{} {why}", quoted(&w.title.as_bytes()[..w.title.len().min(200)])));
    }
    None
}
/// Something is still to be drawn.
pub fn undrawn() -> bool { desk().dirty }
/// Says whether there is a screen to show it on.
pub fn panic_screen(why: &str) -> bool { stop_screen("AXIOM had to stop", "Something went wrong inside the system itself. AXIOM starts again in 30 seconds, or when you press a key.", why); DESK.get().is_some() }
/// The last thing AXIOM shows. Asks for no memory.
pub fn stop_screen(title: &str, what: &str, why: &str) {
    let Some(d) = DESK.get().as_mut() else { return };
    let g = &mut d.back;
    g.fill(0, 0, d.w, d.h, 0x1A1020);
    g.text(&BIG, 60, 60, title, 0xFFFFFF);
    // The screen may be a small one that a safe start left as it was.
    let (mut x, mut y, fit) = (62, 130, ((d.w - 82) / 9).clamp(1, 110) as usize);
    for word in what.split(' ') {
        if x > 62 && x + UI.width(word) > d.w - 20 { (x, y) = (62, y + 22); }
        x = g.text(&UI, x, y, word, 0xD9C9E0) + UI.width(" ");
    }
    y += 40;
    for l in why.split('\n') { let mut s = l; while !s.is_empty() {
        let n = s.char_indices().nth(fit).map_or(s.len(), |c| c.0);
        // Only what is ready made: drawing a letter asks for memory, and there may be none.
        for (i, c) in s[..n].chars().enumerate() { g.glyph(&MONO, 62 + i as i32 * 9, y, if (' '..='~').contains(&c) { c } else { '?' }, 0xA895B5); }
        s = &s[n..];
        y += 20;
    } }
    for y in 0..d.h as usize { unsafe { core::ptr::copy_nonoverlapping(d.back.px[y * d.w as usize..].as_ptr(), d.fb.add(y * d.stride), d.w as usize) } }
}
