//! Starts an app that has nothing to do with whoever asked for it, for `open` and `get-brave` (46).
use crate::{apps, become_person, cstr};
use std::path::Path;

fn call<const N: usize>(n: u64, a: [u64; N]) -> i64 { let mut all = [0; 6]; all[..N].copy_from_slice(&a); crate::syscall(n, all) }
/// Starts a program that goes on by itself: the end of whoever asked, Control and C in its Terminal, and the files and settings that it has don't touch it. Says when the program has begun, or why not.
pub fn begin(words: &[Vec<u8>], person: bool) -> Result<(), i32> {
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
        if e == 0 && person && let Err(why) = become_person() { e = why.raw_os_error().unwrap_or(1); }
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
