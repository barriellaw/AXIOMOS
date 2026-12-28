//! `/axiom/services`: with `watch`, the program that starts AXIOM's services, keeps what they say, starts them again and stops them; with anything
//! else, the command that asks it. `docs/specs/63-services.md` has the rules, `watch.rs` decides, and of this folder only this file makes system calls.
//! The watcher never waits for one service or for one who asks: everything goes through one `poll`.
mod read;
mod watch;
#[path = "../../../../zone.rs"]
#[allow(dead_code)]
mod zone;
use read::{File, Refused, Service, Socket, When, Whose};
use std::{collections::{HashMap, VecDeque}, ffi::CString, fs, io::{self, Read, Write}, net::TcpListener, os::{fd::{AsRawFd, FromRawFd, OwnedFd}, unix::{fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt}, net::{UnixListener, UnixStream}}}, path::Path, process::exit, time::{Instant, SystemTime}};
use watch::{Do, End, Lines, Now, Room, State, Watch};

const RUN: &str = "/run/axiom";
const SOCKET: &str = "/run/axiom/services";
/// Those with `at = "start"` or `"sign-in"` that had their turn. Gone when AXIOM starts again.
const RAN: &str = "/run/axiom/ran";
const LOGS: &str = "/var/log/services";
const STATE: &str = "/var/lib/axiom/services";
/// Why the watcher itself stopped. Outside `LOGS`, where a service could have that name.
const MISTAKES: &str = "/var/log/services.log";
const OWN: &str = "/axiom/services.d";
const ADMIN: &str = "/etc/axiom/services";
/// The folder of the one person there is before 50.
const PERSON: &str = "/run/user/0";
/// The watcher's own files lie from here on, so that a service's can be put at 0 to 4.
const HIGH: u64 = 10;
const MOST: usize = 256;
const CLIENTS: usize = 16;
const PATIENCE: u64 = 10_000;
/// Each write puts off saving everybody's files, so what services print is collected.
const COLLECT: u64 = 30_000;
const PLENTY: usize = 64 << 10;

