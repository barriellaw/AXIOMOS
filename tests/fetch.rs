//! What `fetch` makes of addresses and of what web servers say, without a network. A server may say anything: that must neither stop the program,
//! nor lead it away from secure connections, nor pass a part off for the whole. The connection itself is in `tests/crypto.rs` and `tests/network.rs`.
use std::io;

#[path = "../system/userland/src/bin/fetch/http.rs"]
#[allow(dead_code)]
mod http;
use http::*;

fn at(text: &str) -> (String, u16, String) { let a = address(text).unwrap_or_else(|e| panic!("{text}: {e}")); (a.name, a.port, a.path) }
fn is(name: &str, port: u16, path: &str) -> (String, u16, String) { (name.into(), port, path.into()) }

#[test]
fn addresses() {
    for (text, name, port, path) in [
        ("https://example.com", "example.com", 443, "/"), ("https://example.com/", "example.com", 443, "/"), ("HTTPS://Example.COM/A", "example.com", 443, "/A"),
        ("https://example.com:8443/a/b?c=d/e&f=:@", "example.com", 8443, "/a/b?c=d/e&f=:@"), ("https://example.com?q", "example.com", 443, "/?q"),
        ("https://example.com/a#part", "example.com", 443, "/a"), ("https://example.com#a/b", "example.com", 443, "/"), ("https://10.0.2.2:1/x", "10.0.2.2", 1, "/x"),
        ("https://a_b.my-site.org/%20%2F", "a_b.my-site.org", 443, "/%20%2F"), ("https://a.b/c/../d/./e/", "a.b", 443, "/d/e/"), ("https://a.b/../../c?x=../y", "a.b", 443, "/c?x=../y"),
        ("https://a.b/c/..", "a.b", 443, "/"), ("https://a.b/c//d", "a.b", 443, "/c//d"),
    ] { assert_eq!(at(text), is(name, port, path), "{text}"); }
    for text in ["http://example.com/", "example.com", "", "ftp://a/", "https:/a", "https:a", "file:///etc/passwd", " https://a/", "/etc/passwd", "httpsx://a/"] {
        assert_eq!(address(text).err().as_deref(), Some("fetch only takes addresses that begin with https://. At others nobody can say who answers."), "{text}");
    }
    let long = format!("https://{}.com/", "a".repeat(260));
    let far = format!("https://a.com/{}", "a".repeat(9000));
    for text in ["https://", "https:///a", "https://?a", "https://user@a.com/", "https://good.com@evil.com/", "https://good.com:443@evil.com/", "https://a.com:/", "https://a.com:0/", "https://a.com:65536/", "https://a.com:+1/",
        "https://a.com:1:2/", "https://a..com/", "https://.com/", "https://a.com./", "https://[::1]/", "https://a b/", "https://a.com/b c", "https://a.com/b\r\nHost: c", "https://a.com\n/", "https://a.com/\0", "https://a.com/\x1b[2J",
        "https://a.com/\x7f", "https://bücher.de/", "https://a.com/ü", "https://a.com\\@b.com/", "https://a%2ecom/", &long, &far] {
        assert_eq!(address(text).err().as_deref(), Some("That address can't be right. It has to look like https://example.com/file."), "{text:?}");
    }
}
#[test]
fn other_places() {
    let from = address("https://a.com:8443/b/c?d/e").unwrap();
    for (to, name, port, path) in [
        ("https://b.org/x", "b.org", 443, "/x"), ("HTTPS://b.org", "b.org", 443, "/"), ("//b.org:1/x", "b.org", 1, "/x"), ("/x?y", "a.com", 8443, "/x?y"), ("x", "a.com", 8443, "/b/x"), ("../x#z", "a.com", 8443, "/x"),
        ("?y", "a.com", 8443, "/b/c?y"), ("./x:y", "a.com", 8443, "/b/x:y"), ("/x?http://c", "a.com", 8443, "/x?http://c"),
    ] { let a = follow(&from, to).unwrap_or_else(|e| panic!("{to}: {e}")); assert_eq!((a.name, a.port, a.path), is(name, port, path), "{to}"); }
    for to in ["http://a.com/x", "HTTP://a.com/x", "ftp://a.com/", "javascript:alert(1)", "file:///etc/passwd", "data:,x", "http:x", "", "#x", "//", "//user@b.org/", "/x\r\nCookie: y", "https://", "x y", "https:x", "/\u{fc}"] {
        assert!(follow(&from, to).is_err(), "{to:?}");
    }
}
#[test]
fn names_for_files() {
    for (text, name) in [("/a.txt", Some("a.txt")), ("/b/a.txt?x=/y.z", Some("a.txt")), ("/a%2Fb", Some("a%2Fb")), ("/-", None), ("/", None), ("", None), ("/a/", None), ("/.bashrc", None), ("/a/..", None), ("/...", None), ("/?a.txt", None), ("/-rf", Some("-rf"))] {
        assert_eq!(file_name(&address(&format!("https://a.com{text}")).unwrap()), name, "{text}");
    }
}
#[test]
fn what_it_asks() {
    let ask = |t| String::from_utf8(ask(&address(t).unwrap())).unwrap();
    assert_eq!(ask("https://a.com/b?c"), "GET /b?c HTTP/1.1\r\nHost: a.com\r\nUser-Agent: fetch\r\nAccept: */*\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n");
    assert!(ask("https://a.com:8443").starts_with("GET / HTTP/1.1\r\nHost: a.com:8443\r\n"));
}

