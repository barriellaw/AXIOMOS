//! Checks AXIOM's cryptography against published examples, here and inside AXIOM. Only tests use it. `knows` checks everything,
//! `knows NAME` one thing.
use crypto::known;

fn main() {
    let only = std::env::args().nth(1);
    let mut wrong = 0;
    for (name, check) in known::ALL.iter().filter(|(n, _)| only.as_ref().is_none_or(|o| o == n)) {
        match check() { Ok(()) => println!("{name}: right"), Err(what) => { println!("{name}: wrong: {what}"); wrong += 1; } }
    }
    std::process::exit(wrong);
}
