//! Windows' sounds, from Microsoft's reference for `Beep`, `PlaySound` and the waveform functions, on top of `/dev/dsp`.
//! That device takes half a second ahead. Here only a little is written ahead, so that "done" can mean that it was heard, or will be within 60 ms.
use crate::{api, base::*, gui::{self, res}, kernel};
use std::{collections::{HashMap, VecDeque}, fs::File, io::{self, Read, Write}, os::fd::AsRawFd, sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::SeqCst}}, thread::JoinHandle, time::{Duration, Instant}};
use userland::syscall;

type H = usize;
/// How much may be written and not heard yet, how much is written at once, and how long to wait before looking again: in milliseconds.
const AHEAD: usize = 200;
const ONCE: usize = 20;
const LOOK: Duration = Duration::from_millis(5);
/// So much of a sound can be with the card already.
const CARD: usize = 60;
const LARGEST: u64 = 64 << 20;
/// Answers of the waveform functions.
const TAKEN: u32 = 4; const NO_DEVICE: u32 = 5; const UNSUPPORTED: u32 = 8; const BAD_ARGUMENT: u32 = 11; const BAD_FORMAT: u32 = 32; const PLAYING: u32 = 33; const UNPREPARED: u32 = 34;

// ---- what can be played ----
#[derive(Clone, Copy, PartialEq)]
struct Format { rate: usize, ch: usize, bits: usize }
impl Format {
    /// From the bytes that Windows uses in memory and in files alike. The second kind says in 16 more bytes what it is.
    fn of(b: &[u8]) -> Option<Format> {
        let two = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]) as usize;
        if b.len() < 16 { return None; }
        let plain = two(0) == 1 || two(0) == 0xFFFE && b.len() >= 40 && b[24..40] == [1, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71];
        let f = Format { rate: two(4) | two(6) << 16, ch: two(2), bits: two(14) };
        (plain && matches!(f.ch, 1 | 2) && matches!(f.bits, 8 | 16) && (4000..=192_000).contains(&f.rate)).then_some(f)
    }
    unsafe fn at(p: usize) -> Option<Format> { unsafe { let n = if rd::<u16>(p) == 0xFFFE && rd::<u16>(p + 16) >= 22 { 40 } else { 16 }; Format::of(std::slice::from_raw_parts(p as *const u8, n)) } }
    fn frame(&self) -> usize { self.ch * self.bits / 8 }
    fn bytes(&self, ms: usize) -> usize { self.rate * ms / 1000 * self.frame() }
}

/// One voice of AXIOM's.
struct Voice { file: File, f: Format }
impl Voice {
    fn new(f: Format) -> io::Result<Voice> {
        let v = Voice { file: std::fs::OpenOptions::new().write(true).open("/dev/dsp")?, f };
        for (ask, n) in [(0xC0045005, f.bits), (0xC0045006, f.ch), (0xC0045002, f.rate)] { if v.ask(ask, n as i32) != Some(n as i32) { return Err(io::Error::from_raw_os_error(22)); } }
        Ok(v)
    }
    fn ask(&self, what: u64, mut n: i32) -> Option<i32> { (syscall(16, [self.file.as_raw_fd() as u64, what, &raw mut n as u64, 0, 0, 0]) >= 0).then_some(n) }
    /// Bytes that were written and not heard yet.
    fn unheard(&self) -> usize { self.ask(0x80045017, 0).unwrap_or(0).max(0) as usize }
    fn drop_all(&self) { self.ask(0x5000, 0); }
    fn hungry(&self) -> bool { self.unheard() < self.f.bytes(AHEAD) }
}

// ---- PlaySound: one sound at a time ----
struct Sound { f: Format, data: Vec<u8> }
struct Playing { stop: Arc<AtomicBool>, ended: Arc<(Mutex<bool>, Condvar)>, thread: JoinHandle<()> }
static PLAYER: Mutex<Option<Playing>> = Mutex::new(None);

