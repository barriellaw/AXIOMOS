//! Starts a program as somebody who isn't the administrator: `as-person PROGRAM …`. Every program in AXIOM is user 0 until 50, and a browser refuses to be that.
//! It makes a user room (46) in which user 0 is called 1000. That protects nothing: the program may do what any other may. With 50 this goes away.
use std::{env, ffi::{CString, OsStr}, os::unix::ffi::OsStrExt, path::PathBuf};

unsafe extern "C" { fn execv(path: *const i8, args: *const *const i8) -> i32; }
const USAGE: &str = "as-person starts a program as somebody who isn't the administrator: as-person PROGRAM and what it is to do.";

fn find(name: &OsStr) -> Option<PathBuf> {
    if name.as_bytes().contains(&b'/') { return Some(name.into()).filter(|p: &PathBuf| p.exists()); }
    env::split_paths(&env::var_os("PATH").unwrap_or_default()).map(|d| d.join(name)).find(|p| p.is_file())
}
fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let end = |code: i32, why: &str| -> ! { eprintln!("{why}"); std::process::exit(code) };
    let Some(name) = args.first() else { end(2, USAGE) };
    let shown = String::from_utf8_lossy(name.as_bytes()).into_owned();
    let Some(path) = find(name) else { end(127, &format!("There is no program called {shown}.")) };
    if let Err(e) = userland::become_person() { end(1, &format!("The program wasn't started, because AXIOM couldn't make it somebody else: {e}")) }
    // Nothing else runs in here, so nobody reads these meanwhile.
    unsafe { for (k, v) in [("HOME", "/home"), ("USER", "person"), ("LOGNAME", "person")] { env::set_var(k, v); } }
    // Not with the standard library: it would hand a file that can't run to `/bin/sh`, line by line.
    let text = |s: &OsStr| CString::new(s.as_bytes()).unwrap_or_default();
    let (path, args): (_, Vec<_>) = (text(path.as_os_str()), args.iter().map(|a| text(a)).collect());
    let list: Vec<*const i8> = args.iter().map(|a| a.as_ptr().cast()).chain([std::ptr::null()]).collect();
    unsafe { execv(path.as_ptr().cast(), list.as_ptr()); }
    let e = std::io::Error::last_os_error();
    end(126, &format!("{shown} couldn't be started: {}", userland::explain(path.as_bytes()).unwrap_or_else(|| e.to_string())))
}
