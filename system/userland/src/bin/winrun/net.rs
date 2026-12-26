//! Windows sockets, from Microsoft's Winsock reference. Each function calls the Linux one, with the numbers
//! that differ between the two translated. IPv4 only, like AXIOM itself.
use crate::{api, base::*, kernel::{self, Obj}};
use std::{cell::Cell, net::{Ipv4Addr, Ipv6Addr}, sync::{Arc, Mutex, atomic::Ordering::SeqCst}, time::Duration};
use userland::syscall;

type S = usize;
const BAD: S = usize::MAX;
/// Reading, writing, accepting, connecting and closing, as socket events number them.
const READ: u32 = 1; const WRITE: u32 = 2; const ACCEPT: u32 = 8; const CONNECT: u32 = 16; const CLOSE: u32 = 32;

/// Some programs name these functions by number. These numbers are the same in every Windows.
pub const NUMBERS: &[(u32, &str)] = &[(1, "accept"), (2, "bind"), (3, "closesocket"), (4, "connect"), (5, "getpeername"), (6, "getsockname"), (7, "getsockopt"), (8, "htonl"), (9, "htons"), (10, "ioctlsocket"),
    (11, "inet_addr"), (12, "inet_ntoa"), (13, "listen"), (14, "ntohl"), (15, "ntohs"), (16, "recv"), (17, "recvfrom"), (18, "select"), (19, "send"), (20, "sendto"), (21, "setsockopt"), (22, "shutdown"), (23, "socket"),
    (51, "gethostbyaddr"), (52, "gethostbyname"), (53, "getprotobyname"), (54, "getprotobynumber"), (55, "getservbyname"), (56, "getservbyport"), (57, "gethostname"),
    (111, "WSAGetLastError"), (112, "WSASetLastError"), (115, "WSAStartup"), (116, "WSACleanup"), (151, "__WSAFDIsSet")];

// ---- handles and errors ----
/// A socket's handle holds its Linux file number, far away from the numbers other handles have.
fn handle(fd: i64) -> S { 0x100_0000 | (fd as usize) << 2 }
fn fd(s: S) -> Result<u64, i32> { if s >> 24 == 1 && s & 3 == 0 { Ok((s as u64 & 0xFF_FFFF) >> 2) } else { Err(9) } }
fn windows(e: i32) -> u32 {
    match e { 4 => 10004, 9 | 88 => 10038, 13 | 1 => 10013, 14 => 10014, 22 => 10022, 24 | 23 => 10024, 11 | 115 => 10035, 114 => 10037, 89 => 10039, 90 => 10040, 91 => 10041, 92 => 10042, 93 => 10043, 94 => 10044, 95 => 10045, 97 => 10047,
        98 => 10048, 99 => 10049, 100 => 10050, 101 => 10051, 103 => 10053, 104 => 10054, 32 => 10053, 105 | 12 => 10055, 106 => 10056, 107 => 10057, 110 => 10060, 111 => 10061, 113 => 10065, _ => 10022 }
}
fn call(n: u64, a: [u64; 6]) -> Result<i64, i32> { let r = syscall(n, a); if r < 0 { Err(-r as i32) } else { Ok(r) } }
/// The answer a program gets: what worked, or -1 with the error kept for `WSAGetLastError`.
fn done(r: Result<i64, i32>) -> i32 { match r { Ok(v) => v as i32, Err(e) => { set_error(windows(e)); -1 } } }
fn zero(r: Result<i64, i32>) -> i32 { done(r.map(|_| 0)) }
fn socket_of(r: Result<i64, i32>) -> S { match r { Ok(n) => handle(n), Err(e) => { set_error(windows(e)); BAD } } }
fn option(f: u64, level: u64, what: u64) -> Result<u32, i32> { let (mut v, mut n) = (0u32, 4u32); call(55, [f, level, what, &raw mut v as u64, &raw mut n as u64, 0]).map(|_| v) }
fn set(f: u64, level: u64, what: u64, v: &[u32]) -> Result<i64, i32> { call(54, [f, level, what, v.as_ptr() as u64, v.len() as u64 * 4, 0]) }
fn later(f: u64, on: bool) -> Result<i64, i32> { let v = on as u32; call(16, [f, 0x5421, &raw const v as u64, 0, 0, 0]) }
fn make(family: i32, kind: i32, protocol: i32) -> S {
    let family = match family { 0 | 2 => 2, 23 => 10, _ => 99 };
    let kind = match (kind, protocol) { (0, 17) => 2, (0, _) => 1, (k, _) => k };
    socket_of(call(41, [family, kind as u64 | 0x80000, protocol as u64, 0, 0, 0]))
}
/// Windows hands the listener's way of waiting on to what it accepts. Linux doesn't.
fn take_in(s: S, a: usize, n: *mut i32) -> S {
    let r = fd(s).and_then(|f| {
        let c = call(288, [f, a as u64, n as u64, 0x80000, 0, 0]);
        again(s, ACCEPT);
        if call(72, [f, 3, 0, 0, 0, 0])? & 0x800 != 0 && let Ok(c) = c { later(c as u64, true)?; }
        c
    });
    socket_of(r)
}

