//! AXIOM's own lettering. Every glyph is a handful of pen strokes (original to this
//! project); the build turns ASCII into smooth bitmaps at the sizes the system uses, and ships the strokes of
//! every letter in `strokes.bin`, which `draw.rs` draws when needed.
//!
//! Units: capitals run from y=0 to y=10 (the baseline), small letters start at y=3.4,
//! tails reach y=13. Commands: M/L move and line, Q curve, A cx cy rx ry from to (degrees,
//! 0 = right, 90 = down), O cx cy rx ry ellipse.

const GLYPHS: &[(char, &str)] = &[
    ('!', "M0 0 L0 6.8 M0 9.8 L0 10"), ('"', "M0 0 L0 2.8 M2.4 0 L2.4 2.8"),
    ('#', "M2 1 L1 9.5 M5 1 L4 9.5 M0.3 3.6 L6 3.6 M0 6.8 L5.7 6.8"),
    ('$', "A3 3.1 2.6 2 -30 -270 A3 7.2 2.8 2.1 -90 150 M3 -0.4 L3 10.6"),
    ('%', "M6.5 0 L0.5 10 O1.5 2 1.5 2 O5.5 8 1.5 2"),
    ('&', "M6.6 10 L1.6 3.8 A2.8 2.2 1.8 2.2 140 400 L1.2 5.8 A2.7 7.6 2.6 2.4 -140 -310 L6.4 5.4"),
    ('\'', "M0 0 L0 2.8"), ('(', "M2.4 -1 Q-1.8 5 2.4 11.6"), (')', "M0 -1 Q4.2 5 0 11.6"),
    ('*', "M2.6 0.4 L2.6 5.6 M0.3 1.7 L4.9 4.3 M4.9 1.7 L0.3 4.3"), ('+', "M3 2.8 L3 8.8 M0 5.8 L6 5.8"),
    (',', "M0.9 9.6 L0.2 12"), ('-', "M0 6 L4 6"), ('.', "M0 9.8 L0 10"), ('/', "M4.8 -0.6 L0 11"),
    ('0', "O3 5 3 5 M2.1 6.6 L3.9 3.4"), ('1', "M0.4 2 L2.9 0 L2.9 10 M0.6 10 L5.2 10"),
    ('2', "A3 2.8 2.8 2.8 -165 30 L0.2 10 L6 10"), ('3', "A2.8 2.45 2.5 2.45 -150 90 A2.8 7.45 3 2.55 -90 150"),
    ('4', "M4.5 10 L4.5 0 L0 7 L6 7"), ('5', "M5.4 0 L1 0 L0.6 4.6 A2.9 6.7 3 3.3 -140 145"),
    ('6', "O3 6.8 2.9 3.2 M4.8 0 Q0.5 2.2 0.1 6.8"), ('7', "M0 0 L6 0 L2 10"),
    ('8', "O3 2.45 2.5 2.45 O3 7.4 3 2.6"), ('9', "O3 3.2 2.9 3.2 M5.9 3.2 Q5.5 7.8 1.2 10"),
    (':', "M0 4.4 L0 4.6 M0 9.8 L0 10"), (';', "M0.9 4.4 L0.9 4.6 M0.9 9.6 L0.2 12"),
    ('<', "M5 2 L0 5.8 L5 9.6"), ('=', "M0 4.2 L6 4.2 M0 7.4 L6 7.4"), ('>', "M0 2 L5 5.8 L0 9.6"),
    ('?', "A2.6 2.6 2.6 2.6 -170 60 Q2.6 5.6 2.6 7 M2.6 9.8 L2.6 10"),
    ('@', "O4.1 5.6 1.7 2 M5.8 3.6 L5.8 6.6 Q6 8 7.2 7.2 Q8.2 6 7.8 4 A4.1 5.4 3.9 5 -20 -300"),
    ('A', "M0 10 L3.1 0 L6.2 10 M1.1 6.6 L5.1 6.6"),
    ('B', "M0 0 L0 10 L3.2 10 A3.2 7.4 2.6 2.6 90 -90 L0 4.8 M3 4.8 A3 2.4 2.3 2.4 90 -90 L0 0"),
    ('C', "A3.3 5 3.3 5 -48 -312"), ('D', "M0 0 L0 10 L2 10 A2 5 4.2 5 90 -90 L0 0"),
    ('E', "M5.4 0 L0 0 L0 10 L5.4 10 M0 4.9 L4.8 4.9"), ('F', "M5.4 0 L0 0 L0 10 M0 4.9 L4.6 4.9"),
    ('G', "A3.3 5 3.3 5 -48 -350 L6.5 5.6 L3.7 5.6"), ('H', "M0 0 L0 10 M6 0 L6 10 M0 4.9 L6 4.9"),
    ('I', "M0 0 L3 0 M1.5 0 L1.5 10 M0 10 L3 10"), ('J', "M4.5 0 L4.5 7.3 A2.3 7.3 2.2 2.7 0 160"),
    ('K', "M0 0 L0 10 M5.6 0 L0 6 M2 4.3 L6 10"), ('L', "M0 0 L0 10 L5.2 10"),
    ('M', "M0 10 L0 0 L3.5 6 L7 0 L7 10"), ('N', "M0 10 L0 0 L6 10 L6 0"), ('O', "O3.4 5 3.4 5"),
    ('P', "M0 10 L0 0 L3.2 0 A3.2 2.8 2.7 2.8 -90 90 L0 5.6"), ('Q', "O3.4 5 3.4 5 M4.2 7.4 L6.8 10.6"),
    ('R', "M0 10 L0 0 L3.2 0 A3.2 2.7 2.6 2.7 -90 90 L0 5.4 M3 5.4 L6 10"),
    ('S', "A3 2.5 2.7 2.5 -30 -270 A3 7.45 2.9 2.55 -90 155"), ('T', "M0 0 L6.4 0 M3.2 0 L3.2 10"),
    ('U', "M0 0 L0 6.8 A3 6.8 3 3.2 180 0 L6 0"), ('V', "M0 0 L3.1 10 L6.2 0"),
    ('W', "M0 0 L2 10 L4 2.4 L6 10 L8 0"), ('X', "M0 0 L6 10 M6 0 L0 10"),
    ('Y', "M0 0 L3 5 L6 0 M3 5 L3 10"), ('Z', "M0.2 0 L6 0 L0 10 L6.2 10"),
    ('[', "M2.4 -1 L0 -1 L0 11.6 L2.4 11.6"), ('\\', "M0 -0.6 L4.8 11"), (']', "M0 -1 L2.4 -1 L2.4 11.6 L0 11.6"),
    ('^', "M0 4 L2.6 0 L5.2 4"), ('_', "M0 11.8 L6 11.8"), ('`', "M0 0 L1.6 2"),
    ('a', "O2.6 6.7 2.6 3.3 M5.2 3.4 L5.2 10"), ('b', "M0 0 L0 10 O2.6 6.7 2.6 3.3"),
    ('c', "A2.7 6.7 2.7 3.3 -48 -312"), ('d', "M5.2 0 L5.2 10 O2.6 6.7 2.6 3.3"),
    ('e', "M0 6.7 L5.3 6.7 A2.65 6.7 2.65 3.3 0 -312"), ('f', "M4 0.2 Q1.6 -0.4 1.6 2.6 L1.6 10 M0 3.5 L3.6 3.5"),
    ('g', "O2.6 6.7 2.6 3.3 M5.2 3.4 L5.2 10.4 A2.6 10.4 2.6 2.7 0 150"),
    ('h', "M0 0 L0 10 M0 6 A2.5 6 2.5 2.6 180 360 L5 10"), ('i', "M0 3.5 L0 10 M0 0.7 L0 0.9"),
    ('j', "M2 3.5 L2 11 Q2 13.2 0 13 M2 0.7 L2 0.9"), ('k', "M0 0 L0 10 M4.6 3.5 L0 7.4 M1.9 6 L5 10"),
    ('l', "M0 0 L0 8.4 Q0 10 1.6 10"),
    ('m', "M0 3.4 L0 10 M0 5.7 A1.9 5.7 1.9 2.3 180 360 L3.8 10 M3.8 5.7 A5.7 5.7 1.9 2.3 180 360 L7.6 10"),
    ('n', "M0 3.4 L0 10 M0 6 A2.5 6 2.5 2.6 180 360 L5 10"), ('o', "O2.8 6.7 2.8 3.3"),
    ('p', "M0 3.4 L0 13.2 O2.6 6.7 2.6 3.3"), ('q', "M5.2 3.4 L5.2 13.2 O2.6 6.7 2.6 3.3"),
    ('r', "M0 3.4 L0 10 M0 6.2 Q0.3 3.3 3.2 3.5"), ('s', "A2.4 5.05 2.1 1.65 -30 -270 A2.4 8.35 2.3 1.65 -90 155"),
    ('t', "M1.5 1 L1.5 8.3 Q1.5 10 3.6 9.9 M0 3.5 L3.5 3.5"), ('u', "M0 3.4 L0 7.4 A2.5 7.4 2.5 2.6 180 0 M5 3.4 L5 10"),
    ('v', "M0 3.4 L2.6 10 L5.2 3.4"), ('w', "M0 3.4 L1.8 10 L3.7 4.6 L5.6 10 L7.4 3.4"),
    ('x', "M0 3.4 L5 10 M5 3.4 L0 10"), ('y', "M0 3.4 L2.7 10 M5.3 3.4 L2 11.6 Q1.4 13.2 0 13"),
    ('z', "M0.2 3.4 L5 3.4 L0 10 L5.2 10"),
    ('{', "M3 -1 Q1.4 -1 1.4 1 L1.4 3.6 Q1.4 5.3 0 5.3 Q1.4 5.3 1.4 7 L1.4 9.6 Q1.4 11.6 3 11.6"),
    ('|', "M0 -1 L0 12"), ('}', "M0 -1 Q1.6 -1 1.6 1 L1.6 3.6 Q1.6 5.3 3 5.3 Q1.6 5.3 1.6 7 L1.6 9.6 Q1.6 11.6 0 11.6"),
    ('~', "M0 6.6 Q1.6 4.4 3 5.8 Q4.4 7.2 6 5"),
];

