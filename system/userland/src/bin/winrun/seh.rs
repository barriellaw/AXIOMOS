//! Windows exceptions: finds the handler for an error by walking the program's calls
//! backwards, using the tables every 64-bit Windows program carries, then resumes there.
use crate::{MODULES, api, base::*, die, kernel::RtlLookupFunctionEntry};
use std::cell::RefCell;

/// The processor's state in Windows' layout; fields are reached by offset.
#[repr(C, align(16))] #[derive(Clone, Copy)] pub struct Context([u8; 0x4D0]);
const RSP: usize = 0x98; const RIP: usize = 0xF8; const RAX: usize = 0x78;
impl Context {
    fn get(&self, o: usize) -> usize { unsafe { rd(self.0.as_ptr() as usize + o) } }
    fn set(&mut self, o: usize, v: usize) { unsafe { wr(self.0.as_mut_ptr() as usize + o, v) } }
    fn at(&self) -> usize { self.0.as_ptr() as usize }
}
fn reg(i: usize) -> usize { RAX + i * 8 }
/// One error on its way to a handler.
#[repr(C)] #[derive(Clone, Copy)] pub struct Record { code: u32, flags: u32, next: usize, at: usize, n: u32, _p: u32, info: [usize; 15] }
#[repr(C)] struct Dispatcher { pc: usize, base: usize, entry: usize, frame: usize, target: usize, context: usize, handler: usize, data: usize, history: usize, scope: u32, _p: u32 }

// Handlers run on top of our own calls, which have no tables. A bridge says where the
// program's calls continue below such a place on the stack.
thread_local! { static BRIDGES: RefCell<Vec<(usize, Context)>> = const { RefCell::new(Vec::new()) }; }
fn bridge(sp: usize, c: Context) { BRIDGES.with(|b| { let mut b = b.borrow_mut(); b.retain(|x| x.0 > sp); b.push((sp, c)); }) }
fn cross(sp: usize) -> Option<Context> { BRIDGES.with(|b| b.borrow().iter().filter(|x| x.0 >= sp).min_by_key(|x| x.0).map(|x| x.1)) }
/// Forgets places on the stack that are about to be left.
fn leave(sp: usize) { BRIDGES.with(|b| b.borrow_mut().retain(|x| x.0 > sp)) }
fn ours(pc: usize) -> bool { !MODULES.lock().unwrap().iter().any(|m| pc >= m.base && pc < m.base + m.size) }

/// Undoes one call: `c` becomes the caller's state. Returns the function's handler, if
/// it has one of the wanted kind, where that keeps its data, and the frame's address.
unsafe fn undo(kind: u8, base: usize, pc: usize, entry: usize, c: &mut Context) -> (usize, usize, usize) {
    unsafe {
        if entry == 0 { let sp = c.get(RSP); c.set(RIP, rd(sp)); c.set(RSP, sp + 8); return (0, 0, sp); }
        let (mut e, mut done) = (entry, pc - base - rd::<u32>(entry) as usize);
        let (mut frame, mut machine) = (None, false);
        let (flags, tail, prolog) = loop {
            let mut u = base + rd::<u32>(e + 8) as usize;
            if u & 1 != 0 { u = base + rd::<u32>(u & !1) as usize + 8; u = base + rd::<u32>(u) as usize; }
            let [b0, prolog, count, fp]: [u8; 4] = rd(u);
            let (fr, fo) = ((fp & 15) as usize, (fp >> 4) as usize * 16);
            let code = |i: usize| rd::<u16>(u + 4 + i * 2);
            // The frame register counts only once the function has set it.
            let set = fr != 0 && (done >= prolog as usize || { let mut i = 0; let mut r = false; while i < count as usize { let k = code(i); if k >> 8 & 15 == 3 { r = (k & 255) as usize <= done; } i += slots(k); } r });
            let here = if set { c.get(reg(fr)) - fo } else { c.get(RSP) };
            let frame = *frame.get_or_insert(here);
            let mut i = 0;
            while i < count as usize {
                let k = code(i);
                let (at, op, info) = ((k & 255) as usize, k >> 8 & 15, (k >> 12) as usize);
                if at <= done {
                    let sp = c.get(RSP);
                    let big = || code(i + 1) as usize | (code(i + 2) as usize) << 16;
                    match op {
                        0 => { c.set(reg(info), rd(sp)); c.set(RSP, sp + 8); }
                        1 => c.set(RSP, sp + if info == 0 { code(i + 1) as usize * 8 } else { big() }),
                        2 => c.set(RSP, sp + info * 8 + 8),
                        3 => c.set(RSP, c.get(reg(fr)) - fo),
                        4 => c.set(reg(info), rd(here + code(i + 1) as usize * 8)),
                        5 => c.set(reg(info), rd(here + big())),
                        8 | 9 => { let v: [usize; 2] = rd(here + if op == 8 { code(i + 1) as usize * 16 } else { big() }); c.set(0x1A0 + info * 16, v[0]); c.set(0x1A8 + info * 16, v[1]); }
                        10 => { let s = sp + info * 8; c.set(RIP, rd(s)); c.set(RSP, rd(s + 24)); machine = true; }
                        _ => {}
                    }
                }
                i += slots(k);
            }
            let tail = u + 4 + (count as usize + 1 & !1) * 2;
            if b0 >> 3 & 4 == 0 { let _ = frame; break (b0 >> 3, tail, prolog as usize); }
            e = tail;
            done = usize::MAX;
        };
        if !machine { let sp = c.get(RSP); c.set(RIP, rd(sp)); c.set(RSP, sp + 8); }
        let h = if flags & kind != 0 && done >= prolog { base + rd::<u32>(tail) as usize } else { 0 };
        (h, tail + 4, frame.unwrap_or(0))
    }
}
fn slots(k: u16) -> usize { match k >> 8 & 15 { 1 => if k >> 12 == 0 { 2 } else { 3 }, 4 | 6 | 8 => 2, 5 | 9 => 3, _ => 1 } }
type Handler = unsafe extern "win64" fn(*mut Record, usize, *mut Context, *mut Dispatcher) -> i32;

