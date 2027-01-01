//! `/axiom/open`, also called `xdg-open`, the name by which Linux programs look for it: opens a web address, or a page from the disk, in the app that says it is for that (46).
//! It doesn't wait for the app, and the app has nothing to do with whoever asked. Ends with 1 for a wrong use, 2 when the file isn't there, 3 when nothing opens it, 4 when the app couldn't be started.
use std::{env, ffi::{OsStr, OsString}, fs, io::{IsTerminal, Read}, os::unix::{ffi::{OsStrExt, OsStringExt}, fs::OpenOptionsExt}, path::{Path, PathBuf}};
use userland::cstr;

mod what;
#[path = "../../../../apps.rs"]
mod apps;
use what::{What, what};

fn call<const N: usize>(n: u64, a: [u64; N]) -> i64 { let mut all = [0; 6]; all[..N].copy_from_slice(&a); userland::syscall(n, all) }
/// Many programs look neither at what this says nor at how it ends, so a person who clicked would see nothing.
fn end(code: i32, why: &str) -> ! {
    eprintln!("{why}");
    if !std::io::stderr().is_terminal() { userland::message("This wasn't opened", why); }
    std::process::exit(code)
}

/// An `App` file, if it is an ordinary one. Every program can write there until 50, and change it at any moment: no link is followed, nothing is waited for, and no more is read than one may have.
fn told(at: &Path) -> Option<Vec<u8>> {
    const NO_WAITING: i32 = 0o4000;
    const NO_LINK: i32 = 0o400000;
    let f = fs::OpenOptions::new().read(true).custom_flags(NO_WAITING | NO_LINK).open(at).ok()?;
    if !f.metadata().ok()?.is_file() { return None; }
    let mut b = Vec::new();
    f.take(apps::MOST as u64 + 1).read_to_end(&mut b).ok()?;
    Some(b)
}
/// Whether an app's program is there, an ordinary file to which no link leads on the way from the app's own folder, as in `has_program` in the kernel.
fn has_program(id: &str, start: &str) -> bool {
    let all: Vec<&Path> = Path::new(start).ancestors().take_while(|p| *p != Path::new("/apps").join(id)).collect();
    // From above: what lies behind a link isn't even looked at.
    all.iter().enumerate().rev().all(|(i, p)| fs::symlink_metadata(p).is_ok_and(|m| if i == 0 { m.is_file() } else { m.is_dir() }))
}
/// What starts the first app, by the name of its folder, that says it opens this kind.
fn app_for(kind: &str) -> Option<(String, String, bool)> {
    const THINGS: usize = 1000;
    if !fs::symlink_metadata("/apps").ok()?.is_dir() { return None; }
    let there: Vec<_> = fs::read_dir("/apps").ok()?.flatten().take(THINGS + 1).collect();
    // The menu shows none then either.
    if there.len() > THINGS { return None; }
    let mut all: Vec<String> = there.into_iter().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).filter_map(|e| e.file_name().into_string().ok()).filter(|n| apps::is_id(n)).collect();
    all.sort();
    all.iter().find_map(|id| { let b = told(&Path::new("/apps").join(id).join("App"))?; apps::parse(id, &b).filter(|a| a.opens(kind) && has_program(id, a.start)).map(|a| (a.name.into(), a.start.into(), a.person)) })
}
/// Starts a program that goes on by itself: the end of whoever asked, Control and C in its Terminal, and the files and settings that it has don't touch it. Says when the program has begun, or why not.
fn start(words: &[Vec<u8>], person: bool) -> Result<(), i32> {
    let words: Vec<Vec<u8>> = words.iter().map(cstr).collect();
    // The caller's own would be wrong: an AppImage has the places of its own libraries in them.
    let mut env: Vec<&str> = apps::VARIABLES.to_vec();
    if Path::new(apps::LETTERS.0).exists() { env.push(apps::LETTERS.1); }
    if person { env.retain(|v| !v.starts_with("USER=")); env.extend(["USER=person", "LOGNAME=person"]); }
    let env: Vec<Vec<u8>> = env.iter().map(cstr).collect();
    let list = |all: &[Vec<u8>]| all.iter().map(|w| w.as_ptr() as u64).chain([0]).collect::<Vec<u64>>();
    let (args, env) = (list(&words), list(&env));
    let mut pipe = [0i32; 2];
    const SHUT_AT_EXEC: u64 = 0o2000000;
    let r = call(293, [pipe.as_mut_ptr() as u64, SHUT_AT_EXEC]);
    if r < 0 { return Err(-r as i32); }
    let pid = call(57, []);
    if pid < 0 { return Err(-pid as i32); }
    if pid == 0 {
        // A copy of this program until `execve`. There is only one thread, so it may still ask for memory.
        let (none, plain) = (0u64, [0u64; 4]);
        for n in 1..=64u64 { call(13, [n, plain.as_ptr() as u64, 0, 8]); }
        call(14, [2, &raw const none as u64, 0, 8]);
        call(112, []);
        call(80, [c"/home".as_ptr() as u64]);
        call(95, [0o022]);
        let null = call(2, [c"/dev/null".as_ptr() as u64, 2]);
        let mut e = if null < 0 { -null as i32 } else { 0 };
        for to in 0..3 { if e == 0 { let r = call(33, [null as u64, to]); if r < 0 { e = -r as i32; } } }
        if e == 0 && person && let Err(why) = userland::become_person() { e = why.raw_os_error().unwrap_or(1); }
        // Whatever else the caller had open goes when the app begins.
        const AT_EXEC: u64 = 4;
        if e == 0 { let r = call(436, [3, u32::MAX as u64, AT_EXEC]); if r < 0 { e = -r as i32; } }
        if e == 0 { e = -call(59, [args[0], args.as_ptr() as u64, env.as_ptr() as u64]) as i32; }
        call(1, [pipe[1] as u64, &raw const e as u64, 4]);
        loop { call(231, [127]); }
    }
    call(3, [pipe[1] as u64]);
    let mut e = 0i32;
    loop { match call(0, [pipe[0] as u64, &raw mut e as u64, 4]) { -4 => {} 4 => return Err(e), _ => return Ok(()) } }
}
fn main() {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let args: Vec<&[u8]> = args.iter().map(|a| a.as_bytes()).collect();
    let (word, kind) = match what(&args) {
        Err(why) => end(1, why),
        Ok(What::Address(a, kind)) => ([kind.as_bytes(), &a.as_bytes()[kind.len()..]].concat(), kind),
        Ok(What::File(f, kind)) => {
            let shown = String::from_utf8_lossy(f);
            match fs::metadata(OsStr::from_bytes(f)) {
                Ok(m) if m.is_file() => {}
                Ok(_) => end(1, &format!("{shown} isn't a file, so there is nothing to open.")),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => end(2, &format!("There is no file called {shown}.")),
                Err(e) => end(2, &format!("{shown} can't be read: {e}")),
            }
            // The app is started in another folder than this.
            let whole: PathBuf = match env::current_dir() { Ok(d) => d.join(OsStr::from_bytes(f)), Err(_) if f[0] == b'/' => OsStr::from_bytes(f).into(), Err(e) => end(2, &format!("The folder that this was started in can't be found: {e}")) };
            (whole.into_os_string().into_vec(), kind)
        }
    };
    let Some((name, begin, person)) = app_for(kind) else { end(3, match kind { "pdf" => "Nothing here opens PDF files yet.", _ => "Nothing here opens web pages. Brave comes with AXIOM's full image." }) };
    if let Err(e) = start(&[begin.clone().into_bytes(), word], person) { end(4, &format!("{name} couldn't be started: {}", userland::explain(&begin).unwrap_or_else(|| std::io::Error::from_raw_os_error(e).to_string()))); }
}
