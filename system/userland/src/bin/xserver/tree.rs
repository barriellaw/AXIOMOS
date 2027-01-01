//! The X11 server's core: programs and what they own, windows inside windows, names and properties, and the table of
//! requests. It knows no sockets and no AXIOM: `Desktop` is all it asks for, so tests can run it anywhere. A program never
//! gets at another's windows, pictures or keys. Only a process that a program started may draw in that one's window: see `near`.
use std::{cell::Cell, collections::{BTreeMap, HashMap, HashSet, VecDeque}, rc::Rc};
use crate::{clip::Copied, draw::*, input::*, proto::*};

/// What the desktop does for windows without a parent. `menu` is the window it belongs to and the place in it.
pub trait Desktop {
    fn create(&mut self, title: &str, w: u16, h: u16, menu: Option<(u64, i32, i32)>) -> Option<u64>;
    /// Says for which process a window is. A box in which that one, or what it started, asks for a file then belongs to it.
    fn is_for(&mut self, win: u64, process: i32);
    /// Brings a window in front of all others, also one that was put away.
    fn raise(&mut self, win: u64);
    fn size(&mut self, win: u64, w: u16, h: u16) -> bool;
    fn paint(&mut self, win: u64, px: &[u32]);
    fn title(&mut self, win: u64, t: &str);
    fn close(&mut self, win: u64);
    /// AXIOM's clipboard: how often it has changed, and how long its text is.
    fn copied(&mut self) -> (u64, usize);
    fn text(&mut self) -> Option<String>;
    /// Puts a text there and gives the new count. None: there is no room for it.
    fn copy(&mut self, text: &str) -> Option<u64>;
    /// A process, the one that started it, the one that started that, and so on: `MAKERS` at most.
    fn makers(&self, process: i32) -> Vec<i32>;
}

/// How far back it is looked who started a program.
pub const MAKERS: usize = 16;

// ---- limits, because programs are not trusted ----
const PROGRAMS: usize = 64;
const THINGS: usize = 4096;
const LARGEST: i32 = 16384;
const PICTURES: (usize, usize) = (64 << 20, 256 << 20);
const PROPERTIES: (usize, usize) = (4 << 20, 64 << 20);
/// Names one program may have made, and as much again for those of others that it has looked at.
const NAMES: usize = 256 << 10;
/// A longer name isn't one.
const LONG_NAME: usize = 4096;
/// A program that lets this much pile up without reading it is let go. Above the second number its requests wait.
const UNREAD: usize = 16 << 20;
const FULL: usize = 1 << 20;
/// Bytes to and from programs that may lie here, for all of them together.
const HELD: usize = 128 << 20;
/// How many pixels are drawn for a program before others get their turn.
const TURN: u64 = 1 << 25;
/// What looking up a window costs, counted in pixels.
const STEP: u64 = 16;

// What windows can be told about, as bits of their masks.
pub const ON_STRUCTURE: u32 = 1 << 17;
pub const ON_CHILDREN: u32 = 1 << 19;
const ON_EXPOSE: u32 = 1 << 15;
pub const ON_PROPERTY: u32 = 1 << 22;
/// Marks the pixels of a window's border in the map of owners.
const BORDER: u32 = 1 << 31;

#[derive(Clone)]
pub enum Fill { None, Parent, Pixel(u32), Tile(Pix) }
pub struct Prop { pub kind: u32, pub format: u8, pub data: Vec<u8>, /** Who wrote it last. */ pub by: u32, cost: Option<Charge> }
/// A name with a number. `used` has a bit for each program that knows it; without any it goes, unless it is the server's own.
struct Atom { name: Rc<str>, used: u64, own: bool }
/// A window the desktop shows: its pixels and which window each of them belongs to.
pub struct Top { pub desk: u64, /** For a menu, the window with a frame it belongs to. */ pub of: Option<u32>, face: Picture, owner: Vec<u32>, _cost: Charge, dirty: bool, stale: bool }
pub struct Window {
    pub parent: u32, /** From the lowest to the topmost. */ pub kids: Vec<u32>, pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub border: i32, pub only_input: bool, pub mapped: bool, pub menu: bool,
    back: Fill, edge: Fill, gravity: u8, bit_gravity: u8, pub mask: u32, pub stops: u32, pub props: BTreeMap<u32, Prop>, pub top: Option<Top>,
}
pub enum What { Window(Box<Window>), Picture(Pix), Gc(Box<Gc>), Font, Cursor, Colours }
pub struct Thing { pub owner: u32, pub what: What }
pub struct Client {
    pub up: bool, big: bool, input: Vec<u8>, pub seq: u16, pub out: VecDeque<u8>, pub over: bool, pictures: Meter, texts: Meter, things: usize, names: usize, looked: usize,
    /// Its own view of the root window's properties, and what it wants to hear about that window.
    root: BTreeMap<u32, Prop>, pub root_mask: u32, /** Where the pointer was when it last heard of it. */ pub pointer: (i32, i32),
    /// When it was asked to close a window, and whether it said anything since.
    pub asked: Option<u32>, pub heard: bool, pub grab: Option<Grab>, pub keys: Option<Grab>, /** The keys it holds down, one bit each. */ pub down: [u8; 32], pub waits: Vec<Passive>,
    /// What it wants to hear through XInput: for a window of its own or the root, and a device, a bit for each kind of event.
    pub chosen: BTreeMap<(u32, u16), u32>,
    /// Whether it was ever asked for what it copied, and then whether it wants to know when that has been read. And when it last closed a window.
    pub copies: Option<bool>, pub closed: Option<u32>, /** What it knows of the keyboard through XKEYBOARD. */ pub keys_of: crate::xkb::Keys, /** The number of its process, 0 when nobody knows, and those that started it, once somebody wanted to know. */ pub process: i32, makers: std::cell::OnceCell<Vec<i32>>, /** The windows whose size it hears of through Present, by the numbers it gave. */ pub shows: BTreeMap<u32, u32>,
}
pub struct Server<D: Desktop> {
    /// How large a window can be and still be seen whole. Those that lie in no other and don't place themselves get no larger, unless they say that they must be.
    pub space: (i32, i32),
    pub desk: D, pub screen: (u16, u16), font: Rc<Font>, pub clients: Vec<Option<Client>>, pub things: HashMap<u32, Thing>, atoms: Vec<Option<Atom>>, free: VecDeque<u32>, numbers: HashMap<Rc<str>, u32>,
    pictures: Meter, texts: Meter, pub now: u32, pub input: Input, pub clip: Copied, work: u64, /** Windows looked at since the work was last counted. */ steps: Cell<u64>, placed: i32, dropped: Vec<u32>,
    /// What to tell whoever runs the server, each once.
    pub log: Vec<String>, said: HashSet<String>,
}
/// The names that have numbers from the start, from 1.
const KNOWN: &str = "PRIMARY SECONDARY ARC ATOM BITMAP CARDINAL COLORMAP CURSOR CUT_BUFFER0 CUT_BUFFER1 CUT_BUFFER2 CUT_BUFFER3 CUT_BUFFER4 CUT_BUFFER5 CUT_BUFFER6 CUT_BUFFER7 DRAWABLE FONT INTEGER PIXMAP POINT RECTANGLE RESOURCE_MANAGER RGB_COLOR_MAP RGB_BEST_MAP RGB_BLUE_MAP RGB_DEFAULT_MAP RGB_GRAY_MAP RGB_GREEN_MAP RGB_RED_MAP STRING VISUALID WINDOW WM_COMMAND WM_HINTS WM_CLIENT_MACHINE WM_ICON_NAME WM_ICON_SIZE WM_NAME WM_NORMAL_HINTS WM_SIZE_HINTS WM_ZOOM_HINTS MIN_SPACE NORM_SPACE MAX_SPACE END_SPACE SUPERSCRIPT_X SUPERSCRIPT_Y SUBSCRIPT_X SUBSCRIPT_Y UNDERLINE_POSITION UNDERLINE_THICKNESS STRIKEOUT_ASCENT STRIKEOUT_DESCENT ITALIC_ANGLE X_HEIGHT QUAD_WIDTH WEIGHT POINT_SIZE RESOLUTION COPYRIGHT NOTICE FONT_NAME FAMILY_NAME FULL_NAME CAP_HEIGHT WM_CLASS WM_TRANSIENT_FOR";
/// More that the server itself uses.
const OWN: &str = "_NET_SUPPORTED _NET_SUPPORTING_WM_CHECK _NET_WM_NAME _NET_WM_WINDOW_TYPE UTF8_STRING WM_STATE WM_PROTOCOLS WM_DELETE_WINDOW WM_TAKE_FOCUS MULTIPLE INCR CLIPBOARD TARGETS TIMESTAMP TEXT text/plain text/plain;charset=utf-8 x-kde-passwordManagerHint";
const ATOM_WINDOW: u32 = 33;
pub const WM_HINTS: u32 = 35;
const WM_NAME: u32 = 39;
const WM_NORMAL_HINTS: u32 = 40;
const WM_TRANSIENT_FOR: u32 = 68;
/// The font's full name.
const FONT_FULL: &str = "-axiom-fixed-medium-r-normal--18-180-72-72-c-90-iso8859-1";

/// How long the request at the start of these bytes is: none if that isn't known yet. The second is where its body begins.
/// `big`: a length of 0 means that a larger number follows, which a program has to ask for first.
fn length(b: &[u8], big: bool) -> Option<(usize, usize)> {
    let h = b.first_chunk::<4>()?;
    let n = u16::from_le_bytes([h[2], h[3]]) as usize * 4;
    if n > 0 || !big { return Some((n, 4)); }
    let l = b.get(4..8)?;
    Some((u32::from_le_bytes([l[0], l[1], l[2], l[3]]) as usize * 4, 8))
}