// ---- sending and receiving ----
fn message_flags(f: i32) -> u64 { (f & 7) as u64 | if f & 8 != 0 { 0x100 } else { 0 } }
/// Linux says the same when the time is over as when a socket never waits. Windows doesn't.
fn slow(f: u64) -> i32 { if call(72, [f, 3, 0, 0, 0, 0]).is_ok_and(|m| m & 0x800 == 0) { 110 } else { 11 } }
/// `v` is a list of lengths and addresses, as Windows has them.
fn pieces(v: usize, n: u32) -> Vec<[usize; 2]> { (0..n as usize).map(|i| unsafe { [rd::<usize>(v + i * 16 + 8), rd::<u32>(v + i * 16) as usize] }).collect() }
fn put(s: S, v: &[[usize; 2]], flags: i32, to: usize, len: i32) -> Result<i64, i32> {
    let h = [to as u64, if to == 0 { 0 } else { len as u32 as u64 }, v.as_ptr() as u64, v.len() as u64, 0, 0, 0];
    let r = call(46, [fd(s)?, h.as_ptr() as u64, message_flags(flags) | 0x4000, 0, 0, 0]);
    if r == Err(11) { again(s, WRITE); return Err(slow(fd(s)?)); }
    r
}
fn get(s: S, v: &[[usize; 2]], flags: i32, from: usize, len: *mut i32) -> Result<i64, i32> {
    let room = if from == 0 || len.is_null() { 0 } else { unsafe { rd::<u32>(len as usize) as u64 } };
    let mut h = [if room == 0 { 0 } else { from as u64 }, room, v.as_ptr() as u64, v.len() as u64, 0, 0, 0];
    let r = call(47, [fd(s)?, h.as_mut_ptr() as u64, message_flags(flags), 0, 0, 0]);
    again(s, READ);
    let n = match r { Err(111) => return Err(104), Err(11) => return Err(slow(fd(s)?)), r => r? }; // 104 is Windows' word for a message nobody took
    if room > 0 && h[1] as u32 != 0 { unsafe { give(len, h[1] as u32 as i32) } }
    // A message that was cut short is an error here, though the first part of it has arrived.
    if h[6] & 0x20 != 0 { Err(90) } else { Ok(n) }
}
/// The version with a list. Work that goes on after the call isn't there.
fn listed(r: impl FnOnce() -> Result<i64, i32>, n: *mut u32, o: usize) -> i32 { zero(if o != 0 { Err(95) } else { r().inspect(|k| unsafe { give(n, *k as u32) }) }) }

// ---- waiting ----
fn poll(v: &mut [[u32; 2]], ms: i64) -> Result<i64, i32> { let t = [(ms / 1000) as u64, (ms % 1000 * 1_000_000) as u64]; call(271, [v.as_mut_ptr() as u64, v.len() as u64, if ms < 0 { 0 } else { t.as_ptr() as u64 }, 0, 0, 0]) }
fn choose(sets: [usize; 3], t: *const [i32; 2]) -> Result<i64, i32> {
    let list = |p: usize| -> Vec<S> { if p == 0 { vec![] } else { unsafe { (0..rd::<u32>(p).min(4096) as usize).map(|i| rd(p + 8 + i * 8)).collect() } } };
    let all = sets.map(list);
    if all.iter().all(|l| l.is_empty()) { return Err(22); }
    let mut v = vec![];
    for (l, want) in all.iter().zip([1u32, 4, 2]) { for s in l { v.push([fd(*s)? as u32, want]); } }
    // Less than a millisecond is still some time.
    let ms = if t.is_null() { -1 } else { let [s, us] = unsafe { t.read_unaligned() }; s as i64 * 1000 + (us as i64 + 999) / 1000 };
    poll(&mut v, ms)?;
    let (mut at, mut n) = (0, 0);
    for (k, l) in all.iter().enumerate() {
        let mut ready = vec![];
        for s in l {
            let r = v[at][1] >> 16;
            at += 1;
            if r & 0x20 != 0 { return Err(9); }
            // A connection that couldn't be made is a failure and not a way to write.
            let failed = broken(*s, false) != 0 || r & 8 != 0 && call(52, [fd(*s)?, [0u64; 2].as_mut_ptr() as u64, [16u32].as_mut_ptr() as u64, 0, 0, 0]).is_err();
            if match k { 0 => r & 0x19 != 0 && !failed, 1 => r & 0x1C != 0 && !failed, _ => failed || r & 2 != 0 } { ready.push(*s); }
        }
        n += ready.len() as i64;
        if sets[k] != 0 { unsafe { wr(sets[k], ready.len() as u32); for (i, s) in ready.iter().enumerate() { wr(sets[k] + 8 + i * 8, *s); } } }
    }
    Ok(n)
}