/// A square wave, as the speaker of a PC makes it, at a quarter of full volume.
fn square(hz: u32, from: usize, n: usize) -> Vec<u8> { (from..from + n).flat_map(|i| (if hz > 20_000 { 0i16 } else if i as u64 * hz as u64 * 2 / 48_000 % 2 == 0 { 8192 } else { -8192 }).to_le_bytes()).collect() }
const SQUARE: Format = Format { rate: 48_000, ch: 1, bits: 16 };
fn tone() -> Sound { Sound { f: SQUARE, data: square(880, 0, 5760) } }

/// The sound in a WAV file. No length in it is believed further than the bytes that are there.
fn wav(b: &[u8]) -> Option<Sound> {
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" { return None; }
    let (mut rest, mut f) = (&b[12..], None);
    while rest.len() >= 8 {
        let n = u32::from_le_bytes(rest[4..8].try_into().unwrap()) as usize;
        let piece = &rest[8..8 + n.min(rest.len() - 8)];
        match &rest[..4] {
            b"fmt " => f = Some(Format::of(piece)?),
            b"data" => { let f = f?; return Some(Sound { f, data: piece[..piece.len() / f.frame() * f.frame()].to_vec() }); }
            _ => {}
        }
        rest = rest.get(8 + n + (n & 1)..)?;
    }
    None
}
fn end(p: &mut Option<Playing>) { if let Some(p) = p.take() { p.stop.store(true, SeqCst); p.thread.thread().unpark(); let _ = p.thread.join(); } }
fn start(s: Sound, wait: bool, again: bool, polite: bool) -> i32 {
    let mut p = PLAYER.lock().unwrap();
    if polite && p.as_ref().is_some_and(|p| !*p.ended.0.lock().unwrap()) { return 0; }
    end(&mut p);
    let (stop, ended) = (Arc::new(AtomicBool::new(false)), Arc::new((Mutex::new(false), Condvar::new())));
    let mine = (stop.clone(), ended.clone());
    // No code of the program runs on this thread, so it needs none of what Windows' threads have.
    let Ok(thread) = std::thread::Builder::new().spawn(move || { play(&s, again, &mine.0); *mine.1.0.lock().unwrap() = true; mine.1.1.notify_all(); }) else { return 0 };
    *p = Some(Playing { stop, ended: ended.clone(), thread });
    drop(p);
    if wait { let mut e = ended.0.lock().unwrap(); while !*e { e = ended.1.wait(e).unwrap(); } }
    1
}
fn play(s: &Sound, again: bool, stop: &AtomicBool) {
    let stopped = || stop.load(SeqCst);
    let Ok(mut v) = Voice::new(s.f) else {
        // Nobody hears it, but it takes as long.
        let until = Instant::now() + Duration::from_millis((s.data.len() / s.f.frame() * 1000 / s.f.rate) as u64);
        while !stopped() && (again || Instant::now() < until) { std::thread::park_timeout(LOOK); }
        return;
    };
    let mut at = 0;
    while !stopped() {
        if at == s.data.len() { if again && at > 0 { at = 0; } else if v.unheard() == 0 { return; } }
        if at < s.data.len() && v.hungry() { let n = s.f.bytes(ONCE).min(s.data.len() - at); if v.file.write_all(&s.data[at..at + n]).is_err() { return; } at += n; } else { std::thread::park_timeout(LOOK); }
    }
    v.drop_all();
}
/// `name` can be the address of a text, of a sound, or a number: the flags say which. `path` makes a file's name of a text.
unsafe fn play_sound(name: usize, flags: u32, path: impl Fn(usize) -> io::Result<String>, resource: impl Fn(usize) -> Option<(usize, usize)>) -> i32 {
    if name == 0 || flags & 0x40 != 0 { end(&mut PLAYER.lock().unwrap()); return 1; }
    let known = flags & 0x10000 != 0;
    let s = unsafe {
        if flags & 0x40004 == 0x40004 { resource(name).and_then(|(p, n)| wav(std::slice::from_raw_parts(p as *const u8, n))) }
        else if flags & 4 != 0 { if name < 65536 || rd::<[u8; 4]>(name) != *b"RIFF" { None } else { wav(std::slice::from_raw_parts(name as *const u8, (rd::<u32>(name + 4) as u64 + 8).min(LARGEST) as usize)) } }
        else {
            let file = if known || name < 65536 { None } else { path(name).ok().filter(|p| std::fs::metadata(p).is_ok_and(|m| m.is_file())) };
            match file {
                Some(p) => { let mut b = Vec::new(); if File::open(p).and_then(|f| f.take(LARGEST + 1).read_to_end(&mut b)).is_err() || b.len() as u64 > LARGEST { None } else { wav(&b) } }
                None if flags & 2 != 0 => None,
                None => Some(tone()),
            }
        }
    };
    let Some(s) = s else { return 0 };
    start(s, flags & 1 == 0, flags & 9 == 9, flags & 0x10 != 0)
}

