//! Everything that only Brave needs (46): the browser as `apps/brave` builds it, with its sandbox on, from the menu and from links. Part of `tests/axiom.rs`, in a file of its own so that it can go and come back whole.
use super::*;

/// Brave as `apps/brave` builds it from its source, with its sandbox on, and what it is to open. None: it isn't here. Building it takes hours, and GitHub's computers
/// don't have it, so it may be missing even with `AXIOM_NO_SKIP`; a file that isn't the recipe's is a failure. `more` goes on the disk too, and `first` runs before it.
fn brave(name: &str, net: axiom_host::Net, first: &str, opens: &str, more: &[(&str, &str)]) -> Option<(Desk, PathBuf)> {
    if !ready() { return None; }
    let (recipe, mut all) = match axiom_host::apps::find(&Path::new(axiom_host::ROOT).join("apps"), "brave") {
        Ok(a) => a,
        Err(axiom_host::apps::Lack::Missing(why)) => { println!("SKIPPED: Brave is missing. {why}"); return None; }
        Err(axiom_host::apps::Lack::Wrong(why)) => panic!("{why}"),
    };
    println!("Brave {}, built from its source, {}", recipe.version, recipe.sum);
    // On the web it fetches lists of what to block, tens of megabytes.
    let data = save_disk(name, 4096 * 128);
    for (at, text) in more { all.insert(at.to_string(), text.as_bytes().to_vec()); }
    // What it says goes into a file of its own: its crash reporter goes on for a moment after it, and would write over the last line.
    all.insert("/axiom/b".into(), format!("{first}/axiom/as-person {} --no-first-run --user-data-dir=/home/brave {opens} 2> /home/said\necho gave $? > /home/gave\n", recipe.start).into_bytes());
    let extra: Vec<(&str, &[u8])> = all.iter().map(|(n, b)| (n.as_str(), &b[..])).collect();
    // Read whole at the start, it alone takes half of the usual 1 GB, and what is left isn't enough for a page.
    let mut d = desk_on(net, name, Some(&data), &extra, if std::env::var_os("AXIOM_READ_ALL").is_some() { &["-no-reboot", "-m", "2048"] } else { &["-no-reboot"] });
    d.appears(1);
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash b");
    Some((d, data))
}
/// From the page that all of these start with to one of Brave's own, whose text goes on the clipboard until what waits for it there turns AXIOM off.
/// Brave opens those only for a person: on its command line they do nothing.
fn copies_brave_page(d: &mut Desk, name: &str, title: &str) {
    while d.r.colour(640, 400) != [0x14, 0xA0, 0x3C] { d.r.wait("the page"); }
    d.keys("ctrl+l");
    d.r.pass(500, "Brave drops what is typed while its address bar isn't ready, and never says when it is");
    d.keys(&format!("b r a v e shift+semicolon slash slash {name} ret"));
    d.r.until_window(title);
    d.r.pass(500, "a script of the page writes its text");
    keep_picture(d, &format!("brave-{}", name.replace(' ', "")));
    d.r.click(900, 600, 1);
    // Nothing says when that script is done, and without KVM it takes seconds.
    d.r.ends = true;
    while d.c.try_wait().unwrap().is_none() && Instant::now() < d.r.end { d.keys("ctrl+a ctrl+c"); d.r.pass(500, "what waits for the text looks at it"); }
}
/// A browser, not by this project: a page from the disk whose script runs, a click and a word typed into it, a link to a page from a server, and closing it.
#[test]
fn brave_shows_a_page() {
    const PAGE: &str = r##"<!doctype html><title>A page</title>
<style>* { margin: 0 } body { background: #14a03c } div, a, input { position: absolute; left: 100px; top: 100px; width: 200px; height: 100px } div { background: #a01478 } a { left: 500px; background: #5014a0 } input { top: 300px; height: 20px }</style>
<div id=a></div><input id=i><a href="http://127.0.0.1:8000/next.html"></a><script>
a.onclick = () => a.style.background = "#1450a0"
i.oninput = () => { if (i.value == "any") document.body.style.background = "#a0a014" }
</script>"##;
    let next = "<!doctype html><title>Another page</title><body style='background: #7814a0'>";
    let Some((mut d, data)) = brave("brave", axiom_host::Net::Closed, "busybox httpd -f -p 8000 -h /axiom/www &\n", "file:///axiom/page.html", &[("/axiom/page.html", PAGE), ("/axiom/www/next.html", next)]) else { return };
    let begun = Instant::now();
    let shows = |d: &mut Desk, c: [u8; 3]| d.r.picture().chunks_exact(3).filter(|p| (0..3).all(|i| p[i].abs_diff(c[i]) < 3)).count() > 10_000;
    while !shows(&mut d, [0x14, 0xA0, 0x3C]) { d.r.wait("the page"); }
    println!("the page is there after {:?}", begun.elapsed());
    // Brave's own build has a bar here at its first start, about the use that it reports. Ours reports nothing, so the page begins where the bar would be.
    assert_eq!(d.r.colour(640, 140), [0x14, 0xA0, 0x3C], "there is something between the address and the page");
    // Browsers pass over what is clicked in the first moments of a page, so nobody hits what has only just come. The pointer covers the very place.
    while d.r.colour(260, 244) != [0x14, 0x50, 0xA0] { d.r.click(333, 269, 1); std::thread::sleep(Duration::from_millis(300)); d.r.wait("what the page does at a click"); }
    d.r.click(300, 432, 1);
    d.keys("a n y");
    while !shows(&mut d, [0xA0, 0xA0, 0x14]) { d.r.wait("what the page does at a word"); }
    keep_picture(&mut d, "brave");
    d.r.click(733, 269, 1);
    while !shows(&mut d, [0x78, 0x14, 0xA0]) { d.r.wait("the page from the server"); }
    println!("all of it after {:?}", begun.elapsed());
    d.keys("alt+f4");
    while shows(&mut d, [0x78, 0x14, 0xA0]) { d.r.wait("the window to go"); }
    // It writes down what it knows before it ends.
    std::thread::sleep(Duration::from_millis(2500));
    d.menu(0);
    d.off("turning off after Brave");
    has(&inside_with("brave2", "cat /home/gave\n", &[], Some(&data)), &["gave 0\n"]);
    let _ = fs::remove_file(data);
}
/// What Brave itself says of its sandbox, and what `/proc` says of its programs: the first is only what the browser believes. Then number 1 of its zygote's room is ended, and
/// nobody of that room may be left.
#[test]
fn brave_is_in_its_rooms() {
    const LOOK: &str = r#"
rooms() { echo $(busybox readlink /proc/$1/ns/user || echo none) $(busybox readlink /proc/$1/ns/pid || echo none) $(busybox readlink /proc/$1/ns/net || echo none); }
up() { busybox sed -n 's/^PPid:.//p' /proc/$1/status; }
look() { for p in /proc/[0-9]*; do busybox grep -q brave $p/cmdline 2> /dev/null || continue; n=${p#/proc/}
    echo $1 $n $(up $n) $(busybox sed -n 's/^State:.\(.\).*/\1/p;s/^CapEff:.//p;s/^Seccomp:.//p' $p/status) $(rooms $n) $(busybox tr '\0' '\n' < $p/cmdline | busybox grep -m 1 -e --type= || echo browser); done; }
until clip --paste 2> /dev/null | busybox grep -q adequately; do busybox sleep 0.2; done
clip --paste > /home/text
own=$(busybox readlink /proc/self/ns/pid)
echo own 0 0 S 0 0 $(rooms self) terminal > /home/rooms
look before >> /home/rooms
for p in /proc/[0-9]*; do n=${p#/proc/}
    [ "$(busybox readlink $p/ns/pid)" != "$own" ] && [ "$(busybox readlink /proc/$(up $n)/ns/pid)" = "$own" ] && echo first $n 0 S 0 0 0 0 0 - >> /home/rooms && busybox kill -9 $n; done
busybox sleep 1
look after >> /home/rooms
/axiom/shell /axiom/end
"#;
    let more = [("/axiom/look", LOOK), ("/axiom/end", "poweroff\n"), ("/axiom/page.html", "<!doctype html><body style='background: #14a03c'>")];
    let Some((mut d, data)) = brave("rooms", axiom_host::Net::Closed, "busybox sh /axiom/look 2> /home/looked &\n", "file:///axiom/page.html", &more) else { return };
    copies_brave_page(&mut d, "s a n d b o x", "Sandbox Status");
    d.off("what looks at Brave's programs turns off");
    let t = inside_with("rooms2", "cat /home/text /home/rooms\n", &[], Some(&data));
    has(&t, &["Layer 1 Sandbox\tNamespace", "PID namespaces\tYes", "Network namespaces\tYes", "Seccomp-BPF sandbox\tYes", "Seccomp-BPF sandbox supports TSYNC\tYes", "You are adequately sandboxed."]);
    // When, number, parent, state, rights, filter, the rooms for users, numbers and networks, and what it is.
    let t = t.replace('\r', "").replace("You are adequately sandboxed.", "");
    let all: Vec<Vec<&str>> = t.lines().map(|l| l.split(' ').collect::<Vec<_>>()).filter(|l| l.len() == 10 && ["own", "before", "first", "after"].contains(&l[0])).collect();
    let of = |when: &str| all.iter().filter(|l| l[0] == when).cloned().collect::<Vec<_>>();
    let (own, first, before, after) = (&of("own")[0], of("first"), of("before"), of("after"));
    let away: Vec<_> = before.iter().filter(|l| l[7] != own[7]).collect();
    assert!(away.iter().all(|l| l[6] != own[6] && l[8] != own[8]), "one is in a process room and yet outside\n{t}");
    // A page's process is alone in a room inside the zygote's.
    let pages: Vec<_> = away.iter().filter(|l| l[3] != "Z" && away.iter().any(|up| up[1] == l[2] && up[7] != l[7])).collect();
    assert!(!pages.is_empty() && pages.iter().all(|l| l[4] == "0000000000000000" && l[5] == "2"), "a page's process isn't behind all of it\n{t}");
    assert!(first.len() == 1 && away.len() > 2 && !after.is_empty() && after.iter().all(|l| away.iter().all(|a| a[1] != l[1])), "somebody of the room is left\n{t}");
    let _ = fs::remove_file(data);
}
/// Nobody may take it for Brave's own build: its page about itself says whose it is, and that it is the version of the recipe.
#[test]
fn brave_says_whose_build_it_is() {
    let first = "busybox sh -c 'until clip --paste 2> /dev/null | busybox grep -q Chromium; do busybox sleep 0.2; done; clip --paste > /home/text; /axiom/shell /axiom/end' &\n";
    let more = [("/axiom/end", "poweroff\n"), ("/axiom/page.html", "<!doctype html><body style='background: #14a03c'>")];
    let Some((mut d, data)) = brave("whose", axiom_host::Net::Closed, first, "file:///axiom/page.html", &more) else { return };
    copies_brave_page(&mut d, "v e r s i o n", "About Version");
    d.off("what reads the page turns off");
    let recipe = axiom_host::apps::find(&Path::new(axiom_host::ROOT).join("apps"), "brave").unwrap().0;
    has(&inside_with("whose2", "cat /home/text\n", &[], Some(&data)), &["unofficial build for AXIOM", &recipe.version]);
    let _ = fs::remove_file(data);
}
/// Any website, to look at: a picture every three seconds goes where `AXIOM_PICTURES` says. `AXIOM_CLICKS="640,572 …"` clicks there, one place after each picture.
/// With `AXIOM_WEB=--force-first-run` it is what Brave shows somebody who starts it for the first time.
#[test]
#[ignore = "by hand: AXIOM_WEB=https://… AXIOM_PICTURES=folder"]
fn brave_by_hand() {
    let Some((mut d, data)) = brave("web", axiom_host::Net::Open, "", &std::env::var("AXIOM_WEB").unwrap(), &[]) else { return };
    let clicks = std::env::var("AXIOM_CLICKS").unwrap_or_default();
    let mut clicks = clicks.split_whitespace().map(|c| { let (x, y) = c.split_once(',').unwrap(); (x.parse().unwrap(), y.parse().unwrap()) });
    for n in 0..8 { std::thread::sleep(Duration::from_secs(3)); keep_picture(&mut d, &format!("web-{n}")); if let Some((x, y)) = clicks.next() { d.r.click(x, y, 1); } }
    d.keys("alt+f4");
    std::thread::sleep(Duration::from_secs(3));
    d.menu(0);
    println!("{}\n{}", d.off("turning off after the web"), inside_with("web2", "cat /home/said /home/gave\n", &[], Some(&data)));
    let _ = fs::remove_file(data);
}
/// Types the address of `/axiom/page.html`, which is green, into Brave. Brave asks the page before it obeys Ctrl+L, and until a busy page has answered, the page gets what is typed: on Linux too, where a page that takes 0.7 seconds loses the same letters. Without its first letters an address is something to search for, so it is typed again then.
fn to_the_page(d: &mut Desk) {
    for _ in 0..4 {
        d.keys("ctrl+l");
        d.r.pass(500, "Brave never says when its address bar is ready");
        d.keys("f i l e shift+semicolon slash slash slash a x i o m slash p a g e dot h t m l ret");
        let typed = Instant::now();
        while typed.elapsed() < Duration::from_secs(15) {
            if mostly(d, [0x14, 0xA0, 0x3C]) { return; }
            d.r.wait("the page");
        }
        println!("typed, and no page: {:?}", d.r.windows());
    }
    panic!("Brave never showed the page: {:?}", d.r.windows());
}
const BRAVE: u32 = TERMINAL + 1;
fn mostly(d: &mut Desk, c: [u8; 3]) -> bool { d.r.picture().chunks_exact(3).filter(|p| (0..3).all(|i| p[i].abs_diff(c[i]) < 3)).count() > 10_000 }
/// As a person opens it for the first time: with nothing typed, and in the folder in which it keeps what it knows by itself.
#[test]
fn brave_opens_from_the_menu() {
    let data = save_disk("bravemenu", 4096 * 128);
    let Some(mut d) = desk_with_apps("bravemenu", &data, &[("/axiom/page.html", "<!doctype html><title>A page</title><body style='background: #14a03c'>")]) else { return };
    assert_eq!(d.lines(), TERMINAL + 1 + 2);
    keep_picture(&mut d, "apps-menu");
    d.r.click(1200, 300, 1);
    let begun = Instant::now();
    d.menu(BRAVE);
    while !d.r.windows().unwrap().iter().any(|w| w.contains(" program ")) { d.r.wait("Brave's window"); }
    println!("its window is there after {:?}", begun.elapsed());
    d.r.pass(3000, "Brave drops what is typed while its address bar isn't ready, and never says when it is");
    keep_picture(&mut d, "brave-first");
    println!("{:?}", d.r.windows());
    to_the_page(&mut d);
    keep_picture(&mut d, "brave-menu");
    assert!(!d.r.windows().unwrap().iter().any(|w| w.contains(" term ") || w.contains(" message ")));
    // Once more while it is open: another window of the same program, and nobody says that Brave stopped.
    d.menu(BRAVE);
    while d.r.windows().unwrap().iter().filter(|w| w.contains(" program ")).count() != 2 { d.r.wait("Brave's second window"); }
    d.r.pass(2000, "the second start ends by itself, and only a message would tell");
    keep_picture(&mut d, "brave-twice");
    println!("{:?}", d.r.windows());
    assert!(!d.r.windows().unwrap().iter().any(|w| w.contains(" message ")), "{:?}", d.r.windows());
    d.keys("alt+f4");
    while d.r.windows().unwrap().iter().filter(|w| w.contains(" program ")).count() != 1 { d.r.wait("the second window to go"); }
    d.keys("alt+f4");
    while d.r.windows().unwrap().iter().any(|w| w.contains(" program ")) { d.r.wait("the window to go"); }
    d.menu(0);
    d.off("turning off after Brave");
    let _ = fs::remove_file(data);
}
const COLOURS: [(&str, &str); 3] = [("/axiom/page.html", "<!doctype html><title>A page</title><body style='background: #14a03c'>"), ("/axiom/www/one.html", "<!doctype html><title>One</title><body style='background: #a01478'>"), ("/axiom/www/two.html", "<!doctype html><title>Two</title><body style='background: #7814a0'>")];
/// With Brave closed a link opens it, and with Brave open it comes as another page in the same window, from the same program.
#[test]
fn a_link_opens_in_brave() {
    let data = save_disk("bravelink", 4096 * 128);
    const COUNT: &str = "n=0; for p in /proc/[0-9]*; do busybox tr '\\0' ' ' < $p/cmdline 2> /dev/null | busybox grep '^/apps/brave/[^ ]*/brave ' | busybox grep -qv -e --type= && n=$((n + 1)); done; echo $n programs >> /home/many\n";
    let first = "busybox httpd -p 8000 -h /axiom/www\nx-www-browser http://127.0.0.1:8000/one.html\necho first gave $? >> /home/many\n";
    let second = format!("{COUNT}xdg-open http://127.0.0.1:8000/two.html\necho second gave $? >> /home/many\nbusybox sleep 4\n{COUNT}echo done >> /home/many\n");
    let more = [&COLOURS[..], &[("/axiom/b", first), ("/axiom/c", &second), ("/axiom/e", "xdg-open http://127.0.0.1:8000/one.html\n")]].concat();
    let Some(mut d) = desk_with_apps("bravelink", &data, &more) else { return };
    let run = |d: &mut Desk, what: &str| { d.keys("ctrl+alt+t"); d.r.until_waits(); d.keys(&format!("b u s y b o x spc s h spc slash a x i o m slash {what} ret")); };
    let begun = Instant::now();
    run(&mut d, "b");
    while !mostly(&mut d, [0xA0, 0x14, 0x78]) { d.r.wait("the first page"); }
    println!("the first link after {:?}", begun.elapsed());
    keep_picture(&mut d, "link-first");
    let begun = Instant::now();
    run(&mut d, "c");
    while !mostly(&mut d, [0x78, 0x14, 0xA0]) { d.r.wait("the second page"); }
    println!("the second link after {:?}", begun.elapsed());
    keep_picture(&mut d, "link-second");
    d.r.until_line(|w| w.contains(" term ") && w.ends_with("\" waits"), "the second script to be through");
    while d.r.windows().unwrap().iter().filter(|w| w.contains(" term ") && w.ends_with("\" waits")).count() != 2 { d.r.wait("the second script to be through"); }
    let all = d.r.windows().unwrap();
    assert_eq!(all.iter().filter(|w| w.contains(" program ")).count(), 1, "{all:?}");
    // It lies in front of the Terminal now, or a person whose program covers it would see nothing. So it does after it was put away.
    let in_front = |d: &mut Desk| { d.r.until_line(|w| w.contains(" front ") && w.contains(" program "), "Brave in front"); };
    in_front(&mut d);
    d.put_away("Two");
    run(&mut d, "e");
    while !mostly(&mut d, [0xA0, 0x14, 0x78]) { d.r.wait("the first page again"); }
    in_front(&mut d);
    d.menu(0);
    d.off("turning off with Brave open");
    let t = inside_with("bravelink2", "cat /home/many\n", &[], Some(&data));
    has(&t, &["first gave 0\n1 programs\nsecond gave 0\n1 programs\ndone\n"]);
    let _ = fs::remove_file(data);
}
/// One page with a coloured square in its middle.
fn small_pdf() -> Vec<u8> {
    let draws = "0.078 0.627 0.235 rg 50 50 300 300 re f";
    let parts = ["<< /Type /Catalog /Pages 2 0 R >>".to_string(), "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(), "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 4 0 R >>".into(), format!("<< /Length {} >>\nstream\n{draws}\nendstream", draws.len())];
    let (mut b, mut at) = (String::from("%PDF-1.4\n"), Vec::new());
    for (i, p) in parts.iter().enumerate() { at.push(b.len()); b += &format!("{} 0 obj\n{p}\nendobj\n", i + 1); }
    let table = b.len();
    b += "xref\n0 5\n0000000000 65535 f \n";
    for a in at { b += &format!("{a:010} 00000 n \n"); }
    (b + &format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n")).into_bytes()
}
/// With a double-click in Files, as a page is opened too.
#[test]
fn brave_shows_a_pdf() {
    if !ready() { return; }
    let data = save_disk("bravepdf", 4096 * 128);
    let pdf = String::from_utf8(small_pdf()).unwrap();
    let Some(mut d) = desk_with_apps("bravepdf", &data, &[("/home/a.pdf", &pdf)]) else { return };
    d.menu(FILES);
    shows(&mut d, "Files", &["a.pdf"], &draw::UI);
    let (x, y) = shown(&d.r.picture(), "a.pdf", &draw::UI).unwrap();
    d.r.click(x as u32 - 6, y as u32 + 10, 2);
    while !mostly(&mut d, [0x14, 0xA0, 0x3C]) { d.r.wait("the square in the PDF"); }
    keep_picture(&mut d, "brave-pdf");
    d.menu(0);
    d.off("turning off after the PDF");
    let _ = fs::remove_file(data);
}
/// What Brave keeps says that it is open. After AXIOM lost its power that is no longer so.
#[test]
fn brave_opens_after_a_hard_end() {
    let data = save_disk("bravehard", 4096 * 128);
    for start in ["first", "second"] {
        let Some(mut d) = desk_with_apps("bravehard", &data, &COLOURS) else { return };
        d.menu(BRAVE);
        while !d.r.windows().unwrap().iter().any(|w| w.contains(" program ")) { d.r.wait("Brave's window"); }
        d.r.pass(3000, "Brave drops what is typed while its address bar isn't ready, and never says when it is");
        keep_picture(&mut d, &format!("hard-{start}"));
        to_the_page(&mut d);
        if start == "first" { d.r.pass(6000, "AXIOM saves every few seconds, and says nothing when it has"); }
        let _ = d.c.kill();
        let _ = d.c.wait();
        if start == "first" {
            // The lock has to be there for the second start to mean anything. Looked for in a copy, or that look would be an ordinary start and end in between.
            let copy = temp("bravehard-copy.img");
            fs::copy(&data, &copy).unwrap();
            has(&inside_with("bravehard2", "busybox find /home -name 'Singleton*'\n", &[], Some(&copy)), &["SingletonLock"]);
            let _ = fs::remove_file(copy);
        }
    }
    let _ = fs::remove_file(data);
}
/// The way of a real link: the launcher's own library looks for a browser. There is no network here, so the page itself never comes.
#[test]
fn a_link_in_the_launcher_opens_in_brave() {
    let data = save_disk("launchlink", 4096 * 128);
    let Some(mut d) = desk_with_apps("launchlink", &data, &[]) else { return };
    if !fast() { return println!("SKIPPED: without KVM the launcher is too slow for a click"); }
    d.menu(LAUNCHER);
    while cards(&mut d) != [0, 1, 2, 3, 4, 5] { d.r.wait("the launcher's list of apps"); }
    // GitHub, in the line at the bottom.
    d.r.tap(1096, 732);
    // Its title says where it went. Opened without the address it would show something of its own.
    while !d.r.windows().unwrap().iter().any(|w| w.contains("\"github.com - Brave\"")) { d.r.wait("Brave with the address of the link"); }
    d.r.pass(4000, "the picture for a person should show what Brave makes of it");
    keep_picture(&mut d, "launcher-link");
    println!("{:?}", d.r.windows());
    d.menu(0);
    d.off("turning off with both open");
    let _ = fs::remove_file(data);
}