impl<D: Desktop> Server<D> {
    pub fn new(desk: D, screen: (u16, u16), font: &'static [u8]) -> Self {
        let none = Window { parent: 0, kids: vec![], x: 0, y: 0, w: screen.0 as i32, h: screen.1 as i32, border: 0, only_input: false, mapped: true, menu: false, back: Fill::None, edge: Fill::None, gravity: 1, bit_gravity: 0, mask: 0, stops: 0, props: BTreeMap::new(), top: None };
        let mut s = Server {
            desk, screen, space: (LARGEST, LARGEST), font: Rc::new(Font::new(font)), clients: (0..PROGRAMS).map(|_| None).collect(), things: HashMap::new(), atoms: vec![], free: VecDeque::new(), numbers: HashMap::new(),
            pictures: Meter::new(PICTURES.0, PICTURES.1), texts: Meter::new(PROPERTIES.0, PROPERTIES.1), now: 1, input: Input::default(), clip: Copied::default(), work: 0, steps: Cell::new(0), placed: 0, dropped: vec![], log: vec![], said: HashSet::new(),
        };
        s.things.insert(ROOT, Thing { owner: !0, what: What::Window(Box::new(none)) });
        s.things.insert(COLOURS, Thing { owner: !0, what: What::Colours });
        let copier = Window { parent: ROOT, kids: vec![], x: 0, y: 0, w: 1, h: 1, border: 0, only_input: true, mapped: false, menu: false, back: Fill::None, edge: Fill::None, gravity: 1, bit_gravity: 0, mask: 0, stops: 0, props: BTreeMap::new(), top: None };
        s.things.insert(COPIER, Thing { owner: !0, what: What::Window(Box::new(copier)) });
        for n in KNOWN.split(' ').chain(OWN.split(' ')) { s.atom(n.as_bytes()); }
        s
    }
    pub fn connect(&mut self) -> Option<u32> {
        let who = self.clients.iter().position(|c| c.is_none())?;
        let mut c = Client { process: 0, makers: Default::default(), up: false, big: false, input: vec![], seq: 0, out: VecDeque::new(), over: false, pictures: self.pictures.another(), texts: self.texts.another(), things: 0, names: 0, looked: 0, root: BTreeMap::new(), root_mask: 0, pointer: (0, 0), asked: None, heard: true, grab: None, keys: None, down: [0; 32], waits: vec![], chosen: BTreeMap::new(), copies: None, closed: None, keys_of: Default::default(), shows: BTreeMap::new() };
        // Programs look here for what the window manager does. There is a window that stands for it.
        let list: Vec<u8> = ["_NET_SUPPORTED", "_NET_SUPPORTING_WM_CHECK", "_NET_WM_NAME", "_NET_WM_WINDOW_TYPE"].iter().flat_map(|n| self.atom(n.as_bytes()).to_le_bytes()).collect();
        let (all, check, name, text) = (self.atom(b"_NET_SUPPORTED"), self.atom(b"_NET_SUPPORTING_WM_CHECK"), self.atom(b"_NET_WM_NAME"), self.atom(b"UTF8_STRING"));
        for (n, kind, format, data) in [(all, ATOM_ATOM, 32, list), (check, ATOM_WINDOW, 32, MANAGER.to_le_bytes().to_vec()), (name, text, 8, b"AXIOM".to_vec())] { c.root.insert(n, Prop { kind, format, data, by: !0, cost: None }); }
        self.clients[who] = Some(c);
        Some(who as u32)
    }
    pub fn client(&mut self, who: u32) -> Option<&mut Client> { self.clients.get_mut(who as usize)?.as_mut() }
    pub fn output(&mut self, who: u32) -> &mut VecDeque<u8> { &mut self.clients[who as usize].as_mut().expect("a program that is there").out }
    /// Whether a program has requests here that wait for their turn, and whether more of them should be read.
    pub fn busy(&self, who: u32) -> (bool, bool) {
        let Some(Some(c)) = self.clients.get(who as usize) else { return (false, false) };
        let whole = c.up && length(&c.input, c.big).is_some_and(|(n, _)| c.input.len() >= n);
        (whole && c.out.len() < FULL, !whole && c.out.len() < FULL)
    }
    /// Takes in what a program sent. False: it is let go, once it has been given what waits for it.
    pub fn feed(&mut self, who: u32, bytes: &[u8]) -> bool {
        // When there is too much of it, the one with the most of it goes, not whoever comes next.
        let held = |c: &Client| c.input.capacity() + c.out.capacity();
        if self.clients.iter().flatten().map(held).sum::<usize>() + bytes.len() > HELD && let Some(c) = self.clients.iter_mut().flatten().max_by_key(|c| held(c)) { c.over = true; (c.input, c.out) = (vec![], VecDeque::new()); }
        let base = (who + 1) * RANGE;
        let screen = self.screen;
        let Some(c) = self.client(who) else { return false };
        if c.over || c.input.try_reserve(bytes.len()).is_err() { return false; }
        c.input.extend_from_slice(bytes);
        if !c.up {
            match hello(&c.input) {
                Hello::More => return true,
                Hello::No(why) => { c.out.extend(why); return false; }
                Hello::Yes(n) => { c.input.drain(..n); c.up = true; c.out.extend(welcome(base, screen)); }
            }
        }
        // The bytes are taken out for as long as they are looked at.
        let input = std::mem::take(&mut c.input);
        let (mut at, mut spent, mut alive) = (0, 0, true);
        while let Some((n, body)) = length(&input[at..], self.client(who).is_some_and(|c| c.big)) {
            if n > LONGEST { alive = false; break; }
            if input.len() - at < n.max(body) || spent > TURN { break; }
            let Some(c) = self.client(who) else { return false };
            if c.out.len() >= FULL { break; }
            c.seq = c.seq.wrapping_add(1);
            c.heard = true;
            // A length of nothing at all still uses up the four bytes it stands in.
            let whole = &input[at..at + if n == 0 { 4 } else { n }];
            at += whole.len();
            let (op, d) = (whole[0], whole[1]);
            (self.work, _) = (0, self.steps.take());
            let r = match whole.get(body..) { Some(b) if n >= body => self.request(who, op, d, R(b)), _ => Err((LENGTH, 0)) };
            spent += self.work + self.steps.take() * STEP + 1000;
            match r {
                Ok(()) => {}
                Err(TIRED) => { self.say(format!("a program asked for more drawing at once than there is time for (request {op}) and was let go")); alive = false; break; }
                Err(e) => { let minor = if op >= BIG { d as u16 } else { 0 }; self.tell(who, error(e, op, minor)); }
            }
            if self.client(who).is_none_or(|c| c.over) { alive = false; break; }
        }
        if let Some(c) = self.client(who) { c.input = input; c.input.drain(..at); if c.input.is_empty() { c.input.shrink_to(1 << 16); } }
        alive
    }
    /// A program has ended or was let go: everything of it goes.
    pub fn gone(&mut self, who: u32) {
        if self.client(who).is_none() { return; }
        if self.clients[who as usize].take().is_some_and(|c| c.names + c.looked > 0) {
            for (i, a) in self.atoms.iter_mut().enumerate() {
                let Some(e) = a else { continue };
                e.used &= !(1 << who);
                if e.used == 0 && !e.own { self.numbers.remove(&e.name); *a = None; self.free.push_back(i as u32); }
            }
        }
        let mut ids = vec![];
        self.things.retain(|_, t| { if t.owner != who { return true; } if let What::Window(w) = &t.what && let Some(t) = &w.top { ids.push(t.desk); } false });
        for d in ids { self.desk.close(d); }
        let things = &self.things;
        let left: HashSet<u32> = things.keys().copied().collect();
        if let Some(r) = self.window_mut(ROOT) { r.kids.retain(|k| left.contains(k)); }
        let had = self.input.forget(who, &left, self.now);
        self.left(who, had, 2);
    }
    /// Programs the server itself ended, to be told by closing their connection.
    pub fn dropped(&mut self) -> Vec<u32> {
        for (i, c) in self.clients.iter().enumerate() { if c.as_ref().is_some_and(|c| c.over) && !self.dropped.contains(&(i as u32)) { self.dropped.push(i as u32); } }
        std::mem::take(&mut self.dropped)
    }
    /// The time in milliseconds, which is never 0: that means "now" to programs.
    pub fn tick(&mut self, now: u32) { self.now = now.max(1); self.check(); }
    /// Hands each window that changed to the desktop, once.
    pub fn flush(&mut self) {
        let tops: Vec<u32> = self.window(ROOT).map(|r| r.kids.clone()).unwrap_or_default();
        for id in tops {
            self.work = 0;
            if self.settle(id).is_err() { let who = self.owner(id); if let Some(c) = self.client(who) { c.over = true; } continue; }
            if let Some(Thing { what: What::Window(w), .. }) = self.things.get_mut(&id) && let Some(t) = &mut w.top && std::mem::take(&mut t.dirty) { self.desk.paint(t.desk, &t.face.px); }
        }
    }
    pub fn say(&mut self, what: String) { if self.said.len() < 1000 && self.said.insert(what.clone()) { self.log.push(what); } }
    /// The most any program uses for pictures, what all use together, and the same for properties.
    pub fn used(&self) -> [(usize, usize); 2] {
        let most = |f: fn(&Client) -> &Meter| self.clients.iter().flatten().map(|c| f(c).used().0).max().unwrap_or(0);
        [(most(|c| &c.pictures), self.pictures.used().1), (most(|c| &c.texts), self.texts.used().1)]
    }

    // ---- telling programs ----
    fn put(&mut self, who: u32, b: &[u8]) {
        let Some(c) = self.client(who) else { return };
        if c.out.len() > UNREAD || c.out.try_reserve(b.len()).is_err() { c.over = true; }
        if !c.over { c.out.extend(b); }
    }
    pub fn tell(&mut self, who: u32, mut e: [u8; 32]) {
        let Some(c) = self.client(who) else { return };
        e[2..4].copy_from_slice(&c.seq.to_le_bytes());
        self.put(who, &e);
    }
    pub fn answer(&mut self, who: u32, mut v: Vec<u8>) -> Res {
        let Some(c) = self.client(who) else { return Ok(()) };
        v[2..4].copy_from_slice(&c.seq.to_le_bytes());
        self.put(who, &v);
        Ok(())
    }
    /// Tells a window's program about it, and then again as news of the parent's child. `e` gets the window it is reported to.
    pub fn notify(&mut self, id: u32, e: impl Fn(u32) -> [u8; 32]) {
        let who = self.owner(id);
        let Some(w) = self.window(id) else { return };
        let (own, parent) = (w.mask & ON_STRUCTURE != 0, w.parent);
        if own { self.tell(who, e(id)); }
        if self.mask(who, parent) & ON_CHILDREN != 0 { self.tell(who, e(parent)); }
    }
    /// What a program wants to be told about a window of its own, or the root.
    pub fn mask(&mut self, who: u32, id: u32) -> u32 { if id == ROOT { self.client(who).map_or(0, |c| c.root_mask) } else { self.window(id).map_or(0, |w| w.mask) } }

    /// Adds to the work of a request, in windows looked at.
    pub fn costs(&self, n: u64) { self.steps.set(self.steps.get() + n); }