fn call<const N: usize>(n: u64, a: [u64; N]) -> i64 { let mut all = [0; 6]; all[..N].copy_from_slice(&a); userland::syscall(n, all) }
fn clock() -> i64 { SystemTime::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_secs() as i64) }
/// Until 14 is built the only zone is UTC.
fn stamp(t: i64) -> String { let (y, m, d) = zone::date(t.div_euclid(86400)); let s = t.rem_euclid(86400); format!("{y}-{m:02}-{d:02} {:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }
fn mistake(why: &str) {
    eprintln!("{why}");
    let _ = fs::create_dir_all("/var/log");
    if let Ok(mut f) = open(fs::OpenOptions::new().create(true).append(true), MISTAKES) { let _ = writeln!(f, "{} {why}", stamp(clock())); }
}
/// Opens one of the watcher's own files. Every service can put something else there: a link isn't followed, and opening a pipe would wait for good.
fn open(o: &mut fs::OpenOptions, p: &str) -> io::Result<fs::File> {
    let f = o.mode(0o600).custom_flags(0o404000).open(p)?;
    if f.metadata()?.is_file() { Ok(f) } else { Err(io::Error::other("it isn't an ordinary file")) }
}
fn text(p: &str) -> String { let mut b = vec![]; if let Ok(f) = open(fs::OpenOptions::new().read(true), p) { let _ = f.take(1 << 20).read_to_end(&mut b); } String::from_utf8_lossy(&b).into_owned() }
fn is_socket(p: &str) -> bool { fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_socket()) }
/// The number of the file that has this name: whether a socket's name is still its own.
fn number(p: &str) -> Option<u64> { fs::symlink_metadata(p).ok().map(|m| m.ino()) }

fn main() {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let words: Vec<&str> = args.iter().map(|a| &a[..]).collect();
    let good = match words[..] {
        [] => list(),
        ["watch", "--own"] => watcher(true, &[]),
        ["watch", ref files @ ..] if !files.iter().any(|f| f.starts_with('-')) => watcher(false, files),
        [what @ ("start" | "stop" | "again" | "on" | "off"), name] => tell(what, name),
        ["log", name] => log(name),
        ["check", file] => check(file),
        _ => { eprintln!("Use:\n  services             list what runs by itself\n  services start NAME  start it now, until AXIOM is turned off\n  services stop NAME   stop it, until AXIOM starts again\n  services again NAME  stop it and start it\n  services on NAME     start it now and every time\n  services off NAME    stop it for good\n  services log NAME    show what it said\n  services check FILE  say what is wrong with a service's file"); false }
    };
    exit(!good as i32);
}

// ---- The command ----

/// Asks the watcher. Nothing: there is none, or it was gone before it had answered.
fn ask(line: &str) -> Option<(bool, Vec<String>)> {
    let mut s = UnixStream::connect(SOCKET).ok()?;
    s.write_all(format!("{line}\n").as_bytes()).ok()?;
    let mut t = String::new();
    s.read_to_string(&mut t).ok()?;
    let mut lines: Vec<String> = t.lines().map(String::from).collect();
    if lines.pop()? != "." || lines.is_empty() { return None; }
    Some((lines.remove(0) == "ok", lines))
}
fn tell(what: &str, name: &str) -> bool {
    match ask(&format!("{what} {name}")) {
        Some((true, l)) => { println!("{}", l.join("\n")); true }
        Some((false, l)) => { eprintln!("{}", l.join("\n")); false }
        None if UnixStream::connect(SOCKET).is_ok() => { eprintln!("Services didn't answer."); false }
        None => { eprintln!("Services aren't running."); false }
    }
}
fn list() -> bool {
    let Some((_, lines)) = ask("list") else { eprintln!("Services aren't running, so there is nothing to list."); return false };
    let (mut rows, mut not) = (vec![["name", "state", "since", "memory", "whose", "what it does"].map(String::from)], vec![]);
    for l in &lines {
        match l.split('\t').collect::<Vec<_>>()[..] {
            ["-", why] => not.push(why),
            [name, state, since, memory, whose, says] => rows.push([
                name.into(), state.replace('-', " "), since.parse().map_or(String::new(), |t| format!("{} UTC", &stamp(t)[..16])),
                match memory.parse::<u64>() { Ok(n) if n > 0 => format!("{:.1} MB", n as f64 / 1048576.0), _ => "-".into() }, whose.into(), says.into(),
            ]),
            _ => {}
        }
    }
    println!("Everything here runs as the administrator until AXIOM has accounts.");
    if rows.len() == 1 { println!("There are no services yet. To add one, put its file in {ADMIN} and type \"services again NAME\"."); } else {
        let wide: Vec<usize> = (0..5).map(|c| rows.iter().map(|r| r[c].chars().count()).max().unwrap_or(0)).collect();
        for r in &rows { println!("{}{}", (0..5).map(|c| format!("{:<1$}  ", r[c], wide[c])).collect::<String>(), r[5]); }
    }
    for why in not { println!("{why}"); }
    true
}
fn log(name: &str) -> bool {
    if !read::named(name) { eprintln!("\"{}\" can't be a service's name.", read::short(name)); return false; }
    // What the watcher hasn't written down yet. Without one, all there is lies in the file.
    ask("logs");
    let mut b = vec![];
    match open(fs::OpenOptions::new().read(true), &format!("{LOGS}/{name}.log")).and_then(|mut f| f.read_to_end(&mut b)) {
        Ok(_) => { let _ = io::stdout().write_all(&b); true }
        Err(_) => { eprintln!("{name} has no log yet."); false }
    }
}
fn check(file: &str) -> bool {
    let at = fs::canonicalize(file).unwrap_or_else(|_| file.into());
    let folder = at.parent().unwrap_or(Path::new("/")).to_string_lossy().into_owned();
    let whose = if folder == OWN { Whose::Axiom } else if folder.ends_with("/.config/axiom/services") { Whose::Person } else { Whose::Admin };
    let name = at.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let s = match contents(&at, true).and_then(|text| read::read(&File { whose, folder: &folder, name: &name, text: &text })) { Ok(s) => s, Err(why) => { eprintln!("{}", if why.contains(".service") { why } else { format!("{} can't be used: {why}", read::short(&name)) }); return false; } };
    if s.timed() { eprintln!("{name} isn't used: AXIOM can't start jobs at a time yet."); return false; }
    if let Some(why) = userland::explain(&s.run[0]) { eprintln!("{} can't be started: {why}", s.run[0]); return false; }
    println!("{name} is right.\nIts program has to stay in the foreground: what it leaves running when it ends is ended too.\nAXIOM doesn't hold services to \"memory\" and \"files\" yet.");
    true
}

// ---- Files ----

/// What is in an ordinary file. Opening never waits, or a pipe with such a name would stop the watcher for good.
fn contents(p: &Path, follow: bool) -> Result<Vec<u8>, String> {
    let odd = || "it isn't an ordinary file.".to_string();
    let f = fs::OpenOptions::new().read(true).custom_flags(0o4000 | if follow { 0 } else { 0o400000 }).open(p).map_err(|e| match e.raw_os_error() { Some(40) => odd(), Some(2) => "there is no file with that name.".into(), _ => format!("it can't be read ({e}).") })?;
    if !f.metadata().is_ok_and(|m| m.is_file()) { return Err(odd()); }
    let mut b = vec![];
    f.take((64 << 10) + 1).read_to_end(&mut b).map_err(|e| format!("it can't be read ({e})."))?;
    Ok(b)
}
struct Found { whose: Whose, folder: String, name: String, text: Result<Vec<u8>, String> }
/// Reads every service there is: in the folders, or in the files that were named.
fn gather(own: bool, files: &[String]) -> (Vec<Service>, Vec<Refused>) {
    let (mut all, mut more): (Vec<Found>, Vec<Refused>) = (vec![], vec![]);
    for f in files {
        let p = Path::new(f);
        all.push(Found { whose: Whose::Admin, folder: p.parent().unwrap_or(p).to_string_lossy().into_owned(), name: p.file_name().unwrap_or_default().to_string_lossy().into_owned(), text: contents(p, true) });
    }
    for (whose, folder) in [(Whose::Axiom, OWN), (Whose::Admin, ADMIN)] {
        if !files.is_empty() || own && whose != Whose::Axiom { continue; }
        let mut names: Vec<String> = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".service")).collect();
        names.sort();
        let room = MOST - all.len();
        if names.len() > room { more.push(Refused { name: String::new(), whose, folder: folder.into(), why: format!("{} files in {folder} aren't used: AXIOM takes {MOST} services at most.", names.len() - room) }); }
        for name in names.into_iter().take(room) { all.push(Found { whose, folder: folder.into(), text: contents(&Path::new(folder).join(&name), false), name }); }
    }
    // One that can't be read keeps its name as well, and gets its own reason: this isn't text.
    let given: Vec<File> = all.iter().map(|f| File { whose: f.whose, folder: &f.folder, name: &f.name, text: f.text.as_deref().unwrap_or(b"\xFF") }).collect();
    let (services, mut refused) = read::gather(&given);
    for f in &all {
        let Err(why) = &f.text else { continue };
        if let Some(r) = refused.iter_mut().find(|r| f.name.strip_suffix(".service") == Some(&r.name) && r.why.ends_with(" isn't text.")) { r.why = format!("{} in {} isn't used: {why}", read::short(&f.name), r.folder); }
    }
    refused.extend(more);
    (services, refused)
}

