//! AXIOM's answer to `zenity`, by which Linux programs without D-Bus ask a person for a file (46, stage 5): it shows AXIOM's own box. What it can't do it
//! says, and ends with 255. `ask.rs` knows what the arguments mean. With 51 the portal takes its place.
mod ask;
use ask::Ask;
use std::{io::{IsTerminal, Write}, os::unix::ffi::{OsStrExt, OsStringExt}};

const NO: i32 = 255;
/// Nothing was chosen, or no button was pressed.
const NOBODY_SAID_YES: i32 = 1;

fn why(e: std::io::Error, alone: &str) -> String {
    match e.raw_os_error() {
        Some(6) => alone.into(),
        Some(3) => "The program that asked for a file has ended.".into(),
        Some(1) => "This program shut itself in, so it can't show anything.".into(),
        Some(12) => "There isn't enough free memory to show this.".into(),
        Some(16) => "This program asks for a file already. Answer that first.".into(),
        Some(24) => "Too many windows are open to show this. Close some first.".into(),
        _ => format!("This couldn't be shown: {e}."),
    }
}
fn carry_out(a: Ask) -> Result<i32, String> {
    let (save, title, folder, name, ending, split) = match a {
        Ask::Open { title, folder, name, split } => (false, title, folder, name, String::new(), split),
        Ask::Save { title, folder, name, ending, split } => (true, title, folder, name, ending, split),
        Ask::Say { title, text } => return userland::tell(title, text).map(|_| NOBODY_SAID_YES).map_err(|e| why(e, "Nobody is there to read this: a script or a service says it.")),
    };
    // Programs say with their working folder where to begin. Most have none in mind when it is `/`, and AXIOM begins at a person's own files then.
    let folder = if folder.is_empty() { std::env::current_dir().ok().map(|d| d.into_os_string().into_vec()).filter(|d| d != b"/").unwrap_or_default() } else { folder };
    let Some(path) = userland::pick_file(save, title, folder, name, ending, false).map_err(|e| why(e, "Nobody is there to answer: a script or a service asks."))? else { return Ok(NOBODY_SAID_YES) };
    let path = path.as_os_str().as_bytes();
    if !ask::one(path, split.as_deref()) { return Err(format!("The program would take {} for several files, because of a sign in its name. Give it another name first.", String::from_utf8_lossy(path))); }
    if !ask::whole(path) { return Err(format!("The name {} ends with a space. Most programs leave that out, and would take another file. Give it another name first.", String::from_utf8_lossy(path).trim_end())); }
    let mut out = std::io::stdout();
    out.write_all(&[path, b"\n"].concat()).and_then(|_| out.flush()).map_err(|e| format!("The program that asked for a file doesn't take the answer: {e}."))?;
    Ok(0)
}
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    std::process::exit(ask::read(&args).and_then(carry_out).unwrap_or_else(|why| {
        // Programs throw away what is said here. Without a window a person would see nothing happen, and not know why.
        if !std::io::stderr().is_terminal() { let _ = userland::tell("Files", &why); }
        eprintln!("{why}");
        NO
    }));
}