/// A socket whose news an event tells of. `armed` is what hasn't been told yet, `news` what the program hasn't asked about.
struct Watch { s: S, event: Arc<Obj>, mask: u32, armed: u32, news: u32, errors: [u32; 10] }
static WATCHES: Mutex<Vec<Watch>> = Mutex::new(Vec::new());
/// The program did something after which this may be told once more.
fn again(s: S, what: u32) { for w in WATCHES.lock().unwrap().iter_mut().filter(|w| w.s == s) { w.armed |= what & w.mask; } }
/// Finding out that a connection failed takes the error from the socket, but the program may still ask for it,
/// even when its event is gone by then.
static BROKEN: Mutex<Vec<(S, u32)>> = Mutex::new(Vec::new());
fn broken(s: S, take: bool) -> u32 { let mut l = BROKEN.lock().unwrap(); let Some(i) = l.iter().position(|b| b.0 == s) else { return 0 }; if take { l.remove(i).1 } else { l[i].1 } }
/// Whether any of these is an event that belongs to a socket.
pub fn watched(o: &[Arc<Obj>]) -> bool { WATCHES.lock().unwrap().iter().any(|w| o.iter().any(|o| Arc::ptr_eq(o, &w.event))) }
fn wants(w: &Watch) -> u32 { (w.armed & (READ | ACCEPT | CLOSE) != 0) as u32 | (w.armed & (WRITE | CONNECT) != 0) as u32 * 4 }
/// Looks at every watched socket and sets the events of those with news. Says whether there was any.
pub fn look() -> bool {
    let mut any = false;
    for w in WATCHES.lock().unwrap().iter_mut() {
        let Ok(f) = fd(w.s) else { continue };
        let mut v = [[f as u32, wants(w)]];
        if w.armed == 0 || poll(&mut v, 0).unwrap_or(0) == 0 { continue; }
        let (r, mut new) = (v[0][1] >> 16, vec![]);
        let peek = || call(45, [f, [0u8].as_mut_ptr() as u64, 1, 0x42, 0, 0]);
        // To Linux, one that never began to connect looks like one that is over.
        if r & 0x18 == 0x10 && peek() == Err(107) { continue; }
        if r & 0x1C != 0 && w.armed & CONNECT != 0 {
            let e = option(f, 1, 4).unwrap_or(0);
            new.push((CONNECT, if e == 0 { 0 } else { windows(e as i32) }));
            if e != 0 { w.armed &= CONNECT; BROKEN.lock().unwrap().push((w.s, e)); }
        }
        if r & 4 != 0 { new.push((WRITE, 0)); }
        if r & 0x19 != 0 {
            if option(f, 1, 30) == Ok(1) { new.push((ACCEPT, 0)); }
            else { new.push(match peek() { Ok(0) if option(f, 1, 3) == Ok(1) => (CLOSE, 0), Ok(_) => (READ, 0), Err(11) => continue, Err(e) => (CLOSE, windows(e)) }); }
        }
        for (bit, e) in new { if w.armed & bit != 0 { any = true; w.armed &= !bit; w.news |= bit; w.errors[bit.trailing_zeros() as usize] = e; if let Obj::Event { on, .. } = &*w.event { on.store(true, SeqCst); } } }
    }
    any
}
/// Waits until a watched socket may have news, but only for a moment: other things can end a wait as well.
/// Says whether one answered.
pub fn doze(most: Duration) -> bool {
    let mut v: Vec<[u32; 2]> = WATCHES.lock().unwrap().iter().filter(|w| wants(w) != 0).filter_map(|w| Some([fd(w.s).ok()? as u32, wants(w)])).collect();
    poll(&mut v, most.as_millis().max(1) as i64).unwrap_or(0) > 0
}
fn select_events(s: S, event: usize, mask: u32) -> Result<i64, i32> {
    let f = fd(s)?;
    let o = if mask != 0 { Some(kernel::obj(event).filter(|o| matches!(**o, Obj::Event { .. })).ok_or(22)?) } else { None };
    later(f, true)?;
    let joined = call(52, [f, [0u64; 2].as_mut_ptr() as u64, [16u32].as_mut_ptr() as u64, 0, 0, 0]).is_ok();
    let mut l = WATCHES.lock().unwrap();
    l.retain(|w| w.s != s);
    if let Some(event) = o { l.push(Watch { s, event, mask, armed: if joined { mask & !CONNECT } else { mask }, news: 0, errors: [0; 10] }); }
    drop(l);
    kernel::changed();
    Ok(0)
}