fn heads(text: &str) -> Result<Option<(u16, Option<String>, Size, usize)>, &'static str> { head(text.as_bytes()).map(|h| h.map(|(h, n)| (h.status, h.to, h.size, n))) }
#[test]
fn heads_of_answers() {
    use Size::*;
    for (text, status, to, size) in [
        ("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n", 200, None, Known(5)), ("HTTP/1.0 200\r\n\r\n", 200, None, UntilEnd), ("HTTP/1.1 200 \r\ncontent-length:0\r\nX: y\r\n\r\n", 200, None, Known(0)),
        ("HTTP/1.1 200 OK\r\nTransfer-Encoding:  Chunked \r\n\r\n", 200, None, Pieces), ("HTTP/1.1 302 Found\r\nLocation: /x\r\nContent-Length: 1\r\n\r\n", 302, Some("/x"), Known(1)),
        ("HTTP/1.1 200 OK\r\nContent-Length: 5\r\nContent-Length: 5\r\n\r\n", 200, None, Known(5)), ("HTTP/1.1 404 Nicht gefunden \u{fc}\r\nX: \u{fc}\r\n\r\n", 404, None, UntilEnd),
        ("HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 103 Early\r\nLink: x\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 7\r\n\r\n", 200, None, Known(7)), ("HTTP/1.1 200 OK\r\nContent-Length: 18446744073709551615\r\n\r\n", 200, None, Known(u64::MAX)),
    ] {
        let (body, all) = (format!("{text}body\r\n\r\n"), Ok(Some((status, to.map(String::from), size, text.len()))));
        assert_eq!(heads(&body), all, "{text}");
        for n in 0..text.len() { assert_eq!(head(&text.as_bytes()[..n]).map(|h| h.is_none()), Ok(true), "{n} of {text}"); }
    }
    let (many, one) = (format!("HTTP/1.1 200 OK\r\n{}", "X: y\r\n".repeat(11000)), format!("HTTP/1.1 200 OK\r\nX: {}", "y".repeat(66000)));
    let endless = "HTTP/1.1 100 Continue\r\n\r\n".repeat(3000);
    for text in [
        "SSH-2.0-OpenSSH_9.9\r\n\r\n", "HTTP/1.1 404 \x1b[31mGone\r\n\r\n", "HTTP/2 200 OK\r\n\r\n", "HTTP/1.1 20 OK\r\n\r\n", "HTTP/1.1 2000 OK\r\n\r\n", "HTTP/1.1 +20 OK\r\n\r\n", "HTTP/1.1  200 OK\r\n\r\n", "HTTP/1.1 000 OK\r\n\r\n", "HTTP/1.1 999 OK\r\n\r\n", "HTTP/1.1 101 Other\r\n\r\n",
        "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nContent-Length: 6\r\n\r\n", "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nTransfer-Encoding: chunked\r\n\r\n", "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Length: 5\r\n\r\n",
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: gzip, chunked\r\n\r\n", "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nTransfer-Encoding: chunked\r\n\r\n", "HTTP/1.1 200 OK\r\nContent-Length: -5\r\n\r\n", "HTTP/1.1 200 OK\r\nContent-Length: +5\r\n\r\n",
        "HTTP/1.1 200 OK\r\nContent-Length: 5, 5\r\n\r\n", "HTTP/1.1 200 OK\r\nContent-Length: \r\n\r\n", "HTTP/1.1 200 OK\r\nContent-Length: 18446744073709551616\r\n\r\n", "HTTP/1.1 200 OK\r\nContent-Length : 5\r\n\r\n",
        "HTTP/1.1 200 OK\r\n Content-Length: 5\r\n\r\n", "HTTP/1.1 200 OK\r\nX: y\r\n folded\r\n\r\n", "HTTP/1.1 200 OK\r\nnothing\r\n\r\n", "HTTP/1.1 200 OK\r\n: x\r\n\r\n", "HTTP/1.1 200 OK\r\nX: a\rb\r\n\r\n", "HTTP/1.1 200 OK\r\nX: a\nContent-Length: 5\r\n\r\n", "HTTP/1.1 200 OK\r\nX: \0\r\n\r\n",
        "HTTP/1.1 302 Found\r\nLocation: /a\r\nLocation: /b\r\n\r\n", &many, &one, &endless,
    ] { assert!(heads(text).is_err(), "{:?}", &text[..text.len().min(120)]); }
}