// ---- MessageBeep ----
/// A voice of its own, so that it doesn't end a program's music. All of it is written at once: it is heard also when the program ends right after.
static CHIME: Mutex<Option<Voice>> = Mutex::new(None);
fn chime() {
    let mut c = CHIME.lock().unwrap();
    if c.is_none() { *c = Voice::new(SQUARE).ok(); }
    if let Some(v) = &*c { if v.unheard() > 0 { v.drop_all(); } let _ = (&v.file).write_all(&tone().data); }
}

// ---- Beep ----
/// Kept from one `Beep` to the next: a tune is many of them.
static BEEPER: Mutex<Option<Voice>> = Mutex::new(None);
fn beep(hz: u32, ms: u32) {
    let until = Instant::now() + Duration::from_millis(ms as u64);
    let kept = BEEPER.lock().unwrap().take();
    if let Some(mut v) = kept.or_else(|| Voice::new(SQUARE).ok()) {
        let (mut at, all) = (0, ms as usize * 48);
        // A tune is many short ones, each written when the one before is over. With a little silence before the first, the next may come so much late.
        if v.unheard() == 0 { let _ = v.file.write_all(&vec![0; SQUARE.bytes(CARD)]); }
        while at < all { if v.hungry() { let n = (all - at).min(ONCE * 48); if v.file.write_all(&square(hz, at, n)).is_err() { break; } at += n; } else { std::thread::sleep(LOOK); } }
        BEEPER.lock().unwrap().get_or_insert(v);
    }
    std::thread::sleep(until.saturating_duration_since(Instant::now()));
}

// ---- devices that take a sound in pieces ----
/// A piece the program gave: where its header and its sound are, how long that is in all rounds, and how much of it was written.
struct Piece { header: usize, data: usize, len: usize, all: u64, at: u64 }
#[derive(Default)]
struct State { waiting: VecDeque<Piece>, held: bool, closed: bool, written: u64, /** The thread that is just telling the program that a header is done. */ telling: u32 }
struct Wave { id: H, voice: Voice, s: Mutex<State>, news: Condvar, volume: AtomicU32, to: usize, own: usize, kind: u32 }
static WAVES: LazyLock<Mutex<HashMap<H, Arc<Wave>>>> = LazyLock::new(Default::default);
static NEXT: AtomicUsize = AtomicUsize::new(0x5A00_0000);
static VOLUME: AtomicU32 = AtomicU32::new(u32::MAX);
/// Devices that tell a window. `GetMessage` looks more often while there are any.
static TELLING: AtomicUsize = AtomicUsize::new(0);
pub fn telling() -> bool { TELLING.load(SeqCst) > 0 }

