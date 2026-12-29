//! Keyboard layouts: what a key gives, by its number (scan code of set 1, with the top bit for the keys that send `E0` first). The
//! kernel, `xserver` and `winrun` go by this one file: two tables would type two letters. It imports nothing, takes no memory
//! and never stops at a number that doesn't exist. `docs/specs/14-settings.md` has the charts and the rules.

/// What the settings file calls them. A layout's number is its place here.
pub const NAMES: [&str; 3] = ["us", "uk", "de"];
/// What is down besides the key itself. `third`: right Alt, on a layout where that isn't Alt. `caps`: Caps Lock is on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Held { pub shift: bool, pub ctrl: bool, pub alt: bool, pub third: bool, pub caps: bool }

const PLAIN: &[u8; 58] = b"\0\x1b1234567890-=\x7f\tqwertyuiop[]\r\0asdfghjkl;'`\0\\zxcvbnm,./\0*\0 ";
const SHIFT: &[u8; 58] = b"\0\x1b!@#$%^&*()_+\x7f\tQWERTYUIOP{}\r\0ASDFGHJKL:\"~\0|ZXCVBNM<>?\0*\0 ";
const PAD: &[u8; 13] = b"789-456+1230.";
/// Where a layout differs from `us`: the key, its sign, that with Shift, and the third level, if it has one.
type Differs = &'static [(u8, char, char, char)];
const NO: char = '\0';
const UK: Differs = &[
    (0x03, '2', '"', NO), (0x04, '3', '£', NO), (0x05, '4', '$', '€'), (0x28, '\'', '@', NO), (0x29, '`', '¬', '¦'), (0x2B, '#', '~', NO), (0x56, '\\', '|', NO),
    (0x12, 'e', 'E', 'é'), (0x16, 'u', 'U', 'ú'), (0x17, 'i', 'I', 'í'), (0x18, 'o', 'O', 'ó'), (0x1E, 'a', 'A', 'á'),
];
const DE: Differs = &[
    (0x03, '2', '"', '²'), (0x04, '3', '§', '³'), (0x07, '6', '&', NO), (0x08, '7', '/', '{'), (0x09, '8', '(', '['), (0x0A, '9', ')', ']'), (0x0B, '0', '=', '}'),
    (0x0C, 'ß', '?', '\\'), (0x0D, '´', '`', NO), (0x10, 'q', 'Q', '@'), (0x12, 'e', 'E', '€'), (0x15, 'z', 'Z', NO), (0x1A, 'ü', 'Ü', NO), (0x1B, '+', '*', '~'),
    (0x27, 'ö', 'Ö', NO), (0x28, 'ä', 'Ä', NO), (0x29, '^', '°', NO), (0x2B, '#', '\'', NO), (0x2C, 'y', 'Y', NO), (0x32, 'm', 'M', 'µ'),
    (0x33, ',', ';', NO), (0x34, '.', ':', NO), (0x35, '-', '_', NO), (0x53, ',', ',', NO), (0x56, '<', '>', '|'),
];
fn differs(layout: u8) -> Differs { match layout { 1 => UK, 2 => DE, _ => &[] } }