type Seg = (f64, f64, f64, f64);

fn strokes(path: &str) -> Vec<Seg> {
    let mut toks = Vec::new();
    let mut cur = String::new();
    for c in path.chars() {
        if c.is_ascii_alphabetic() || c == ' ' {
            if !cur.is_empty() { toks.push(std::mem::take(&mut cur)); }
            if c != ' ' { toks.push(c.to_string()); }
        } else { cur.push(c); }
    }
    if !cur.is_empty() { toks.push(cur); }
    let mut out = Vec::new();
    let (mut x, mut y, mut i, mut fresh) = (0.0, 0.0, 0usize, true);
    while i < toks.len() {
        let cmd = toks[i].clone();
        i += 1;
        let n = match cmd.as_str() { "M" | "L" => 2, "Q" | "O" => 4, "A" => 6, _ => panic!("bad stroke {path}") };
        let a: Vec<f64> = toks[i..i + n].iter().map(|t| t.parse().unwrap()).collect();
        i += n;
        match cmd.as_str() {
            "M" => { x = a[0]; y = a[1]; fresh = false; }
            "L" => { out.push((x, y, a[0], a[1])); x = a[0]; y = a[1]; }
            "Q" => { let (sx, sy) = (x, y);
                for k in 1..=12 { let t = k as f64 / 12.0; let u = 1.0 - t;
                    let (px, py) = (u*u*sx + 2.0*u*t*a[0] + t*t*a[2], u*u*sy + 2.0*u*t*a[1] + t*t*a[3]);
                    out.push((x, y, px, py)); x = px; y = py; } }
            _ => { let (f, t, join) = if n == 6 { (a[4], a[5], !fresh) } else { (0.0, 360.0, false) };
                for k in 0..=32 { let r = (f + (t - f) * k as f64 / 32.0).to_radians();
                    let (px, py) = (a[0] + a[2] * r.cos(), a[1] + a[3] * r.sin());
                    // An arc continues the current stroke only when it starts where the pen is.
                    let near = (px - x).hypot(py - y) < 0.6;
                    if k > 0 || (join && near) { out.push((x, y, px, py)); }
                    x = px; y = py; }
                fresh = false; }
        }
    }
    out
}

