//! An ordinary Linux program: nothing in it knows about AXIOM.
use std::{collections::BTreeMap, io::BufRead, thread, time::{Duration, Instant}};
fn main() -> std::io::Result<()> {
    println!("Hello from a Linux program!");
    let t = Instant::now();
    let sums: Vec<u64> = (0..4u64).map(|k| thread::spawn(move || (1..=1_000_000u64).filter(|n| n % 4 == k).sum::<u64>())).map(|h| h.join().unwrap()).collect();
    println!("Four threads added 1 to 1,000,000: {}", sums.iter().sum::<u64>());
    std::fs::write("/tmp/hello.txt", "one two two three three three\n")?;
    let mut count = BTreeMap::new();
    for l in std::io::BufReader::new(std::fs::File::open("/tmp/hello.txt")?).lines() { for w in l?.split_whitespace() { *count.entry(w.to_string()).or_insert(0) += 1; } }
    println!("Counted words in a file: {count:?}");
    thread::sleep(Duration::from_millis(20));
    println!("Waited a moment: {}", if t.elapsed() >= Duration::from_millis(20) { "yes" } else { "no" });
    println!("Square root of 2 is {:.6}", 2f64.sqrt());
    Ok(())
}