// ---- The watcher ----

#[derive(Default)]
struct Live { /** The main program, until it was waited for. */ pid: i64, /** Until nobody is left in it. */ group: i64, out: Option<fs::File>, ready: Option<fs::File>, said: Vec<u8>, lines: Lines, /** To be written down. */ text: String, socket: Option<OwnedFd>, /** Its name, and the number of the file that got it. */ path: Option<(String, u64)> }
struct Client { id: u64, s: UnixStream, got: Vec<u8>, asked: bool, say: Option<Vec<u8>>, until: u64 }
struct Watcher { w: Watch, live: Vec<Live>, clients: Vec<Client>, last: u64, own: bool, files: Vec<String>, began: Instant, write_at: Option<u64>, dirty: bool, gone: bool }

/// Moves a file up and out of the way. The copy closes when a program starts.
fn lift(f: OwnedFd) -> io::Result<OwnedFd> { let n = call(72, [f.as_raw_fd() as u64, 1030, HIGH]); if n < 0 { Err(io::Error::from_raw_os_error(-n as i32)) } else { Ok(unsafe { OwnedFd::from_raw_fd(n as i32) }) } }
fn pipe() -> io::Result<(fs::File, OwnedFd)> { let (r, w) = io::pipe()?; Ok((lift(r.into())?.into(), lift(w.into())?)) }
fn never_waits(f: &impl AsRawFd) { call(72, [f.as_raw_fd() as u64, 4, 0o4000]); }

