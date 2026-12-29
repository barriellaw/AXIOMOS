//! Runs 16-bit DOS programs: the processor is modelled in `cpu`, and the DOS and BIOS
//! services programs call are provided here on top of AXIOM's files, console and windows.
mod cpu;
mod speaker;
use cpu::*;
use std::{collections::VecDeque, fs::{self, File, OpenOptions}, io::{Read, Seek, SeekFrom, Write}, time::{Duration, Instant}};
use userland::*;

const PSP: u16 = 0x0800;
const TOP: u16 = 0xA000; // first paragraph above ordinary memory
/// The characters of the original PC above 127.
const HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■ ";
const SCAN: &[u8] = b"\0\x1b1234567890-=\x08\tqwertyuiop[]\r\0asdfghjkl;'`\0\\zxcvbnm,./\0*\0 ";

struct Pc {
    c: Cpu, files: Vec<Option<File>>, dta: (u16, u16), blocks: Vec<(u16, u16)>, search: Vec<Vec<(String, u64, bool)>>,
    keys: VecDeque<u16>, /** The first bytes of a letter whose rest is still to come. */ part: Vec<u8>, raw: VecDeque<u8>, key_port: u8, mode: u8, old: Option<Termios>, high: Vec<char>,
    shadow: Vec<u8>, screen_used: bool, cursor: (u8, u8), start: Instant, ticks: u64, next_draw: Instant,
    pal: [u32; 256], pal_at: usize, window: u64, retrace: bool, exit: Option<u8>, last: u8, pit: u16, line: VecDeque<u8>, waited: u32, speaker: speaker::Speaker,
}
fn unix(p: &str) -> String {
    let p = p.trim().replace('\\', "/");
    let p = p.strip_prefix("C:").or(p.strip_prefix("c:")).unwrap_or(&p).to_string();
    if fs::symlink_metadata(&p).is_ok() { return p; }
    // DOS names ignore capitals.
    let mut at = if p.starts_with('/') { "/".to_string() } else { ".".into() };
    let parts: Vec<&str> = p.split('/').filter(|x| !x.is_empty()).collect();
    for (i, x) in parts.iter().enumerate() {
        let hit = fs::read_dir(&at).ok().and_then(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).find(|n| n.eq_ignore_ascii_case(x)));
        if hit.is_none() && i + 1 < parts.len() { return p; }
        at = format!("{}/{}", at.trim_end_matches('/'), hit.unwrap_or(x.to_string()));
    }
    at
}

