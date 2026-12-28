//! AXIOM's network: inside AXIOM only, to this computer, and against a network that means harm.
#![allow(dead_code)]
extern crate alloc;
use std::{fs, io::{Read, Write}, net::{TcpListener, UdpSocket}, path::Path, process::{Command, Stdio}, sync::{Arc, atomic::{AtomicU32, Ordering::SeqCst}}, thread, time::{Duration, Instant}};

mod common;
#[path = "../system/kernel/src/net/wire.rs"]
mod wire;
use axiom_host::{NETS, Net};
use common::*;
use wire::*;

/// The same program runs on this computer's Linux and inside AXIOM and has to see the same things. It needs
/// no network card, only `127.0.0.1`.
#[test]
fn internet_sockets_work_as_they_do_on_linux() {
    if !ready() { return; }
    let here = String::from_utf8(Command::new(NETS).output().unwrap().stdout).unwrap();
    has(&here, &["nobody listens: -111\n", "handed over: "]);
    let t = inside("nets", "echo start\n/programs/nets\necho code $?\n", &[("/programs/nets", Path::new(NETS))]);
    has(&t, &[&format!("start\n{here}code 0\n")]);
}

/// Windows sockets, by name and by number. There is no Windows here to compare with, so these lines follow
/// from Microsoft's description of each function.
#[test]
fn windows_sockets_work_as_microsoft_describes_them() {
    if !ready() { return; }
    let t = inside("winsock", "echo start\n/programs/sockets.exe\necho code $?\n", &[("/programs/sockets.exe", Path::new(axiom_host::SOCKETS))]);
    has(&t, &[r#"start
before it starts: 0, version 202
turned around: 3412, a listener: 0, nothing to accept: (0, 0, 0, 0)
connecting without waiting: -10035, then (1, 0, 1, 0), error 0
accepted: true, sent: 5, nothing yet: -10035
received: 5 "hello"
sent from two places: 0 12, can be read: (2, 1, 1, 0)
received in two places: 0 12 "in two parts"
waited long enough: -10060
nobody there: -10061
the same without waiting: -10035, then (1, 0, 0, 1), error 10061
closed: 0, closed again: -10038, in use: -10048
events: 0 0, nothing: (258, 0, 0, 0)
connecting: -10035
someone wants in: (0, 8, 0, 0), connected: (0, 18, 0, 0), once: (258, 0, 0, 0)
what it accepted: -10035
bytes: (0, 1, 0, 0), once: (258, 0, 0, 0), some read: 2, the rest: (0, 1, 0, 0)
4 more, then the end: (0, 32, 0, 0), 0
nobody there: (0, 16, 10061, 0), no event: 0, then (1, 0, 0, 1), error 10061, once: 0
a message cut short: -10040 "too"
localhost: 0 "127.0.0.1" port 80, family 2, kind 1, last: true
cut off: 1 1, -10054, -10054
cut off, with an event: (0, 32, 0, 10054), -10054
nobody there, not told: 0, (1, 0, 0, 1), error 10061
nothing sent too early: -10057, (1, 0, 0, 1), error 10061
never connected: -10057 -10057
said it was over: 0 -10058, heard enough: 0 -10058
less than nothing: -10014, nothing to look at: -10022, nowhere: -10049
addresses: 1, "127.0.0.1", 4030201
started again: 0, a second one: -10048
someone comes late: 1
closed under a thread: 0 10004
closed under a thread: 0 10004
closed under a thread: 0 10004
closed while connecting: 0 10004, the next one: -10057
nothing urgent: true, error 0, then the end: 0, error 0
accepted with its event: (0, 8, 0, 0), (0, 1, 0, 0)
nobody is held up: true, 102
code 5
"#]);
}

/// A web server on this computer. It counts who connects.
fn web(big: Arc<Vec<u8>>) -> (u16, Arc<AtomicU32>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let (port, count) = (l.local_addr().unwrap().port(), Arc::new(AtomicU32::new(0)));
    let seen = count.clone();
    thread::spawn(move || for s in l.incoming() {
        seen.fetch_add(1, SeqCst);
        let (mut s, big) = (s.unwrap(), big.clone());
        thread::spawn(move || {
            let mut b = vec![];
            while !b.ends_with(b"\r\n\r\n") { let mut c = [0]; if s.read(&mut c).unwrap_or(0) == 0 { return; } b.push(c[0]); }
            let body: &[u8] = if b.starts_with(b"GET /big ") { &big } else { b"served by this computer\n" };
            let _ = s.write_all(format!("HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes()).and_then(|_| s.write_all(body));
        });
    });
    (port, count)
}

/// The one test whose AXIOM can reach this computer, and with it the Internet. It asks this computer only.
#[test]
fn the_network_reaches_this_computer() {
    if !ready() || !online() { return; }
    let mut x = 88172645463325252u64;
    let big: Arc<Vec<u8>> = Arc::new((0..2_500_000).flat_map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x.to_le_bytes() }).collect());
    let mut sum = Command::new("sha256sum").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    sum.stdin.take().unwrap().write_all(&big).unwrap();
    let sum = String::from_utf8(sum.wait_with_output().unwrap().stdout).unwrap()[..64].to_string();
    let (port, _) = web(big);
    let echo = UdpSocket::bind("127.0.0.1:0").unwrap();
    let echo_port = echo.local_addr().unwrap().port();
    thread::spawn(move || { let mut b = [0; 2000]; loop { let (n, from) = echo.recv_from(&mut b).unwrap(); b[..n].reverse(); echo.send_to(&b[..n], from).unwrap(); } });
    let (mut script, mut extra, mut wanted) = (format!("/programs/nets say {echo_port} 'not a palindrome'\n"), vec![("/programs/nets", Path::new(NETS))], vec!["answer: emordnilap a ton\n".to_string(), "gateway answers\n".into()]);
    if tool("busybox") {
        script += &format!("busybox wget -qO- http://10.0.2.2:{port}/\nbusybox wget -qO- http://10.0.2.2:{port}/big | busybox sha256sum\nbusybox wget -qO- http://10.0.2.2:1/\n");
        wanted.extend(["served by this computer\n".into(), format!("{sum}  -\n"), "Connection refused\n".into()]);
    } else { skip("BusyBox isn't on this computer"); }
    // Not every `ping` can do without a raw socket. This one asks for the other kind first.
    let ping = Path::new("/usr/bin/ping");
    if ping.exists() && !fs::canonicalize(ping).unwrap().ends_with("busybox") {
        script += "/programs/ping -c 2 -i 0.2 10.0.2.2\n/programs/ping -c 1 127.0.0.1\n";
        extra.push(("/programs/ping", ping));
        wanted.extend(["2 packets transmitted, 2 received, 0% packet loss".into(), "1 packets transmitted, 1 received, 0% packet loss".into()]);
    }
    let (t, done) = attempt_on(Net::Open, "reaches", &script, &extra, None, limit());
    assert!(done, "{t}");
    has(&t, &wanted.iter().map(|w| &w[..]).collect::<Vec<_>>());
}
/// A web server's certificate for `right.test`, and answers for it to give: whole ones, broken ones, and ones that lead elsewhere.
fn site(at: &str) -> (tls::Folder, String) {
    let d = tls::Folder::new(at);
    d.make("root", tls::P256, None, tls::MAY_SIGN);
    d.make("leaf", tls::P256, Some("root"), &tls::server("right.test"));
    let mut x = 88172645463325252u64;
    let big: Vec<u8> = (0..625_000).flat_map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x.to_le_bytes() }).collect();
    let put = |name: &str, head: &str, body: &[u8]| fs::write(d.at(name), [head.as_bytes(), b"\r\n\r\n", body].concat()).unwrap();
    put("big", "HTTP/1.1 200 OK\r\nContent-Length: 5000000", &big);
    put("open", "HTTP/1.0 200 OK", b"until the end\n");
    put("pieces", "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked", b"5\r\nin pi\r\n5\r\neces\n\r\n0\r\n\r\n");
    put("short", "HTTP/1.1 200 OK\r\nContent-Length: 500", b"not all of it\n");
    put("gone", "HTTP/1.1 404 Gone away", b"there is nothing here\n");
    put("on", "HTTP/1.1 302 Found\r\nLocation: ../open", b"");
    put("away", "HTTP/1.1 302 Found\r\nLocation: http://right.test/open", b"");
    put("round", "HTTP/1.1 302 Found\r\nLocation: /round", b"");
    // A chain: `hop5` gets there with five steps, `hop6` needs one more than allowed.
    for n in 1..=6 { put(&format!("hop{n}"), &format!("HTTP/1.1 302 Found\r\nLocation: /{}", if n == 1 { "open".into() } else { format!("hop{}", n - 1) }), b""); }
    // More than AXIOM has room for. It takes none here.
    put("endless", "HTTP/1.1 200 OK", b"");
    fs::File::options().write(true).open(d.at("endless")).unwrap().set_len(20 << 30).unwrap();
    put("odd", "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nContent-Length: 6", b"which?");
    fs::write(d.at("answer"), b"for knows\n").unwrap();
    let mut sum = Command::new("sha256sum").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    sum.stdin.take().unwrap().write_all(&big).unwrap();
    (d, String::from_utf8(sum.wait_with_output().unwrap().stdout).unwrap()[..64].into())
}
#[derive(Clone, Copy)]
enum Between { /** passes everything on, but only after this long */ Late(Duration), /** keeps back what says that this was all */ NoGoodbye }
/// Stands between AXIOM and a server.
fn between(to: u16, how: Between) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    thread::spawn(move || for a in l.incoming() { thread::spawn(move || {
        let mut a = a.unwrap();
        if let Between::Late(t) = how { thread::sleep(t); }
        let mut b = std::net::TcpStream::connect(("127.0.0.1", to)).unwrap();
        let (mut from, mut into) = (a.try_clone().unwrap(), b.try_clone().unwrap());
        thread::spawn(move || { let _ = std::io::copy(&mut from, &mut into); let _ = into.shutdown(std::net::Shutdown::Write); });
        // One record at a time. In TLS 1.3 only a goodbye or another short message like it is 19 bytes long.
        let mut head = [0; 5];
        while b.read_exact(&mut head).is_ok() {
            let mut r = vec![0; u16::from_be_bytes([head[3], head[4]]) as usize];
            if b.read_exact(&mut r).is_err() || matches!(how, Between::NoGoodbye) && head[0] == 23 && r.len() == 19 || a.write_all(&[&head[..], &r].concat()).is_err() { break; }
        }
        let _ = a.shutdown(std::net::Shutdown::Both);
    }); });
    port
}
const NAMED: &str = "echo 10.0.2.2 right.test other.test >> /etc/hosts\n";
/// `fetch`, from a program's first step to a file on the disk: it takes a file only from whom it can be sure of, only whole, and never over another.
#[test]
fn fetch_knows_who_answers() {
    if !ready() || !online() || !tls::openssl() { return; }
    if !tool("busybox") { return skip("BusyBox isn't on this computer"); }
    let (d, sum) = site("site");
    let (server, silent) = (d.serve("leaf", &[]), TcpListener::bind("127.0.0.1:0").unwrap());
    let (port, quiet, now) = (server.port, silent.local_addr().unwrap().port(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs());
    // What a web server without secure connections says to one who begins one.
    let http = TcpListener::bind("127.0.0.1:0").unwrap();
    let plain = http.local_addr().unwrap().port();
    thread::spawn(move || for s in http.incoming() { let mut s = s.unwrap(); let _ = s.read(&mut [0; 4096]); let _ = s.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n"); });
    let at = format!("https://right.test:{port}");
    let root = d.at("root.pem");
    let knows = |to: u16| Command::new(axiom_host::KNOWS).args(["web", &format!("127.0.0.1:{to}"), "right.test"]).arg(&root).args([&now.to_string(), "2"]).output().unwrap();
    let here = String::from_utf8(knows(port).stdout).unwrap();
    assert!(here.starts_with("sure 10 "), "{here}");
    let mut script = format!("{NAMED}mkdir /tmp/got\ncd /tmp/got\n");
    let mut wanted = vec![];
    let mut step = |line: &str, says: &str, code: i32| { script += &format!("echo @{}\n{line}\necho code $?\n", wanted.len()); wanted.push(format!("@{}\n{says}code {code}\n", wanted.len())); };
    let unsure = "AXIOM can't be sure that this is really";
    step(&format!("fetch {at}/open"), &format!("{unsure} right.test. The connection was not made.\nNobody AXIOM trusts vouches for it.\n"), 1);
    step("busybox cp /root.pem /axiom/roots.pem", "", 0);
    step(&format!("fetch {at}/big"), "Saved as big (5000000 bytes).\n", 0);
    step("busybox sha256sum big", &format!("{sum}  big\n"), 0);
    step(&format!("fetch {at}/open"), "Saved as open (14 bytes).\n", 0);
    step(&format!("fetch {at}/pieces -"), "in pieces\n", 0);
    step(&format!("fetch {at}/on onward"), "Saved as onward (14 bytes).\n", 0);
    step(&format!("fetch https://other.test:{port}/open x"), &format!("{unsure} other.test. The connection was not made.\nWhat it showed belongs to another name.\n"), 1);
    step(&format!("fetch {at}/gone x"), "right.test answered 404 instead of the file. Nothing was kept.\n", 1);
    step(&format!("fetch {at}/away x"), "right.test answered 302 instead of the file. Nothing was kept.\n", 1);
    step(&format!("fetch {at}/round x"), "right.test answered 302 instead of the file. Nothing was kept.\n", 1);
    step(&format!("fetch {at}/hop5 -"), "until the end\n", 0);
    step(&format!("fetch {at}/hop6 x"), "right.test answered 302 instead of the file. Nothing was kept.\n", 1);
    step(&format!("fetch {at}/short - > part"), "The connection to right.test ended before everything was there. What was shown isn't all of it.\n", 1);
    step("cat part\nrm part", "not all of it\n", 0);
    // Without a size, only the server can say that this was all.
    step(&format!("fetch https://right.test:{}/open x", between(port, Between::NoGoodbye)), "The connection to right.test ended before everything was there. Nothing was kept.\n", 1);
    step(&format!("fetch {at}/endless x"), "There is no more room. Nothing was kept.\n", 1);
    step(&format!("fetch {at}/endless - > part"), "There is no more room. What was shown isn't all of it.\n", 1);
    step("rm part", "", 0);
    step(&format!("fetch {at}/open quiet > /dev/full\nrm quiet"), "", 0);
    step(&format!("fetch {at}/short x"), "The connection to right.test ended before everything was there. Nothing was kept.\n", 1);
    step(&format!("fetch {at}/odd x"), "What right.test answered makes no sense. Nothing was kept.\n", 1);
    step(&format!("fetch https://right.test:{plain}/ x"), "right.test doesn't speak a secure connection that AXIOM accepts.\n", 1);
    step("fetch https://right.test:1/ x", "right.test doesn't answer.\n", 1);
    step("fetch https://nobody.test/ x", "There is no address for nobody.test, or no network.\n", 1);
    // Nothing of all that is left.
    step("busybox ls -1", "big\nonward\nopen\n", 0);
    step(&format!("echo mine > mine\nfetch {at}/open mine"), "mine is already there. Nothing was fetched.\n", 1);
    step(&format!("echo half > half.part\nfetch {at}/open half"), "half.part is already there, from an earlier try or from a fetch that is still running. If none is, delete it first.\n", 1);
    step("cat mine half.part", "mine\nhalf\n", 0);
    step(&format!("fetch {at}/big - > /dev/full"), "There is no more room. Nothing was kept.\n", 1);
    step(&format!("fetch {at}/open nowhere/x"), "nowhere/x can't be written: there is no such folder.\n", 1);
    step(&format!("fetch http://right.test:{port}/open x"), "fetch only takes addresses that begin with https://. At others nobody can say who answers.\n", 2);
    step(&format!("fetch {at}/"), "That address doesn't end in a name for the file. Type one after it, or - to only look at it.\n", 2);
    step(&format!("/programs/knows web 10.0.2.2:{port} right.test /root.pem {now} 2"), &here, 0);
    step(&format!("/programs/knows web 10.0.2.2:{quiet} right.test /root.pem {now} 2"), "silent\n", 1);
    let (t, done) = attempt_on(Net::Open, "fetch", &script, &[("/root.pem", &root), ("/programs/knows", Path::new(axiom_host::KNOWS))], None, limit());
    assert!(done, "{t}");
    has(&t, &wanted.iter().map(|w| &w[..]).collect::<Vec<_>>());
    drop(silent);
}
/// What a person, or another program, does with the files while one is still on its way. And servers that don't answer: those take a minute.
#[test]
fn fetch_while_other_things_happen() {
    if !ready() || !online() || !tls::openssl() { return; }
    if !tool("busybox") { return skip("BusyBox isn't on this computer"); }
    let (d, _) = site("meanwhile");
    let (s, silent) = (d.serve("leaf", &[]), TcpListener::bind("127.0.0.1:0").unwrap());
    let (port, quiet, late) = (s.port, silent.local_addr().unwrap().port(), between(s.port, Between::Late(limit() / 12)));
    // 10.0.2.99 is nobody: not even a refusal comes back.
    fs::write(d.at("steps"), format!("begun() {{ while ! [ -e $1.part ]; do busybox sleep 0.05; done; }}
fetch https://right.test:{late}/open new; echo new $?
fetch https://right.test:{late}/open came & begun came; echo mine > came; wait $!; echo came $?
fetch https://right.test:{late}/open swapped & begun swapped; rm swapped.part; echo half > swapped.part; wait $!; echo swapped $?
fetch https://right.test:{late}/open gone & begun gone; rm gone.part; wait $!; echo gone $?
busybox ls -1; cat came swapped.part
cat /etc/hosts >> /tmp/hosts; cat /tmp/hosts > /etc/hosts; echo multi on > /etc/host.conf
(fetch https://right.test:{port}/open two; echo two $?) & (fetch https://dead.test/x dead; echo dead $?) & (fetch https://right.test:{quiet}/x silent; echo silent $?) & wait
cat two; busybox ls -1 | busybox wc -l
")).unwrap();
    let script = format!("{NAMED}echo 10.0.2.99 dead.test >> /etc/hosts\necho 10.0.2.99 right.test > /tmp/hosts\nmkdir /tmp/got\ncd /tmp/got\nbusybox sh /steps\n");
    let start = Instant::now();
    let (t, done) = attempt_on(Net::Open, "meanwhile", &script, &[("/axiom/roots.pem", &d.at("root.pem")), ("/steps", &d.at("steps"))], None, limit() + Duration::from_secs(90));
    assert!(done, "{t}");
    has(&t, &["Saved as new (14 bytes).\nnew 0\n", "came is already there. Nothing was kept.\ncame 1\n", "swapped.part was moved, deleted or replaced before everything was there. Nothing was kept.\nswapped 1\n",
        "gone.part was moved, deleted or replaced before everything was there. Nothing was kept.\ngone 1\n", "came\nnew\nswapped.part\nmine\nhalf\n",
        "Saved as two (14 bytes).\n", "two 0\n", "dead.test doesn't answer.\n", "dead 1\n", "right.test doesn't answer.\n", "silent 1\n", "until the end\n4\n"]);
    assert!(start.elapsed() >= Duration::from_secs(60), "it gave up on a silent server too early");
}
/// A computer whose battery is empty shows a wrong date. Then nobody can be sure of anyone, and the message has to say where to look.
#[test]
fn fetch_goes_by_the_clock() {
    if !ready() || !online() || !tls::openssl() { return; }
    let (d, _) = site("clock");
    let s = d.serve("leaf", &[]);
    let (t, done) = attempt_with(Net::Open, "clock", &format!("{NAMED}fetch https://right.test:{}/open -\necho code $?\n", s.port), &[("/axiom/roots.pem", &d.at("root.pem"))], None, limit(), &["-rtc", "base=2040-01-01T12:00:00"]);
    assert!(done, "{t}");
    has(&t, &["AXIOM can't be sure that this is really right.test. The connection was not made.\nWhat it showed isn't valid on 1 January 2040, today by this computer's clock. If that date is wrong, this may be too.\ncode 1\n"]);
}
fn tool(name: &str) -> bool { std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(name).exists())) }

/// Names are found the way Linux programs find them, from a name server inside AXIOM. Every other test runs like
/// this one, on a network that leads nowhere.
#[test]
fn names_are_found_and_tests_cannot_get_out() {
    if !ready() || !online() { return; }
    if !tool("busybox") { return skip("BusyBox isn't on this computer"); }
    let (port, seen) = web(Arc::new(vec![]));
    let getent = Path::new("/usr/bin/getent");
    let (mut script, mut extra, mut wanted) = (format!("busybox wget -T 2 -qO- http://10.0.2.2:{port}/ || echo no way out\nbusybox wget -T 2 -qO- http://8.8.8.8/\necho nameserver 127.0.0.1 > /etc/resolv.conf\n/programs/nets serve busybox wget -qO- http://some.name.test:8080/\n"),
        vec![("/programs/nets", Path::new(NETS))], vec!["network: 10.0.2.15, no gateway\n", "no way out\n", "can't connect to remote host (8.8.8.8): Network is unreachable\n", "Host: some.name.test:8080\n"]);
    if getent.exists() {
        script += "/programs/nets serve /programs/getent ahostsv4 other.name.test\n/programs/getent hosts localhost\n/programs/getent services https\n";
        extra.push(("/programs/getent", getent));
        wanted.extend(["127.0.0.1       STREAM other.name.test\n", "127.0.0.1       localhost axiom\n", "443/tcp\n"]);
    } else { skip("getent isn't on this computer"); }
    // Whom Linux programs may trust is what system/certs says, whatever this computer has.
    let public = fs::read_dir(Path::new(axiom_host::ROOT).join("system/certs/mozilla")).unwrap().count();
    let trusted = format!("trusted\n{public}\n{}\n", public + 1);
    script += "echo trusted\nbusybox grep -c 'BEGIN CERTIFICATE' /etc/ssl/certs/ca-certificates.crt\nbusybox ls /usr/lib/ssl/certs | busybox wc -l\n";
    wanted.push(&trusted);
    let t = inside("names", &script, &extra);
    has(&t, &wanted);
    assert_eq!(seen.load(SeqCst), 0);
}

// ---- a network that this test plays itself ----
const ROUTER: Addr = [192, 168, 7, 1];
const GIVEN: Addr = [192, 168, 7, 5];
const NEAR: Mac = [2, 0, 0, 0, 0, 1];
/// A virtual computer that goes when the test does, even if the test fails.
struct Running(std::process::Child);
impl Drop for Running { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }
/// One end of the cable. Every message on it is a frame.
/// `asked` is the number in the first message of a connection that a program wants. `welcome`: AXIOM answered the
/// router's own wish for one.
struct Cable { s: UdpSocket, to: std::net::SocketAddr, mac: Mac, answers: u16, asked: Option<u32>, welcome: bool }
impl Cable {
    fn put(&self, mut f: Vec<u8>) { label(&mut f, self.mac, NEAR); self.raw(&f); }
    fn raw(&self, f: &[u8]) { let _ = self.s.send_to(f, self.to); }
    /// Takes one frame and does what a router does with it: gives an address, says where it is, answers an echo.
    fn turn(&mut self) {
        let mut b = [0; 2000];
        let Ok(n) = self.s.recv(&mut b) else { return };
        let f = &b[..n];
        if n >= HEAD { self.mac = f[6..12].try_into().unwrap(); }
        match read(f) {
            Seen::Arp(a) if a.ask && a.to == ROUTER => self.raw(&arp(false, NEAR, ROUTER, a.mac, a.from)),
            Seen::Udp(_, 68, 67, d) => {
                let asked = d[240..].windows(3).find(|w| w[..2] == [53, 1]).unwrap()[2];
                let mut r = d[..240].to_vec();
                r[0] = 2;
                r[16..20].copy_from_slice(&GIVEN);
                r.extend([53, 1, if asked == 1 { OFFER } else { wire::GIVEN }, 1, 4, 255, 255, 255, 0, 3, 4, 192, 168, 7, 1, 6, 4, 192, 168, 7, 1, 54, 4, 192, 168, 7, 1, 51, 4, 0, 1, 0, 0, 255]);
                self.put(udp(&Ip { from: ROUTER, to: GIVEN }, 67, 68, &r));
            }
            Seen::Icmp(ip, d) if d[0] == 8 => self.put(icmp(&Ip { from: ip.to, to: ip.from }, 0, 0, d[4..8].try_into().unwrap(), &d[8..])),
            Seen::Icmp(_, d) if d[0] == 0 && d[4..6] == [0xAA, 0xAA] => {
                assert_eq!(f[..6], NEAR, "AXIOM believed a lie about where the router is");
                self.answers = u16::from_be_bytes([d[6], d[7]]);
            }
            Seen::Tcp(_, s) if s.to == 9 && s.flags == SYN => self.asked = Some(s.seq),
            Seen::Tcp(ip, s) if ip.to == ROUTER && s.to == 77 && s.flags == SYN | ACK => self.welcome = true,
            _ => {}
        }
    }
    /// Waits until AXIOM has dealt with everything so far. It answers in the order things arrive.
    fn settle(&mut self) {
        let n = self.answers.wrapping_add(1);
        let [h, l] = n.to_be_bytes();
        let end = Instant::now() + limit();
        while self.answers != n {
            assert!(Instant::now() < end, "AXIOM stopped answering");
            self.put(icmp(&Ip { from: ROUTER, to: GIVEN }, 8, 0, [0xAA, 0xAA, h, l], b"still there?"));
            for _ in 0..200 { if self.answers == n { break; } self.turn(); }
        }
    }
}
#[test]
fn a_hostile_network_does_no_harm() {
    if !ready() { return; }
    let s = UdpSocket::bind("127.0.0.1:0").unwrap();
    s.set_read_timeout(Some(Duration::from_millis(5))).unwrap();
    let free = UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let (disk, sc, out) = (temp("hostile.img"), temp("hostile.sh"), temp("hostile.txt"));
    axiom_host::make_disk(&disk, &[("/programs/nets", Path::new(NETS))]).unwrap();
    fs::write(&sc, "cat /etc/resolv.conf\n/programs/nets hear 7000\n/programs/nets\n").unwrap();
    let mut c = Running(axiom_host::scripted_on(Net::None, &disk, &sc, None).unwrap().arg("-serial").arg(format!("file:{}", out.display()))
        .args(["-netdev", &format!("socket,id=n0,udp={},localaddr={free}", s.local_addr().unwrap()), "-device", "virtio-net-pci,netdev=n0,romfile="]).stdin(Stdio::null()).spawn().unwrap());
    let mut n = Cable { s, to: free, mac: [0; 6], answers: 0, asked: None, welcome: false };
    let text = || String::from_utf8_lossy(&fs::read(&out).unwrap_or_default()).replace('\r', "");
    let end = Instant::now() + limit();
    while !text().contains("listening\n") {
        if Instant::now() > end { panic!("it never listened:\n{}", text()); }
        n.turn();
    }
    let say = |from: Addr, to: Addr, what: &str| udp(&Ip { from, to }, 99, 7000, what.as_bytes());
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let mut dice = move || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x };
    n.settle();
    n.put(say([8, 8, 8, 8], GIVEN, "good"));
    // Nobody outside is this computer, or everybody, and what is for others isn't for AXIOM.
    for from in [[127, 0, 0, 1], GIVEN, [0; 4], ALL, [224, 0, 0, 1]] { n.put(say(from, GIVEN, "forged")); }
    for to in [[127, 0, 0, 1], [192, 168, 7, 6], [0; 4], ALL, [192, 168, 7, 255]] { n.put(say(ROUTER, to, "not for you")); }
    let mut other = say(ROUTER, GIVEN, "another card's");
    label(&mut other, [2, 0, 0, 0, 0, 9], NEAR);
    n.raw(&other);
    n.settle();
    // A port of 0 is no port, so nothing can be for it.
    n.put(udp(&Ip { from: ROUTER, to: GIVEN }, 99, 0, b"for nobody"));
    n.put(icmp(&Ip { from: ROUTER, to: GIVEN }, 0, 0, [0; 4], b"for nobody"));
    // Lies about what couldn't be delivered: between programs inside, and with a wrong number. Then the truth.
    let lost = |n: &Cable, code: u8, f: Vec<u8>| n.put(icmp(&Ip { from: ROUTER, to: GIVEN }, 3, code, [0; 4], &f[HEAD..HEAD + 28]));
    let first = |seq: u32| tcp(&Ip { from: GIVEN, to: ROUTER }, &Seg { from: 7006, to: 9, seq, flags: SYN, ..Default::default() });
    let asked = n.asked.expect("nobody asked for a connection");
    lost(&n, 3, udp(&Ip { from: [127, 0, 0, 1], to: [127, 0, 0, 1] }, 7001, 7002, b"inside"));
    lost(&n, 3, udp(&Ip { from: GIVEN, to: GIVEN }, 7003, 7004, b"inside"));
    lost(&n, 1, first(asked.wrapping_add(1)));
    lost(&n, 1, first(asked.wrapping_sub(1)));
    n.put(say(ROUTER, GIVEN, "look"));
    // AXIOM is quicker than the program inside it, which has to have looked before the truth arrives.
    let end = Instant::now() + limit();
    while !text().contains("without a port") && Instant::now() < end { n.turn(); }
    lost(&n, 3, udp(&Ip { from: GIVEN, to: ROUTER }, 7005, 9, b"outside"));
    lost(&n, 1, first(asked));
    n.put(say(ROUTER, GIVEN, "look"));
    n.settle();
    for i in 0..20_000 {
        let mut f = say(ROUTER, GIVEN, "damaged");
        label(&mut f, n.mac, NEAR);
        match i % 4 {
            0 => { let at = HEAD + dice() as usize % (f.len() - HEAD); f[at] ^= 1 << (dice() % 8); }
            // QEMU takes an empty message for the end of the cable.
            1 => f.truncate(1 + dice() as usize % (f.len() - 1)),
            2 => { f.truncate(12); f.extend([8, 0]); f.extend((0..dice() % 1500).map(|_| dice() as u8)); }
            _ => { let mut t = tcp(&Ip { from: [7, dice() as u8, dice() as u8, 1], to: GIVEN }, &Seg { from: dice() as u16, to: 7000, seq: dice() as u32, ack: dice() as u32, flags: dice() as u8 & 31, window: 100, ..Default::default() }); label(&mut t, n.mac, NEAR); f = t; }
        }
        n.raw(&f);
        if i % 50 == 49 { n.settle(); }
    }
    // Many who begin a connection and never go on.
    for i in 0..5000u32 {
        let [_, _, a, b] = i.to_be_bytes();
        n.put(tcp(&Ip { from: [9, 9, a, b], to: GIVEN }, &Seg { from: 1000, to: 7000, seq: i, flags: SYN, window: 1000, most: Some(1460), ..Default::default() }));
        if i % 50 == 49 { n.settle(); }
    }
    n.put(tcp(&Ip { from: ROUTER, to: GIVEN }, &Seg { from: 77, to: 7000, seq: 1, flags: SYN, window: 1000, most: Some(1460), ..Default::default() }));
    n.settle();
    assert!(n.welcome, "made-up callers kept a real one out");
    // A lie about who has the router's address. Nobody asked, so AXIOM goes on answering to the right one.
    n.raw(&arp(false, [2, 0, 0, 0, 0, 7], ROUTER, n.mac, GIVEN));
    n.settle();
    // The same after a crowd of neighbours who don't exist, so that AXIOM might have forgotten the router.
    for i in 100..140 { n.put(icmp(&Ip { from: [192, 168, 7, i], to: GIVEN }, 8, 0, [0; 4], b"hello")); }
    n.put(icmp(&Ip { from: ROUTER, to: GIVEN }, 8, 0, [0; 4], b"hello"));
    n.raw(&arp(false, [2, 0, 0, 0, 0, 7], ROUTER, n.mac, GIVEN));
    n.put(say(ROUTER, GIVEN, "good again"));
    n.settle();
    n.put(say(ROUTER, GIVEN, "stop"));
    let end = Instant::now() + limit();
    while c.0.try_wait().unwrap().is_none() && Instant::now() < end { n.turn(); }
    let t = text();
    for f in [disk, sc, out] { let _ = fs::remove_file(f); }
    has(&t, &["network: 192.168.7.5, gateway answers\n", "nameserver 192.168.7.1\n", "listening\nheard \"good\" from 8.8.8.8:99\nwithout a port: error 11, error 11, errors: [0, 0, 0, 0]\nwithout a port: error 11, error 11, errors: [0, 0, 111, 113]\nheard \"good again\" from 192.168.7.1:99\nheard \"stop\" from 192.168.7.1:99\nconnections: 0\n", "the library agrees: true Some(4)\n", "script finished with 0"]);
}
/// Nobody answers at all, so AXIOM takes the address that QEMU always gives, and starts all the same.
#[test]
fn a_silent_network_does_not_stop_the_start() {
    if !ready() { return; }
    let s = UdpSocket::bind("127.0.0.1:0").unwrap();
    let free = UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let (disk, sc, out) = (temp("silent.img"), temp("silent.sh"), temp("silent.txt"));
    axiom_host::make_disk(&disk, &[]).unwrap();
    fs::write(&sc, "echo up\n").unwrap();
    let c = axiom_host::scripted_on(Net::None, &disk, &sc, None).unwrap().arg("-serial").arg(format!("file:{}", out.display()))
        .args(["-netdev", &format!("socket,id=n0,udp={},localaddr={free}", s.local_addr().unwrap()), "-device", "virtio-net-pci,netdev=n0,romfile="]).stdin(Stdio::null()).spawn().unwrap();
    finish(c, "a silent network", limit(), &out);
    let t = String::from_utf8_lossy(&fs::read(&out).unwrap()).replace('\r', "");
    for f in [disk, sc, out] { let _ = fs::remove_file(f); }
    has(&t, &["network: 10.0.2.15 (nobody gave an address, so this is a guess), gateway doesn't answer\n", "up\n", "script finished with 0"]);
}

/// Not a check by itself: writes 1 GB of AXIOM's random numbers to `target/random.bin`, for `dieharder` or `PractRand` to look at.
#[test]
#[ignore = "writes 1 GB for another program to look at"]
fn a_gigabyte_of_random_numbers() {
    if !ready() || !online() { return; }
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let to = Path::new(axiom_host::ROOT).join("target/random.bin");
    let at = to.clone();
    let took = thread::spawn(move || std::io::copy(&mut l.accept().unwrap().0, &mut fs::File::create(at).unwrap()).unwrap());
    let (t, done) = attempt_on(Net::Open, "gigabyte", &format!("busybox dd if=/dev/urandom bs=1M count=1024 | busybox nc 10.0.2.2 {port}\n"), &[], None, limit() * 4);
    assert!(done, "{t}");
    assert_eq!(took.join().unwrap(), 1 << 30, "{t}");
    println!("1 GB is in {}", to.display());
}
