//! Plays a tone: `beep [HERTZ [MILLISECONDS]]`.
use std::{fs::OpenOptions, io::Write, os::fd::AsRawFd};
use userland::syscall;

const USAGE: &str = "beep plays tones from 20 to 20000 hertz, for 1 to 60000 milliseconds. Example: beep 440 500";
const RATE: usize = 48000;

fn play(hertz: f64, ms: usize) -> std::io::Result<()> {
    let mut to = OpenOptions::new().write(true).open("/dev/dsp")?;
    let number = to.as_raw_fd() as u64;
    let ask = |request: u64, mut n: i32| match syscall(16, [number, request, &mut n as *mut i32 as u64, 0, 0, 0]) { 0 => Ok(()), e => Err(std::io::Error::from_raw_os_error(-e as i32)) };
    for (request, n) in [(0xC0045005, 16), (0xC0045006, 1), (0xC0045002, RATE as i32)] { ask(request, n)?; }
    let frames = RATE * ms / 1000;
    // Louder and quieter within 5 ms, or it would begin and end with a crack.
    let edge = (RATE / 200).min(frames / 2).max(1);
    let sample = |i: usize| (i as f64 * hertz * std::f64::consts::TAU / RATE as f64).sin() * 8000.0 * (i.min(frames - 1 - i) as f64 / edge as f64).min(1.0);
    let mut at = 0;
    while at < frames {
        let end = (at + RATE / 10).min(frames);
        to.write_all(&(at..end).flat_map(|i| (sample(i) as i16).to_le_bytes()).collect::<Vec<u8>>())?;
        at = end;
    }
    ask(0x5001, 0)
}
fn main() {
    let a: Option<Vec<usize>> = std::env::args_os().skip(1).map(|a| a.to_str()?.parse().ok()).collect();
    let (hertz, ms) = match a.as_deref() { Some([]) => (880, 120), Some([h]) => (*h, 200), Some([h, ms]) => (*h, *ms), _ => (0, 0) };
    if !(20..=20000).contains(&hertz) || !(1..=60000).contains(&ms) { eprintln!("{USAGE}"); std::process::exit(2); }
    if let Err(e) = play(hertz as f64, ms) {
        eprintln!("{}", match e.raw_os_error() { Some(16) => "Too many programs are playing sound now. Close one of them first.".into(), Some(12) => "There isn't enough free memory to play sound.".into(), _ => format!("The tone couldn't be played: {e}") });
        std::process::exit(1);
    }
}