impl Pc {
    fn text(&self, s: u16, o: u16) -> String { let mut v = String::new(); let mut o = o; loop { let b = self.c.rb(s, o); if b == 0 || v.len() > 127 { return v; } v.push(b as char); o = o.wrapping_add(1); } }
    fn fail(&mut self, e: u16) { self.c.r[AX] = e; self.c.set(CF, true); }
    fn out(&mut self, b: &[u8]) {
        // Once a program draws on the screen directly, its printing goes there too.
        if self.screen_used || self.mode == 0x13 { for c in b { self.teletype(*c); } return; }
        let s: String = b.iter().filter(|c| **c != b'\r').map(|c| match c { 0..=126 => *c as char, 127 => ' ', _ => self.high[*c as usize - 128] }).collect();
        for c in b { match c { b'\n' => self.cursor.1 = (self.cursor.1 + 1).min(24), b'\r' => self.cursor.0 = 0, 8 => self.cursor.0 = self.cursor.0.saturating_sub(1), 7 => {} _ => self.cursor.0 = (self.cursor.0 + 1) % 80 } }
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(s.as_bytes());
        let _ = o.flush();
    }
    fn teletype(&mut self, b: u8) {
        let (mut x, mut y) = self.cursor;
        match b { 13 => x = 0, 10 => y += 1, 8 => x = x.saturating_sub(1), 7 => {} _ => { let a = (y as usize * 80 + x as usize) * 2; self.c.mem[0xB8000 + a] = b; if self.c.mem[0xB8001 + a] == 0 { self.c.mem[0xB8001 + a] = 7; } x += 1; if x == 80 { x = 0; y += 1; } } }
        if y > 24 { self.scroll(1, 7, (0, 0), (79, 24), true); y = 24; }
        self.cursor = (x, y);
    }
    fn scroll(&mut self, n: u8, attr: u8, a: (u8, u8), b: (u8, u8), up: bool) {
        let (x0, x1, y0, y1) = (a.0.min(79) as usize, b.0.min(79) as usize, a.1.min(24) as i32, b.1.min(24) as i32);
        let n = if n == 0 { 25 } else { n as i32 };
        let rows: Vec<i32> = if up { (y0..=y1).collect() } else { (y0..=y1).rev().collect() };
        for y in rows { let from = if up { y + n } else { y - n }; for x in x0..=x1 { let to = 0xB8000 + (y as usize * 80 + x) * 2; let v = if from >= y0 && from <= y1 { let f = 0xB8000 + (from as usize * 80 + x) * 2; [self.c.mem[f], self.c.mem[f + 1]] } else { [32, attr] }; self.c.mem[to..to + 2].copy_from_slice(&v); } }
    }
    fn use_screen(&mut self) { if !self.screen_used && self.mode != 0x13 { self.screen_used = true; let mut o = std::io::stdout(); let _ = o.write_all(b"\x1b[?1049h\x1b[2J"); let _ = o.flush(); self.shadow.clear(); } }
    fn colour(i: u8) -> u32 { [0x0A0A12, 0x2A4FC9, 0x2FA35B, 0x2BA7AE, 0xC2404F, 0xA447B5, 0xB5762E, 0xC3C9D6, 0x5B6275, 0x6C93FF, 0x72E59A, 0x6CE9F0, 0xFF7B88, 0xF08BFF, 0xFFE27A, 0xFFFFFF][i as usize & 15] }
    /// Shows what changed in the PC's text screen, or the whole picture in graphics mode.
    fn draw(&mut self) {
        if self.mode == 0x13 {
            if self.window == 0 { return; }
            let mut px = vec![0u32; 640 * 400];
            for y in 0..400 { for x in 0..640 { px[y * 640 + x] = self.pal[self.c.mem[0xA0000 + y / 2 * 320 + x / 2] as usize]; } }
            syscall(WIN_PAINT, [self.window, px.as_ptr() as u64, 0, 0, 0, 0]);
            return;
        }
        let now = self.c.mem[0xB8000..0xB8000 + 4000].to_vec();
        if !self.screen_used { if now != self.shadow { self.use_screen(); } else { return; } }
        let mut s = String::from("\x1b[?25l");
        let mut last = 0xFFFF;
        for y in 0..25 { for x in 0..80 {
            let i = (y * 80 + x) * 2;
            if self.shadow.get(i..i + 2) == Some(&now[i..i + 2]) { continue; }
            s += &format!("\x1b[{};{}H", y + 1, x + 1);
            let a = now[i + 1];
            if a as u16 != last { let (f, b) = (Self::colour(a), Self::colour(a >> 4 & 7)); s += &format!("\x1b[38;2;{};{};{};48;2;{};{};{}m", f >> 16, f >> 8 & 255, f & 255, b >> 16, b >> 8 & 255, b & 255); last = a as u16; }
            s.push(match now[i] { 0 => ' ', 16 => '►', 7 => '•', 1..=31 => '·', c @ 32..=126 => c as char, 127 => ' ', c => self.high[c as usize - 128] });
        } }
        s += &format!("\x1b[0m\x1b[{};{}H\x1b[?25h", self.cursor.1 + 1, self.cursor.0 + 1);
        self.shadow = now;
        let mut o = std::io::stdout();
        let _ = o.write_all(s.as_bytes());
        let _ = o.flush();
    }
    fn set_mode(&mut self, m: u8) {
        self.mode = m & 0x7F;
        self.cursor = (0, 0);
        if self.mode == 0x13 {
            self.c.mem[0xA0000..0xB0000].fill(0);
            if self.window == 0 { let t = cstr("DOS program"); let r = syscall(WIN_CREATE, [t.as_ptr() as u64, 640, 400, 0, 0, 0]); if r > 0 { self.window = r as u64; } else { self.finish(); eprintln!("This DOS program draws pictures, which needs the AXIOM desktop."); std::process::exit(1); } }
        } else {
            if self.window != 0 { syscall(WIN_CLOSE, [self.window, 0, 0, 0, 0, 0]); self.window = 0; }
            for i in 0..2000 { self.c.mem[0xB8000 + i * 2] = 32; self.c.mem[0xB8001 + i * 2] = 7; }
            self.use_screen();
        }
    }
    fn finish(&mut self) {
        self.speaker.end();
        if self.mode != 0x13 { self.draw(); }
        // Leave what the program had on its screen in the terminal, as DOS would.
        if self.screen_used {
            let mut s = String::from("\x1b[0m\x1b[?25h\x1b[?1049l");
            let rows: Vec<String> = self.shadow.chunks(160).map(|r| r.chunks(2).map(|c| match c[0] { 32..=126 => c[0] as char, 128.. => self.high[c[0] as usize - 128], _ => ' ' }).collect::<String>().trim_end().to_string()).collect();
            let n = rows.iter().rposition(|r| !r.is_empty()).map_or(0, |i| i + 1);
            for r in &rows[..n] { s += r; s += "\n"; }
            let _ = std::io::stdout().write_all(s.as_bytes());
        }
        let _ = std::io::stdout().flush();
        if let Some(o) = &self.old { set_console(o); }
    }
    fn add_key(&mut self, scan: u8, ch: u8) { self.keys.push_back((scan as u16) << 8 | ch as u16); self.press(scan); self.press(scan | 0x80); }
    fn press(&mut self, scan: u8) { if self.raw.len() < 64 { self.raw.push_back(scan); } }
    /// A character as the PC has it. `None`: it hasn't, so nothing was typed.
    fn byte(&self, c: char) -> Option<u8> { match c { '\x7f' => Some(8), '\0'..='\x7e' => Some(c as u8), _ => self.high.iter().position(|h| *h == c).map(|i| i as u8 + 128) } }
    /// Collects keys from the window or the console.
    fn poll(&mut self) {
        if self.window != 0 {
            let mut e = [0u32; 6];
            while syscall(WIN_EVENT, [e.as_mut_ptr() as u64, 0, 0, 0, 0, 0]) == 1 {
                match e[1] { 1 => { let s = e[2] as u8 & 0x7F; // Nothing on the third level is no key: a program would take it for Alt and a letter.
                    let c = if e[3] == 0 && e[4] & 8 != 0 && matches!(e[2], 0..=0x35 | 0x56) { None } else { char::from_u32(e[3]).and_then(|c| self.byte(c)) };
                    if !matches!(s, 0x1D | 0x2A | 0x36 | 0x38 | 0x3A) && let Some(c) = c { self.keys.push_back((s as u16) << 8 | c as u16); } self.press(s); } 6 => self.press(e[2] as u8 | 0x80), 5 => self.exit = Some(0), _ => {} }
            }
            return;
        }
        let mut n = 0u32;
        if syscall(16, [0, 0x541B, &mut n as *mut _ as u64, 0, 0, 0]) != 0 || n == 0 { return; }
        // A letter may come in two parts.
        let mut b = std::mem::take(&mut self.part);
        let had = b.len();
        b.resize(had + n as usize, 0);
        let Ok(k) = std::io::stdin().read(&mut b[had..]) else { return };
        let k = had + k;
        let mut i = 0;
        while i < k {
            if b[i] == 27 && i + 2 < k && (b[i + 1] == b'[' || b[i + 1] == b'O') {
                let s = match b[i + 2] { b'A' => 0x48, b'B' => 0x50, b'C' => 0x4D, b'D' => 0x4B, b'H' => 0x47, b'F' => 0x4F, b'5' => 0x49, b'6' => 0x51, b'3' => 0x53, b'2' => 0x52, c @ b'P'..=b'S' => 0x3B + c - b'P', _ => 0 };
                if s != 0 { self.add_key(s, 0); }
                i += if (b'2'..=b'6').contains(&b[i + 2]) { 4 } else { 3 };
                continue;
            }
            // Only what is typed is text. A file or another program hands on its bytes, in whatever code page they are.
            if b[i] >= 0x80 && self.old.is_some() {
                let (len, there) = (match b[i] { 0xC2..0xE0 => 2, 0xE0..0xF0 => 3, 0xF0.. => 4, _ => 1 }, &b[i..k]);
                if there.len() < len && std::str::from_utf8(there).is_err_and(|e| e.error_len().is_none()) { self.part = there.to_vec(); return; }
                let c = std::str::from_utf8(&there[..len.min(there.len())]).ok().and_then(|t| t.chars().next());
                i += if c.is_some() { len } else { 1 };
                if let Some(c) = c.and_then(|c| self.byte(c)) { self.add_key(0, c); }
                continue;
            }
            let c = match b[i] { 0x7F => 8, 10 => 13, c => c };
            if c == 3 && !self.screen_used { self.exit = Some(0); }
            let s = SCAN.iter().position(|x| *x == c.to_ascii_lowercase() && c != 0).or_else(|| b"!@#$%^&*()_+".iter().position(|x| *x == c).map(|p| p + 2)).unwrap_or(0);
            self.add_key(s as u8, c);
            i += 1;
        }
    }
    fn key(&mut self) -> u16 {
        loop {
            self.poll();
            self.clock();
            if let Some(k) = self.keys.pop_front() { return k; }
            if self.exit.is_some() { return 0; }
            // Input from a file or pipe rather than a keyboard.
            if self.old.is_none() && self.window == 0 { let mut b = [0u8]; return match std::io::stdin().read(&mut b) { Ok(1) => if b[0] == 10 { 13 } else { b[0] as u16 }, _ => { self.exit = Some(0); 26 } }; }
            self.draw();
            std::thread::sleep(Duration::from_millis(8));
        }
    }
    fn clock(&mut self) {
        // The PC's clock ticks 18.2 times a second.
        self.ticks = self.start.elapsed().as_nanos() as u64 * 182 / 10_000_000_000;
        let (s, ms) = local();
        let day = (s.rem_euclid(86400) * 1000 + ms as i64) * 182 / 10_000;
        self.c.mem[0x46C..0x470].copy_from_slice(&(day as u32).to_le_bytes());
        if Instant::now() >= self.next_draw { self.next_draw = Instant::now() + Duration::from_millis(30); self.draw(); }
    }
    fn read_line(&mut self) {
        let mut l: Vec<u8> = Vec::new();
        loop {
            let k = self.key() as u8;
            if self.exit.is_some() && k == 0 || k == 26 { break; }
            match k { 13 => { self.out(b"\r\n"); l.extend(b"\r\n"); break; } 8 => if l.pop().is_some() { self.out(b"\x08 \x08"); }, 32.. => { l.push(k); self.out(&[k]); } _ => {} }
        }
        self.line.extend(l);
    }
    fn hooked(&self, n: u8) -> bool { self.c.rw(0, n as u16 * 4 + 2) != 0xF000 }
    fn interrupt(&mut self, n: u8) { if self.hooked(n) { self.c.enter(n); } else { self.service(n); } }