// ---- names ----
#[repr(C)]
struct Info { flags: i32, family: i32, kind: i32, protocol: i32, len: u32, addr: usize, name: usize, next: usize }
unsafe extern "C" { fn getaddrinfo(n: *const u8, s: *const u8, h: *const Info, r: *mut usize) -> i32; fn freeaddrinfo(r: usize); }
/// What Linux finds, as a list the way Windows has it: the name comes before the address.
fn find(name: Option<String>, service: Option<String>, hints: usize, out: *mut usize, wide_name: bool) -> i32 {
    unsafe {
        give(out, 0);
        let h: [i32; 4] = if hints == 0 { [0; 4] } else { rd(hints) };
        if !matches!(h[1], 0 | 2 | 23) { return 10047; }
        if h[1] == 23 { return 11001; }
        let want = Info { flags: h[0] & 7 | if h[0] & 8 != 0 { 0x400 } else { 0 }, family: 2, kind: if h[2] == 0 { 1 } else { h[2] }, protocol: h[3], len: 0, addr: 0, name: 0, next: 0 };
        // To Windows an empty name is this computer.
        let name = name.map(|n| if n.is_empty() { "localhost".into() } else { n });
        let (n, s) = (name.map(|n| userland::cstr(&n)), service.filter(|s| !s.is_empty()).map(|n| userland::cstr(&n)));
        let (p, mut r) = (|c: &Option<Vec<u8>>| c.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()), 0usize);
        let e = getaddrinfo(p(&n), p(&s), &want, &mut r);
        if e != 0 { return match e { -3 => 11002, -4 => 11003, -6 => 10047, -7 => 10044, -8 => 10109, -10 => 8, -1 => 10022, _ => 11001 }; }
        let (mut at, mut last) = (r, out);
        while at != 0 {
            let i = &*(at as *const Info);
            let text = if i.name == 0 { None } else { Some(astr(i.name as A)) };
            let bytes = text.map_or(vec![], |t| if wide_name { wide(&t).iter().flat_map(|c| c.to_le_bytes()).collect() } else { [t.as_bytes(), &[0]].concat() });
            let m = libc::calloc(1, 64 + bytes.len()) as usize;
            if m == 0 { break; }
            wr(m, [i.flags & 7, 2, h[2], if h[2] == 0 { h[3] } else { i.protocol }]);
            wr(m + 16, 16usize);
            if !bytes.is_empty() { std::ptr::copy_nonoverlapping(bytes.as_ptr(), (m + 64) as *mut u8, bytes.len()); wr(m + 24, m + 64); }
            wr(m + 32, m + 48);
            std::ptr::copy_nonoverlapping(i.addr as *const u8, (m + 48) as *mut u8, 16);
            wr(last as usize, m);
            last = (m + 40) as *mut usize;
            at = i.next;
        }
        freeaddrinfo(r);
        0
    }
}
fn let_go(mut p: usize) { while p != 0 { unsafe { let next = rd(p + 40); libc::free(p as _); p = next; } } }
/// The words of the first line in one of the lists in /etc that fits.
fn entry(file: &str, fits: impl Fn(&[&str]) -> bool) -> Option<Vec<String>> {
    std::fs::read_to_string(file).ok()?.lines().map(|l| l.split('#').next().unwrap().split_whitespace().collect::<Vec<_>>()).find(|w| w.len() > 1 && fits(w)).map(|w| w.iter().map(|s| s.to_string()).collect())
}
fn service(fits: impl Fn(&[&str], &str, &str) -> bool) -> Option<(String, u16, String)> {
    let w = entry("/etc/services", |w| w[1].split_once('/').is_some_and(|(n, p)| fits(w, n, p)))?;
    let (n, p) = w[1].split_once('/')?;
    Some((w[0].clone(), n.parse().ok()?, p.into()))
}
thread_local! { static ANSWER: Cell<usize> = const { Cell::new(0) }; }
/// The old functions answer with memory that stays until the thread asks the next time: a name, no other names,
/// and what `f` adds behind. The first 64 bytes are for the answer itself.
fn old(name: &str, f: impl FnOnce(usize)) -> usize {
    let b = name.as_bytes();
    let b = &b[..b.len().min(400)];
    let m = ANSWER.with(|a| { if a.get() == 0 { a.set(unsafe { libc::calloc(1, 1024) } as usize); } a.get() });
    unsafe {
        std::ptr::write_bytes(m as *mut u8, 0, 1024);
        std::ptr::copy_nonoverlapping(b.as_ptr(), (m + 512) as *mut u8, b.len());
        (wr(m, m + 512), wr(m + 8, m + 64));
    }
    f(m);
    m
}
fn missed() -> usize { set_error(11001); 0 }
fn host(name: &str, list: &[[u8; 4]]) -> usize {
    old(name, |m| unsafe {
        (wr(m + 16, [2u16, 4]), wr(m + 24, m + 72));
        for (i, a) in list.iter().take(16).enumerate() { (wr(m + 72 + i * 8, m + 256 + i * 4), wr(m + 256 + i * 4, *a)); }
    })
}
fn known_protocol(name: &str, n: i32) -> usize { let e = entry("/etc/protocols", |w| w[0].eq_ignore_ascii_case(name) || w[1].parse() == Ok(n)); match e { Some(w) => old(&w[0], |m| unsafe { wr(m + 16, w[1].parse::<u16>().unwrap_or(0)) }), None => { set_error(11004); 0 } } }
fn known_service(s: Option<(String, u16, String)>) -> usize { match s { Some((n, port, p)) => old(&n, |m| unsafe { (wr(m + 16, m + 960), wr(m + 24, port.to_be())); std::ptr::copy_nonoverlapping(p.as_ptr(), (m + 960) as *mut u8, p.len().min(60)); }), None => { set_error(11004); 0 } } }
fn text_of(family: i32, a: usize) -> Option<String> { unsafe { match family { 2 => Some(Ipv4Addr::from(rd::<[u8; 4]>(a)).to_string()), 23 => Some(Ipv6Addr::from(rd::<[u8; 16]>(a)).to_string()), _ => { set_error(10047); None } } } }
fn read_address(family: i32, s: &str, out: usize) -> i32 {
    unsafe { match family {
        2 => s.parse::<Ipv4Addr>().map_or(0, |a| { wr(out, a.octets()); 1 }),
        23 => s.parse::<Ipv6Addr>().map_or(0, |a| { wr(out, a.octets()); 1 }),
        _ => { set_error(10047); -1 }
    } }
}
/// The name and the service of an address, as far as they are wanted.
fn describe(a: usize, len: i32, name: bool, port: bool, flags: i32) -> Result<(String, String), i32> {
    if a == 0 || len < 16 { return Err(10014); }
    let (family, p, ip) = unsafe { (rd::<u16>(a), u16::from_be(rd(a + 2)), rd::<[u8; 4]>(a + 4)) };
    if family != 2 { return Err(10047); }
    let ip = Ipv4Addr::from(ip).to_string();
    let known = if name && flags & 2 == 0 { entry("/etc/hosts", |w| w[0] == ip).map(|w| w[1].clone()) } else { None };
    if name && known.is_none() && flags & 4 != 0 { return Err(11001); }
    let kind = if flags & 16 != 0 { "udp" } else { "tcp" };
    let s = if port && flags & 8 == 0 { service(|_, n, k| k == kind && n.parse() == Ok(p)).map(|s| s.0) } else { None };
    Ok((known.unwrap_or(ip), s.unwrap_or(p.to_string())))
}