/// What comes out when it arrives in these parts, whether that is all of it, and whether something was wrong.
fn body<'a>(size: Size, parts: impl IntoIterator<Item = &'a [u8]>, ended: bool) -> (Vec<u8>, bool, bool) {
    let (mut b, mut out, mut wrong) = (Body::new(size), vec![], false);
    for p in parts { if b.take(p, &mut |d| { out.extend_from_slice(d); Ok(()) }).is_err() { wrong = true; break; } }
    (out, !wrong && b.whole(ended), wrong)
}
#[test]
fn bodies_however_they_arrive() {
    let pieces = b"5\r\nhello\r\n1;why=\"not\"\r\n,\r\n00006 \r\n world\r\n0\r\nMore: this\r\nand: that\r\n\r\n".as_slice();
    for (size, text) in [(Size::Pieces, pieces), (Size::Known(12), b"hello, world"), (Size::UntilEnd, b"hello, world")] {
        let says = |parts: Vec<&[u8]>| { let (out, whole, wrong) = body(size, parts, true); assert!(out == b"hello, world" && whole && !wrong, "{}", String::from_utf8_lossy(&out)); };
        says(text.chunks(1).collect());
        for n in 0..=text.len() { says(vec![&text[..n], &text[n..]]); }
        // Every beginning is less than the whole. Without a size only the end of the connection can say.
        for n in 0..text.len() { assert!(!body(size, [&text[..n]], !matches!(size, Size::UntilEnd)).1, "{n}"); }
    }
    assert!(body(Size::Known(12), [&b"hello, world"[..]], false).1 && body(Size::Pieces, [pieces], false).1 && body(Size::Known(0), [], false).1);
    // What comes after the end isn't part of it.
    assert_eq!(body(Size::Known(5), [&b"hello, world"[..]], true), (b"hello".to_vec(), true, false));
    assert_eq!(body(Size::Pieces, [&b"1\r\na\r\n0\r\n\r\nrest"[..], b"5\r\n"], true), (b"a".to_vec(), true, false));
    let (long, trailers, name) = (format!("1;{}", "x".repeat(70000)), format!("0\r\n{}", "a: b\r\n".repeat(12000)), format!("0\r\n{}", "a".repeat(70000)));
    for text in ["\r\n", "x\r\n", "-1\r\n", "+1\r\na\r\n", "0x1\r\na\r\n", " 1\r\na\r\n", "1\na\r\n", "1\r\nab\r\n", "1\r\na\n", "1\ra", "1 1\r\na\r\n", "10000000000000000\r\n", "fffffffffffffffff\r\n", ";\r\n", &long, &trailers, &name] {
        assert!(body(Size::Pieces, [text.as_bytes()], true).2, "{:?}", &text[..text.len().min(60)]);
    }
}
#[test]
fn no_room_is_said() {
    for (size, text) in [(Size::Known(5), "hello"), (Size::UntilEnd, "hello"), (Size::Pieces, "5\r\nhello\r\n0\r\n\r\n")] {
        let e = Body::new(size).take(text.as_bytes(), &mut |_| Err(io::ErrorKind::StorageFull.into())).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::StorageFull);
    }
}
#[test]
fn damaged_answers_do_no_harm() {
    let good = [
        "HTTP/1.1 200 OK\r\nServer: x\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n7;a=b\r\n, world\r\n0\r\nx: y\r\n\r\n", "HTTP/1.1 200 OK\r\nContent-Length: 12\r\n\r\nhello, world",
        "HTTP/1.1 302 Found\r\nLocation: https://b.org/c/../d?e#f\r\nContent-Length: 0\r\n\r\n", "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.0 200 OK\r\n\r\nhello, world",
    ];
    let from = address("https://a.com/b/c").unwrap();
    let mut x = 88172645463325252u64;
    let mut dice = |n: usize| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % n.max(1) as u64) as usize };
    let mut read = 0;
    for n in 0..100_000 {
        let mut b = good[n % good.len()].as_bytes().to_vec();
        for _ in 0..1 + dice(4) {
            if b.len() < 2 { break; }
            let i = dice(b.len());
            match dice(5) { 0 => b[i] ^= 1 << dice(8), 1 => b[i] = b"\r\n:;, 09afF/.%"[dice(14)], 2 => { b.remove(i); } 3 => b.truncate(i + 1), _ => { let j = i + dice(b.len() - i); let again = b[i..j].to_vec(); b.splice(i..i, again); } }
        }
        let Ok(Some((h, at))) = head(&b) else { continue };
        read += 1;
        assert!(at <= b.len() && (200..600).contains(&h.status));
        if let Some(a) = h.to.and_then(|t| follow(&from, &t).ok()) {
            let asked = ask(&a);
            assert!(asked.windows(4).filter(|w| w == b"\r\n\r\n").count() == 1 && asked.iter().filter(|b| **b == b'\n').count() == 7 && asked.iter().all(|b| matches!(b, b'\r' | b'\n' | 32..127)), "{}", String::from_utf8_lossy(&asked));
        }
        let (out, _, _) = body(h.size, b[at..].chunks(1 + dice(20)), true);
        assert!(out.len() <= b.len() - at);
        if let Size::Known(n) = h.size { assert!(out.len() as u64 <= n); }
    }
    assert!(read > 20_000, "only {read} heads could be read, so this shows little");
}
#[test]
fn it_says_why_it_isnt_sure() {
    let day = day(2_208_988_800);
    assert_eq!(day, "1 January 2040");
    for (why, more) in [
        (Doubt::Stranger, "Nobody AXIOM trusts vouches for it."), (Doubt::Name, "What it showed belongs to another name."),
        (Doubt::Time, "What it showed isn't valid on 1 January 2040, today by this computer's clock. If that date is wrong, this may be too."), (Doubt::Broken, "What it showed is damaged or meant for something else."),
    ] { assert_eq!(refusal("a.com", why, &day), format!("AXIOM can't be sure that this is really a.com. The connection was not made.\n{more}")); }
}
