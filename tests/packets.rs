//! Throws damaged packets at the code that reads them, and joins two ends of a TCP connection by a line
//! that loses, doubles, delays and swaps what goes through it. No virtual computer is needed: the
//! kernel's own files are used here.
extern crate alloc;
#[path = "../system/kernel/src/net/wire.rs"]
#[allow(dead_code)]
mod wire;
#[path = "../system/kernel/src/net/tcp.rs"]
#[allow(dead_code)]
mod tcp;
use tcp::{Conn, News, Out};
use wire::*;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

const FRAMES: u64 = 10_000_000;
const A: Ip = Ip { from: [10, 0, 2, 15], to: [10, 0, 2, 2] };
const SECOND: u64 = 1_000_000_000;

struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 >> 11 }
    fn below(&mut self, n: u64) -> u64 { self.next() % n }
    fn one_in(&mut self, n: u64) -> bool { n > 0 && self.below(n) == 0 }
    fn bytes(&mut self, n: u64) -> Vec<u8> { (0..n).map(|_| self.next() as u8).collect() }
}
/// Runs `f` once on each of this computer's processors, with dice of its own.
fn everywhere(f: impl Fn(Dice, u64) + Sync) {
    let n = std::thread::available_parallelism().map_or(4, |n| n.get() as u64).min(16);
    std::thread::scope(|s| for i in 0..n { let f = &f; s.spawn(move || f(Dice(0x9E37_79B9_7F4A_7C15 ^ (i + 1) << 32), n)); });
}

