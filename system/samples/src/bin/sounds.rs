//! Plays sound in the ways Windows programs do, and says when each was done. For the tests: `sounds.exe WHAT`.
#![no_std]
#![no_main]
use core::{fmt::{self, Write}, ptr::null_mut, sync::atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst}};
type W = *const u16;
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetStdHandle(n: u32) -> usize;
    fn WriteFile(h: usize, p: *const u8, n: u32, done: *mut u32, o: usize) -> i32;
    fn ExitProcess(c: u32) -> !;
    fn ExitThread(c: u32) -> !;
    fn CreateThread(s: usize, stack: usize, f: unsafe extern "system" fn(usize) -> u32, a: usize, flags: u32, id: *mut u32) -> usize;
    fn GetCommandLineA() -> *const u8;
    fn GetLastError() -> u32;
    fn GetTickCount64() -> u64;
    fn GetCurrentThreadId() -> u32;
    fn Sleep(ms: u32);
    fn Beep(f: u32, ms: u32) -> i32;
    fn TlsAlloc() -> u32;
    fn TlsSetValue(i: u32, v: usize) -> i32;
    fn TlsGetValue(i: u32) -> usize;
    fn CreateEventA(s: usize, manual: i32, on: i32, name: usize) -> usize;
    fn WaitForSingleObject(h: usize, ms: u32) -> u32;
    fn CreateFileA(n: *const u8, a: u32, s: u32, x: usize, how: u32, f: u32, t: usize) -> usize;
    fn CloseHandle(h: usize) -> i32;
}
#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn MessageBeep(k: u32) -> i32;
    fn RegisterClassW(c: *const Class) -> u16;
    fn CreateWindowExW(x: u32, c: W, t: W, s: u32, a: i32, b: i32, w: i32, h: i32, p: usize, m: usize, i: usize, l: usize) -> usize;
    fn DefWindowProcW(h: usize, m: u32, w: usize, l: isize) -> isize;
    fn GetMessageW(m: *mut Msg, h: usize, a: u32, b: u32) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
}
#[link(name = "winmm", kind = "raw-dylib")]
unsafe extern "system" {
    fn PlaySoundA(n: *const u8, m: usize, f: u32) -> i32;
    fn PlaySoundW(n: W, m: usize, f: u32) -> i32;
    fn sndPlaySoundA(n: *const u8, f: u32) -> i32;
    fn waveOutGetNumDevs() -> u32;
    fn waveOutGetDevCapsA(d: usize, c: *mut u8, n: u32) -> u32;
    fn waveOutOpen(h: *mut usize, d: u32, f: *const Format, to: usize, own: usize, k: u32) -> u32;
    fn waveOutPrepareHeader(h: usize, p: *mut Header, n: u32) -> u32;
    fn waveOutUnprepareHeader(h: usize, p: *mut Header, n: u32) -> u32;
    fn waveOutWrite(h: usize, p: *mut Header, n: u32) -> u32;
    fn waveOutReset(h: usize) -> u32;
    fn waveOutPause(h: usize) -> u32;
    fn waveOutRestart(h: usize) -> u32;
    fn waveOutBreakLoop(h: usize) -> u32;
    fn waveOutClose(h: usize) -> u32;
    fn waveOutGetPosition(h: usize, t: *mut [u32; 3], n: u32) -> u32;
    fn waveOutSetVolume(h: usize, v: u32) -> u32;
    fn waveOutGetVolume(h: usize, v: *mut u32) -> u32;
    fn waveInGetNumDevs() -> u32;
    fn midiOutGetNumDevs() -> u32;
    fn joyGetNumDevs() -> u32;
}
#[repr(C)]
struct Format { tag: u16, ch: u16, rate: u32, a_second: u32, frame: u16, bits: u16, more: u16 }
#[repr(C)]
#[derive(Clone, Copy)]
struct Header { data: *mut u8, len: u32, recorded: u32, own: usize, flags: u32, rounds: u32, next: usize, kept: usize }
#[repr(C)]
struct Class { style: u32, run: unsafe extern "system" fn(usize, u32, usize, isize) -> isize, a: i32, b: i32, inst: usize, icon: usize, cursor: usize, back: usize, menu: usize, name: W }
#[repr(C)]
struct Msg { h: usize, m: u32, w: usize, l: isize, time: u32, x: i32, y: i32, z: u32 }
const N: u32 = size_of::<Header>() as u32;

