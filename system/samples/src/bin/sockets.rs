//! Windows sockets, used the way Windows programs do. Half of the functions are asked for by number and not
//! by name, as many programs do. What it prints follows from Microsoft's description of each function.
#![no_std]
#![no_main]
use core::{fmt::{self, Write}, ptr::{null, null_mut}};
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetStdHandle(n: u32) -> usize;
    fn WriteFile(h: usize, p: *const u8, n: u32, done: *mut u32, o: usize) -> i32;
    fn ExitProcess(c: u32) -> !;
}
#[link(name = "ws2_32", kind = "raw-dylib")]
unsafe extern "system" {
    #[link_ordinal(1)] fn accept(s: usize, a: *mut Place, n: *mut i32) -> usize;
    #[link_ordinal(2)] fn bind(s: usize, a: *const Place, n: i32) -> i32;
    #[link_ordinal(3)] fn closesocket(s: usize) -> i32;
    #[link_ordinal(4)] fn connect(s: usize, a: *const Place, n: i32) -> i32;
    #[link_ordinal(6)] fn getsockname(s: usize, a: *mut Place, n: *mut i32) -> i32;
    #[link_ordinal(7)] fn getsockopt(s: usize, l: i32, o: i32, v: *mut u32, n: *mut i32) -> i32;
    #[link_ordinal(9)] fn htons(n: u16) -> u16;
    #[link_ordinal(13)] fn listen(s: usize, n: i32) -> i32;
    #[link_ordinal(16)] fn recv(s: usize, b: *mut u8, n: i32, f: i32) -> i32;
    #[link_ordinal(18)] fn select(n: i32, r: *mut Set, w: *mut Set, e: *mut Set, t: *const [i32; 2]) -> i32;
    #[link_ordinal(19)] fn send(s: usize, b: *const u8, n: i32, f: i32) -> i32;
    #[link_ordinal(23)] fn socket(a: i32, t: i32, p: i32) -> usize;
    #[link_ordinal(111)] fn WSAGetLastError() -> i32;
    #[link_ordinal(115)] fn WSAStartup(v: u16, d: *mut u16) -> i32;
    #[link_ordinal(151)] fn __WSAFDIsSet(s: usize, l: *const Set) -> i32;
    fn setsockopt(s: usize, l: i32, o: i32, v: *const u32, n: i32) -> i32;
    fn ioctlsocket(s: usize, c: u32, v: *mut u32) -> i32;
    fn shutdown(s: usize, how: i32) -> i32;
    fn WSASend(s: usize, v: *const Part, n: u32, done: *mut u32, f: u32, o: usize, c: usize) -> i32;
    fn WSARecv(s: usize, v: *const Part, n: u32, done: *mut u32, f: *mut u32, o: usize, c: usize) -> i32;
    fn WSACreateEvent() -> usize;
    fn WSAEventSelect(s: usize, e: usize, what: i32) -> i32;
    fn WSAEnumNetworkEvents(s: usize, e: usize, out: *mut News) -> i32;
    fn WSAWaitForMultipleEvents(n: u32, e: *const usize, all: i32, ms: u32, alert: i32) -> u32;
    fn getaddrinfo(n: *const u8, s: *const u8, h: *const Info, r: *mut *const Info) -> i32;
    fn freeaddrinfo(r: *const Info);
    fn inet_ntop(f: i32, a: *const [u8; 4], b: *mut u8, n: usize) -> *const u8;
}
#[repr(C)] #[derive(Clone, Copy)] struct Place { family: u16, port: u16, ip: [u8; 4], zero: [u8; 8] }
#[repr(C)] struct Set { n: u32, list: [usize; 64] }
#[repr(C)] struct Part { len: u32, at: *mut u8 }
#[repr(C)] struct News { what: i32, errors: [i32; 10] }
#[repr(C)] struct Info { flags: i32, family: i32, kind: i32, protocol: i32, len: usize, name: *const u8, addr: *const Place, next: *const Info }
struct Out;
impl Write for Out { fn write_str(&mut self, s: &str) -> fmt::Result { let mut n = 0; unsafe { WriteFile(GetStdHandle(-11i32 as u32), s.as_ptr(), s.len() as u32, &mut n, 0) }; Ok(()) } }
macro_rules! say { ($($t:tt)*) => { let _ = writeln!(Out, $($t)*); } }
const NONE: usize = usize::MAX;
fn text(b: &[u8], n: i32) -> &str { core::str::from_utf8(&b[..n.max(0) as usize]).unwrap_or("?") }

