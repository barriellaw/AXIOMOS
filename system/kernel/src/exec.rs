//! Recognising a program and starting it.
//!
//! Linux programs are loaded directly. Windows and DOS programs and packages are handed to their
//! translator (`/axiom/winrun`, `/axiom/dosrun`, `/axiom/unpack`), itself an ordinary program.
use core::cell::Cell;
use alloc::{format, string::{String, ToString}, vec, vec::Vec};
use crate::{arch::{Frame, UCS, UCS32, UDS}, fs::{self, Node, NodeRef}, mem::{self, Back, R, Space, W, X}, name, task};

#[derive(Clone, Copy, PartialEq)]
pub enum Family { Linux, Windows, Dos, Script, Mac, Android, Package, Other, Document, Picture }
pub struct About { pub family: Family, pub label: String, pub gui: bool, pub problem: Option<String> }

/// A file looked at a little at a time, because it can be larger than memory.
struct Peek<'a> { node: &'a Node, len: u64, /** What went wrong with reading, if anything did. */ bad: Cell<Option<i32>> }
impl<'a> Peek<'a> {
    fn new(node: &'a Node) -> Self { Peek { node, len: node.len(), bad: Cell::new(None) } }
    /// Fills `out` as far as the file goes. A part that can't be read looks like the file's end, and `bad` tells the two apart.
    fn read(&self, at: u64, out: &mut [u8]) -> usize { self.node.read_at(at, out).unwrap_or_else(|e| { self.bad.set(Some(e)); 0 }) }
    fn get<const N: usize>(&self, at: u64) -> Option<[u8; N]> { let mut b = [0; N]; (self.read(at, &mut b) == N).then_some(b) }
    fn starts_with(&self, b: &[u8]) -> bool { let mut own = [0; 16]; self.read(0, &mut own[..b.len()]) == b.len() && own[..b.len()] == *b }
    /// Up to 4096 bytes: nothing that is read this way may be longer, and a file can say it is.
    fn some(&self, at: u64, len: usize) -> Vec<u8> { let mut b = vec![0; len.min(4096)]; let n = self.read(at, &mut b); b.truncate(n); b }
    /// What follows the `#!` of a script.
    fn first_line(&self) -> String { name::kept(self.some(2, 4096).split(|c| *c == b'\n').next().unwrap_or(&[])).trim().to_string() }
    /// Whether the first megabyte has these bytes in it.
    fn has(&self, needle: &[u8]) -> bool {
        let (mut b, mut at, end) = (vec![0; 16384], 0, self.len.min(1 << 20));
        while at + needle.len() as u64 <= end {
            let n = b.len().min((end - at) as usize);
            let n = self.read(at, &mut b[..n]);
            if b[..n].windows(needle.len()).any(|w| w == needle) { return true; }
            if n < needle.len() { return false; }
            at += (n - needle.len() + 1) as u64;
        }
        false
    }
}
fn u16at(b: &Peek, o: u64) -> u32 { b.get(o).map_or(0, u16::from_le_bytes) as u32 }
fn u32at(b: &Peek, o: u64) -> u32 { b.get(o).map_or(0, u32::from_le_bytes) }
fn u64at(b: &Peek, o: u64) -> u64 { b.get(o).map_or(0, u64::from_le_bytes) }

/// Works out what a file is and, if AXIOM can't run it, why not, in plain words.
pub fn identify(name: &str, node: &Node, eyes: &fs::Eyes) -> About {
    // Found by whoever asks: what it needs may be a name in `/proc` that this one knows nothing of.
    let there = |p: &str| fs::Way { at: fs::Spot { text: p.into(), void: eyes.void }, eyes: eyes.clone() }.lookup().is_ok();
    let b = Peek::new(node);
    let about = recognise(name, &b, &there);
    if b.bad.get().is_none() { return about; }
    About { family: Family::Other, label: "Unreadable file".into(), gui: false, problem: Some("A part of it couldn't be read from the disk.".into()) }
}
fn recognise(name: &str, b: &Peek, there: &dyn Fn(&str) -> bool) -> About {
    let lower = name.to_ascii_lowercase();
    let ext = lower.rsplit('/').next().unwrap_or("").rsplit_once('.').map_or("", |x| x.1);
    let ok = |family, label: &str| About { family, label: label.into(), gui: false, problem: None };
    let no = |family, label: &str, why: &str| About { family, label: label.into(), gui: false, problem: Some(why.into()) };
    if b.starts_with(b"\x7fELF") {
        let narrow = b.get(4) == Some([1]);
        if u16at(b, 18) != if narrow { 3 } else { 62 } { return no(Family::Linux, "Linux program for another processor", "It was made for a different kind of processor (such as ARM). Look for a version marked x86-64 or amd64."); }
        if b.get(7) == Some([9]) { return no(Family::Other, "FreeBSD program", "AXIOM doesn't have a FreeBSD translator yet."); }
        if b.get(8) == Some([b'A', b'I', 1]) { return no(Family::Linux, "AppImage", "This is an AppImage of the old kind, which AXIOM can't open. Look for a newer version of the program."); }
        if b.get(8) == Some([b'A', b'I', 2]) && narrow { return no(Family::Linux, "32-bit AppImage", "It was made for 32-bit computers. AXIOM opens 64-bit AppImages so far."); }
        if b.get(8) == Some([b'A', b'I', 2]) { return ok(Family::Package, "AppImage"); }
        let elf = match Elf::take_apart(b) { Ok(e) => e, Err(_) => return no(Family::Linux, "Damaged Linux program", "The file is incomplete or damaged.") };
        if let Some(i) = &elf.interp {
            if i.contains("/system/") { return no(Family::Android, "Android program", "Android programs are planned for a later version of AXIOM."); }
            if narrow { return no(Family::Linux, "32-bit Linux program", "It needs shared libraries for 32-bit programs, which AXIOM can't use yet. 32-bit programs that bring everything along can start."); }
            if !there(i) { return no(Family::Linux, "Linux program", &format!("It needs the shared system library {}, which isn't on this AXIOM disk. Put the program in the programs folder before building AXIOM and its libraries come along automatically.", name::shown(i))); }
        } else if elf.kind == 3 && elf.entry == 0 { return no(Family::Linux, "Linux library", "This is a library that other programs use, not a program."); }
        return ok(Family::Linux, if narrow { "32-bit Linux program" } else { "Linux program" });
    }
    if b.starts_with(b"MZ") {
        let pe = u32at(b, 0x3C) as u64;
        if b.get(pe) == Some(*b"PE\0\0") {
            let (machine, opt) = (u16at(b, pe + 4), pe + 24);
            if u16at(b, pe + 22) & 0x2000 != 0 { return no(Family::Windows, "Windows library (DLL)", "This is a library that other programs use, not a program."); }
            if machine == 0x14C { return no(Family::Windows, "32-bit Windows program", "It was made for 32-bit Windows. AXIOM runs 64-bit Windows programs so far; many programs also offer an x64 version."); }
            if machine != 0x8664 { return no(Family::Windows, "Windows program for another processor", "It was made for ARM computers. Look for the x64 version."); }
            if u32at(b, opt + 112 + 14 * 8) != 0 { return no(Family::Windows, "Windows .NET program", "It needs Microsoft's .NET system, which AXIOM doesn't have yet."); }
            let gui = u16at(b, opt + 68) == 2;
            return About { family: Family::Windows, label: if gui { "Windows app" } else { "Windows program" }.into(), gui, problem: None };
        }
        if b.get(pe) == Some(*b"NE") && pe != 0 { return no(Family::Windows, "16-bit Windows or OS/2 program", "It was made for Windows 3 or OS/2, which AXIOM can't run yet."); }
        if matches!(b.get(pe), Some([b'L', b'E' | b'X'])) && pe != 0 { return no(Family::Dos, "32-bit DOS or OS/2 program", "It needs a DOS extender (protected mode), which AXIOM's DOS side doesn't have yet."); }
        return ok(Family::Dos, "DOS program");
    }
    match b.get(0).map(u32::from_be_bytes) {
        Some(0xCAFEBABE) if u32at(b, 4).swap_bytes() > 40 => return no(Family::Other, "Java class", "It needs Java, which isn't part of AXIOM yet."),
        Some(0xCFFAEDFE | 0xCEFAEDFE | 0xFEEDFACF | 0xFEEDFACE | 0xCAFEBABE) => return no(Family::Mac, "macOS program", "macOS programs are planned for a later version of AXIOM."),
        Some(0x0061736D) => return no(Family::Other, "WebAssembly program", "AXIOM doesn't have a WebAssembly translator yet."),
        Some(0xD0CF11E0) if ext == "msi" => return no(Family::Windows, "Windows installer package", "AXIOM can't open installer packages yet. If the program has a portable .exe version, try that."),
        Some(0xEDABEEDB) => return ok(Family::Package, "Linux package (.rpm)"),
        _ => {}
    }
    if b.starts_with(b"PK\x03\x04") {
        if ext == "apk" || b.has(b"AndroidManifest.xml") { return no(Family::Android, "Android app", "Android apps are planned for a later version of AXIOM."); }
        if ext == "jar" { return no(Family::Other, "Java program", "It needs Java, which isn't part of AXIOM yet."); }
        return no(Family::Document, "Zip archive", "This is a bundle of files, not a program. The unzip command in the Terminal can open it.");
    }
    // Texts begin with "BM" too, and so may a DOS program, so there the header's size and the number of planes have to be right as well.
    let bmp = b.starts_with(b"BM") && matches!(u32at(b, 14), 12 | 40 | 52 | 56 | 64 | 108 | 124) && u16at(b, if u32at(b, 14) == 12 { 22 } else { 26 }) == 1;
    let picture = if b.starts_with(b"\x89PNG\r\n\x1A\n") { "PNG picture" } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) { "JPEG picture" } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") { "GIF picture" } else if bmp { "BMP picture" } else { "" };
    // Always with a problem. Without one it would be handed to the shell, and be a line in the menu.
    if !picture.is_empty() { return no(Family::Picture, picture, "This is a picture, not a program. Double-click it in Files to look at it."); }
    // How many tables a font has, so that not every file with these four bytes is one.
    let tables = matches!(b.get(4), Some([hi, lo]) if (1..=128).contains(&u16::from_be_bytes([hi, lo])));
    if b.starts_with(b"OTTO") && tables { return no(Family::Document, "Font", "This is a font, not a program. Its letters are stored in a way (PostScript) that AXIOM can't show yet. Many fonts also come as TrueType files, which work."); }
    if (b.starts_with(&[0, 1, 0, 0]) || b.starts_with(b"true")) && tables || b.starts_with(b"ttcf") {
        return no(Family::Document, "Font", "This is a font, not a program. Windows programs find it once it is in the folder /home/fonts. In Terminal, \"mkdir -p /home/fonts\" makes that folder, and \"cp\" copies the font there.");
    }
    if ext == "dmg" { return no(Family::Mac, "macOS disk image", "macOS programs are planned for a later version of AXIOM."); }
    if b.starts_with(b"!<arch>\ndebian") { return ok(Family::Package, "Linux package (.deb)"); }
    if b.starts_with(b"#!") {
        let line = b.first_line();
        let interp = line.split_whitespace().next().unwrap_or("");
        if !there(interp) { return no(Family::Script, "Script", &format!("It needs {}, which isn't on this AXIOM disk.", name::shown(interp))); }
        return ok(Family::Script, "Script");
    }
    if ext == "com" && (1..=0xFE00).contains(&b.len) { return ok(Family::Dos, "DOS program"); }
    if ext == "bat" || ext == "cmd" || ext == "ps1" { return no(Family::Windows, "Windows script", "AXIOM doesn't understand Windows script files yet."); }
    if ext == "sh" { return ok(Family::Script, "Script"); }
    no(Family::Document, "Document", "This file isn't a program.")
}