struct Out;
impl Write for Out { fn write_str(&mut self, t: &str) -> fmt::Result { let mut n = 0; unsafe { WriteFile(GetStdHandle(-11i32 as u32), t.as_ptr(), t.len() as u32, &mut n, 0) }; Ok(()) } }
macro_rules! say { ($($a:tt)*) => { let _ = writeln!(Out, $($a)*); } }
fn now() -> u64 { unsafe { GetTickCount64() } }

const RATE: u32 = 22050;
/// Two seconds of tones; every part of the test makes its own in here.
static mut ROOM: [i16; RATE as usize * 4] = [0; RATE as usize * 4];
static mut FILE: [u8; 200_000] = [0; 200_000];
/// A triangle: no step between two samples is larger than `16000 * 4 * hz / RATE`, so a click between two headers shows.
fn fill(from: usize, n: usize, hz: u32) -> *mut u8 {
    unsafe {
        let room = &raw mut ROOM as *mut i16;
        for i in 0..n { let p = (i as u64 * hz as u64 * 65536 / RATE as u64) as u32 & 65535; let v = if p < 32768 { p as i32 } else { 65536 - p as i32 }; *room.add(from + i) = (v - 16384) as i16 / 2; }
        room.add(from) as *mut u8
    }
}
fn format(tag: u16, rate: u32, ch: u16, bits: u16) -> Format { let frame = ch * bits / 8; Format { tag, ch, rate, a_second: rate * frame as u32, frame, bits, more: 0 } }
fn header(data: *mut u8, frames: usize) -> Header { Header { data, len: frames as u32 * 2, recorded: 0, own: 7, flags: 0, rounds: 0, next: 0, kept: 0 } }
unsafe fn open(to: usize, own: usize, kind: u32) -> usize { let mut h = 0; let e = unsafe { waveOutOpen(&mut h, u32::MAX, &format(1, RATE, 1, 16), to, own, kind) }; if e != 0 { say!("open: {e}"); } h }
unsafe fn give(h: usize, p: &mut Header) { unsafe { let a = waveOutPrepareHeader(h, p, N); let b = waveOutWrite(h, p, N); if a | b != 0 { say!("write: {a} {b}"); } } }
unsafe fn flags(p: &Header) -> u32 { unsafe { (&raw const p.flags).read_volatile() } }
unsafe fn until_done(p: &Header) { unsafe { while flags(p) & 1 == 0 { Sleep(2); } } }
unsafe fn place(h: usize, kind: u32) -> [u32; 2] { let mut t = [kind, 0, 0]; let e = unsafe { waveOutGetPosition(h, &mut t, 12) }; if e != 0 { say!("position: {e}"); } [t[0], t[1]] }

static SLOT: AtomicU32 = AtomicU32::new(0);
static MAIN: AtomicU32 = AtomicU32::new(0);
static TOLD: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];
static WRONG: AtomicU32 = AtomicU32::new(0);
static AGAIN: AtomicUsize = AtomicUsize::new(0);
/// Counts what it's told. It uses a variable of its thread, and writes the next header from in here, as many programs do.
unsafe extern "system" fn told(h: usize, m: u32, own: usize, p: usize, _: usize) {
    unsafe {
        if own != 1234 { WRONG.fetch_or(1, SeqCst); }
        match m { 0x3BB => { TOLD[0].fetch_add(1, SeqCst); } 0x3BC => { TOLD[1].fetch_add(1, SeqCst); } 0x3BD => {
            let n = TlsGetValue(SLOT.load(SeqCst));
            if n != TOLD[2].load(SeqCst) as usize { WRONG.fetch_or(2, SeqCst); }
            TlsSetValue(SLOT.load(SeqCst), n + 1);
            if GetCurrentThreadId() == MAIN.load(SeqCst) { WRONG.fetch_or(4, SeqCst); }
            if flags(&*(p as *const Header)) & 0x11 != 1 { WRONG.fetch_or(8, SeqCst); }
            let next = AGAIN.swap(0, SeqCst);
            if next != 0 && waveOutWrite(h, next as *mut Header, N) != 0 { WRONG.fetch_or(16, SeqCst); }
            TOLD[2].fetch_add(1, SeqCst);
        } _ => { WRONG.fetch_or(32, SeqCst); } }
    }
}
static INSIDE: AtomicU32 = AtomicU32::new(0);
/// Takes its time, and says while it runs.
unsafe extern "system" fn slow(_: usize, m: u32, _: usize, _: usize, _: usize) { if m == 0x3BD { unsafe { INSIDE.store(1, SeqCst); Sleep(50); INSIDE.store(0, SeqCst); } } }
unsafe extern "system" fn window(h: usize, m: u32, w: usize, l: isize) -> isize { unsafe { DefWindowProcW(h, m, w, l) } }