/// Bitmap font file: cell width, cell height, then for each of the 95 printable ASCII
/// characters its advance and `width * height` coverage bytes.
pub fn render(cell_w: usize, cell_h: usize, scale: f64, weight: f64, mono: bool) -> Vec<u8> {
    let top = (cell_h as f64 - 13.4 * scale) / 2.0 + scale * 0.6;
    let mut out = vec![cell_w as u8, cell_h as u8];
    for code in 32u8..127 {
        let segs = GLYPHS.iter().find(|g| g.0 == code as char).map(|g| strokes(g.1)).unwrap_or_default();
        let lo = segs.iter().fold(f64::MAX, |m, s| m.min(s.0).min(s.2));
        let hi = segs.iter().fold(f64::MIN, |m, s| m.max(s.0).max(s.2));
        let width = if segs.is_empty() { 2.4 } else { hi - lo };
        // The widest letters are squeezed a little to fit a fixed-width cell.
        let sx = if mono { scale.min((cell_w as f64 - weight - 0.6) / width.max(0.1)) } else { scale };
        let bearing = scale * 1.12;
        let adv = if mono { cell_w as f64 } else { (width * scale + 2.0 * bearing).round() };
        let left = if mono { (cell_w as f64 - width * sx) / 2.0 } else { (adv - width * sx) / 2.0 };
        out.push(adv as u8);
        for py in 0..cell_h {
            for px in 0..cell_w {
                let (cx, cy) = (px as f64 + 0.5, py as f64 + 0.5);
                let mut best = f64::MAX;
                for s in &segs {
                    let (x0, y0) = ((s.0 - lo) * sx + left, s.1 * scale + top);
                    let (x1, y1) = ((s.2 - lo) * sx + left, s.3 * scale + top);
                    let (dx, dy) = (x1 - x0, y1 - y0);
                    let len = dx * dx + dy * dy;
                    let t = if len < 1e-9 { 0.0 } else { (((cx - x0) * dx + (cy - y0) * dy) / len).clamp(0.0, 1.0) };
                    best = best.min((cx - x0 - t * dx).hypot(cy - y0 - t * dy));
                }
                out.push(((weight / 2.0 + 0.5 - best).clamp(0.0, 1.0) * 255.0) as u8);
            }
        }
    }
    out
}

