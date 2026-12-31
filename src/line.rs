//! The line on which AXIOM says what is on its screen and what it has taken in (101): this computer's end of it.
use crate::words::Reader;
use std::{io::{self, Read, Write}, os::unix::net::{UnixListener, UnixStream}, path::{Path, PathBuf}, process::Command, sync::mpsc::{Receiver, RecvTimeoutError, channel}, time::{Duration, Instant}};

/// Why there is no answer.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Silence { /** The line is closed: the virtual computer is gone. */ Closed, /** AXIOM started anew, or is about to, before it had answered. */ Again, /** Nothing came in the time there was. */ Slow }
/// A place at which the virtual computer calls as soon as it starts, so that nothing is missed.
pub struct Waiting { at: PathBuf, place: UnixListener }
/// What the kernel says when it can be asked, once for each start. A restart right after it may lose it on the way.
const HELLO: &str = "axiom driven 1";
pub struct Line {
    to: UnixStream, came: Receiver<Vec<u8>>, rest: Vec<u8>,
    /// AXIOM can be asked. Before that, and once it is known to restart, whatever is sent counts as typed at the firmware.
    up: bool, /** Answers may still be under way that nobody waits for any more. */ doubt: bool, asked: u64, closed: bool,
}
/// The first number for `echo`: larger than whatever else an answer can be, or a late one would be taken for it.
const FIRST: u64 = 1 << 48;

/// Tells QEMU to connect the second serial port, and AXIOM to answer there; without `how` nobody tells AXIOM. Call it after the log's `-serial` was given: QEMU counts them in their order.
pub fn give(c: &mut Command, at: &Path, how: Option<&str>) -> io::Result<Waiting> {
    let place = UnixListener::bind(at)?;
    place.set_nonblocking(true)?;
    c.arg("-serial").arg(format!("unix:{}", crate::plain(at)));
    if let Some(how) = how { c.args(["-fw_cfg", &format!("name=opt/axiom/driven,string={how}")]); }
    Ok(Waiting { at: at.into(), place })
}
impl Waiting {
    pub fn line(self, time: Duration) -> io::Result<Line> {
        let end = Instant::now() + time;
        let to = loop {
            match self.place.accept() {
                Ok((s, _)) => break s,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock && Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
                Err(e) => return Err(e),
            }
        };
        to.set_nonblocking(false)?;
        // Somebody has to read all the time: such a line is full after a few hundred single bytes, and the firmware would wait for ever.
        let (mut from, (put, came)) = (to.try_clone()?, channel());
        std::thread::spawn(move || { let mut b = [0; 4096]; while let Ok(n @ 1..) = from.read(&mut b) && put.send(b[..n].to_vec()).is_ok() {} });
        Ok(Line { to, came, rest: Vec::new(), up: false, doubt: false, asked: FIRST, closed: false })
    }
}
impl Drop for Waiting { fn drop(&mut self) { let _ = std::fs::remove_file(&self.at); } }
impl Drop for Line { fn drop(&mut self) { let _ = self.to.shutdown(std::net::Shutdown::Both); } }
impl Line {
    /// The next whole line.
    fn next(&mut self, end: Instant) -> Result<String, Silence> {
        loop {
            if let Some(n) = self.rest.iter().position(|b| *b == b'\n') {
                let l: Vec<u8> = self.rest.drain(..=n).collect();
                let l = String::from_utf8_lossy(&l[..n]).trim_end_matches('\r').to_string();
                // The firmware doesn't end its last line.
                if l.ends_with(HELLO) { (self.up, self.doubt) = (true, true); return Err(Silence::Again); }
                return Ok(l);
            }
            match self.came.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(b) => {
                    self.rest.extend(b);
                    // AXIOM never sends such a character, and the firmware begins with one: AXIOM is gone, and will be back.
                    if self.up && let Some(n) = self.rest.iter().position(|b| *b < b' ' && !b"\r\n".contains(b)) { self.rest.drain(..n); self.up = false; return Err(Silence::Again); }
                }
                Err(RecvTimeoutError::Timeout) => return Err(Silence::Slow),
                Err(RecvTimeoutError::Disconnected) => { self.closed = true; return Err(Silence::Closed); }
            }
        }
    }
    /// Whether AXIOM can be asked now.
    pub fn up(&self) -> bool { self.up && !self.closed }
    /// Waits until AXIOM can be asked, and has answered. Whoever knows that it has just started, from its log, is answered by that start.
    pub fn begun(&mut self, time: Duration) -> Result<(), Silence> {
        let end = Instant::now() + time;
        loop {
            while !self.up { if let Err(e @ (Silence::Closed | Silence::Slow)) = self.next(end) { return Err(e); } }
            self.doubt = true;
            match self.ask("front", end.saturating_duration_since(Instant::now())) { Ok(_) => return Ok(()), Err(Silence::Again) => {} Err(e) => return Err(e) }
        }
    }
    /// From now on nothing is asked until AXIOM has started again.
    pub fn restarts(&mut self) { self.up = false; }
    /// It stayed on after all, and can be asked again.
    pub fn stays(&mut self) { (self.up, self.doubt) = (true, true); }
    fn send(&mut self, what: &str) -> Result<(), Silence> { self.to.write_all(what.as_bytes()).map_err(|_| { self.closed = true; Silence::Closed }) }
    fn answer(&mut self, end: Instant) -> Result<Vec<String>, Silence> {
        let mut r = Reader::default();
        loop {
            match self.next(end) {
                Ok(l) => if let Some(all) = r.line(&l) { return Ok(all); },
                Err(e) => { self.doubt = true; return Err(e); }
            }
        }
    }
    /// Sends this whether anybody listens or not, and gives back all that comes in that time.
    pub fn shout(&mut self, what: &str, time: Duration) -> Vec<u8> {
        while self.came.try_recv().is_ok() {}
        self.doubt = true;
        let (_, end, mut all) = (self.send(what), Instant::now() + time, Vec::new());
        while let Ok(b) = self.came.recv_timeout(end.saturating_duration_since(Instant::now())) { all.extend(b); }
        all
    }
    /// One question and its answer, without the dot at its end.
    pub fn ask(&mut self, what: &str, time: Duration) -> Result<Vec<String>, Silence> {
        if !self.up() { return Err(if self.closed { Silence::Closed } else { Silence::Slow }); }
        let end = Instant::now() + time;
        if self.doubt {
            // Half a question may have got there, so its line is ended first.
            self.asked += 1;
            let n = self.asked.to_string();
            self.send(&format!("\necho {n}\n"))?;
            while self.answer(end)? != [&n[..]] {}
            self.doubt = false;
        }
        self.send(&format!("{what}\n"))?;
        self.answer(end)
    }
}
