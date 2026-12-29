//! The text in a Notes window: its lines, the place in it, and what typing does to it. What a person doesn't touch
//! goes back into the file byte for byte. Nothing here knows about the kernel, so `tests/notes.rs` can use it too.
use alloc::{string::String, vec::Vec};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum End { None, Lf, CrLf }
#[derive(Debug)]
pub struct Line { pub text: String, pub end: End }
/// `x` counts characters. `end` is what Enter types. Every line but the last has an end, so a file that ends with one
/// shows an empty line after it. What is selected lies between `mark` and the cursor.
pub struct Text { pub lines: Vec<Line>, pub x: usize, pub y: usize, pub end: End, pub changed: bool, pub mark: Option<Place>, undo: Option<Undo> }
/// A line and a character in it.
pub type Place = (usize, usize);
/// What stands between two places came in for `out`. The last piece of that has no end.
struct Undo { from: Place, to: Place, out: Vec<Line> }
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

/// How many ends of lines there are in a text from elsewhere.
pub fn breaks(s: &str) -> usize { let b = s.as_bytes(); b.iter().enumerate().filter(|(i, c)| **c == b'\n' || **c == b'\r' && b.get(i + 1) != Some(&b'\n')).count() }
/// The parts between them.
fn parts(s: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(s);
    core::iter::from_fn(move || {
        let s = rest?;
        let Some(i) = s.find(['\r', '\n']) else { rest = None; return Some(s) };
        rest = Some(s[i..].strip_prefix("\r\n").unwrap_or(&s[i + 1..]));
        Some(&s[..i])
    })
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
        Text { lines, x: 0, y: 0, end: if dos * 2 > ends { End::CrLf } else { End::Lf }, changed: false, mark: None, undo: None }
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
        if self.span().is_some() { return self.cost_of(match e { Edit::Type(_) => "four", Edit::Enter => "\n", _ => "" }, heap); }
        let l = &self.lines[self.y];
        let more = |l: &Line, n: usize| if l.text.len() + n > l.text.capacity() { heap((l.text.capacity() * 2).max(l.text.len() + n).max(8)) } else { 0 };
        match e {
            Edit::Type(c) => more(l, c.len_utf8()),
            Edit::Enter => heap(l.text.capacity()) + if self.lines.len() == self.lines.capacity() { heap(self.lines.capacity().max(4) * 2 * size_of::<Line>()) } else { 0 },
            Edit::Back if self.x == 0 && self.y > 0 => more(&self.lines[self.y - 1], l.text.len()),
            Edit::Delete if self.y + 1 < self.lines.len() && self.x == self.width() => more(l, self.lines[self.y + 1].text.len()),
            _ => 0,
        }
    }
    /// The number of characters in the line the cursor is in.
    fn width(&self) -> usize { self.lines[self.y].text.chars().count() }
    /// Makes one line of this one and the next. The end between them goes, the next one's stays.
    fn join(&mut self, y: usize) { let l = self.lines.remove(y + 1); self.lines[y].text += &l.text; self.lines[y].end = l.end; }
    /// What is selected, from its first place to the one after its last.
    pub fn span(&self) -> Option<(Place, Place)> { let (a, b) = (self.mark?, (self.y, self.x)); (a != b).then_some((a.min(b), a.max(b))) }
    /// The pieces of it, a line each.
    fn chosen_lines(&self) -> impl Iterator<Item = &str> {
        let (a, b) = self.span().unwrap_or(((0, 0), (0, 0)));
        self.lines[a.0..=b.0].iter().enumerate().map(move |(i, l)| { let to = if a.0 + i == b.0 { at(&l.text, b.1) } else { l.text.len() }; &l.text[if i == 0 { at(&l.text, a.1) } else { 0 }..to] })
    }
    /// How many bytes `selected` gives.
    pub fn chosen(&self) -> usize { self.chosen_lines().map(|l| l.len() + 1).sum::<usize>() - 1 }
    pub fn selected(&self) -> String {
        let mut s = String::with_capacity(self.chosen() + 1);
        for l in self.chosen_lines() { s.push_str(l); s.push('\n'); }
        s.pop();
        s
    }
    /// Before the cursor moves: with Shift down it takes the end of the selection along.
    pub fn begin(&mut self, shift: bool) { if !shift { self.mark = None; } else if self.mark.is_none() { self.mark = Some((self.y, self.x)); } }
    pub fn all(&mut self) { self.mark = Some((0, 0)); self.y = self.lines.len() - 1; self.x = self.width(); }
    /// Selects the word the cursor is in, or the spaces or signs there.
    pub fn word(&mut self) {
        let kind = |c: char| if c.is_alphanumeric() || c == '_' { 0 } else if c.is_whitespace() { 1 } else { 2 };
        let l = &self.lines[self.y].text;
        self.mark = None;
        let Some(k) = l.chars().nth(self.x).or(l.chars().last()).map(kind) else { return };
        let (mut from, mut to) = (0, 0);
        for (i, c) in l.chars().enumerate() { if kind(c) == k { to = i + 1; } else if i < self.x { from = i + 1; } else { break; } }
        (self.mark, self.x) = (Some((self.y, from)), to);
    }
    /// The memory that putting this in place of what is selected may take, with the way back.
    pub fn cost_of(&self, s: &str, heap: fn(usize) -> u64) -> u64 {
        let (a, b) = self.span().unwrap_or(((self.y, self.x), (self.y, self.x)));
        let n = breaks(s) + 1;
        parts(s).map(|p| heap(p.len())).sum::<u64>() + heap(n * size_of::<Line>()) + heap((b.0 - a.0 + 1) * size_of::<Line>()) + heap((self.lines.len() + n).max(self.lines.capacity().max(2) * 2) * size_of::<Line>()) + 4 * self.least(heap) + 4 * heap(2 * s.len().max(4))
    }
    /// The memory that only taking out what is selected may take, without a way back.
    pub fn least(&self, heap: fn(usize) -> u64) -> u64 { let (a, b) = self.span().unwrap_or(((self.y, 0), (self.y, 0))); let (a, b) = (&self.lines[a.0].text, &self.lines[b.0].text); heap((2 * a.capacity()).max(a.len() + b.len()).max(8)) }
    /// How long the file can be when this is in place of what is selected.
    pub fn would_be(&self, s: &str) -> usize { self.len() + s.len() + breaks(s) - self.chosen() }
    /// Takes out what lies between two places, and gives it back if it is to be kept.
    fn take(&mut self, a: Place, b: Place, keep: bool) -> Vec<Line> {
        let (i, j) = (at(&self.lines[a.0].text, a.1), at(&self.lines[b.0].text, b.1));
        let mut out = Vec::new();
        if a.0 == b.0 {
            if keep { out.reserve_exact(1); out.push(Line { text: self.lines[a.0].text[i..j].into(), end: End::None }); }
            self.lines[a.0].text.drain(i..j);
            return out;
        }
        if keep { out.reserve_exact(b.0 - a.0 + 1); out.push(Line { text: self.lines[a.0].text[i..].into(), end: self.lines[a.0].end }); }
        let (head, rest) = self.lines.split_at_mut(b.0);
        head[a.0].text.truncate(i);
        head[a.0].text.push_str(&rest[0].text[j..]);
        head[a.0].end = rest[0].end;
        rest[0].text.truncate(j);
        rest[0].end = End::None;
        let lines = self.lines.drain(a.0 + 1..=b.0);
        if keep { out.extend(lines); }
        out
    }
    /// Puts pieces in, of which only the last has no end. Says where they end.
    fn insert(&mut self, a: Place, mut v: Vec<Line>) -> Place {
        let l = &mut self.lines[a.0];
        let i = at(&l.text, a.1);
        let Some(mut last) = v.pop() else { return a };
        let x = last.text.chars().count();
        if v.is_empty() { l.text.insert_str(i, &last.text); return (a.0, a.1 + x); }
        last.text.push_str(&l.text[i..]);
        last.end = l.end;
        l.text.truncate(i);
        let first = v.remove(0);
        l.text.push_str(&first.text);
        l.end = first.end;
        v.push(last);
        let y = a.0 + v.len();
        self.lines.splice(a.0 + 1..a.0 + 1, v);
        (y, x)
    }
    /// Puts a text in place of what is selected, or where the cursor is. `keep`: `back` can undo it.
    pub fn replace(&mut self, s: &str, keep: bool) {
        let (a, b) = self.span().unwrap_or(((self.y, self.x), (self.y, self.x)));
        let out = self.take(a, b, keep);
        let mut v = Vec::new();
        // Taking out has to work when there is hardly any memory.
        if !s.is_empty() { v.reserve_exact(breaks(s) + 1); }
        for p in parts(s).take(v.capacity()) { v.push(Line { text: p.into(), end: self.end }); }
        if let Some(l) = v.last_mut() { l.end = End::None; }
        let to = self.insert(a, v);
        (self.y, self.x) = to;
        self.mark = None;
        self.changed |= a != b || !s.is_empty();
        self.undo = keep.then_some(Undo { from: a, to, out });
    }
    /// The memory `back` may take.
    pub fn cost_back(&self, heap: fn(usize) -> u64) -> u64 {
        let Some(u) = &self.undo else { return 0 };
        let (l, m) = (&self.lines[u.from.0].text, &self.lines[u.to.0].text);
        let ends = (2 * l.capacity()).max(l.len() + m.len() + u.out.iter().take(1).chain(u.out.last()).map(|l| 2 * l.text.capacity()).sum::<usize>()).max(8);
        3 * heap(2 * ends) + 2 * heap((self.lines.len() + u.out.len()).max(self.lines.capacity().max(2) * 2) * size_of::<Line>())
    }
    /// Undoes the last `replace`, and what was typed right behind it. What comes back is selected.
    pub fn back(&mut self) {
        let Some(u) = self.undo.take() else { return };
        self.take(u.from, u.to, false);
        (self.y, self.x) = self.insert(u.from, u.out);
        self.mark = Some(u.from);
        self.changed = true;
    }
    pub fn edit(&mut self, e: Edit) {
        let mut b = [0; 4];
        if self.span().is_some() { return self.replace(match e { Edit::Type(c) => c.encode_utf8(&mut b), Edit::Enter => "\n", _ => "" }, true); }
        self.mark = None;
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
        // Anywhere else, the places in it aren't right any more.
        let now = (self.y, self.x);
        if let Some(u) = &mut self.undo { if u.to == (y, x) && (matches!(e, Edit::Type(_) | Edit::Enter) || e == Edit::Back && u.from < u.to) { u.to = now; } else { self.undo = None; } }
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
