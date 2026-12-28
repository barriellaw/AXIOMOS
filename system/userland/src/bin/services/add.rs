//! What `services add` makes of the words it gets: when to run, a name, and the text of the file. No system calls here, and what it writes has been
//! read the way the watcher will read it.
use super::read::{self, File, Whose};

const TAKES: &str = "It takes \"at 03:30\", \"at sun 03:30\", \"at sign-in\" or \"every 6h\", with the quotes.";

/// The line for the file, or what is wrong.
pub fn when(words: &str) -> Result<String, String> {
    let words = words.to_lowercase();
    let all: Vec<&str> = words.split_whitespace().collect();
    if all.len() == 5 && all.iter().all(|w| w.chars().all(|c| c.is_ascii_alphanumeric() || "*/,-".contains(c))) {
        return Err(match cron(&all) { Some(same) if same.starts_with("every") => format!("AXIOM doesn't take cron's fields. The nearest is \"{same}\", counted from each start."), Some(same) => format!("AXIOM doesn't take cron's fields. Write \"{same}\" instead."), None => format!("AXIOM doesn't take cron's fields. {TAKES}") });
    }
    let line = match all[..] { ["every", n] => format!("every = \"{n}\""), ["at", ref t @ ..] if !t.is_empty() => format!("at = \"{}\"", t.join(" ")), _ => String::new() };
    if !line.is_empty() && !line.contains('\\') && read_it("x", &format!("name = \"x\"\nsays = \"x\"\nrun = \"/x\"\n{line}\n")).is_ok() { return Ok(line); }
    Err(format!("\"{}\" can't be used. {TAKES}", read::short(&words)))
}
/// What does the same as these fields, or nearly, if anything does.
fn cron(f: &[&str]) -> Option<String> {
    let number = |s: &str, most: u32| s.parse::<u32>().ok().filter(|n| *n <= most);
    // A step that doesn't fit into the hour, or the day, begins anew there.
    let step = |s: &str, of: u32| s.strip_prefix("*/").and_then(|n| number(n, of - 1)).filter(|n| *n > 0 && of.is_multiple_of(*n));
    let [minute, hour, "*", "*", day] = *f else { return None };
    if day == "*" {
        if hour == "*" { return match minute { "*" => Some("every 1m".into()), "0" => Some("every 1h".into()), _ => step(minute, 60).map(|n| format!("every {n}m")) }; }
        if let Some(n) = step(hour, 24).filter(|_| minute == "0") { return Some(format!("every {n}h")); }
    }
    let time = format!("{:02}:{:02}", number(hour, 23)?, number(minute, 59)?);
    if day == "*" { return Some(format!("at {time}")); }
    let day = number(day, 7).map(|n| read::DAYS[n as usize % 7]).or(read::DAYS.into_iter().find(|d| *d == day))?;
    Some(format!("at {day} {time}"))
}

/// A name that nobody has, from that of the program.
pub fn name(program: &str, taken: impl Fn(&str) -> bool) -> String {
    let file = program.rsplit('/').next().unwrap_or("");
    let stem = file.rsplit_once('.').map(|(s, _)| s).filter(|s| !s.is_empty()).unwrap_or(file);
    let name: String = stem.chars().map(|c| c.to_ascii_lowercase()).map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { '-' }).collect();
    let cut = |most: usize| { let n = name.trim_matches('-'); n[..n.len().min(most)].trim_end_matches('-') };
    let name = if cut(32).is_empty() { "job" } else { cut(32) };
    if !taken(name) { return name.into(); }
    (2u32..).map(|n| { let n = format!("-{n}"); format!("{}{n}", name[..name.len().min(32 - n.len())].trim_end_matches('-')) }).find(|n| !taken(n)).unwrap_or_default()
}

/// The whole file. `when` is the line that `when` gave.
pub fn text(name: &str, when: &str, run: &[String]) -> Result<String, String> {
    if run.iter().any(|w| !w.chars().all(read::shows)) { return Err("The command has a line end or a letter in it that can't be shown, so it can't be used.".into()); }
    let quoted = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    let says: String = run.join(" ").chars().take(80).collect();
    // As cron does: a script often ends with something else than 0 and means nothing by it.
    let once = if when.ends_with("\"sign-in\"") { "" } else { "again = \"never\"\n" };
    let text = format!("name = {}\nsays = {}\n{when}\n{once}run = [{}]\n", quoted(name), quoted(&says), run.iter().map(|w| quoted(w)).collect::<Vec<_>>().join(", "));
    let s = read_it(name, &text)?;
    if s.run == run { Ok(text) } else { Err("The command can't be written down as it is.".into()) }
}
fn read_it(name: &str, text: &str) -> Result<read::Service, String> { read::read(&File { whose: Whose::Person, folder: "", name: &format!("{name}.service"), text: text.as_bytes() }) }
