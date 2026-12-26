//! One end of a TCP connection: what arrives and the time go in, segments and bytes come out. It never
//! waits and knows nothing of the kernel, so that `tests/packets.rs` can join two ends by a bad line.
//!
//! Written from RFC 9293 (the protocol) and RFC 6298 (when to send again). Left out: larger windows,
//! selective acknowledgement and congestion control. What comes out of order is dropped and asked for
//! again, which suits a line that hardly ever loses anything.
use alloc::{collections::VecDeque, vec::Vec};
use super::wire::{ACK, FIN, PSH, RST, SYN, Seg};

const SECOND: u64 = 1_000_000_000;
/// How often something is sent again before the other side counts as gone.
const TRIES: u32 = 5;
/// How long the last side to hear about the end stays, in case its answer was lost.
const LINGER: u64 = 60 * SECOND;
/// The longest a connection stays after its program is gone. A slow reader gets the last bytes, but can't stay for ever.
const ALONE: u64 = 600 * SECOND;
/// The most bytes that wait to be sent or acknowledged.
pub const ROOM: usize = 212_992;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase { Asked, Heard, Open, Lingering, Gone }
/// A segment to send. The caller adds the ports.
#[derive(Debug)]
pub struct Out { pub seq: u32, pub ack: u32, pub flags: u8, pub window: u16, pub most: Option<u16>, pub data: Vec<u8> }
/// What a segment or the time changed.
#[derive(Default, Debug, PartialEq)]
pub struct News { pub opened: bool, pub ended: bool, pub room: bool, pub failed: Option<i32>, /** It makes no sense here: answer with a reset. */ pub stray: bool }

pub struct Conn {
    phase: Phase,
    /// The first byte that isn't acknowledged, the next to send, and the end of all that was ever sent.
    una: u32, next: u32, top: u32,
    /// Bytes from `una` on, whether more will follow, and whether the other side has the end.
    bytes: VecDeque<u8>, finish: bool, finished: bool,
    /// How much the other side takes, the most it ever took, and the segment that said so.
    window: u32, widest: u32, said: (u32, u32), most: usize,
    /// The next byte expected, where the announced room ends, and whether the other side's end came.
    want: u32, edge: u32, ended: bool, last: bool,
    /// Acknowledgements owed. More than one makes the other side send again sooner.
    owed: u8, same: u8,
    /// Everything before this has been sent again after a loss. Until something newer has arrived, repeated answers are about that same loss.
    mended: u32,
    /// When to act, 0 for never. How long to wait, what that is worked out from, and what is being timed.
    at: u64, patience: u64, smooth: u64, spread: u64, tries: u32, timing: Option<(u32, u64)>,
    probe: bool, reset: bool, alone: bool,
    /// When a connection without a program ends, whatever the other side does. How many bytes it has acknowledged.
    until: u64, taken: u32,
    /// The largest segment this side takes.
    own: u16,
}
fn after(a: u32, b: u32) -> bool { a.wrapping_sub(b) as i32 > 0 }

