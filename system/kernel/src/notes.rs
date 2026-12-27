//! The text in a Notes window: its lines, the place in it, and what typing does to it. What a person doesn't touch
//! goes back into the file byte for byte. Nothing here knows about the kernel, so `tests/notes.rs` can use it too.
use alloc::{string::String, vec::Vec};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum End { None, Lf, CrLf }
#[derive(Debug)]
pub struct Line { pub text: String, pub end: End }
/// `x` counts characters. `end` is what Enter types. Every line but the last has an end, so a file that ends with one
/// shows an empty line after it.
pub struct Text { pub lines: Vec<Line>, pub x: usize, pub y: usize, pub end: End, pub changed: bool }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edit { Type(char), Enter, Back, Delete }

/// Where a character is in the bytes of its line.
fn at(l: &str, x: usize) -> usize { l.char_indices().nth(x).map_or(l.len(), |c| c.0) }
/// The column after a character drawn at this one.
pub fn after(col: usize, c: char) -> usize { if c == '\t' { (col / 8 + 1) * 8 } else { col + crate::draw::cells(c) } }
/// Where the character at `x` is drawn. A tab reaches to the next multiple of 8.
pub fn column(l: &str, x: usize) -> usize { l.chars().take(x).fold(0, after) }
/// The character drawn at a column, or the end of the line.
pub fn at_column(l: &str, col: usize) -> usize {
    let mut c = 0;
    l.chars().take_while(|ch| { c = after(c, *ch); c <= col }).count()
}

/// The bytes a line takes as text: each piece that isn't UTF-8 becomes a sign of three.
fn room(l: &[u8]) -> usize { l.utf8_chunks().map(|c| c.valid().len() + if c.invalid().is_empty() { 0 } else { 3 }).sum() }
/// Made in one go, so that it never takes more than `Text::cost` said.
fn read(l: &[u8]) -> String {
    let mut s = String::with_capacity(room(l));
    for c in l.utf8_chunks() { s.push_str(c.valid()); if !c.invalid().is_empty() { s.push('\u{fffd}'); } }
    s
}

impl Text {
    /// Bytes that aren't UTF-8 become the sign for that, so such a text must not be saved.
    pub fn open(b: &[u8]) -> Text {
        let mut lines = Vec::with_capacity(b.iter().filter(|b| **b == b'\n').count() + 1);
        let mut dos = 0;
        for l in b.split_inclusive(|b| *b == b'\n') {
            let (l, end) = if let Some(l) = l.strip_suffix(b"\r\n") { dos += 1; (l, End::CrLf) } else if let Some(l) = l.strip_suffix(b"\n") { (l, End::Lf) } else { (l, End::None) };
            lines.push(Line { text: read(l), end });
        }
        let ends = lines.iter().filter(|l| l.end != End::None).count();
        if ends == lines.len() { lines.push(Line { text: String::new(), end: End::None }); }
        Text { lines, x: 0, y: 0, end: if dos * 2 > ends { End::CrLf } else { End::Lf }, changed: false }
    }
    pub fn len(&self) -> usize { self.lines.iter().map(|l| l.text.len() + match l.end { End::None => 0, End::Lf => 1, End::CrLf => 2 }).sum() }
    pub fn bytes(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(self.len());
        for l in &self.lines { v.extend_from_slice(l.text.as_bytes()); v.extend_from_slice(match l.end { End::None => b"", End::Lf => b"\n", End::CrLf => b"\r\n" }); }
        v
    }
    /// The memory `open` takes, and what the first Enter may take after it. `heap` says what a number of bytes costs.
    pub fn cost(b: &[u8], heap: fn(usize) -> u64) -> u64 {
        let (mut n, mut all) = (1, 0);
        for l in b.split(|b| *b == b'\n') { n += 1; all += heap(room(l)); }
        all + 3 * heap(n * size_of::<Line>())
    }
    /// The memory an edit may take. 0: none, and then it has to work even when nothing is left.
    pub fn growth(&self, e: Edit, heap: fn(usize) -> u64) -> u64 {
        let l = &self.lines[self.y];
        let more = |l: &Line, n: usize| if l.text.len() + n > l.text.capacity() { heap((l.text.capacity() * 2).max(l.text.len() + n).max(8)) } else { 0 };
        match e {
            Edit::Type(c) => more(l, c.len_utf8()),
            Edit::Enter => heap(l.text.len()) + if self.lines.len() == self.lines.capacity() { heap(self.lines.capacity().max(4) * 2 * size_of::<Line>()) } else { 0 },
            Edit::Back if self.x == 0 && self.y > 0 => more(&self.lines[self.y - 1], l.text.len()),
            Edit::Delete if self.y + 1 < self.lines.len() && self.x == self.width() => more(l, self.lines[self.y + 1].text.len()),
            _ => 0,
        }
    }
    /// The number of characters in the line the cursor is in.
    fn width(&self) -> usize { self.lines[self.y].text.chars().count() }
    /// Makes one line of this one and the next. The end between them goes, the next one's stays.
    fn join(&mut self, y: usize) { let l = self.lines.remove(y + 1); self.lines[y].text += &l.text; self.lines[y].end = l.end; }
    pub fn edit(&mut self, e: Edit) {
        let (x, y) = (self.x, self.y);
        let i = at(&self.lines[y].text, x);
        match e {
            Edit::Type(c) => { self.lines[y].text.insert(i, c); self.x += 1; }
            Edit::Enter => {
                let (text, end) = (self.lines[y].text.split_off(i), self.lines[y].end);
                self.lines[y].end = self.end;
                self.lines.insert(y + 1, Line { text, end });
                (self.x, self.y) = (0, y + 1);
            }
            Edit::Back if x > 0 => { let i = at(&self.lines[y].text, x - 1); self.lines[y].text.remove(i); self.x -= 1; }
            Edit::Back if y > 0 => { self.y -= 1; self.x = self.width(); self.join(y - 1); }
            Edit::Delete if i < self.lines[y].text.len() => { self.lines[y].text.remove(i); }
            Edit::Delete if y + 1 < self.lines.len() => self.join(y),
            _ => return,
        }
        self.changed = true;
    }
    pub fn left(&mut self) { if self.x > 0 { self.x -= 1 } else if self.y > 0 { self.y -= 1; self.x = self.width(); } }
    pub fn right(&mut self) { if self.x < self.width() { self.x += 1 } else if self.y + 1 < self.lines.len() { self.y += 1; self.x = 0; } }
    pub fn home(&mut self) { self.x = 0; }
    pub fn end(&mut self) { self.x = self.width(); }
    /// To another line, at the same place on the screen.
    pub fn go(&mut self, y: usize) { let col = column(&self.lines[self.y].text, self.x); self.put(y, col); }
    /// To a line and a column, or as near as there is text.
    pub fn put(&mut self, y: usize, col: usize) { self.y = y.min(self.lines.len() - 1); self.x = at_column(&self.lines[self.y].text, col); }
}
