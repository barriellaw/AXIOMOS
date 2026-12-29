//! What Windows programs carry inside their own file: texts, menus, dialog boxes, pictures
//! and keyboard shortcuts, and the menus and dialogs made from them.
use super::*;
use crate::{MODULES, pe};

pub const BAR: i32 = 26;
#[derive(Clone, Default)] pub struct Entry { id: usize, text: String, sub: H, state: u32 }
const GREY: u32 = 3; const TICK: u32 = 8; const LINE_ONLY: u32 = 0x800;

/// Finds a resource by kind and name; both can be a number or a text.
unsafe fn find(m: H, kind: usize, name: usize) -> usize {
    unsafe {
        let m = if m == 0 || !MODULES.lock().unwrap().iter().any(|x| x.base == m) { kernel::image() } else { m };
        let root = m + rd::<u32>(m + pe(m) + 24 + 112 + 16) as usize;
        if root == m || rd::<u32>(m + pe(m) + 24 + 112 + 20) == 0 { return 0; }
        let mut at = root;
        for want in [Some(kind), Some(name), None] {
            let (texts, n) = (rd::<u16>(at + 12) as usize, rd::<u16>(at + 12) as usize + rd::<u16>(at + 14) as usize);
            let number = want.and_then(|w| if w < 65536 { Some(w) } else { let t = wstr(w as W); t.strip_prefix('#').and_then(|t| t.parse().ok()) });
            let mut next = 0;
            // The last level is the language: English when there is a choice.
            let tongue = if want.is_none() { let all: Vec<u32> = (0..n).map(|i| rd(at + 16 + i * 8)).collect(); [0x409, 0x809, 9, 0].iter().find_map(|l| all.iter().position(|a| a == l)).unwrap_or(0) } else { 0 };
            for i in tongue..n {
                let [k, v]: [u32; 2] = rd(at + 16 + i * 8);
                let hit = match (want, number) {
                    (None, _) => true,
                    (_, Some(x)) => i >= texts && k as usize == x,
                    (Some(w), None) => i < texts && { let p = root + (k & 0x7FFF_FFFF) as usize; let s: Vec<u16> = (0..rd::<u16>(p) as usize).map(|j| rd(p + 2 + j * 2)).collect(); String::from_utf16_lossy(&s).eq_ignore_ascii_case(&wstr(w as W)) },
                };
                if hit { next = v; break; }
            }
            if next == 0 { return 0; }
            at = root + (next & 0x7FFF_FFFF) as usize;
        }
        at
    }
}
unsafe fn bytes(m: H, kind: usize, name: usize) -> Option<(usize, usize)> { unsafe { let e = find(m, kind, name); if e == 0 { return None; } let m = MODULES.lock().unwrap().iter().find(|x| e >= x.base && e < x.base + x.size)?.base; Some((m + rd::<u32>(e) as usize, rd::<u32>(e + 4) as usize)) } }
/// A sound in a program or a library: where it is, and how long.
pub unsafe fn sound(m: H, name: usize) -> Option<(usize, usize)> { let kind = wide("WAVE"); unsafe { bytes(m, kind.as_ptr() as usize, name) } }
/// Names arrive in either text form; the search wants the wide one.
pub unsafe fn widened(n: usize) -> (usize, Vec<u16>) { if n < 65536 { (n, vec![]) } else { let v = wide(&unsafe { astr(n as A) }); (v.as_ptr() as usize, v) } }
unsafe fn string(m: H, id: u32) -> Option<(usize, usize)> { unsafe { let (mut p, _) = bytes(m, 6, (id as usize >> 4) + 1)?; for _ in 0..id & 15 { p += 2 + rd::<u16>(p) as usize * 2; } let n = rd::<u16>(p) as usize; (n > 0).then_some((p + 2, n)) } }
/// A text, or 0xFFFF and a number, or nothing. Moves past it.
unsafe fn text_or_number(p: &mut usize) -> Result<String, u16> { unsafe { match rd::<u16>(*p) { 0xFFFF => { *p += 4; Err(rd(*p - 2)) } _ => { let s = wstr(*p as W); *p += wlen(*p as W) * 2 + 2; Ok(s) } } } }

