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

/// Letters and signs beyond ASCII that have strokes of their own.
const MORE: &[(char, &str)] = &[
    // Western, Central and Northern European.
    ('¡', "M0 3.4 L0 3.6 M0 6.6 L0 13.2"), ('¢', "A2.7 6.7 2.7 3.3 -48 -312 M2.9 1.8 L2.9 11.6"),
    ('£', "M5.6 1.6 A3.6 2.8 2.2 2.8 -30 -180 L1.4 7.4 Q1.4 9.2 0 10 L6 10 M0 5.4 L4.6 5.4"),
    ('¤', "O3 5.6 2 2 M0.4 3 L1.5 4.1 M5.6 3 L4.5 4.1 M0.4 8.2 L1.5 7.1 M5.6 8.2 L4.5 7.1"),
    ('¥', "M0 0 L3 5 L6 0 M3 5 L3 10 M0.4 5.4 L5.6 5.4 M0.4 7.6 L5.6 7.6"), ('¦', "M0 -1 L0 4.2 M0 6.8 L0 12"),
    ('§', "A2.4 1.6 2 1.6 -20 -240 Q5 5 4.6 6.4 Q4.2 7.6 3 7.8 M1.4 3 Q0 4 0.2 5.2 Q0.4 6.4 3.6 7.9 A2.4 9.9 2.1 1.8 -50 160"),
    ('«', "M2.6 3.8 L0 6.6 L2.6 9.4 M5.8 3.8 L3.2 6.6 L5.8 9.4"), ('»', "M0 3.8 L2.6 6.6 L0 9.4 M3.2 3.8 L5.8 6.6 L3.2 9.4"),
    ('¬', "M0 5 L6 5 L6 7.8"), ('\u{ad}', "M0 6 L4 6"), ('°', "O1.6 1.8 1.6 1.8"), ('±', "M3 1.8 L3 7 M0 4.4 L6 4.4 M0 9.6 L6 9.6"),
    ('µ', "M0 3.4 L0 13 M0 7.4 A2.5 7.4 2.5 2.6 180 0 M5 3.4 L5 10"), ('¶', "M5.6 11.6 L5.6 0 L2.8 0 A2.8 2.7 2.8 2.7 -90 -270 L3.4 5.4 M3.4 0 L3.4 11.6"),
    ('·', "M0 5.9 L0 6.1"), ('¿', "M3 3.4 L3 3.6 M3 6 L3 7.2 Q3 8 1.6 8.9 A2.6 10.9 2.6 2.4 -130 -350"),
    ('×', "M0.4 3.2 L5.6 8.4 M5.6 3.2 L0.4 8.4"), ('÷', "M0 5.8 L6 5.8 M3 2.7 L3 2.9 M3 8.7 L3 8.9"),
    ('Æ', "M0 10 L4 0 L8.4 0 M4.4 0 L4.4 10 L8.6 10 M4.4 4.9 L8 4.9 M1.4 6.6 L4.4 6.6"),
    ('Ð', "M1 0 L1 10 L3 10 A3 5 4.2 5 90 -90 L1 0 M-0.6 4.9 L3.4 4.9"), ('Ø', "O3.4 5 3.4 5 M0.4 10.4 L6.4 -0.4"), ('Þ', "M0 0 L0 10 M0 2.2 L3.2 2.2 A3.2 4.9 2.7 2.7 -90 90 L0 7.6"),
    ('ß', "M0 10 L0 2.6 A2.3 2.4 2.3 2.4 180 380 Q4.2 4 2.6 4.5 Q5.3 5 5.3 7.3 Q5.3 10 2.4 10"),
    ('ẞ', "M0 10 L0 2.8 A2.8 2.8 2.8 2.8 180 310 L2.8 4.2 Q5.8 4.4 5.8 7.2 Q5.8 10 2.4 10"),
    ('æ', "M0.4 4.4 Q1.4 3.4 2.6 3.4 Q4.2 3.4 4.2 5.4 L4.2 8 M4.2 6.6 L2.4 6.6 A2.2 8.3 2.2 1.7 -90 -270 Q4.2 10 4.2 7.6 M4.2 6.7 L8.6 6.7 A6.4 6.7 2.2 3.3 0 -312"),
    ('ð', "O2.7 6.9 2.7 3.1 M1.4 0.2 Q5.4 2 5.4 6.9 M0.8 2.6 L4 0.6"), ('ø', "O2.8 6.7 2.8 3.3 M0.2 10.4 L5.4 3"),
    ('þ', "M0 0 L0 13.2 O2.6 6.7 2.6 3.3"), ('đ', "M5.2 0 L5.2 10 O2.6 6.7 2.6 3.3 M2.8 1.8 L6.6 1.8"), ('Đ', "M1 0 L1 10 L3 10 A3 5 4.2 5 90 -90 L1 0 M-0.6 4.9 L3.4 4.9"),
    ('Ħ', "M0.8 0 L0.8 10 M6.4 0 L6.4 10 M0.8 5.2 L6.4 5.2 M-0.4 2.5 L7.6 2.5"), ('ħ', "M0.8 0 L0.8 10 M0.8 6 A3.3 6 2.5 2.6 180 360 L5.8 10 M-0.8 1.8 L3 1.8"),
    ('ı', "M0 3.4 L0 10"), ('ȷ', "M2 3.4 L2 11 Q2 13.2 0 13"),
    ('Ĳ', "M0 0 L0 10 M6 0 L6 7.3 A4 7.3 2 2.7 0 160"), ('ĳ', "M0 3.5 L0 10 M0 0.7 L0 0.9 M4 3.5 L4 11 Q4 13.2 2 13 M4 0.7 L4 0.9"),
    ('ĸ', "M0 3.4 L0 10 M4.6 3.4 L0 7.4 M1.9 6 L5 10"), ('Ł', "M0.8 0 L0.8 10 L6 10 M-0.6 6.2 L3.4 3.8"), ('ł', "M1.6 0 L1.6 10 M0 6 L3.2 3.8"),
    ('Ŀ', "M0 0 L0 10 L5.2 10 M3.6 4.9 L3.6 5.1"), ('ŀ', "M0 0 L0 8.4 Q0 10 1.6 10 M2.4 4.9 L2.4 5.1"),
    ('ŉ', "M0.6 0 L0 2.4 M2 3.4 L2 10 M2 6 A4.5 6 2.5 2.6 180 360 L7 10"), ('Ŋ', "M0 10 L0 0 M0 3 A3 3 3 3 180 360 L6 10.4 Q6 12.4 3.6 12.2"),
    ('ŋ', "M0 3.4 L0 10 M0 6 A2.5 6 2.5 2.6 180 360 L5 11 Q5 13.2 2.8 13"),
    ('Œ', "M4.6 0 A3.4 5 3.4 5 -80 -280 M4.6 0 L4.6 10 M3.6 0 L8.8 0 M3.6 10 L9 10 M4.6 4.9 L8.4 4.9"), ('œ', "O2.4 6.7 2.4 3.3 M4.8 6.7 L9.2 6.7 A7 6.7 2.2 3.3 0 -312"),
    ('Ŧ', "M0 0 L6.4 0 M3.2 0 L3.2 10 M1 5.2 L5.4 5.2"), ('ŧ', "M1.5 1 L1.5 8.3 Q1.5 10 3.6 9.9 M0 3.5 L3.5 3.5 M0 6.4 L3.3 6.4"), ('ſ', "M4 0.2 Q1.6 -0.4 1.6 2.6 L1.6 10 M0.2 3.5 L1.6 3.5"),
    // What DOS programs use besides.
    ('ƒ', "M5.6 0.3 Q3.4 -0.6 3 2.6 L1.8 10.4 Q1.4 13.2 -0.4 12.6 M0.8 4 L4.8 4"), ('₧', "M0 10 L0 0 L1.6 0 A1.6 2.6 2 2.6 -90 90 L0 5.2 M5.4 2 L5.4 8.4 Q5.4 10 7 9.9 M4 4 L7 4"),
    ('⌐', "M6 5 L0 5 L0 7.8"), ('⌠', "M4.6 1.4 Q4.4 -0.4 3.2 -0.4 Q2 -0.4 2 2 L2 13.4"), ('⌡', "M2.6 -1 L2.6 10.4 Q2.6 12.8 1.4 12.8 Q0.2 12.8 0 11"),
    // Greek.
    ('Γ', "M5.2 0 L0 0 L0 10"), ('Δ', "M0 10 L3.3 0 L6.6 10 L0 10"), ('Θ', "O3.4 5 3.4 5 M2 5 L4.8 5"), ('Λ', "M0 10 L3.1 0 L6.2 10"), ('Ξ', "M0 0 L5.6 0 M0.8 4.9 L4.8 4.9 M0 10 L5.6 10"),
    ('Π', "M0 10 L0 0 L6 0 L6 10"), ('Σ', "M5.6 0 L0 0 L3.2 4.9 L0 10 L5.8 10"), ('Φ', "O3.6 5 3.6 2.9 M3.6 0 L3.6 10"), ('Ψ', "M0 0 L0 3 A3.4 3 3.4 3.4 180 0 L6.8 0 M3.4 0 L3.4 10"),
    ('Ω', "M0 10 L2.2 10 L2.2 9 A3.4 4.3 3.4 4.3 110 430 L4.6 10 L6.8 10"),
    ('α', "O2.5 6.7 2.5 3.3 M5.6 3.4 Q4.9 5 4.9 7.2 Q4.9 9.6 6 10"), ('β', "M0 13.2 L0 2.6 A2.3 2.4 2.3 2.4 180 400 L2 4.7 Q5.2 4.9 5.2 7.4 A2.6 7.4 2.6 2.6 0 180"),
    ('γ', "M0 3.4 L2.7 9.6 M5.3 3.4 L2.7 9.6 L2.7 13.2"), ('δ', "O2.7 7 2.7 3 M4.7 0.7 Q1.2 -0.8 1.2 1.4 Q1.4 2.6 3.6 4.2"),
    ('ε', "M4.4 4.2 Q3.4 3.4 2.4 3.4 Q0.4 3.4 0.4 5 Q0.4 6.5 2.6 6.5 M2.6 6.5 Q0 6.5 0 8.2 Q0 10 2.4 10 Q3.8 10 4.8 9"),
    ('ζ', "M0.6 0 L4.8 0 Q0 4.2 0 8 Q0 10 2.4 10.2 Q4.4 10.4 4.2 11.8 Q4 13 2.8 13"), ('η', "M0 3.4 L0 10 M0 6 A2.5 6 2.5 2.6 180 360 L5 13.2"),
    ('θ', "O2.7 5 2.7 5 M0 5 L5.4 5"), ('ι', "M0 3.4 L0 8.4 Q0 10 1.6 10"), ('κ', "M0 3.4 L0 10 M4.6 3.4 L0 7.4 M1.9 6 L5 10"),
    ('λ', "M0.4 0 Q1.6 0 2.2 1.8 L5.2 10 M2.9 4 L0 10"), ('ν', "M0 3.4 L2.6 10 L5.2 3.4"),
    ('ξ', "M0.8 0 L4.6 0 M3.6 0 Q0.6 0.4 0.6 2.4 Q0.6 4.5 3.6 4.5 Q0 4.6 0 7.6 Q0 10 2.4 10.2 Q4.6 10.4 4.4 11.8 Q4.2 13 3 13"),
    ('π', "M0 3.6 L6 3.6 M1.3 3.6 L1.1 10 M4.6 3.6 L4.6 8.6 Q4.6 10 6 10"), ('ρ', "O2.7 6.7 2.6 3.3 M0.1 6.7 L0.1 13.2"),
    ('ς', "M4.8 4 A2.7 6.4 2.7 3 -50 -200 Q0.6 9.2 2.8 9.8 Q4.6 10.4 4.4 11.8 Q4.2 13 3 13"), ('σ', "O2.7 6.7 2.7 3.3 M2.7 3.4 L6.2 3.4"),
    ('τ', "M0 3.6 L5 3.6 M2.5 3.6 L2.5 8.4 Q2.5 10 4.2 10"), ('υ', "M0 3.4 L0 7.4 A2.5 7.4 2.5 2.6 180 0 Q5 4.6 4.4 3.4"),
    ('φ', "M2.2 3.5 Q0 4.2 0 6.9 Q0 10 3 10 Q6 10 6 6.7 Q6 3.4 4.4 3.4 Q3 3.4 3 5.4 L3 13.2"), ('χ', "M0 3.4 L5 13.2 M5 3.4 L0 13.2"),
    ('ψ', "M0 3.4 L0 6.8 A3 6.8 3 3.2 180 0 L6 3.4 M3 2.4 L3 13.2"), ('ω', "M1.4 3.4 Q0 4.6 0 7 Q0 10 1.8 10 Q3.5 10 3.5 7 L3.5 6 M3.5 7 Q3.5 10 5.2 10 Q7 10 7 7 Q7 4.6 5.6 3.4"),
    // Cyrillic.
    ('Ђ', "M0 0 L5.4 0 M2 0 L2 10 M2 6 Q2.6 4 4.6 4 Q6.8 4 6.8 7 Q6.8 10.4 4.6 11"), ('Є', "A3.3 5 3.3 5 -48 -312 M0 4.9 L4 4.9"),
    ('Љ', "M0 10 Q1.4 10 1.5 7 L1.6 0 L5 0 L5 10 L6.2 10 A6.2 7.4 2.6 2.6 90 -90 L5 4.8"), ('Њ', "M0 0 L0 10 M5 0 L5 10 L6.2 10 A6.2 7.4 2.6 2.6 90 -90 L0 4.8"),
    ('Ћ', "M0 0 L5.4 0 M2 0 L2 10 M2 6.4 A4.4 6.4 2.4 2.4 180 360 L6.8 10"), ('Џ', "M0 0 L0 10 L6 10 L6 0 M3 10 L3 12.2"),
    ('Б', "M5.2 0 L0 0 L0 10 L3 10 A3 7.3 2.7 2.7 90 -90 L0 4.6"), ('Д', "M0 12 L0 10 L7 10 L7 12 M1 10 Q2 7 2 0 L5.8 0 L5.8 10"),
    ('Ж', "M4 0 L4 10 M0.2 0 L4 5 L0 10 M7.8 0 L4 5 L8 10"), ('З', "A2.7 2.45 2.5 2.45 -150 90 A2.7 7.45 2.9 2.55 -90 150"), ('И', "M0 0 L0 10 L6 0 L6 10"),
    ('Л', "M0 10 Q1.6 10 1.7 6.5 L1.9 0 L6 0 L6 10"), ('У', "M0 0 L3.1 6.4 M6 0 L2.8 7.8 Q2 10 0.4 10"), ('Ф', "O3.6 5 3.6 2.9 M3.6 0 L3.6 10"),
    ('Ц', "M0 0 L0 10 L6.6 10 L6.6 12 M5.4 0 L5.4 10"), ('Ч', "M0 0 L0 3.4 Q0 5.6 2.4 5.6 L5.6 5.6 M5.6 0 L5.6 10"),
    ('Ш', "M0 0 L0 10 L7.4 10 L7.4 0 M3.7 0 L3.7 10"), ('Щ', "M0 0 L0 10 L8.4 10 L8.4 12 M7.2 0 L7.2 10 M3.6 0 L3.6 10"),
    ('Ъ', "M0 0 L1.8 0 L1.8 10 L4.6 10 A4.6 7.4 2.6 2.6 90 -90 L1.8 4.8"), ('Ы', "M0 0 L0 10 L2.4 10 A2.4 7.4 2.4 2.6 90 -90 L0 4.8 M7.2 0 L7.2 10"), ('Ь', "M0 0 L0 10 L3 10 A3 7.4 2.6 2.6 90 -90 L0 4.8"),
    ('Э', "A2.7 5 3.3 5 -132 132 M2 4.9 L6 4.9"), ('Ю', "M0 0 L0 10 M0 4.9 L2.2 4.9 O5 5 2.8 5"), ('Я', "M5.6 10 L5.6 0 L2.6 0 A2.6 2.7 2.6 2.7 -90 -270 L5.6 5.4 M2.8 5.4 L0 10"),
    ('б', "M4.8 0 Q4.4 1 2.8 1.2 Q0 1.6 0 6.7 O2.7 6.8 2.7 3.2"), ('в', "M0 3.4 L0 10 L2.8 10 A2.8 8.3 2 1.7 90 -90 L0 6.6 M2.4 6.6 A2.4 5 1.8 1.6 90 -90 L0 3.4"), ('г', "M4 3.4 L0 3.4 L0 10"),
    ('д', "M0 11.8 L0 10 L6 10 L6 11.8 M0.8 10 Q1.6 8 1.6 3.4 L5 3.4 L5 10"), ('ж', "M3.5 3.4 L3.5 10 M0.2 3.4 L3.5 6.7 L0 10 M6.8 3.4 L3.5 6.7 L7 10"),
    ('з', "A2.2 5 2 1.6 -150 90 A2.2 8.3 2.3 1.7 -90 150"), ('и', "M0 3.4 L0 10 L5 3.4 L5 10"), ('к', "M0 3.4 L0 10 M4.4 3.4 L0 7 M1.6 6 L4.8 10"),
    ('л', "M0 10 Q1.3 10 1.4 7 L1.5 3.4 L5 3.4 L5 10"), ('м', "M0 10 L0 3.4 L3 8 L6 3.4 L6 10"), ('н', "M0 3.4 L0 10 M4.8 3.4 L4.8 10 M0 6.6 L4.8 6.6"), ('п', "M0 10 L0 3.4 L4.8 3.4 L4.8 10"),
    ('т', "M0 3.4 L5 3.4 M2.5 3.4 L2.5 10"), ('ф', "O3.4 6.7 3.4 3.3 M3.4 0 L3.4 13.2"), ('ц', "M0 3.4 L0 10 L5.8 10 L5.8 11.8 M4.7 3.4 L4.7 10"), ('ч', "M0 3.4 L0 5.4 Q0 7.2 2 7.2 L4.6 7.2 M4.6 3.4 L4.6 10"),
    ('ш', "M0 3.4 L0 10 L6.6 10 L6.6 3.4 M3.3 3.4 L3.3 10"), ('щ', "M0 3.4 L0 10 L7.6 10 L7.6 11.8 M6.6 3.4 L6.6 10 M3.3 3.4 L3.3 10"),
    ('ъ', "M0 3.4 L1.5 3.4 L1.5 10 L3.8 10 A3.8 8.2 2 1.8 90 -90 L1.5 6.4"), ('ы', "M0 3.4 L0 10 L2 10 A2 8.2 1.9 1.8 90 -90 L0 6.4 M6 3.4 L6 10"), ('ь', "M0 3.4 L0 10 L2.4 10 A2.4 8.2 2 1.8 90 -90 L0 6.4"),
    ('э', "A2.2 6.7 2.7 3.3 -132 132 M1.6 6.7 L4.8 6.7"), ('ю', "M0 3.4 L0 10 M0 6.7 L1.9 6.7 O4.2 6.7 2.3 3.3"), ('я', "M4.6 10 L4.6 3.4 L2.2 3.4 A2.2 5.2 2 1.8 -90 -270 L4.6 7 M2.4 7 L0 10"),
    ('ђ', "M0.8 0 L0.8 10 M0.8 6 A3.3 6 2.5 2.6 180 360 L5.8 11 Q5.8 13.2 3.6 13 M-0.8 1.8 L3 1.8"), ('є', "A2.7 6.7 2.7 3.3 -48 -312 M0 6.7 L3.4 6.7"),
    ('љ', "M0 10 Q1.2 10 1.3 7 L1.4 3.4 L4.4 3.4 L4.4 10 L5.4 10 A5.4 8.2 2 1.8 90 -90 L4.4 6.4"), ('њ', "M0 3.4 L0 10 M4.2 3.4 L4.2 10 L5.2 10 A5.2 8.2 2 1.8 90 -90 L0 6.4"), ('џ', "M0 3.4 L0 10 L5 10 L5 3.4 M2.5 10 L2.5 12"),
    ('Ґ', "M0 10 L0 0 L5.2 0 L5.2 -1.2"), ('ґ', "M0 10 L0 3.4 L4 3.4 L4 1.8"),
    // Signs.
    ('‐', "M0 6 L4 6"), ('‑', "M0 6 L4 6"), ('‒', "M0 6 L6 6"), ('–', "M0 6 L5.4 6"), ('—', "M0 6 L9 6"), ('―', "M0 6 L9 6"), ('‗', "M0 11 L6 11 M0 13 L6 13"),
    ('‘', "M0.7 0 Q-0.2 1 0 2.6"), ('’', "M0.4 0 Q0.7 1.6 -0.2 2.8"), ('‚', "M0.6 9.6 Q0.9 11 0 12.2"), ('‛', "M0 0 Q-0.2 1.6 0.7 2.8"),
    ('“', "M0.7 0 Q-0.2 1 0 2.6 M3 0 Q2.1 1 2.3 2.6"), ('”', "M0.4 0 Q0.7 1.6 -0.2 2.8 M2.7 0 Q3 1.6 2.1 2.8"), ('„', "M0.6 9.6 Q0.9 11 0 12.2 M2.9 9.6 Q3.2 11 2.3 12.2"), ('‟', "M0 0 Q-0.2 1.6 0.7 2.8 M2.3 0 Q2.1 1.6 3 2.8"),
    ('†', "M2.4 0 L2.4 12 M0 3.2 L4.8 3.2"), ('‡', "M2.4 0 L2.4 12 M0 3.2 L4.8 3.2 M0 8.8 L4.8 8.8"), ('•', "O1 6 1 1 O1 6 0.4 0.4"), ('…', "M0 9.8 L0 10 M3 9.8 L3 10 M6 9.8 L6 10"),
    ('′', "M1 0 L0 3"), ('″', "M1 0 L0 3 M3 0 L2 3"), ('‹', "M2.6 3.8 L0 6.6 L2.6 9.4"), ('›', "M0 3.8 L2.6 6.6 L0 9.4"), ('⁄', "M4.8 -0.6 L0 11"),
    ('€', "M6.6 1.6 A4.4 5 3.4 5 -50 -310 M0 3.9 L5 3.9 M0 6.2 L4.6 6.2"),
    ('←', "M8 6 L0 6 M3 3 L0 6 L3 9"), ('↑', "M3 11 L3 1.4 M0 4.4 L3 1.4 L6 4.4"), ('→', "M0 6 L8 6 M5 3 L8 6 L5 9"), ('↓', "M3 1 L3 10.6 M0 7.6 L3 10.6 L6 7.6"),
    ('∀', "M0 0 L3.1 10 L6.2 0 M1.1 3.4 L5.1 3.4"), ('∂', "M0.8 1 Q5.6 -1.6 5.4 6.7 O2.7 6.9 2.7 3.1"), ('∃', "M0 0 L5.4 0 L5.4 10 L0 10 M0.6 4.9 L5.4 4.9"), ('∅', "O3.4 5.6 3.2 3.2 M0.6 9.4 L6.2 1.8"),
    ('∈', "M5.2 2.4 L3.4 2.4 A3.4 5.8 3.4 3.4 -90 -270 L5.2 9.2 M0 5.8 L5 5.8"), ('∉', "M5.2 2.4 L3.4 2.4 A3.4 5.8 3.4 3.4 -90 -270 L5.2 9.2 M0 5.8 L5 5.8 M0.8 11 L4.6 0.8"),
    ('∏', "M0 11.4 L0 0 L6.4 0 L6.4 11.4"), ('∑', "M6 0 L0 0 L3.6 5.7 L0 11.4 L6.2 11.4"), ('−', "M0 5.8 L6 5.8"), ('∓', "M0 2 L6 2 M3 4.6 L3 9.8 M0 7.2 L6 7.2"), ('∙', "M0 5.9 L0 6.1"), ('∘', "O1.6 5.8 1.6 1.8"),
    ('√', "M0 6.6 L1.4 5.8 L3.4 11 L6.4 -0.4 L8.4 -0.4"), ('∞', "O2 6 2 2 O6 6 2 2"), ('∧', "M0 9.6 L3 2 L6 9.6"), ('∨', "M0 2 L3 9.6 L6 2"), ('∩', "M0 9.6 L0 5 A3 5 3 3 180 360 L6 9.6"), ('∪', "M0 2 L0 6.6 A3 6.6 3 3 180 0 L6 2"),
    ('∫', "M4.6 0 Q2.6 -1 2.6 2 L2.2 9.6 Q2.2 12.8 0 12"), ('∴', "M3 3 L3 3.2 M0 8.6 L0 8.8 M6 8.6 L6 8.8"),
    ('≈', "M0 4.8 Q1.6 2.6 3 4 Q4.4 5.4 6 3.2 M0 8.8 Q1.6 6.6 3 8 Q4.4 9.4 6 7.2"), ('≠', "M0 4.2 L6 4.2 M0 7.4 L6 7.4 M4.8 1.4 L1.2 10.2"), ('≡', "M0 2.8 L6 2.8 M0 5.8 L6 5.8 M0 8.8 L6 8.8"),
    ('≤', "M5.4 0.8 L0 4 L5.4 7.2 M0 9.8 L5.4 9.8"), ('≥', "M0 0.8 L5.4 4 L0 7.2 M0 9.8 L5.4 9.8"),
];
/// Letters that look like another one: the new ones, then those they look like, in the same order.
const SAME: &[(&str, &str)] = &[
    ("ΑΒΕΖΗΙΚΜΝΟΡΤΥΧοͿϳ\u{37e}\u{387}", "ABEZHIKMNOPTYXoJj;·"), ("\u{3bc}\u{2206}\u{2126}\u{212b}", "\u{b5}\u{394}\u{3a9}\u{c5}"),
    ("АВГЕКМНОПРСТХЅІЈ", "ABΓEKMHOΠPCTXSIJ"), ("аеорсухѕіјһћ", "aeopcyxsijhħ"),
];
/// Marks, with the middle of the letter at 0 across, and small letters below them.
const MARKS: &[(char, &str)] = &[
    ('´', "M-0.4 2 L0.9 0.1"), ('`', "M0.4 2 L-0.9 0.1"), ('^', "M-1.6 2 L0 0.2 L1.6 2"), ('ˇ', "M-1.6 0.2 L0 2 L1.6 0.2"), ('¨', "M-1.4 0.9 L-1.4 1.1 M1.4 0.9 L1.4 1.1"),
    ('~', "M-2 1.7 Q-1 -0.3 0 1 Q1 2.3 2 0.4"), ('¯', "M-1.8 1.1 L1.8 1.1"), ('˘', "M-1.7 0.2 Q0 3.6 1.7 0.2"), ('˙', "M0 0.9 L0 1.1"), ('˚', "O0 0.9 1 1"), ('˝', "M-1.3 2 L-0.4 0.1 M0.7 2 L1.6 0.1"),
    ('΄', "M0 2 L0.4 0"), ('΅', "M0 1.6 L0.4 -0.6 M-1.7 0.9 L-1.7 1.1 M1.9 0.9 L1.9 1.1"), ('ʻ', "M0.3 0 Q-0.5 0.8 -0.3 2"),
    // These hang below, or stand beside.
    ('¸', "M0.1 10 L-0.2 11.2 Q1.4 11.2 1.2 12.3 Q0.9 13.4 -1 12.9"), ('˛', "M0 10 Q-1.6 11.4 -1.1 12.5 Q-0.5 13.4 0.7 12.8"), (',', "M0.3 11.6 L-0.3 13.3"), ('’', "M0.5 0 L0 2.4"),
];
/// Letters with a mark: the mark, then each new letter after the one it stands on.
const MARKED: &[(char, &str)] = &[
    ('´', "AÁEÉIÍOÓUÚYÝaáeéıíoóuúyýCĆcćLĹlĺNŃnńRŔrŕSŚsśZŹzźГЃгѓКЌкќ"), ('`', "AÀEÈIÌOÒUÙaàeèıìoòuùЕЀИЍеѐиѝ"), ('^', "AÂEÊIÎOÔUÛaâeêıîoôuûCĈcĉGĜgĝHĤhĥJĴȷĵSŜsŝWŴwŵYŶyŷ"),
    ('ˇ', "CČcčDĎEĚeěNŇnňRŘrřSŠsšTŤZŽzž"), ('¨', "AÄEËIÏOÖUÜaäeëıïoöuüyÿYŸΙΪΥΫιϊυϋЕЁеёІЇıї"), ('~', "AÃNÑOÕaãnñoõIĨıĩUŨuũ"), ('¯', "AĀaāEĒeēIĪıīOŌoōUŪuū"),
    ('˘', "AĂaăEĔeĕGĞgğIĬıĭOŎoŏUŬuŭИЙийУЎуў"), ('˙', "CĊcċEĖeėGĠgġIİZŻzż"), ('˚', "AÅaåUŮuů"), ('˝', "OŐoőUŰuű"),
    ('΄', "ΑΆΕΈΗΉΙΊΟΌΥΎΩΏαάεέηήιίοόυύωώ"), ('΅', "ιΐυΰ"), ('ʻ', "gģ"),
    ('¸', "CÇcçSŞsşTŢtţ"), ('˛', "AĄaąEĘeęIĮiįUŲuų"), (',', "GĢKĶkķLĻlļNŅnņRŖrŗSȘsșTȚtț"), ('’', "dďtťLĽlľ"),
];
/// Marks that stand alone: they are letters too.
const ALONE: &[(char, char)] = &[('´', '´'), ('¨', '¨'), ('¯', '¯'), ('¸', '¸'), ('΄', '΄'), ('΅', '΅'), ('ˆ', '^'), ('ˇ', 'ˇ'), ('˘', '˘'), ('˙', '˙'), ('˚', '˚'), ('˛', '˛'), ('˜', '~'), ('˝', '˝')];
/// Signs made of smaller letters: letter, size, how far right, how far down.
const MADE: &[(char, &[(char, f64, f64, f64)])] = &[
    ('ª', &[('a', 0.62, 0.0, -1.8), ('_', 0.6, 0.0, -0.6)]), ('º', &[('o', 0.62, 0.0, -1.8), ('_', 0.6, 0.0, -0.6)]), ('¹', &[('1', 0.55, 0.0, 0.0)]), ('²', &[('2', 0.55, 0.0, 0.0)]), ('³', &[('3', 0.55, 0.0, 0.0)]),
    ('¼', &[('1', 0.5, 0.0, 0.0), ('/', 0.9, 2.0, 0.3), ('4', 0.5, 5.2, 5.0)]), ('½', &[('1', 0.5, 0.0, 0.0), ('/', 0.9, 2.0, 0.3), ('2', 0.5, 5.2, 5.0)]), ('¾', &[('3', 0.5, 0.0, 0.0), ('/', 0.9, 2.2, 0.3), ('4', 0.5, 5.6, 5.0)]),
    ('©', &[('O', 1.0, 0.0, 0.0), ('c', 0.55, 2.0, 1.5)]), ('®', &[('O', 1.0, 0.0, 0.0), ('R', 0.44, 2.2, 2.8)]), ('ⁿ', &[('n', 0.62, 0.0, -1.8)]), ('™', &[('T', 0.5, 0.0, 0.0), ('M', 0.5, 4.4, 0.0)]), ('‰', &[('%', 0.9, 0.0, 1.0), ('o', 0.55, 7.0, 4.5)]),
];
/// Signs that leave room and show nothing.
const BLANK: &[(char, f64)] = &[(' ', 2.4), ('\u{a0}', 2.4), ('\u{2002}', 5.0), ('\u{2003}', 11.0), ('\u{2007}', 6.0), ('\u{2009}', 0.4), ('\u{202f}', 0.4)];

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