/// Offers an error to each caller in turn. Returns when one says "carry on".
unsafe fn dispatch(r: &mut Record, start: &mut Context) {
    unsafe {
        let here = 0usize;
        let mark = &here as *const _ as usize;
        if std::env::var_os("AXIOM_TRACE").is_some() { eprintln!("[raised {:#010x}]", r.code); }
        let mut c = *start;
        for _ in 0..100_000 {
            let pc = c.get(RIP);
            if ours(pc) { match cross(c.get(RSP)) { Some(n) if n.get(RSP) > c.get(RSP) => { c = n; continue; } _ => break } }
            let mut base = 0;
            let entry = RtlLookupFunctionEntry(pc, &mut base, 0);
            let (h, data, frame) = undo(1, base, pc, entry, &mut c);
            if h == 0 { continue; }
            let mut d = Dispatcher { pc, base, entry, frame, target: 0, context: c.at(), handler: h, data, history: 0, scope: 0, _p: 0 };
            bridge(mark, *start);
            let f: Handler = std::mem::transmute(h);
            if f(r, frame, start, &mut d) == 0 { if r.flags & 1 != 0 { break; } leave(start.get(RSP)); return; }
        }
        let f = crate::kernel::FILTER.load(std::sync::atomic::Ordering::SeqCst);
        if f > 1 { let f: extern "win64" fn(*const [usize; 2]) -> i32 = std::mem::transmute(f); if f(&[r as *const _ as usize, start.at()]) == -1 { return; } }
        crate::crt::flush_all();
        die(&format!("{} stopped because of an error it didn't handle ({}).", crate::kernel::module_path(0), match r.code { 0xE06D_7363 => "a C++ exception".into(), c => format!("Windows exception {c:#010x}") }))
    }
}
unsafe fn unwind(target: usize, ip: usize, r: *mut Record, value: usize, out: *mut Context, start: &Context) -> ! {
    unsafe {
        let here = 0usize;
        let mark = &here as *const _ as usize;
        let mut own = Record { code: 0xC000_0027, flags: 0, next: 0, at: start.get(RIP), n: 0, _p: 0, info: [0; 15] };
        let r = if r.is_null() { &mut own } else { &mut *r };
        r.flags |= if target == 0 { 6 } else { 2 };
        let mut c = *start;
        loop {
            let pc = c.get(RIP);
            if ours(pc) { match cross(c.get(RSP)) { Some(n) if n.get(RSP) > c.get(RSP) => { c = n; continue; } _ => die("The program lost track of its own calls while handling an error, so it was closed.") } }
            let mut base = 0;
            let entry = RtlLookupFunctionEntry(pc, &mut base, 0);
            let mut up = c;
            let (h, data, frame) = undo(2, base, pc, entry, &mut up);
            let last = frame == target && entry != 0;
            if h != 0 {
                if last { r.flags |= 0x20; }
                // The handler gets its own copy: it may adjust where things continue.
                if !out.is_null() { *out = c; }
                let mut d = Dispatcher { pc, base, entry, frame, target: ip, context: if out.is_null() { c.at() } else { out as usize }, handler: h, data, history: 0, scope: 0, _p: 0 };
                bridge(mark, c);
                let f: Handler = std::mem::transmute(h);
                f(r, frame, d.context as *mut Context, &mut d);
                r.flags &= !0x20;
            }
            if last { break; }
            c = up;
        }
        c.set(RAX, value);
        c.set(RIP, ip);
        if !out.is_null() { *out = c; }
        resume(&mut c, r)
    }
}
unsafe fn resume(c: &mut Context, r: *const Record) -> ! {
    unsafe {
        let here = 0usize;
        if !r.is_null() && (*r).code == 0x8000_0029 && (*r).n > 0 {
            // C++: the catch block runs first and says where to go on. The thrown object still
            // lives on the stack, so nothing is dropped until it's done.
            bridge(&here as *const _ as usize, *c);
            let f: extern "win64" fn(*const Record) -> usize = std::mem::transmute((*r).info[0]);
            let ip = f(r);
            c.set(RIP, ip);
        } else if !r.is_null() && (*r).code == 0x8000_0026 && (*r).n > 0 {
            let j: [usize; 11] = rd((*r).info[0]);
            for (i, o) in [(1, reg(3)), (2, RSP), (3, reg(5)), (4, reg(6)), (5, reg(7)), (6, reg(12)), (7, reg(13)), (8, reg(14)), (9, reg(15)), (10, RIP)] { c.set(o, j[i]); }
            std::ptr::copy_nonoverlapping(((*r).info[0] + 0x60) as *const u8, (c.at() + 0x1A0 + 6 * 16) as *mut u8, 160);
        }
        leave(c.get(RSP));
        load(c)
    }
}
#[unsafe(naked)]
unsafe extern "win64" fn load(c: *const Context) -> ! {
    core::arch::naked_asm!(
        "fxrstor [rcx+0x100]",
        // Put the last few values on the target stack, just below where it continues.
        "mov rdx, [rcx+0x98]", "mov rax, [rcx+0xF8]", "mov [rdx-8], rax", "mov rax, [rcx+0x80]", "mov [rdx-16], rax", "mov rax, [rcx+0x88]", "mov [rdx-24], rax",
        "mov rax, [rcx+0x78]", "mov rbx, [rcx+0x90]", "mov rbp, [rcx+0xA0]", "mov rsi, [rcx+0xA8]", "mov rdi, [rcx+0xB0]",
        "mov r8, [rcx+0xB8]", "mov r9, [rcx+0xC0]", "mov r10, [rcx+0xC8]", "mov r11, [rcx+0xD0]", "mov r12, [rcx+0xD8]", "mov r13, [rcx+0xE0]", "mov r14, [rcx+0xE8]", "mov r15, [rcx+0xF0]",
        "lea rsp, [rdx-24]", "pop rdx", "pop rcx", "ret")
}
/// A Windows function that needs to know its caller's exact state: it arrives as the
/// seventh value, after up to six of the function's own.
macro_rules! with_state {
    ($n:ident => $f:path) => {
        #[unsafe(naked)] #[allow(non_snake_case)] pub unsafe extern "win64" fn $n() {
            core::arch::naked_asm!("sub rsp, 0x548",
                "mov [rsp+0xD8], rax", "mov [rsp+0xE0], rcx", "mov [rsp+0xE8], rdx", "mov [rsp+0xF0], rbx", "mov [rsp+0x100], rbp", "mov [rsp+0x108], rsi", "mov [rsp+0x110], rdi",
                "mov [rsp+0x118], r8", "mov [rsp+0x120], r9", "mov [rsp+0x128], r10", "mov [rsp+0x130], r11", "mov [rsp+0x138], r12", "mov [rsp+0x140], r13", "mov [rsp+0x148], r14", "mov [rsp+0x150], r15",
                "lea rax, [rsp+0x550]", "mov [rsp+0xF8], rax", "mov rax, [rsp+0x548]", "mov [rsp+0x158], rax", "mov dword ptr [rsp+0x90], 0x10000B", "stmxcsr [rsp+0x94]", "fxsave [rsp+0x160]",
                "mov rax, [rsp+0x570]", "mov [rsp+0x20], rax", "mov rax, [rsp+0x578]", "mov [rsp+0x28], rax", "lea rax, [rsp+0x60]", "mov [rsp+0x30], rax",
                "call {f}", "add rsp, 0x548", "ret", f = sym $f)
        }
    };
}
unsafe extern "win64" fn raise(code: u32, flags: u32, n: u32, a: *const usize, _5: usize, _6: usize, c: &mut Context) {
    if code == 0x406D_1388 { return; } // only names a thread for debuggers
    unsafe {
        let mut r = Record { code, flags: flags & 1, next: 0, at: c.get(RIP), n: if a.is_null() { 0 } else { n.min(15) }, _p: 0, info: [0; 15] };
        for i in 0..r.n as usize { r.info[i] = *a.add(i); }
        dispatch(&mut r, c);
    }
}
unsafe extern "win64" fn raise_record(r: *mut Record, _2: usize, _3: usize, _4: usize, _5: usize, _6: usize, c: &mut Context) { unsafe { (*r).at = c.get(RIP); dispatch(&mut *r, c) } }
unsafe extern "win64" fn throw(o: usize, t: usize, _3: usize, _4: usize, _5: usize, _6: usize, c: &mut Context) {
    unsafe {
        let mut b = 0;
        crate::kernel::RtlPcToFileHeader(t, &mut b);
        let mut r = Record { code: 0xE06D_7363, flags: 1, next: 0, at: c.get(RIP), n: 4, _p: 0, info: [0; 15] };
        r.info[..4].copy_from_slice(&[0x1993_0520, o, t, b]);
        dispatch(&mut r, c)
    }
}
unsafe extern "win64" fn unwind_ex(target: usize, ip: usize, r: *mut Record, value: usize, out: *mut Context, _6: usize, c: &mut Context) { unsafe { unwind(target, ip, r, value, out, c) } }
unsafe extern "win64" fn unwind_4(target: usize, ip: usize, r: *mut Record, value: usize, _5: usize, _6: usize, c: &mut Context) { unsafe { unwind(target, ip, r, value, std::ptr::null_mut(), c) } }
unsafe extern "win64" fn capture(to: *mut Context, _2: usize, _3: usize, _4: usize, _5: usize, _6: usize, c: &mut Context) { unsafe { to.write_unaligned(*c) } }
/// The handler behind `__try`: runs filters and `__finally` blocks from the function's table.
unsafe extern "win64" fn c_handler(r: *mut Record, frame: usize, x: *mut Context, d: *mut Dispatcher, _5: usize, _6: usize, c: &mut Context) -> i32 {
    unsafe {
        let d = &mut *d;
        let at = d.pc - d.base;
        let n = rd::<u32>(d.data);
        for i in d.scope..n {
            let [begin, end, filter, to]: [u32; 4] = rd(d.data + 4 + i as usize * 16);
            if at < begin as usize || at >= end as usize { continue; }
            if (*r).flags & 6 == 0 {
                if to == 0 { continue; }
                let v = if filter == 1 { 1 } else { let f: extern "win64" fn(*const [usize; 2], usize) -> i32 = std::mem::transmute(d.base + filter as usize); f(&[r as usize, x as usize], frame) };
                if v < 0 { return 0; }
                if v > 0 { unwind(frame, d.base + to as usize, r, (*r).code as usize, d.context as *mut Context, c); }
            } else {
                let t = d.target.wrapping_sub(d.base);
                if (*r).flags & 0x20 != 0 && (t >= begin as usize && t < end as usize || t == to as usize && to != 0) { break; }
                if to == 0 { d.scope = i + 1; let f: extern "win64" fn(i32, usize) = std::mem::transmute(d.base + filter as usize); f(1, frame); }
            }
        }
        1
    }
}
with_state!(RaiseException => raise);
with_state!(RtlRaiseException => raise_record);
with_state!(_CxxThrowException => throw);
with_state!(RtlUnwindEx => unwind_ex);
with_state!(RtlUnwind => unwind_4);
with_state!(RtlCaptureContext => capture);
with_state!(__C_specific_handler => c_handler);

api! {
    RtlVirtualUnwind(kind: u32, base: usize, pc: usize, e: usize, c: *mut Context, data: *mut usize, frame: *mut usize, p: usize) -> usize { let mut x = c.read_unaligned(); let (h, d, f) = undo(kind as u8 & 3, base, pc, e, &mut x); c.write_unaligned(x); give(data, d); give(frame, f); h }
    RtlRestoreContext(c: *const Context, r: *const Record) { let mut x = c.read_unaligned(); resume(&mut x, r) }
}
fn more() -> Vec<(&'static str, usize)> {
    vec![("RaiseException", RaiseException as *const () as usize), ("RtlRaiseException", RtlRaiseException as *const () as usize), ("_CxxThrowException", _CxxThrowException as *const () as usize), ("RtlUnwindEx", RtlUnwindEx as *const () as usize), ("RtlUnwind", RtlUnwind as *const () as usize), ("RtlCaptureContext", RtlCaptureContext as *const () as usize), ("__C_specific_handler", __C_specific_handler as *const () as usize)]
}
