//! Checks AXIOM's cryptography against published examples, here and inside AXIOM. Only tests use it. `knows` checks everything,
//! `knows NAME` one thing. `knows memory` asks for a password at the highest cost, 4 GB, without looking whether there is so much.
use crypto::{Cost, known, known_secrets, password};

fn main() {
    let only = std::env::args().nth(1);
    if only.as_deref() == Some("memory") { println!("4 GB for a password: {}", if password(b"a", &[0; 16], Cost { kb: 4 << 20, rounds: 1 }).is_some() { "made" } else { "refused" }); return; }
    let mut wrong = 0;
    for (name, check) in known::ALL.iter().chain(known_secrets::ALL).filter(|(n, _)| only.as_ref().is_none_or(|o| o == n)) {
        match check() { Ok(()) => println!("{name}: right"), Err(what) => { println!("{name}: wrong: {what}"); wrong += 1; } }
    }
    std::process::exit(wrong);
}