// ---- menus ----
unsafe fn read_menu(p: &mut usize, new: bool) -> H {
    unsafe {
        let mut v = Vec::new();
        loop {
            let (flags, state, id, sub_follows);
            if new { let [kind, st]: [u32; 2] = rd(*p); id = rd::<u32>(*p + 8) as usize; flags = rd::<u16>(*p + 12) as u32; *p += 14; state = st & 11 | kind & LINE_ONLY; sub_follows = flags & 1 != 0; }
            else { flags = rd::<u16>(*p) as u32; *p += 2; state = flags & 11; sub_follows = flags & 0x10 != 0; id = if sub_follows { 0 } else { *p += 2; rd::<u16>(*p - 2) as usize }; }
            let text = wstr(*p as W);
            *p += wlen(*p as W) * 2 + 2;
            if new { *p = *p + 3 & !3; }
            let sub = if sub_follows { if new { *p += 4; } read_menu(p, new) } else { 0 };
            let line = state & LINE_ONLY != 0 || text.is_empty() && id == 0 && sub == 0;
            v.push(Entry { id, text, sub, state: if line { LINE_ONLY } else { state } });
            if flags & 0x80 != 0 { break; }
        }
        let mut s = st();
        let h = s.id();
        s.menus.insert(h, v);
        h
    }
}
pub unsafe fn load_menu(m: H, name: usize) -> H {
    unsafe {
        let Some((p, _)) = bytes(m, 4, name) else { return 0 };
        let new = rd::<u16>(p) == 1;
        let mut at = p + 4 + rd::<u16>(p + 2) as usize;
        read_menu(&mut at, new)
    }
}
fn plain(t: &str) -> (String, String) { let t = t.replace("&&", "\u{1}").replace('&', "").replace('\u{1}', "&"); match t.split_once('\t') { Some((a, b)) => (a.into(), b.into()), None => (t, String::new()) } }
/// Where each entry of a menu bar sits.
fn spots(v: &[Entry]) -> Vec<(i32, i32)> { let mut x = 4; v.iter().map(|e| { let w = Font::plain().width(&plain(&e.text).0) + 18; x += w; (x - w, w) }).collect() }
pub fn draw_bar(s: &mut State, h: H) {
    let Some(w) = s.wins.get_mut(&h) else { return };
    let v = s.menus.get(&w.menu).cloned().unwrap_or_default();
    let (ww, bar) = (w.w, w.bar);
    if bar == 0 { return; }
    let mut a = Area { stride: ww, ox: 0, oy: 0, w: ww, h: bar, px: &mut w.px };
    a.fill(0, 0, ww, bar, 0xF7F8FB);
    a.fill(0, bar - 1, ww, bar, 0xD5DAE4);
    for (e, (x, _)) in v.iter().zip(spots(&v)) { a.text(&Font::plain(), x + 9, 2, &plain(&e.text).0, if e.state & GREY != 0 { 0x98A2B3 } else { 0x101828 }); }
}
/// Shows a menu and waits for a choice. `x` and `y` are inside the window `owner`.
fn track(owner: u64, top: H, menu: H, index: usize, x: i32, y: i32) -> usize {
    send(top, 0x117, menu, index as isize);
    let v = st().menus.get(&menu).cloned().unwrap_or_default();
    if v.is_empty() { return 0; }
    let tall = |e: &Entry| if e.state & LINE_ONLY != 0 { 9 } else { 26 };
    let parts: Vec<(String, String)> = v.iter().map(|e| plain(&e.text)).collect();
    let w = parts.iter().map(|(a, b)| Font::plain().width(a) + if b.is_empty() { 0 } else { Font::plain().width(b) + 24 }).max().unwrap_or(0) + 60;
    let h = v.iter().map(tall).sum::<i32>() + 8;
    let win = syscall(WIN_CREATE, [cstr("menu").as_ptr() as u64, w as u64, h as u64, owner, x as u64, y as u64]);
    if win <= 0 { return 0; }
    let win = win as u64;
    let at = |y: i32| { let mut k = 4; v.iter().position(|e| { k += tall(e); y >= 4 && y < k }).filter(|i| v[*i].state & (GREY | LINE_ONLY) == 0) };
    let start = |i: usize| 4 + v[..i].iter().map(tall).sum::<i32>();
    let mut on: Option<usize> = None;
    let mut choice = 0;
    loop {
        let mut px = vec![0xFFFFFFu32; (w * h) as usize];
        let mut a = Area { stride: w, ox: 0, oy: 0, w, h, px: &mut px };
        a.fill(0, 0, w, h, 0xC4CBD8);
        a.fill(1, 1, w - 1, h - 1, 0xFFFFFF);
        for (i, e) in v.iter().enumerate() {
            let y = start(i);
            if e.state & LINE_ONLY != 0 { a.fill(10, y + 4, w - 10, y + 5, 0xD5DAE4); continue; }
            if on == Some(i) { a.fill(4, y, w - 4, y + 26, 0xDCE6FF); }
            let ink = if e.state & GREY != 0 { 0x98A2B3 } else { 0x101828 };
            if e.state & TICK != 0 { for t in 0..2 { a.line(11, y + 13 + t, 15, y + 17 + t, ink, 1); a.line(15, y + 17 + t, 22, y + 9 + t, ink, 1); } }
            a.text(&Font::plain(), 30, y + 3, &parts[i].0, ink);
            if !parts[i].1.is_empty() { a.text(&Font::plain(), w - 14 - Font::plain().width(&parts[i].1), y + 3, &parts[i].1, 0x667085); }
            if e.sub != 0 { for t in 0..4 { a.fill(w - 16 + t, y + 9 + t, w - 15 + t, y + 17 - t, ink); } }
        }
        syscall(WIN_PAINT, [win, px.as_ptr() as u64, 0, 0, 0, 0]);
        let mut e = [0u32; 6];
        if syscall(WIN_EVENT, [e.as_mut_ptr() as u64, 1000, 0, 0, 0, 0]) != 1 { continue; }
        if e[0] as u64 != win {
            if e[1] == 5 { break; }
            // Let go of behind the menu. The program hears it afterwards, or the key would stay down for ever.
            if e[1] == 6 { let mut s = st(); if let Some(top) = s.wins.iter().find(|(_, w)| w.ax == e[0] as u64 && w.ax != 0).map(|(h, _)| *h) { typed(&mut s, top, &e); } }
            continue;
        }
        let mut pick = None;
        match e[1] {
            2 => on = at(e[3] as i32),
            4 => pick = at(e[3] as i32),
            8 => break,
            1 => match e[2] {
                1 => break,
                0xD0 | 0xC8 => { let n = v.len(); let mut i = on.unwrap_or(if e[2] == 0xD0 { n - 1 } else { 0 }); for _ in 0..n { i = (i + if e[2] == 0xD0 { 1 } else { n - 1 }) % n; if v[i].state & (GREY | LINE_ONLY) == 0 { break; } } on = Some(i); }
                0x1C | 0x9C | 0xCD => pick = on,
                _ => {}
            },
            _ => {}
        }
        if let Some(i) = pick { if v[i].sub != 0 { choice = track(win, top, v[i].sub, i, w - 6, start(i) - 4); if choice == 0 { continue; } } else { choice = v[i].id; } break; }
    }
    syscall(WIN_CLOSE, [win, 0, 0, 0, 0, 0]);
    choice
}
/// A click on a window's menu bar.
pub fn bar_click(top: H, x: i32) {
    let (menu, ax) = { let s = st(); match s.wins.get(&top) { Some(w) => (w.menu, w.ax), None => return } };
    let v = st().menus.get(&menu).cloned().unwrap_or_default();
    let Some(i) = spots(&v).iter().position(|(a, w)| x >= *a && x < a + w) else { return };
    if v[i].state & GREY != 0 { return; }
    let id = if v[i].sub == 0 { v[i].id } else { track(ax, top, v[i].sub, i, spots(&v)[i].0, BAR) };
    if id != 0 { post(&mut st(), top, 0x111, id & 0xFFFF, 0); }
}
/// Finds an entry by its number or place, in submenus too.
fn entry<T>(s: &mut State, m: H, id: usize, by_place: bool, f: &mut dyn FnMut(&mut Entry) -> T) -> Option<T> {
    let v = s.menus.get_mut(&m)?;
    if by_place { return v.get_mut(id).map(f); }
    if let Some(e) = v.iter_mut().find(|e| e.sub == 0 && e.id == id && e.state & LINE_ONLY == 0) { return Some(f(e)); }
    let subs: Vec<H> = v.iter().map(|e| e.sub).filter(|s| *s != 0).collect();
    subs.into_iter().find_map(|m| entry(s, m, id, false, f))
}
unsafe fn made(f: u32, id: usize, t: usize, wide_text: bool) -> Entry { let text = if f & (LINE_ONLY | 4) != 0 || t == 0 { String::new() } else if wide_text { unsafe { wstr(t as W) } } else { unsafe { astr(t as A) } }; Entry { id: if f & 0x10 != 0 { 0 } else { id }, sub: if f & 0x10 != 0 { id } else { 0 }, text, state: f & (GREY | TICK | LINE_ONLY) } }
fn put(m: H, at: usize, e: Entry) -> i32 { let mut s = st(); let Some(v) = s.menus.get_mut(&m) else { return 0 }; let at = at.min(v.len()); v.insert(at, e); 1 }

