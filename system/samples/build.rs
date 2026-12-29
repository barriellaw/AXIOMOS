//! These programs talk to Windows directly, without its C library.
fn main() {
    for (bin, sub) in [("hello-windows", "console"), ("clicker", "windows"), ("sockets", "console"), ("letters", "windows"), ("random", "console"), ("names", "console"), ("copies", "console"), ("memory", "console"), ("sounds", "console")] {
        for a in ["/nodefaultlib", "/entry:start", &format!("/subsystem:{sub}")] { println!("cargo:rustc-link-arg-bin={bin}={a}"); }
    }
    let to = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("sounds.res");
    std::fs::write(&to, resources()).unwrap();
    println!("cargo:rustc-link-arg-bin=sounds={}", to.display());
}
/// Two sounds inside `sounds.exe`, in the form a resource compiler writes: a quarter of a second each, one with a name and one with a number.
fn resources() -> Vec<u8> {
    let text = |t: &str| t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
    let number = |n: u16| [0xFFFF, n].iter().flat_map(|n: &u16| n.to_le_bytes()).collect::<Vec<u8>>();
    let tone = |hz: usize| {
        let data: Vec<u8> = (0..2000).map(|i| if i * hz * 2 / 8000 % 2 == 0 { 96 } else { 160 }).collect();
        let mut b = b"RIFF\xF4\x07\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1F\0\0\x40\x1F\0\0\x01\0\x08\0data\xD0\x07\0\0".to_vec();
        b.extend(data);
        b
    };
    let mut all = Vec::new();
    for (kind, name, data) in [(number(0), number(0), vec![]), (text("WAVE"), text("TUNE"), tone(400)), (text("WAVE"), number(7), tone(500))] {
        let mut head = [kind, name].concat();
        head.resize(head.len().next_multiple_of(4), 0);
        all.extend((data.len() as u32).to_le_bytes());
        all.extend((head.len() as u32 + 24).to_le_bytes());
        all.extend(head);
        all.extend([0u32, if data.is_empty() { 0 } else { 0x0409 << 16 }, 0, 0].iter().flat_map(|n| n.to_le_bytes()));
        all.extend(data);
        all.resize(all.len().next_multiple_of(4), 0);
    }
    all
}
