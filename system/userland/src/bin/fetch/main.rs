//! `fetch ADDRESS [FILE]`: gets one file from a website, if it can be sure who answers. docs/specs/49-cryptography.md has the rules; `http.rs` reads what
//! is typed and what a server says, and of this folder only this file makes system calls.
//! Nothing changes whom it trusts: no option, and no variable of the terminal it is started from.
mod http;
use crypto::web::{No, Trust, Why, Web, web};
use http::{Address, Body, Doubt, address, ask, file_name, follow, head};
use std::{ffi::OsString, fs::{self, File}, io::{self, ErrorKind, Read, Write}, net::{TcpStream, ToSocketAddrs}, path::{Path, PathBuf}, time::{Duration, Instant, SystemTime}};

const ROOTS: &str = "/axiom/roots.pem";
const CONNECT: Duration = Duration::from_secs(15);
const SILENCE: Duration = Duration::from_secs(60);
const REDIRECTS: u32 = 5;
const USE: &str = "Use:\n  fetch ADDRESS        get a file from a website, under the name it has there\n  fetch ADDRESS FILE   the same, under another name\n  fetch ADDRESS -      only show it\nAddresses begin with https://. Nothing that is already there is written over.";

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let (from, to) = match read(&args) { Ok(t) => t, Err(why) => { eprintln!("{why}"); std::process::exit(2); } };
    if let Err(why) = fetch(from, to) { if !why.is_empty() { eprintln!("{why}"); } std::process::exit(1); }
}
/// What was typed. No file: the screen.
fn read(args: &[OsString]) -> Result<(Address, Option<PathBuf>), String> {
    let (from, to) = match args { [a] => (a, None), [a, f] if !f.is_empty() => (a, Some(f)), _ => return Err(USE.into()) };
    let from = from.to_string_lossy();
    if from.starts_with('-') { return Err(USE.into()); }
    let from = address(&from)?;
    let to = match to {
        Some(f) => (f != "-").then(|| f.into()),
        None => Some(file_name(&from).ok_or("That address doesn't end in a name for the file. Type one after it, or - to only look at it.")?.into()),
    };
    Ok((from, to))
}

/// The file while it isn't whole yet. Goes away with this, whatever happens, because `new` only ever takes a name that was free.
struct Part { at: PathBuf, file: File }
impl Part {
    fn new(to: &Path) -> Result<Part, String> {
        let mut at = to.as_os_str().to_owned();
        at.push(".part");
        let at = PathBuf::from(at);
        if to.symlink_metadata().is_ok() { return Err(format!("{} is already there. Nothing was fetched.", to.display())); }
        match File::create_new(&at) {
            Ok(file) => Ok(Part { at, file }),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => Err(format!("{} is there from an earlier try. Delete it first.", at.display())),
            Err(e) => Err(unwritten(to, &e)),
        }
    }
    /// A second name, and then not the first: unlike a new name for it, that never takes the place of a file that came meanwhile.
    fn keep(self, to: &Path) -> Result<(), String> {
        fs::hard_link(&self.at, to).map_err(|e| if e.kind() == ErrorKind::AlreadyExists { format!("{} is already there. Nothing was kept.", to.display()) } else { unwritten(to, &e) })
    }
}
impl Drop for Part { fn drop(&mut self) { let _ = fs::remove_file(&self.at); } }
fn unwritten(to: &Path, e: &io::Error) -> String {
    let why = match e.kind() {
        ErrorKind::StorageFull => return "There is no more room. Nothing was kept.".into(),
        ErrorKind::NotFound => "there is no such folder".into(), ErrorKind::NotADirectory => "that isn't a folder".into(), ErrorKind::InvalidFilename => "the name is too long".into(), _ => e.to_string(),
    };
    format!("{} can't be written: {why}.", to.display())
}