fn watcher(own: bool, files: &[&str]) -> bool {
    std::panic::set_hook(Box::new(|p| mistake(&format!("Services stopped by a mistake of their own: {p}"))));
    if UnixStream::connect(SOCKET).is_ok() { eprintln!("Services are running already."); return false; }
    let _ = fs::create_dir_all(RUN);
    if is_socket(SOCKET) { let _ = fs::remove_file(SOCKET); }
    let ear = match listen(SOCKET, 0o600).and_then(lift) { Ok(l) => UnixListener::from(l), Err(e) => { mistake(&format!("Services can't start: {SOCKET} can't be made ({e}).")); return false; } };
    never_waits(&ear);
    // Told through a file, so that `poll` waits for them too: the end of a child, and what asks this program to end.
    let mask = 1u64 << 16 | 1 << 14 | 1 << 1 | 1;
    call(14, [0, &raw const mask as u64, 0, 8]);
    let bell = call(289, [u64::MAX, &raw const mask as u64, 8, 0o2004000]);
    let bell: fs::File = match lift(unsafe { OwnedFd::from_raw_fd(bell as i32) }) { Ok(b) => b.into(), Err(e) => { mistake(&format!("Services can't start: {e}.")); return false; } };
    let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
    let (all, refused) = gather(own, &files);
    // From a watcher before this one. Nobody answers there any more.
    for s in &all { if let Some(Socket::Path(p)) = &s.socket { let p = place(p); if is_socket(&p) { let _ = fs::remove_file(p); } } }
    let began = Instant::now();
    let (w, first) = Watch::new(all, refused, &text(STATE), &text(RAN), Now { ms: 0, clock: clock() });
    let mut me = Watcher { w, live: vec![], clients: vec![], last: 0, own, files, began, write_at: None, dirty: false, gone: false };
    me.act(first);
    while !me.gone { me.round(&ear, &bell); }
    me.write_all();
    for c in &mut me.clients { if let Some(b) = &c.say { let _ = c.s.write(b); } }
    let _ = fs::remove_file(SOCKET);
    true
}
fn place(p: &str) -> String { p.strip_prefix("$RUN/").map_or(p.to_string(), |r| format!("{PERSON}/{r}")) }
/// Nobody else can connect before it has the right mode.
fn listen(p: &str, mode: u32) -> io::Result<OwnedFd> {
    let old = call(95, [0o177]);
    let l = UnixListener::bind(p);
    call(95, [old as u64]);
    let l = l?;
    fs::set_permissions(p, fs::Permissions::from_mode(mode))?;
    Ok(l.into())
}
fn person() { let _ = fs::create_dir_all("/run/user"); let _ = fs::DirBuilder::new().mode(0o700).create(PERSON); }

impl Watcher {
    fn now(&self) -> Now { Now { ms: self.began.elapsed().as_millis() as u64, clock: clock() } }
    fn live(&mut self, i: usize) -> &mut Live { while self.live.len() <= i { self.live.push(Live::default()); } &mut self.live[i] }
    /// Does what `watch.rs` says, and what follows from it.
    fn act(&mut self, todo: Vec<Do>) {
        let mut todo = VecDeque::from(todo);
        while let Some(d) = todo.pop_front() {
            match d {
                Do::Open(i) => if let Err(why) = self.open(i) { self.log(i, &why); },
                Do::Shut(i) => { let l = self.live(i); l.socket = None; if let Some((p, n)) = l.path.take() && number(&p) == Some(n) { let _ = fs::remove_file(p); } }
                Do::Start(i) => {
                    let r = self.start(i);
                    let now = self.now();
                    match r {
                        Ok(()) => { self.had_its_turn(i); todo.extend(self.w.started(i, now)); }
                        Err(why) => { todo.extend(self.w.ended(i, End::Cannot(why), now)); todo.extend(self.w.empty(i, now)); }
                    }
                }
                Do::Signal(i, s) => { let g = self.live(i).group; if g > 0 { call(62, [-g as u64, s as u64]); } }
                Do::Log(i, t) => self.log(i, &t),
                Do::Notice(title, text) => { userland::message(&title, &text); }
                Do::Remember => self.dirty = true,
                Do::Read => { let (all, refused) = gather(self.own, &self.files); let now = self.now(); todo.extend(self.w.read_again(all, refused, now)); }
                Do::Answer(who, ok, lines) => self.answer(who, ok, &lines),
                Do::List(who) => { let l = self.table(); self.answer(who, true, &l); }
                Do::Gone => self.gone = true,
            }
        }
        // Before whoever asked can hear that it is done.
        if std::mem::take(&mut self.dirty) { self.remember(); }
    }
    fn remember(&self) {
        let _ = fs::DirBuilder::new().recursive(true).mode(0o700).create("/var/lib/axiom");
        let new = format!("{STATE}.new");
        let done = open(fs::OpenOptions::new().create(true).write(true).truncate(true), &new).and_then(|mut f| f.write_all(self.w.state().as_bytes())).and_then(|_| fs::rename(&new, STATE));
        if let Err(e) = done { mistake(&format!("What services were told can't be written down: {e}.")); }
    }
    fn had_its_turn(&self, i: usize) {
        let s = self.w.service(i);
        if s.when != When::Always && let Ok(mut f) = open(fs::OpenOptions::new().create(true).append(true), RAN) { let _ = writeln!(f, "{}", s.name); }
    }

