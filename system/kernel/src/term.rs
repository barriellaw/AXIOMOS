//! The terminal screen: text, colours and cursor movement as programs expect them.
use alloc::{collections::VecDeque, string::String, vec, vec::Vec};
use crate::gfx::{Canvas, MONO, mix};

#[derive(Clone, Copy, PartialEq)]
pub struct Cell { pub c: char, pub fg: u32, pub bg: u32, pub ul: bool }
pub const FG: u32 = 0xD9E0F2;
pub const BG: u32 = 0x0D1220;
const BLANK: Cell = Cell { c: ' ', fg: FG, bg: BG, ul: false };
const PALETTE: [u32; 16] = [0x1B2236, 0xF2667A, 0x6FD69A, 0xF2C46D, 0x6C9CFF, 0xC58CF5, 0x55CFE0, 0xC9D1E6, 0x5A6684, 0xFF8A9A, 0x93EDB6, 0xFFDC94, 0x9BBcFF, 0xDDB4FF, 0x8BE7F3, 0xFFFFFF];
enum St { Text, Esc, Csi, Osc, OscEsc, Skip }
pub struct Term {
    pub cols: usize, pub rows: usize, pub cells: Vec<Cell>, pub x: usize, pub y: usize, pub cursor: bool, pub app_keys: bool,
    pub back: VecDeque<Vec<Cell>>, pub title: Option<String>,
    pen: Cell, inverse: bool, bold: bool, st: St, args: Vec<u32>, private: bool, more: u8, code: u32, osc: Vec<u8>,
    top: usize, bot: usize, saved: (usize, usize), alt: Option<(Vec<Cell>, usize, usize)>, wrap: bool,
}
fn color(n: u32) -> u32 {
    match n { 0..=15 => PALETTE[n as usize], 16..=231 => { let n = n - 16; let v = |x: u32| if x == 0 { 0 } else { 55 + 40 * x }; v(n / 36) << 16 | v(n / 6 % 6) << 8 | v(n % 6) } _ => { let g = 8 + 10 * (n.min(255) - 232); g << 16 | g << 8 | g } }
}
impl Term {
    pub fn new(cols: usize, rows: usize) -> Term {
        Term { cols, rows, cells: vec![BLANK; cols * rows], x: 0, y: 0, cursor: true, app_keys: false, back: VecDeque::new(), title: None, pen: BLANK, inverse: false, bold: false,
            st: St::Text, args: Vec::new(), private: false, more: 0, code: 0, osc: Vec::new(), top: 0, bot: rows - 1, saved: (0, 0), alt: None, wrap: false }
    }
    pub fn resize(&mut self, cols: usize, rows: usize) {
        if (cols, rows) == (self.cols, self.rows) { return; }
        // Keep the lines around the cursor when the window gets shorter.
        let skip = (self.y + 1).saturating_sub(rows);
        let mut n = vec![BLANK; cols * rows];
        for y in 0..rows.min(self.rows - skip) { for x in 0..cols.min(self.cols) { n[y * cols + x] = self.cells[(y + skip) * self.cols + x]; } }
        for y in 0..skip { self.back.push_back(self.cells[y * self.cols..(y + 1) * self.cols].to_vec()); }
        (self.cells, self.cols, self.rows, self.top, self.bot) = (n, cols, rows, 0, rows - 1);
        self.y = (self.y - skip).min(rows - 1);
        self.x = self.x.min(cols - 1);
        self.wrap = false;
    }
    fn blank(&self) -> Cell { Cell { bg: self.pen.bg, ..BLANK } }
    fn clear(&mut self, a: usize, b: usize) { let k = self.blank(); let b = b.min(self.cells.len()); if a < b { self.cells[a..b].fill(k); } }
    fn scroll(&mut self, top: usize, up: bool, n: usize) {
        let (c, bot) = (self.cols, self.bot);
        let n = n.min(bot + 1 - top);
        for _ in 0..n {
            if up {
                if top == 0 && self.alt.is_none() { self.back.push_back(self.cells[..c].to_vec()); if self.back.len() > 1000 { self.back.pop_front(); } }
                self.cells.copy_within((top + 1) * c..(bot + 1) * c, top * c);
                self.clear(bot * c, (bot + 1) * c);
            } else { self.cells.copy_within(top * c..bot * c, (top + 1) * c); self.clear(top * c, (top + 1) * c); }
        }
    }
    fn newline(&mut self) { if self.y == self.bot { self.scroll(self.top, true, 1); } else if self.y + 1 < self.rows { self.y += 1; } }
    fn put(&mut self, c: char) {
        if self.wrap { self.x = 0; self.newline(); self.wrap = false; }
        let mut k = Cell { c, ..self.pen };
        if self.bold && let Some(i) = PALETTE[..8].iter().position(|p| *p == k.fg) { k.fg = PALETTE[i + 8]; }
        if self.inverse { core::mem::swap(&mut k.fg, &mut k.bg); }
        self.cells[self.y * self.cols + self.x] = k;
        if self.x + 1 == self.cols { self.wrap = true; } else { self.x += 1; }
    }
    pub fn write(&mut self, b: &[u8]) { for &c in b { self.byte(c); } }
    fn byte(&mut self, b: u8) {
        match self.st {
            St::Text => {
                if self.more > 0 {
                    if b & 0xC0 == 0x80 { self.code = self.code << 6 | (b & 63) as u32; self.more -= 1; if self.more == 0 { self.put(char::from_u32(self.code).unwrap_or('?')); } return; }
                    self.more = 0;
                }
                match b {
                    b'\n' | 11 | 12 => { self.wrap = false; self.newline() }
                    b'\r' => { self.x = 0; self.wrap = false }
                    8 => { self.x = self.x.saturating_sub(1); self.wrap = false }
                    9 => self.x = ((self.x / 8 + 1) * 8).min(self.cols - 1),
                    27 => self.st = St::Esc,
                    0..=31 | 127 => {}
                    32..=126 => self.put(b as char),
                    0xC0..=0xDF => { self.code = (b & 31) as u32; self.more = 1 }
                    0xE0..=0xEF => { self.code = (b & 15) as u32; self.more = 2 }
                    0xF0..=0xF7 => { self.code = (b & 7) as u32; self.more = 3 }
                    _ => self.put('?'),
                }
            }
            St::Esc => {
                self.st = St::Text;
                match b {
                    b'[' => { self.st = St::Csi; self.args.clear(); self.args.push(0); self.private = false; }
                    b']' => { self.st = St::Osc; self.osc.clear(); }
                    b'(' | b')' | b'#' => self.st = St::Skip,
                    b'7' => self.saved = (self.x, self.y),
                    b'8' => { (self.x, self.y) = (self.saved.0.min(self.cols - 1), self.saved.1.min(self.rows - 1)); self.wrap = false }
                    b'M' => if self.y == self.top { self.scroll(self.top, false, 1) } else { self.y = self.y.saturating_sub(1) },
                    b'D' => self.newline(),
                    b'E' => { self.x = 0; self.newline() }
                    b'c' => { let b = core::mem::take(&mut self.back); *self = Term::new(self.cols, self.rows); self.back = b; }
                    _ => {}
                }
            }
            St::Skip => self.st = St::Text,
            St::Osc => match b { 7 => self.osc_end(), 27 => self.st = St::OscEsc, _ => if self.osc.len() < 200 { self.osc.push(b) } },
            St::OscEsc => self.osc_end(),
            St::Csi => match b {
                b'0'..=b'9' => { let a = self.args.last_mut().unwrap(); *a = (*a * 10 + (b - b'0') as u32).min(9999); }
                b';' | b':' => if self.args.len() < 16 { self.args.push(0) },
                b'?' | b'>' | b'=' => self.private = true,
                32..=47 => {}
                _ => { self.st = St::Text; self.csi(b); }
            },
        }
    }
    fn osc_end(&mut self) {
        self.st = St::Text;
        let s = String::from_utf8_lossy(&self.osc).into_owned();
        if let Some(t) = s.strip_prefix("0;").or(s.strip_prefix("2;")) { self.title = Some(t.into()); }
    }
    fn csi(&mut self, b: u8) {
        let a = self.args.clone();
        let arg = |i: usize| a.get(i).copied().unwrap_or(0) as usize;
        let n = arg(0).max(1);
        let (c, row) = (self.cols, self.y * self.cols);
        if b != b'm' { self.wrap = false; }
        match b {
            b'A' => self.y = self.y.saturating_sub(n),
            b'B' | b'e' => self.y = (self.y + n).min(self.rows - 1),
            b'C' | b'a' => self.x = (self.x + n).min(c - 1),
            b'D' => self.x = self.x.saturating_sub(n),
            b'E' => { self.y = (self.y + n).min(self.rows - 1); self.x = 0 }
            b'F' => { self.y = self.y.saturating_sub(n); self.x = 0 }
            b'G' | b'`' => self.x = (n - 1).min(c - 1),
            b'd' => self.y = (n - 1).min(self.rows - 1),
            b'H' | b'f' => { self.y = (n - 1).min(self.rows - 1); self.x = (arg(1).max(1) - 1).min(c - 1) }
            b'J' => match arg(0) { 0 => self.clear(row + self.x, c * self.rows), 1 => self.clear(0, row + self.x + 1), _ => { self.clear(0, c * self.rows); if arg(0) == 3 { self.back.clear(); } } },
            b'K' => match arg(0) { 0 => self.clear(row + self.x, row + c), 1 => self.clear(row, row + self.x + 1), _ => self.clear(row, row + c) },
            b'L' | b'M' => if self.y >= self.top && self.y <= self.bot { self.scroll(self.y.max(if b == b'M' && self.y == 0 { 0 } else { self.y }), b == b'M', n) },
            b'S' => self.scroll(self.top, true, n),
            b'T' => self.scroll(self.top, false, n),
            b'P' => { let n = n.min(c - self.x); self.cells.copy_within(row + self.x + n..row + c, row + self.x); self.clear(row + c - n, row + c) }
            b'@' => { let n = n.min(c - self.x); self.cells.copy_within(row + self.x..row + c - n, row + self.x + n); self.clear(row + self.x, row + self.x + n) }
            b'X' => self.clear(row + self.x, row + (self.x + n).min(c)),
            b'r' if !self.private => { let (t, b) = (n - 1, if arg(1) == 0 { self.rows } else { arg(1).min(self.rows) }); if t + 1 < b { (self.top, self.bot, self.x, self.y) = (t, b - 1, 0, 0); } }
            b's' => self.saved = (self.x, self.y),
            b'u' => (self.x, self.y) = (self.saved.0.min(c - 1), self.saved.1.min(self.rows - 1)),
            b'h' | b'l' if self.private => for m in a { let on = b == b'h'; match m {
                1 => self.app_keys = on, 25 => self.cursor = on,
                47 | 1047 | 1049 => if on && self.alt.is_none() { self.alt = Some((self.cells.clone(), self.x, self.y)); self.clear(0, c * self.rows); }
                    else if !on && let Some((v, x, y)) = self.alt.take() { if v.len() == self.cells.len() { self.cells = v; (self.x, self.y) = (x, y); } },
                _ => {} } },
            b'm' => {
                let mut i = 0;
                while i < a.len() {
                    match a[i] {
                        0 => { self.pen = BLANK; self.inverse = false; self.bold = false }
                        1 => self.bold = true, 22 => self.bold = false,
                        2 => self.pen.fg = mix(self.pen.fg, BG, 110),
                        4 => self.pen.ul = true, 24 => self.pen.ul = false,
                        7 => self.inverse = true, 27 => self.inverse = false,
                        v @ 30..=37 => self.pen.fg = color(v - 30), 39 => self.pen.fg = FG,
                        v @ 40..=47 => self.pen.bg = color(v - 40), 49 => self.pen.bg = BG,
                        v @ 90..=97 => self.pen.fg = color(v - 82), v @ 100..=107 => self.pen.bg = color(v - 92),
                        v @ (38 | 48) => {
                            let k = match a.get(i + 1) { Some(5) => { i += 2; color(a.get(i).copied().unwrap_or(0)) } Some(2) => { i += 4; let g = |j: usize| a.get(j).copied().unwrap_or(0) & 255; g(i - 2) << 16 | g(i - 1) << 8 | g(i) } _ => break };
                            if v == 38 { self.pen.fg = k } else { self.pen.bg = k }
                        }
                        _ => {}
                    }
                    i += 1;
                }
            }
            _ => {}
        }
    }
    /// Draws the screen, `scroll` lines back in history.
    pub fn draw(&self, g: &mut Canvas, scroll: usize, focus: bool) {
        g.fill(0, 0, g.w, g.h, BG);
        let first = self.back.len() - scroll.min(self.back.len());
        for y in 0..self.rows {
            let l = first + y;
            let row = if l < self.back.len() { &self.back[l][..] } else { let r = l - self.back.len(); &self.cells[r * self.cols..(r + 1) * self.cols] };
            for (x, k) in row.iter().enumerate().take(self.cols) {
                let (px, py) = (6 + x as i32 * 9, 4 + y as i32 * 18);
                let here = scroll == 0 && self.cursor && x == self.x && y == self.y;
                let (fg, bg) = if here && focus { (BG, 0x7FA6FF) } else { (k.fg, k.bg) };
                if bg != BG { g.fill(px, py, 9, 18, bg); }
                if here && !focus { g.outline(px, py, 9, 18, 1, 0x7FA6FF, 255); }
                if k.c != ' ' && !blocks(g, px, py, k.c, fg) { g.glyph(&MONO, px, py, k.c, fg); }
                if k.ul { g.fill(px, py + 16, 9, 1, fg); }
            }
        }
    }
}
/// Lines and blocks used for text-mode frames, drawn to join up between cells.
fn blocks(g: &mut Canvas, x: i32, y: i32, c: char, k: u32) -> bool {
    // Arms: left, right, up, down.
    let arms = match c {
        '─' | '═' | '━' => 0b1100, '│' | '║' | '┃' => 0b0011, '┌' | '╔' | '╭' | '╒' | '╓' => 0b0101, '┐' | '╗' | '╮' | '╕' | '╖' => 0b1001, '└' | '╚' | '╰' | '╘' | '╙' => 0b0110, '┘' | '╝' | '╯' | '╛' | '╜' => 0b1010,
        '├' | '╠' | '╞' | '╟' => 0b0111, '┤' | '╣' | '╡' | '╢' => 0b1011, '┬' | '╦' | '╤' | '╥' => 0b1101, '┴' | '╩' | '╧' | '╨' => 0b1110, '┼' | '╬' | '╪' | '╫' => 0b1111,
        '█' => { g.fill(x, y, 9, 18, k); return true } '▀' => { g.fill(x, y, 9, 9, k); return true } '▄' => { g.fill(x, y + 9, 9, 9, k); return true }
        '▌' => { g.fill(x, y, 5, 18, k); return true } '▐' => { g.fill(x + 5, y, 4, 18, k); return true }
        '░' => { g.tint(x, y, 9, 18, k, 64); return true } '▒' => { g.tint(x, y, 9, 18, k, 128); return true } '▓' => { g.tint(x, y, 9, 18, k, 190); return true }
        '■' => { g.fill(x + 1, y + 6, 7, 7, k); return true } '•' | '·' | '∙' => { g.fill(x + 3, y + 8, 3, 3, k); return true }
        '►' | '▶' => { for i in 0..5 { g.fill(x + 2 + i, y + 4 + i, 1, 10 - 2 * i, k); } return true }
        _ => return false,
    };
    let double = ('═'..='╬').contains(&c) && !"╒╓╕╖╘╙╛╜╞╟╡╢╤╥╧╨╪╫".contains(c);
    for d in if double { &[-2, 2][..] } else { &[0][..] } {
        if arms & 8 != 0 { g.fill(x, y + 9 + d, 5 + if double { 2 } else { 0 }, 1, k); }
        if arms & 4 != 0 { g.fill(x + 4 - if double { 2 } else { 0 }, y + 9 + d, 5 + if double { 2 } else { 0 }, 1, k); }
        if arms & 2 != 0 { g.fill(x + 4 + d, y, 1, 10 + if double { 2 } else { 0 }, k); }
        if arms & 1 != 0 { g.fill(x + 4 + d, y + 9 - if double { 2 } else { 0 }, 1, 9 + if double { 2 } else { 0 }, k); }
    }
    true
}