struct Seg { ty: u32, flags: u32, off: u64, va: u64, fsz: u64, msz: u64 }
struct Elf { /** Made for 32 bits. */ narrow: bool, kind: u32, entry: u64, phoff: u64, segs: Vec<Seg>, interp: Option<String> }
impl Elf {
    fn parse(node: &Node) -> Result<Elf, i32> { let b = Peek::new(node); let e = Self::take_apart(&b); b.bad.get().map_or(e, Err) }
    fn take_apart(b: &Peek) -> Result<Elf, i32> {
        let narrow = b.starts_with(b"\x7fELF\x01\x01");
        // The sizes of the header and of a part are in other places for 32 bits, and the words are half as long.
        let (processor, part, at_size, top) = if narrow { (3, 32, 42, mem::NARROW_TOP) } else { (62, 56, 54, mem::USER_TOP) };
        if !narrow && !b.starts_with(b"\x7fELF\x02\x01") || u16at(b, 18) != processor || u16at(b, at_size) as u64 != part { return Err(8); }
        let word = |o: u64| u32at(b, o) as u64;
        let (entry, phoff) = if narrow { (word(24), word(28)) } else { (u64at(b, 24), u64at(b, 32)) };
        let n = u16at(b, at_size + 2) as u64;
        if n > 128 || phoff > b.len || phoff + n * part > b.len { return Err(8); }
        let mut e = Elf { narrow, kind: u16at(b, 16), entry, phoff, segs: Vec::new(), interp: None };
        for i in 0..n {
            let p = phoff + i * part;
            let s = if narrow { Seg { ty: u32at(b, p), flags: u32at(b, p + 24), off: word(p + 4), va: word(p + 8), fsz: word(p + 16), msz: word(p + 20) } }
                else { Seg { ty: u32at(b, p), flags: u32at(b, p + 4), off: u64at(b, p + 8), va: u64at(b, p + 16), fsz: u64at(b, p + 32), msz: u64at(b, p + 40) } };
            if s.ty == 1 && (s.off.checked_add(s.fsz).is_none_or(|e| e > b.len) || s.fsz > s.msz || s.va.checked_add(s.msz).is_none_or(|e| e >= top) || s.va % 4096 != s.off % 4096) { return Err(8); }
            if s.ty == 3 {
                let raw = b.some(s.off, s.fsz as usize);
                if raw.len() as u64 != s.fsz { return Err(8); }
                e.interp = Some(name::kept(&raw).trim_end_matches('\0').to_string());
            }
            e.segs.push(s);
        }
        Ok(e)
    }
    fn span(&self) -> (u64, u64) {
        let l = || self.segs.iter().filter(|s| s.ty == 1);
        (l().map(|s| mem::down(s.va)).min().unwrap_or(0), l().map(|s| mem::up(s.va + s.msz)).max().unwrap_or(0))
    }
    /// Is every part of the program, and its first instruction, in the room that this one has, once moved by `bias`?
    fn fits(&self, sp: &Space, bias: u64) -> bool {
        let (lo, hi) = self.span();
        let (start, entry) = (lo.wrapping_add(bias), self.entry.wrapping_add(bias));
        // `hi - lo` can't wrap (parse checked both), so neither can the sum once `start` is in range.
        hi > lo && start >= 4096 && start < sp.stack() && start + (hi - lo) < sp.stack() - 0x2000 && entry < sp.top
    }
    /// Only after `fits`.
    fn map(&self, sp: &mut Space, node: &NodeRef, bias: u64) {
        for s in self.segs.iter().filter(|s| s.ty == 1 && s.msz > 0) {
            let prot = if s.flags & 4 != 0 { R } else { 0 } | if s.flags & 2 != 0 { W } else { 0 } | if s.flags & 1 != 0 { X } else { 0 };
            let (start, skew) = (mem::down(s.va.wrapping_add(bias)), s.va & 4095);
            let mid = if s.fsz == 0 { start } else { mem::up(s.va.wrapping_add(bias) + s.fsz) };
            sp.add(start, mid, prot, Back::File { node: node.clone(), off: s.off - skew, len: skew + s.fsz });
            sp.add(mid, mem::up(s.va.wrapping_add(bias) + s.msz), prot, Back::Anon);
        }
    }
}