    // ---- finding things ----
    pub fn window(&self, id: u32) -> Option<&Window> { self.steps.set(self.steps.get() + 1); match self.things.get(&id) { Some(Thing { what: What::Window(w), .. }) => Some(w), _ => None } }
    pub fn window_mut(&mut self, id: u32) -> Option<&mut Window> { match self.things.get_mut(&id) { Some(Thing { what: What::Window(w), .. }) => Some(w), _ => None } }
    pub fn owner(&self, id: u32) -> u32 { self.things.get(&id).map_or(!0, |t| t.owner) }
    /// A window this program may ask about: its own or the root.
    pub fn mine(&self, who: u32, id: u32) -> Res<&Window> { self.window(id).filter(|_| id == ROOT || self.owner(id) == who).ok_or((WINDOW, id)) }
    /// One it may change.
    fn own(&mut self, who: u32, id: u32) -> Res<&mut Window> { if self.owner(id) != who { return Err((WINDOW, id)); } self.window_mut(id).ok_or((WINDOW, id)) }
    fn gc(&self, who: u32, id: u32) -> Res<Gc> { match self.things.get(&id) { Some(Thing { owner, what: What::Gc(g) }) if *owner == who => Ok((**g).clone()), _ => Err((CONTEXT, id)) } }
    fn pix(&self, who: u32, id: u32) -> Res<Pix> { match self.things.get(&id) { Some(Thing { owner, what: What::Picture(p) }) if *owner == who => Ok(p.clone()), _ => Err((PIXMAP, id)) } }
    /// Whether a window is another connection's of the same program: its own process has it, or one that started it. Browsers draw from a process of
    /// their own. It may look at the size of such a window and draw in it, and nothing else.
    fn near(&self, who: u32, id: u32) -> bool {
        let owner = self.owner(id);
        if id == ROOT || owner == who || self.window(id).is_none() { return false; }
        let (Some(Some(c)), Some(Some(o))) = (self.clients.get(who as usize), self.clients.get(owner as usize)) else { return false };
        // Asking costs a look at every program there is, so a connection asks once. No number is ever given out again.
        c.process != 0 && o.process != 0 && c.makers.get_or_init(|| self.desk.makers(c.process)).contains(&o.process)
    }
    /// The same as `drawable`, for what is drawn on.
    fn paper(&self, who: u32, id: u32) -> Res<(i32, i32, u8)> {
        if !self.near(who, id) { return self.drawable(who, id); }
        self.window(id).filter(|w| !w.only_input).map(|w| (w.w, w.h, 24)).ok_or((MATCH, id))
    }
    /// Width, height and depth of a window or a picture.
    fn drawable(&self, who: u32, id: u32) -> Res<(i32, i32, u8)> {
        if let Ok(p) = self.pix(who, id) { let p = p.borrow(); return Ok((p.w, p.h, p.depth)); }
        let w = self.mine(who, id).map_err(|_| (DRAWABLE, id))?;
        if w.only_input { return Err((MATCH, id)); }
        Ok((w.w, w.h, 24))
    }
    fn add(&mut self, who: u32, id: u32, what: What) -> Res {
        if id & !(RANGE - 1) != (who + 1) * RANGE || self.things.contains_key(&id) { return Err((CHOICE, id)); }
        let c = self.client(who).ok_or((ALLOC, id))?;
        if c.things >= THINGS { return Err((ALLOC, id)); }
        c.things += 1;
        self.things.insert(id, Thing { owner: who, what });
        Ok(())
    }
    fn remove(&mut self, who: u32, id: u32, code: u8, is: fn(&What) -> bool) -> Res {
        if !self.things.get(&id).is_some_and(|t| t.owner == who && is(&t.what)) { return Err((code, id)); }
        self.things.remove(&id);
        if let Some(c) = self.client(who) { c.things -= 1; }
        Ok(())
    }
    /// The number of a name that the server uses or gives in an answer. It is the server's own from then on, also when a program made it first,
    /// or it would go with that program, and its number to a name of somebody else's choice.
    pub fn atom(&mut self, n: &[u8]) -> u32 { let s: String = n.iter().map(|b| *b as char).collect(); if let Some(a) = self.numbers.get(&s[..]).copied() { if let Some(e) = self.entry(a) { e.own = true; } return a; } self.name(s.into(), true) }
    fn name(&mut self, name: Rc<str>, own: bool) -> u32 {
        let new = Some(Atom { name: name.clone(), used: 0, own });
        let i = match self.free.pop_front() { Some(i) => { self.atoms[i as usize] = new; i } None => { self.atoms.push(new); self.atoms.len() as u32 - 1 } };
        self.numbers.insert(name, i + 1);
        i + 1
    }
    fn entry(&mut self, a: u32) -> Option<&mut Atom> { self.atoms.get_mut((a as usize).checked_sub(1)?)?.as_mut() }
    /// A name's number is right, and this program uses it from now on.
    pub fn known(&mut self, who: u32, a: u32) -> Res {
        let e = self.entry(a).ok_or((ATOM, a))?;
        if e.own || e.used >> who & 1 == 1 { return Ok(()); }
        let n = e.name.len() + 64;
        let c = self.client(who).ok_or((ATOM, a))?;
        // Others choose which names it gets to see, so these never cost it an error or what it may make itself. Beyond the
        // limit a name simply isn't kept for it once the program that made it is gone.
        if c.looked + n > NAMES { return Ok(()); }
        c.looked += n;
        if let Some(e) = self.entry(a) { e.used |= 1 << who; }
        Ok(())
    }

    /// The number of a name that this program asks for itself, made if there is none yet.
    fn intern(&mut self, who: u32, s: String) -> Res<u32> {
        let had = self.numbers.get(&s[..]).copied();
        if let Some(a) = had && let Some(e) = self.entry(a) && (e.own || e.used >> who & 1 == 1) { return Ok(a); }
        let n = s.len() + 64;
        let c = self.client(who).ok_or((ALLOC, 0))?;
        if c.names + n > NAMES || s.len() > LONG_NAME { return Err((ALLOC, 0)); }
        c.names += n;
        let a = match had { Some(a) => a, None => self.name(s.into(), false) };
        if let Some(e) = self.entry(a) { e.used |= 1 << who; }
        Ok(a)
    }

    // ---- where windows are ----
    /// The window without a parent this one is in, where this one begins in it, and whether all from here up are shown.
    pub fn place(&self, id: u32) -> Option<(u32, i32, i32, bool)> {
        let (mut id, mut x, mut y, mut shown) = (id, 0, 0, true);
        loop {
            let w = self.window(id)?;
            shown &= w.mapped;
            if w.parent == ROOT { return Some((id, x, y, shown)); }
            if w.parent == 0 { return None; }
            (x, y, id) = (x + w.x + w.border, y + w.y + w.border, w.parent);
        }
    }
    /// Where a window begins on the screen. The desktop doesn't say where a window really is, so this is a place made up for it.
    pub fn on_screen(&self, id: u32) -> (i32, i32) { self.place(id).and_then(|(t, x, y, _)| self.window(t).map(|t| (x + t.x + t.border, y + t.y + t.border))).unwrap_or((0, 0)) }
    /// Whether `up` is `id` or one of the windows it is in.
    pub fn within(&self, id: u32, up: u32) -> bool { let mut id = id; while id != 0 { if id == up { return true; } id = self.window(id).map_or(0, |w| w.parent); } false }
    /// A window and all in it, each before those in it.
    fn family(&self, id: u32) -> Vec<u32> {
        let (mut all, mut i) = (vec![id], 0);
        while let Some(id) = all.get(i) { if let Some(w) = self.window(*id) { all.extend(&w.kids); } i += 1; }
        all
    }
    /// Something about which pixels belong to whom has changed. `again`: also those of this window that stay, because it moved.
    fn unsettle(&mut self, id: u32, again: bool) {
        let Some((top, ..)) = self.place(id) else { return };
        let gone = again.then(|| Family::new(self.family(id).into_iter()));
        self.work += gone.as_ref().map_or(0, |g| g.len() as u64 * 16 + self.window(top).and_then(|w| w.top.as_ref()).map_or(0, |t| t.owner.len() as u64));
        if let Some(t) = self.window_mut(top).and_then(|w| w.top.as_mut()) {
            t.stale = true;
            if let Some(g) = gone { for o in &mut t.owner { if g.has(*o & !BORDER) { *o = 0; } } }
        }
    }
    /// Works out anew which pixel belongs to which window, paints what came into sight, and says so to the program.
    fn settle(&mut self, top: u32) -> Res {
        let Some(w) = self.window(top) else { return Ok(()) };
        let Some(t) = &w.top else { return Ok(()) };
        if !t.stale { return Ok(()); }
        let (tw, th) = (t.face.w, t.face.h);
        // From the topmost to the lowest: whoever has a pixel first keeps it.
        enum Next { Go(u32, i32, i32, Rect), Is(u32, Rect, i32, i32) }
        let whole = Rect::new(0, 0, tw, th);
        let (mut todo, mut list) = (vec![Next::Is(top, whole, 0, 0)], vec![]);
        todo.extend(w.kids.iter().map(|k| Next::Go(*k, 0, 0, whole)));
        while let Some(n) = todo.pop() {
            match n {
                Next::Is(id, r, x, y) => list.push((id, r, x, y)),
                Next::Go(id, ox, oy, clip) => {
                    let Some(w) = self.window(id).filter(|w| w.mapped && !w.only_input) else { continue };
                    let outer = Rect::new(ox + w.x, oy + w.y, w.w + 2 * w.border, w.h + 2 * w.border).and(clip);
                    if outer.empty() { continue; }
                    let (x, y) = (ox + w.x + w.border, oy + w.y + w.border);
                    let inner = Rect::new(x, y, w.w, w.h).and(clip);
                    if w.border > 0 { todo.push(Next::Is(id | BORDER, outer, x, y)); }
                    if inner.empty() { continue; }
                    todo.push(Next::Is(id, inner, x, y));
                    todo.extend(w.kids.iter().map(|k| Next::Go(*k, x, y, inner)));
                }
            }
        }
        self.work += list.len() as u64 * th as u64 + (tw as u64 * th as u64) * 2;
        if self.work > TOO_MUCH { return Err(TIRED); }
        let mut now = room(tw as usize * th as usize, 0u32)?;
        // For each pixel of a row, the next one that is still free, so that windows on top of each other cost no more than one.
        let mut free: Vec<u32> = vec![0; tw as usize + 1];
        for (y, row) in now.chunks_exact_mut(tw as usize).enumerate() {
            for (i, f) in free.iter_mut().enumerate() { *f = i as u32; }
            for (id, r, ..) in &list {
                if (y as i32) < r.y || y as i32 >= r.y + r.h { continue; }
                let mut x = r.x as usize;
                loop {
                    let mut to = x;
                    while free[to] as usize != to { free[to] = free[free[to] as usize]; to = free[to] as usize; }
                    x = to;
                    if x >= (r.x + r.w) as usize { break; }
                    row[x] = *id;
                    free[x] = x as u32 + 1;
                }
            }
        }
        // How each window's bare pixels look.
        // The lowest first, because one that takes its parent's look finds it there already.
        let mut looks: HashMap<u32, (Fill, i32, i32)> = HashMap::new();
        for (id, _, x, y) in list.iter().rev() {
            let up = self.window(*id).filter(|w| matches!(w.back, Fill::Parent)).and_then(|w| looks.get(&w.parent)).cloned();
            looks.insert(*id, up.unwrap_or_else(|| self.look(*id, *x, *y)));
        }
        let Some(t) = self.window_mut(top).and_then(|w| w.top.as_mut()) else { return Ok(()) };
        let mut seen: HashMap<u32, Rect> = HashMap::new();
        for y in 0..th {
            let mut x = 0;
            while x < tw {
                let i = (y * tw + x) as usize;
                let id = now[i];
                if t.owner[i] == id { x += 1; continue; }
                // A run of pixels that all come to the same window.
                let a = x;
                while x < tw && now[(y * tw + x) as usize] == id && t.owner[(y * tw + x) as usize] != id { x += 1; }
                let r = seen.entry(id).or_insert(Rect::new(0, 0, 0, 0));
                *r = r.with(Rect::new(a, y, x - a, 1));
                let run = &mut t.face.px[i..i + (x - a) as usize];
                match looks.get(&id) {
                    Some((Fill::Pixel(p), ..)) => run.fill(*p),
                    Some((Fill::Tile(p), ox, oy)) => { let p = p.borrow(); for (n, d) in run.iter_mut().enumerate() { *d = p.at((a + n as i32 - ox).rem_euclid(p.w), (y - oy).rem_euclid(p.h)).unwrap_or(0); } }
                    _ => {}
                }
            }
        }
        (t.owner, t.stale) = (now, false);
        t.dirty |= !seen.is_empty();
        let who = self.owner(top);
        for (id, _, x, y) in list.iter().rev() {
            if let Some(r) = seen.get(id) && self.window(*id).is_some_and(|w| w.mask & ON_EXPOSE != 0) { self.expose(who, *id, Rect::new(r.x - x, r.y - y, r.w, r.h)); }
        }
        Ok(())
    }
    fn expose(&mut self, who: u32, id: u32, r: Rect) { self.tell(who, event(12, 0, W::default().w(id).h(r.x).h(r.y).h(r.w).h(r.h).h(0))); }
    /// What a window's background or border is made of, and where its pattern begins.
    fn look(&self, id: u32, x: i32, y: i32) -> (Fill, i32, i32) {
        let (mut at, mut x, mut y) = (id & !BORDER, x, y);
        let Some(w) = self.window(at) else { return (Fill::None, 0, 0) };
        if id & BORDER != 0 { return (w.edge.clone(), x, y); }
        // One that takes its parent's takes it with its beginning, too.
        loop {
            let Some(w) = self.window(at) else { return (Fill::None, 0, 0) };
            if !matches!(w.back, Fill::Parent) || w.parent == ROOT { return (if matches!(w.back, Fill::Parent) { Fill::None } else { w.back.clone() }, x, y); }
            (at, x, y) = (w.parent, x - w.x - w.border, y - w.y - w.border);
        }
    }