/// Every letter: its strokes, joined up, and how much room it takes.
fn letters() -> Vec<(char, Vec<Seg>, f64)> {
    let room = |s: &[Seg]| if s.is_empty() { 2.4 } else { s.iter().fold(f64::MIN, |m, s| m.max(s.0).max(s.2)) - s.iter().fold(f64::MAX, |m, s| m.min(s.0).min(s.2)) } + 2.24;
    let mut v: Vec<_> = GLYPHS.iter().map(|g| (g.0, strokes(g.1))).chain([(' ', vec![])]).map(|(c, s)| { let r = room(&s); (c, s, r) }).collect();
    v.sort_by_key(|l| l.0);
    assert!(v.is_sorted_by(|a, b| a.0 < b.0), "a letter is there twice");
    v
}
/// All letters as the points a pen goes through, for `draw.rs`, which says how it reads them.
pub fn strokes_file() -> Vec<u8> {
    let all = letters();
    let mut out = b"AXPEN001".to_vec();
    out.extend((all.len() as u32).to_le_bytes());
    let mut points: Vec<u8> = Vec::new();
    let from = out.len() + all.len() * 12;
    let whole = |v: f64| (v * 1000.0).round() as i16;
    for (c, segs, room) in &all {
        let at = points.len();
        let mut pen = None;
        for s in segs {
            let (a, z) = ((whole(s.0), whole(s.1)), (whole(s.2), whole(s.3)));
            for (kind, p) in [(0, a), (1, z)] { if kind == 1 || pen != Some(p) { points.push(kind); points.extend(p.0.to_le_bytes()); points.extend(p.1.to_le_bytes()); } }
            pen = Some(z);
        }
        out.extend((*c as u32).to_le_bytes());
        out.extend(((from + at) as u32).to_le_bytes());
        out.extend((((points.len() - at) / 5) as u16).to_le_bytes());
        out.extend((whole(*room) as u16).to_le_bytes());
    }
    out.extend(points);
    out
}

/// Writes the fonts the system uses into `dir`: ready-made ASCII in four sizes, and the strokes of every letter.
pub fn write_all(dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let put = |name: &str, data: Vec<u8>| {
        let path = dir.join(name);
        // Leave unchanged files alone so nothing is recompiled for no reason.
        if std::fs::read(&path).ok().as_deref() != Some(&data[..]) { std::fs::write(path, data)?; }
        Ok::<_, std::io::Error>(())
    };
    put("mono.bin", render(9, 18, 1.12, 1.35, true))?;
    put("ui.bin", render(15, 20, 1.14, 1.35, false))?;
    put("bold.bin", render(16, 20, 1.14, 2.0, false))?;
    put("big.bin", render(40, 48, 3.0, 4.2, false))?;
    put("strokes.bin", strokes_file())
}
