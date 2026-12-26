//! Recognising a program and starting it.
//!
//! Linux programs are loaded directly. Windows and DOS programs are handed to their
//! translator (`/axiom/winrun`, `/axiom/dosrun`), itself an ordinary program.
use alloc::{format, string::{String, ToString}, vec, vec::Vec};
use crate::{arch::{Frame, UCS, UDS}, fs::{self, NodeRef}, mem::{self, Back, R, Space, W, X}, task};

#[derive(Clone, Copy, PartialEq)]
pub enum Family { Linux, Windows, Dos, Script, Mac, Android, Other, Document }
pub struct About { pub family: Family, pub label: String, pub gui: bool, pub problem: Option<String> }

fn u16at(b: &[u8], o: usize) -> u32 { b.get(o..o + 2).map_or(0, |s| u16::from_le_bytes([s[0], s[1]]) as u32) }
fn u32at(b: &[u8], o: usize) -> u32 { b.get(o..o + 4).map_or(0, |s| u32::from_le_bytes(s.try_into().unwrap())) }
fn u64at(b: &[u8], o: usize) -> u64 { b.get(o..o + 8).map_or(0, |s| u64::from_le_bytes(s.try_into().unwrap())) }

/// Works out what a file is and, if AXIOM can't run it, why not, in plain words.
pub fn identify(name: &str, b: &[u8]) -> About {
    let lower = name.to_ascii_lowercase();
    let ext = lower.rsplit('/').next().unwrap_or("").rsplit_once('.').map_or("", |x| x.1);
    let ok = |family, label: &str| About { family, label: label.into(), gui: false, problem: None };
    let no = |family, label: &str, why: &str| About { family, label: label.into(), gui: false, problem: Some(why.into()) };
    let has = |needle: &[u8]| b[..b.len().min(1 << 20)].windows(needle.len()).any(|w| w == needle);
    if b.starts_with(b"\x7fELF") {
        if b.get(4) == Some(&1) { return no(Family::Linux, "32-bit Linux program", "It was made for 32-bit computers. AXIOM runs 64-bit Linux programs so far."); }
        if u16at(b, 18) != 62 { return no(Family::Linux, "Linux program for another processor", "It was made for a different kind of processor (such as ARM). Look for a version marked x86-64 or amd64."); }
        if b.get(7) == Some(&9) { return no(Family::Other, "FreeBSD program", "AXIOM doesn't have a FreeBSD translator yet."); }
        if b.get(8..10) == Some(b"AI") { return no(Family::Linux, "AppImage", "AppImages unpack themselves with a feature of the Linux kernel that AXIOM doesn't have yet."); }
        let elf = match Elf::parse(b) { Ok(e) => e, Err(_) => return no(Family::Linux, "Damaged Linux program", "The file is incomplete or damaged.") };
        if let Some(i) = &elf.interp {
            if i.contains("/system/") { return no(Family::Android, "Android program", "Android programs are planned for a later version of AXIOM."); }
            if fs::lookup(i).is_err() { return no(Family::Linux, "Linux program", &format!("It needs the shared system library {i}, which isn't on this AXIOM disk. Put the program in the programs folder before building AXIOM and its libraries come along automatically.")); }
        } else if elf.kind == 3 && elf.entry == 0 { return no(Family::Linux, "Linux library", "This is a library that other programs use, not a program."); }
        return ok(Family::Linux, "Linux program");
    }
    if b.starts_with(b"MZ") {
        let pe = u32at(b, 0x3C) as usize;
        if b.get(pe..pe + 4) == Some(b"PE\0\0") {
            let (machine, opt) = (u16at(b, pe + 4), pe + 24);
            if u16at(b, pe + 22) & 0x2000 != 0 { return no(Family::Windows, "Windows library (DLL)", "This is a library that other programs use, not a program."); }
            if machine == 0x14C { return no(Family::Windows, "32-bit Windows program", "It was made for 32-bit Windows. AXIOM runs 64-bit Windows programs so far; many programs also offer an x64 version."); }
            if machine != 0x8664 { return no(Family::Windows, "Windows program for another processor", "It was made for ARM computers. Look for the x64 version."); }
            if u32at(b, opt + 112 + 14 * 8) != 0 { return no(Family::Windows, "Windows .NET program", "It needs Microsoft's .NET system, which AXIOM doesn't have yet."); }
            let gui = u16at(b, opt + 68) == 2;
            return About { family: Family::Windows, label: if gui { "Windows app" } else { "Windows program" }.into(), gui, problem: None };
        }
        if b.get(pe..pe + 2) == Some(b"NE") && pe != 0 { return no(Family::Windows, "16-bit Windows or OS/2 program", "It was made for Windows 3 or OS/2, which AXIOM can't run yet."); }
        if matches!(b.get(pe..pe + 2), Some(b"LE" | b"LX")) && pe != 0 { return no(Family::Dos, "32-bit DOS or OS/2 program", "It needs a DOS extender (protected mode), which AXIOM's DOS side doesn't have yet."); }
        return ok(Family::Dos, "DOS program");
    }
    match b.get(..4).map(|m| u32::from_be_bytes(m.try_into().unwrap())) {
        Some(0xCAFEBABE) if u32at(b, 4).swap_bytes() > 40 => return no(Family::Other, "Java class", "It needs Java, which isn't part of AXIOM yet."),
        Some(0xCFFAEDFE | 0xCEFAEDFE | 0xFEEDFACF | 0xFEEDFACE | 0xCAFEBABE) => return no(Family::Mac, "macOS program", "macOS programs are planned for a later version of AXIOM."),
        Some(0x0061736D) => return no(Family::Other, "WebAssembly program", "AXIOM doesn't have a WebAssembly translator yet."),
        Some(0xD0CF11E0) if ext == "msi" => return no(Family::Windows, "Windows installer package", "AXIOM can't open installer packages yet. If the program has a portable .exe version, try that."),
        Some(0xEDABEEDB) => return no(Family::Linux, "Linux installer package (.rpm)", "AXIOM can't open installer packages yet. The program inside may still work on its own."),
        _ => {}
    }
    if b.starts_with(b"PK\x03\x04") {
        if ext == "apk" || has(b"AndroidManifest.xml") { return no(Family::Android, "Android app", "Android apps are planned for a later version of AXIOM."); }
        if ext == "jar" { return no(Family::Other, "Java program", "It needs Java, which isn't part of AXIOM yet."); }
        return no(Family::Document, "Zip archive", "This is a bundle of files, not a program. The unzip command in the Terminal can open it.");
    }
    if ext == "dmg" { return no(Family::Mac, "macOS disk image", "macOS programs are planned for a later version of AXIOM."); }
    if b.starts_with(b"!<arch>\ndebian") { return no(Family::Linux, "Linux installer package (.deb)", "AXIOM can't open installer packages yet. The program inside may still work on its own."); }
    if b.starts_with(b"#!") {
        let line = b[2..].split(|c| *c == b'\n').next().unwrap_or(&[]);
        let line = String::from_utf8_lossy(line);
        let interp = line.split_whitespace().next().unwrap_or("");
        if fs::lookup(interp).is_err() { return no(Family::Script, "Script", &format!("It needs {interp}, which isn't on this AXIOM disk.")); }
        return ok(Family::Script, "Script");
    }
    if ext == "com" && !b.is_empty() && b.len() <= 0xFE00 { return ok(Family::Dos, "DOS program"); }
    if ext == "bat" || ext == "cmd" || ext == "ps1" { return no(Family::Windows, "Windows script", "AXIOM doesn't understand Windows script files yet."); }
    if ext == "sh" { return ok(Family::Script, "Script"); }
    no(Family::Document, "Document", "This file isn't a program.")
}

