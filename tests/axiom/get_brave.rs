//! How a person gets Brave (46): the window at the first start, what it does, and what it leaves when that goes wrong. The server, its keys and its "Brave" are made here, and nothing comes from the Internet.
use super::*;
use common::{signer::Signer, tls};

pub(super) const LINE: u32 = TERMINAL + 1;
/// A server with its own archive. What it has can change while AXIOM runs.
struct Shop { signer: Signer, key: Vec<u8>, folder: tls::Folder, server: tls::Server }
impl Shop {
    fn new(name: &str) -> Option<Shop> {
        if !ready() || !tools() || !online() || !tls::openssl() { return None; }
        let signer = Signer::new(&format!("{name}-keys"))?;
        let (key, folder) = (signer.key("ours", "rsa2048"), tls::Folder::new(&format!("{name}-shop")));
        folder.make("root", tls::P256, None, tls::MAY_SIGN);
        folder.make("leaf", tls::P256, Some("root"), &tls::server("right.test"));
        fs::create_dir_all(folder.at("dists/stable/main/binary-amd64")).unwrap();
        fs::create_dir_all(folder.at("pool")).unwrap();
        let server = folder.serve("leaf", &[]);
        Some(Shop { signer, key, folder, server })
    }
    fn has(&self, at: &str, b: &[u8]) { fs::write(self.folder.at(at), [format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", b.len()).as_bytes(), b].concat()).unwrap(); }
    /// Puts these versions on offer. What the lists say of a package's size and sum is always right.
    fn sells(&self, versions: &[&str]) {
        let packages: Vec<String> = versions.iter().map(|v| {
            let b = package(v);
            self.has(&format!("pool/brave_{v}.deb"), &b);
            format!("Package: brave-browser\nArchitecture: amd64\nVersion: {v}\nInstalled-Size: 900\nFilename: pool/brave_{v}.deb\nSize: {}\nSHA256: {}\n", b.len(), hex(&sha256(&b)))
        }).collect();
        let list = gz(packages.join("\n").as_bytes());
        self.has("dists/stable/main/binary-amd64/Packages.gz", &list);
        self.has("dists/stable/InRelease", self.signer.sign("ours", &format!("Origin: A test\nSHA256:\n {} {} main/binary-amd64/Packages.gz\n", hex(&sha256(&list)), list.len()), &["--digest-algo", "SHA256"]).as_bytes());
    }
    /// What a disk has that offers Brave, and who stands in for Brave's server.
    fn disk(&self) -> Vec<(String, Vec<u8>)> {
        [("/axiom/get-brave", fs::read(axiom_host::GET_BRAVE).unwrap()), ("/axiom/brave.keys", self.key.clone()), ("/axiom/brave.address", format!("https://right.test:{}/\n", self.server.port).into_bytes()),
            ("/axiom/roots.pem", fs::read(self.folder.at("root.pem")).unwrap()), ("/axiom/b", format!("{NAMED}{{ echo look; {}; }} >> /home/left\necho through\n", LEFT.trim()).into_bytes())].map(|(n, b)| (n.to_string(), b)).into()
    }
    fn desk(&self, name: &str, data: Option<&Path>) -> Desk { self.desk_of(name, data, ROOMY) }
    fn desk_of(&self, name: &str, data: Option<&Path>, more: &[&str]) -> Desk { let mut d = desk_on(axiom_host::Net::Open, name, data, &lent(&self.disk()), more); d.appears(1); d }
}
/// What is there of Brave, and whether something is still fetching it.
const LEFT: &str = "busybox ls -1d /tmp/get-brave /apps /apps/brave/* /var/lib/axiom/get-brave 2> /dev/null; busybox pidof fetch\n";
pub(super) const ROOMY: &[&str] = &["-no-reboot", "-m", "2560"];
fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
/// Its program writes down who started it and shows a window, `Hello`.
fn package(version: &str) -> Vec<u8> {
    let begins = format!("#!/bin/busybox sh\necho {version} as $(busybox id -u) >> /home/heard\nexec /apps/brave/{version}/hello\n");
    let (hello, icon) = (fs::read(axiom_host::HELLO_X).unwrap(), png(24, 24, |_, _| 0xFFFF_8000));
    let at = "./opt/brave.com/brave";
    let data = tar_of(&[(b'5', "./opt/", 0o755, "", b""), (b'5', "./opt/brave.com/", 0o755, "", b""), (b'5', &format!("{at}/"), 0o755, "", b""), (b'0', &format!("{at}/brave"), 0o755, "", begins.as_bytes()), (b'0', &format!("{at}/hello"), 0o755, "", &hello), (b'0', &format!("{at}/product_logo_24.png"), 0o644, "", &icon)]);
    deb_of(&format!("Package: brave-browser\nVersion: {version}\nArchitecture: amd64\n"), &data, "")
}
/// A disk with room for the real one, which knows where the server is. It takes up only what is used.
fn large(name: &str) -> PathBuf { let data = save_disk(name, 2560 << 10); inside_with(&format!("{name}-hosts"), NAMED, &[], Some(&data)); data }
const NAMED: &str = "echo 10.0.2.2 right.test >> /etc/hosts\n";
/// Clicks on a button: they are in the last line of the window, and the words above may have the same in them.
pub(super) fn press(d: &mut Desk, button: &str) {
    let low = |d: &mut Desk| { let w: Vec<usize> = d.r.until_window("Get Brave").split(' ').filter_map(|n| n.parse().ok()).collect(); let mut p = d.r.picture(); p[..(w[2] + w[4] - 50) * 1280 * 3].fill(0); shown(&p, button, &draw::UI) };
    let (x, y) = loop { if let Some(at) = low(d) { break at; } d.r.wait(&format!("the button {button}")); };
    d.r.click(x as u32 + 8, y as u32 + 8, 1);
}
pub(super) fn says(d: &mut Desk, words: &[&str]) { shows(d, "Get Brave", words, &draw::UI); }
pub(super) fn there(d: &mut Desk, title: &str) -> bool { let t = format!("\"{title}"); d.r.windows().unwrap().iter().any(|w| w.contains(&t)) }
pub(super) fn goes(d: &mut Desk, title: &str) { while there(d, title) { d.r.wait(&format!("the window {title} to go")); } }
/// What `LEFT` finds on a save disk, and what else was written down there.
fn kept(name: &str, data: &Path) -> String { let t = inside_with(name, &format!("echo look\n{LEFT}echo heard\ncat /home/heard 2> /dev/null\necho left\ncat /home/left 2> /dev/null\necho over\n"), &[], Some(data)); t.split_once("look\n").unwrap().1.split_once("over\n").unwrap().0.into() }
/// Writes down what `LEFT` finds just now.
fn look(d: &mut Desk) {
    d.terminal("b u s y b o x spc s h spc slash a x i o m slash b");
    shows(d, "Terminal", &["through"], &draw::MONO);
    d.keys("alt+f4");
    goes(d, "Terminal");
}

/// At the first start, without being asked. Then it is an app like others, also after the next start, and a newer one is offered there.
#[test]
fn brave_is_fetched_at_the_first_start() {
    let Some(shop) = Shop::new("getbrave") else { return };
    shop.sells(&["1.9.9", "1.10.2", "1.10.1"]);
    let data = large("getbrave");
    let mut d = shop.desk("getbrave", Some(&data));
    says(&mut d, &["Brave is a web browser.", "https://brave.com/terms-of-use/", "Not now"]);
    keep_picture(&mut d, "get-brave-asks");
    press(&mut d, "Install");
    says(&mut d, &["Brave 1.10.2 is in the menu now."]);
    keep_picture(&mut d, "get-brave-ready");
    press(&mut d, "Open Brave");
    d.has_windows("Hello", 1);
    goes(&mut d, "Get Brave");
    d.keys("alt+f4");
    goes(&mut d, "Hello");
    // Its line in the menu is where that of `Get Brave` was.
    d.menu(LINE);
    d.has_windows("Hello", 1);
    d.menu(0);
    d.off("turning off with Brave installed");
    assert_eq!(kept("getbrave2", &data), "/apps\n/apps/brave/1.10.2\n/apps/brave/App\n/apps/brave/Icon\nheard\n1.10.2 as 1000\n1.10.2 as 1000\nleft\n");

    shop.sells(&["1.10.2", "1.11.0"]);
    let mut d = shop.desk("getbrave3", Some(&data));
    d.r.until_window("Programs");
    d.keys("alt+f4");
    goes(&mut d, "Programs");
    d.menu(LINE);
    d.has_windows("Hello", 1);
    d.r.until_window("Get Brave");
    says(&mut d, &["Brave Software has made a newer version", "Version 1.11.0."]);
    // Its files would go while it reads them.
    press(&mut d, "Update");
    says(&mut d, &["Brave is open. Close it first"]);
    keep_picture(&mut d, "get-brave-update");
    // That window lies under this one.
    d.keys("alt+tab");
    d.r.until_line(|w| w.contains(" front ") && w.contains("\"Hello"), "Brave in front");
    d.keys("alt+f4");
    goes(&mut d, "Hello");
    press(&mut d, "Update");
    says(&mut d, &["Brave 1.11.0 is in the menu now."]);
    press(&mut d, "Close");
    goes(&mut d, "Get Brave");
    d.menu(0);
    d.off("turning off after the update");
    assert_eq!(kept("getbrave4", &data), "/apps\n/apps/brave/1.11.0\n/apps/brave/App\n/apps/brave/Icon\nheard\n1.10.2 as 1000\n1.10.2 as 1000\n1.10.2 as 1000\nleft\n");
    let _ = fs::remove_file(data);
}
/// Whatever is wrong with what the server sends, and when the person changes their mind: nothing is installed, nothing is left, and trying again is enough.
#[test]
fn what_goes_wrong_with_brave_leaves_nothing() {
    let Some(shop) = Shop::new("nobrave") else { return };
    let data = large("nobrave");
    shop.sells(&["1.2.3"]);
    let (list, packages, pool) = ("dists/stable/InRelease", "dists/stable/main/binary-amd64/Packages.gz", "pool/brave_1.2.3.deb");
    let read = |at: &str| fs::read(shop.folder.at(at)).unwrap();
    let (theirs, good) = (shop.signer.key("theirs", "rsa2048"), [list, packages, pool].map(read));
    assert!(!theirs.is_empty());
    let mut d = shop.desk("nobrave", Some(&data));
    press(&mut d, "Install");
    says(&mut d, &["Brave 1.2.3 is in the menu now."]);
    press(&mut d, "Close");
    goes(&mut d, "Get Brave");
    d.terminal("r m spc minus r spc slash a p p s");
    d.r.until_waits();
    d.keys("alt+f4");
    goes(&mut d, "Terminal");
    d.menu(LINE);
    d.r.until_window("Get Brave");
    let mut button = "Install";
    let mut tries = 0;
    let mut fails = |d: &mut Desk, at: &str, b: Vec<u8>, why: &str| {
        fs::write(shop.folder.at(at), b).unwrap();
        press(d, button);
        says(d, &[why]);
        look(d);
        for (at, b) in [list, packages, pool].iter().zip(&good) { fs::write(shop.folder.at(at), b).unwrap(); }
        (button, tries) = ("Try again", tries + 1);
    };
    let changed = |at: &str| { let mut b = read(at); let n = b.len() - 9; b[n] ^= 1; b };
    let text = "Origin: A test\nSHA256:\n";
    shop.has("other", shop.signer.sign("theirs", text, &["--digest-algo", "SHA256"]).as_bytes());
    fails(&mut d, list, read("other"), "isn't signed by Brave.");
    shop.has("other", shop.signer.sign("ours", text, &["--digest-algo", "SHA256"]).as_bytes());
    fails(&mut d, list, read("other"), "AXIOM can't read the list");
    fails(&mut d, packages, changed(packages), "isn't the one that Brave signed.");
    fails(&mut d, pool, changed(pool), "What came isn't the package that Brave signed for.");
    fails(&mut d, pool, good[2][..good[2].len() / 2].to_vec(), "ended before everything was there.");
    shop.has("other", &vec![7; 3 << 20]);
    fails(&mut d, pool, read("other"), "Brave's server sent more than it said.");
    keep_picture(&mut d, "get-brave-wrong");

    // A server that stops in the middle: it reads from a pipe into which nobody writes the rest.
    let pipe = shop.folder.at(pool);
    fs::remove_file(&pipe).unwrap();
    assert!(Command::new("mkfifo").arg(&pipe).status().unwrap().success());
    let stalls = || { let mut f = fs::OpenOptions::new().write(true).open(&pipe).unwrap(); f.write_all(&good[2][..good[2].len() / 2]).unwrap(); f };
    press(&mut d, "Try again");
    let half = stalls();
    says(&mut d, &["Downloading Brave 1.2.3: "]);
    keep_picture(&mut d, "get-brave-downloads");
    press(&mut d, "Cancel");
    says(&mut d, &["Brave is a web browser."]);
    drop(half);
    look(&mut d);
    press(&mut d, "Install");
    let half = stalls();
    says(&mut d, &["Downloading Brave 1.2.3: "]);
    d.keys("alt+f4");
    goes(&mut d, "Get Brave");
    drop(half);
    look(&mut d);
    // And with AXIOM turned off.
    d.menu(LINE);
    d.r.until_window("Get Brave");
    press(&mut d, "Install");
    let half = stalls();
    says(&mut d, &["Downloading Brave 1.2.3: "]);
    d.menu(0);
    d.off("turning off in the middle of a download");
    drop(half);
    assert_eq!(kept("nobrave2", &data), format!("heard\nleft\n{}", "look\n".repeat(tries + 2)));
    let _ = fs::remove_file(data);
}
/// `Not now` is meant: the window doesn't come back by itself. The menu still has it, and whoever clicks on a link is told. A version that was being put in place when AXIOM went off is taken away, and nothing else is.
#[test]
fn not_now_is_remembered() {
    let Some(shop) = Shop::new("notnow") else { return };
    shop.sells(&["1.2.3"]);
    let data = large("notnow");
    inside_with("notnow1", "mkdir /apps\nmkdir /apps/brave\nmkdir /apps/brave/9.9.9\nmkdir /apps/brave/mine\necho x > /apps/brave/9.9.9/brave\n", &[], Some(&data));
    let mut d = shop.desk("notnow2", Some(&data));
    press(&mut d, "Not now");
    goes(&mut d, "Get Brave");
    d.menu(0);
    d.off("turning off after Not now");
    assert_eq!(kept("notnow3", &data), "/apps\n/apps/brave/mine\n/var/lib/axiom/get-brave\nheard\nleft\n");
    let mut d = shop.desk("notnow4", Some(&data));
    d.terminal("x d g minus o p e n spc h t t p s shift+semicolon slash slash a dot b");
    shows(&mut d, "Terminal", &["Nothing here opens web pages yet. Get Brave in the menu"], &draw::MONO);
    d.keys("alt+f4");
    goes(&mut d, "Terminal");
    assert!(!there(&mut d, "Get Brave"), "the window came back");
    d.menu(LINE);
    press(&mut d, "Install");
    says(&mut d, &["Brave 1.2.3 is in the menu now."]);
    d.menu(0);
    d.off("turning off with Brave installed");
    assert_eq!(kept("notnow5", &data), "/apps\n/apps/brave/1.2.3\n/apps/brave/App\n/apps/brave/Icon\n/apps/brave/mine\n/var/lib/axiom/get-brave\nheard\nleft\n");
    // What is left of an update goes. An `App` that says one version and starts another counts as little as nonsense: then nobody knows which version is wanted, and all stay.
    for (n, change, left) in [(6, "", ""), (7, "busybox sed -i 's/^version .*/version 9.9.9/' /apps/brave/App\n", "/apps/brave/8.8.8\n"), (8, "echo nonsense > /apps/brave/App\n", "/apps/brave/8.8.8\n")] {
        inside_with(&format!("notnow{n}"), &format!("{change}busybox mkdir -p /apps/brave/8.8.8\n"), &[], Some(&data));
        let mut d = shop.desk(&format!("notnow{n}b"), Some(&data));
        d.r.pass(3000, "nothing tells that it has looked and has nothing to ask");
        d.menu(0);
        d.off("turning off after a look at the folder");
        assert_eq!(kept(&format!("notnow{n}c"), &data), format!("/apps\n/apps/brave/1.2.3\n{left}/apps/brave/App\n/apps/brave/Icon\n/apps/brave/mine\n/var/lib/axiom/get-brave\nheard\nleft\n"));
    }
    let _ = fs::remove_file(data);
}
/// Where Brave has no room, or wouldn't stay, nobody is asked at the start. Whoever asks from the menu reads why, before anything is fetched.
#[test]
fn brave_isnt_offered_where_it_has_no_room() {
    let Some(shop) = Shop::new("noroom") else { return };
    shop.sells(&["1.2.3"]);
    let small = save_disk("noroom", 256 << 10);
    let data = large("noroom2");
    let asked = |d: &mut Desk| { d.r.pass(1500, "a window that comes by itself would be there by now"); assert!(!there(d, "Get Brave"), "it came by itself"); d.menu(LINE); d.r.until_window("Get Brave"); };
    for (name, data, more, why) in [("noroom3", &small, ROOMY, "MB on the save disk, and there is room for"), ("noroom4", &data, &["-no-reboot"][..], "MB of free memory while it is installed")] {
        let mut d = shop.desk_of(name, Some(data), more);
        asked(&mut d);
        says(&mut d, &[why]);
        keep_picture(&mut d, name);
        press(&mut d, "Close");
        goes(&mut d, "Get Brave");
        d.menu(0);
        d.off("turning off without room for Brave");
        assert_eq!(kept(&format!("{name}-kept"), data), "heard\nleft\n");
    }
    let mut d = shop.desk("noroom5", None);
    look(&mut d);
    asked(&mut d);
    says(&mut d, &["This AXIOM has no save disk, so Brave will be gone"]);
    press(&mut d, "Install");
    says(&mut d, &["Brave 1.2.3 is in the menu now.", "This AXIOM has no save disk, so Brave will be gone"]);
    press(&mut d, "Open Brave");
    d.has_windows("Hello", 1);
    d.menu(0);
    d.off("turning off without a save disk");
    // A safe start leaves out whatever could be in the way.
    let mut d = desk_on(axiom_host::Net::Open, "noroom6", Some(&data), &lent(&shop.disk()), ROOMY);
    d.hold_shift();
    d.appears(1);
    asked(&mut d);
    d.menu(0);
    d.off("turning off after a safe start");
    for f in [small, data] { let _ = fs::remove_file(f); }
}
/// A disk with Brave, started by somebody with too little memory for it, here to a smaller scale: AXIOM says so, changes nothing on that disk, and with enough memory all of it is there again.
#[test]
fn too_little_memory_loses_nothing() {
    if !ready() || !tools() { return; }
    let data = save_disk("toolittle", 704 << 10);
    const SUMS: &str = "busybox sha256sum /apps/brave/1/* /home/mine\n";
    let fill = (0..6).map(|n| format!("busybox dd if=/dev/urandom of=/apps/brave/1/{n} bs=1M count=50 2> /dev/null\n")).collect::<String>();
    let sums = |t: &str| t.lines().filter(|l| l.contains("  /")).map(|l| l.trim().to_string()).collect::<Vec<_>>();
    let all = sums(&inside_with("toolittle1", &format!("mkdir /apps\nmkdir /apps/brave\nmkdir /apps/brave/1\n{fill}echo mine > /home/mine\n{SUMS}"), &[], Some(&data)));
    assert_eq!(all.len(), 7);
    let before = sha256(&fs::read(&data).unwrap());
    // The last of the two sizes that is given counts.
    let mut d = desk_on(axiom_host::Net::None, "toolittle2", Some(&data), &[], &["-no-reboot", "-fw_cfg", "name=opt/axiom/anymemory,string=1", "-m", "256"]);
    d.appears(1);
    d.r.until_window("Some files weren't brought back");
    keep_picture(&mut d, "too-little");
    d.menu(0);
    let said = d.off("turning off with too little memory");
    assert!(before == sha256(&fs::read(&data).unwrap()), "the disk was changed\n{said}");
    assert_eq!(sums(&inside_with("toolittle3", SUMS, &[], Some(&data))), all);
    let _ = fs::remove_file(data);
}
/// Whether Brave has a window.
pub(super) fn window(d: &mut Desk) -> bool { d.r.windows().unwrap().iter().any(|w| w.contains(" program ") && !w.contains("\"Get Brave")) }
/// Waits until the real one is there, which takes longer than `says` waits.
pub(super) fn installed(d: &mut Desk) {
    loop { let p = d.r.picture(); if shown(&p, "is in the menu now.", &draw::UI).is_some() { return; } assert!(shown(&p, "Try again", &draw::UI).is_none(), "it failed"); d.r.wait("Brave to be installed"); }
}
/// The real one, from its makers: on a disk as `cargo run` makes it, or on a saved disc, started with the very commands that stand beside it. Installing, a page from the Internet, GTK's box to save it, what Brave says of its sandbox; and after another start it is still there.
#[test]
#[ignore = "by hand: fetches 160 MB from the Internet; AXIOM_PICTURES=folder, and AXIOM_FULL=README.md of builds/ for a disc started as it says there"]
fn the_real_brave() {
    if !ready() { return; }
    let (data, own) = (temp("realbrave.data"), temp("realbrave.img"));
    let _ = fs::remove_file(&data);
    let saved = std::env::var_os("AXIOM_FULL").map(PathBuf::from);
    let mut way: Vec<String> = vec![];
    if let Some(saved) = &saved {
        let text = fs::read_to_string(saved).unwrap();
        let line = |begins: &str| text.lines().find_map(|l| l.strip_prefix("    ").filter(|l| l.starts_with(begins))).unwrap_or_else(|| panic!("no {begins} in\n{text}")).replace("axiom-files.img", data.to_str().unwrap());
        for l in [line("install "), line("truncate ")] { assert!(Command::new("sh").arg("-c").arg(&l).current_dir(saved.parent().unwrap().join("latest")).status().unwrap().success(), "{l}"); }
        way = line("qemu-system-x86_64 ").split(' ').skip(1).map(String::from).collect();
    } else {
        axiom_host::new_save(&data, 2560 << 20).unwrap();
        axiom_host::make_disk_with(&own, &[], Default::default(), axiom_host::browser(false).unwrap()).unwrap();
    }
    let start = |name: &str| {
        let c = match &saved { Some(s) => { let mut c = Command::new("qemu-system-x86_64"); c.args(&way).current_dir(s.parent().unwrap().join("latest")); c } None => axiom_host::computer_on(axiom_host::Net::Open, &own, Some(&data)).unwrap() };
        let mut d = desk_of(c, Some("yes"), name, if saved.is_some() { &["-no-reboot"] } else { ROOMY });
        d.r.end = Instant::now() + Duration::from_secs(240);
        d.appears(1);
        d
    };
    // Brave asks the page before it obeys Ctrl+L, and until a busy page has answered, the page gets what is typed. So it is typed again when nothing came of it.
    let goes_to = |d: &mut Desk, keys: &str, title: &str| for n in 0.. {
        assert!(n < 4, "Brave never showed {title}: {:?}", d.r.windows());
        d.keys("ctrl+l");
        d.r.pass(1000, "Brave never says when its address bar is ready");
        d.keys(keys);
        let typed = Instant::now();
        while !there(d, title) && typed.elapsed() < Duration::from_secs(10) { d.r.wait(title); }
        if there(d, title) { d.r.pass(2000, "the page is drawn"); return; }
    };
    let (mut d, begun) = (start("realbrave1"), Instant::now());
    says(&mut d, &["Brave is a web browser."]);
    press(&mut d, "Install");
    installed(&mut d);
    println!("installed after {:?}", begun.elapsed());
    keep_picture(&mut d, "real-ready");
    press(&mut d, "Open Brave");
    while !window(&mut d) { d.r.wait("Brave's window"); }
    d.r.pass(6000, "Brave drops what is typed while its address bar isn't ready, and never says when it is");
    keep_picture(&mut d, "real-first");
    goes_to(&mut d, "e x a m p l e dot c o m ret", "Example Domain");
    keep_picture(&mut d, "real-page");
    d.keys("ctrl+s");
    d.r.pass(4000, "the box to save a page opens");
    keep_picture(&mut d, "real-save");
    d.keys("ret");
    d.r.pass(3000, "the page is saved");
    goes_to(&mut d, "b r a v e shift+semicolon slash slash s a n d b o x ret", "Sandbox Status");
    keep_picture(&mut d, "real-sandbox");
    d.keys("alt+f4");
    while window(&mut d) { d.r.wait("Brave's window to go"); }
    d.menu(0);
    d.off("turning off with Brave installed");
    let t = inside_with("realbrave2", "busybox df -m /home\nbusybox du -sm /apps/brave\nbusybox find /home/Downloads\ncat /apps/brave/App\nbusybox ls -1 /apps/brave /tmp\n", &[], Some(&data));
    println!("{t}");
    let mut d = start("realbrave3");
    d.r.pass(8000, "a newer one would be asked for and offered by now");
    assert!(!there(&mut d, "Get Brave"), "it is offered again");
    d.menu(LINE);
    while !window(&mut d) { d.r.wait("Brave's window after another start"); }
    d.r.pass(5000, "Brave draws its first page");
    keep_picture(&mut d, "real-again");
    d.menu(0);
    d.off("turning off with Brave open");
    for f in [data, own] { let _ = fs::remove_file(f); }
}
