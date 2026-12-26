//! `printf`-style text, with Windows' extensions.
use crate::base::*;

/// `va` points at 8-byte slots, as Windows passes them. `wide_fmt` swaps the meaning of %s.
pub unsafe fn format(f: &[u32], mut va: *const u64, wide_fmt: bool) -> String {
    let mut out = String::new();
    let mut next = || unsafe { let v = va.read_unaligned(); va = va.add(1); v };
    let mut i = 0;
    while i < f.len() {
        let c = char::from_u32(f[i]).unwrap_or('?');
        i += 1;
        if c != '%' { out.push(c); continue; }
        let ch = |i: usize| f.get(i).and_then(|c| char::from_u32(*c)).unwrap_or('\0');
        let (mut left, mut plus, mut space, mut alt, mut zero) = (false, false, false, false, false);
        loop { match ch(i) { '-' => left = true, '+' => plus = true, ' ' => space = true, '#' => alt = true, '0' => zero = true, _ => break } i += 1; }
        let mut num = |i: &mut usize| if ch(*i) == '*' { *i += 1; next() as i32 } else { let mut n = 0i32; while ch(*i).is_ascii_digit() { n = n.saturating_mul(10).saturating_add(ch(*i) as i32 - 48); *i += 1; } n };
        let mut width = num(&mut i);
        if width < 0 { left = true; width = -width; }
        let mut prec = None;
        if ch(i) == '.' { i += 1; let p = num(&mut i); prec = (p >= 0).then_some(p as usize); }
        // Sizes: on Windows a plain or `l` integer is 32 bits.
        let (mut long, mut size) = (None, 4);
        loop {
            match ch(i) {
                'l' if ch(i + 1) == 'l' => { size = 8; i += 1; }
                'l' | 'w' => long = Some(true),
                'h' if ch(i + 1) == 'h' => { size = 1; i += 1; }
                'h' => { long = Some(false); size = 2; }
                'z' | 'j' | 't' | 'q' | 'L' => size = 8,
                'I' if ch(i + 1) == '6' => { size = 8; i += 2; }
                'I' if ch(i + 1) == '3' => i += 2,
                'I' => size = 8,
                _ => break,
            }
            i += 1;
        }
        let k = ch(i);
        i += 1;
        let mut sign = String::new();
        let mut body;
        let mut number = false;
        match k {
            '%' => { out.push('%'); continue; }
            'd' | 'i' => {
                let v = next();
                let v = match size { 1 => v as i8 as i64, 2 => v as i16 as i64, 4 => v as i32 as i64, _ => v as i64 };
                sign = if v < 0 { "-" } else if plus { "+" } else if space { " " } else { "" }.into();
                body = v.unsigned_abs().to_string();
                number = true;
            }
            'u' | 'x' | 'X' | 'o' | 'b' => {
                let v = next();
                let v = match size { 1 => v as u8 as u64, 2 => v as u16 as u64, 4 => v as u32 as u64, _ => v };
                body = match k { 'x' => format!("{v:x}"), 'X' => format!("{v:X}"), 'o' => format!("{v:o}"), 'b' => format!("{v:b}"), _ => v.to_string() };
                if alt && v != 0 { sign = match k { 'x' => "0x", 'X' => "0X", 'o' => "0", _ => "" }.into(); }
                number = true;
            }
            'p' => body = format!("{:016X}", next()),
            'c' | 'C' => { let v = next() as u32; body = char::from_u32(if long.unwrap_or(wide_fmt ^ (k == 'C')) { v & 0xFFFF } else { v & 0xFF }).unwrap_or('?').to_string(); }
            's' | 'S' => {
                let p = next() as usize;
                let w = long.unwrap_or(wide_fmt ^ (k == 'S'));
                let max = prec.unwrap_or(usize::MAX);
                body = if p == 0 { "(null)".into() } else if w { let mut n = 0; while n < max && unsafe { rd::<u16>(p + n * 2) } != 0 { n += 1; } unsafe { String::from_utf16_lossy(std::slice::from_raw_parts(p as W, n)) } }
                    else { let mut n = 0; while n < max && unsafe { rd::<u8>(p + n) } != 0 { n += 1; } unsafe { String::from_utf8_lossy(std::slice::from_raw_parts(p as A, n)).into_owned() } };
            }
            'f' | 'F' | 'e' | 'E' | 'g' | 'G' | 'a' => {
                let v = f64::from_bits(next());
                sign = if v.is_sign_negative() && !v.is_nan() { "-" } else if plus { "+" } else if space { " " } else { "" }.into();
                body = float(v.abs(), k, prec.unwrap_or(6), alt);
                zero &= v.is_finite();
                prec = None;
                number = true;
            }
            'n' => { let p = next() as *mut i32; unsafe { give(p, out.len() as i32) }; continue; }
            _ => { out.push(k); continue; }
        }
        if number && let Some(p) = prec { zero = false; while body.len() < p { body.insert(0, '0'); } if p == 0 && body == "0" { body.clear(); } }
        let pad = (width as usize).saturating_sub(sign.chars().count() + body.chars().count());
        if left { out += &sign; out += &body; out.extend(std::iter::repeat_n(' ', pad)); }
        else if zero { out += &sign; out.extend(std::iter::repeat_n('0', pad)); out += &body; }
        else { out.extend(std::iter::repeat_n(' ', pad)); out += &sign; out += &body; }
    }
    out
}
fn float(v: f64, k: char, p: usize, alt: bool) -> String {
    if !v.is_finite() { let s = if v.is_nan() { "nan" } else { "inf" }; return if k.is_uppercase() { s.to_uppercase() } else { s.into() }; }
    let exp = |p: usize| { let s = format!("{v:.p$e}"); let (m, e) = s.split_once('e').unwrap(); let e: i32 = e.parse().unwrap(); (format!("{m}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs()), e) };
    let s = match k.to_ascii_lowercase() {
        'f' => format!("{v:.p$}"),
        'e' => exp(p).0,
        _ => {
            let p = p.max(1);
            let e = if v == 0.0 { 0 } else { exp(p - 1).1 };
            let s = if e < -4 || e >= p as i32 { exp(p - 1).0 } else { format!("{v:.*}", (p as i32 - 1 - e).max(0) as usize) };
            if alt || !s.contains('.') { s } else { let (m, e) = s.split_once('e').map_or((s.as_str(), String::new()), |(m, e)| (m, format!("e{e}"))); format!("{}{e}", m.trim_end_matches('0').trim_end_matches('.')) }
        }
    };
    if k.is_uppercase() { s.to_uppercase() } else { s }
}
pub unsafe fn format_a(f: A, va: *const u64) -> String { unsafe { format(&astr(f).chars().map(|c| c as u32).collect::<Vec<_>>(), va, false) } }
pub unsafe fn format_w(f: W, va: *const u64) -> String { unsafe { format(&wstr(f).chars().map(|c| c as u32).collect::<Vec<_>>(), va, true) } }