/// Where the first thread's stack begins; it ends where the kernel's half of memory starts.
pub const STACK: u64 = mem::USER_TOP - (8 << 20);

struct Seg { ty: u32, flags: u32, off: u64, va: u64, fsz: u64, msz: u64 }
struct Elf { kind: u32, entry: u64, phoff: u64, segs: Vec<Seg>, interp: Option<String> }
impl Elf {
    fn parse(b: &[u8]) -> Result<Elf, i32> {
        if !b.starts_with(b"\x7fELF\x02\x01") || u16at(b, 18) != 62 || u16at(b, 54) != 56 { return Err(8); }
        let (phoff, n) = (u64at(b, 32), u16at(b, 56) as usize);
        if n > 128 || phoff as usize > b.len() || phoff as usize + n * 56 > b.len() { return Err(8); }
        let mut e = Elf { kind: u16at(b, 16), entry: u64at(b, 24), phoff, segs: Vec::new(), interp: None };
        for i in 0..n {
            let p = phoff as usize + i * 56;
            let s = Seg { ty: u32at(b, p), flags: u32at(b, p + 4), off: u64at(b, p + 8), va: u64at(b, p + 16), fsz: u64at(b, p + 32), msz: u64at(b, p + 40) };
            if s.ty == 1 && (s.off.checked_add(s.fsz).is_none_or(|e| e > b.len() as u64) || s.fsz > s.msz || s.va.checked_add(s.msz).is_none_or(|e| e >= mem::USER_TOP) || s.va % 4096 != s.off % 4096) { return Err(8); }
            if s.ty == 3 {
                let raw = b.get(s.off as usize..(s.off.saturating_add(s.fsz)) as usize).ok_or(8)?;
                e.interp = Some(String::from_utf8_lossy(raw).trim_end_matches('\0').to_string());
            }
            e.segs.push(s);
        }
        Ok(e)
    }
    fn span(&self) -> (u64, u64) {
        let l = || self.segs.iter().filter(|s| s.ty == 1);
        (l().map(|s| mem::down(s.va)).min().unwrap_or(0), l().map(|s| mem::up(s.va + s.msz)).max().unwrap_or(0))
    }
    /// Is every part of the program, and its first instruction, in the room programs have once moved by `bias`?
    fn fits(&self, bias: u64) -> bool {
        let (lo, hi) = self.span();
        let (start, entry) = (lo.wrapping_add(bias), self.entry.wrapping_add(bias));
        // `hi - lo` can't wrap (parse checked both), so neither can the sum once `start` is in range.
        hi > lo && start >= 4096 && start < STACK && start + (hi - lo) < STACK - 0x2000 && entry < mem::USER_TOP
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
pub fn exec(path: &str, mut argv: Vec<Vec<u8>>, envp: Vec<Vec<u8>>, f: &mut Frame) -> Result<(), (i32, String)> {
    let t = task::cur();
    let cwd = t.proc.cwd.borrow().clone();
    let mut path = fs::normalize(&cwd, path);
    let oops = |n: i32| (n, format!("{}", crate::sys::explain(n)));
    let mut hops = 0;
    let (node, real, elf) = loop {
        let (node, real) = fs::resolve(&path, true).map_err(oops)?;
        if !node.is_file() { return Err((13, "That's a folder, not a program.".into())); }
        let about = node.with(|b| identify(&path, b));
        if let Some(p) = about.problem { return Err((8, p)); }
        hops += 1;
        if hops > 5 { return Err(oops(40)); }
        match about.family {
            Family::Linux => { let e = node.with(Elf::parse).map_err(oops)?; break (node, real, e); }
            Family::Windows | Family::Dos => {
                let run = if about.family == Family::Dos { "/axiom/dosrun" } else { "/axiom/winrun" };
                if argv.is_empty() { argv.push(Vec::new()); }
                argv[0] = path.clone().into_bytes();
                argv.insert(0, run.as_bytes().to_vec());
                path = run.into();
            }
            _ => {
                let line = node.with(|b| if b.starts_with(b"#!") { String::from_utf8_lossy(b[2..].split(|c| *c == b'\n').next().unwrap()).trim().to_string() } else { "/bin/sh".into() });
                let (interp, arg) = line.split_once(char::is_whitespace).unwrap_or((&line, ""));
                let mut v = vec![interp.as_bytes().to_vec()];
                if !arg.trim().is_empty() { v.push(arg.trim().as_bytes().to_vec()); }
                v.push(path.into_bytes());
                v.extend(argv.into_iter().skip(1));
                argv = v;
                path = fs::normalize(&cwd, interp);
            }
        }
    };
    let ld = match &elf.interp {
        Some(i) => { let n = fs::lookup(i).map_err(oops)?; let e = n.with(Elf::parse).map_err(oops)?; Some((n, e)) }
        None => None,
    };
    if argv.iter().chain(&envp).map(|a| a.len() + 9).sum::<usize>() > 2 << 20 { return Err(oops(7)); }
    let mut sp = Space::new().ok_or_else(|| oops(12))?;
    let bias = if elf.kind == 3 { 0x5555_5555_4000u64.wrapping_sub(elf.span().0) } else { 0 };
    if !elf.fits(bias) { return Err(oops(8)); }
    elf.map(&mut sp, &node, bias);
    sp.brk0 = elf.span().1.wrapping_add(bias) + 0x1000;
    sp.brk = sp.brk0;
    sp.add(STACK, mem::USER_TOP, R | W, Back::Anon);
    let (mut base, mut entry) = (0, elf.entry.wrapping_add(bias));
    if let Some((n, e)) = &ld {
        let (lo, hi) = e.span();
        let at = sp.gap(hi - lo).ok_or_else(|| oops(12))?;
        base = at.wrapping_sub(lo);
        if !e.fits(base) { return Err(oops(8)); }
        e.map(&mut sp, n, base);
        entry = e.entry.wrapping_add(base);
    }

    // ---- no way back from here ----
    for o in task::tasks().iter().filter(|o| alloc::rc::Rc::ptr_eq(&o.proc, &t.proc) && o.tid != t.tid) { o.killed.set(Some(0)); }
    t.unshare_files();
    let gone: Vec<_> = t.files().borrow_mut().iter_mut().filter_map(|s| s.take_if(|s| s.cloexec)).collect();
    crate::sys::shut(gone);
    for a in t.proc.actions.borrow_mut().iter_mut() { if a.handler != 1 { *a = Default::default(); } }
    *t.proc.exe.borrow_mut() = real;
    *t.proc.cmdline.borrow_mut() = argv.iter().flat_map(|a| a.iter().copied().chain([0])).collect();
    t.proc.parent_waits.set(false);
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
    let build = || -> Result<u64, i32> {
        let mut p = mem::USER_TOP - 16;
        let mut push = |b: &[u8]| { p -= b.len() as u64 + 1; let m = mem::user_mut(p, b.len() + 1)?; m[..b.len()].copy_from_slice(b); m[b.len()] = 0; Ok::<u64, i32>(p) };
        let execfn = push(path.as_bytes())?;
        let platform = push(b"x86_64")?;
        let mut seed = [0u8; 16];
        fs::random(&mut seed);
        let random = push(&seed)?;
        let av = argv.iter().map(|a| push(a)).collect::<Result<Vec<_>, _>>()?;
        let ev = envp.iter().map(|a| push(a)).collect::<Result<Vec<_>, _>>()?;
        let aux = [(3, phdr), (4, 56), (5, elf.segs.len() as u64), (6, 4096), (7, base), (8, 0), (9, elf.entry + bias), (11, 0), (12, 0), (13, 0), (14, 0),
            (15, platform), (16, 0x078B_FBFF), (17, 100), (23, 0), (25, random), (31, execfn), (0, 0)];
        let mut w = vec![argv.len() as u64];
        w.extend(av); w.push(0); w.extend(ev); w.push(0);
        for (k, v) in aux { w.push(k); w.push(v); }
        let sp = (p - w.len() as u64 * 8) & !15;
        let m = mem::user_mut(sp, w.len() * 8)?;
        for (c, v) in m.chunks_mut(8).zip(&w) { c.copy_from_slice(&v.to_le_bytes()); }
        Ok(sp)
    };
    match build() {
        Ok(sp) => *f = Frame { rip: entry, cs: UCS, rflags: 0x202, rsp: sp, ss: UDS, ..Default::default() },
        Err(_) => task::exit_all(9),
    }
    Ok(())
}