    /// One wait, and whatever came.
    fn round(&mut self, ear: &UnixListener, bell: &fs::File) {
        const IN: u64 = 1;
        #[derive(Clone, Copy)]
        enum Who { Bell, Ear, Out(usize), Ready(usize), Client(u64) }
        // In each: the file, then what is asked for in 16 bits and what is there in 16 more.
        let mut files = vec![[bell.as_raw_fd() as u32, IN as u32], [ear.as_raw_fd() as u32, IN as u32]];
        let mut who = vec![Who::Bell, Who::Ear];
        for (i, l) in self.live.iter().enumerate() {
            for (f, w) in [(&l.out, Who::Out(i)), (&l.ready, Who::Ready(i))] { if let Some(f) = f { files.push([f.as_raw_fd() as u32, IN as u32]); who.push(w); } }
        }
        for c in &self.clients { files.push([c.s.as_raw_fd() as u32, if c.say.is_some() { 4 } else if c.asked { 0 } else { 1 }]); who.push(Who::Client(c.id)); }
        let ms = self.now().ms;
        // Nobody says when a group is empty: the end of a child's child is told to nobody.
        let looks = self.live.iter().any(|l| l.pid == 0 && l.group > 0).then_some(ms + 50);
        let until = self.w.next().into_iter().chain(self.write_at).chain(looks).chain(self.clients.iter().filter(|c| !c.asked || c.say.is_some()).map(|c| c.until)).min();
        let wait = until.map_or(-1, |t| t.saturating_sub(ms).min(1 << 30) as i64);
        let n = call(7, [files.as_mut_ptr() as u64, files.len() as u64, wait as u64]);
        let there: Vec<Who> = if n > 0 { files.iter().zip(&who).filter(|(f, _)| f[1] >> 16 != 0).map(|(_, w)| *w).collect() } else { vec![] };
        for w in there {
            match w {
                Who::Bell => self.bell(bell),
                Who::Out(i) => self.hear(i, 1),
                Who::Ready(i) => self.ready(i),
                Who::Client(id) => self.client(id),
                Who::Ear => self.accept(ear),
            }
        }
        for i in 0..self.live.len() {
            let l = &self.live[i];
            if l.pid == 0 && l.group > 0 && call(62, [-l.group as u64, 0]) < 0 { self.empty(i); }
        }
        let now = self.now();
        let d = self.w.tick(now);
        self.act(d);
        if self.write_at.is_some_and(|t| t <= now.ms) { self.write_all(); }
        let late: Vec<u64> = self.clients.iter().filter(|c| (!c.asked || c.say.is_some()) && c.until <= now.ms).map(|c| c.id).collect();
        for id in late { self.leave_out(id); }
    }
    fn bell(&mut self, mut bell: &fs::File) {
        let mut b = [0u8; 128];
        while bell.read(&mut b).is_ok_and(|n| n == 128) {
            if b[0] != 17 { let now = self.now(); let d = self.w.leave(now); self.act(d); continue; }
        }
        loop {
            let mut s = 0i32;
            let pid = call(61, [u64::MAX, &raw mut s as u64, 1, 0]);
            if pid <= 0 { return; }
            let Some(i) = self.live.iter().position(|l| l.pid == pid) else { continue };
            self.live[i].pid = 0;
            // What it said last comes before the line that it ended.
            self.hear(i, 16);
            let now = self.now();
            let d = self.w.ended(i, if s & 127 == 0 { End::Code(s >> 8 & 255) } else { End::Signal(s & 127) }, now);
            self.act(d);
        }
    }
    fn empty(&mut self, i: usize) {
        self.hear(i, 16);
        // Somebody in another group may still have the other end. What they say from now on is nobody's.
        let l = &mut self.live[i];
        (l.group, l.out, l.ready) = (0, None, None);
        if let Some(rest) = l.lines.rest() { self.log(i, &rest); }
        let now = self.now();
        let d = self.w.empty(i, now);
        self.act(d);
        self.write(i);
    }
    /// Takes what a service said, but no more than so many pieces: others want their turn.
    fn hear(&mut self, i: usize, most: usize) {
        let mut b = [0u8; 16384];
        for _ in 0..most {
            let l = &mut self.live[i];
            let Some(f) = &mut l.out else { return };
            match f.read(&mut b) {
                Ok(0) => { l.out = None; if let Some(rest) = l.lines.rest() { self.log(i, &rest); } return; }
                Ok(n) => for s in l.lines.push(&b[..n]) { self.log(i, &s); },
                Err(_) => return,
            }
        }
    }
    fn ready(&mut self, i: usize) {
        let l = &mut self.live[i];
        let mut b = [0u8; 64];
        match l.ready.as_mut().map(|f| f.read(&mut b)) {
            Some(Ok(n)) if n > 0 && l.said.len() < 1024 => l.said.extend(&b[..n]),
            Some(Err(e)) if e.kind() == io::ErrorKind::WouldBlock => return,
            _ => l.ready = None,
        }
        if l.said.split_inclusive(|b| *b == b'\n').any(|l| l == b"ready\n") { l.said.clear(); l.ready = None; let now = self.now(); let d = self.w.ready(i, now); self.act(d); }
    }