    // ---- drawing ----
    /// Draws on a window or a picture. On a window that can't be seen nothing happens.
    fn draw(&mut self, who: u32, id: u32, g: &Gc, f: impl FnOnce(&mut Target) -> Res) -> Res {
        let (w, h, depth) = self.paper(who, id)?;
        if depth != g.depth { return Err((MATCH, id)); }
        if let Ok(p) = self.pix(who, id) {
            // Taken out, because the same picture may also be the tile or the mask.
            let mut px = std::mem::take(&mut p.borrow_mut().px);
            let r = f(&mut Target { px: &mut px, stride: w, at: (0, 0), size: (w, h), depth, seen: None, work: &mut self.work });
            p.borrow_mut().px = px;
            return r;
        }
        let Some((top, x, y, true)) = self.place(id) else { return Ok(()) };
        self.settle(top)?;
        let more = g.inside.then(|| Family::new(self.family(id).into_iter().flat_map(|i| [i, i | BORDER])));
        let mut work = self.work;
        let r = match self.window_mut(top).and_then(|w| w.top.as_mut()) {
            Some(t) => { t.dirty = true; f(&mut Target { px: &mut t.face.px, stride: t.face.w, at: (x, y), size: (w, h), depth, seen: Some(Seen::new(&t.owner, id, more)), work: &mut work }) }
            None => Ok(()),
        };
        self.work = work;
        r
    }
    /// The pixels in a part of a drawable, and which of them are really there.
    fn pixels(&mut self, who: u32, id: u32, r: Rect, inside: bool) -> Res<Vec<Option<u32>>> {
        let (w, h, _) = self.drawable(who, id)?;
        let n = r.w as usize * r.h as usize;
        self.work += n as u64;
        if self.work > TOO_MUCH { return Err(TIRED); }
        let mut out = room(n, None)?;
        let whole = Rect::new(0, 0, w, h);
        let from = |f: &dyn Fn(i32, i32) -> Option<u32>, out: &mut Vec<Option<u32>>| for (y, row) in out.chunks_exact_mut((r.w as usize).max(1)).enumerate() { for (x, p) in row.iter_mut().enumerate() { let (x, y) = (r.x + x as i32, r.y + y as i32); if whole.has(x, y) { *p = f(x, y); } } };
        if let Ok(p) = self.pix(who, id) { let p = p.borrow(); from(&|x, y| p.at(x, y), &mut out); return Ok(out); }
        let Some((top, ox, oy, true)) = self.place(id) else { return Ok(out) };
        self.settle(top)?;
        let more = inside.then(|| Family::new(self.family(id).into_iter().flat_map(|i| [i, i | BORDER])));
        if let Some(t) = self.window(top).and_then(|w| w.top.as_ref()) {
            let seen = Seen::new(&t.owner, id, more);
            from(&|x, y| t.face.at(x + ox, y + oy).filter(|_| seen.is(((y + oy) * t.face.w + x + ox) as usize)), &mut out);
        }
        Ok(out)
    }

    // ---- showing and hiding ----
    /// The window with a frame that a window without a parent is, or belongs to.
    pub fn framed(&self, who: u32, id: u32) -> Option<u32> { let t = self.window(id).filter(|_| self.owner(id) == who)?.top.as_ref()?; Some(t.of.unwrap_or(id)) }
    /// The one a menu belongs to: which it says itself, or else the one in front, or else the newest.
    fn belongs(&self, who: u32, id: u32) -> Option<u32> {
        let says = self.window(id)?.props.get(&WM_TRANSIENT_FOR).and_then(|p| p.data.first_chunk::<4>()).and_then(|b| self.place(u32::from_le_bytes(*b)));
        says.and_then(|p| self.framed(who, p.0)).or_else(|| self.framed(who, self.input.front())).or_else(|| self.newest(who))
    }
    /// The newest ordinary window of a program that the desktop shows.
    fn newest(&self, who: u32) -> Option<u32> { self.window(ROOT)?.kids.iter().rev().copied().find(|k| self.owner(*k) == who && self.window(*k).is_some_and(|w| w.top.is_some() && !w.menu)) }
    /// Makes the desktop's window for one without a parent.
    fn open(&mut self, who: u32, id: u32) -> Res {
        let Some(w) = self.window(id) else { return Ok(()) };
        let (ww, wh, menu, at) = (w.w, w.h, w.menu, (w.x + w.border, w.y + w.border));
        let m = self.client(who).ok_or((ALLOC, id))?.pictures.clone();
        self.work += ww as u64 * wh as u64 * 4;
        let face = Picture::new(&m, ww, wh, 24)?;
        let (cost, owner) = (m.take(face.px.len() * 4)?, room(face.px.len(), 0u32)?);
        let of = if menu { self.belongs(who, id) } else { None };
        let place = of.and_then(|o| { let (x, y) = self.on_screen(o); Some((self.window(o)?.top.as_ref()?.desk, at.0 - x, at.1 - y)) });
        let title = self.title(id);
        let desk = self.desk.create(&title, ww as u16, wh as u16, place).ok_or((ALLOC, id))?;
        if let Some(p) = self.client(who).map(|c| c.process).filter(|p| *p > 0) { self.desk.is_for(desk, p); }
        if let Some(w) = self.window_mut(id) { w.top = Some(Top { desk, of, face, owner, _cost: cost, dirty: true, stale: true }); }
        Ok(())
    }
    fn shut(&mut self, id: u32) {
        let Some(t) = self.window_mut(id).and_then(|w| w.top.take()) else { return };
        self.desk.close(t.desk);
        if self.window(id).is_some_and(|w| !w.menu) { let who = self.owner(id); self.closed(who); }
    }
    fn map(&mut self, who: u32, id: u32) -> Res {
        let w = self.own(who, id)?;
        if w.mapped { return Ok(()); }
        let (first, menu) = (w.parent == ROOT && !w.only_input, w.menu);
        if first {
            if !menu {
                let (old, nowhere) = ((w.w, w.h), (w.x, w.y) == (0, 0));
                let new = self.fits(id, old);
                if new != old { let w = self.own(who, id)?; (w.w, w.h) = new; self.follow(id, new.0 - old.0, new.1 - old.1); }
                // One that doesn't care where it is gets a place, so that windows of a program aren't all in the same one. It lies on the screen there: programs keep their menus away from an edge.
                if nowhere { let (n, room) = (self.placed, self.space); self.placed = (n + 1) % 7; let at = |room: i32, long: i32| (100 + n * 26).min(room - long).max(0); let w = self.own(who, id)?; (w.x, w.y) = (at(room.0, new.0), at(room.1, new.1)); }
                if nowhere || new != old { self.configured(id); }
            }
            self.open(who, id)?;
        }
        self.own(who, id)?.mapped = true;
        if first && !menu { let a = self.atom(b"WM_STATE"); let _ = self.change(who, id, a, a, 32, 0, &[1, 0, 0, 0, 0, 0, 0, 0]); }
        self.notify(id, |on| event(19, 0, W::default().w(on).w(id).u8(menu as u8)));
        self.unsettle(id, false);
        if first && !menu { self.focus_on(id); }
        Ok(())
    }
    /// The size a window gets that wants this one: in each direction no more than can be seen, or than it says it needs at least.
    fn fits(&self, id: u32, (w, h): (i32, i32)) -> (i32, i32) {
        let says = self.window(id).and_then(|w| w.props.get(&WM_NORMAL_HINTS)).filter(|p| p.format == 32);
        let n = |i: usize| says.and_then(|p| p.data.get(i * 4..)?.first_chunk::<4>()).map(|b| i32::from_le_bytes(*b));
        // The least size, or else the one it starts from.
        let least = match (n(0).unwrap_or(0), n(6), n(16)) { (f, Some(h), _) if f & 16 != 0 => (n(5).unwrap_or(0), h), (f, _, Some(h)) if f & (16 | 256) == 256 => (n(15).unwrap_or(0), h), _ => (0, 0) };
        (w.min(self.space.0.max(least.0)), h.min(self.space.1.max(least.1)))
    }
    fn unmap(&mut self, who: u32, id: u32) -> Res {
        let w = self.own(who, id)?;
        if !w.mapped { return Ok(()); }
        w.mapped = false;
        self.notify(id, |on| event(18, 0, W::default().w(on).w(id).u8(0)));
        if self.window(id).is_some_and(|w| w.top.is_some()) { self.shut(id); let a = self.atom(b"WM_STATE"); if let Some(w) = self.window_mut(id) { w.props.remove(&a); } }
        else { self.unsettle(id, false); }
        self.hidden(id);
        Ok(())
    }
    fn destroy(&mut self, who: u32, id: u32) -> Res {
        self.unmap(who, id)?;
        let parent = self.own(who, id)?.parent;
        // Those inside first.
        for k in self.family(id).into_iter().rev() {
            self.notify(k, |on| event(17, 0, W::default().w(on).w(k)));
            self.lost(k);
            if self.things.remove(&k).is_some() && let Some(c) = self.client(who) { c.things -= 1; }
        }
        if let Some(p) = self.window_mut(parent) { p.kids.retain(|c| *c != id); }
        Ok(())
    }
    /// Says where a window is and how large.
    fn configured(&mut self, id: u32) {
        let Some(w) = self.window(id) else { return };
        // All that lie beside it are looked at for the one below.
        self.costs(self.window(w.parent).map_or(0, |p| p.kids.len() as u64));
        let below = self.window(w.parent).and_then(|p| p.kids.iter().take_while(|k| **k != id).filter(|k| self.owner(**k) == self.owner(id)).last().copied()).unwrap_or(0);
        let e = (w.x, w.y, w.w, w.h, w.border, w.menu);
        self.notify(id, |on| event(22, 0, W::default().w(on).w(id).w(below).h(e.0).h(e.1).h(e.2).h(e.3).h(e.4).u8(e.5 as u8)));
        self.tell_size(id, (e.0, e.1), (e.2, e.3));
    }
    fn configure(&mut self, who: u32, id: u32, v: &[(u32, u32)]) -> Res {
        let w = self.own(who, id)?;
        let old = (w.x, w.y, w.w, w.h, w.border);
        let mut new = old;
        let (mut next_to, mut order) = (None, None);
        for (bit, v) in v {
            let i = *v as i16 as i32;
            match bit { 0 => new.0 = i, 1 => new.1 = i, 2 => new.2 = (*v & 0xFFFF) as i32, 3 => new.3 = (*v & 0xFFFF) as i32, 4 => new.4 = (*v & 0xFFFF) as i32, 5 => next_to = Some(*v), 6 => order = Some(*v), _ => return Err((VALUE, *v)) }
        }
        if new.2 == 0 || new.3 == 0 { return Err((VALUE, 0)); }
        if new.2.max(new.3) > LARGEST || new.4 > LARGEST { return Err((ALLOC, id)); }
        let (parent, menu, only, shown) = (w.parent, w.menu, w.only_input, w.mapped);
        if only && new.4 != 0 { return Err((MATCH, id)); }
        if let Some(s) = next_to && (order.is_none() || s == id || self.mine(who, s)?.parent != parent) { return Err((MATCH, s)); }
        let mut restacked = false;
        if let Some(how) = order {
            if how > 4 { return Err((VALUE, how)); }
            let Some(p) = self.window_mut(parent) else { return Ok(()) };
            let (at, other) = (p.kids.iter().position(|k| *k == id), next_to.and_then(|s| p.kids.iter().position(|k| *k == s)));
            let Some(at) = at else { return Ok(()) };
            // Above, below, on top if hidden, below if hiding, or the other way round. Whether one hides the other isn't looked at closely.
            let up = match how { 0 => true, 1 => false, 2 => true, 3 => false, _ => at + 1 != p.kids.len() };
            p.kids.remove(at);
            let to = match other { Some(o) => { let o = if o > at { o - 1 } else { o }; if up { o + 1 } else { o } } None => if up { p.kids.len() } else { 0 } };
            p.kids.insert(to.min(p.kids.len()), id);
            restacked = to != at;
        }
        let asked = (new.2, new.3);
        if parent == ROOT && !menu && !only && shown { (new.2, new.3) = self.fits(id, asked); }
        // In front of everything, not only of what this server knows of.
        if order == Some(0) && next_to.is_none() && parent == ROOT && !menu && shown && let Some(desk) = self.window(id).and_then(|w| w.top.as_ref()).map(|t| t.desk) { self.desk.raise(desk); }
        // Whoever asked for more waits to hear what it got. Nothing is drawn for that.
        if new == old && !restacked { if asked != (new.2, new.3) { self.configured(id); } return Ok(()); }
        if new != old {
            let sized = (new.2, new.3) != (old.2, old.3);
            if let Some(desk) = self.window(id).and_then(|w| w.top.as_ref()).map(|t| t.desk) {
                // A menu can't be moved, only made again.
                let moved = menu && (new.0, new.1) != (old.0, old.1);
                if sized && !moved {
                    let m = self.client(who).ok_or((ALLOC, id))?.pictures.clone();
                    self.work += new.2 as u64 * new.3 as u64 * 4;
                    let face = Picture::new(&m, new.2, new.3, 24)?;
                    let (cost, owner) = (m.take(face.px.len() * 4)?, room(face.px.len(), 0u32)?);
                    if !self.desk.size(desk, new.2 as u16, new.3 as u16) { return Err((ALLOC, id)); }
                    if let Some(w) = self.window_mut(id) { let of = w.top.as_ref().and_then(|t| t.of); w.top = Some(Top { desk, of, face, owner, _cost: cost, dirty: true, stale: true }); }
                }
                let w = self.own(who, id)?;
                (w.x, w.y, w.w, w.h, w.border) = new;
                if moved { self.shut(id); self.open(who, id)?; }
            } else {
                self.unsettle(id, true);
                let w = self.own(who, id)?;
                (w.x, w.y, w.w, w.h, w.border) = new;
            }
            if sized { self.follow(id, new.2 - old.2, new.3 - old.3); }
        }
        self.configured(id);
        self.unsettle(id, false);
        Ok(())
    }
    /// Children that keep to a side of their parent move when it gets another size.
    fn follow(&mut self, id: u32, dw: i32, dh: i32) {
        for k in self.window(id).map(|w| w.kids.clone()).unwrap_or_default() {
            let Some(w) = self.window_mut(k) else { continue };
            let g = w.gravity as i32;
            if !(2..=9).contains(&g) { continue; }
            let near = |v: i32| v.clamp(i16::MIN as i32, i16::MAX as i32); // as far as a program itself could put it
            (w.x, w.y) = (near(w.x + (g - 1) % 3 * dw / 2), near(w.y + (g - 1) / 3 * dh / 2));
            let (x, y) = (w.x, w.y);
            self.notify(k, |on| event(24, 0, W::default().w(on).w(k).h(x).h(y)));
        }
    }
    fn attributes(&mut self, who: u32, id: u32, v: Vec<(u32, u32)>) -> Res {
        for (bit, v) in v {
            if id == ROOT {
                // Being the window manager is taken.
                if bit == 11 { if v & (1 << 20 | 1 << 18 | 1 << 2) != 0 { return Err((ACCESS, id)); } if let Some(c) = self.client(who) { c.root_mask = v; } }
                continue;
            }
            // Someone who gives a program what was copied may watch the window it goes to.
            if self.owner(id) != who { if bit == 11 && self.input.lent(who, id) { self.input.watch(who, id, v & ON_PROPERTY != 0); continue; }
                // It asks to hear when its program's window changes size. Whoever has the window hears of that.
                if bit == 11 && v & !ON_STRUCTURE == 0 && self.near(who, id) { continue; }
                return Err((WINDOW, id)); }
            let fill = match bit { 0 | 2 if v > 1 => { let p = self.pix(who, v)?; if p.borrow().depth != 24 { return Err((MATCH, v)); } Some(p) } _ => None };
            let inherits = if bit == 2 && v == 0 { let up = self.mine(who, id)?.parent; Some(self.window(up).map_or(Fill::None, |p| p.edge.clone())) } else { None };
            let w = self.own(who, id)?;
            match bit {
                0 => w.back = fill.map_or(if v == 1 { Fill::Parent } else { Fill::None }, Fill::Tile),
                1 => w.back = Fill::Pixel(v & 0xFF_FFFF),
                2 => w.edge = fill.map(Fill::Tile).or(inherits).unwrap_or(Fill::None),
                3 => w.edge = Fill::Pixel(v & 0xFF_FFFF),
                4 => { if v > 10 { return Err((VALUE, v)); } w.bit_gravity = v as u8 }
                5 => { if v > 10 { return Err((VALUE, v)); } w.gravity = v as u8 }
                9 => w.menu = v != 0,
                11 => w.mask = v,
                12 => w.stops = v,
                13 => if v != 0 && v != COLOURS && !self.things.get(&v).is_some_and(|t| t.owner == who && matches!(t.what, What::Colours)) { return Err((COLORMAP, v)); },
                14 => if v != 0 && !self.things.get(&v).is_some_and(|t| t.owner == who && matches!(t.what, What::Cursor)) { return Err((6, v)); },
                _ => {}
            }
        }
        Ok(())
    }

