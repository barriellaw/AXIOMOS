//! AXIOM's X11 display server: Linux programs with windows talk to it, and it opens AXIOM's own windows for them.
//! Only this file knows sockets and AXIOM's calls. `tree.rs` says what the requests do.
mod clip;
mod draw;
mod input;
mod present;
mod proto;
mod randr;
mod tree;
mod xi;
mod xkb;
use std::{fs, io::{ErrorKind, Read, Write}, os::{fd::AsRawFd, unix::{fs::PermissionsExt, net::{UnixListener, UnixStream}}}, time::Instant};
use userland::*;

static FONT: &[u8] = include_bytes!(concat!(env!("AXIOM_FONTS"), "/mono.bin"));
const PLACE: &str = "/tmp/.X11-unix/X0";
/// At most this much is read from one program before the others get their turn.
const PIECE: usize = 256 << 10;

struct Screen;
impl tree::Desktop for Screen {
    fn create(&mut self, title: &str, w: u16, h: u16, menu: Option<(u64, i32, i32)>) -> Option<u64> {
        let (of, x, y) = menu.unwrap_or_default();
        let n = syscall(WIN_CREATE, [cstr(title).as_ptr() as u64, w as u64, h as u64, of, x as u64, y as u64]);
        (n > 0).then_some(n as u64)
    }
    // One that has ended meanwhile is no program any more, and then the window stays the server's.
    fn is_for(&mut self, win: u64, process: i32) { syscall(WIN_FOR, [win, process as u64, 0, 0, 0, 0]); }
    fn raise(&mut self, win: u64) { syscall(WIN_RAISE, [win, 0, 0, 0, 0, 0]); }
    fn size(&mut self, win: u64, w: u16, h: u16) -> bool { syscall(WIN_SIZE, [win, w as u64, h as u64, 0, 0, 0]) >= 0 }
    fn paint(&mut self, win: u64, px: &[u32]) { syscall(WIN_PAINT, [win, px.as_ptr() as u64, 0, 0, 0, 0]); }
    fn title(&mut self, win: u64, t: &str) { syscall(WIN_TITLE, [win, cstr(t).as_ptr() as u64, 0, 0, 0, 0]); }
    fn close(&mut self, win: u64) { syscall(WIN_CLOSE, [win, 0, 0, 0, 0, 0]); }
    fn copied(&mut self) -> (u64, usize) { let mut count = 0u64; let n = syscall(CLIP_GET, [0, 0, &mut count as *mut u64 as u64, 0, 0, 0]); (count, n.max(0) as usize) }
    fn text(&mut self) -> Option<String> { clip_get().ok().map(|c| c.0) }
    fn copy(&mut self, text: &str) -> Option<u64> { clip_set(text).ok() }
    fn makers(&self, process: i32) -> Vec<i32> {
        // Its name can be anything, also something with brackets, so what comes after the last one counts.
        let before = |p: i32| { let b = fs::read(format!("/proc/{p}/stat")).ok()?; let end = b.iter().rposition(|c| *c == b')')?; std::str::from_utf8(&b[end + 1..]).ok()?.split_whitespace().nth(1)?.parse().ok() };
        std::iter::successors(Some(process), |p| before(*p)).take_while(|p| *p > 0).take(tree::MAKERS).collect()
    }
}

const IN: u32 = 1;
const OUT: u32 = 4;
const GONE: u32 = 8 | 16;
struct Poll(u64);
impl Poll {
    /// `how`: 1 adds, 2 takes away, 3 changes.
    fn set(&self, how: u64, fd: i32, want: u32, tag: u32) { syscall(233, [self.0, how, fd as u64, [want, tag, 0].as_ptr() as u64, 0, 0]); }
    fn wait(&self, ms: u64) -> Vec<(u32, u32)> {
        let mut e = [[0u32; 3]; 80];
        let n = syscall(232, [self.0, e.as_mut_ptr() as u64, 80, ms, 0, 0]);
        e.iter().take(n.max(0) as usize).map(|e| (e[1], e[0])).collect()
    }
}
struct Line { to: UnixStream, want: u32 }
impl Line {
    /// Sends what there is, as far as the program takes it. False: it is gone.
    fn send(&mut self, out: &mut std::collections::VecDeque<u8>) -> bool {
        while !out.is_empty() {
            match self.to.write(out.as_slices().0) { Ok(0) => return false, Ok(n) => { out.drain(..n); } Err(e) if e.kind() == ErrorKind::WouldBlock => break, Err(e) if e.kind() == ErrorKind::Interrupted => {} Err(_) => return false }
        }
        if out.is_empty() { out.shrink_to(1 << 16); }
        true
    }
}