impl Conn {
    fn new(phase: Phase, start: u32, own: u16) -> Conn {
        Conn { phase, una: start, next: start, top: start, bytes: VecDeque::new(), finish: false, finished: false, window: 0, widest: 0, said: (0, 0), most: 536, want: 0, edge: 0, ended: false, last: false,
            owed: 0, same: 0, mended: start, at: 0, patience: SECOND, smooth: 0, spread: 0, tries: 0, timing: None, probe: false, reset: false, alone: false, until: 0, taken: 0, own }
    }
    /// Starts a connection. `start` has to be hard to guess.
    pub fn open(start: u32, own: u16) -> Conn { Conn::new(Phase::Asked, start, own) }
    /// Answers someone who starts one.
    pub fn answer(start: u32, own: u16, s: &Seg) -> Conn {
        let mut c = Conn::new(Phase::Heard, start, own);
        c.hello(s);
        // It acknowledges nothing yet.
        c.said.1 = start;
        c
    }
    fn hello(&mut self, s: &Seg) {
        (self.want, self.edge) = (s.seq.wrapping_add(1), s.seq.wrapping_add(1));
        self.most = (s.most.unwrap_or(536).max(64)).min(self.own) as usize;
        (self.window, self.widest, self.said) = (s.window as u32, s.window as u32, (s.seq, s.ack));
    }
    pub fn is_open(&self) -> bool { matches!(self.phase, Phase::Open | Phase::Lingering) }
    /// It is still asking for a connection, with this number.
    pub fn asked(&self, seq: u32) -> bool { self.phase == Phase::Asked && self.una == seq }
    pub fn gone(&self) -> bool { self.phase == Phase::Gone && !self.reset }
    /// Its program is gone.
    pub fn left(&self) -> bool { self.alone }
    /// Only here in case the last answer was lost.
    pub fn lingering(&self) -> bool { self.phase == Phase::Lingering }
    pub fn free(&self) -> usize { ROOM - self.bytes.len() }
    /// How many bytes the other side doesn't have yet.
    pub fn unsent(&self) -> usize { self.bytes.len() }
    pub fn largest(&self) -> usize { self.most }
    /// Takes bytes to send, as many as there is room for.
    pub fn write(&mut self, b: &[u8]) -> usize { let n = b.len().min(self.free()); if !self.finish { self.bytes.extend(&b[..n]); } n }
    /// Nothing more will be written.
    pub fn finish(&mut self) { if !self.finish { self.finish = true; self.last = self.ended; } }
    /// Nobody reads any more. The rest still goes out, but the other side can't keep this waiting for ever.
    pub fn leave(&mut self, now: u64) { self.finish(); (self.alone, self.until) = (true, now + ALONE); if self.phase == Phase::Asked { self.phase = Phase::Gone; } if self.finished && self.at == 0 { self.at = now + LINGER; } }
    /// Ends it at once and tells the other side.
    pub fn abort(&mut self) { if matches!(self.phase, Phase::Heard | Phase::Open) { self.reset = true; } self.phase = Phase::Gone; }

    fn timed(&mut self, now: u64) {
        let Some((end, sent)) = self.timing else { return };
        if after(end, self.una) { return; }
        let r = now.saturating_sub(sent).max(1);
        if self.smooth == 0 { (self.smooth, self.spread) = (r, r / 2); }
        else { self.spread = (3 * self.spread + self.smooth.abs_diff(r)) / 4; self.smooth = (7 * self.smooth + r) / 8; }
        self.timing = None;
    }
    fn calm(&mut self) { (self.tries, self.patience) = (0, if self.smooth == 0 { SECOND } else { (self.smooth + (4 * self.spread).max(SECOND / 1000)).clamp(SECOND, 60 * SECOND) }); }
    fn fail(&mut self, e: i32) -> News { self.phase = Phase::Gone; News { failed: Some(e), ..Default::default() } }