    fn service(&mut self, n: u8) {
        let ah = self.c.get8(4);
        let al = self.c.get8(0);
        match n {
            0 => { self.out(b"\r\nThe DOS program divided by zero and was closed.\r\n"); self.exit = Some(1); }
            8 => if self.hooked(0x1C) { self.c.enter(0x1C); },
            9 => {}
            0x10 => self.video(ah, al),
            0x11 => self.c.r[AX] = 0x21, 0x12 => self.c.r[AX] = 640,
            0x15 => { self.c.set8(4, 0x86); self.c.set(CF, true); if ah == 0x86 { std::thread::sleep(Duration::from_micros((self.c.r[CX] as u64) << 16 | self.c.r[DX] as u64)); self.c.set(CF, false); } if ah == 0x88 { self.c.r[AX] = 0; self.c.set(CF, false); } }
            0x16 => match ah {
                0 | 0x10 => self.c.r[AX] = self.key(),
                1 | 0x11 => { self.poll(); match self.keys.front() { Some(k) => { self.c.r[AX] = *k; self.c.set(ZF, false); } None => { self.c.set(ZF, true); self.wait_a_little(); } } }
                2 | 0x12 => self.c.set8(0, 0),
                _ => {}
            },
            0x1A => match ah {
                0 => { self.clock(); let t = self.c.rw(0x40, 0x6C); self.c.r[DX] = t; self.c.r[CX] = self.c.rw(0x40, 0x6E); self.c.set8(0, 0); self.wait_a_little(); }
                2 | 4 => { let t = now(); let b = |v: u32| (v / 10 << 4 | v % 10) as u16; if ah == 2 { self.c.r[CX] = b(t[3]) << 8 | b(t[4]); self.c.r[DX] = b(t[5]) << 8; } else { self.c.r[CX] = b(t[0] / 100) << 8 | b(t[0] % 100); self.c.r[DX] = b(t[1]) << 8 | b(t[2]); } self.c.set(CF, false); }
                _ => {}
            },
            0x20 => self.exit = Some(0),
            0x27 => self.exit = Some(0),
            0x21 => self.dos(ah, al),
            0x28 => self.wait_a_little(),
            0x2F => {}
            0x33 => if self.c.r[AX] == 0 { self.c.r[AX] = 0; }, // no mouse
            _ => {}
        }
    }
    /// Programs that only wait shouldn't keep the real processor busy.
    fn wait_a_little(&mut self) { self.waited += 1; if self.waited > 200 { self.clock(); std::thread::sleep(Duration::from_millis(1)); } }
    fn video(&mut self, ah: u8, al: u8) {
        let (dl, dh, bl) = (self.c.get8(2), self.c.get8(6), self.c.get8(3));
        match ah {
            0 => if matches!(al & 0x7F, 0..=3 | 7 | 0x13) { self.set_mode(al) } else { self.finish(); eprintln!("This DOS program needs a picture mode (number {:#x}) that AXIOM doesn't have yet.", al & 0x7F); std::process::exit(1) },
            2 => { self.cursor = (dl.min(79), dh.min(24)); if self.mode != 0x13 { self.use_screen(); } }
            3 => { self.c.r[DX] = (self.cursor.1 as u16) << 8 | self.cursor.0 as u16; self.c.r[CX] = 0x0607; }
            6 | 7 => { self.use_screen(); let (cl, ch, bh) = (self.c.get8(1), self.c.get8(5), self.c.get8(7)); self.scroll(al, bh, (cl, ch), (dl, dh), ah == 6); }
            8 => { let a = 0xB8000 + (self.cursor.1 as usize * 80 + self.cursor.0 as usize) * 2; self.c.r[AX] = (self.c.mem[a + 1] as u16) << 8 | self.c.mem[a] as u16; }
            9 | 10 => { self.use_screen(); let a = 0xB8000 + (self.cursor.1 as usize * 80 + self.cursor.0 as usize) * 2; for i in 0..self.c.r[CX] as usize { if a + i * 2 + 1 < 0xB8000 + 4000 { self.c.mem[a + i * 2] = al; if ah == 9 { self.c.mem[a + i * 2 + 1] = bl; } } } }
            0xC if self.mode == 0x13 => { let a = self.c.r[DX] as usize * 320 + self.c.r[CX] as usize; if a < 64000 { self.c.mem[0xA0000 + a] = al; } }
            0xD if self.mode == 0x13 => { let a = self.c.r[DX] as usize * 320 + self.c.r[CX] as usize; let v = if a < 64000 { self.c.mem[0xA0000 + a] } else { 0 }; self.c.set8(0, v); }
            0xE => self.out(&[al]),
            0xF => { self.c.r[AX] = 80 << 8 | self.mode as u16; self.c.set8(7, 0); }
            0x10 if al == 0x10 => { let i = self.c.r[BX] as usize & 255; let (r, g, b) = (dh as u32, self.c.get8(5) as u32, self.c.get8(1) as u32); self.pal[i] = (r << 2 | r >> 4) << 16 | (g << 2 | g >> 4) << 8 | b << 2 | b >> 4; }
            0x10 if al == 0x12 => { let (s, mut o) = (self.c.s[ES], self.c.r[DX]); for i in 0..self.c.r[CX] as usize { let mut v = 0; for _ in 0..3 { let k = self.c.rb(s, o) as u32 & 63; o = o.wrapping_add(1); v = v << 8 | k << 2 | k >> 4; } self.pal[(self.c.r[BX] as usize + i) & 255] = v; } }
            0x13 => { let (s, o) = (self.c.s[ES], self.c.r[BP]); self.cursor = (dl, dh); let step = if al & 2 != 0 { 2 } else { 1 }; for i in 0..self.c.r[CX] { let ch = self.c.rb(s, o.wrapping_add(i * step)); self.use_screen(); let a = 0xB8001 + (self.cursor.1 as usize * 80 + self.cursor.0 as usize) * 2; if a < 0xB8000 + 4000 { self.c.mem[a] = if step == 2 { self.c.rb(s, o.wrapping_add(i * 2 + 1)) } else { bl }; } self.teletype(ch); } }
            0x1A if al == 0 => { self.c.set8(0, 0x1A); self.c.r[BX] = 8; }
            _ => {}
        }
    }
    fn dos(&mut self, ah: u8, al: u8) {
        let (ds, dx, bx, cx) = (self.c.s[DS], self.c.r[DX], self.c.r[BX], self.c.r[CX]);
        if !matches!(ah, 1..=0xE | 0x19 | 0x1A | 0x25 | 0x2A..=0x35 | 0x4C | 0x62) { self.c.set(CF, false); }
        match ah {
            0 => self.exit = Some(0),
            1 => { let k = self.char_in(); self.out(&[k]); self.c.set8(0, k); }
            2 => { self.out(&[dx as u8]); self.c.set8(0, dx as u8); }
            6 if dx as u8 != 0xFF => self.out(&[dx as u8]),
            6 => { self.poll(); match self.keys.pop_front() { Some(k) => { if k as u8 == 0 { self.line.push_front((k >> 8) as u8); } self.c.set8(0, k as u8); self.c.set(ZF, false); } None => { self.c.set8(0, 0); self.c.set(ZF, true); self.wait_a_little(); } } }
            7 | 8 => { let k = self.char_in(); self.c.set8(0, k); }
            9 => { let mut o = dx; let mut v = Vec::new(); loop { let b = self.c.rb(ds, o); if b == b'$' || v.len() > 65000 { break; } v.push(b); o = o.wrapping_add(1); } self.out(&v); self.c.set8(0, b'$'); }
            0xA => { let max = self.c.rb(ds, dx) as usize; if self.line.is_empty() { self.read_line(); } let mut n = 0; while let Some(b) = self.line.pop_front() { if b == 13 { self.line.pop_front(); break; } if n + 1 < max { self.c.wb(ds, dx + 2 + n as u16, b); n += 1; } } self.c.wb(ds, dx + 1, n as u8); self.c.wb(ds, dx + 2 + n as u16, 13); }
            0xB => { self.poll(); let v = if self.keys.is_empty() { self.wait_a_little(); 0 } else { 0xFF }; self.c.set8(0, v); }
            0xC => { self.poll(); self.keys.clear(); if matches!(al, 1 | 6 | 7 | 8 | 0xA) { self.dos(al, 0); } }
            0xD => {}
            0xE => self.c.set8(0, 3), 0x19 => self.c.set8(0, 2),
            0x1A => self.dta = (ds, dx),
            0x25 => { let i = al as u16 * 4; self.c.ww(0, i, dx); self.c.ww(0, i + 2, ds); }
            0x35 => { let i = al as u16 * 4; self.c.r[BX] = self.c.rw(0, i); self.c.s[ES] = self.c.rw(0, i + 2); }
            0x2A => { let t = now(); self.c.r[CX] = t[0] as u16; self.c.r[DX] = (t[1] << 8 | t[2]) as u16; self.c.set8(0, t[6] as u8); }
            0x2C => { let t = now(); self.c.r[CX] = (t[3] << 8 | t[4]) as u16; self.c.r[DX] = (t[5] << 8 | t[7]) as u16; self.wait_a_little(); }
            0x2B | 0x2D | 0x2E => self.c.set8(0, 0),
            0x2F => { self.c.s[ES] = self.dta.0; self.c.r[BX] = self.dta.1; }
            0x30 => { self.c.r[AX] = 0x0005; self.c.r[BX] = 0; self.c.r[CX] = 0; }
            0x31 => self.exit = Some(al),
            0x33 => self.c.set8(2, 0),
            0x36 => { self.c.r[AX] = 32; self.c.r[BX] = 0x7FFF; self.c.r[CX] = 512; self.c.r[DX] = 0xFFFF; }
            0x39 => { let p = unix(&self.text(ds, dx)); if fs::create_dir(p).is_err() { self.fail(3); } }
            0x3A => { let p = unix(&self.text(ds, dx)); if fs::remove_dir(p).is_err() { self.fail(3); } }
            0x3B => { let p = unix(&self.text(ds, dx)); if userland::enter(p).is_err() { self.fail(3); } }
            0x3C | 0x3D | 0x5B => {
                let name = self.text(ds, dx);
                let p = match name.to_uppercase().trim_end_matches(':') { "CON" => "/dev/tty".into(), "NUL" => "/dev/null".into(), _ => unix(&name) };
                let mut o = OpenOptions::new();
                if ah == 0x3D { match al & 3 { 0 => o.read(true), 1 => o.write(true), _ => o.read(true).write(true) }; } else { o.read(true).write(true).create(true).truncate(true); if ah == 0x5B { o.create_new(true); } }
                match o.open(&p).and_then(|f| if f.metadata()?.is_dir() { Err(std::io::Error::from_raw_os_error(13)) } else { Ok(f) }) {
                    Ok(f) => { let i = (5..self.files.len()).find(|i| self.files[*i].is_none()).unwrap_or(self.files.len()); if i == self.files.len() { self.files.push(None); } self.files[i] = Some(f); self.c.r[AX] = i as u16; }
                    Err(e) => self.fail(match e.kind() { std::io::ErrorKind::NotFound => 2, std::io::ErrorKind::AlreadyExists => 80, _ => 5 }),
                }
            }
            0x3E => if bx >= 5 { match self.files.get_mut(bx as usize) { Some(f @ Some(_)) => *f = None, _ => self.fail(6) } },
            0x3F => {
                let mut b = vec![0u8; cx as usize];
                let n = match self.files.get_mut(bx as usize) {
                    Some(Some(f)) => f.read(&mut b).ok(),
                    _ if bx == 0 => { if self.line.is_empty() { self.read_line(); } let n = b.len().min(self.line.len()); for (o, v) in b.iter_mut().zip(self.line.drain(..n)) { *o = v; } Some(n) }
                    _ => None,
                };
                match n { Some(n) => { for (i, v) in b[..n].iter().enumerate() { self.c.wb(ds, dx.wrapping_add(i as u16), *v); } self.c.r[AX] = n as u16; } None => self.fail(6) }
            }
            0x40 => {
                let b: Vec<u8> = (0..cx).map(|i| self.c.rb(ds, dx.wrapping_add(i))).collect();
                match self.files.get_mut(bx as usize) {
                    Some(Some(f)) => if cx == 0 { let p = f.stream_position().unwrap_or(0); let _ = f.set_len(p); self.c.r[AX] = 0; } else { match f.write(&b) { Ok(n) => self.c.r[AX] = n as u16, Err(_) => self.fail(5) } },
                    _ if bx == 1 => { self.out(&b); self.c.r[AX] = cx; }
                    _ if bx == 2 => { let _ = std::io::stderr().write_all(&b); self.c.r[AX] = cx; }
                    _ => self.fail(6),
                }
            }
            0x41 => { let p = unix(&self.text(ds, dx)); if fs::remove_file(p).is_err() { self.fail(2); } }
            0x42 => { let o = ((cx as u32) << 16 | dx as u32) as i32 as i64; match self.files.get_mut(bx as usize) { Some(Some(f)) => match f.seek(match al { 0 => SeekFrom::Start(o as u32 as u64), 1 => SeekFrom::Current(o), _ => SeekFrom::End(o) }) { Ok(p) => { self.c.r[AX] = p as u16; self.c.r[DX] = (p >> 16) as u16; } Err(_) => self.fail(25) }, _ => self.fail(6) } }
            0x43 => { let p = unix(&self.text(ds, dx)); match fs::metadata(p) { Ok(m) => if al == 0 { self.c.r[CX] = if m.is_dir() { 0x10 } else { 0x20 }; }, Err(_) => self.fail(2) } }
            0x44 => match al { 0 => { self.c.r[DX] = if bx < 3 { 0x80D3 } else { 2 }; } 8 => self.c.r[AX] = 1, 9 => self.c.r[DX] = 0, 1 => {} _ => self.fail(1) },
            0x45 | 0x46 => self.fail(4),
            0x47 => { let d = std::env::current_dir().unwrap_or_default().to_string_lossy().trim_start_matches('/').replace('/', "\\").to_uppercase(); let si = self.c.r[SI]; for (i, b) in d.bytes().take(63).chain([0]).enumerate() { self.c.wb(ds, si + i as u16, b); } }
            0x48 => { let (at, room) = self.hole(bx); if at != 0 { self.blocks.push((at, bx)); self.blocks.sort(); self.c.r[AX] = at; } else { self.fail(8); self.c.r[BX] = room; } }
            0x49 => { let e = self.c.s[ES]; let n = self.blocks.len(); self.blocks.retain(|b| b.0 != e); if n == self.blocks.len() { self.fail(9); } }
            0x4A => { let e = self.c.s[ES]; let next = self.blocks.iter().map(|b| b.0).filter(|b| *b > e).min().unwrap_or(TOP); match self.blocks.iter_mut().find(|b| b.0 == e) { Some(b) if bx <= next - e => b.1 = bx, Some(_) => { self.fail(8); self.c.r[BX] = next - e; } None => self.fail(9) } }
            0x4B if al == 0 => {
                let p = unix(&self.text(ds, dx));
                let (es, b) = (self.c.s[ES], bx);
                let (to, ts) = (self.c.rw(es, b + 2), self.c.rw(es, b + 4));
                let n = self.c.rb(ts, to) as u16;
                let tail: String = (0..n).map(|i| self.c.rb(ts, to + 1 + i) as char).collect();
                if let Some(o) = &self.old { set_console(o); }
                let r = std::process::Command::new(fs::canonicalize(&p).unwrap_or(p.into())).args(tail.split_whitespace()).status();
                if self.old.is_some() { raw_console(false); }
                match r { Ok(s) => self.last = s.code().unwrap_or(1) as u8, Err(_) => self.fail(2) }
            }
            0x4C => self.exit = Some(al),
            0x4D => self.c.r[AX] = self.last as u16,
            0x4E => {
                let p = self.text(ds, dx).replace('/', "\\");
                let (d, pat) = p.rsplit_once('\\').map_or((".".to_string(), p.clone()), |(d, x)| (if d.is_empty() || d == "C:" { "/".into() } else { unix(d) }, x.to_string()));
                let pat = pat.to_uppercase();
                let mut v: Vec<(String, u64, bool)> = fs::read_dir(d).into_iter().flatten().flatten().filter_map(|e| { let m = e.metadata().ok()?; let n = e.file_name().to_str()?.to_uppercase(); (n.len() <= 12 && (!m.is_dir() || cx & 0x10 != 0) && dos_match(&pat, &n)).then_some((n, m.len(), m.is_dir())) }).collect();
                v.sort();
                v.reverse();
                self.search.push(v);
                let i = self.search.len() as u16 - 1;
                self.c.ww(self.dta.0, self.dta.1, i);
                self.found(18);
            }
            0x4F => self.found(18),
            0x50 | 0x52 | 0x58 | 0x65 => {}
            0x51 | 0x62 => self.c.r[BX] = PSP,
            0x54 => self.c.set8(0, 0),
            0x56 => { let a = unix(&self.text(ds, dx)); let b = unix(&self.text(self.c.s[ES], self.c.r[DI])); if fs::rename(a, b).is_err() { self.fail(2); } }
            0x57 => { self.c.r[CX] = 0; self.c.r[DX] = 0x5C21; }
            _ => self.fail(1),
        }
    }
    /// A key as DOS reports it: special keys come as 0, then their number.
    fn char_in(&mut self) -> u8 { if let Some(b) = self.line.pop_front() { return b; } let k = self.key(); if k as u8 == 0 && k != 0 { self.line.push_front((k >> 8) as u8); } k as u8 }
    fn hole(&self, n: u16) -> (u16, u16) { let mut big = 0; let mut v = self.blocks.clone(); v.push((TOP, 0)); for w in v.windows(2) { let s = w[0].0 + w[0].1; let r = w[1].0 - s; if r >= n && n > 0 { return (s, r); } big = big.max(r); } (0, big) }
    fn found(&mut self, none: u16) {
        let (s, o) = self.dta;
        let i = self.c.rw(s, o) as usize;
        let Some((n, len, dir)) = self.search.get_mut(i).and_then(|v| v.pop()) else { return self.fail(none) };
        self.c.wb(s, o + 0x15, if dir { 0x10 } else { 0x20 });
        self.c.ww(s, o + 0x16, 0);
        self.c.ww(s, o + 0x18, 0x5C21);
        self.c.ww(s, o + 0x1A, len as u16);
        self.c.ww(s, o + 0x1C, (len >> 16) as u16);
        for (k, b) in n.bytes().chain([0]).enumerate() { self.c.wb(s, o + 0x1E + k as u16, b); }
    }
    fn port_in(&mut self, p: u16) -> u16 {
        match p {
            0x60 => self.key_port as u16,
            0x61 => self.speaker.state() as u16,
            0x40 => { self.pit = self.pit.wrapping_sub(977); self.pit >> 4 & 255 }
            0x3C9 => { self.pal_at += 1; (self.pal[self.pal_at / 3 & 255] >> (16 - self.pal_at % 3 * 8) & 255) as u16 >> 2 }
            0x3DA => { self.retrace = !self.retrace; self.waited += 1; if self.waited > 4000 { self.waited = 0; self.clock(); std::thread::sleep(Duration::from_millis(2)); } if self.retrace { 9 } else { 0 } }
            0x201 => 0xFF,
            _ => 0xFF,
        }
    }
    fn port_out(&mut self, p: u16, v: u16) {
        match p {
            0x42 => self.speaker.divisor(v as u8),
            0x43 => self.speaker.control(v as u8),
            0x61 => self.speaker.switch(v as u8),
            0x3C8 => self.pal_at = (v as usize & 255) * 3,
            0x3C9 => { let (i, k) = (self.pal_at / 3 & 255, 16 - self.pal_at % 3 * 8); let c = v as u32 & 63; self.pal[i] = self.pal[i] & !(255 << k) | (c << 2 | c >> 4) << k; self.pal_at += 1; }
            _ => {}
        }
    }