pub fn number(name: &str) -> Option<u8> { NAMES.iter().position(|n| *n == name).map(|n| n as u8) }
/// Whether right Alt is for a third level there, and so never Alt.
pub fn has_third(layout: u8) -> bool { matches!(layout, 1 | 2) }
/// A letter's capital, if each of the two is the other's only one: not for ß, whose capitals are two letters, nor for µ, whose capital is a Greek one's.
fn capital(c: char) -> Option<char> {
    let one = |mut i: core::char::ToUppercase| { let c = i.next()?; i.next().is_none().then_some(c) };
    let big = one(c.to_uppercase()).filter(|b| *b != c)?;
    let mut back = big.to_lowercase();
    (back.next() == Some(c) && back.next().is_none()).then_some(big)
}
fn us(code: u8, shift: bool) -> char {
    match code { 0..=57 => (if shift { SHIFT } else { PLAIN })[code as usize] as char, 0x47..=0x53 => PAD[code as usize - 0x47] as char, 0x56 => if shift { '>' } else { '<' }, 0x9C => '\r', 0xB5 => '/', _ => NO }
}
/// One of a key's four signs, `'\0'` if there is none.
pub fn sign(layout: u8, code: u8, shift: bool, third: bool) -> char {
    match (differs(layout).iter().find(|d| d.0 == code), shift, third) {
        (Some(d), false, false) => d.1,
        (Some(d), true, false) => d.2,
        (Some(d), false, true) => d.3,
        (Some(d), true, true) => if (layout, code) == (2, 0x0C) { 'ẞ' } else { capital(d.3).unwrap_or(d.3) },
        (None, _, false) => us(code, shift),
        (None, _, true) => NO,
    }
}
/// What a key gives, `'\0'` if nothing, and whether that came from the third level. Then it is text, and Control and Alt count as up.
pub fn gives(layout: u8, code: u8, h: Held) -> (char, bool) {
    // Escape, Backspace, Tab, Enter, Space and the number pad are the same with right Alt, or `| ` typed quickly would lose its space.
    if h.third && has_third(layout) && !matches!(code, 1 | 0x0E | 0x0F | 0x1C | 0x37 | 0x39 | 0x47..=0x53 | 0x80..) {
        let c = sign(layout, code, false, true);
        let c = if h.caps && capital(c).is_some() { sign(layout, code, !h.shift, true) } else { sign(layout, code, h.shift, true) };
        return (c, c != NO);
    }
    let (plain, shifted) = (sign(layout, code, false, false), sign(layout, code, true, false));
    let c = if h.shift != (h.caps && capital(plain) == Some(shifted)) { shifted } else { plain };
    if !h.ctrl { return (c, false); }
    // By the letter on the key, then by the sign on it, then by what is there on a US keyboard, so that 27 to 31 are on every layout.
    let control = |plain: char, c: char| match (plain, c) { ('a'..='z', _) => Some(plain), (_, '@'..='_') => Some(c), _ => None };
    (control(plain, c).or_else(|| control(us(code, false), us(code, h.shift))).map_or(c, |c| (c as u8 & 31) as char), false)
}
/// The key's number for Windows programs, 0 if it has none. Never made from what was typed: right Alt and Q is still the key Q.
pub fn windows(layout: u8, code: u8) -> u8 {
    match (layout, code) { (1, 0x28) => return 0xC0, (1, 0x29) => return 0xDF, (1, 0x2B) => return 0xDE, (1, 0x56) => return 0xDC,
        (2, 0x0C) => return 0xDB, (2, 0x0D) => return 0xDD, (2, 0x1A) => return 0xBA, (2, 0x1B) => return 0xBB, (2, 0x27) => return 0xC0, (2, 0x28) => return 0xDE, (2, 0x29) => return 0xDC, (2, 0x2B) => return 0xBF, (2, 0x35) => return 0xBD, _ => {} }
    match code { 0xC8 => 0x26, 0xD0 => 0x28, 0xCB => 0x25, 0xCD => 0x27, 0xC7 => 0x24, 0xCF => 0x23, 0xC9 => 0x21, 0xD1 => 0x22, 0xD3 => 0x2E, 0xD2 => 0x2D, 0x2A | 0x36 => 0x10, 0x1D | 0x9D => 0x11, 0x38 | 0xB8 => 0x12, 0x0E => 8, 0x0F => 9, 0x1C | 0x9C => 13, 1 => 27, 0x39 => 32,
        0x3B..=0x44 => code - 0x3B + 0x70, 0x57 => 0x7A, 0x58 => 0x7B, 2..=10 => b'0' + code - 1, 11 => b'0', 0x0C => 0xBD, 0x0D => 0xBB, 0x1A => 0xDB, 0x1B => 0xDD, 0x27 => 0xBA, 0x28 => 0xDE, 0x29 => 0xC0, 0x2B => 0xDC, 0x33 => 0xBC, 0x34 => 0xBE, 0x35 => 0xBF, 0x56 => 0xE2,
        _ => match sign(layout, code, false, false) { c if c.is_ascii_alphanumeric() => c.to_ascii_uppercase() as u8, _ => 0 } }
}