/// Makes a WAV in `FILE` and gives back its length. `kind`: 0 plain, 1 with other pieces before the sound, one of them odd; 2 cut short; 3 a length of all ones; 4 packed; 5 without a format; 6 no channels.
unsafe fn wav(kind: u32, hz: u32, frames: usize) -> usize {
    unsafe {
        let at = &raw mut FILE as *mut u8;
        let mut n = 0;
        let mut put = |b: &[u8]| { for x in b { *at.add(n) = *x; n += 1; } };
        put(b"RIFF"); put(&(36 + frames as u32 * 2).to_le_bytes()); put(b"WAVE");
        if kind == 1 { put(b"LIST\x05\0\0\0abcde\0"); }
        if kind != 5 { put(b"fmt \x10\0\0\0"); put(&(if kind == 4 { 2u16 } else { 1 }).to_le_bytes()); put(&(if kind == 6 { 0u16 } else { 1 }).to_le_bytes()); put(&RATE.to_le_bytes()); put(&(RATE * 2).to_le_bytes()); put(b"\x02\0\x10\0"); }
        put(b"data"); put(&(if kind == 3 { u32::MAX } else { frames as u32 * 2 }).to_le_bytes());
        let have = if kind == 2 { frames / 2 } else { frames };
        put(core::slice::from_raw_parts(fill(0, have, hz), have * 2));
        n
    }
}
unsafe fn save(n: usize) { unsafe { let mut d = 0; let h = CreateFileA(c"C:\\tmp\\tune.wav".as_ptr() as *const u8, 0x4000_0000, 0, 0, 2, 0x80, 0); WriteFile(h, &raw const FILE as *const u8, n as u32, &mut d, 0); CloseHandle(h); } }