    // ---- Those who ask ----

    fn accept(&mut self, ear: &UnixListener) {
        for _ in 0..CLIENTS {
            let Ok(s) = ear.accept().and_then(|(s, _)| lift(s.into())) else { return };
            never_waits(&s);
            self.last += 1;
            self.clients.push(Client { id: self.last, s: s.into(), got: vec![], asked: false, say: None, until: self.now().ms + PATIENCE });
            if self.clients.len() > CLIENTS {
                let old = &self.clients[..CLIENTS];
                let out = old.iter().find(|c| !c.asked).unwrap_or(&old[0]).id;
                self.leave_out(out);
            }
        }
    }
    fn leave_out(&mut self, id: u64) { self.clients.retain(|c| c.id != id); self.w.forget(id); }
    fn client(&mut self, id: u64) {
        let Some(c) = self.clients.iter_mut().find(|c| c.id == id) else { return };
        if let Some(b) = &mut c.say {
            match c.s.write(b) { Ok(n) if n < b.len() => { b.drain(..n); } Err(e) if e.kind() == io::ErrorKind::WouldBlock => {} _ => self.leave_out(id) }
            return;
        }
        let mut b = [0u8; 1024];
        // One that asked already is only here because it went away.
        let n = if c.asked { 0 } else { match c.s.read(&mut b) { Ok(n) => n, Err(e) if e.kind() == io::ErrorKind::WouldBlock => return, Err(_) => 0 } };
        if n == 0 { return self.leave_out(id); }
        c.got.extend(&b[..n]);
        let end = c.got.iter().position(|b| *b == b'\n');
        if end.unwrap_or(c.got.len()) >= 1024 { c.asked = true; return self.answer(id, false, &["That request is too long.".into()]); }
        let Some(end) = end else { return };
        c.asked = true;
        let line = String::from_utf8_lossy(&c.got[..end]).into_owned();
        if line == "logs" { self.write_all(); return self.answer(id, true, &[]); }
        let now = self.now();
        let d = self.w.asked(id, &line, now);
        self.act(d);
    }
    fn answer(&mut self, who: u64, ok: bool, lines: &[String]) {
        let until = self.now().ms + PATIENCE;
        let Some(c) = self.clients.iter_mut().find(|c| c.id == who) else { return };
        c.say = Some([if ok { "ok" } else { "no" }].into_iter().chain(lines.iter().map(|l| &l[..])).chain(["."]).flat_map(|l| [l, "\n"]).collect::<String>().into_bytes());
        c.until = until;
    }
    fn table(&self) -> Vec<String> {
        let memory = |i: usize| self.live.get(i).filter(|l| l.pid > 0).and_then(|l| fs::read_to_string(format!("/proc/{}/status", l.pid)).ok()).and_then(|t| t.lines().find_map(|l| l.strip_prefix("VmRSS:")?.trim().strip_suffix(" kB")?.trim().parse::<u64>().ok())).unwrap_or(0) * 1024;
        self.w.rows().iter().map(|r| format!("{}\t{}\t{}\t{}\t{}\t{}", r.name, match r.state { State::On => "on", State::Waiting => "waiting", State::Off => "off", State::Ended => "ended", State::GivenUp => "given-up" }, r.since, memory(r.i),
            match r.whose { Whose::Axiom => "AXIOM's", Whose::Admin => "the administrator's", Whose::App => "an app's", Whose::Person => "yours" }, r.says)).chain(self.w.refused().iter().map(|r| format!("-\t{r}"))).collect()
    }

