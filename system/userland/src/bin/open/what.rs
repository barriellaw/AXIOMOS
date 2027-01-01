//! What a program may ask `open` to open: a web address, or a page from the disk. Any program asks, and means harm perhaps: what isn't clearly one of the two is refused, and so is
//! whatever an app could take for an option. No system calls, and nothing in here panics.

/// An address may have as many bytes.
pub const MOST: usize = 8192;
/// What it is, and the word by which an app says in `opens` that it is for it.
#[derive(PartialEq, Debug)]
pub enum What<'a> { Address(&'a str, &'static str), /** Its path as it was given */ File(&'a [u8], &'static str) }

pub const USAGE: &str = "open opens a web address or a page from the disk: open https://example.com or open page.html.";
/// Those that can't be seen, or turn the direction of a line round: a person would read another address than the one that is opened.
fn shows(c: char) -> bool {
    !c.is_control() && !c.is_whitespace() && !matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}'
        | '\u{2800}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}
fn begins<'a>(a: &'a [u8], with: &str) -> Option<&'a [u8]> { let (b, rest) = a.split_at_checked(with.len())?; b.eq_ignore_ascii_case(with.as_bytes()).then_some(rest) }
fn ends(a: &[u8], with: &str) -> bool { a.len() >= with.len() && a[a.len() - with.len()..].eq_ignore_ascii_case(with.as_bytes()) }

pub fn what<'a>(args: &[&'a [u8]]) -> Result<What<'a>, &'static str> {
    let [a] = args else { return Err(USAGE) };
    if a.is_empty() || a.contains(&0) { return Err(USAGE); }
    if a[0] == b'-' { return Err("open knows no options. For a file whose name begins with -, write ./ before it."); }
    for (kind, with) in [("http", "http://"), ("https", "https://")] {
        let Some(rest) = begins(a, with) else { continue };
        if a.len() > MOST { return Err("This web address is too long to be opened."); }
        if matches!(rest.first(), None | Some(b'/' | b'?' | b'#')) { return Err("This web address names no website."); }
        return match core::str::from_utf8(a) { Ok(s) if s.chars().all(shows) => Ok(What::Address(s, kind)), _ => Err("This web address has a space or a letter in it that can't be seen, so it wasn't opened.") };
    }
    // `mailto:`, `javascript:` and the like. A file whose name looks like that can be written with `./` before it.
    let word = a.iter().take_while(|b| b.is_ascii_alphanumeric() || b"+-.".contains(b)).count();
    if word > 0 && a[0].is_ascii_alphabetic() && a.get(word) == Some(&b':') { return Err("open only opens web addresses that begin with http:// or https://, and pages from the disk."); }
    for (ending, kind) in [(".html", "html"), (".htm", "html"), (".pdf", "pdf")] { if ends(a, ending) { return Ok(What::File(a, kind)); } }
    Err("open only opens web addresses and files that end in .html, .htm or .pdf.")
}
