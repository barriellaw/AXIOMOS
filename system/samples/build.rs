//! These programs talk to Windows directly, without its C library.
fn main() {
    for (bin, sub) in [("hello-windows", "console"), ("clicker", "windows"), ("sockets", "console"), ("letters", "windows"), ("random", "console"), ("names", "console"), ("copies", "console"), ("memory", "console"), ("sounds", "console"), ("pad", "console"), ("sizes", "console"), ("times", "console")] {
        for a in ["/nodefaultlib", "/entry:start", &format!("/subsystem:{sub}")] { println!("cargo:rustc-link-arg-bin={bin}={a}"); }
    }
    let text = |t: &str| t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
    // Control and a letter in `pad.exe`, or Alt and a letter, once by what it types, as numbers from 5 on. The last has the mark for that.
    let keys = [[9u16, b'V' as u16, 5, 0], [9, b'R' as u16, 6, 0], [9, b'O' as u16, 7, 0], [9, b'S' as u16, 8, 0], [0x11, b'Q' as u16, 10, 0], [9, b'Z' as u16, 11, 0], [0x10, b'x' as u16, 12, 0], [0x89, b'E' as u16, 9, 0]].iter().flatten().flat_map(|n| n.to_le_bytes()).collect();
    for (bin, data) in [("sounds", vec![(text("WAVE"), text("TUNE"), tone(400)), (text("WAVE"), number(7), tone(500))]), ("pad", vec![(number(9), number(1), keys)])] {
        let to = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join(format!("{bin}.res"));
        std::fs::write(&to, resources(data)).unwrap();
        println!("cargo:rustc-link-arg-bin={bin}={}", to.display());
    }
}
fn number(n: u16) -> Vec<u8> { [0xFFFF, n].iter().flat_map(|n: &u16| n.to_le_bytes()).collect() }
/// A sound of a quarter of a second.
fn tone(hz: usize) -> Vec<u8> {
    let data: Vec<u8> = (0..2000).map(|i| if i * hz * 2 / 8000 % 2 == 0 { 96 } else { 160 }).collect();
    let mut b = b"RIFF\xF4\x07\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1F\0\0\x40\x1F\0\0\x01\0\x08\0data\xD0\x07\0\0".to_vec();
    b.extend(data);
    b
}
/// What goes inside a program, in the form a resource compiler writes: kind, name and contents of each.
fn resources(what: Vec<(Vec<u8>, Vec<u8>, Vec<u8>)>) -> Vec<u8> {
    let mut all = Vec::new();
    for (kind, name, data) in [(number(0), number(0), vec![])].into_iter().chain(what) {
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