    // ---- properties ----
    /// A window's properties. Those of another program's window only for a name it asked to have filled in.
    pub fn props(&self, who: u32, id: u32, name: u32) -> Res<&BTreeMap<u32, Prop>> {
        if id == ROOT { return self.clients.get(who as usize).and_then(|c| c.as_ref()).map(|c| &c.root).ok_or((WINDOW, id)); }
        if self.owner(id) != who && !self.input.lent_name(who, id, name) { return Err((WINDOW, id)); }
        self.window(id).map(|w| &w.props).ok_or((WINDOW, id))
    }
    fn props_mut(&mut self, who: u32, id: u32, name: u32) -> Res<&mut BTreeMap<u32, Prop>> {
        self.props(who, id, name)?;
        if id == ROOT { return self.client(who).map(|c| &mut c.root).ok_or((WINDOW, id)); }
        self.window_mut(id).map(|w| &mut w.props).ok_or((WINDOW, id))
    }
    fn changed(&mut self, who: u32, id: u32, name: u32, deleted: bool) {
        let e = event(28, 0, W::default().w(id).w(name).w(self.now).u8(deleted as u8));
        let owner = if id == ROOT { who } else { self.owner(id) };
        if self.mask(owner, id) & ON_PROPERTY != 0 { self.tell(owner, e); }
        for o in self.input.watchers(id, name, deleted) { self.tell(o, e); }
        if id != ROOT && self.window(id).is_some_and(|w| w.top.is_some()) && (name == WM_NAME || Some(&name) == self.numbers.get("_NET_WM_NAME")) {
            let t = self.title(id);
            if let Some(d) = self.window(id).and_then(|w| w.top.as_ref()).map(|t| t.desk) { self.desk.title(d, &t); }
        }
    }
    /// `how`: 0 puts it in place of what is there, 1 before it, 2 after it.
    pub fn change(&mut self, who: u32, id: u32, name: u32, kind: u32, format: u8, how: u8, data: &[u8]) -> Res {
        self.props(who, id, name)?;
        // It counts for whoever has the window.
        let owner = if id == ROOT { who } else { self.owner(id) };
        let m = self.client(owner).ok_or((WINDOW, id))?.texts.clone();
        let mut work = 0;
        let list = self.props_mut(who, id, name)?;
        match list.get_mut(&name).filter(|_| how != 0) {
            Some(o) => {
                if o.kind != kind || o.format != format { return Err((MATCH, name)); }
                match &mut o.cost { Some(c) => m.more(c, data.len())?, c => *c = Some(m.take(o.data.len() + data.len())?) }
                o.data.try_reserve(data.len()).map_err(|_| (ALLOC, id))?;
                // Everything makes room for what is put before it.
                if how == 1 { work = o.data.len() as u64 / 4; o.data.splice(0..0, data.iter().copied()); } else { o.data.extend_from_slice(data); }
                o.by = who;
            }
            None => {
                let cost = m.take(data.len() + 64)?;
                let mut all = room(data.len(), 0u8)?;
                all.copy_from_slice(data);
                list.insert(name, Prop { kind, format, data: all, by: who, cost: Some(cost) });
            }
        }
        self.work += work;
        // An empty piece is the end of a long text.
        if data.is_empty() { self.input.finished(who, id, name); }
        self.changed(who, id, name, false);
        Ok(())
    }
    fn forget(&mut self, who: u32, id: u32, name: u32) -> Res { if self.props_mut(who, id, name)?.remove(&name).is_some() { self.changed(who, id, name, true); } Ok(()) }
    fn title(&self, id: u32) -> String {
        let Some(w) = self.window(id) else { return String::new() };
        let t = match self.numbers.get("_NET_WM_NAME").and_then(|a| w.props.get(a)) { Some(p) => String::from_utf8_lossy(&p.data[..p.data.len().min(1000)]).into_owned(), None => w.props.get(&WM_NAME).map(|p| p.data.iter().take(1000).map(|b| *b as char).collect()).unwrap_or_default() };
        t.chars().filter(|c| !c.is_control()).take(200).collect()
    }
    /// The numbers in a property made of them.
    pub fn list(&self, id: u32, name: &str) -> Vec<u32> {
        let p = self.numbers.get(name).and_then(|a| self.window(id)?.props.get(a)).filter(|p| p.format == 32);
        p.map(|p| p.data.chunks_exact(4).take(1000).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()).unwrap_or_default()
    }