    // ---- Starting ----

    fn open(&mut self, i: usize) -> Result<(), String> {
        let s = self.w.service(i).clone();
        let l = self.live(i);
        // One whose name somebody took away can't be reached any more.
        if l.socket.is_some() { if l.path.as_ref().is_none_or(|(p, n)| number(p) == Some(*n)) { return Ok(()); } (l.socket, l.path) = (None, None); }
        match &s.socket {
            None => {}
            Some(Socket::Port(n)) => l.socket = Some(TcpListener::bind(("127.0.0.1", *n)).and_then(|t| lift(t.into())).map_err(|e| format!("its port {n} can't be had ({e})."))?),
            Some(Socket::Path(p)) => {
                if p.starts_with("$RUN/") { person(); }
                let p = place(p);
                let _ = fs::create_dir_all(Path::new(&p).parent().unwrap_or(Path::new("/")));
                if let Some(k) = self.live.iter().position(|l| l.path.as_ref().is_some_and(|(q, n)| *q == p && number(q) == Some(*n))) { return Err(format!("Its socket {p} belongs to {}.", self.w.service(k).name)); }
                if is_socket(&p) { let _ = fs::remove_file(&p); } else if fs::symlink_metadata(&p).is_ok() { return Err(format!("something else is at {p}, where its socket belongs.")); }
                let made = listen(&p, s.mode).and_then(lift).map_err(|e| format!("its socket {p} can't be made ({e})."))?;
                let l = self.live(i);
                (l.socket, l.path) = (Some(made), number(&p).map(|n| (p, n)));
            }
        }
        Ok(())
    }
    fn start(&mut self, i: usize) -> Result<(), String> {
        self.open(i)?;
        let s = self.w.service(i).clone();
        if let Some(why) = userland::explain(&s.run[0]) { return Err(why); }
        if s.user == "person" { person(); }
        let failed = |e: io::Error| format!("{e}.");
        let text = |t: String| CString::new(t).map_err(|_| "a zero in its file.".to_string());
        let null = lift(fs::OpenOptions::new().read(true).open("/dev/null").map_err(failed)?.into()).map_err(failed)?;
        let ((out, says), (mut why, tells)) = (pipe().map_err(failed)?, pipe().map_err(failed)?);
        let (ready, ready_w) = if s.says_so { let (r, w) = pipe().map_err(failed)?; never_waits(&r); (Some(r), Some(w)) } else { (None, None) };
        never_waits(&out);
        let mut env = vec![format!("AXIOM_SERVICE={}", s.name), "PATH=/bin:/usr/bin:/usr/local/bin".into(), "HOME=/home".into(), "USER=root".into()];
        if s.user == "person" { env.push(format!("XDG_RUNTIME_DIR={PERSON}")); }
        if s.says_so { env.push("AXIOM_READY=4".into()); }
        let socket = self.live(i).socket.as_ref().map(|f| f.as_raw_fd());
        if socket.is_some() { env.extend(["LISTEN_FDS=1".into(), format!("LISTEN_FDNAMES={}", s.name)]); }
        let args = s.run.iter().map(|a| text(a.clone())).collect::<Result<Vec<_>, _>>()?;
        let env = env.into_iter().map(text).collect::<Result<Vec<_>, _>>()?;
        // Only the new program knows its number. It writes it in here itself.
        let mut own = *b"LISTEN_PID=\0\0\0\0\0\0\0\0\0\0\0\0";
        let args: Vec<u64> = args.iter().map(|a| a.as_ptr() as u64).chain([0]).collect();
        let env: Vec<u64> = env.iter().map(|a| a.as_ptr() as u64).chain(socket.map(|_| own.as_mut_ptr() as u64)).chain([0]).collect();
        let pid = call(57, []);
        if pid == 0 { child([null.as_raw_fd(), says.as_raw_fd(), says.as_raw_fd(), socket.unwrap_or(-1), ready_w.as_ref().map_or(-1, |f| f.as_raw_fd())], tells.as_raw_fd(), &args, &env, &mut own); }
        if pid < 0 { return Err(failed(io::Error::from_raw_os_error(-pid as i32))); }
        drop((tells, says, ready_w));
        // This ends at once: with the start of the program, which closes the other end, or with the reason why there is none.
        let mut n = [0u8; 4];
        if why.read_exact(&mut n).is_ok() { call(61, [pid as u64, 0, 0, 0]); return Err(failed(io::Error::from_raw_os_error(i32::from_ne_bytes(n)))); }
        let l = self.live(i);
        (l.pid, l.group, l.out, l.ready, l.lines) = (pid, pid, Some(out), ready, Lines::default());
        l.said.clear();
        Ok(())
    }