fn edges(s: &[Seg]) -> (f64, f64) { s.iter().fold((f64::MAX, f64::MIN), |(a, z), s| (a.min(s.0).min(s.2), z.max(s.0).max(s.2))) }
fn moved(s: &[Seg], f: impl Fn(f64, f64) -> (f64, f64)) -> Vec<Seg> { s.iter().map(|s| { let ((a, b), (c, d)) = (f(s.0, s.1), f(s.2, s.3)); (a, b, c, d) }).collect() }
/// How much of its height a capital, or a tall small letter, keeps below a mark. There is little room above it.
const SHORT: f64 = 0.8;
/// Puts a mark on a letter.
fn marked(base: &[Seg], mark: char) -> Vec<Seg> {
    let m = strokes(MARKS.iter().find(|m| m.0 == mark).unwrap().1);
    let (lo, hi) = edges(base);
    let tall = base.iter().any(|s| s.1.min(s.3) < 1.5);
    let below = |s: &[Seg]| moved(s, |x, y| (x, 10.0 - (10.0 - y) * SHORT));
    let mid = (lo + hi) / 2.0;
    let (base, m) = match mark {
        '˛' => (base.to_vec(), moved(&m, |x, y| (x + hi - 0.4, y))),
        '¸' | ',' => (base.to_vec(), moved(&m, |x, y| (x + mid, y))),
        '’' => (base.to_vec(), moved(&m, |x, y| (x + if hi - lo > 4.0 && tall && base.iter().any(|s| s.1.max(s.3) == 0.0) { hi } else { hi + 1.4 }, y))),
        // Greek capitals have theirs in front.
        '΄' if tall => (base.to_vec(), moved(&m, |x, y| (x + lo - 1.5, y))),
        _ if tall => (below(base), moved(&m, |x, y| (x + mid, (y - 2.0) * 0.8 + 0.55))),
        _ => (base.to_vec(), moved(&m, |x, y| (x + mid, y))),
    };
    [base, m].concat()
}
/// Every letter: its strokes, joined up, and how much room it takes.
pub fn letters() -> Vec<(char, Vec<Seg>, f64)> {
    let mut all: std::collections::BTreeMap<char, Vec<Seg>> = GLYPHS.iter().chain(MORE).map(|g| (g.0, strokes(g.1))).collect();
    let add = |all: &mut std::collections::BTreeMap<char, Vec<Seg>>, c: char, s: Vec<Seg>| assert!(all.insert(c, s).is_none(), "{c} is there twice");
    // Some look like letters that have a mark, and some marks stand on letters that look like others.
    for (new, old) in SAME { for (c, o) in new.chars().zip(old.chars()) { if let Some(s) = all.get(&o).cloned() { add(&mut all, c, s); } } }
    for (mark, on) in MARKED { let on: Vec<char> = on.chars().collect(); for p in on.chunks(2) { let s = marked(all.get(&p[0]).unwrap_or_else(|| panic!("{} isn't there", p[0])), *mark); add(&mut all, p[1], s); } }
    for (new, old) in SAME { assert_eq!(new.chars().count(), old.chars().count(), "{new}"); for (c, o) in new.chars().zip(old.chars()) { if !all.contains_key(&c) { let s = all[&o].clone(); add(&mut all, c, s); } } }
    for (c, m) in ALONE { add(&mut all, *c, strokes(MARKS.iter().find(|k| k.0 == *m).unwrap().1)); }
    for (c, parts) in MADE { let s = parts.iter().flat_map(|(p, size, x, y)| moved(&all[p], |a, b| (a * size + x, b * size + y))).collect(); add(&mut all, *c, s); }
    let mut v: Vec<_> = all.into_iter().map(|(c, s)| { let (lo, hi) = edges(&s); (c, s, hi - lo + 2.24) }).collect();
    v.extend(BLANK.iter().map(|b| (b.0, vec![], b.1 + 2.24)));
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