// ---- dialog boxes ----
/// Dialogs measure in quarters and eighths of a letter.
fn dx(v: i32) -> i32 { v * 2 }
fn dy(v: i32) -> i32 { v * 5 / 2 }
pub unsafe extern "win64" fn dialog_proc(h: H, m: u32, w: usize, l: isize) -> isize {
    unsafe {
        let p = st().wins.get(&h).and_then(|x| x.extra.get(&8).copied()).unwrap_or(0);
        if p != 0 { let f: extern "win64" fn(H, u32, usize, isize) -> isize = std::mem::transmute(p); let r = f(h, m, w, l); if r != 0 { return if matches!(m, 0x135..=0x138 | 0x110) { r } else { st().wins.get(&h).and_then(|x| x.extra.get(&0).copied()).unwrap_or(0) as isize }; } }
        match m { 0x10 => { send(h, 0x111, 2, 0); 0 } _ => DefWindowProcW(h, m, w, l) }
    }
}
unsafe fn dialog(p: usize, parent: H, proc: usize, param: isize) -> H {
    unsafe {
        let new = rd::<u16>(p + 2) == 0xFFFF && rd::<u16>(p) == 1;
        let (style, n, r) = if new { (rd::<u32>(p + 12), rd::<u16>(p + 16), rd::<[i16; 4]>(p + 18)) } else { (rd::<u32>(p), rd::<u16>(p + 8), rd::<[i16; 4]>(p + 10)) };
        let mut at = p + if new { 26 } else { 18 };
        let menu = text_or_number(&mut at);
        let _ = text_or_number(&mut at);
        let title = text_or_number(&mut at).unwrap_or_default();
        if style & 0x40 != 0 { at += if new { 6 } else { 2 }; let _ = text_or_number(&mut at); }
        st().classes.insert("#dialog".into(), Class { name: "#dialog".into(), proc: dialog_proc as *const () as usize, extra: 0, brush: 16, menu: 0 });
        let menu = match menu { Err(i) => load_menu(0, i as usize), _ => 0 };
        let h = create("#dialog", &title, 0x90C0_0000, 0, 0, dx(r[2] as i32) + 16, dy(r[3] as i32) + 39 + if menu != 0 { BAR } else { 0 }, 0, menu, 0, true);
        if h == 0 { return 0; }
        { let mut s = st(); let w = s.wins.get_mut(&h).unwrap(); w.parent = parent; }
        let mut first = 0;
        for _ in 0..n {
            at = at + 3 & !3;
            let (style, r) = if new { (rd::<u32>(at + 8), rd::<[i16; 4]>(at + 12)) } else { (rd::<u32>(at), rd::<[i16; 4]>(at + 8)) };
            let id = if new { rd::<u32>(at + 20) as usize } else { rd::<u16>(at + 16) as usize };
            at += if new { 24 } else { 18 };
            let class = match text_or_number(&mut at) { Ok(c) => c, Err(0x80) => "button".into(), Err(0x81) => "edit".into(), Err(0x82) => "static".into(), Err(0x83) => "listbox".into(), Err(0x84) => "scrollbar".into(), Err(_) => "combobox".into() };
            let text = text_or_number(&mut at).unwrap_or_default();
            at += rd::<u16>(at) as usize + 2;
            let known = matches!(class.to_lowercase().as_str(), "button" | "edit" | "static") || st().classes.contains_key(&class.to_lowercase());
            // Controls AXIOM doesn't have yet show up as plain boxes, so the rest still works.
            let k = create(if known { &class } else { "static" }, &text, style | 0x4000_0000, dx(r[0] as i32), dy(r[1] as i32), dx(r[2] as i32), dy(r[3] as i32), h, id, 0, true);
            if first == 0 && style & 0x1_0000 != 0 { first = k; }
        }
        st().wins.get_mut(&h).unwrap().extra.insert(8, proc);
        if send(h, 0x110, first, param) != 0 && first != 0 { SetFocus(first); }
        invalidate(&mut st(), h, true);
        h
    }
}
/// Runs a dialog until it ends. What a person was typing into before gets the keys again, or they would go nowhere.
pub fn held(make: impl FnOnce() -> H) -> isize {
    let was = st().focus;
    let h = make();
    // While the program waits for it, keys never go to a window behind it.
    let away = { let s = st(); s.wins.contains_key(&h) && top_of(&s, s.focus) != h };
    if away { unsafe { SetFocus(h) }; }
    let r = modal(h);
    let mut s = st();
    if !s.wins.contains_key(&s.focus) && let Some(w) = s.wins.get_mut(&was) { w.dirty = true; s.focus = was; }
    r
}
fn modal(h: H) -> isize {
    if h == 0 { return -1; }
    loop {
        // `destroy` takes the lock itself, so this has to let it go first.
        let r = st().ended.remove(&h);
        if let Some(r) = r { destroy(h); return r; }
        if !st().wins.contains_key(&h) { return 0; }
        pump(Duration::ZERO);
        match next(0, true) { Some(m) if m.message == 0x12 => { st().quit = Some(m.w); destroy(h); return 0; } Some(m) => if !dialog_key(h, &m) { dispatch(&m); }, None => pump(Duration::from_millis(50)) }
    }
}
/// Tab, Enter, Escape, and arrows between choices of which one holds, inside a dialog.
fn dialog_key(h: H, m: &Msg) -> bool {
    if m.message != 0x100 && m.message != 0x102 { return false; }
    let s = st();
    if top_of(&s, m.hwnd) != h { return false; }
    let many_lines = s.wins.get(&m.hwnd).is_some_and(|w| w.kind == Kind::Edit && w.style & 4 != 0);
    let key = m.w;
    if m.message == 0x100 && let 0x25..=0x28 = key && s.wins.get(&s.focus).is_some_and(|w| w.kind == Kind::Button && matches!(w.style & 15, 4 | 9)) {
        // Those next to each other in the order they were made. One with 0x2_0000 begins a new group.
        let mut v: Vec<H> = s.wins.iter().filter(|(_, w)| w.parent == h).map(|(k, _)| *k).collect();
        v.sort();
        let choice = |k: &H| s.wins.get(k).is_some_and(|w| w.kind == Kind::Button && matches!(w.style & 15, 4 | 9));
        let begins = |k: &H| s.wins.get(k).is_some_and(|w| w.style & 0x2_0000 != 0);
        let Some(at) = v.iter().position(|k| *k == s.focus) else { return true };
        let (mut a, mut b) = (at, at + 1);
        while a > 0 && !begins(&v[a]) && choice(&v[a - 1]) { a -= 1; }
        while b < v.len() && !begins(&v[b]) && choice(&v[b]) { b += 1; }
        let v: Vec<H> = v[a..b].iter().copied().filter(|k| *k == s.focus || s.wins.get(k).is_some_and(|w| w.enabled && w.shown)).collect();
        let i = v.iter().position(|k| *k == s.focus).unwrap_or(0);
        let to = v[if key < 0x27 { i + v.len() - 1 } else { i + 1 } % v.len()];
        drop(s);
        unsafe { SetFocus(to) };
        send(to, 0xF5, 0, 0);
        return true;
    }
    if !matches!(key, 9 | 27) && (key != 13 || many_lines) { return false; }
    if m.message == 0x102 { return true; }
    if key == 9 {
        let mut v: Vec<H> = s.wins.iter().filter(|(_, w)| w.parent == h && w.kind != Kind::Top && w.style & 0x1_0000 != 0 && w.enabled && w.shown).map(|(k, _)| *k).collect();
        v.sort();
        // With Shift backwards.
        if s.keys.get(&0x10).copied().unwrap_or(false) { v.reverse(); }
        let i = v.iter().position(|k| *k == s.focus).map_or(0, |i| i + 1);
        let to = v.get(i).or(v.first()).copied();
        drop(s);
        if let Some(t) = to { unsafe { SetFocus(t) }; }
        return true;
    }
    // Enter presses the button that has the focus. A box to tick is none.
    let button = s.wins.get(&s.focus).filter(|w| w.kind == Kind::Button && w.style & 15 < 2).map(|w| w.id);
    drop(s);
    send(h, 0x111, if key == 27 { 2 } else { button.unwrap_or(1) }, 0);
    true
}
unsafe fn bitmap(p: usize) -> H {
    unsafe {
        let (w, h, bits, used) = (rd::<i32>(p + 4), rd::<i32>(p + 8).abs(), rd::<u16>(p + 14) as usize, rd::<u32>(p + 32) as usize);
        if w <= 0 || h <= 0 || w > 16384 || h > 16384 { return 0; }
        let colours = if used > 0 { used } else if bits <= 8 { 1 << bits } else { 0 };
        let at = p + rd::<u32>(p) as usize + colours * 4 + if rd::<u32>(p + 16) == 3 { 12 } else { 0 };
        let px = (0..h).flat_map(|y| (0..w).map(move |x| dib(at, p, x, y))).collect();
        let mut s = st();
        let i = s.id();
        s.tools.insert(i, Tool::Bitmap { w, h, px });
        i
    }
}
/// Extra message handlers put in front of a window's own, newest first: (function, id, data).
fn before(h: H, m: u32, w: usize, l: isize, depth: usize) -> isize {
    let (e, own) = { let s = st(); let Some(x) = s.wins.get(&h) else { return 0 }; (s.front.get(&h).and_then(|v| v.iter().rev().nth(depth).copied()), x.extra.get(&-1000).copied().unwrap_or(0)) };
    match e {
        Some((f, id, data)) => { DEPTH.with(|d| d.borrow_mut().push(depth)); let f: extern "win64" fn(H, u32, usize, isize, usize, usize) -> isize = unsafe { std::mem::transmute(f) }; let r = f(h, m, w, l, id, data); DEPTH.with(|d| d.borrow_mut().pop()); r }
        None if own != 0 => { let f: extern "win64" fn(H, u32, usize, isize) -> isize = unsafe { std::mem::transmute(own) }; f(h, m, w, l) }
        None => 0,
    }
}
thread_local! { static DEPTH: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) }; }
unsafe extern "win64" fn front_proc(h: H, m: u32, w: usize, l: isize) -> isize { before(h, m, w, l, 0) }
api! {
    GetFileTitleW(p: W, o: *mut u16, n: u16) -> i16 { let s = wstr(p); let t = s.rsplit(['\\', '/']).next().unwrap_or("").to_string(); if t.encode_utf16().count() >= n as usize { return t.len() as i16 + 1; } out_w(&t, o, n as u32); 0 }
    GetScrollPos(h: H, b: i32) -> i32 { 0 }
    SetScrollPos(h: H, b: i32, p: i32, r: i32) -> i32 { 0 }
    SetScrollInfo(h: H, b: i32, p: usize, r: i32) -> i32 { 0 }
    GetScrollInfo(h: H, b: i32, p: usize) -> i32 { 0 }
    NtQuerySystemInformation(k: u32, p: usize, n: u32, got: *mut u32) -> u32 { 0xC000_0003 }
    SetWindowSubclass(h: H, f: usize, id: usize, data: usize) -> i32 {
        let mut s = st();
        let Some(w) = s.wins.get_mut(&h) else { return 0 };
        if w.class.proc != front_proc as *const () as usize { let own = std::mem::replace(&mut w.class.proc, front_proc as *const () as usize); w.extra.insert(-1000, own); }
        let v = s.front.entry(h).or_default();
        match v.iter_mut().find(|e| (e.0, e.1) == (f, id)) { Some(e) => e.2 = data, None => v.push((f, id, data)) }
        1
    }
    RemoveWindowSubclass(h: H, f: usize, id: usize) -> i32 { let mut s = st(); if let Some(v) = s.front.get_mut(&h) { v.retain(|e| (e.0, e.1) != (f, id)); } 1 }
    DefSubclassProc(h: H, m: u32, w: usize, l: isize) -> isize { let d = DEPTH.with(|d| d.borrow().last().copied()).map_or(0, |d| d + 1); before(h, m, w, l, d) }
    SHGetFolderPathW(h: H, k: i32, t: usize, f: u32, o: *mut u16) -> u32 { out_w("C:\\home", o, 260); 0 }
    FindResourceW(m: H, n: usize, t: usize) -> usize { let r = find(m, t, n); if r == 0 { set_error(1814); } r }
    FindResourceA(m: H, n: usize, t: usize) -> usize { let (n, _a) = widened(n); let (t, _b) = widened(t); FindResourceW(m, n, t) }
    FindResourceExW(m: H, t: usize, n: usize, l: u16) -> usize { FindResourceW(m, n, t) }
    LoadResource(m: H, e: usize) -> usize { if e == 0 { return 0; } let b = MODULES.lock().unwrap().iter().find(|x| e >= x.base && e < x.base + x.size).map_or(0, |x| x.base); b + rd::<u32>(e) as usize }
    LockResource(p: usize) -> usize { p }
    FreeResource(p: usize) -> i32 { 0 }
    SizeofResource(m: H, e: usize) -> u32 { if e == 0 { 0 } else { rd(e + 4) } }
    LoadStringW(m: H, id: u32, b: *mut u16, n: i32) -> i32 { let Some((p, len)) = string(m, id) else { if n > 0 { *b = 0; } return 0 }; if n == 0 { wr(b as usize, p); return len as i32; } let k = len.min(n as usize - 1); std::ptr::copy_nonoverlapping(p as W, b, k); *b.add(k) = 0; k as i32 }
    LoadStringA(m: H, id: u32, b: *mut u8, n: i32) -> i32 { let t = string(m, id).map_or(String::new(), |(p, l)| String::from_utf16_lossy(std::slice::from_raw_parts(p as W, l))); if n <= 0 { return 0; } let k = t.len().min(n as usize - 1); std::ptr::copy_nonoverlapping(t.as_ptr(), b, k); *b.add(k) = 0; k as i32 }
    LoadBitmapW(m: H, n: usize) -> H { match bytes(m, 2, n) { Some((p, _)) => bitmap(p), None => 0 } }
    LoadBitmapA(m: H, n: usize) -> H { let (n, _a) = widened(n); LoadBitmapW(m, n) }
    LoadImageW(m: H, n: usize, k: u32, w: i32, h: i32, f: u32) -> H { if k == 0 { LoadBitmapW(m, n) } else { 1 } }
    GetObjectW(o: H, n: i32, b: usize) -> i32 {
        let Some(t) = tool(&st(), o) else { return 0 };
        match t {
            Tool::Font(f) => fonts::object(&f, n, b, true),
            Tool::Bitmap { w, h, .. } => { if b != 0 { std::ptr::write_bytes(b as *mut u8, 0, n.max(0) as usize); if n >= 24 { wr(b + 4, [w, h, w * 4]); wr(b + 16, [1u16, 32]); } } 32 }
            _ => { if b != 0 { std::ptr::write_bytes(b as *mut u8, 0, n.max(0) as usize); } n }
        }
    }
    GetObjectA(o: H, n: i32, b: usize) -> i32 { let t = tool(&st(), o); if let Some(Tool::Font(f)) = t { fonts::object(&f, n, b, false) } else { GetObjectW(o, n, b) } }
    IntersectRect(o: *mut [i32; 4], a: *const [i32; 4], b: *const [i32; 4]) -> i32 { let (a, b) = (*a, *b); let r = [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]; let any = r[0] < r[2] && r[1] < r[3]; *o = if any { r } else { [0; 4] }; any as i32 }
    CopyRect(o: *mut [i32; 4], a: *const [i32; 4]) -> i32 { *o = *a; 1 }

    LoadMenuW(m: H, n: usize) -> H { load_menu(m, n) }
    LoadMenuA(m: H, n: usize) -> H { let (n, _a) = widened(n); load_menu(m, n) }
    CreateMenu() -> H { let mut s = st(); let h = s.id(); s.menus.insert(h, vec![]); h }
    CreatePopupMenu() -> H { CreateMenu() }
    DestroyMenu(m: H) -> i32 { st().menus.remove(&m).is_some() as i32 }
    AppendMenuW(m: H, f: u32, id: usize, t: usize) -> i32 { put(m, usize::MAX, made(f, id, t, true)) }
    AppendMenuA(m: H, f: u32, id: usize, t: usize) -> i32 { put(m, usize::MAX, made(f, id, t, false)) }
    InsertMenuW(m: H, at: u32, f: u32, id: usize, t: usize) -> i32 { let i = if f & 0x400 != 0 { at as usize } else { st().menus.get(&m).and_then(|v| v.iter().position(|e| e.id == at as usize)).unwrap_or(usize::MAX) }; put(m, i, made(f, id, t, true)) }
    ModifyMenuW(m: H, at: u32, f: u32, id: usize, t: usize) -> i32 { let n = made(f, id, t, true); entry(&mut st(), m, at as usize, f & 0x400 != 0, &mut |e| *e = n.clone()).is_some() as i32 }
    DeleteMenu(m: H, i: u32, f: u32) -> i32 { let mut s = st(); let Some(v) = s.menus.get_mut(&m) else { return 0 }; let at = if f & 0x400 != 0 { Some(i as usize) } else { v.iter().position(|e| e.id == i as usize && e.sub == 0) }; match at { Some(k) if k < v.len() => { v.remove(k); 1 } _ => 0 } }
    RemoveMenu(m: H, i: u32, f: u32) -> i32 { DeleteMenu(m, i, f) }
    GetMenu(h: H) -> H { st().wins.get(&h).map_or(0, |w| w.menu) }
    SetMenu(h: H, m: H) -> i32 { let mut s = st(); if let Some(w) = s.wins.get_mut(&h) { if w.bar > 0 && m != 0 { w.menu = m; } else if w.bar == 0 && m != 0 { w.menu = m; w.bar = BAR; let (ww, hh) = (w.w, w.h); drop(s); resize(h, ww, hh); s = st(); } } draw_bar(&mut s, h); 1 }
    DrawMenuBar(h: H) -> i32 { draw_bar(&mut st(), h); present(h); 1 }
    GetSubMenu(m: H, i: i32) -> H { st().menus.get(&m).and_then(|v| v.get(i as usize)).map_or(0, |e| e.sub) }
    GetMenuItemCount(m: H) -> i32 { st().menus.get(&m).map_or(-1, |v| v.len() as i32) }
    GetMenuItemID(m: H, i: i32) -> u32 { st().menus.get(&m).and_then(|v| v.get(i as usize)).map_or(u32::MAX, |e| if e.sub != 0 { u32::MAX } else { e.id as u32 }) }
    GetMenuState(m: H, i: u32, f: u32) -> u32 { entry(&mut st(), m, i as usize, f & 0x400 != 0, &mut |e| e.state).unwrap_or(u32::MAX) }
    CheckMenuItem(m: H, i: u32, f: u32) -> u32 { entry(&mut st(), m, i as usize, f & 0x400 != 0, &mut |e| { let o = e.state & TICK; e.state = e.state & !TICK | f & TICK; o }).unwrap_or(u32::MAX) }
    EnableMenuItem(m: H, i: u32, f: u32) -> i32 { entry(&mut st(), m, i as usize, f & 0x400 != 0, &mut |e| { let o = e.state & GREY; e.state = e.state & !GREY | f & GREY; o as i32 }).unwrap_or(-1) }
    CheckMenuRadioItem(m: H, a: u32, b: u32, c: u32, f: u32) -> i32 { for i in a..=b { CheckMenuItem(m, i, f & 0x400 | if i == c { TICK } else { 0 }); } 1 }
    TrackPopupMenu(m: H, f: u32, x: i32, y: i32, r: i32, h: H, p: usize) -> i32 { let (ax, bar) = { let s = st(); let t = top_of(&s, h); s.wins.get(&t).map_or((0, 0), |w| (w.ax, w.bar)) }; let id = track(ax, h, m, 0, x, y + bar); if f & 0x100 != 0 { return id as i32; } if id != 0 { post(&mut st(), h, 0x111, id, 0); } 1 }
    TrackPopupMenuEx(m: H, f: u32, x: i32, y: i32, h: H, p: usize) -> i32 { TrackPopupMenu(m, f, x, y, 0, h, 0) }

    LoadAcceleratorsW(m: H, n: usize) -> H { bytes(m, 9, n).map_or(0, |b| b.0) }
    LoadAcceleratorsA(m: H, n: usize) -> H { let (n, _a) = widened(n); LoadAcceleratorsW(m, n) }
    TranslateAcceleratorW(h: H, t: usize, m: *const Msg) -> i32 {
        let m = &*m;
        if t == 0 || !matches!(m.message, 0x100 | 0x102 | 0x106) { return 0; }
        let down = |k: u8| st().keys.get(&k).copied().unwrap_or(false);
        let mut p = t;
        loop {
            let (f, key, cmd) = (rd::<u8>(p), rd::<u16>(p + 2), rd::<u16>(p + 4));
            let hit = if f & 1 != 0 { m.message == 0x100 && key as usize == m.w && down(0x10) == (f & 4 != 0) && down(0x11) == (f & 8 != 0) && down(0x12) == (f & 16 != 0) } else { m.message == if f & 16 != 0 { 0x106 } else { 0x102 } && key as usize == m.w };
            if hit { send(h, 0x111, 0x1_0000 | cmd as usize, 0); return 1; }
            if f & 0x80 != 0 { return 0; }
            p += 8;
        }
    }
    TranslateAcceleratorA(h: H, t: usize, m: *const Msg) -> i32 { TranslateAcceleratorW(h, t, m) }

    DialogBoxParamW(m: H, n: usize, p: H, f: usize, l: isize) -> isize { let Some((d, _)) = bytes(m, 5, n) else { set_error(1813); return -1 }; held(|| dialog(d, p, f, l)) }
    DialogBoxParamA(m: H, n: usize, p: H, f: usize, l: isize) -> isize { let (n, _a) = widened(n); DialogBoxParamW(m, n, p, f, l) }
    DialogBoxIndirectParamW(m: H, d: usize, p: H, f: usize, l: isize) -> isize { held(|| dialog(d, p, f, l)) }
    DialogBoxIndirectParamA(m: H, d: usize, p: H, f: usize, l: isize) -> isize { held(|| dialog(d, p, f, l)) }
    CreateDialogParamW(m: H, n: usize, p: H, f: usize, l: isize) -> H { let Some((d, _)) = bytes(m, 5, n) else { set_error(1813); return 0 }; dialog(d, p, f, l) }
    CreateDialogParamA(m: H, n: usize, p: H, f: usize, l: isize) -> H { let (n, _a) = widened(n); CreateDialogParamW(m, n, p, f, l) }
    CreateDialogIndirectParamW(m: H, d: usize, p: H, f: usize, l: isize) -> H { dialog(d, p, f, l) }
    EndDialog(h: H, r: isize) -> i32 { st().ended.insert(h, r); 1 }
    IsDialogMessageW(h: H, m: *const Msg) -> i32 { let m = *m; if h == 0 || top_of(&st(), m.hwnd) != h { return 0; } if !dialog_key(h, &m) { dispatch(&m); } 1 }
    IsDialogMessageA(h: H, m: *const Msg) -> i32 { IsDialogMessageW(h, m) }
    DefDlgProcW(h: H, m: u32, w: usize, l: isize) -> isize { dialog_proc(h, m, w, l) }
    CheckRadioButton(h: H, a: i32, b: i32, c: i32) -> i32 { for i in a..=b { CheckDlgButton(h, i, (i == c) as u32); } 1 }
    ShellAboutW(h: H, t: W, o: W, i: H) -> i32 { let t = wstr(t); let t = t.split('#').next().unwrap_or("").to_string(); boxed(&format!("About {t}"), &format!("{t}\n{}\nRunning on AXIOM OS", if o.is_null() { String::new() } else { wstr(o) }), 0) }
    ShellAboutA(h: H, t: A, o: A, i: H) -> i32 { let o = if o.is_null() { String::new() } else { astr(o) }; ShellAboutW(h, wide(&astr(t)).as_ptr(), wide(&o).as_ptr(), i) }

    MonitorFromRect(r: usize, f: u32) -> H { 1 }
    MonitorFromWindow(h: H, f: u32) -> H { 1 }
    MonitorFromPoint(p: usize, f: u32) -> H { 1 }
    GetMonitorInfoW(m: H, p: usize) -> i32 { let r = [0, 0, GetSystemMetrics(0), GetSystemMetrics(1)]; wr(p + 4, r); wr(p + 20, [0, 0, r[2], r[3] - 46]); wr(p + 36, 1u32); 1 }
    GetMonitorInfoA(m: H, p: usize) -> i32 { GetMonitorInfoW(m, p) }
    GetDpiForWindow(h: H) -> u32 { 96 }
    GetDpiForSystem() -> u32 { 96 }
    GetWindowPlacement(h: H, p: usize) -> i32 { let mut r = [0; 4]; if GetWindowRect(h, &mut r) == 0 { return 0; } wr(p + 4, [0u32, 1]); wr(p + 28, r); 1 }
    SetWindowPlacement(h: H, p: usize) -> i32 { let r: [i32; 4] = rd(p + 28); if r[2] > r[0] && r[3] > r[1] { MoveWindow(h, r[0], r[1], r[2] - r[0], r[3] - r[1], 1); } ShowWindow(h, 1); 1 }
    MapWindowPoints(a: H, b: H, p: *mut [i32; 2], n: u32) -> i32 { let o = |mut h: H| { let s = st(); let (mut x, mut y) = (0, 0); while let Some(w) = s.wins.get(&h) && w.kind != Kind::Top { x += w.x; y += w.y; h = w.parent; } (x, y) }; let (f, t) = (o(a), o(b)); for i in 0..n as usize { let q = &mut *p.add(i); q[0] += f.0 - t.0; q[1] += f.1 - t.1; } 0 }
    ClientToScreen(h: H, p: *mut [i32; 2]) -> i32 { MapWindowPoints(h, 0, p, 1); 1 }
    ScreenToClient(h: H, p: *mut [i32; 2]) -> i32 { MapWindowPoints(0, h, p, 1); 1 }
    RegisterWindowMessageW(n: W) -> u32 { let n = wstr(n).to_lowercase(); let mut s = st(); let i = s.names.iter().position(|x| *x == n).unwrap_or_else(|| { s.names.push(n); s.names.len() - 1 }); 0xC000 + i as u32 }
    GetOpenFileNameW(p: usize) -> i32 { file_box(p, false, true) }
    GetOpenFileNameA(p: usize) -> i32 { file_box(p, false, false) }
    GetSaveFileNameW(p: usize) -> i32 { file_box(p, true, true) }
    GetSaveFileNameA(p: usize) -> i32 { file_box(p, true, false) }
    CommDlgExtendedError() -> u32 { WHY.load(std::sync::atomic::Ordering::Relaxed) }
    RegisterWindowMessageA(n: A) -> u32 { RegisterWindowMessageW(wide(&astr(n)).as_ptr()) }
    SetViewportOrgEx(d: H, x: i32, y: i32, o: *mut [i32; 2]) -> i32 { let mut s = st(); let Some(d) = s.dcs.get_mut(&d) else { return 0 }; give(o, [d.ox, d.oy]); (d.ox, d.oy) = (x, y); 1 }
    OffsetWindowOrgEx(d: H, x: i32, y: i32, o: *mut [i32; 2]) -> i32 { let mut s = st(); let Some(d) = s.dcs.get_mut(&d) else { return 0 }; give(o, [-d.ox, -d.oy]); d.ox -= x; d.oy -= y; 1 }
    ExtTextOutW(d: H, x: i32, y: i32, f: u32, r: *const [i32; 4], t: W, n: u32, g: usize) -> i32 { if f & 2 != 0 && !r.is_null() { let r = *r; let mut s = st(); draw(&mut s, d, |a, d, _| a.fill(r[0], r[1], r[2], r[3], swap(d.back))); } if n > 0 { TextOutW(d, x, y, t, n as i32); } 1 }
}
extern "win64" fn no() -> usize { 0 }
/// Why the last box for a file gave none: 0 when the person didn't want one.
pub static WHY: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// The boxes to open and to save a file, which are AXIOM's. `p`: the program's OPENFILENAME. `long`: its texts are UTF-16.
unsafe fn file_box(p: usize, save: bool, long: bool) -> i32 {
    unsafe {
        let why = |e: u32| { WHY.store(e, std::sync::atomic::Ordering::Relaxed); 0 };
        why(0);
        // A name that isn't text could be another one's. Then nothing is suggested.
        let given = |a: usize| if long { wname(a as W) } else { aname(a as A) }.unwrap_or_default();
        let (to, room, only, only_room): (usize, u32, usize, u32) = (rd(p + 48), rd(p + 56), rd(p + 64), rd(p + 72));
        if to == 0 { return why(0x3002); }
        let (name, title, ending) = (unix_path(&given(to)), given(rd(p + 88)), given(rd(p + 104)));
        // Some give what they want to see, such as `*.txt`. That is no name.
        let suggested = name.rsplit('/').next().filter(|n| !n.contains(['*', '?'])).unwrap_or("");
        // A folder in the suggestion goes before the one to start in.
        let folder = match name.rsplit_once('/') { Some((f, _)) => format!("{f}/"), None => unix_path(&given(rd(p + 80))) };
        let folder = if folder.is_empty() { folder } else { real_case(&folder).unwrap_or(folder) };
        let file = loop {
            let Ok(got) = pick_file(save, &title, &folder, suggested, ending.trim_start_matches('.'), true) else { return why(0xFFFF) };
            let Some(got) = got else { return 0 };
            if let Some(t) = got.to_str().filter(|t| !t.contains('\\')) { break windows_path(t); }
            message("Not this file", &format!("{}: part of this isn't text, or has \\ in it, so a Windows program could take it for another file. Give it another name first.", got.to_string_lossy()));
        };
        let units = |t: &str| if long { t.encode_utf16().count() } else { t.len() } as u32;
        let n = units(&file) + 1;
        if n > room { if room * if long { 2 } else { 1 } >= 2 { wr(to, n.min(0xFFFF) as u16); } return why(0x3003); }
        let put = |t: &str, to: usize, room: u32| if long { out_w(t, to as _, room) } else { out_a(t, to as _, room) };
        put(&file, to, room);
        let start = file.rfind('\\').map_or(0, |i| i + 1);
        let last = &file[start..];
        if only != 0 { put(last, only, only_room); }
        wr(p + 100, units(&file[..start]) as u16);
        wr(p + 102, last.rfind('.').map_or(0, |i| units(&file[..start + i + 1])) as u16);
        1
    }
}
fn more() -> Vec<(&'static str, usize)> { [("#410", SetWindowSubclass as *const () as usize), ("#412", RemoveWindowSubclass as *const () as usize), ("#413", DefSubclassProc as *const () as usize)].into_iter().chain(["CreateEllipticRgn", "CreateRectRgn", "OffsetRgn", "SetWindowRgn", "SelectClipRgn", "ExcludeClipRect", "DragAcceptFiles", "DragFinish", "FindTextW", "ReplaceTextW", "PrintDlgW", "WinHelpW", "HtmlHelpW", "Shell_NotifyIconW"].iter().map(|n| (*n, no as *const () as usize))).collect() }