fn seg(d: &mut Dice, data: &'static [u8]) -> Seg<'static> {
    Seg { from: d.next() as u16, to: d.next() as u16, seq: d.next() as u32, ack: d.next() as u32, flags: d.next() as u8 & 31, window: d.next() as u16, most: d.one_in(2).then_some(1460), data }
}

#[test]
fn what_is_built_reads_back() {
    static DATA: [u8; 65507] = { let mut a = [0; 65507]; let mut i = 0; while i < a.len() { a[i] = (i * 7 + i / 256) as u8; i += 1; } a };
    let mut d = Dice(77);
    for n in (0..70).chain([536, 1459, 1460, 1472, 65495, 65507]) {
        let data = &DATA[..n];
        let mut f = udp(&A, 1000, 53, data);
        assert_eq!(read(&f), Seen::Udp(A, 1000, 53, data));
        // Filling after the packet, as a card adds to a short frame, isn't part of it.
        f.extend([0xAA; 20]);
        assert_eq!(read(&f), Seen::Udp(A, 1000, 53, data));
        // No checksum is allowed; a wrong one isn't.
        f[HEAD + 26..HEAD + 28].copy_from_slice(&[0, 0]);
        assert_eq!(read(&f), Seen::Udp(A, 1000, 53, data));
        f[HEAD + 26..HEAD + 28].copy_from_slice(&[0x12, 0x35]);
        assert_eq!(read(&f), Seen::Other);
        if n <= 65495 { for _ in 0..20 { let s = seg(&mut d, data); if s.most.is_none() || n < 60000 { assert_eq!(read(&tcp(&A, &s)), Seen::Tcp(A, s)); } } }
        // One wrong bit anywhere behind the addresses is noticed.
        for mut f in [tcp(&A, &Seg { from: 1, to: 2, data: &data[..n.min(1000)], ..Default::default() }), icmp(&A, 8, 0, [0; 4], data)] {
            let at = HEAD + 20 + d.below((f.len() - HEAD - 20) as u64) as usize;
            f[at] ^= 1 << d.below(8);
            assert_eq!(read(&f), Seen::Other);
        }
        let f = icmp(&A, 8, 0, [1, 2, 3, 4], data);
        let Seen::Icmp(ip, b) = read(&f) else { panic!("echo of {n}") };
        assert_eq!((ip, &b[..2], &b[4..8], &b[8..]), (A, &[8, 0][..], &[1, 2, 3, 4][..], data));
    }
    let mac = [2, 3, 4, 5, 6, 7];
    for ask in [true, false] { assert_eq!(read(&arp(ask, mac, A.from, [9; 6], A.to)), Seen::Arp(Arp { ask, mac, from: A.from, to: A.to })); }
    // A piece of a larger packet, with its checksum made right again.
    let mut f = udp(&A, 1, 2, b"piece");
    (f[HEAD + 6], f[HEAD + 10], f[HEAD + 11]) = (0x20, 0, 0);
    let s = sum(&[&f[HEAD..HEAD + 20]]).to_be_bytes();
    f[HEAD + 10..HEAD + 12].copy_from_slice(&s);
    assert_eq!(read(&f), Seen::Other);
    // One that couldn't be delivered says which it was.
    let f = udp(&A, 1000, 53, b"lost");
    let f = icmp(&Ip { from: A.to, to: A.from }, 3, 3, [0; 4], &f[HEAD..HEAD + 28]);
    let Seen::Icmp(_, b) = read(&f) else { panic!("undelivered") };
    assert_eq!(undelivered(b), Some((3, UDP, (A.from, 1000), (A.to, 53), u32::from_be_bytes([0, 12, b[34], b[35]]))));
}
#[test]
fn an_address_is_given() {
    let mac = [2, 3, 4, 5, 6, 7];
    let mut b = dhcp(mac, 0x1234_5678, None);
    assert_eq!(lease(&b, mac, 0x1234_5678), None, "a question isn't an answer");
    b[0] = 2;
    b[16..20].copy_from_slice(&[10, 0, 2, 15]);
    b.truncate(240);
    b.extend([53, 1, 2, 0, 0, 54, 4, 10, 0, 2, 2, 1, 4, 255, 255, 255, 0, 3, 4, 10, 0, 2, 2, 6, 8, 10, 0, 2, 3, 1, 1, 1, 1, 255, 3, 4, 9, 9, 9, 9]);
    let l = Lease { kind: OFFER, addr: [10, 0, 2, 15], mask: [255, 255, 255, 0], router: [10, 0, 2, 2], names: [10, 0, 2, 3], server: [10, 0, 2, 2] };
    assert_eq!(lease(&b, mac, 0x1234_5678), Some(l));
    assert_eq!((lease(&b, mac, 1), lease(&b, [0; 6], 0x1234_5678)), (None, None));
}
#[test]
fn damaged_packets_are_dropped() {
    everywhere(|mut d, share| {
        let mac = [2, 3, 4, 5, 6, 7];
        let mut good = [0u64; 4];
        for i in 0..FRAMES / share {
            let mut f = match d.below(8) {
                0 => { let n = d.below(80); d.bytes(n) }
                1 => { let n = d.below(60); let data = d.bytes(n); udp(&A, 1, 2, &data) }
                2 => { let kind = [0, 3, 8][d.below(3) as usize]; let inner = udp(&A, 5, 6, b"x"); icmp(&A, kind, 0, [0; 4], &inner[HEAD..]) }
                3 => arp(d.one_in(2), mac, A.from, mac, A.to),
                4 if i % 64 == 0 => { let mut b = dhcp(mac, 7, Some((A.from, A.to))); b[0] = 2; udp(&A, 67, 68, &b) }
                _ => { let s = seg(&mut d, b"some words to carry"); tcp(&A, &s) }
            };
            for _ in 0..d.below(4) { if !f.is_empty() { let at = d.below(f.len() as u64) as usize; f[at] = d.next() as u8; } }
            if d.one_in(4) { let n = d.below(f.len() as u64 + 1) as usize; f.truncate(n); }
            // With the checksums made right again, the damage gets further.
            if d.one_in(2) && f.len() >= HEAD + 20 {
                let head = ((f[HEAD] & 15) as usize * 4).clamp(20, f.len() - HEAD);
                f[HEAD + 10..HEAD + 12].copy_from_slice(&[0, 0]);
                let s = sum(&[&f[HEAD..HEAD + head]]).to_be_bytes();
                f[HEAD + 10..HEAD + 12].copy_from_slice(&s);
                let len = u16::from_be_bytes([f[HEAD + 2], f[HEAD + 3]]) as usize;
                if f[HEAD + 9] == TCP && len >= head + 20 && f.len() >= HEAD + len {
                    let (a, b) = f[HEAD..HEAD + len].split_at_mut(head);
                    b[16..18].copy_from_slice(&[0, 0]);
                    let [h, l] = ((len - head) as u16).to_be_bytes();
                    let s = sum(&[&a[12..20], &[0, TCP, h, l], b]).to_be_bytes();
                    b[16..18].copy_from_slice(&s);
                }
            }
            match read(&f) {
                Seen::Other => good[0] += 1,
                Seen::Arp(_) => good[1] += 1,
                Seen::Icmp(_, b) => { undelivered(b); good[2] += 1; }
                Seen::Udp(_, _, _, b) => { lease(b, mac, 7); assert!(b.len() <= f.len()); good[3] += 1; }
                Seen::Tcp(_, s) => { assert!(s.data.len() <= f.len()); good[3] += 1; }
            }
            lease(&f, mac, 7);
            undelivered(&f);
        }
        assert!(good.iter().all(|n| *n > 1000), "{good:?}");
    });
}

/// How bad a line is: one in how many is lost, doubled or late. 0 is never.
#[derive(Clone, Copy)]
struct Line { lost: u64, twice: u64, late: u64 }
/// One end: what it still has to say, what it heard, and how much unread it can hold.
struct End { c: Conn, say: Vec<u8>, said: usize, heard: Vec<u8>, unread: usize, hold: usize, ended: bool, failed: Option<i32>, done: Option<u64>, /** The longest time it said nothing, until both had heard everything. */ quiet: u64, last: u64 }
impl End {
    fn new(c: Conn, say: Vec<u8>, hold: usize) -> End { End { c, say, said: 0, heard: vec![], unread: 0, hold, ended: false, failed: None, done: None, quiet: 0, last: SECOND } }
    fn room(&self) -> usize { self.hold - self.unread }
    fn news(&mut self, n: News) { self.ended |= n.ended; if n.failed.is_some() { self.failed = n.failed; } }
}
struct Sent { at: u64, to: usize, o: Out }
/// Runs a connection to its end. `slow` is how long the second end doesn't read at all.
fn talk(d: &mut Dice, line: Line, say: [usize; 2], hold: usize, slow: u64) -> ([End; 2], u64) {
    let (start, own) = (d.next() as u32, 1460);
    // Now and then the numbers wrap round in the middle.
    let start = if d.one_in(2) { u32::MAX - d.below(3000) as u32 } else { start };
    let mut ends = [End::new(Conn::open(start, own), d.bytes(say[0] as u64), hold), End::new(Conn::open(0, own), d.bytes(say[1] as u64), hold)];
    let (mut wire, mut now, mut met): (Vec<Sent>, _, _) = (vec![], SECOND, false);
    let second = d.next() as u32;
    loop {
        let all = ends.iter().all(|e| e.ended);
        for i in 0..2 {
            if i == 1 && !met { continue; }
            let e = &mut ends[i];
            if e.said < e.say.len() { let n = d.below(5000) as usize; let k = e.c.write(&e.say[e.said..e.say.len().min(e.said + n)]); e.said += k; }
            if e.said == e.say.len() && (i == 0 || e.ended || d.one_in(50)) { e.c.finish(); }
            if e.unread > 0 && (i == 0 || now > SECOND + slow) { e.unread -= (d.below(9000) as usize).min(e.unread); }
            let n = e.c.tick(now);
            e.news(n);
            while let Some(o) = { let r = e.room(); e.c.out(r, now) } {
                assert!(o.data.len() <= 1460);
                if !all { e.quiet = e.quiet.max(now - e.last); }
                e.last = now;
                if d.one_in(line.lost) { continue; }
                let at = now + 1_000_000 + if d.one_in(line.late) { d.below(40_000_000) } else { 0 };
                if d.one_in(line.twice) { wire.push(Sent { at: at + d.below(3_000_000), to: 1 - i, o: Out { data: o.data.clone(), ..o } }); }
                wire.push(Sent { at, to: 1 - i, o });
            }
            if e.c.gone() && e.done.is_none() { e.done = Some(now); }
        }
        let (due, rest): (Vec<Sent>, _) = wire.into_iter().partition(|s| s.at <= now);
        wire = rest;
        for Sent { to, o, .. } in due {
            let s = Seg { from: 1, to: 2, seq: o.seq, ack: o.ack, flags: o.flags, window: o.window, most: o.most, data: &o.data };
            if to == 1 && !met { if s.flags == SYN { ends[1].c = Conn::answer(second, own, &s); met = true; } continue; }
            let (e, mut got) = (&mut ends[to], vec![]);
            let n = e.c.input(&s, now, &mut got);
            assert!(got.len() <= e.room());
            e.unread += got.len();
            e.heard.extend(got);
            e.news(n);
        }
        if ends.iter().all(|e| e.c.gone()) || now > 4000 * SECOND { return (ends, now); }
        // Nothing under way: go straight to the next moment something can happen.
        now += if wire.is_empty() && ends.iter().all(|e| e.unread == 0 && e.said == e.say.len()) { 50_000_000 } else { 1_000_000 };
    }
}
#[test]
fn a_good_line_is_quick() {
    let (e, _) = talk(&mut Dice(5), Line { lost: 0, twice: 0, late: 0 }, [400_000, 300_000], 212_992, 0);
    for (a, b) in [(0, 1), (1, 0)] { assert!(e[a].heard == e[b].say && e[a].ended && e[a].failed.is_none()); }
    // The end that stopped first stays for a minute, the other goes at once.
    let mut done = e.map(|e| e.done.unwrap());
    done.sort();
    assert!(done[1] - done[0] > 55 * SECOND && done[0] < 3 * SECOND, "{done:?}");
}
/// Both ends have much to say and little room, so each window closes and opens again and again. On a line
/// that loses nothing, no end may have to wait for a clock.
#[test]
fn full_both_ways_never_stalls() {
    for seed in 0..900 {
        let mut d = Dice(seed * 7919 + 1);
        let hold = [3000, 20_000, 65_536][seed as usize % 3];
        let (e, _) = talk(&mut d, Line { lost: 0, twice: 0, late: 0 }, [300_000, 300_000], hold, 0);
        for (a, b) in [(0, 1), (1, 0)] { assert!(e[a].heard == e[b].say); }
        assert!(e.iter().all(|e| e.quiet < SECOND / 2), "seed {seed}, room {hold}: {} and {} ms", e[0].quiet / 1_000_000, e[1].quiet / 1_000_000);
    }
}
/// The same between two programs on one computer, where a segment arrives at once. The clock stands still,
/// so whatever waits for it never arrives.
#[test]
fn nothing_inside_waits_for_a_clock() {
    everywhere(|mut d, share| for _ in 0..4000u64.div_ceil(share) {
        let own = [1460, 16384][d.below(2) as usize];
        let hold = [20_000, 100_000, 212_992][d.below(3) as usize];
        let (mut a, start) = (Conn::open(d.next() as u32, own), d.next() as u32);
        let first = a.out(hold, SECOND).unwrap();
        let b = Conn::answer(start, own, &as_seg(&first));
        let (mut c, mut left, mut unread, mut heard, mut ended) = ([a, b], [600_000usize; 2], [0usize; 2], [0usize; 2], [false; 2]);
        let (step, sip) = ([1 + d.below(70_000), 1 + d.below(3000)], [1 + d.below(200_000), 1 + d.below(200_000)]);
        let mut way = std::collections::VecDeque::new();
        // Keeping bytes costs a little more than the bytes, so the room can be less than was promised.
        let flush = |c: &mut [Conn; 2], unread: &[usize; 2], way: &mut std::collections::VecDeque<(usize, Out)>, i: usize| while let Some(o) = c[i].out(hold.saturating_sub(unread[i] + if unread[i] > 0 { 256 } else { 0 }), SECOND) { way.push_back((1 - i, o)); };
        flush(&mut c, &unread, &mut way, 1);
        let mut idle = 0;
        while !(ended[0] && ended[1]) {
            let i = d.below(2) as usize;
            let before = (left, unread, heard);
            if d.one_in(2) { if c[i].is_open() { let n = (d.below(step[i]) as usize + 1).min(left[i]); left[i] -= c[i].write(&vec![0; n]); if left[i] == 0 { c[i].finish(); } } }
            else { unread[i] -= unread[i].min(d.below(sip[i]) as usize + 1); }
            flush(&mut c, &unread, &mut way, i);
            while let Some((to, o)) = way.pop_front() {
                let mut got = vec![];
                ended[to] |= c[to].input(&as_seg(&o), SECOND, &mut got).ended;
                unread[to] += got.len();
                heard[to] += got.len();
                flush(&mut c, &unread, &mut way, to);
            }
            idle = if before == (left, unread, heard) { idle + 1 } else { 0 };
            assert!(idle < 200, "ended {ended:?} own {own} hold {hold} step {step:?} sip {sip:?}: heard {heard:?}, unread {unread:?}, not taken yet {left:?}, on the way {:?}", [c[0].unsent(), c[1].unsent()]);
        }
        assert_eq!(heard, [600_000; 2]);
    });
}
#[test]
fn a_bad_line_loses_nothing() {
    let whole = AtomicU64::new(0);
    everywhere(|mut d, share| for i in 0..1200u64.div_ceil(share) {
        let line = Line { lost: [0, 40, 12, 7][d.below(4) as usize], twice: [0, 5][d.below(2) as usize], late: [0, 4][d.below(2) as usize] };
        let (say, hold) = ([d.below(90_000) as usize, d.below(60_000) as usize * (i as usize % 2)], [3000, 20_000, 212_992][d.below(3) as usize]);
        let slow = if d.one_in(3) { 20 * SECOND } else { 0 };
        let (e, now) = talk(&mut d, line, say, hold, slow);
        // Five losses in a row end a connection, and that has to be said. The bytes that came are right all the same.
        for (a, b) in [(0, 1), (1, 0)] {
            assert!(e[b].say.starts_with(&e[a].heard), "wrong bytes");
            if e.iter().all(|e| e.failed.is_none()) { whole.fetch_add(1, Relaxed); assert!(e[a].heard == e[b].say && e[a].ended, "end {a} missed something: {} of {}, now {now}", e[a].heard.len(), e[b].say.len()); }
            else { assert!(line.lost > 0, "failed on a line that loses nothing: {:?} {:?}", e[0].failed, e[1].failed); }
            // An end that only listens can't know that the other gave up on a line this bad.
            assert!(e[a].done.is_some() || e[b].failed == Some(110), "end {a} never went away: {now}");
        }
    });
    assert!(whole.load(Relaxed) > 1800, "only {} of 2400 ends heard everything", whole.load(Relaxed));
}
#[test]
fn a_slow_reader_is_waited_for() {
    // Nothing is read for ten minutes, far longer than an answer may take.
    let (e, _) = talk(&mut Dice(9), Line { lost: 0, twice: 0, late: 0 }, [500_000, 10], 30_000, 600 * SECOND);
    assert!(e[1].heard == e[0].say && e[0].failed.is_none() && e[1].failed.is_none());
    // The reader says so as soon as there is room again. Left to ask, the sender would do it once a minute.
    let done = e.iter().map(|e| e.done.unwrap()).min().unwrap();
    assert!(done < 603 * SECOND, "{done}");
}
#[test]
fn nobody_there_is_noticed() {
    let (mut c, mut now, mut sent) = (Conn::open(1, 1460), SECOND, 0);
    loop {
        if let Some(e) = c.tick(now).failed { assert_eq!((e, sent), (110, 6)); break; }
        while let Some(o) = c.out(1000, now) { assert_eq!((o.flags, o.seq), (SYN, 1)); sent += 1; }
        now += SECOND / 10;
    }
    assert!((60 * SECOND..66 * SECOND).contains(&now), "{now}");
}
/// Two ends that know each other.
fn joined() -> (Conn, Conn) {
    let (mut a, mut got) = (Conn::open(100, 1460), vec![]);
    let o = a.out(60000, 1).unwrap();
    let mut b = Conn::answer(500, 1460, &as_seg(&o));
    let o = b.out(60000, 1).unwrap();
    assert!(a.input(&as_seg(&o), 1, &mut got).opened);
    let o = a.out(60000, 1).unwrap();
    assert!(b.input(&as_seg(&o), 1, &mut got).opened);
    (a, b)
}
fn as_seg(o: &Out) -> Seg<'_> { Seg { from: 1, to: 2, seq: o.seq, ack: o.ack, flags: o.flags, window: o.window, most: o.most, data: &o.data } }
#[test]
fn one_loss_is_made_good_at_once() {
    let ((mut a, mut b), mut got) = (joined(), vec![]);
    a.write(&[7; 14600]);
    let sent: Vec<Out> = std::iter::from_fn(|| a.out(60000, 2)).collect();
    assert_eq!(sent.len(), 10);
    let mut say = |b: &mut Conn, a: &mut Conn, o: &Out| { b.input(&as_seg(o), 2, &mut got); while let Some(o) = b.out(60000, 2) { a.input(&as_seg(&o), 2, &mut vec![]); } };
    for o in &sent[1..] { say(&mut b, &mut a, o); }
    // No time has passed, and it is on its way again.
    while let Some(o) = a.out(60000, 2) { say(&mut b, &mut a, &o); }
    assert_eq!((got.len(), a.unsent()), (14600, 0));
}
#[test]
fn a_stranger_cannot_end_a_connection() {
    let (mut a, _) = joined();
    let mut got = vec![];
    for seq in [0, 400, 502, 700, 40_000, 1 << 31] { assert_eq!(a.input(&Seg { flags: RST, seq, ..Default::default() }, 2, &mut got), News::default(), "{seq}"); assert!(a.is_open()); }
    // Bytes from somewhere else in the numbers, and an answer to what was never sent.
    a.input(&Seg { flags: ACK, seq: 90_000, ack: 101, data: b"no", ..Default::default() }, 2, &mut got);
    a.input(&Seg { flags: ACK, seq: 501, ack: 5000, data: b"no", ..Default::default() }, 2, &mut got);
    assert!(got.is_empty() && a.is_open());
    assert_eq!(a.input(&Seg { flags: RST, seq: 501, ..Default::default() }, 2, &mut got).failed, Some(104));
}
/// Someone who knows where the bytes are but not what was sent the other way. Old answers from the real other
/// side are fine, others aren't.
#[test]
fn a_stranger_cannot_add_bytes() {
    let ((mut a, _), mut got) = (joined(), vec![]);
    for ack in [100, 101u32.wrapping_sub(60_000), 101u32.wrapping_sub(65_535), 101 + (1 << 31)] { let n = a.input(&Seg { flags: ACK | FIN, seq: 501, ack, data: b"no", window: 9, ..Default::default() }, 2, &mut got); assert!(!n.ended && got.is_empty(), "{ack}"); }
    a.write(b"12345678");
    while a.out(60000, 2).is_some() {}
    a.input(&Seg { flags: ACK, seq: 501, ack: 109, window: 60000, ..Default::default() }, 2, &mut got);
    a.input(&Seg { flags: ACK, seq: 501, ack: 100, window: 60000, data: b"no", ..Default::default() }, 2, &mut got);
    assert!(got.is_empty());
    a.input(&Seg { flags: ACK, seq: 501, ack: 105, window: 60000, data: b"yes", ..Default::default() }, 2, &mut got);
    assert_eq!(got, b"yes");
}
/// The program is gone, and the other side does all it can to keep the connection: it takes nothing, or it has
/// everything and goes on talking. With one byte every five seconds nothing but the limit of ten minutes ends it.
#[test]
fn nobody_can_keep_a_connection_without_a_program() {
    for (window, ack) in [(0, 101), (1, 101), (60_000, 302)] {
        let ((mut a, _), mut now, mut ack) = (joined(), SECOND, ack);
        a.write(&[7; 200]);
        a.leave(now);
        while !a.gone() {
            a.tick(now);
            while a.out(60000, now).is_some() {}
            if window == 1 && now % (5 * SECOND) == 0 { ack = (ack + 1).min(301); }
            a.input(&Seg { flags: ACK, seq: 501, ack, window, ..Default::default() }, now, &mut vec![]);
            now += SECOND;
            assert!(now < 700 * SECOND, "window {window}");
        }
    }
}
/// A side without room takes nothing but the very next number, and drops the acknowledgement in anything else.
#[test]
fn a_full_reader_still_hears_answers() {
    let ((mut a, _), mut now, mut got) = (joined(), SECOND, vec![]);
    a.input(&Seg { flags: ACK, seq: 501, ack: 101, window: 0, ..Default::default() }, now, &mut got);
    a.write(&[7; 5000]);
    let mut asked = 0;
    for i in 0..60 {
        now += SECOND / 10;
        a.tick(now);
        a.input(&Seg { flags: ACK, seq: 501 + i * 100, ack: 101, window: 0, data: &[1; 100], ..Default::default() }, now, &mut got);
        while let Some(o) = a.out(60000, now) { assert_eq!(o.seq, 101, "{o:?}"); asked += !o.data.is_empty() as u32; }
    }
    assert!(asked > 1 && got.len() == 6000);
}
/// Others ask with an old number and nothing in it whether this side is still there, or has room again.
#[test]
fn a_question_with_an_old_number_is_answered() {
    let ((mut a, _), mut got) = (joined(), vec![]);
    while a.out(60000, 2).is_some() {}
    for _ in 0..3 {
        a.input(&Seg { flags: ACK, seq: 500, ack: 101, window: 60000, ..Default::default() }, 2, &mut got);
        assert_eq!(a.out(60000, 2).map(|o| (o.seq, o.ack, o.data.len())), Some((101, 501, 0)));
        assert!(a.out(60000, 2).is_none());
    }
}
/// The program wrote everything and left. The reader takes a break of five minutes and says all the time that it is there.
#[test]
fn a_break_in_reading_loses_nothing() {
    let ((mut a, _), mut now, mut got) = (joined(), SECOND, vec![]);
    a.write(&[7; 200]);
    a.leave(now);
    while now < 300 * SECOND {
        assert_eq!(a.tick(now).failed, None, "after {} s", now / SECOND);
        while a.out(60000, now).is_some() {}
        a.input(&Seg { flags: ACK, seq: 501, ack: 101, window: 0, ..Default::default() }, now, &mut got);
        now += SECOND;
    }
    a.input(&Seg { flags: ACK, seq: 501, ack: 101, window: 60000, ..Default::default() }, now, &mut got);
    assert_eq!(std::iter::from_fn(|| a.out(60000, now)).map(|o| o.data.len()).sum::<usize>(), 200);
}
/// This reader keeps what comes after a gap, as most do, so hardly anything has to be sent twice.
#[test]
fn one_loss_does_not_send_everything_again_and_again() {
    let ((mut a, _), mut left, mut sent, mut lost) = (joined(), 2_000_000usize, 0, false);
    let (mut next, mut kept, mut way) = (101u32, std::collections::BTreeMap::new(), std::collections::VecDeque::new());
    while (next as usize) < 2_000_101 {
        left -= a.write(&vec![7; left.min(100_000)]);
        while let Some(o) = a.out(60000, 2) { sent += o.data.len(); way.push_back(o); }
        let o = way.pop_front().expect("it waits for a clock");
        if !lost && o.seq > 500_000 { lost = true; continue; }
        kept.insert(o.seq, o.data.len() as u32);
        while let Some((s, n)) = kept.pop_first() { if s > next { kept.insert(s, n); break; } next = next.max(s + n); }
        a.input(&Seg { flags: ACK, seq: 501, ack: next, window: 60000, ..Default::default() }, 2, &mut vec![]);
    }
    assert!(lost && sent < 2_150_000, "{sent}");
}
#[test]
fn any_segment_is_survived() {
    everywhere(|mut d, share| for _ in 0..200_000 / share {
        let (mut a, b) = joined();
        let mut c = if d.one_in(2) { a } else { a = b; a };
        // How much the last segment said there is room for.
        let mut promised = 60_000;
        for _ in 0..12 {
            let near = |d: &mut Dice, n: u32| n.wrapping_add(d.below(5) as u32).wrapping_sub(2);
            let (seq, ack) = (if d.one_in(3) { near(&mut d, 501) } else { near(&mut d, 101) }, if d.one_in(3) { near(&mut d, 501) } else { near(&mut d, 101) });
            let n = d.below(4) as usize;
            let s = Seg { seq, ack, flags: d.next() as u8 & 31, window: [0, 1, 500, 65535][d.below(4) as usize], data: &b"abcd"[..n], ..Default::default() };
            let (mut got, room, now) = (vec![], [0, 1, 60000][d.below(3) as usize], d.below(200) * SECOND);
            match d.below(8) { 0 => { c.write(b"hello"); } 1 => c.finish(), 2 => c.leave(now), 3 if d.one_in(4) => c.abort(), _ => {} }
            c.input(&s, now, &mut got);
            assert!(got.len() <= promised);
            promised -= got.len();
            c.tick(now);
            let mut most = 0;
            while let Some(o) = c.out(room, now) { promised = o.window as usize; most += 1; assert!(most < 20, "it never stops talking"); }
        }
    });
}
