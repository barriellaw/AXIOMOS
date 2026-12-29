//! AXIOM's command line. Starts Linux, Windows and DOS programs alike, joins them with
//! pipes, and says why when something can't run.
extern crate alloc;
#[path = "../../../kernel/src/name.rs"]
#[allow(dead_code)] // its lengths are the kernel's business
mod name;
use std::{cell::{Cell, RefCell}, env, ffi::{CString, OsStr, OsString}, os::unix::{ffi::{OsStrExt, OsStringExt}, process::CommandExt}, fs::{self, File, OpenOptions}, io::{self, BufRead, Read, Write}, path::{Path, PathBuf}, process::{Command, Stdio}};
use userland::{draw::{cells, walk}, *};

unsafe extern "C" { fn signal(n: i32, h: usize) -> usize; fn execv(path: *const i8, args: *const *const i8) -> i32; }
extern "C" fn ignore(_: i32) {}

// A line is text, and a name in it may not be. So the shell keeps names as the kernel does: `file` on the way in, `os` on the way out.
fn file(n: &OsStr) -> String { name::kept(n.as_bytes()) }
fn os(n: &str) -> OsString { OsString::from_vec(name::raw(n)) }
/// Nothing only if it isn't set. A value that is no text must not count as nothing: `rm -r $PLACE/old` would delete another folder.
fn value(n: &str) -> Option<String> { env::var_os(os(n)).map(|v| file(&v)) }

