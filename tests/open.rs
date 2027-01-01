//! What `/axiom/open`, also called `xdg-open`, makes of what a program asks it to open, without QEMU. Any program can ask for anything there: an app gets only what this lets through.
#[path = "../system/userland/src/bin/open/what.rs"]
mod what;
use what::{MOST, What, what};

fn of<'a>(args: &[&'a str]) -> Result<What<'a>, &'static str> { what(&args.iter().map(|a| a.as_bytes()).collect::<Vec<_>>()) }

#[test]
fn addresses_and_pages_are_taken() {
    for (a, kind) in [("https://example.com/a?b=c#d", "https"), ("http://127.0.0.1:8000/", "http"), ("HTTP://EXAMPLE.COM", "http"), ("hTTpS://x", "https"), ("https://example.com/%20/ä/日本/'\"$(x)`;&|", "https"), ("https://a@b:1/--no-sandbox", "https")] { assert_eq!(of(&[a]), Ok(What::Address(a, kind)), "{a}"); }
    for (f, kind) in [("/home/a.html", "html"), ("b.HTM", "html"), ("./-x.html", "html"), ("../a b.Html", "html"), ("./a:b.html", "html"), ("/home/a.pdf", "pdf"), ("/home/a\nb.html", "html"), (".html", "html"), ("/a/http://b.html", "html")] { assert_eq!(of(&[f]), Ok(What::File(f.as_bytes(), kind)), "{f}"); }
    // A file's name can be any bytes.
    assert_eq!(what(&[b"/home/\xFF.html"]), Ok(What::File(b"/home/\xFF.html", "html")));
}
#[test]
fn everything_else_is_refused_with_a_sentence() {
    for args in [&[][..], &[""], &["https://a", "https://b"], &["--no-sandbox"], &["-"], &["--help"], &["-x.html"], &["javascript:alert(1)"], &["JavaScript:alert(1)//.html"], &["file:///etc/passwd"], &["file:///home/a.html"], &["mailto:a@b.c"], &["data:text/html,a.html"], &["brave://settings"], &["chrome://a.html"],
        &["https://"], &["http:///a"], &["https:example.com"], &["http:/a.html"], &["https://a b"], &["https://a\nb"], &["https://a\tb"], &["https://a\u{0}b"], &["https://a\u{7f}"], &["https://a\u{202e}b"], &["https://a\u{200b}b"], &["https://a\u{a0}b"], &["https://a\u{3000}b"], &["https://a\u{2028}b"], &[" https://a"],
        &["/programs/hello-linux"], &["/home"], &["/home/"], &["/home/a.html/"], &["a.exe"], &["html"], &["a.html.exe"]] {
        let e = of(args).expect_err(&format!("{args:?} was taken"));
        assert!(e.ends_with('.') && e.len() > 20, "{args:?}: {e}");
    }
    assert!(what(&[b"https://\xFF"]).is_err() && what(&[b"/home/a\0.html"]).is_err());
    let long = |n: usize| format!("https://{}", "a".repeat(n - 8));
    assert!(of(&[&long(MOST)]).is_ok() && of(&[&long(MOST + 1)]).is_err() && MOST == 8192);
}
/// Whatever comes, an app gets one word that begins with a web address or is a file's path, and nothing stops with a panic.
#[test]
fn nothing_at_random_gets_through_as_something_else() {
    let parts: [&[u8]; 22] = [b"http", b"https", b"://", b":", b"/", b"-", b"--", b".html", b".pdf", b".htm", b"a", b" ", b"\n", b"\0", b"\xFF", b"\xE2\x80\xAE", b"..", b"file", b"javascript:", b"HTTP", b"?", b"\xC3"];
    let mut dice = 0x2545F4914F6CDD1Du64;
    let mut next = || { dice ^= dice << 13; dice ^= dice >> 7; dice ^= dice << 17; dice as usize };
    let (mut addresses, mut files) = (0, 0);
    for _ in 0..300_000 {
        let first: &[u8] = [&b""[..], b"", b"https://a", b"HTTP://"][next() % 4];
        let a: Vec<u8> = first.iter().copied().chain((0..1 + next() % 7).flat_map(|_| parts[next() % parts.len()].to_vec())).collect();
        match what(&[&a]) {
            Ok(What::Address(s, kind)) => { addresses += 1; assert!(s.as_bytes() == a && a.to_ascii_lowercase().starts_with(format!("{kind}://").as_bytes()) && !s.chars().any(|c| c.is_control() || c.is_whitespace() || c == '\u{202e}'), "{s:?}"); }
            Ok(What::File(f, kind)) => { files += 1; assert!(f == a && f[0] != b'-' && !f.contains(&0) && f.to_ascii_lowercase().ends_with(if kind == "pdf" { b".pdf" } else { if f.to_ascii_lowercase().ends_with(b".htm") { b".htm" } else { b"html" } }), "{f:?}"); }
            Err(_) => {}
        }
    }
    assert!(addresses > 1000 && files > 1000, "{addresses} {files}");
}