impl Wave {
    /// Tells the program in the way it asked for. No lock may be held: its function may call anything here.
    fn tell(&self, m: u32, header: usize) {
        match self.kind {
            0x10000 => unsafe { gui::PostMessageW(self.to, m, self.id, header as isize); },
            0x30000 => { let f: extern "win64" fn(H, u32, usize, usize, usize) = unsafe { std::mem::transmute(self.to) }; f(self.id, m, self.own, header, 0) }
            0x50000 => unsafe { kernel::SetEvent(self.to); },
            _ => {}
        }
    }
    /// Waits until the program's own function has come back: afterwards it frees what that uses. Not when it is that function which asks, and not for ever, because it may wait for whoever asks.
    fn settled(&self) -> MutexGuard<'_, State> {
        let (me, s) = (unsafe { kernel::GetCurrentThreadId() }, self.s.lock().unwrap());
        self.news.wait_timeout_while(s, Duration::from_secs(2), |s| s.telling != 0 && s.telling != me).unwrap().0
    }
    fn heard(&self, s: &State) -> u64 { s.written.saturating_sub(self.voice.unheard() as u64) }
    /// The next bytes to write, louder or quieter as the program wants it.
    fn next(&self, s: &mut State) -> Option<Vec<u8>> {
        let f = self.voice.f;
        let p = s.waiting.iter_mut().find(|p| p.at < p.all)?;
        let from = (p.at % p.len as u64) as usize;
        let n = f.bytes(ONCE).min(p.len - from);
        let mut b = unsafe { std::slice::from_raw_parts((p.data + from) as *const u8, n) }.to_vec();
        p.at += n as u64;
        s.written += n as u64;
        let v = self.volume.load(SeqCst);
        let loud = [(v & 0xFFFF) as i32, if f.ch == 2 { v >> 16 } else { v & 0xFFFF } as i32];
        if loud != [0xFFFF; 2] {
            let scaled = |x: i32, i: usize| (x as i64 * loud[i % f.ch] as i64 / 0xFFFF) as i32;
            if f.bits == 8 { for (i, x) in b.iter_mut().enumerate() { *x = (scaled(*x as i32 - 128, i) + 128) as u8; } }
            else { for (i, x) in b.chunks_exact_mut(2).enumerate() { let y = scaled(i16::from_le_bytes([x[0], x[1]]) as i32, i) as i16; x.copy_from_slice(&y.to_le_bytes()); } }
        }
        Some(b)
    }
}
/// A header that is done. From now on it's the program's again, which may free it.
fn done(p: &Piece) -> usize { unsafe { wr(p.header + 24, rd::<u32>(p.header + 24) & !16 | 1); } p.header }

/// The thread of a device.
extern "win64" fn run(w: usize) -> u32 {
    let w = unsafe { Arc::from_raw(w as *const Wave) };
    let mut s = w.s.lock().unwrap();
    while !s.closed {
        // Where the first one ends, counted like `written`: what of the waiting ones was written lies behind what is done.
        let heard = w.heard(&s);
        let before = s.written - s.waiting.iter().map(|p| p.at).sum::<u64>();
        // The last one is done when it was heard. One with another behind it is done as soon as the card can have it: a program that has only
        // 70 ms in all and fills each one again when it is done would come too late every time.
        let taken = heard + if s.waiting.len() > 1 { w.voice.f.bytes(CARD) as u64 } else { 0 };
        if s.waiting.front().is_some_and(|p| p.at == p.all && before + p.all <= taken) {
            let h = done(&s.waiting.pop_front().unwrap());
            s.telling = unsafe { kernel::GetCurrentThreadId() };
            drop(s);
            w.tell(0x3BD, h);
            s = w.s.lock().unwrap();
            s.telling = 0;
            w.news.notify_all();
            continue;
        }
        if !s.held && w.voice.hungry() && let Some(b) = w.next(&mut s) { let _ = (&w.voice.file).write_all(&b); continue; }
        s = if s.waiting.is_empty() || s.held && s.waiting.iter().all(|p| p.at == 0) { w.news.wait(s).unwrap() } else { w.news.wait_timeout(s, LOOK).unwrap().0 };
    }
    0
}
fn wave(h: H) -> Option<Arc<Wave>> { WAVES.lock().unwrap().get(&h).cloned() }
fn with(h: H, f: impl FnOnce(&Wave) -> u32) -> u32 { wave(h).map_or(NO_DEVICE, |w| f(&w)) }
/// Copies as much of an answer as the program has room for.
unsafe fn copy(b: &[u8], to: usize, room: usize) -> u32 { if to == 0 { return BAD_ARGUMENT; } unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), to as *mut u8, room.min(b.len())) }; 0 }
/// What the one device can do: two channels, 11025 to 44100 Hz in every form, its place to the sample, and a volume for each side.
fn abilities(name: Vec<u8>) -> Vec<u8> { [&[1u8, 0, 1, 0, 0, 1, 0, 0][..], &name, &0xFFFu32.to_le_bytes(), &[2, 0, 0, 0], &0x2Cu32.to_le_bytes()].concat() }
fn meaning(e: u32) -> &'static str {
    match e { 0 => "There is no error.", 2 => "There is no such device.", TAKEN => "The device is being used already.", NO_DEVICE => "There is no such open device.", UNSUPPORTED => "AXIOM doesn't have this function.", BAD_ARGUMENT => "The program asked for something that makes no sense.",
        BAD_FORMAT => "This kind of sound can't be played.", PLAYING => "The sound is still being played.", UNPREPARED => "The sound wasn't prepared.", 306 => "AXIOM doesn't have this kind of device.", _ => "Something went wrong with the sound." }
}
const DEVICE: &str = "AXIOM";