#[unsafe(no_mangle)]
extern "system" fn start() -> ! {
    unsafe {
        let mut about = [0u16; 256];
        say!("before it starts: {}, version {:x}", WSAStartup(0x0202, about.as_mut_ptr()), about[0]);
        let error = |r: i32| if r < 0 { -WSAGetLastError() } else { r };
        let at = |port: u16| Place { family: 2, port, ip: [127, 0, 0, 1], zero: [0; 8] };
        let own = |s: usize| { let (mut p, mut n) = (at(0), 16); getsockname(s, &mut p, &mut n); p };
        let new = |kind: i32| { let s = socket(2, kind, 0); bind(s, &at(0), 16); s };
        let failed = |s: usize| { let (mut v, mut n) = (9u32, 4); getsockopt(s, 0xFFFF, 0x1007, &mut v, &mut n); v };
        let set = |s: usize| { let mut l = Set { n: 1, list: [0; 64] }; l.list[0] = s; l };
        // Which of the three lists the socket is in after waiting.
        let ready = |s: usize, ms: i32| { let (mut r, mut w, mut e) = (set(s), set(s), set(s)); let n = select(0, &mut r, &mut w, &mut e, &[ms / 1000, ms % 1000 * 1000]); (n, __WSAFDIsSet(s, &r), __WSAFDIsSet(s, &w), __WSAFDIsSet(s, &e)) };
        let mut b = [0u8; 64];

        let l = new(1);
        say!("turned around: {:x}, a listener: {}, nothing to accept: {:?}", htons(0x1234), listen(l, 5), ready(l, 1));
        let mut on = 1u32;
        let c = socket(2, 1, 6);
        ioctlsocket(c, 0x8004_667E, &mut on);
        say!("connecting without waiting: {}, then {:?}, error {}", error(connect(c, &own(l), 16)), ready(c, 2000), failed(c));
        let a = accept(l, null_mut(), null_mut());
        say!("accepted: {}, sent: {}, nothing yet: {}", a != NONE, send(c, b"hello".as_ptr(), 5, 0), error(recv(c, b.as_mut_ptr(), 64, 0)));
        let n = recv(a, b.as_mut_ptr(), 64, 0);
        say!("received: {n} {:?}", text(&b, n));
        let (mut one, mut two) = (*b"in two ", *b"parts");
        let mut n = 0;
        let r = WSASend(a, [Part { len: 7, at: one.as_mut_ptr() }, Part { len: 5, at: two.as_mut_ptr() }].as_ptr(), 2, &mut n, 0, 0, 0);
        say!("sent from two places: {r} {n}, can be read: {:?}", ready(c, 2000));
        let (x, y) = b.split_at_mut(4);
        let r = WSARecv(c, [Part { len: 4, at: x.as_mut_ptr() }, Part { len: 60, at: y.as_mut_ptr() }].as_ptr(), 2, &mut n, &mut 0, 0, 0);
        say!("received in two places: {r} {n} {:?}", text(&b, n as i32));
        // A socket that waits, but not for ever.
        setsockopt(a, 0xFFFF, 0x1006, &30, 4);
        say!("waited long enough: {}", error(recv(a, b.as_mut_ptr(), 64, 0)));

        let dead = new(1);
        let to = own(dead);
        closesocket(dead);
        let s = socket(2, 1, 0);
        say!("nobody there: {}", error(connect(s, &to, 16)));
        closesocket(s);
        let s = socket(2, 1, 0);
        ioctlsocket(s, 0x8004_667E, &mut on);
        say!("the same without waiting: {}, then {:?}, error {}", error(connect(s, &to, 16)), ready(s, 2000), failed(s));
        say!("closed: {}, closed again: {}, in use: {}", closesocket(s), error(closesocket(s)), error(bind(socket(2, 1, 0), &own(l), 16)));

        // Events. Each kind of news is told once, until the program does something about it.
        let news = |s: usize, e: usize, ms: u32| { let w = WSAWaitForMultipleEvents(1, &e, 0, ms, 0); let mut n = News { what: 0, errors: [0; 10] }; WSAEnumNetworkEvents(s, e, &mut n); (w, n.what, n.errors[4], n.errors[5]) };
        let (el, ec) = (WSACreateEvent(), WSACreateEvent());
        let c2 = socket(2, 1, 0);
        say!("events: {} {}, nothing: {:?}", WSAEventSelect(l, el, 8), WSAEventSelect(c2, ec, 1 | 2 | 16 | 32), news(l, el, 20));
        say!("connecting: {}", error(connect(c2, &own(l), 16)));
        say!("someone wants in: {:?}, connected: {:?}, once: {:?}", news(l, el, 2000), news(c2, ec, 2000), news(c2, ec, 20));
        let a2 = accept(l, null_mut(), null_mut());
        // What a listener hands out never waits either, once it has an event.
        say!("what it accepted: {}", error(recv(a2, b.as_mut_ptr(), 64, 0)));
        send(a2, b"abcdef".as_ptr(), 6, 0);
        let first = news(c2, ec, 2000);
        say!("bytes: {first:?}, once: {:?}, some read: {}, the rest: {:?}", news(c2, ec, 20), recv(c2, b.as_mut_ptr(), 2, 0), news(c2, ec, 2000));
        let n = recv(c2, b.as_mut_ptr(), 64, 0);
        shutdown(a2, 1);
        say!("{n} more, then the end: {:?}, {}", news(c2, ec, 2000), recv(c2, b.as_mut_ptr(), 64, 0));
        let c3 = socket(2, 1, 0);
        WSAEventSelect(c3, ec, 16);
        connect(c3, &to, 16);
        // The socket still knows why, without its event too.
        say!("nobody there: {:?}, no event: {}, then {:?}, error {}, once: {}", news(c3, ec, 2000), WSAEventSelect(c3, 0, 0), ready(c3, 1), failed(c3), failed(c3));

        let (u, v) = (new(2), new(2));
        connect(u, &own(v), 16);
        send(u, b"too long for that".as_ptr(), 17, 0);
        say!("a message cut short: {} {:?}", error(recv(v, b.as_mut_ptr(), 3, 0)), text(&b, 3));
        let mut r = null();
        let want = Info { flags: 0, family: 0, kind: 1, protocol: 0, len: 0, name: null(), addr: null(), next: null() };
        let e = getaddrinfo(c"localhost".as_ptr() as _, c"80".as_ptr() as _, &want, &mut r);
        let p = *(*r).addr;
        inet_ntop(2, &p.ip, b.as_mut_ptr(), 64);
        say!("localhost: {e} {:?} port {}, family {}, kind {}, last: {}", text(&b, 9), htons(p.port), (*r).family, (*r).kind, (*r).next.is_null());
        freeaddrinfo(r);
        ExitProcess(5)
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { unsafe { ExitProcess(99) } }
/// The linker looks for this name when code uses decimal numbers.
#[unsafe(no_mangle)]
static _fltused: i32 = 0;