fn fetch(mut from: Address, to: Option<PathBuf>) -> Result<(), String> {
    let mut part = to.as_deref().map(Part::new).transpose()?;
    let trust = fs::read(ROOTS).ok().and_then(|b| Trust::read(&b)).ok_or("AXIOM's list of whom to trust is missing or damaged. Nothing was fetched.")?;
    for on in 0.. {
        let name = &from.name;
        let cut = || format!("The connection to {name} ended before everything was there. Nothing was kept.");
        let odd = || format!("What {name} answered makes no sense. Nothing was kept.");
        let mut w = connect(&from, &trust)?;
        w.write_all(&ask(&from)).and_then(|_| w.flush()).map_err(|_| cut())?;
        let (mut b, mut more) = (vec![], vec![0; 16 << 10]);
        let (h, at) = loop {
            if let Some(h) = head(&b).map_err(|_| odd())? { break h; }
            match next(&mut w, &mut more) { Ok(0) | Err(_) => return Err(cut()), Ok(n) => b.extend_from_slice(&more[..n]) }
        };
        if h.status != 200 {
            let on = h.to.filter(|_| matches!(h.status, 301 | 302 | 303 | 307 | 308) && on < REDIRECTS).and_then(|t| follow(&from, &t).ok());
            from = on.ok_or_else(|| format!("{name} answered {} instead of the file. Nothing was kept.", h.status))?;
            continue;
        }
        let (mut body, mut size, mut lost, mut ended) = (Body::new(h.size), 0, None, false);
        let mut put = |d: &[u8]| {
            size += d.len() as u64;
            match &mut part { Some(p) => p.file.write_all(d), None => { let mut s = io::stdout().lock(); s.write_all(d).and_then(|_| s.flush()) } }.inspect_err(|e| lost = Some(io::Error::from(e.kind())))
        };
        let mut done = body.take(&b[at..], &mut put);
        while done.is_ok() && !body.whole(ended) {
            match next(&mut w, &mut more) { Ok(0) if ended => break, Ok(0) => ended = true, Ok(n) => done = body.take(&more[..n], &mut put), Err(_) => return Err(cut()) }
        }
        return match (lost, done, to) {
            // Whoever was reading has seen enough.
            (Some(e), ..) if e.kind() == ErrorKind::BrokenPipe => Err(String::new()),
            (Some(e), _, to) => Err(unwritten(to.as_deref().unwrap_or(Path::new("It")), &e)),
            (_, Err(_), _) => Err(odd()),
            _ if !body.whole(ended) => Err(cut()),
            (_, _, Some(to)) => { part.take().map_or(Ok(()), |p| p.keep(&to))?; println!("Saved as {} ({size} bytes).", to.display()); Ok(()) }
            _ => Ok(()),
        };
    }
    Ok(())
}
fn next(w: &mut Web<TcpStream>, b: &mut [u8]) -> io::Result<usize> { loop { match w.read(b) { Err(e) if e.kind() == ErrorKind::Interrupted => {} r => return r } } }

/// A connection to somebody who is who they say.
fn connect(to: &Address, trust: &Trust) -> Result<Web<TcpStream>, String> {
    let (name, silent) = (&to.name, format!("{} doesn't answer.", to.name));
    let end = Instant::now() + CONNECT;
    let mut all = (&name[..], to.port).to_socket_addrs().map_err(|_| format!("There is no address for {name}, or no network."))?;
    let line = all.find_map(|a| TcpStream::connect_timeout(&a, end.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())?).ok()).ok_or(&silent[..])?;
    line.set_read_timeout(Some(SILENCE)).and_then(|_| line.set_write_timeout(Some(SILENCE))).map_err(|_| &silent[..])?;
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    web(name, trust, now, line).map_err(|no| match no {
        No::Unsure(why) => http::refusal(name, match why { Why::Stranger => Doubt::Stranger, Why::Name => Doubt::Name, Why::Time => Doubt::Time, Why::Broken => Doubt::Broken }, &http::day(now)),
        No::Line(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => silent.clone(),
        No::Speech | No::Line(_) => format!("{name} doesn't speak a secure connection that AXIOM accepts."),
    })
}