    fn load(&mut self, path: &str, args: &[String]) -> Result<(), String> {
        let f = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        for i in 0..256u16 { self.c.ww(0, i * 4, i); self.c.ww(0, i * 4 + 2, 0xF000); }
        self.c.ww(0x40, 0x10, 0x21); self.c.ww(0x40, 0x13, 640); self.c.wb(0x40, 0x49, 3); self.c.ww(0x40, 0x4A, 80); self.c.wb(0x40, 0x84, 24); self.c.ww(0x40, 0x63, 0x3D4);
        for i in 0..2000 { self.c.mem[0xB8000 + i * 2] = 32; self.c.mem[0xB8001 + i * 2] = 7; }
        self.shadow = self.c.mem[0xB8000..0xB8000 + 4000].to_vec();
        // Environment, then the block every DOS program finds in front of itself.
        let env = PSP - 0x40;
        let full = fs::canonicalize(path).unwrap_or(path.into()).to_string_lossy().replace('/', "\\");
        let mut e = b"COMSPEC=C:\\COMMAND.COM\0PATH=C:\\PROGRAMS\0PROMPT=$P$G\0\0\x01\0".to_vec();
        e.extend(format!("C:{}\0", full.to_uppercase()).bytes().take(200));
        for (i, b) in e.iter().enumerate() { self.c.wb(env, i as u16, *b); }
        self.c.ww(PSP, 0, 0x20CD); self.c.ww(PSP, 2, TOP); self.c.ww(PSP, 0x2C, env); self.c.wb(PSP, 5, 0xCB); self.c.wb(PSP, 0x50, 0xCD); self.c.wb(PSP, 0x51, 0x21); self.c.wb(PSP, 0x52, 0xCB);
        for i in 0..20 { self.c.wb(PSP, 0x18 + i, if i < 5 { i as u8 } else { 0xFF }); }
        let tail: String = args.iter().map(|a| format!(" {a}")).collect::<String>().chars().take(126).collect();
        self.c.wb(PSP, 0x80, tail.len() as u8);
        for (i, b) in tail.bytes().chain([13]).enumerate() { self.c.wb(PSP, 0x81 + i as u16, b); }
        for (k, a) in [(0x5C, args.first()), (0x6C, args.get(1))] { for i in 0..11 { self.c.wb(PSP, k + 1 + i, b' '); } if let Some(a) = a { let a = a.to_uppercase(); let (n, x) = a.split_once('.').unwrap_or((&a, "")); for (i, b) in n.bytes().take(8).enumerate() { self.c.wb(PSP, k + 1 + i as u16, b); } for (i, b) in x.bytes().take(3).enumerate() { self.c.wb(PSP, k + 9 + i as u16, b); } } }
        self.dta = (PSP, 0x80);
        self.blocks = vec![(PSP, TOP - PSP)];
        let load = PSP + 0x10;
        let w = |o: usize| f.get(o..o + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
        if f.starts_with(b"MZ") || f.starts_with(b"ZM") {
            let head = w(8) as usize * 16;
            let end = if w(4) == 0 { f.len() } else { (w(4) as usize * 512 - if w(2) == 0 { 0 } else { 512 - w(2) as usize & 511 }).min(f.len()) };
            if head > end { return Err("The program file is damaged.".into()); }
            let at = (load as usize) << 4;
            if end - head + w(0xA) as usize * 16 > ((TOP - load) as usize) << 4 { return Err("The program needs more memory than DOS programs can have here.".into()); }
            self.c.mem[at..at + end - head].copy_from_slice(&f[head..end]);
            for i in 0..w(6) as usize { let r = w(0x18) as usize + i * 4; let (o, s) = (w(r), w(r + 2)); let s = s.wrapping_add(load); let v = self.c.rw(s, o).wrapping_add(load); self.c.ww(s, o, v); }
            self.c.s = [PSP, load.wrapping_add(w(0x16)), load.wrapping_add(w(0xE)), PSP];
            self.c.ip = w(0x14);
            self.c.r[SP] = w(0x10);
        } else {
            if f.len() > 0xFE00 { return Err("The program file is too big for a .com program.".into()); }
            let at = ((PSP as usize) << 4) + 0x100;
            self.c.mem[at..at + f.len()].copy_from_slice(&f);
            self.c.s = [PSP; 4];
            self.c.ip = 0x100;
            self.c.r[SP] = 0xFFFE;
        }
        Ok(())
    }
    fn run(&mut self) -> u8 {
        let mut done = 0u64; // clock ticks already passed on
        loop {
            for _ in 0..20_000 {
                if let Some(e) = self.exit { return e; }
                // A call that reaches the built-in services through their address.
                if self.c.s[CS] == 0xF000 && self.c.ip < 256 { let n = self.c.ip as u8; self.c.leave(); let keep = self.c.f; self.service(n); self.c.f = self.c.f & (CF | ZF) | keep & !(CF | ZF); continue; }
                if self.c.halted { break; }
                match self.c.step() {
                    Stop::None => {}
                    Stop::Int(n) => self.interrupt(n),
                    Stop::In(p, w) => { let v = self.port_in(p); if w { self.c.r[AX] = v; } else { self.c.set8(0, v as u8); } }
                    Stop::Out(p, v, w) => { self.port_out(p, v & 255); if w { self.port_out(p + 1, v >> 8); } }
                    Stop::Unknown(op) => { self.finish(); eprintln!("This DOS program needs a newer processor than AXIOM's DOS side models (instruction {op:#04x})."); std::process::exit(1) }
                }
            }
            self.waited = self.waited.saturating_sub(50);
            self.clock();
            self.poll();
            if self.c.flag(IF) {
                if self.ticks > done { done = if self.ticks > done + 5 { self.ticks } else { done + 1 }; if self.hooked(8) { self.c.enter(8); continue; } if self.hooked(0x1C) { self.c.enter(0x1C); continue; } self.c.halted = false; }
                if let Some(k) = self.raw.pop_front() { self.key_port = k; self.c.halted = false; if self.hooked(9) { self.keys.clear(); self.c.enter(9); } }
            }
            if self.c.halted { std::thread::sleep(Duration::from_millis(2)); }
        }
    }
}
fn dos_match(p: &str, n: &str) -> bool {
    let part = |p: &str, n: &str| { let (p, n): (Vec<char>, Vec<char>) = (p.chars().collect(), n.chars().collect()); let mut i = 0; loop { match p.get(i) { Some('*') => return true, Some('?') => {} Some(c) => if n.get(i) != Some(c) { return false }, None => return i >= n.len() } i += 1; } };
    let (a, b) = p.split_once('.').unwrap_or((p, ""));
    let (x, y) = n.split_once('.').unwrap_or((n, ""));
    part(a, x) && part(b, y)
}
/// Seconds since 1970 by the clocks here, which is all that DOS knows, and thousandths.
fn local() -> (i64, u32) {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    (d.as_secs() as i64 + ahead(d.as_secs() as i64), d.subsec_millis())
}
/// Year, month, day, hour, minute, second, weekday, hundredths.
fn now() -> [u32; 8] {
    let (t, ms) = local();
    let (days, s) = (t.div_euclid(86400), t.rem_euclid(86400));
    let (y, m, d) = zone::date(days);
    [y, m, d, s / 3600, s / 60 % 60, s % 60, zone::weekday(days), ms as i64 / 10].map(|n| n as u32)
}
fn palette() -> [u32; 256] {
    let mut p = [0u32; 256];
    for (i, c) in [0x000000, 0x0000AA, 0x00AA00, 0x00AAAA, 0xAA0000, 0xAA00AA, 0xAA5500, 0xAAAAAA, 0x555555, 0x5555FF, 0x55FF55, 0x55FFFF, 0xFF5555, 0xFF55FF, 0xFFFF55, 0xFFFFFF].iter().enumerate() { p[i] = *c; }
    for i in 0..16u32 { p[16 + i as usize] = i * 17 * 0x010101; }
    for i in 0..216usize { let v = |n: usize| (n * 72 / 215 % 24, n / 72); let (h, l) = v(i); let max = [255u32, 113, 65][l.min(2)]; let k = h as u32; let f = |o: u32| { let x = (k + o) % 24; if x < 4 || x >= 20 { 0 } else if (8..16).contains(&x) { max } else if x < 8 { max * (x - 4) / 4 } else { max * (20 - x) / 4 } }; p[32 + i] = f(4) << 16 | f(20) << 8 | f(12); }
    p
}
fn main() {
    let args = userland::words("DOS").unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(126) });
    let Some(path) = args.first() else { eprintln!("Which DOS program should run?"); std::process::exit(2) };
    let mut pc = Pc { c: Cpu::new(), files: (0..5).map(|_| None).collect(), dta: (PSP, 0x80), blocks: vec![], search: vec![], keys: VecDeque::new(), part: vec![], raw: VecDeque::new(), key_port: 0, mode: 3, old: raw_console(false), high: HIGH.chars().collect(),
        shadow: vec![], screen_used: false, cursor: (0, 0), start: Instant::now(), ticks: 0, next_draw: Instant::now(), pal: palette(), pal_at: 0, window: 0, retrace: false, exit: None, last: 0, pit: 0, line: VecDeque::new(), waited: 0, speaker: speaker::Speaker::new() };
    if let Err(e) = pc.load(path, &args[1..]) { if let Some(o) = &pc.old { set_console(o); } eprintln!("{e}"); std::process::exit(1); }
    let code = pc.run();
    pc.finish();
    std::process::exit(code as i32)
}