// ---- options ----
/// Linux's level and number for one of Windows'. None: there is nothing like it.
fn linux(level: i32, what: i32) -> Option<(u64, u64)> {
    Some(match (level, what) {
        (0xFFFF, 2) => (1, 30), (0xFFFF, 4) => (1, 2), (0xFFFF, 8) => (1, 9), (0xFFFF, 0x20) => (1, 6), (0xFFFF, 0x80) => (1, 13), (0xFFFF, 0x1001) => (1, 7), (0xFFFF, 0x1002) => (1, 8),
        (0xFFFF, 0x1005) => (1, 21), (0xFFFF, 0x1006) => (1, 20), (0xFFFF, 0x1007) => (1, 4), (0xFFFF, 0x1008) => (1, 3),
        (6, 1) => (6, 1), (6, 3) => (6, 4), (6, 4) => (6, 2), (6, 16) => (6, 6), (6, 17) => (6, 5), (0, 3) => (0, 1), (0, 4) => (0, 2),
        _ => return None,
    })
}
fn set_option(s: S, level: i32, what: i32, p: usize, len: i32) -> Result<i64, i32> {
    let f = fd(s)?;
    // Nobody shares an address here unless both ask for it, so asking for it alone changes nothing.
    if (level, what) == (0xFFFF, !4) { return Ok(0); }
    let to = linux(level, what).ok_or(92)?;
    if p == 0 { return Err(14); }
    let v = unsafe { match len { 1 => rd::<u8>(p) as u32, 2 | 3 => return Err(14), 4.. => rd::<u32>(p), _ => return Err(14) } };
    match to {
        (1, 13) => set(f, 1, 13, &[v & 0xFFFF, v >> 16]),
        (1, 20 | 21) => { let t = [v as u64 / 1000, v as u64 % 1000 * 1000]; call(54, [f, 1, to.1, t.as_ptr() as u64, 16, 0]) }
        // On Linux this would also let others in after the program ended, which Windows always does.
        (l, w) => set(f, l, w, &[v]),
    }
}
fn get_option(s: S, level: i32, what: i32, p: usize, len: *mut i32) -> Result<i64, i32> {
    let f = fd(s)?;
    let from = linux(level, what).ok_or(92)?;
    if p == 0 || len.is_null() { return Err(14); }
    let v = match from {
        (1, 13) => { let (mut v, mut n) = ([0u32; 2], 8u32); call(55, [f, 1, 13, v.as_mut_ptr() as u64, &raw mut n as u64, 0])?; v[0] | v[1].min(0xFFFF) << 16 }
        (1, 20 | 21) => { let (mut t, mut n) = ([0u64; 2], 16u32); call(55, [f, 1, from.1, t.as_mut_ptr() as u64, &raw mut n as u64, 0])?; (t[0] * 1000 + t[1] / 1000) as u32 }
        (1, 4) => match option(f, 1, 4)?.max(broken(s, true)) { 0 => 0, e => windows(e as i32) },
        (l, w) => option(f, l, w)?,
    };
    unsafe {
        let room = rd::<i32>(len as usize);
        if room < 1 { return Err(14); }
        if room < 4 { (wr(p, v as u8), wr(len as usize, 1i32)); } else { (wr(p, v), wr(len as usize, 4i32)); }
    }
    Ok(0)
}
fn control(s: S, what: u32, p: *mut u32) -> Result<i64, i32> {
    let f = fd(s)?;
    if p.is_null() { return Err(14); }
    match what {
        // A socket with an event never waits.
        0x8004_667E => { let on = unsafe { *p } != 0; if !on && WATCHES.lock().unwrap().iter().any(|w| w.s == s) { return Err(22); } later(f, on) }
        0x4004_667F => call(16, [f, 0x541B, p as u64, 0, 0, 0]),
        _ => Err(95),
    }
}

