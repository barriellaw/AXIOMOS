//! Copies and pastes text in a terminal: `program | clip` puts what the program prints on the clipboard, `clip --paste` prints what is there.
use std::io::{Read, Write, stdin, stdout};

const USAGE: &str = "clip copies the text it is sent: echo hello | clip. And clip --paste prints what was copied last.";
const MOST: u64 = 1 << 20;

fn copy() -> Result<(), String> {
    let mut b = Vec::new();
    // One byte more shows that it is too much. All of it has to be read: whoever sends it would end with an error otherwise.
    stdin().take(MOST + 1).read_to_end(&mut b).map_err(|e| format!("What was sent couldn't be read: {e}"))?;
    let much = "This is too much to copy at once: the clipboard holds 1 MB of text.";
    if b.len() as u64 > MOST { let _ = std::io::copy(&mut stdin(), &mut std::io::sink()); return Err(much.into()); }
    let text = String::from_utf8(b).map_err(|_| "This isn't text, so it can't be copied.")?;
    userland::clip_set(&text).map(|_| ()).map_err(|e| match e.raw_os_error() { Some(12) => "There isn't enough free memory to copy this.".into(), Some(22) => much.into(), _ => format!("It couldn't be copied: {e}") })
}
fn paste() -> Result<(), String> {
    let (text, _) = userland::clip_get().map_err(|e| format!("The clipboard couldn't be read: {e}"))?;
    // Whoever reads this may have enough before the end.
    match stdout().write_all(text.as_bytes()).and_then(|_| stdout().flush()) { Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(format!("It couldn't be printed: {e}")), _ => Ok(()) }
}
fn main() {
    let a: Vec<_> = std::env::args_os().skip(1).collect();
    let done = match a.as_slice() { [] => copy(), [a] if a == "--paste" => paste(), _ => { eprintln!("{USAGE}"); std::process::exit(2) } };
    if let Err(why) = done { eprintln!("{why}"); std::process::exit(1); }
}