unsafe fn beeps() {
    unsafe {
        let t = now();
        let a = Beep(440, 300);
        let m = now();
        let b = Beep(880, 300);
        say!("beeps: {a} {b}, {} and {} ms", m - t, now() - m);
        say!("beep of 36: {} {}, of 32768: {} {}", Beep(36, 1), GetLastError(), Beep(32768, 1), GetLastError());
        let t = now();
        let all = (0..12).filter(|_| MessageBeep(0) == 1).count();
        say!("{all} short ones in {} ms", now() - t);
        Sleep(300);
        // More notes than a program may have voices.
        let t = now();
        for _ in 0..12 { Beep(1000, 25); }
        say!("a tune: {} ms", now() - t);
    }
}
unsafe fn plays() {
    unsafe {
        let file = &raw const FILE as *const u8;
        let time = |what: &str, f: &mut dyn FnMut() -> i32| { let t = now(); let r = f(); say!("{what}: {r}, {} ms", now() - t); };
        let n = wav(0, 300, 11025);
        save(n);
        time("a file", &mut || PlaySoundA(c"C:\\tmp\\TUNE.wav".as_ptr() as *const u8, 0, 0x20000));
        wav(1, 500, 11025);
        time("memory", &mut || PlaySoundA(file, 0, 4));
        let name: [u16; 5] = [b'T' as u16, b'U' as u16, b'N' as u16, b'E' as u16, 0];
        time("a resource", &mut || PlaySoundW(name.as_ptr(), 0, 0x40004));
        time("a resource by number", &mut || PlaySoundA(7 as *const u8, 0, 0x40004));
        time("no such resource", &mut || PlaySoundA(c"NONE".as_ptr() as *const u8, 0, 0x40004));
        for (k, w) in [(2, "cut short"), (3, "no length"), (4, "packed"), (5, "no format"), (6, "no channels")] { if k == 3 { save(wav(k, 700, 5512)); time(w, &mut || sndPlaySoundA(c"/tmp/tune.wav".as_ptr() as *const u8, 0)); } else { save(wav(k, 700, 5512)); time(w, &mut || PlaySoundA(c"/tmp/tune.wav".as_ptr() as *const u8, 0, 0)); } }
        time("one of Windows' own", &mut || PlaySoundA(c"SystemExit".as_ptr() as *const u8, 0, 0x10000));
        time("one by number", &mut || PlaySoundA(0x4453 as *const u8, 0, 0x110000));
        time("not there", &mut || PlaySoundA(c"C:\\nothing.wav".as_ptr() as *const u8, 0, 0x20000));
        time("not there, and quiet", &mut || PlaySoundA(c"C:\\nothing.wav".as_ptr() as *const u8, 0, 0x20002));
        wav(0, 900, 2205);
        time("round and round", &mut || PlaySoundA(file, 0, 4 | 1 | 8));
        // It was copied: what the program does with its memory now doesn't matter.
        for i in 44..FILE_LEN { *(&raw mut FILE as *mut u8).add(i) = 0; }
        time("while that plays", &mut || PlaySoundA(file, 0, 4 | 1 | 0x10));
        Sleep(700);
        time("ended", &mut || PlaySoundA(core::ptr::null(), 0, 0));
        Sleep(100);
        time("free again", &mut || { wav(0, 900, 220); PlaySoundA(file, 0, 4 | 0x10) });
    }
}
const FILE_LEN: usize = 200_000;
unsafe fn waves() {
    unsafe {
        MAIN.store(GetCurrentThreadId(), SeqCst);
        SLOT.store(TlsAlloc(), SeqCst);
        let mut caps = [0u8; 52];
        say!("devices: {}, {} {}, others {} {} {}", waveOutGetNumDevs(), waveOutGetDevCapsA(0, caps.as_mut_ptr(), 52), waveOutGetDevCapsA(3, caps.as_mut_ptr(), 52), waveInGetNumDevs(), midiOutGetNumDevs(), joyGetNumDevs());
        let ask = |tag, rate, ch, bits, dev| waveOutOpen(null_mut(), dev, &format(tag, rate, ch, bits), 0, 0, 1);
        say!("asked: {} {} {} {} {} {}", ask(1, 44100, 2, 16, 0), ask(1, 8000, 1, 8, 0), ask(1, 44100, 2, 24, 0), ask(3, 44100, 2, 32, 0), ask(1, 44100, 3, 16, 0), ask(1, 44100, 2, 16, 5));
        // A second, in headers of odd lengths that go on where the last one ended.
        let h = open(told as *const () as usize, 1234, 0x30000);
        let whole = fill(0, 22050, 441) as *mut i16;
        let (mut p, mut at, t) = ([header(null_mut(), 0); 7], 0, now());
        for (i, n) in [3001, 777, 5000, 1, 4271, 6000, 3000].into_iter().enumerate() { p[i] = header(whole.add(at) as *mut u8, n); at += n; if i < 6 { give(h, &mut p[i]); } else { waveOutPrepareHeader(h, &mut p[i], N); AGAIN.store(&raw mut p[i] as usize, SeqCst); } }
        say!("waiting: {:#x}, closed while playing: {}, taken back: {}", flags(&p[0]) & 0x13, waveOutClose(h), waveOutUnprepareHeader(h, &mut p[5], N));
        Sleep(500);
        let half = [place(h, 1), place(h, 2), place(h, 4), place(h, 8)];
        say!("in the middle: {half:?}");
        until_done(&p[6]);
        let took = now() - t;
        while TOLD[2].load(SeqCst) < 7 { Sleep(1); }
        say!("all done after {took} ms, at {:?}", place(h, 2));
        say!("not prepared: {}", { let mut q = header(whole as *mut u8, 10); waveOutWrite(h, &mut q, N) });
        let back = p.iter_mut().map(|p| waveOutUnprepareHeader(h, p, N)).filter(|e| *e == 0).count();
        say!("closed: {} {}, no more: {}, taken back: {back}", waveOutClose(h), TOLD.iter().fold(0, |a, n| a * 10 + n.load(SeqCst)), waveOutReset(h));
        say!("wrong: {}", WRONG.load(SeqCst));
    }
}
unsafe fn stops() {
    unsafe {
        // Ended with three headers waiting.
        let e = CreateEventA(0, 0, 0, 0);
        let h = open(e, 0, 0x50000);
        say!("opened: {}", WaitForSingleObject(e, 0));
        let whole = fill(0, 22050, 441) as *mut i16;
        let mut p = [header(whole as *mut u8, 7350), header(whole.add(7350) as *mut u8, 7350), header(whole.add(14700) as *mut u8, 7350)];
        for x in &mut p { give(h, x); }
        Sleep(200);
        let t = now();
        say!("reset: {}, {} done, at {:?}, {} ms, told {}", waveOutReset(h), p.iter().filter(|x| flags(x) & 0x11 == 1).count(), place(h, 2), now() - t, WaitForSingleObject(e, 0));
        // Held for a while, then on. Nothing is lost or heard twice.
        let t = now();
        give(h, &mut p[0]);
        give(h, &mut p[1]);
        Sleep(250);
        let a = waveOutPause(h);
        Sleep(100);
        let was = place(h, 2)[1];
        Sleep(200);
        say!("held: {a}, moved by {}, done {}", place(h, 2)[1] - was, flags(&p[0]) & 1);
        waveOutRestart(h);
        until_done(&p[1]);
        say!("on again: {} ms, at {}", now() - t, place(h, 2)[1]);
        while WaitForSingleObject(e, 0) == 0 {}
        // Rounds.
        let t = now();
        p[2] = header(whole as *mut u8, 2205);
        (p[2].flags, p[2].rounds) = (12, 5);
        give(h, &mut p[2]);
        say!("told: {}", WaitForSingleObject(e, 2000));
        until_done(&p[2]);
        say!("five rounds: {} ms", now() - t);
        let t = now();
        p[2].flags &= !1;
        p[2].rounds = u32::MAX;
        waveOutWrite(h, &mut p[2], N);
        Sleep(200);
        waveOutBreakLoop(h);
        until_done(&p[2]);
        say!("broken off: {} ms", now() - t);
        say!("closed: {}", waveOutClose(h));
    }
}
/// A second of sound with 23 ms in each of `K` parts and no more, each part filled again when it is done, as games do.
unsafe fn round<const K: usize>() {
    unsafe {
        let h = open(0, 0, 0);
        let whole = fill(0, 512 * 42, 441) as *mut i16;
        let (mut p, t) = ([header(null_mut(), 0); K], now());
        for i in 0..42 { let q = &mut p[i % K]; if i >= K { until_done(q); } *q = header(whole.add(i * 512) as *mut u8, 512); give(h, q); }
        for q in &p { until_done(q); }
        say!("round of {K}: {} ms, at {}, closed {}", now() - t, place(h, 2)[1], waveOutClose(h));
    }
}
/// What the program's function uses is gone after the device was closed, so it may not run any more.
unsafe fn slowly() {
    unsafe {
        let late = (0..6).filter(|i| {
            let h = open(slow as *const () as usize, 0, 0x30000);
            let mut p = header(fill(0, 220, 441), 220);
            give(h, &mut p);
            until_done(&p);
            let e = if i % 2 == 0 { waveOutReset(h) } else { 0 } | waveOutClose(h);
            e != 0 || INSIDE.load(SeqCst) != 0
        }).count();
        say!("still running after closing: {late}");
    }
}
/// A short sound beside music doesn't end it, and one right before the end of the program is heard.
unsafe fn chime() {
    unsafe {
        let n = wav(0, 300, 11025);
        let _ = n;
        PlaySoundA(&raw const FILE as *const u8, 0, 4 | 1 | 8);
        Sleep(100);
        MessageBeep(0);
        Sleep(200);
        say!("music still plays: {}", PlaySoundA(&raw const FILE as *const u8, 0, 4 | 1 | 0x10) == 0);
        PlaySoundA(core::ptr::null(), 0, 0);
        Sleep(200);
        MessageBeep(0);
    }
}
/// Left loud and right silent, and the other way round.
unsafe fn sides() {
    unsafe {
        let mut h = 0;
        waveOutOpen(&mut h, 0, &format(1, RATE, 2, 16), 0, 0, 0);
        let one = fill(0, 11025, 441) as *mut i16;
        for i in (0..11025).rev() { let v = *one.add(i); *one.add(i * 2) = v; *one.add(i * 2 + 1) = v; }
        let mut p = header(one as *mut u8, 22050);
        let mut v = 0;
        for want in [0x0000_FFFF, 0x4000_0000u32] { waveOutSetVolume(h, want); waveOutGetVolume(h, &mut v); p.flags = 0; give(h, &mut p); until_done(&p); say!("volume {v:#010x}"); }
        say!("closed: {}", waveOutClose(h));
    }
}
unsafe fn windows() {
    unsafe {
        let name: [u16; 2] = [b's' as u16, 0];
        RegisterClassW(&Class { style: 0, run: window, a: 0, b: 0, inst: 0, icon: 0, cursor: 0, back: 0, menu: 0, name: name.as_ptr() });
        let w = CreateWindowExW(0, name.as_ptr(), name.as_ptr(), 0x10CF_0000, 50, 50, 200, 100, 0, 0, 0, 0);
        let h = open(w, 0, 0x10000);
        let mut p = header(fill(0, 4410, 441), 4410);
        give(h, &mut p);
        let (mut m, t) = (Msg { h: 0, m: 0, w: 0, l: 0, time: 0, x: 0, y: 0, z: 0 }, now());
        while GetMessageW(&mut m, 0, 0, 0) > 0 { DispatchMessageW(&m); if m.m == 0x3BB { say!("a window: open"); } if m.m == 0x3BD { say!("a window: done after {} ms, {}", now() - t, m.w == h && m.l == &raw const p as isize && m.h == w); break; } }
        waveOutClose(h);
    }
}
unsafe fn many() {
    unsafe {
        let mut h = [0usize; 12];
        let got = h.iter_mut().map(|h| waveOutOpen(h, 0, &format(1, RATE, 1, 16), 0, 0, 0)).fold([0; 2], |mut a, e| { if e == 0 { a[0] += 1; } else if e == 4 { a[1] += 1; } a });
        say!("devices at once: {got:?}");
        for x in h.iter().take(got[0]) { waveOutClose(*x); }
        Sleep(100);
        say!("and again: {}", (0..30).filter(|_| { let mut h = 0; waveOutOpen(&mut h, 0, &format(1, RATE, 1, 16), 0, 0, 0) == 0 && waveOutClose(h) == 0 }).count());
    }
}
unsafe extern "system" fn other(_: usize) -> u32 { unsafe { Sleep(400); say!("the other one is done"); 3 } }
/// A sound that never ends or a device that stays open, a second thread, and the first one leaves.
unsafe fn leaves(device: bool) -> ! {
    unsafe {
        if device { open(0, 0, 0); } else {
            wav(0, 441, 4410);
            PlaySoundA(&raw const FILE as *const u8, 0, 4 | 1 | 8);
        }
        CreateThread(0, 0, other, 0, 0, null_mut());
        say!("the first thread ends");
        ExitThread(7)
    }
}
unsafe fn second() {
    unsafe {
        let h = open(0, 0, 0);
        let whole = fill(0, 22050, 441) as *mut i16;
        let (mut p, t) = ([header(null_mut(), 0); 20], now());
        for i in 0..20 { p[i] = header(whole.add(i * 1102) as *mut u8, 1102); give(h, &mut p[i]); }
        until_done(&p[19]);
        say!("a second took {} ms", now() - t);
    }
}

#[unsafe(no_mangle)]
extern "system" fn start() -> ! {
    unsafe {
        let (mut p, mut last) = (GetCommandLineA(), 0u8);
        while *p != 0 { if *p == b' ' { last = *p.add(1); } p = p.add(1); }
        match last { b'b' => beeps(), b'p' => plays(), b'w' => waves(), b's' => stops(), b'v' => sides(), b'g' => windows(), b'm' => many(), b'r' => round::<3>(), b'd' => round::<2>(), b'c' => slowly(), b'n' => chime(), b'l' => leaves(false), b'o' => leaves(true), _ => second() }
        ExitProcess(0)
    }
}
/// The linker asks for this name as soon as `core` could print a number with a point in it.
#[unsafe(no_mangle)]
static _fltused: i32 = 0;
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { unsafe { ExitProcess(99) } }