/// Replaces the current program. On failure before the switch the old one carries on.
/// The error holds the Linux number and the same thing in words.
pub fn exec(mut way: fs::Way, mut argv: Vec<Vec<u8>>, envp: Vec<Vec<u8>>, f: &mut Frame) -> Result<(), (i32, String)> {
    let t = task::cur();
    // The name it was asked for by, not that of a translator or of what a link leads to.
    let mut comm = task::Name::default();
    for (to, b) in comm[..15].iter_mut().zip(name::raw(way.at.text.rsplit('/').next().unwrap_or(""))) { *to = b; }
    let oops = |n: i32| (n, format!("{}", crate::sys::explain(n)));
    let mut hops = 0;
    let (node, real, elf) = loop {
        let (node, real) = way.resolve(true).map_err(oops)?;
        if !node.is_file() { return Err((13, "That's a folder, not a program.".into())); }
        let about = identify(&way.at.text, &node, &way.eyes);
        if let Some(p) = about.problem { return Err((8, p)); }
        hops += 1;
        if hops > 5 { return Err(oops(40)); }
        match about.family {
            Family::Linux => { let e = Elf::parse(&node).map_err(oops)?; break (node, real, e); }
            Family::Windows | Family::Dos | Family::Package => {
                let run = match about.family { Family::Dos => "/axiom/dosrun", Family::Package => "/axiom/unpack", _ => "/axiom/winrun" };
                if argv.is_empty() { argv.push(Vec::new()); }
                argv[0] = name::raw(&way.at.text);
                argv.insert(0, run.as_bytes().to_vec());
                way = fs::Way::from(&"/".into(), run, way.eyes);
            }
            _ => {
                let line = { let b = Peek::new(&node); if b.starts_with(b"#!") { b.first_line() } else { "/bin/sh".into() } };
                let (interp, arg) = line.split_once(char::is_whitespace).unwrap_or((&line, ""));
                let mut v = vec![name::raw(interp)];
                if !arg.trim().is_empty() { v.push(name::raw(arg.trim())); }
                v.push(name::raw(&way.at.text));
                v.extend(argv.into_iter().skip(1));
                argv = v;
                way = fs::Way::from(&t.base().cwd.borrow(), interp, way.eyes);
            }
        }
    };
    let ld = match &elf.interp {
        Some(i) => { let n = fs::Way::from(&"/".into(), i, way.eyes).lookup().map_err(oops)?; let e = Elf::parse(&n).map_err(oops)?; if e.narrow != elf.narrow { return Err(oops(8)); } Some((n, e)) }
        None => None,
    };
    if argv.iter().chain(&envp).map(|a| a.len() + 9).sum::<usize>() > 2 << 20 { return Err(oops(7)); }
    let mut sp = Space::new().ok_or_else(|| oops(12))?;
    if elf.narrow { sp.top = mem::NARROW_TOP; }
    let bias = if elf.kind == 3 { if elf.narrow { 0x5655_5000 } else { 0x5555_5555_4000u64 }.wrapping_sub(elf.span().0) } else { 0 };
    if !elf.fits(&sp, bias) { return Err(oops(8)); }
    elf.map(&mut sp, &node, bias);
    sp.brk0 = elf.span().1.wrapping_add(bias) + 0x1000;
    sp.brk = sp.brk0;
    let (stack, top) = (sp.stack(), sp.top);
    sp.add(stack, top, R | W, Back::Anon);
    let (mut base, mut entry) = (0, elf.entry.wrapping_add(bias));
    if let Some((n, e)) = &ld {
        let (lo, hi) = e.span();
        let at = sp.gap(hi - lo).ok_or_else(|| oops(12))?;
        base = at.wrapping_sub(lo);
        if !e.fits(&sp, base) { return Err(oops(8)); }
        e.map(&mut sp, n, base);
        entry = e.entry.wrapping_add(base);
    }
    if sp.within(0, stack) > t.proc.limit(9) || sp.private(0, stack, true) > t.proc.limit(2) { return Err(oops(12)); }

    // ---- no way back from here ----
    for o in task::tasks().iter().filter(|o| alloc::rc::Rc::ptr_eq(&o.proc, &t.proc) && o.tid != t.tid) { o.killed.set(Some(0)); }
    t.unshare_files(true);
    *t.proc.base.borrow_mut() = t.base();
    let gone: Vec<_> = t.files().borrow_mut().iter_mut().filter_map(|s| s.take_if(|s| s.cloexec)).collect();
    crate::sys::shut(gone);
    for a in t.proc.actions.borrow_mut().iter_mut() { if a.handler != 1 { *a = Default::default(); } }
    *t.proc.was.borrow_mut() = t.proc.name();
    *t.proc.exe.borrow_mut() = real.text;
    *t.proc.cmdline.borrow_mut() = argv.iter().flat_map(|a| a.iter().copied().chain([0])).collect();
    t.drop_timers();
    t.proc.parent_waits.set(false);
    t.proc.execed.set(true);
    (t.comm.set(comm), t.proc.comm.set(comm), t.proc.main.set(t.tid), t.keeps.set(false));
    t.proc.trace.set(envp.iter().any(|e| e == b"AXIOM_TRACE=calls"));
    t.clear_tid.set(0);
    t.altstack.set((0, 0));
    t.set_space(sp);
    (t.fs.set(0), t.gs.set(0));
    t.set_bases();
    t.fresh_fx();
    t.load_fx();
    let phdr = elf.segs.iter().find(|s| s.ty == 6).map(|s| s.va + bias)
        .or_else(|| elf.segs.iter().find(|s| s.ty == 1 && s.off <= elf.phoff && elf.phoff < s.off + s.fsz).map(|s| s.va + elf.phoff - s.off + bias)).unwrap_or(0);
    let (user, group) = { let u = t.proc.users.borrow(); t.rights.set(t.rights.get().started(&u, t.bound.get())); (u.user() as u64, u.group() as u64) };
    let build = || -> Result<u64, i32> {
        let mut p = top - 16;
        let mut push = |b: &[u8]| { p -= b.len() as u64 + 1; let m = mem::user_mut(p, b.len() + 1)?; m[..b.len()].copy_from_slice(b); m[b.len()] = 0; Ok::<u64, i32>(p) };
        let execfn = push(&name::raw(&way.at.text))?;
        let platform = push(if elf.narrow { b"i686" } else { b"x86_64" })?;
        let mut seed = [0u8; 16];
        crate::random::fill(&mut seed);
        let random = push(&seed)?;
        let av = argv.iter().map(|a| push(a)).collect::<Result<Vec<_>, _>>()?;
        let ev = envp.iter().map(|a| push(a)).collect::<Result<Vec<_>, _>>()?;
        let aux = [(3, phdr), (4, if elf.narrow { 32 } else { 56 }), (5, elf.segs.len() as u64), (6, 4096), (7, base), (8, 0), (9, elf.entry + bias), (11, user), (12, user), (13, group), (14, group),
            (15, platform), (16, 0x078B_FBFF), (17, 100), (23, 0), (25, random), (31, execfn), (0, 0)];
        let mut w = vec![argv.len() as u64];
        w.extend(av); w.push(0); w.extend(ev); w.push(0);
        for (k, v) in aux { w.push(k); w.push(v); }
        let size = if elf.narrow { 4 } else { 8 };
        let sp = (p - (w.len() * size) as u64) & !15;
        let m = mem::user_mut(sp, w.len() * size)?;
        for (c, v) in m.chunks_mut(size).zip(&w) { c.copy_from_slice(&v.to_le_bytes()[..size]); }
        Ok(sp)
    };
    match build() {
        Ok(sp) => *f = Frame { rip: entry, cs: if elf.narrow { UCS32 } else { UCS }, rflags: 0x202, rsp: sp, ss: UDS, ..Default::default() },
        Err(12) => task::no_memory(),
        Err(_) => task::exit_all(9),
    }
    Ok(())
}