    // ---- What they said ----

    fn log(&mut self, i: usize, line: &str) {
        let (at, t) = (self.now().ms + COLLECT, stamp(clock()));
        self.write_at.get_or_insert(at);
        let l = self.live(i);
        l.text.extend([&t, " ", line, "\n"]);
        if l.text.len() >= PLENTY { self.write(i); }
    }
    fn write_all(&mut self) {
        self.write_at = None;
        if self.live.iter().all(|l| l.text.is_empty()) { return; }
        let mut taken = taken();
        for i in 0..self.live.len() { self.write_to(i, &mut taken); }
    }
    fn write(&mut self, i: usize) { if !self.live(i).text.is_empty() { self.write_to(i, &mut taken()); } }
    fn write_to(&mut self, i: usize, taken: &mut HashMap<String, u64>) {
        let text = std::mem::take(&mut self.live(i).text);
        if text.is_empty() { return; }
        let _ = fs::DirBuilder::new().recursive(true).create(LOGS);
        let (new, old) = (format!("{}.log", self.w.service(i).name), format!("{}.log.1", self.w.service(i).name));
        let size = |t: &HashMap<String, u64>, n: &str| t.get(n).copied().unwrap_or(0);
        let (a, b) = (size(taken, &new), size(taken, &old));
        let mut s = [0u64; 15];
        call(137, [c"/var/log/services".as_ptr() as u64, s.as_mut_ptr() as u64]);
        match watch::room(a, b, taken.values().sum::<u64>() - a - b, text.len() as u64, s[1].saturating_mul(s[4])) {
            Room::Drop => return,
            Room::Turn => { let _ = fs::rename(format!("{LOGS}/{new}"), format!("{LOGS}/{old}")); taken.insert(old, a); taken.insert(new.clone(), 0); }
            Room::Write => {}
        }
        let done = open(fs::OpenOptions::new().create(true).append(true), &format!("{LOGS}/{new}")).and_then(|mut f| f.write_all(text.as_bytes()));
        if done.is_ok() { *taken.entry(new).or_insert(0) += text.len() as u64; }
    }
}
/// How large each log is.
fn taken() -> HashMap<String, u64> { fs::read_dir(LOGS).into_iter().flatten().flatten().filter_map(|e| Some((e.file_name().into_string().ok()?, e.metadata().ok()?.len()))).collect() }

/// What a new program does before it is the service. It is a copy of the watcher, so nothing here may ask for memory or stop with a panic.
fn child(files: [i32; 5], tells: i32, args: &[u64], env: &[u64], own: &mut [u8; 23]) -> ! {
    let (none, plain) = (0u64, [0u64; 4]);
    // Everything at its default before a signal can come: Rust ignores 13, and the watcher holds 15 back.
    for n in 1..=64u64 { call(13, [n, plain.as_ptr() as u64, 0, 8]); }
    call(14, [2, &raw const none as u64, 0, 8]);
    call(112, []);
    call(80, [c"/".as_ptr() as u64]);
    call(95, [0o022]);
    for (to, from) in files.into_iter().enumerate() { if from < 0 { call(3, [to as u64]); } else { call(33, [from as u64, to as u64]); } }
    call(436, [5, tells as u64 - 1, 0]);
    call(436, [tells as u64 + 1, u32::MAX as u64, 0]);
    let (mut pid, mut digits) = (call(39, []) as u64, 1);
    let mut n = pid;
    while n > 9 { n /= 10; digits += 1; }
    for b in own.iter_mut().skip(11).take(digits).rev() { *b = b'0' + (pid % 10) as u8; pid /= 10; }
    let e = -call(59, [args.first().copied().unwrap_or(0), args.as_ptr() as u64, env.as_ptr() as u64]) as i32;
    call(1, [tells as u64, &raw const e as u64, 4]);
    loop { call(231, [127]); }
}