    /// Takes one segment. Bytes in their right order go to `got`, never more than was promised.
    pub fn input(&mut self, s: &Seg, now: u64, got: &mut Vec<u8>) -> News {
        let (mut news, has) = (News::default(), |f: u8| s.flags & f != 0);
        if self.phase == Phase::Gone { news.stray = !has(RST); return news; }
        if self.phase == Phase::Asked {
            let right = has(ACK) && s.ack == self.una.wrapping_add(1) && self.top != self.una;
            if has(ACK) && !right { news.stray = !has(RST); return news; }
            if has(RST) { return if right { self.fail(111) } else { news }; }
            if !has(SYN) || !right { return news; }
            self.hello(s);
            (self.una, self.next, self.phase, self.at, self.owed) = (s.ack, s.ack, Phase::Open, 0, 1);
            self.timed(now);
            self.calm();
            news.opened = true;
            return news;
        }
        let ahead = s.seq.wrapping_sub(self.want) as i32;
        if has(RST) {
            // One that only comes close may be made up by someone else: the real other side would answer.
            if ahead == 0 { return if self.phase == Phase::Lingering { self.phase = Phase::Gone; news } else if self.ended { self.fail(32) } else { self.fail(104) }; }
            if ahead > 0 && after(self.edge, s.seq) { self.owed = self.owed.max(1); }
            return news;
        }
        if has(SYN) {
            // The first message came twice, so the answer to it may be lost.
            if self.phase == Phase::Heard && ahead == -1 { self.next = self.una; } else { self.owed = self.owed.max(1); }
            return news;
        }
        if !has(ACK) { return news; }
        if self.phase == Phase::Heard {
            if s.ack != self.una.wrapping_add(1) { news.stray = true; return news; }
            (self.una, self.next, self.phase, self.at) = (s.ack, s.ack, Phase::Open, 0);
            if after(self.una, self.top) { self.top = self.una; }
            self.timed(now);
            self.calm();
            news.opened = true;
        }
        let (d, out) = (s.ack.wrapping_sub(self.una), self.top.wrapping_sub(self.una));
        // Neither for bytes that were never sent, nor older than anything still on its way: a guess by someone else.
        let old = self.una.wrapping_sub(s.ack);
        if if d as i32 > 0 { d > out } else { old > self.widest.min(self.taken) } { self.owed = self.owed.max(1); return news; }
        if d as i32 > 0 {
            let n = (d as usize).min(self.bytes.len());
            self.finished |= d as usize > n;
            self.bytes.drain(..n);
            self.una = s.ack;
            self.taken = self.taken.saturating_add(d);
            if after(self.una, self.next) { self.next = self.una; }
            if after(self.una, self.mended) { self.mended = self.una.wrapping_sub(1); }
            self.timed(now);
            self.calm();
            self.same = 0;
            self.at = if self.next == self.una { 0 } else { now + self.patience };
            news.room = n > 0;
        } else if d == 0 && out > 0 && s.data.is_empty() && !has(FIN) && s.window as u32 == self.window && self.window > 0 {
            // The other side keeps asking for the same byte.
            self.same = self.same.saturating_add(1);
            if self.same == 3 && after(self.una, self.mended) { (self.next, self.timing, self.mended) = (self.una, None, self.top); }
        }
        // The other side may be sending earlier bytes again, so an older place in its bytes doesn't make its
        // window old. A window it has announced never gets smaller at its far end.
        if d as i32 >= 0 && (after(s.ack, self.said.1) || s.ack == self.said.1 && (s.window as u32 > self.window || !after(self.said.0, s.seq))) {
            if self.window == 0 && s.window > 0 { (self.probe, self.next, self.timing) = (false, self.una, None); if self.at != 0 { self.at = now + self.patience; } }
            (self.window, self.said) = (s.window as u32, (s.seq, s.ack));
            self.widest = self.widest.max(self.window);
            // A side that is only slow isn't gone.
            if self.window == 0 { self.tries = 0; }
        }
        // An old number with nothing behind it asks whether this side is still there, or has room again.
        if ahead < 0 { self.owed = self.owed.max(1); }
        if !s.data.is_empty() || has(FIN) {
            if ahead > 0 { self.owed = (self.owed + 1).min(4); return news; }
            self.owed = self.owed.max(1);
            let skip = ahead.wrapping_neg() as usize;
            if skip <= s.data.len() && !self.ended {
                let rest = &s.data[skip..];
                // Exactly what was promised, even if there is less room by now. Bytes left out would have to come again.
                let n = rest.len().min(self.edge.wrapping_sub(self.want) as usize);
                got.extend_from_slice(&rest[..n]);
                self.want = self.want.wrapping_add(n as u32);
                if has(FIN) && n == rest.len() { self.want = self.want.wrapping_add(1); self.ended = true; news.ended = true; }
            } else if self.phase == Phase::Lingering { self.at = now + LINGER; }
        }
        if after(self.want, self.edge) { self.edge = self.want; }
        if self.finished && self.ended && self.phase == Phase::Open {
            if self.last { self.phase = Phase::Gone; } else { (self.phase, self.at) = (Phase::Lingering, now + LINGER); }
        } else if self.finished && self.alone && self.phase == Phase::Open && self.at == 0 { self.at = now + LINGER; }
        news
    }