api! {
    WSAStartup(v: u32, d: usize) -> i32 {
        if v & 0xFF == 0 { return 10092; }
        // The newest there is, or the one the program knows if that is older.
        let v = if v & 0xFF >= 2 { 0x0202 } else { v as u16 };
        std::ptr::write_bytes(d as *mut u8, 0, 408);
        wr(d, [v, 0x0202u16]);
        for (at, t) in [(16, "AXIOM"), (273, "Running")] { std::ptr::copy_nonoverlapping(t.as_ptr(), (d + at) as *mut u8, t.len()); }
        0
    }
    WSACleanup() -> i32 { 0 }
    WSAGetLastError() -> i32 { last_error() as i32 }
    WSASetLastError(e: i32) { set_error(e as u32) }
    WSAEnumProtocolsW(p: usize, b: usize, n: *mut u32) -> i32 { 0 }

    socket(a: i32, t: i32, p: i32) -> usize { make(a, t, p) }
    WSASocketW(a: i32, t: i32, p: i32, i: usize, g: u32, f: u32) -> usize { if i != 0 { set_error(10045); return BAD; } make(a, t, p) }
    WSASocketA(a: i32, t: i32, p: i32, i: usize, g: u32, f: u32) -> usize { WSASocketW(a, t, p, i, g, f) }
    closesocket(s: S) -> i32 { broken(s, true); WATCHES.lock().unwrap().retain(|w| w.s != s); zero(fd(s).and_then(|f| { option(f, 1, 3)?; call(3, [f, 0, 0, 0, 0, 0]) })) }
    bind(s: S, a: usize, n: i32) -> i32 { zero(fd(s).and_then(|f| call(49, [f, a as u64, n as u64, 0, 0, 0]))) }
    listen(s: S, n: i32) -> i32 { zero(fd(s).and_then(|f| call(50, [f, n as u64, 0, 0, 0, 0]))) }
    accept(s: S, a: usize, n: *mut i32) -> usize { take_in(s, a, n) }
    WSAAccept(s: S, a: usize, n: *mut i32, f: usize, d: usize) -> usize { if f != 0 { set_error(10045); return BAD; } take_in(s, a, n) }
    connect(s: S, a: usize, n: i32) -> i32 { broken(s, true); again(s, CONNECT | WRITE); zero(fd(s).and_then(|f| call(42, [f, a as u64, n as u64, 0, 0, 0]))) }
    WSAConnect(s: S, a: usize, n: i32, i: usize, o: usize, q: usize, g: usize) -> i32 { connect(s, a, n) }
    shutdown(s: S, how: i32) -> i32 { zero(fd(s).and_then(|f| call(48, [f, how as u64, 0, 0, 0, 0]))) }
    getsockname(s: S, a: usize, n: usize) -> i32 {
        // Windows has no name to tell before there is one.
        let r = zero(fd(s).and_then(|f| call(51, [f, a as u64, n as u64, 0, 0, 0])));
        if r == 0 && rd::<u16>(a + 2) == 0 { set_error(10022); return -1; }
        r
    }
    getpeername(s: S, a: usize, n: usize) -> i32 { zero(fd(s).and_then(|f| call(52, [f, a as u64, n as u64, 0, 0, 0]))) }
    setsockopt(s: S, l: i32, o: i32, p: usize, n: i32) -> i32 { zero(set_option(s, l, o, p, n)) }
    getsockopt(s: S, l: i32, o: i32, p: usize, n: *mut i32) -> i32 { zero(get_option(s, l, o, p, n)) }
    ioctlsocket(s: S, c: u32, p: *mut u32) -> i32 { zero(control(s, c, p)) }
    WSAIoctl(s: S, c: u32, i: usize, n: u32, o: usize, m: u32, got: *mut u32, ov: usize, f: usize) -> i32 {
        give(got, 0);
        if ov != 0 { set_error(10045); return -1; }
        // How often to ask whether the other side is still there: on or off, and two times in milliseconds.
        if c == 0x9800_0004 && n >= 12 {
            let [on, first, next]: [u32; 3] = rd(i);
            return zero(fd(s).and_then(|f| { set(f, 1, 9, &[(on != 0) as u32])?; if on == 0 { return Ok(0); } set(f, 6, 4, &[(first / 1000).max(1)])?; set(f, 6, 5, &[(next / 1000).max(1)]) }));
        }
        if c == 0x4004_667F && m >= 4 { give(got, 4); return zero(control(s, c, o as _)); }
        zero(if c == 0x8004_667E && n >= 4 { control(s, c, i as _) } else { Err(95) })
    }

    send(s: S, b: usize, n: i32, f: i32) -> i32 { done(put(s, &[[b, n as usize]], f, 0, 0)) }
    sendto(s: S, b: usize, n: i32, f: i32, a: usize, l: i32) -> i32 { done(put(s, &[[b, n as usize]], f, a, l)) }
    recv(s: S, b: usize, n: i32, f: i32) -> i32 { done(get(s, &[[b, n as usize]], f, 0, std::ptr::null_mut())) }
    recvfrom(s: S, b: usize, n: i32, f: i32, a: usize, l: *mut i32) -> i32 { done(get(s, &[[b, n as usize]], f, a, l)) }
    WSASend(s: S, v: usize, k: u32, n: *mut u32, f: u32, o: usize, c: usize) -> i32 { listed(|| put(s, &pieces(v, k), f as i32, 0, 0), n, o) }
    WSASendTo(s: S, v: usize, k: u32, n: *mut u32, f: u32, a: usize, l: i32, o: usize, c: usize) -> i32 { listed(|| put(s, &pieces(v, k), f as i32, a, l), n, o) }
    WSARecv(s: S, v: usize, k: u32, n: *mut u32, f: *mut u32, o: usize, c: usize) -> i32 { listed(|| get(s, &pieces(v, k), if f.is_null() { 0 } else { *f as i32 }, 0, std::ptr::null_mut()), n, o) }
    WSARecvFrom(s: S, v: usize, k: u32, n: *mut u32, f: *mut u32, a: usize, l: *mut i32, o: usize, c: usize) -> i32 { listed(|| get(s, &pieces(v, k), if f.is_null() { 0 } else { *f as i32 }, a, l), n, o) }

    select(n: i32, r: usize, w: usize, e: usize, t: *const [i32; 2]) -> i32 { done(choose([r, w, e], t)) }
    __WSAFDIsSet(s: S, p: usize) -> i32 { (0..rd::<u32>(p) as usize).any(|i| rd::<S>(p + 8 + i * 8) == s) as i32 }
    WSAPoll(p: usize, n: u32, ms: i32) -> i32 {
        let at = |i: usize| p + i * 16;
        let mut v: Vec<[u32; 2]> = (0..n as usize).map(|i| { let want = rd::<u16>(at(i) + 8) as u32; [fd(rd(at(i))).map_or(u32::MAX, |f| f as u32), (want & 0x300 != 0) as u32 * 0x2001 | (want & 0x10 != 0) as u32 * 4] }).collect();
        // One that isn't a socket is an answer by itself.
        let wrong = (0..n as usize).any(|i| v[i][0] == u32::MAX && rd::<S>(at(i)) != BAD);
        if let Err(e) = poll(&mut v, if wrong { 0 } else { ms as i64 }) { return done(Err(e)); }
        let mut k = 0;
        for (i, v) in v.iter().enumerate() {
            let r = v[1] >> 16;
            let r = if v[0] == u32::MAX && rd::<S>(at(i)) != BAD { 4 } else { (r & 1 != 0) as u16 * 0x100 & rd::<u16>(at(i) + 8) | (r & 4 != 0) as u16 * 0x10 | (r & 8 != 0) as u16 | (r & 0x2010 != 0) as u16 * 2 | (r & 0x20 != 0) as u16 * 4 };
            wr(at(i) + 10, r);
            k += (r != 0) as i32;
        }
        k
    }
    WSACreateEvent() -> usize { kernel::CreateEventW(0, 1, 0, std::ptr::null()) }
    WSACloseEvent(h: usize) -> i32 { kernel::CloseHandle(h) }
    WSASetEvent(h: usize) -> i32 { kernel::SetEvent(h) }
    WSAResetEvent(h: usize) -> i32 { kernel::ResetEvent(h) }
    WSAWaitForMultipleEvents(n: u32, h: *const usize, all: i32, ms: u32, alert: i32) -> u32 { kernel::WaitForMultipleObjects(n, h, all, ms) }
    WSAEventSelect(s: S, h: usize, mask: i32) -> i32 { zero(select_events(s, h, mask as u32 & (READ | WRITE | ACCEPT | CONNECT | CLOSE))) }
    WSAEnumNetworkEvents(s: S, h: usize, out: usize) -> i32 {
        if let Err(e) = fd(s) { return done(Err(e)); }
        look();
        std::ptr::write_bytes(out as *mut u8, 0, 44);
        if h != 0 { kernel::ResetEvent(h); }
        if let Some(w) = WATCHES.lock().unwrap().iter_mut().find(|w| w.s == s) { wr(out, std::mem::take(&mut w.news)); wr(out + 4, std::mem::take(&mut w.errors)); }
        0
    }

    getaddrinfo_(n: A, s: A, h: usize, r: *mut usize) -> i32 { let t = |p: A| (!p.is_null()).then(|| astr(p)); let e = find(t(n), t(s), h, r, false); set_error(e as u32); e }
    freeaddrinfo_(r: usize) { let_go(r) }
    GetAddrInfoW(n: W, s: W, h: usize, r: *mut usize) -> i32 { let t = |p: W| (!p.is_null()).then(|| wstr(p)); let e = find(t(n), t(s), h, r, true); set_error(e as u32); e }
    FreeAddrInfoW(r: usize) { let_go(r) }
    getnameinfo(a: usize, l: i32, n: *mut u8, nl: u32, s: *mut u8, sl: u32, f: i32) -> i32 {
        match describe(a, l, !n.is_null() && nl > 0, !s.is_null() && sl > 0, f) {
            Ok((x, y)) => { for (t, p, room) in [(x, n, nl), (y, s, sl)] { if !p.is_null() && room > 0 && out_a(&t, p, room) > t.len() as u32 { set_error(122); return 122; } } 0 }
            Err(e) => { set_error(e as u32); e }
        }
    }
    GetNameInfoW(a: usize, l: i32, n: *mut u16, nl: u32, s: *mut u16, sl: u32, f: i32) -> i32 {
        match describe(a, l, !n.is_null() && nl > 0, !s.is_null() && sl > 0, f) {
            Ok((x, y)) => { for (t, p, room) in [(x, n, nl), (y, s, sl)] { if !p.is_null() && room > 0 && out_w(&t, p, room) > t.len() as u32 { set_error(122); return 122; } } 0 }
            Err(e) => { set_error(e as u32); e }
        }
    }
    gethostname(p: *mut u8, n: i32) -> i32 { let h = std::fs::read_to_string("/etc/hostname").unwrap_or("axiom".into()); if out_a(h.trim(), p, n as u32) > h.trim().len() as u32 { set_error(10014); return -1; } 0 }
    GetHostNameW(p: *mut u16, n: i32) -> i32 { let h = std::fs::read_to_string("/etc/hostname").unwrap_or("axiom".into()); if out_w(h.trim(), p, n as u32) > h.trim().len() as u32 { set_error(10014); return -1; } 0 }
    gethostbyname(n: A) -> usize {
        let name = if n.is_null() || *n == 0 { "localhost".into() } else { astr(n) };
        let mut r = 0usize;
        let e = find(Some(name.clone()), None, 0, &mut r, false);
        if e != 0 { set_error(e as u32); return 0; }
        let (mut list, mut p) = (vec![], r);
        while p != 0 { list.push(rd::<[u8; 4]>(p + 52)); p = rd(p + 40); }
        let_go(r);
        host(&name, &list)
    }
    gethostbyaddr(a: usize, n: i32, t: i32) -> usize {
        if t != 2 || n != 4 { set_error(10047); return 0; }
        let ip: [u8; 4] = rd(a);
        match entry("/etc/hosts", |w| w[0] == Ipv4Addr::from(ip).to_string()) { Some(w) => host(&w[1], &[ip]), None => missed() }
    }
    getprotobyname(n: A) -> usize { known_protocol(&astr(n), -1) }
    getprotobynumber(n: i32) -> usize { known_protocol("", n) }
    getservbyname(n: A, p: A) -> usize { let (n, p) = (astr(n), astr(p)); known_service(service(|w, _, k| (w[0] == n || w[2..].contains(&&n[..])) && (p.is_empty() || p == k))) }
    getservbyport(port: i32, p: A) -> usize { let p = astr(p); known_service(service(|_, n, k| n.parse() == Ok(u16::from_be(port as u16)) && (p.is_empty() || p == k))) }

    htonl(n: u32) -> u32 { n.to_be() }
    ntohl(n: u32) -> u32 { n.to_be() }
    htons(n: u16) -> u16 { n.to_be() }
    ntohs(n: u16) -> u16 { n.to_be() }
    WSAHtonl(s: S, n: u32, o: *mut u32) -> i32 { give(o, n.to_be()); 0 }
    WSAHtons(s: S, n: u16, o: *mut u16) -> i32 { give(o, n.to_be()); 0 }
    WSANtohl(s: S, n: u32, o: *mut u32) -> i32 { give(o, n.to_be()); 0 }
    WSANtohs(s: S, n: u16, o: *mut u16) -> i32 { give(o, n.to_be()); 0 }
    inet_addr(p: A) -> u32 { astr(p).trim().parse::<Ipv4Addr>().map_or(u32::MAX, |a| u32::from_ne_bytes(a.octets())) }
    inet_ntoa(a: u32) -> usize { let t = Ipv4Addr::from(a.to_ne_bytes()).to_string(); old(&t, |_| {}) + 512 }
    inet_pton(f: i32, s: A, o: usize) -> i32 { read_address(f, &astr(s), o) }
    InetPtonW(f: i32, s: W, o: usize) -> i32 { read_address(f, &wstr(s), o) }
    inet_ntop(f: i32, a: usize, p: *mut u8, n: usize) -> usize { let Some(t) = text_of(f, a) else { return 0 }; if out_a(&t, p, n as u32) > t.len() as u32 { set_error(87); return 0; } p as usize }
    InetNtopW(f: i32, a: usize, p: *mut u16, n: usize) -> usize { let Some(t) = text_of(f, a) else { return 0 }; if out_w(&t, p, n as u32) > t.len() as u32 { set_error(87); return 0; } p as usize }
    if_nametoindex(n: A) -> u32 { 0 }
    // Names in other alphabets have to be rewritten for the network, which AXIOM can't do yet. Ordinary ones stay as they are.
    IdnToAscii(f: u32, s: W, n: i32, d: *mut u16, room: i32) -> i32 { plain(s, n, d, room) }
    IdnToUnicode(f: u32, s: W, n: i32, d: *mut u16, room: i32) -> i32 { plain(s, n, d, room) }
}
unsafe fn plain(s: W, n: i32, d: *mut u16, room: i32) -> i32 {
    unsafe {
        let t = std::slice::from_raw_parts(s, if n < 0 { wlen(s) + 1 } else { n as usize });
        if t.iter().any(|c| *c > 127) { set_error(123); return 0; }
        if room > 0 { if (room as usize) < t.len() { set_error(122); return 0; } std::ptr::copy_nonoverlapping(t.as_ptr(), d, t.len()); }
        t.len() as i32
    }
}
/// The two names that the Linux functions above have as well.
fn more() -> Vec<(&'static str, usize)> { vec![("getaddrinfo", getaddrinfo_ as *const () as usize), ("freeaddrinfo", freeaddrinfo_ as *const () as usize)] }