#[derive(Debug, Clone, PartialEq)]
enum Tok { Word(String, bool), Op(&'static str) }
const LAST: char = '\u{1}';
fn split(s: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = s.chars().collect();
    let (mut out, mut i) = (Vec::new(), 0);
    'next: while i < c.len() {
        if c[i].is_whitespace() { i += 1; continue; }
        if c[i] == '#' { break; }
        for op in ["2>&1", "2>", "&&", "||", ">>", ">", "<", "|", ";", "&"] {
            if c[i..].iter().take(op.len()).collect::<String>() == op { out.push(Tok::Op(op)); i += op.len(); continue 'next; }
        }
        let (mut w, mut glob) = (String::new(), false);
        while i < c.len() && !c[i].is_whitespace() && !"|<>;&".contains(c[i]) {
            match c[i] {
                q @ ('"' | '\'') => {
                    i += 1;
                    while i < c.len() && c[i] != q { if c[i] == '$' && q == '"' { var(&c, &mut i, &mut w); } else { if c[i] == '\\' && q == '"' && i + 1 < c.len() && "\"\\$".contains(c[i + 1]) { i += 1; } w.push(c[i]); i += 1; } }
                    if i == c.len() { return Err("A quote was opened but never closed.".into()); }
                    i += 1;
                }
                '$' => var(&c, &mut i, &mut w),
                '\\' if i + 1 < c.len() => { if c[i + 1].is_alphanumeric() { w.push('\\'); } w.push(c[i + 1]); i += 2; }
                '~' if w.is_empty() => { w += &value("HOME").unwrap_or("/".into()); i += 1; }
                k => { glob |= k == '*' || k == '?'; w.push(k); i += 1; }
            }
        }
        out.push(Tok::Word(w, glob));
    }
    Ok(out)
}
fn var(c: &[char], i: &mut usize, w: &mut String) {
    *i += 1;
    // The previous result is filled in when the command runs, not when the line is read.
    if c.get(*i) == Some(&'?') { w.push(LAST); *i += 1; return; }
    let s = *i;
    while *i < c.len() && (c[*i].is_alphanumeric() || c[*i] == '_') { *i += 1; }
    if s == *i { w.push('$'); } else { *w += &value(&c[s..*i].iter().collect::<String>()).unwrap_or_default(); }
}
fn matches(p: &[char], s: &[char]) -> bool {
    match p.first() { None => s.is_empty(), Some('*') => (0..=s.len()).any(|k| matches(&p[1..], &s[k..])), Some('?') => !s.is_empty() && matches(&p[1..], &s[1..]), Some(c) => s.first() == Some(c) && matches(&p[1..], &s[1..]) }
}
fn expand(w: String, out: &mut Vec<String>) {
    let (dir, pat) = w.rsplit_once('/').map_or(("", w.as_str()), |(d, p)| (d, p));
    let look = if w.starts_with('/') && dir.is_empty() { "/" } else if dir.is_empty() { "." } else { dir };
    let p: Vec<char> = pat.chars().collect();
    let mut v: Vec<String> = fs::read_dir(os(look)).into_iter().flatten().flatten().map(|e| file(&e.file_name()))
        .filter(|n| (!n.starts_with('.') || pat.starts_with('.')) && matches(&p, &n.chars().collect::<Vec<_>>())).map(|n| if w.contains('/') { format!("{dir}/{n}") } else { n }).collect();
    v.sort();
    if v.is_empty() { out.push(w) } else { out.extend(v) }
}

/// Finds a program the way people expect from any system: by path, in this folder, on the
/// PATH, with or without .exe/.com, capitals or not.
fn find(word: &str) -> Option<PathBuf> {
    let name = &os(word);
    let dirs: Vec<PathBuf> = if word.contains('/') { vec![Path::new(name).parent()?.to_path_buf()] } else { env::split_paths(&env::var_os("PATH").unwrap_or_default()).chain([PathBuf::from(".")]).collect() };
    let base = file(Path::new(name).file_name()?);
    for d in &dirs { let p = d.join(os(&base)); if p.is_file() { return Some(if word.contains('/') { PathBuf::from(name) } else { p }); } }
    for d in &dirs {
        for e in fs::read_dir(if d.as_os_str().is_empty() { Path::new(".") } else { d }).into_iter().flatten().flatten() {
            let n = file(&e.file_name()).to_lowercase();
            if [String::new(), ".exe".into(), ".com".into()].iter().any(|x| n == format!("{}{x}", base.to_lowercase())) && e.path().is_file() { return Some(e.path()); }
        }
    }
    None
}

const HELP: &str = "\x1b[1mAXIOM commands\x1b[0m
  \x1b[36mprogram\x1b[0m             run a Linux, Windows or DOS program by typing its name
  \x1b[36mprograms\x1b[0m            list the programs on this disk and whether they can run
  \x1b[36mls\x1b[0m, \x1b[36mcd\x1b[0m, \x1b[36mpwd\x1b[0m         look around in folders
  \x1b[36mcat\x1b[0m, \x1b[36mcp\x1b[0m, \x1b[36mmv\x1b[0m, \x1b[36mrm\x1b[0m     read, copy, move and delete files
  \x1b[36mmkdir\x1b[0m, \x1b[36mecho\x1b[0m         make a folder, print text
  \x1b[36mps\x1b[0m, \x1b[36mkill\x1b[0m            see and end running programs
  \x1b[36mjobs\x1b[0m, \x1b[36mfg\x1b[0m, \x1b[36mbg\x1b[0m        list what is stopped or in the background, go on with it here or there
  \x1b[36mfetch\x1b[0m               get a file from a website: fetch https://example.com/file
  \x1b[36mbeep\x1b[0m                play a tone: beep 440 500 is 440 hertz for half a second
  \x1b[36mclip\x1b[0m                copy what a program prints: ls | clip
  \x1b[36mclip --paste\x1b[0m        print what was copied last
  \x1b[36mclear\x1b[0m, \x1b[36mexit\x1b[0m         tidy the screen, close the terminal
  \x1b[36mpoweroff\x1b[0m, \x1b[36mrestart\x1b[0m   turn AXIOM off or start it again
  Join programs with |, save output with > file. Up arrow repeats earlier commands.
  Control+C ends the program in front, Control+Z stops it until you type fg.
  Select text with the mouse. Control+Shift+C copies it, Control+Shift+V pastes.
";

/// Commands the shell does itself. `None` means it isn't one.
fn builtin(a: &[String], out: &mut dyn Write) -> Option<Result<i32, String>> {
    let say = |r: io::Result<()>, what: &str| r.map(|_| 0).map_err(|e| format!("{}: {}", name::shown(what), plain(&e)));
    let each = |f: &dyn Fn(&Path) -> io::Result<()>| { for p in a[1..].iter().filter(|p| !p.starts_with('-')) { f(os(p).as_ref()).map_err(|e| format!("{}: {}", name::shown(p), plain(&e)))?; } Ok(0) };
    let have = |n: &str| find(n).is_some();
    Some(match a[0].as_str() {
        "cd" => { let d = a.get(1).cloned().unwrap_or_else(|| value("HOME").unwrap_or("/".into())); say(env::set_current_dir(os(&d)), &d) }
        "pwd" => { let _ = out.write_all(&[env::current_dir().unwrap_or_default().as_os_str().as_bytes(), b"\n"].concat()); Ok(0) }
        "help" => { let _ = out.write_all(HELP.as_bytes()); Ok(0) }
        "exit" if let Some(why) = keeps() => Err(why),
        "exit" => std::process::exit(a.get(1).and_then(|v| v.parse().ok()).unwrap_or(0)),
        "export" | "set" => { for v in &a[1..] { if let Some((k, v)) = v.split_once('=') { unsafe { env::set_var(os(k), os(v)) } } } Ok(0) }
        "jobs" => { look(); JOBS.with_borrow(|v| for j in v { let _ = writeln!(out, "{}", j.line()); }); Ok(0) }
        "fg" | "bg" => go_on(a.get(1).map(|s| s.as_str()), a[0] == "fg"),
        "programs" => {
            let mut v: Vec<_> = fs::read_dir("/programs").into_iter().flatten().flatten().filter(|e| e.path().is_file() && e.file_name() != "README.txt").collect();
            v.sort_by_key(|e| e.file_name());
            for e in v { let n = e.file_name().to_string_lossy().into_owned(); let _ = match explain(e.path().as_os_str().as_bytes()) { None => writeln!(out, "  {n:24} \x1b[32mready to run\x1b[0m"), Some(w) => writeln!(out, "  {n:24} \x1b[31mcan't run yet\x1b[0m  {w}") }; }
            Ok(0)
        }
        "poweroff" => { syscall(POWER, [0; 6]); Ok(0) }
        "restart" => { syscall(POWER, [1, 0, 0, 0, 0, 0]); Ok(0) }
        // In DOS this copies files.
        "copy" if !have("copy") => Err("To copy files, type cp. To copy text, send it to clip: echo hello | clip".into()),
        // The rest stand in for the usual tools when those aren't on the disk.
        "clear" if !have("clear") => { let _ = out.write_all(b"\x1b[H\x1b[2J\x1b[3J"); Ok(0) }
        "echo" if !have("echo") => { let _ = out.write_all(&name::raw(&(a[1..].join(" ") + "\n"))); Ok(0) }
        "ls" if !have("ls") => {
            let d = a.get(1).map_or(".", |s| s.as_str());
            match fs::read_dir(os(d)) { Err(e) => Err(format!("{}: {}", name::shown(d), plain(&e))), Ok(r) => { let mut v: Vec<String> = r.flatten().map(|e| file(&e.file_name()) + if e.path().is_dir() { "/" } else { "" }).collect(); v.sort(); for n in v { let _ = out.write_all(&name::raw(&(n + "\n"))); } Ok(0) } }
        }
        "cat" if !have("cat") => { for p in &a[1..] { match fs::read(os(p)) { Ok(b) => { let _ = out.write_all(&b); } Err(e) => return Some(Err(format!("{}: {}", name::shown(p), plain(&e)))) } } Ok(0) }
        "mkdir" if !have("mkdir") => each(&|p| fs::create_dir_all(p)),
        "rm" if !have("rm") => each(&|p| if p.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) }),
        "cp" if !have("cp") && a.len() == 3 && same_file(os(&a[1]), os(&a[2])) => Err(format!("{}: this is the same file as {}, so nothing was copied", name::shown(&a[1]), name::shown(&a[2]))),
        "cp" if !have("cp") && a.len() == 3 => say(fs::copy(os(&a[1]), os(&a[2])).map(|_| ()), &a[1]),
        "mv" if !have("mv") && a.len() == 3 => say(fs::rename(os(&a[1]), os(&a[2])), &a[1]),
        "ps" if !have("ps") => { for e in fs::read_dir("/proc").into_iter().flatten().flatten() { if let Ok(c) = fs::read_to_string(e.path().join("comm")) && e.file_name() != "self" { let _ = write!(out, "{:>6} {c}", e.file_name().to_string_lossy()); } } Ok(0) }
        "kill" if !have("kill") => { for p in &a[1..] { if let Ok(n) = p.parse::<u64>() { syscall(62, [n, 15, 0, 0, 0, 0]); } } Ok(0) }
        _ => return None,
    })
}
fn plain(e: &io::Error) -> String {
    if e.raw_os_error() == Some(36) { return "That name is too long. AXIOM keeps names of up to 255 bytes, about 255 plain letters.".into(); }
    match e.raw_os_error() { Some(11) => return "too many programs are running already. Close one of them, or restart AXIOM.".into(), Some(24) => return "too many files are open already".into(), _ => {} }
    match e.kind() { io::ErrorKind::NotFound => "there is no such file or folder".into(), io::ErrorKind::NotADirectory => "that isn't a folder".into(), io::ErrorKind::AlreadyExists => "it already exists".into(), io::ErrorKind::DirectoryNotEmpty => "the folder isn't empty".into(), _ => e.to_string() }
}

/// The programs of one line that was typed. They are a group of their own.
struct Job { number: usize, group: i32, /** Those that haven't ended, and whether each is stopped. */ pids: Vec<(i32, bool)>, name: String, /** The one whose end counts, and how that was. */ last: i32, code: i32, /** A signal ended one of them. */ hurt: bool, /** What it had made of the terminal when it stopped. */ modes: Option<Termios>, /** The person knows that it stopped. */ told: bool }
impl Job {
    fn stopped(&self) -> bool { self.pids.iter().all(|p| p.1) }
    fn line(&self) -> String { format!("[{}] {}  {}", self.number, if self.stopped() { "stopped" } else { "running" }, self.name) }
}
thread_local! {
    static JOBS: RefCell<Vec<Job>> = const { RefCell::new(Vec::new()) };
    /// The terminal, if lines are typed there. Without one there are no jobs, and what is started stays in the shell's group.
    static TERMINAL: Cell<Option<u64>> = const { Cell::new(None) };
    /// 2: `exit` was held back just now. 1: by the line before.
    static ASKED: Cell<u8> = const { Cell::new(0) };
    /// What was heard of programs of the line that is just being started: a command of the shell's own in it may look at all children.
    static EARLY: RefCell<Vec<(i32, i32)>> = const { RefCell::new(Vec::new()) };
}
/// Puts a group in front of the terminal: it gets the keys.
fn put_in_front(terminal: u64, group: i32) { syscall(16, [terminal, 0x5410, &raw const group as u64, 0, 0, 0]); }
fn own_group() -> i32 { syscall(111, [0; 6]) as i32 }
/// Hears what became of one child, any of them. 1 in `how` doesn't wait, 2 and 8 also hear of stops and going on.
fn hear(how: u64) -> i64 {
    let mut s = 0i32;
    let pid = syscall(61, [-1i64 as u64, &raw mut s as u64, how, 0, 0, 0]);
    if pid > 0 { heard(pid as i32, s); }
    pid
}
fn heard(pid: i32, s: i32) {
    JOBS.with_borrow_mut(|v| {
        let Some((j, i)) = v.iter_mut().find_map(|j| j.pids.iter().position(|p| p.0 == pid).map(|i| (j, i))) else { EARLY.with_borrow_mut(|e| e.push((pid, s))); return };
        match s { 0xFFFF => j.pids[i].1 = false, s if s & 0xFF == 0x7F => j.pids[i].1 = true, s => {
            j.pids.remove(i);
            j.hurt |= s & 127 != 0;
            if pid == j.last { j.code = if s & 127 == 0 { s >> 8 & 255 } else { 128 + (s & 127) }; }
        } }
    });
}
/// Hears what happened behind.
fn look() { while hear(1 | 2 | 8) > 0 {} JOBS.with_borrow_mut(|v| v.retain(|j| !j.pids.is_empty())); }
/// Names the jobs that stopped behind since the last time.
fn tell() { look(); JOBS.with_borrow_mut(|v| for j in v { if !j.stopped() { j.told = false } else if !std::mem::replace(&mut j.told, true) { println!("{}", j.line()); } }); }
/// Waits for the job in front until it ended or stopped, and takes the terminal back.
fn wait(terminal: u64, number: usize, before: &Option<Termios>) -> i32 {
    let with = |f: &mut dyn FnMut(&mut Job)| JOBS.with_borrow_mut(|v| f(v.iter_mut().find(|j| j.number == number).unwrap()));
    let (mut hurt, mut code) = (false, 0);
    loop {
        let mut going = false;
        with(&mut |j| { going = !j.stopped(); (hurt, code) = (j.hurt, j.code); });
        if !going { break; }
        // Nobody left to wait for: somebody else heard of their end.
        if !matches!(hear(2), -4 | 1..) { with(&mut |j| j.pids.clear()); }
    }
    put_in_front(terminal, own_group());
    let mut stopped = None;
    with(&mut |j| if !j.pids.is_empty() { (j.modes, j.told) = (console_mode(), true); stopped = Some(j.name.clone()); });
    // It had no chance to put the terminal in order.
    if (hurt || stopped.is_some()) && let Some(m) = before { set_console(m); }
    let Some(name) = stopped else { JOBS.with_borrow_mut(|v| v.retain(|j| j.number != number)); return code };
    println!("\n{name} is stopped.\nType fg to go on with it, or bg to let it go on in the background.");
    148
}
fn go_on(which: Option<&str>, front: bool) -> Result<i32, String> {
    look();
    let found = JOBS.with_borrow_mut(|v| {
        let at = match which {
            Some(w) => v.iter().position(|j| w.trim_start_matches('%') == j.number.to_string()).ok_or_else(|| format!("There is no job {}. Type jobs for a list.", name::shown(w)))?,
            None => v.iter().rposition(Job::stopped).or(if front { v.len().checked_sub(1) } else { None }).ok_or("There is nothing to go on with.")?,
        };
        let j = &mut v[at];
        j.pids.iter_mut().for_each(|p| p.1 = false);
        j.told = false;
        println!("{}", if front { j.name.clone() } else { j.line() });
        Ok::<_, String>((j.number, j.group, if front { j.modes.take() } else { None }))
    });
    let ((number, group, modes), Some(t)) = (found?, TERMINAL.get()) else { return Ok(1) };
    let before = console_mode();
    if front { put_in_front(t, group); if let Some(m) = modes { set_console(&m); } }
    syscall(62, [-group as u64, 18, 0, 0, 0, 0]);
    Ok(if front { wait(t, number, &before) } else { 0 })
}
/// Why the shell shouldn't end now. Asked again right after, it may.
fn keeps() -> Option<String> {
    TERMINAL.get()?;
    look();
    let name = JOBS.with_borrow(|v| v.iter().find(|j| j.stopped()).map(|j| j.name.clone()))?;
    if ASKED.replace(2) == 1 { return None; }
    Some(format!("{name} is stopped and would be closed. Type exit again to close it."))
}

#[derive(Default)]
struct Cmd { args: Vec<String>, input: Option<String>, output: Option<(String, bool)>, errors: Option<String>, join: bool }

fn run_line(line: &str, last: &mut i32) {
    let toks = match split(line) { Ok(t) => t, Err(e) => { eprintln!("{e}"); *last = 2; return; } };
    let mut i = 0;
    let mut skip = false;
    while i < toks.len() {
        let end = toks[i..].iter().position(|t| matches!(t, Tok::Op(";" | "&&" | "||" | "&"))).map_or(toks.len(), |n| i + n);
        if end > i && !skip {
            let part: Vec<Tok> = toks[i..end].iter().map(|t| match t { Tok::Word(w, g) => Tok::Word(w.replace(LAST, &last.to_string()), *g), t => t.clone() }).collect();
            *last = pipeline(&part, matches!(toks.get(end), Some(Tok::Op("&")))).unwrap_or_else(|e| { eprintln!("{e}"); 1 });
        }
        skip = match toks.get(end) { Some(Tok::Op("&&")) => *last != 0, Some(Tok::Op("||")) => *last == 0, _ => false };
        i = end + 1;
    }
}
fn pipeline(t: &[Tok], background: bool) -> Result<i32, String> {
    let mut cmds = vec![Cmd::default()];
    let mut it = t.iter();
    while let Some(k) = it.next() {
        let c = cmds.last_mut().unwrap();
        match k {
            Tok::Word(w, true) => expand(w.clone(), &mut c.args),
            Tok::Word(w, false) => c.args.push(w.clone()),
            Tok::Op("|") => cmds.push(Cmd::default()),
            Tok::Op("2>&1") => c.join = true,
            Tok::Op(o) => { let Some(Tok::Word(f, _)) = it.next() else { return Err(format!("A file name is missing after {o}")) }; match *o { "<" => c.input = Some(f.clone()), "2>" => c.errors = Some(f.clone()), o => c.output = Some((f.clone(), o == ">>")) } }
        }
    }
    let n = cmds.len();
    let mut prev: Option<Stdio> = None;
    let mut kids: Vec<i32> = Vec::new();
    let (terminal, before) = (TERMINAL.get(), console_mode());
    let mut code = 0;
    if cmds.iter().any(|c| c.args.is_empty()) { return if n == 1 { Ok(0) } else { Err("There's an empty command in the middle of that line.".into()) }; }
    // Before anything starts. Once the first program is in front of the terminal, there is no way out of here but the end.
    let files = cmds.iter().map(|c| {
        let bad = |f: &str| { let f = name::shown(f).to_string(); move |e: io::Error| format!("{f}: {}", plain(&e)) };
        let input = c.input.as_ref().map(|f| File::open(os(f)).map_err(bad(f))).transpose()?;
        let output = c.output.as_ref().map(|(f, add)| OpenOptions::new().create(true).write(true).append(*add).truncate(!add).open(os(f)).map_err(bad(f))).transpose()?;
        let errors = match (&c.errors, &output) { (Some(f), _) => Some(File::create(os(f)).map_err(bad(f))?), (_, Some(o)) if c.join => Some(o.try_clone().map_err(|e| plain(&e))?), _ => None };
        Ok((input, output, errors))
    }).collect::<Result<Vec<_>, String>>()?;
    for (i, (c, (input, mut file, errors))) in cmds.iter().zip(files).enumerate() {
        let mut stdin = prev.take();
        if let Some(f) = input { stdin = Some(f.into()); }
        let mut buf = Vec::new();
        if let Some(r) = builtin(&c.args, &mut buf) {
            code = r.unwrap_or_else(|e| { eprintln!("{e}"); 1 });
            if let Some(f) = &mut file { let _ = f.write_all(&buf); }
            else if i + 1 < n {
                // Hand the text to the next program through a file: a pipe could fill up.
                let p = format!("/tmp/.pipe{}", std::process::id());
                let _ = fs::write(&p, &buf);
                prev = File::open(&p).ok().map(Stdio::from);
                let _ = fs::remove_file(&p);
            } else { let _ = io::stdout().write_all(&buf); let _ = io::stdout().flush(); }
            continue;
        }
        let Some(path) = find(&c.args[0]) else { code = 127; eprintln!("{}: there's no program or command with that name. Type help for a list.", name::shown(&c.args[0])); prev = Some(Stdio::null()); continue };
        let mut p = Command::new(&path);
        p.arg0(os(&c.args[0]));
        p.args(c.args[1..].iter().map(|a| os(a)));
        if let Some(s) = stdin { p.stdin(s); }
        if let Some(f) = errors { p.stderr(f); } else if c.join { p.stderr(io::stdout().lock().try_clone_fd()); }
        if let Some(f) = file { p.stdout(f); } else if i + 1 < n { p.stdout(Stdio::piped()); }
        if let Some(t) = terminal {
            // The first one's number is the group's. It goes in front before the program starts, which may look at once.
            let first = kids.is_empty();
            p.process_group(kids.first().copied().unwrap_or(0));
            // It starts the program itself: the standard library would then hand a file that can't run to `/bin/sh`, line by line.
            let c_text = |s: &OsStr| CString::new(s.as_bytes()).unwrap_or_default();
            let (path, args): (_, Vec<_>) = (c_text(path.as_os_str()), c.args.iter().map(|a| c_text(&os(a))).collect());
            // The numbers stay right when `args` moves: each text has its own place. After the fork nothing asks for memory.
            let list: Vec<usize> = args.iter().map(|a| a.as_ptr() as usize).chain([0]).collect();
            unsafe { p.pre_exec(move || {
                let _ = &args;
                if first && !background { put_in_front(t, own_group()); }
                for n in [20, 22] { signal(n, 0); }
                execv(path.as_ptr(), list.as_ptr().cast());
                Err(io::Error::last_os_error())
            }); }
        }
        match p.spawn() {
            Ok(mut k) => { prev = k.stdout.take().map(Stdio::from); kids.push(k.id() as i32); }
            Err(e) => { code = 126; eprintln!("{}: {}", name::shown(&c.args[0]), explain(path.as_os_str().as_bytes()).unwrap_or_else(|| plain(&e))); prev = Some(Stdio::null()); }
        }
    }
    drop(prev);
    let Some(&last) = kids.last() else {
        // One that couldn't start may have gone in front already.
        if let Some(t) = terminal { put_in_front(t, own_group()); }
        return Ok(if background { 0 } else { code })
    };
    let name = name::shown(&cmds.iter().map(|c| c.args.join(" ")).collect::<Vec<_>>().join(" | "));
    let number = JOBS.with_borrow_mut(|v| {
        let number = v.iter().map(|j| j.number).max().unwrap_or(0) + 1;
        v.push(Job { number, group: kids[0], pids: kids.iter().map(|p| (*p, false)).collect(), name, last, code: 0, hurt: false, modes: None, told: false });
        if background && terminal.is_some() { println!("{}", v[v.len() - 1].line()); }
        number
    });
    // Older news about a number belongs to nobody any more.
    for (pid, s) in EARLY.take() { if kids.contains(&pid) { heard(pid, s); } }
    if background { return Ok(0); }
    let end = if let Some(t) = terminal { wait(t, number, &before) } else {
        // No jobs, so a stop is nobody's business here.
        let there = || JOBS.with_borrow(|v| v.iter().any(|j| j.number == number && !j.pids.is_empty()));
        while there() && matches!(hear(0), -4 | 1..) {}
        JOBS.with_borrow_mut(|v| v.iter().position(|j| j.number == number).map_or(0, |i| v.remove(i).code))
    };
    Ok(if code == 0 { end } else { code })
}
trait CloneFd { fn try_clone_fd(&self) -> Stdio; }
impl CloneFd for io::StdoutLock<'_> { fn try_clone_fd(&self) -> Stdio { use std::os::fd::AsFd; self.as_fd().try_clone_to_owned().map(Stdio::from).unwrap_or_else(|_| Stdio::inherit()) } }

/// Reads a line with editing, history and Tab completion. `None` at end of input.
fn edit(prompt: &str, shown: &str, history: &[String]) -> Option<String> {
    let old = raw_console(false);
    // Asks the window to say where a paste begins and ends.
    print!("\x1b[?2004h");
    let (mut l, mut x, mut h) = (Vec::<char>::new(), 0usize, history.len());
    let mut out = io::stdout();
    let mut inp = io::stdin().lock();
    let mut byte = || { let mut b = [0u8]; loop { match inp.read(&mut b) { Ok(1) => return Some(b[0]), Err(e) if e.kind() == io::ErrorKind::Interrupted => {} _ => return None } } };
    let mut rows = 0; // rows the text used last time, to redraw from its start
    let r = loop {
        let w = console_size().0.max(10) as usize;
        let s = name::shown(&l.iter().collect::<String>());
        let mut t = String::new();
        if rows > 0 { t += &format!("\x1b[{rows}A"); }
        t += &format!("\r\x1b[J{prompt}{s}");
        // Where the letter after these goes. A wide one doesn't fit into the last cell of a row.
        let goes = |n: usize| { let (r, c) = walk((0, 0), shown.chars().chain(l[..n].iter().copied()), w); if c + l.get(n).map_or(1, |c| cells(*c)) > w { (r + 1, 0) } else { (r, c) } };
        let (end, cur) = (goes(l.len()), goes(x));
        if end.1 == 0 && end.0 > 0 { t += "\r\n"; }
        if end.0 > cur.0 { t += &format!("\x1b[{}A", end.0 - cur.0); }
        t += "\r";
        if cur.1 > 0 { t += &format!("\x1b[{}C", cur.1); }
        rows = cur.0;
        let _ = out.write_all(t.as_bytes());
        let _ = out.flush();
        let Some(b) = byte() else { break None };
        let go = |to: usize, h: &mut usize, l: &mut Vec<char>, x: &mut usize| { *h = to; *l = history.get(to).map(|s| s.chars().collect()).unwrap_or_default(); *x = l.len(); };
        match b {
            b'\r' | b'\n' => { if end.0 > cur.0 { let _ = write!(out, "\x1b[{}B", end.0 - cur.0); } println!(); break Some(l.iter().collect()); }
            3 => { println!("^C"); break Some(String::new()); }
            4 if l.is_empty() => { println!(); break None; }
            1 => x = 0, 5 => x = l.len(), 21 => { l.drain(..x); x = 0; } 11 => l.truncate(x),
            12 => { let _ = out.write_all(b"\x1b[H\x1b[2J"); rows = 0; }
            8 | 127 => if x > 0 { x -= 1; l.remove(x); },
            9 => {
                let s = l[..x].iter().rposition(|c| *c == ' ').map_or(0, |i| i + 1);
                let word: String = l[s..x].iter().collect();
                let (d, p) = word.rsplit_once('/').map_or((".".to_string(), word.clone()), |(d, p)| (if d.is_empty() { "/".into() } else { d.to_string() }, p.to_string()));
                let mut dirs = vec![PathBuf::from(os(&d))];
                if s == 0 && !word.contains('/') { dirs.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default())); }
                let mut v: Vec<String> = dirs.iter().flat_map(|d| fs::read_dir(d).into_iter().flatten().flatten()).map(|e| file(&e.file_name()) + if e.path().is_dir() { "/" } else { "" }).filter(|n| n.starts_with(&p)).collect();
                v.sort();
                v.dedup();
                if let Some(f) = v.first() {
                    let n = v.iter().fold(f.len(), |n, o| f.bytes().zip(o.bytes()).take(n).take_while(|(a, b)| a == b).count());
                    // Two letters can begin with the same bytes. Only whole ones count.
                    let n = (0..=n).rev().find(|n| f.is_char_boundary(*n)).unwrap_or(0);
                    let mut add = f.get(p.len()..n).unwrap_or("").to_string();
                    if v.len() == 1 && !f.ends_with('/') { add.push(' '); }
                    if add.is_empty() { println!(); println!("{}", v.iter().take(60).map(|n| name::shown(n)).collect::<Vec<_>>().join("  ")); rows = 0; }
                    for c in add.chars() { l.insert(x, c); x += 1; }
                }
            }
            27 => {
                let mut next = byte();
                // One that comes in the middle begins a new sign: somebody pressed Escape, and then there was a paste.
                loop {
                    while next == Some(27) { next = byte(); }
                    if next != Some(b'[') { break; }
                    let mut number = Vec::new();
                    let end = loop { match byte() { Some(c @ (0x40..=0x7E | 27)) => break c, Some(c) => if number.len() < 16 { number.push(c) }, None => break 0 } };
                    if end == 27 { next = byte(); continue; }
                    match (end, &number[..]) {
                        (b'A', _) => if h > 0 { go(h - 1, &mut h, &mut l, &mut x) }, (b'B', _) => if h < history.len() { go(h + 1, &mut h, &mut l, &mut x) },
                        (b'C', _) => x = (x + 1).min(l.len()), (b'D', _) => x = x.saturating_sub(1), (b'H', _) => x = 0, (b'F', _) => x = l.len(),
                        (b'~', b"3") => if x < l.len() { l.remove(x); },
                        // A paste. It stays one line, and runs only when Enter is pressed.
                        (b'~', b"200") => {
                            let mut v = Vec::new();
                            while !v.ends_with(b"\x1b[201~") { let Some(b) = byte() else { break }; v.push(b); }
                            if v.ends_with(b"\x1b[201~") { v.truncate(v.len() - 6); }
                            let s: Vec<char> = name::kept(&v).chars().filter_map(|c| match c { '\r' | '\n' | '\t' => Some(' '), c if c.is_control() => None, c => Some(c) }).collect();
                            let n = s.len();
                            l.splice(x..x, s);
                            x += n;
                        }
                        _ => {}
                    }
                    break;
                }
            }
            32..=126 => { l.insert(x, b as char); x += 1; }
            0xC0.. => { let n = if b >= 0xF0 { 3 } else if b >= 0xE0 { 2 } else { 1 }; let mut v = vec![b]; for _ in 0..n { v.extend(byte()); } for c in name::kept(&v).chars() { l.insert(x, c); x += 1; } }
            _ => {}
        }
    };
    print!("\x1b[?2004l");
    let _ = out.flush();
    if let Some(o) = old { set_console(&o); }
    r
}

/// What stands in a program, or in most other data, and in no script. Run line by line, such a file leaves others behind, or empties them.
const DATA: &str = "This is a program or other data, not a list of commands.";

fn main() {
    unsafe { signal(2, ignore as *const () as usize) };
    let args: Vec<String> = env::args_os().map(|a| file(&a)).collect();
    let mut last = 0;
    if args.len() > 2 && args[1] == "-c" { run_line(&args[2], &mut last); std::process::exit(last); }
    if let Some(f) = args.get(1) {
        match fs::read(os(f)) { Ok(s) if s.contains(&0) => { eprintln!("{}: {DATA} Nothing in it was run.", name::shown(f)); last = 126; } Ok(s) => for l in name::kept(&s).lines() { run_line(l, &mut last); }, Err(e) => { eprintln!("{}: {}", name::shown(f), plain(&e)); last = 1; } }
        std::process::exit(last);
    }
    if console_mode().is_none() { for l in io::stdin().lock().split(b'\n').map_while(Result::ok) { if l.contains(&0) { eprintln!("{DATA} It stops here."); last = 126; break; } run_line(name::kept(&l).trim_end_matches('\r'), &mut last); } std::process::exit(last); }
    println!("\x1b[1mAXIOM\x1b[0m terminal. Type \x1b[36mhelp\x1b[0m for commands, or a program's name to run it.");
    let t = syscall(2, [c"/dev/tty".as_ptr() as u64, 0o2000002, 0, 0, 0, 0]);
    if t >= 0 {
        // Started in the background it waits here until somebody brings it in front.
        let mut front = 0i32;
        syscall(16, [t as u64, 0x540F, &raw mut front as u64, 0, 0, 0]);
        if front != own_group() { syscall(62, [0, 21, 0, 0, 0, 0]); }
        unsafe { for n in [20, 22] { signal(n, 1); } }
        TERMINAL.set(Some(t as u64));
    }
    let mut history: Vec<String> = Vec::new();
    loop {
        tell();
        ASKED.set(ASKED.get() / 2);
        let here = env::current_dir().unwrap_or_default().display().to_string();
        let Some(l) = edit(&format!("\x1b[32m{here}\x1b[0m \x1b[{}m>\x1b[0m ", if last == 0 { "36" } else { "31" }), &format!("{here} > "), &history) else { match keeps() { Some(why) => { println!("{why}"); continue } None => break } };
        if l.trim().is_empty() { continue; }
        if history.last() != Some(&l) { history.push(l.clone()); }
        run_line(&l, &mut last);
    }
}