fn main() {
    let _ = fs::create_dir_all("/tmp/.X11-unix");
    let _ = fs::set_permissions("/tmp/.X11-unix", fs::Permissions::from_mode(0o1777));
    // One left over from before would be in the way. Another server that is running keeps its place.
    if UnixStream::connect(PLACE).is_ok() { eprintln!("xserver: there is one already"); std::process::exit(1); }
    let _ = fs::remove_file(PLACE);
    let door = match UnixListener::bind(PLACE) { Ok(d) => d, Err(e) => { eprintln!("xserver: Linux programs can't open windows, because {PLACE} can't be made: {e}"); std::process::exit(1) } };
    let _ = door.set_nonblocking(true);
    let screen = syscall(SCREEN, [0; 6]);
    let mut server = tree::Server::new(Screen, ((screen >> 32) as u16, screen as u16), FONT);
    let space = syscall(SCREEN, [1, 0, 0, 0, 0, 0]);
    if space > 0 { server.space = ((space >> 32) as i32, space as i32); }
    server.input.layout = syscall(SETTINGS, [1, 0, 0, 0, 0, 0]) as u8;
    let (poll, start) = (Poll(syscall(291, [0x80000, 0, 0, 0, 0, 0]) as u64), Instant::now());
    let windows = syscall(WIN_WAIT, [0; 6]) as i32;
    poll.set(1, door.as_raw_fd(), IN, 0);
    poll.set(1, windows, IN, 1);
    let mut lines: Vec<Option<Line>> = (0..64).map(|_| None).collect();
    let mut bytes = vec![0u8; PIECE];
    loop {
        let more = (0..64).any(|who| server.busy(who).0);
        let ready = poll.wait(if more { 0 } else { server.next().unwrap_or(u64::MAX) });
        let now = || start.elapsed().as_millis() as u32;
        server.tick(now());
        let mut end = vec![];
        for (tag, what) in ready {
            match tag {
                0 => while let Ok((to, _)) = door.accept() {
                    let _ = to.set_nonblocking(true);
                    let Some(who) = server.connect() else { continue };
                    let (mut from, mut long) = ([0i32; 3], 12u32);
                    if syscall(55, [to.as_raw_fd() as u64, 1, 17, from.as_mut_ptr() as u64, &mut long as *mut u32 as u64, 0]) == 0 && let Some(c) = server.client(who) { c.process = from[0]; }
                    poll.set(1, to.as_raw_fd(), IN, who + 2);
                    lines[who as usize] = Some(Line { to, want: IN });
                },
                1 => { let mut e = [0u32; 6]; while syscall(WIN_EVENT, [e.as_mut_ptr() as u64, 0, 0, 0, 0, 0]) == 1 { server.event(e, now()); } }
                _ => {
                    let who = tag - 2;
                    let Some(line) = lines.get_mut(who as usize).and_then(|l| l.as_mut()) else { continue };
                    if what & IN != 0 {
                        match line.to.read(&mut bytes) { Ok(0) => end.push(who), Ok(n) => if !server.feed(who, &bytes[..n]) { end.push(who); }, Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {} Err(_) => end.push(who) }
                    } else if what & GONE != 0 { end.push(who); }
                }
            }
        }
        for who in 0..64 { if server.busy(who).0 && !end.contains(&who) && !server.feed(who, &[]) { end.push(who); } }
        server.flush();
        end.extend(server.dropped());
        for (who, l) in lines.iter_mut().enumerate() {
            let (who, Some(line)) = (who as u32, l.as_mut()) else { continue };
            if !line.send(server.output(who)) || end.contains(&who) { server.gone(who); poll.set(2, line.to.as_raw_fd(), 0, 0); *l = None; continue; }
            // A program is only listened to while there is room for what it says and for the answers.
            let want = if server.busy(who).1 { IN } else { 0 } | if server.output(who).is_empty() { 0 } else { OUT };
            if want != line.want { poll.set(3, line.to.as_raw_fd(), want, who + 2); line.want = want; }
        }
        for l in server.log.drain(..) { eprintln!("xserver: {l}"); }
    }
}