    /// Looks at the time. Sends again what went unanswered, or gives up.
    pub fn tick(&mut self, now: u64) -> News {
        if self.alone && now >= self.until && self.phase != Phase::Gone { self.abort(); return News::default(); }
        if self.at == 0 || now < self.at || self.phase == Phase::Gone { return News::default(); }
        if self.phase == Phase::Lingering || self.finished { self.phase = Phase::Gone; self.at = 0; return News::default(); }
        self.tries += 1;
        if self.tries > TRIES { return self.fail(110); }
        (self.next, self.timing, self.same, self.mended) = (self.una, None, 0, self.top);
        self.probe = self.window == 0 && self.phase == Phase::Open;
        self.patience = (self.patience * 2).min(60 * SECOND);
        self.at = now + self.patience;
        News::default()
    }

    /// The next segment to send, if there is one. `room` is how many bytes the reader still has space for.
    pub fn out(&mut self, room: usize, now: u64) -> Option<Out> {
        if core::mem::take(&mut self.reset) { return Some(Out { seq: self.next, ack: self.want, flags: RST | ACK, window: 0, most: None, data: Vec::new() }); }
        let wait = |c: &mut Conn| if c.at == 0 { c.at = now + c.patience; };
        match self.phase {
            Phase::Gone => return None,
            Phase::Asked | Phase::Heard => {
                if self.next != self.una { return None; }
                self.next = self.una.wrapping_add(1);
                if self.top == self.una { (self.top, self.timing) = (self.next, Some((self.next, now))); }
                wait(self);
                let heard = self.phase == Phase::Heard;
                let window = room.min(65535) as u16;
                if heard { self.edge = self.want.wrapping_add(window as u32); }
                return Some(Out { seq: self.una, ack: self.want, flags: if heard { SYN | ACK } else { SYN }, window, most: Some(self.own), data: Vec::new() });
            }
            Phase::Open | Phase::Lingering => {}
        }
        // Room that was announced once is never taken back.
        let new = self.want.wrapping_add(room.min(65535) as u32);
        let (had, gain) = (self.edge.wrapping_sub(self.want), if after(new, self.edge) { new.wrapping_sub(self.edge) } else { 0 });
        let wider = gain >= 16384 || had < self.own as u32 && gain >= (self.own as u32).min(ROOM as u32 / 2);
        let sent = self.next.wrapping_sub(self.una) as usize;
        let left = self.bytes.len().saturating_sub(sent);
        let mut n = left.min(self.most).min((self.window as usize).saturating_sub(sent));
        // Small pieces only when they are all there is, or when nothing else is under way.
        if n < left && n < self.most && sent > 0 && n < self.widest as usize / 2 { n = 0; }
        let probe = n == 0 && left > 0 && self.window == 0 && core::mem::take(&mut self.probe);
        if left > 0 && n == 0 { wait(self); }
        let end = self.finish && sent + n == self.bytes.len() && !self.finished;
        if n == 0 && !probe && !end && self.owed == 0 && !wider { return None; }
        self.owed = if n == 0 && !probe && !end { self.owed.saturating_sub(1) } else { 0 };
        if after(new, self.edge) { self.edge = new; }
        // Without anything in it, it comes after all that was ever sent, or the other side could take it for an old
        // one. But never after the end of its window: there it would be dropped, with the answer it carries.
        let edge = self.una.wrapping_add(self.window);
        let seq = if n > 0 || probe || end { self.next } else if after(self.top, edge) { edge } else { self.top };
        let data: Vec<u8> = self.bytes.range(sent.min(self.bytes.len())..).take(if probe { 1 } else { n }).copied().collect();
        if n > 0 || end { self.next = seq.wrapping_add(n as u32 + end as u32); }
        // A byte sent to ask for room isn't counted as sent. If it was taken after all, the answer says so.
        let far = seq.wrapping_add(data.len() as u32 + end as u32);
        if after(far, self.top) { self.top = far; if self.timing.is_none() && !probe { self.timing = Some((far, now)); } }
        if far != seq { wait(self); }
        let flags = ACK | if end { FIN } else { 0 } | if !data.is_empty() && n == left { PSH } else { 0 };
        Some(Out { seq, ack: self.want, flags, window: self.edge.wrapping_sub(self.want) as u16, most: None, data })
    }
}