api! {
    Beep(hz: u32, ms: u32) -> i32 { if !(37..=32767).contains(&hz) { set_error(87); return 0; } beep(hz, ms); 1 }
    MessageBeep(k: u32) -> i32 { chime(); 1 }
    PlaySoundW(n: usize, m: H, f: u32) -> i32 { play_sound(n, f, |n| wpath(n as W), |n| res::sound(m, n)) }
    PlaySoundA(n: usize, m: H, f: u32) -> i32 { play_sound(n, f, |n| apath(n as A), |n| { let (n, _text) = res::widened(n); res::sound(m, n) }) }
    // The older one: it knows neither resources nor Windows' own sounds.
    sndPlaySoundW(n: usize, f: u32) -> i32 { PlaySoundW(n, 0, f & 0x1F) }
    sndPlaySoundA(n: usize, f: u32) -> i32 { PlaySoundA(n, 0, f & 0x1F) }

    waveOutGetNumDevs() -> u32 { 1 }
    waveOutGetDevCapsW(d: usize, c: usize, n: u32) -> u32 { if !matches!(d as u32, 0 | u32::MAX) && wave(d).is_none() { return 2; } let mut t: Vec<u8> = DEVICE.encode_utf16().flat_map(u16::to_le_bytes).collect(); t.resize(64, 0); copy(&abilities(t), c, n as usize) }
    waveOutGetDevCapsA(d: usize, c: usize, n: u32) -> u32 { if !matches!(d as u32, 0 | u32::MAX) && wave(d).is_none() { return 2; } let mut t = DEVICE.as_bytes().to_vec(); t.resize(32, 0); copy(&abilities(t), c, n as usize) }
    waveOutOpen(h: *mut H, d: u32, f: usize, to: usize, own: usize, k: u32) -> u32 {
        if !matches!(d, 0 | u32::MAX) { return 2; }
        if f == 0 || h.is_null() && k & 1 == 0 { return BAD_ARGUMENT; }
        let Some(f) = Format::at(f) else { return BAD_FORMAT };
        if k & 1 != 0 { return 0; }
        let kind = k & 0x70000;
        if !matches!(kind, 0 | 0x10000 | 0x30000 | 0x50000) { return UNSUPPORTED; }
        if kind != 0 && to == 0 { return BAD_ARGUMENT; }
        let Ok(voice) = Voice::new(f) else { return TAKEN };
        let id = NEXT.fetch_add(4, SeqCst);
        let w = Arc::new(Wave { id, voice, s: Mutex::default(), news: Condvar::new(), volume: AtomicU32::new(VOLUME.load(SeqCst)), to, own, kind });
        let mine = Arc::into_raw(w.clone()) as usize;
        // The program's own function runs on this thread, so it has to be a whole one.
        let (t, _) = kernel::thread(run as *const () as usize, mine, 0, false);
        if t == 0 { drop(Arc::from_raw(mine as *const Wave)); return 7; }
        kernel::CloseHandle(t);
        if kind == 0x10000 { TELLING.fetch_add(1, SeqCst); }
        WAVES.lock().unwrap().insert(id, w.clone());
        h.write_unaligned(id);
        w.tell(0x3BB, 0);
        0
    }
    waveOutClose(h: H) -> u32 {
        let Some(w) = wave(h) else { return NO_DEVICE };
        { let mut s = w.settled(); if !s.waiting.is_empty() { return PLAYING; } s.closed = true; }
        w.news.notify_all();
        if WAVES.lock().unwrap().remove(&h).is_none() { return NO_DEVICE; }
        w.tell(0x3BC, 0);
        if w.kind == 0x10000 { TELLING.fetch_sub(1, SeqCst); }
        0
    }
    waveOutPrepareHeader(h: H, p: usize, n: u32) -> u32 { with(h, |_| { if p == 0 || n < 32 { return BAD_ARGUMENT; } let f = rd::<u32>(p + 24); if f & 16 == 0 { wr(p + 24, f & !1 | 2); } 0 }) }
    waveOutUnprepareHeader(h: H, p: usize, n: u32) -> u32 { with(h, |w| { if p == 0 || n < 32 { return BAD_ARGUMENT; } let _s = w.s.lock().unwrap(); let f = rd::<u32>(p + 24); if f & 16 != 0 { return PLAYING; } wr(p + 24, f & !2); 0 }) }
    waveOutWrite(h: H, p: usize, n: u32) -> u32 {
        with(h, |w| {
            if p == 0 || n < 32 { return BAD_ARGUMENT; }
            let mut s = w.s.lock().unwrap();
            let f = rd::<u32>(p + 24);
            if f & 2 == 0 { return UNPREPARED; }
            if f & 16 != 0 { return PLAYING; }
            let len = rd::<u32>(p + 8) as usize / w.voice.f.frame() * w.voice.f.frame();
            let rounds = if f & 12 == 12 { rd::<u32>(p + 28).max(1) } else { 1 };
            wr(p + 24, f & !1 | 16);
            s.waiting.push_back(Piece { header: p, data: rd(p), len, all: len as u64 * rounds as u64, at: 0 });
            w.news.notify_all();
            0
        })
    }
    waveOutPause(h: H) -> u32 {
        with(h, |w| {
            let mut s = w.s.lock().unwrap();
            let s = &mut *s;
            if s.held { return 0; }
            s.held = true;
            // What didn't get to the card yet is taken back, and written again later.
            let before = w.voice.unheard();
            w.voice.drop_all();
            let mut back = (before.saturating_sub(w.voice.unheard()) / w.voice.f.frame() * w.voice.f.frame()) as u64;
            for p in s.waiting.iter_mut().rev() { let n = back.min(p.at); p.at -= n; back -= n; s.written -= n; }
            0
        })
    }
    waveOutRestart(h: H) -> u32 { with(h, |w| { w.s.lock().unwrap().held = false; w.news.notify_all(); 0 }) }
    waveOutReset(h: H) -> u32 {
        with(h, |w| {
            let all: Vec<usize> = { let mut s = w.settled(); w.voice.drop_all(); (s.written, s.held) = (0, false); s.waiting.drain(..).map(|p| done(&p)).collect() };
            for p in all { w.tell(0x3BD, p); }
            0
        })
    }
    waveOutBreakLoop(h: H) -> u32 { with(h, |w| { let mut s = w.s.lock().unwrap(); if let Some(p) = s.waiting.iter_mut().find(|p| p.at < p.all) && p.len > 0 { p.all = p.at.div_ceil(p.len as u64).max(1) * p.len as u64; } 0 }) }
    waveOutGetPosition(h: H, t: usize, n: u32) -> u32 {
        with(h, |w| {
            if t == 0 || n < 8 { return BAD_ARGUMENT; }
            let at = { let s = w.s.lock().unwrap(); w.heard(&s) };
            let f = w.voice.f;
            let frames = at / f.frame() as u64;
            let (kind, v) = match rd::<u32>(t) { 1 => (1, frames * 1000 / f.rate as u64), 2 => (2, frames), _ => (4, frames * f.frame() as u64) };
            (wr(t, kind as u32), wr(t + 4, v as u32));
            0
        })
    }
    // Some programs give the number of the device here instead of an open one.
    waveOutSetVolume(h: H, v: u32) -> u32 { if matches!(h as u32, 0 | u32::MAX) { VOLUME.store(v, SeqCst); return 0; } with(h, |w| { w.volume.store(v, SeqCst); 0 }) }
    waveOutGetVolume(h: H, v: *mut u32) -> u32 { if v.is_null() { return BAD_ARGUMENT; } if matches!(h as u32, 0 | u32::MAX) { give(v, VOLUME.load(SeqCst)); return 0; } with(h, |w| { give(v, w.volume.load(SeqCst)); 0 }) }
    waveOutGetID(h: H, d: *mut u32) -> u32 { with(h, |_| { give(d, 0); 0 }) }
    waveOutGetErrorTextW(e: u32, t: *mut u16, n: u32) -> u32 { if t.is_null() || n == 0 { return BAD_ARGUMENT; } let w: Vec<u16> = meaning(e).encode_utf16().take(n as usize - 1).chain([0]).collect(); std::ptr::copy_nonoverlapping(w.as_ptr(), t, w.len()); 0 }
    waveOutGetErrorTextA(e: u32, t: *mut u8, n: u32) -> u32 { if t.is_null() || n == 0 { return BAD_ARGUMENT; } let w: Vec<u8> = meaning(e).bytes().take(n as usize - 1).chain([0]).collect(); std::ptr::copy_nonoverlapping(w.as_ptr(), t, w.len()); 0 }
    waveOutMessage(h: H, m: u32, a: usize, b: usize) -> u32 { UNSUPPORTED }
    waveOutGetPitch(h: H, p: usize) -> u32 { UNSUPPORTED }
    waveOutSetPitch(h: H, p: u32) -> u32 { UNSUPPORTED }
    waveOutGetPlaybackRate(h: H, p: usize) -> u32 { UNSUPPORTED }
    waveOutSetPlaybackRate(h: H, p: u32) -> u32 { UNSUPPORTED }

    // What AXIOM doesn't have, said in the way in which programs ask.
    waveInGetNumDevs() -> u32 { 0 }
    midiOutGetNumDevs() -> u32 { 0 }
    midiInGetNumDevs() -> u32 { 0 }
    mixerGetNumDevs() -> u32 { 0 }
    auxGetNumDevs() -> u32 { 0 }
    joyGetNumDevs() -> u32 { 0 }
    waveInOpen(h: usize, d: u32, f: usize, to: usize, own: usize, k: u32) -> u32 { 2 }
    midiOutOpen(h: usize, d: u32, to: usize, own: usize, k: u32) -> u32 { 2 }
    midiInOpen(h: usize, d: u32, to: usize, own: usize, k: u32) -> u32 { 2 }
    mixerOpen(h: usize, d: u32, to: usize, own: usize, k: u32) -> u32 { 2 }
    joyGetPos(j: u32, p: usize) -> u32 { 167 }
    joyGetPosEx(j: u32, p: usize) -> u32 { 167 }
    mciSendStringW(c: W, t: *mut u16, n: u32, w: H) -> u32 { if n > 0 { give(t, 0); } 306 }
    mciSendStringA(c: A, t: *mut u8, n: u32, w: H) -> u32 { if n > 0 { give(t, 0); } 306 }
    mciSendCommandW(d: u32, m: u32, a: usize, b: usize) -> u32 { 306 }
    mciSendCommandA(d: u32, m: u32, a: usize, b: usize) -> u32 { 306 }
    mciGetErrorStringW(e: u32, t: *mut u16, n: u32) -> i32 { (waveOutGetErrorTextW(e, t, n) == 0) as i32 }
    mciGetErrorStringA(e: u32, t: *mut u8, n: u32) -> i32 { (waveOutGetErrorTextA(e, t, n) == 0) as i32 }
}
fn more() -> Vec<(&'static str, usize)> { Vec::new() }