    // ---- the table ----
    fn request(&mut self, who: u32, op: u8, d: u8, mut r: R) -> Res {
        if let Some(r) = self.for_others(who, op, d, R(r.0)) { return r; }
        let r = &mut r;
        match op {
            1 => {
                let (id, parent) = (r.u32()?, r.u32()?);
                let (x, y, w, h, border, class, visual, mask) = (r.i()?, r.i()?, r.n()?, r.n()?, r.n()?, r.u16()?, r.u32()?, r.u32()?);
                let v = values(r, mask)?;
                let up = self.mine(who, parent)?;
                let only = match class { 0 => up.only_input, 1 => false, 2 => true, _ => return Err((VALUE, class as u32)) };
                if w == 0 || h == 0 { return Err((VALUE, 0)); }
                if only && (d != 0 || border != 0) || !only && (up.only_input || !matches!(d, 0 | 24)) || !matches!(visual, 0 | VISUAL) { return Err((MATCH, id)); }
                if w.max(h).max(border) > LARGEST { return Err((ALLOC, id)); }
                let edge = if mask & 4 != 0 { Fill::Pixel(0) } else { up.edge.clone() };
                let new = Window { parent, kids: vec![], x, y, w, h, border, only_input: only, mapped: false, menu: false, back: Fill::None, edge, gravity: 1, bit_gravity: 0, mask: 0, stops: 0, props: BTreeMap::new(), top: None };
                self.add(who, id, What::Window(Box::new(new)))?;
                if let Err(e) = self.attributes(who, id, v) { return self.remove(who, id, WINDOW, |_| true).and(Err(e)); }
                if let Some(p) = self.window_mut(parent) { p.kids.push(id); }
                let menu = self.window(id).is_some_and(|w| w.menu);
                if self.mask(who, parent) & ON_CHILDREN != 0 { self.tell(who, event(16, 0, W::default().w(parent).w(id).h(x).h(y).h(w).h(h).h(border).u8(menu as u8))); }
                Ok(())
            }
            2 => { let (id, mask) = (r.u32()?, r.u32()?); let v = values(r, mask)?; if self.window(id).is_none() { return Err((WINDOW, id)); } self.attributes(who, id, v) }
            3 => {
                let id = r.u32()?;
                let w = if self.input.lent(who, id) { self.window(id).ok_or((WINDOW, id))? } else if self.near(who, id) { self.window(id).ok_or((WINDOW, id))? } else { self.mine(who, id)? };
                let state = if !w.mapped { 0 } else if id == ROOT || self.place(id).is_some_and(|p| p.3) { 2 } else { 1 };
                let v = W::default().w(VISUAL).h(if w.only_input { 2 } else { 1 }).b(&[w.bit_gravity, w.gravity]).w(!0).w(0).b(&[0, 1, state, w.menu as u8]).w(COLOURS);
                let (stops, all) = (w.stops, w.mask);
                let mask = if id == ROOT || self.owner(id) != who { self.mask(who, id) & if id == ROOT { !0 } else { 0 } } else { all };
                self.answer(who, reply(0, v.w(mask).w(mask).h(stops as i32).h(0)))
            }
            4 => { let id = r.u32()?; self.own(who, id)?; self.destroy(who, id) }
            5 => { let id = r.u32()?; for k in self.own(who, id)?.kids.clone() { self.destroy(who, k)?; } Ok(()) }
            7 => {
                let (id, to, x, y) = (r.u32()?, r.u32()?, r.i()?, r.i()?);
                self.own(who, id)?;
                self.mine(who, to)?;
                if self.within(to, id) { return Err((MATCH, to)); }
                let shown = self.window(id).is_some_and(|w| w.mapped);
                self.unmap(who, id)?;
                let from = self.own(who, id)?.parent;
                if let Some(p) = self.window_mut(from) { p.kids.retain(|k| *k != id); }
                if let Some(p) = self.window_mut(to) { p.kids.push(id); }
                let w = self.own(who, id)?;
                (w.parent, w.x, w.y) = (to, x, y);
                let menu = w.menu;
                let e = |on: u32| event(21, 0, W::default().w(on).w(id).w(to).h(x).h(y).u8(menu as u8));
                self.notify(id, e);
                if from != to && self.mask(who, from) & ON_CHILDREN != 0 { self.tell(who, e(from)); }
                if shown { self.map(who, id) } else { Ok(()) }
            }
            8 => { let id = r.u32()?; if id == ROOT { return Ok(()); } self.map(who, id) }
            9 => { let id = r.u32()?; for k in self.mine(who, id)?.kids.clone().into_iter().rev() { if self.owner(k) == who { self.map(who, k)?; } } Ok(()) }
            10 => { let id = r.u32()?; if id == ROOT { return Ok(()); } self.unmap(who, id) }
            11 => { let id = r.u32()?; for k in self.mine(who, id)?.kids.clone() { if self.owner(k) == who { self.unmap(who, k)?; } } Ok(()) }
            12 => { let (id, mask, _) = (r.u32()?, r.u16()?, r.u16()?); let v = values(r, mask as u32)?; self.configure(who, id, &v) }
            13 => { let id = r.u32()?; let k = &self.mine(who, id)?.kids; let one = if d == 0 { k.first() } else { k.last() }; match one.copied().filter(|k| self.owner(*k) == who) { Some(k) => self.configure(who, k, &[(6, d as u32 & 1)]), None => Ok(()) } }
            14 => {
                let id = r.u32()?;
                let (w, h, depth) = match self.paper(who, id) { Err((MATCH, _)) => { let w = self.window(id).ok_or((DRAWABLE, id))?; (w.w, w.h, 0) } v => v? };
                let (x, y, b) = self.window(id).map_or((0, 0, 0), |w| (w.x, w.y, w.border));
                self.answer(who, reply(depth, W::default().w(ROOT).h(x).h(y).h(w).h(h).h(b)))
            }
            15 => {
                let id = r.u32()?;
                let w = if self.near(who, id) { self.window(id).ok_or((WINDOW, id))? } else { self.mine(who, id)? };
                let kids: Vec<u32> = w.kids.iter().copied().filter(|k| self.owner(*k) == who).collect();
                let v = W::default().w(ROOT).w(w.parent).h(kids.len() as i32).zeros(14);
                self.answer(who, reply(0, kids.iter().fold(v, |v, k| v.w(*k))))
            }
            16 => {
                let (n, _) = (r.u16()?, r.u16()?);
                let name = r.take(n as usize)?;
                let s: String = name.iter().map(|b| *b as char).collect();
                let a = if d != 0 && !self.numbers.contains_key(&s[..]) { 0 } else { self.intern(who, s)? };
                self.answer(who, reply(0, W::default().w(a)))
            }
            17 => { let a = r.u32()?; self.known(who, a)?; let n: Vec<u8> = self.entry(a).map(|n| n.name.chars().map(|c| c as u8).collect()).unwrap_or_default(); self.answer(who, reply(0, W::default().h(n.len() as i32).zeros(22).b(&n))) }
            18 => {
                let (id, name, kind, format) = (r.u32()?, r.u32()?, r.u32()?, r.u8()?);
                r.take(3)?;
                let n = r.u32()? as usize;
                if self.window(id).is_none() { return Err((WINDOW, id)); }
                if !matches!(format, 8 | 16 | 32) || d > 2 { return Err((VALUE, format as u32)); }
                self.known(who, name)?;
                self.known(who, kind)?;
                let data = r.take(n.saturating_mul(format as usize / 8))?;
                if self.owner(id) != who && kind == self.atom(b"INCR") { self.input.begins(who, id, name); }
                // One that was asked can't help it if the window it writes to has no room, or something else under that name.
                match self.change(who, id, name, kind, format, d, data) { Err((ALLOC | MATCH, _)) if id != ROOT && self.owner(id) != who => Ok(()), r => r }
            }
            19 => { let (id, name) = (r.u32()?, r.u32()?); self.known(who, name)?; self.forget(who, id, name) }
            20 => {
                let (id, name, kind, from, most) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?);
                self.known(who, name)?;
                let Some(p) = self.props(who, id, name)?.get(&name) else { return self.answer(who, reply(0, W::default().w(0).w(0).w(0))) };
                if kind != 0 && kind != p.kind { let v = reply(p.format, W::default().w(p.kind).w(p.data.len() as u32).w(0)); return self.answer(who, v); }
                let a = from as usize * 4;
                let left = p.data.len().checked_sub(a).ok_or((VALUE, from))?;
                let n = left.min(most as usize * 4);
                let v = reply(p.format, W::default().w(p.kind).w((left - n) as u32).w((n / (p.format as usize / 8)) as u32).zeros(12).b(&p.data[a..a + n]));
                self.answer(who, v)?;
                if d != 0 && left == n { self.forget(who, id, name)?; }
                Ok(())
            }
            21 => { let id = r.u32()?; let l: Vec<u32> = self.props(who, id, 0)?.keys().copied().collect(); self.answer(who, reply(0, l.iter().fold(W::default().h(l.len() as i32).zeros(22), |v, a| v.w(*a)))) }
            114 => {
                let (id, n, by) = (r.u32()?, r.u16()? as usize, r.i()?);
                let names = (0..n).map(|_| r.u32()).collect::<Res<Vec<_>>>()?;
                let list = self.props_mut(who, id, 0)?;
                if n == 0 || by.rem_euclid(n as i32) == 0 { return Ok(()); }
                if names.iter().collect::<HashSet<_>>().len() != n || names.iter().any(|a| !list.contains_key(a)) { return Err((MATCH, id)); }
                let all: Vec<_> = names.iter().map(|a| list.remove(a)).collect();
                for (i, p) in all.into_iter().enumerate() { if let (Some(p), Some(a)) = (p, names.get((i as i32 + by).rem_euclid(n as i32) as usize)) { list.insert(*a, p); } }
                for a in names { self.changed(who, id, a, false); }
                Ok(())
            }
            40 => {
                let (from, to, x, y) = (r.u32()?, r.u32()?, r.i()?, r.i()?);
                (self.mine(who, from)?, self.mine(who, to)?);
                let (a, b) = (self.on_screen(from), self.on_screen(to));
                let (x, y) = (x + a.0 - b.0, y + a.1 - b.1);
                let child = self.window(to).and_then(|w| w.kids.iter().rev().copied().find(|k| self.owner(*k) == who && self.window(*k).is_some_and(|w| w.mapped && Rect::new(w.x, w.y, w.w + 2 * w.border, w.h + 2 * w.border).has(x, y)))).unwrap_or(0);
                self.answer(who, reply(1, W::default().w(child).h(x).h(y)))
            }
            22..=39 | 41..=44 | 101 | 117 | 119 => self.asks(who, op, d, r),
            45..=52 => self.fonts(who, op, d, r),
            53 => {
                let (id, on, w, h) = (r.u32()?, r.u32()?, r.n()?, r.n()?);
                if on != ROOT { match self.drawable(who, on) { Err((MATCH, _)) => {} v => { v?; } } }
                if w == 0 || h == 0 || !matches!(d, 1 | 24 | 32) { return Err((VALUE, d as u32)); }
                if w.max(h) > LARGEST { return Err((ALLOC, id)); }
                let m = self.client(who).ok_or((ALLOC, id))?.pictures.clone();
                self.add(who, id, What::Font)?;
                self.work += w as u64 * h as u64;
                match Picture::new(&m, w, h, d) {
                    Ok(p) => { if let Some(t) = self.things.get_mut(&id) { t.what = What::Picture(Rc::new(p.into())); } Ok(()) }
                    Err(e) => self.remove(who, id, PIXMAP, |_| true).and(Err((e.0, id))),
                }
            }
            54 => { let id = r.u32()?; self.remove(who, id, PIXMAP, |t| matches!(t, What::Picture(_))) }
            55 => { let (id, on, mask) = (r.u32()?, r.u32()?, r.u32()?); let v = values(r, mask)?; let depth = self.paper(who, on)?.2; let mut g = Gc::new(depth); self.change_gc(who, &mut g, v)?; self.add(who, id, What::Gc(Box::new(g))) }
            56 => { let (id, mask) = (r.u32()?, r.u32()?); let v = values(r, mask)?; let mut g = self.gc(who, id)?; let e = self.change_gc(who, &mut g, v); self.set_gc(id, g); e }
            57 => {
                let (from, to, mask) = (r.u32()?, r.u32()?, r.u32()?);
                let (a, mut b) = (self.gc(who, from)?, self.gc(who, to)?);
                if a.depth != b.depth { return Err((MATCH, to)); }
                let has = |n: u32| mask >> n & 1 == 1;
                macro_rules! copy { ($($n:expr => $($f:ident).+),*) => { $(if has($n) { b.$($f).+ = a.$($f).+.clone(); })* } }
                copy!(0 => how, 1 => planes, 2 => fg, 3 => bg, 4 => width, 5 => line, 6 => cap, 7 => join, 8 => fill, 9 => winding, 10 => tile, 11 => stipple, 15 => inside, 16 => tells, 19 => clip, 20 => dash_at, 21 => dashes, 22 => pie);
                if has(12) { b.from.0 = a.from.0; } if has(13) { b.from.1 = a.from.1; } if has(17) { b.clip_at.0 = a.clip_at.0; } if has(18) { b.clip_at.1 = a.clip_at.1; }
                self.set_gc(to, b);
                Ok(())
            }
            58 => { let (id, at, n) = (r.u32()?, r.i()?, r.u16()?); let l = r.take(n as usize)?; if l.is_empty() || l.contains(&0) { return Err((VALUE, 0)); } if l.len() > DASHES { return Err((ALLOC, id)); } let mut g = self.gc(who, id)?; (g.dash_at, g.dashes) = (at, l.into()); self.set_gc(id, g); Ok(()) }
            59 => {
                let (id, x, y) = (r.u32()?, r.i()?, r.i()?);
                let mut g = self.gc(who, id)?;
                let l = r.all::<4>()?;
                let cost = self.client(who).ok_or((ALLOC, id))?.pictures.take(l.len() * 16)?;
                let mut v = Vec::new();
                v.try_reserve_exact(l.len()).map_err(|_| (ALLOC, id))?;
                v.extend(l.map(|[x, y, w, h]| Rect::new(x, y, w & 0xFFFF, h & 0xFFFF)));
                (g.clip_at, g.clip) = ((x, y), Clip::Rects(Rc::new((v, cost))));
                self.set_gc(id, g);
                Ok(())
            }
            60 => { let id = r.u32()?; self.remove(who, id, CONTEXT, |t| matches!(t, What::Gc(_))) }
            61..=77 => self.drawing(who, op, d, r),
            78 => { let (id, on, visual) = (r.u32()?, r.u32()?, r.u32()?); self.mine(who, on)?; if visual != VISUAL { return Err((MATCH, visual)); } self.add(who, id, What::Colours) }
            79 => { let id = r.u32()?; if id == COLOURS { return Ok(()); } self.remove(who, id, COLORMAP, |t| matches!(t, What::Colours)) }
            80 => { let (id, _) = (r.u32()?, r.u32()?); self.add(who, id, What::Colours) }
            83 => self.answer(who, reply(0, W::default().h(1).zeros(22).w(COLOURS))),
            84 => { let (_, a, b, c) = (r.u32()?, r.u16()?, r.u16()?, r.u16()?); let p = (a as u32 >> 8) << 16 | (b as u32 >> 8) << 8 | c as u32 >> 8; self.answer(who, reply(0, rgb(W::default(), p).h(0).w(p))) }
            85 | 92 => {
                let (_, n, _) = (r.u32()?, r.u16()?, r.u16()?);
                let name = r.take(n as usize)?;
                let p = colour(name).ok_or((NAME, 0))?;
                self.answer(who, reply(0, rgb(rgb(if op == 85 { W::default().w(p) } else { W::default() }, p), p)))
            }
            // Colours can't be changed here, and programs that ask are told that there are none left.
            86 | 87 => Err((ALLOC, 0)),
            91 => { r.u32()?; let l = r.0.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])); let v = W::default().h(l.len() as i32).zeros(22); self.answer(who, reply(0, l.fold(v, |v, p| rgb(v, p).h(0)))) }
            93 => { let (id, p) = (r.u32()?, r.u32()?); self.pix(who, p)?; self.add(who, id, What::Cursor) }
            94 => { let (id, f) = (r.u32()?, r.u32()?); if !matches!(self.things.get(&f), Some(Thing { owner, what: What::Font }) if *owner == who) { return Err((FONT, f)); } self.add(who, id, What::Cursor) }
            95 => { let id = r.u32()?; self.remove(who, id, 6, |t| matches!(t, What::Cursor)) }
            97 => { let (_, w, h) = (r.u32()?, r.n()?, r.n()?); let most = if d == 0 { 64 } else { LARGEST }; self.answer(who, reply(0, W::default().h(w.min(most)).h(h.min(most)))) }
            98 => {
                let (n, _) = (r.u16()?, r.u16()?);
                let name = r.take(n as usize)?;
                let there = match name { b"BIG-REQUESTS" => [1, BIG, 0, 0], b"XInputExtension" => [1, XI, 64, DEVICE], b"XFIXES" => [1, FIXES, FIXED, REGION], b"RANDR" => [1, RANDR, TURNED, NO_SCREEN], b"XKEYBOARD" => [1, XKB, KEYED, NO_KEYBOARD], b"Present" => [1, PRESENT, 0, 0], _ => [0; 4] };
                if there[0] == 0 { self.say(format!("a program would like the extension {}", String::from_utf8_lossy(&name[..name.len().min(60)]).escape_default())); }
                self.answer(who, reply(0, W::default().b(&there)))
            }
            99 => self.answer(who, reply(6, W::default().zeros(24).u8(12).b(b"BIG-REQUESTS").u8(15).b(b"XInputExtension").u8(6).b(b"XFIXES").u8(5).b(b"RANDR").u8(9).b(b"XKEYBOARD").u8(7).b(b"Present"))),
            BIG => { if let Some(c) = self.client(who) { c.big = true; } self.answer(who, reply(0, W::default().w((LONGEST / 4) as u32))) }
            XI => self.xinput(who, d, r),
            FIXES => self.fixes(who, d, r),
            RANDR => self.screens(who, d, r),
            XKB => self.keyboard(who, d, r),
            PRESENT => self.present(who, d, r),
            103 => self.answer(who, reply(1, W::default().w(0).b(&[0, 50]).h(400).h(100).h(0).b(&[255; 32]))),
            106 => self.answer(who, reply(0, W::default().h(2).h(1).h(4))),
            108 | 110 => self.answer(who, reply(0, W::default())),
            // The order of buttons and which keys are shift keys stay as they are, which these say by "busy".
            116 | 118 => self.answer(who, reply(1, W::default())),
            // Nothing to do here, or nothing that shows: colours that can't change, cursors, sounds, who may connect.
            6 | 81 | 82 | 88..=90 | 96 | 100 | 102 | 104 | 105 | 107 | 109 | 111..=113 | 115 | 127 => { if !matches!(op, 88 | 96 | 104 | 127) { self.say(format!("request {op} is taken and does nothing")); } Ok(()) }
            _ => { self.say(format!("request {op} isn't there yet")); Err((MISSING, 0)) }
        }
    }
    fn set_gc(&mut self, id: u32, g: Gc) { if let Some(Thing { what: What::Gc(o), .. }) = self.things.get_mut(&id) { **o = g; } }
    fn change_gc(&mut self, who: u32, g: &mut Gc, v: Vec<(u32, u32)>) -> Res {
        for (bit, v) in v {
            let to = |most: u32| if v > most { Err((VALUE, v)) } else { Ok(v as u8) };
            match bit {
                0 => g.how = to(15)?, 1 => g.planes = v, 2 => g.fg = v, 3 => g.bg = v, 4 => g.width = (v & 0xFFFF) as i32, 5 => g.line = to(2)?, 6 => g.cap = to(3)?, 7 => g.join = to(2)?, 8 => g.fill = to(3)?, 9 => g.winding = to(1)? == 1,
                10 => { let p = self.pix(who, v)?; if p.borrow().depth != g.depth { return Err((MATCH, v)); } g.tile = Some(p) }
                11 => { let p = self.pix(who, v)?; if p.borrow().depth != 1 { return Err((MATCH, v)); } g.stipple = Some(p) }
                12 => g.from.0 = v as i16 as i32, 13 => g.from.1 = v as i16 as i32,
                14 => if !matches!(self.things.get(&v), Some(Thing { owner, what: What::Font }) if *owner == who) { return Err((FONT, v)); },
                15 => g.inside = to(1)? == 1, 16 => g.tells = to(1)? == 1, 17 => g.clip_at.0 = v as i16 as i32, 18 => g.clip_at.1 = v as i16 as i32,
                19 => g.clip = if v == 0 { Clip::None } else { let p = self.pix(who, v)?; if p.borrow().depth != 1 { return Err((MATCH, v)); } Clip::Mask(p) },
                20 => g.dash_at = v as i16 as i32, 21 => { if v & 255 == 0 { return Err((VALUE, v)); } g.dashes = Rc::new([v as u8]) }
                22 => g.pie = to(1)? == 1, _ => return Err((VALUE, v)),
            }
        }
        Ok(())
    }
    fn drawing(&mut self, who: u32, op: u8, d: u8, r: &mut R) -> Res {
        if op == 61 {
            let (id, x, y, w, h) = (r.u32()?, r.i()?, r.i()?, r.n()?, r.n()?);
            let v = self.mine(who, id)?;
            if v.only_input { return Err((MATCH, id)); }
            let Some((_, ox, oy, true)) = self.place(id) else { return Ok(()) };
            let a = Rect::new(x, y, if w == 0 { v.w - x } else { w }, if h == 0 { v.h - y } else { h }).and(Rect::new(0, 0, v.w, v.h));
            if a.empty() { return Ok(()); }
            self.clear(who, id, (ox, oy), a)?;
            if d != 0 && self.mask(who, id) & ON_EXPOSE != 0 { self.expose(who, id, a); }
            return Ok(());
        }
        if op == 73 {
            let (id, x, y, w, h, planes) = (r.u32()?, r.i()?, r.i()?, r.n()?, r.n()?, r.u32()?);
            let (dw, dh, depth) = self.drawable(who, id)?;
            let all = Rect::new(x, y, w, h);
            let shown = self.window(id).is_none() || self.place(id).is_some_and(|p| p.3);
            if w == 0 || h == 0 || !matches!(d, 1 | 2) { return Err((VALUE, d as u32)); }
            if !shown || all.and(Rect::new(0, 0, dw, dh)) != all { return Err((MATCH, id)); }
            let n = size(d, w, h, depth, planes);
            if n > LONGEST { return Err((ALLOC, id)); }
            self.work += n as u64 * if d == 1 { 8 } else { 1 };
            let cost = self.client(who).ok_or((ALLOC, id))?.pictures.take(n)?;
            let px = self.pixels(who, id, all, true)?;
            let b = bytes(d, w, h, depth, planes, |x, y| px.get((y * w + x) as usize).copied().flatten().unwrap_or(0))?;
            drop((px, cost));
            return self.answer(who, reply(depth, W::default().w(if self.window(id).is_some() { VISUAL } else { 0 }).zeros(20).b(&b)));
        }
        if matches!(op, 62 | 63) {
            let (from, to, gc, sx, sy, dx, dy, w, h) = (r.u32()?, r.u32()?, r.u32()?, r.i()?, r.i()?, r.i()?, r.i()?, r.n()?, r.n()?);
            let plane = if op == 63 { r.u32()? } else { 0 };
            let (g, a, b) = (self.gc(who, gc)?, self.drawable(who, from)?, self.paper(who, to)?);
            if op == 62 && a.2 != b.2 { return Err((MATCH, from)); }
            if op == 63 && (plane.count_ones() != 1 || plane & bits(a.2) == 0) { return Err((VALUE, plane)); }
            // Only what lies in both is looked at.
            let there = Rect::new(sx, sy, w, h).and(Rect::new(0, 0, a.0, a.1)).and(Rect::new(sx - dx, sy - dy, b.0, b.1));
            let px = if there.empty() { vec![] } else { self.pixels(who, from, there, g.inside)? };
            let (tw, whole) = (there.w, Rect::new(dx, dy, w, h).and(Rect::new(0, 0, b.0, b.1)));
            let at = |x: i32, y: i32| { let (x, y) = (x + sx - there.x, y + sy - there.y); if x < 0 || y < 0 || x >= there.w || y >= there.h { None } else { px.get((y * tw + x) as usize).copied().flatten() } };
            self.draw(who, to, &g, |t| t.picture(&g, Rect::new(dx, dy, w, h), |x, y| at(x, y).map(|p| if op == 62 { p } else if p & plane != 0 { g.fg } else { g.bg })))?;
            // Places whose pixels weren't to be had get the background, and the program hears of them.
            let mut lost = Rect::new(0, 0, 0, 0);
            self.work += (whole.w.max(0) as u64) * whole.h.max(0) as u64;
            if self.work > TOO_MUCH { return Err(TIRED); }
            for y in whole.y..whole.y + whole.h.max(0) {
                let missing = |x: &i32| at(*x - dx, y - dy).is_none();
                if let Some(x0) = (whole.x..whole.x + whole.w).find(missing) { let x1 = (whole.x..whole.x + whole.w).rev().find(missing).unwrap_or(x0); lost = lost.with(Rect::new(x0, y, x1 - x0 + 1, 1)); }
            }
            if !lost.empty() && let Some((_, ox, oy, true)) = self.place(to) {
                // Only the missing ones, not all around them.
                let (back, bx, by) = self.look(to, ox, oy);
                let g = Gc { how: 3, planes: !0, ..g.plain(0) };
                let colour = |x: i32, y: i32| match &back { Fill::Pixel(p) => Some(*p), Fill::Tile(t) => { let t = t.borrow(); t.at((x + ox - bx).rem_euclid(t.w), (y + oy - by).rem_euclid(t.h)) } _ => None };
                self.draw(who, to, &g, |t| t.picture(&g, lost, |x, y| if at(x + lost.x - dx, y + lost.y - dy).is_none() { colour(x + lost.x, y + lost.y) } else { None }))?;
            }
            if g.tells {
                let e = if lost.empty() { event(14, 0, W::default().w(to).h(0).u8(op)) } else { event(13, 0, W::default().w(to).h(lost.x).h(lost.y).h(lost.w).h(lost.h).h(0).h(0).u8(op)) };
                self.tell(who, e);
            }
            return Ok(());
        }
        let (id, gc) = (r.u32()?, r.u32()?);
        self.paper(who, id)?;
        let g = self.gc(who, gc)?;
        let r = *r;
        // Points can be counted from the one before instead of from the corner.
        let points = |r: R, relative: bool| -> Res<Vec<(i32, i32)>> { if r.0.len() / 4 > CORNERS { return Err((ALLOC, id)); } let mut at = (0, 0); Ok(r.all::<2>()?.enumerate().map(|(i, [x, y])| { at = if relative && i > 0 { step(at, x, y) } else { (x, y) }; at }).collect()) };
        match op {
            64 => {
                let (l, g, mut last) = (r.all::<2>()?, Gc { fill: 0, ..g }, (0, 0));
                self.draw(who, id, &g, |t| { for [x, y] in l { last = if d == 1 { step(last, x, y) } else { (x, y) }; t.rect(&g, Rect::new(last.0, last.1, 1, 1))?; } Ok(()) })
            }
            65 => { let p = points(r, d == 1)?; self.draw(who, id, &g, |t| t.lines(&g, &p)) }
            66 => { let l = r.all::<4>()?; self.draw(who, id, &g, |t| { for [a, b, c, e] in l { t.lines(&g, &[(a, b), (c, e)])?; } Ok(()) }) }
            67 => { let l = r.all::<4>()?; let g = Gc { cap: 1, ..g }; self.draw(who, id, &g, |t| { for [x, y, w, h] in l { let (w, h) = (w & 0xFFFF, h & 0xFFFF); t.lines(&g, &[(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)])?; } Ok(()) }) }
            68 | 71 => { let l = r.all::<6>()?; self.draw(who, id, &g, |t| { for v in l { t.arc(&g, v, op == 71)?; } Ok(()) }) }
            69 => { let mut r = r; let (_, how, _) = (r.u8()?, r.u8()?, r.u16()?); let p: Vec<_> = points(r, how == 1)?.iter().map(|p| (p.0 as f64, p.1 as f64)).collect(); self.draw(who, id, &g, |t| t.polygon(&g, &p)) }
            70 => { let l = r.all::<4>()?; self.draw(who, id, &g, |t| { for [x, y, w, h] in l { t.rect(&g, Rect::new(x, y, w & 0xFFFF, h & 0xFFFF))?; } Ok(()) }) }
            72 => {
                let mut r = r;
                let (w, h, x, y, left, depth, _) = (r.n()?, r.n()?, r.i()?, r.i()?, r.u8()? as i32, r.u8()?, r.u16()?);
                let on = self.paper(who, id)?.2;
                if d > 2 { return Err((VALUE, d as u32)); }
                if d == 0 && depth != 1 || d != 0 && depth != on || d == 2 && left != 0 || left > 31 { return Err((MATCH, id)); }
                let n = size(d, w + left, h, depth, !0);
                if r.0.len() < n { return Err((LENGTH, 0)); }
                self.draw(who, id, &g, |t| t.picture(&g, Rect::new(x, y, w, h), |x, y| { let p = pixel(r.0, d, w, h, depth, left, x, y); Some(if d != 0 { p } else if p == 1 { g.fg } else { g.bg }) }))
            }
            74 | 75 => {
                let mut r = r;
                let (mut x, y) = (r.i()?, r.i()?);
                let f = self.font.clone();
                // Each piece says how long it is and how far to move first. 255 means another font, and there is only one.
                self.draw(who, id, &g, |t| {
                    while r.0.len() > 1 {
                        t.costs(16)?;
                        let n = r.u8()? as usize;
                        if n == 255 { r.take(4.min(r.0.len()))?; continue; }
                        x = step((x, 0), r.u8()? as i8 as i32, 0).0;
                        let s = letters(r.take(n * if op == 75 { 2 } else { 1 })?, op == 75);
                        t.text(&f, &g, x, y, &s, false)?;
                        x = step((x, 0), s.len() as i32 * f.w, 0).0;
                    }
                    Ok(())
                })
            }
            _ => { let mut r = r; let (x, y) = (r.i()?, r.i()?); let s = letters(r.take(d as usize * if op == 77 { 2 } else { 1 })?, op == 77); let f = self.font.clone(); self.draw(who, id, &g, |t| t.text(&f, &g, x, y, &s, true)) }
        }
    }
    /// Gives a part of a window its background.
    fn clear(&mut self, who: u32, id: u32, (ox, oy): (i32, i32), a: Rect) -> Res {
        let (back, bx, by) = self.look(id, ox, oy);
        let mut g = Gc::new(24);
        match back { Fill::Pixel(p) => g.fg = p, Fill::Tile(t) => (g.fill, g.tile, g.from) = (1, Some(t), (bx - ox, by - oy)), _ => return Ok(()) }
        self.draw(who, id, &g, |t| t.rect(&g, a))
    }
    fn fonts(&mut self, who: u32, op: u8, d: u8, r: &mut R) -> Res {
        let f = self.font.clone();
        // One letter's room: how far its ink may reach, how far to the next, above and below the line.
        let cell = |v: W| v.h(0).h(f.w).h(f.w).h(f.up).h(f.h - f.up).h(0);
        // Spacing and size, which programs otherwise work out from the font's name.
        let about = |v: W| cell(cell(v).w(0)).w(0).h(32).h(126).h(63).h(0).b(&[0, 0, 0, 0]).h(f.up).h(f.h - f.up);
        match op {
            45 => { let (id, n, _) = (r.u32()?, r.u16()?, r.u16()?); let name = r.take(n as usize)?; if !suits(name) { return Err((NAME, 0)); } self.add(who, id, What::Font) }
            46 => { let id = r.u32()?; self.remove(who, id, FONT, |t| matches!(t, What::Font)) }
            47 | 48 => {
                let id = r.u32()?;
                if !matches!(self.things.get(&id), Some(Thing { owner, what: What::Font | What::Gc(_) }) if *owner == who) { return Err((FONT, id)); }
                if op == 47 { return self.answer(who, reply(0, about(W::default()).w(0))); }
                let n = (r.0.len() / 2) as i32 - d as i32;
                self.answer(who, reply(0, W::default().h(f.up).h(f.h - f.up).h(f.up).h(f.h - f.up).w((n.max(0) * f.w) as u32).w(0).w((n.max(0) * f.w) as u32)))
            }
            49 | 50 => {
                let (most, n) = (r.u16()?, r.u16()?);
                let p = r.take(n as usize)?;
                let name = if p.eq_ignore_ascii_case(b"fixed") { "fixed" } else { FONT_FULL };
                let there = most > 0 && suits(p);
                if op == 49 { return self.answer(who, reply(0, if there { W::default().h(1).zeros(22).u8(name.len() as u8).b(name.as_bytes()) } else { W::default() })); }
                if there { self.answer(who, reply(name.len() as u8, about(W::default()).w(0).b(name.as_bytes())))?; }
                self.answer(who, reply(0, W::default().zeros(52)))
            }
            52 => self.answer(who, reply(0, W::default())),
            _ => Ok(()),
        }
    }
}
fn rgb(v: W, p: u32) -> W { [16, 8, 0].iter().fold(v, |v, s| v.h((p >> s & 255) as i32 * 257)) }
/// Text of two bytes a letter has only letters whose first byte is 0 here; the rest become the sign for a missing one.
fn letters(b: &[u8], two: bool) -> Vec<u8> { if two { b.chunks_exact(2).map(|c| if c[0] == 0 { c[1] } else { 0 }).collect() } else { b.to_vec() } }
/// Whether the one font will do for a name or a pattern. It does for all but those that want other alphabets.
fn suits(name: &[u8]) -> bool {
    let n = String::from_utf8_lossy(name).to_ascii_lowercase();
    let end: Vec<&str> = n.rsplitn(3, '-').take(2).collect();
    if n.matches('-').count() < 13 { return true; }
    end[1] == "*" || end[1] == "iso8859" && matches!(end[0], "1" | "*") || end[1] == "iso10646"
}
