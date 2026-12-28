//! Known answers: published examples, and whether our libraries give them. They choose how to work by the processor, so this runs in
//! three places: here, in a program inside AXIOM, and in the kernel. Each example must also come out wrong when one bit is changed.
//! Then whether the generator of random numbers keeps its rules.
use super::{Sum, random::{LASTS, MOMENTS, Random, Source}, stream, sum};

type Check = fn() -> Result<(), &'static str>;
pub const ALL: &[(&str, Check)] = &[("sums", sums), ("chacha20", chacha20), ("the_same_gives_the_same", the_same_gives_the_same), ("old_numbers_stay_secret", old_numbers_stay_secret),
    ("early_numbers", early_numbers), ("not_before_256_bits", not_before_256_bits), ("any_length", any_length)];

/// Reads bytes written as two digits each.
const fn hex<const N: usize>(s: &str) -> [u8; N] {
    const fn digit(b: u8) -> u8 { match b { b'0'..=b'9' => b - b'0', b'a'..=b'f' => b - b'a' + 10, _ => panic!("not a digit") } }
    let (s, mut out, mut i) = (s.as_bytes(), [0; N], 0);
    assert!(s.len() == 2 * N);
    while i < N { out[i] = digit(s[2 * i]) << 4 | digit(s[2 * i + 1]); i += 1; }
    out
}
fn is(right: bool, what: &'static str) -> Result<(), &'static str> { if right { Ok(()) } else { Err(what) } }

/// The examples NIST gives for FIPS 180-4.
fn sums() -> Result<(), &'static str> {
    const NOTHING: [u8; 32] = hex("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    const ONE: [u8; 32] = hex("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    const TWO: [u8; 32] = hex("248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
    const MILLION: [u8; 32] = hex("cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
    is(sum(&[]) == NOTHING && sum(&[b""]) == NOTHING, "nothing")?;
    is(sum(&[b"abc"]) == ONE && sum(&[b"a", b"", b"bc"]) == ONE, "one block")?;
    is(sum(&[b"abb"]) != ONE, "one block, one bit changed")?;
    is(sum(&[b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"]) == TWO, "two blocks")?;
    let mut s = Sum::new();
    for _ in 0..1000 { s.add(&[b'a'; 999]); s.add(b"a"); }
    is(s.end() == MILLION, "a million letters")
}

/// RFC 8439, 2.3.2 and 2.4.2. Both begin with the second block.
fn chacha20() -> Result<(), &'static str> {
    const KEY: [u8; 32] = hex("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f");
    const BLOCK: [u8; 64] = hex("10f1e7e4d13b5915500fdd1fa32071c4c7d1f4c733c068030422aa9ac3d46c4ed2826446079faa0914c2d705d98b02a2b5129cd1de164eb9cbd083e8a2503c4e");
    const TEXT: &[u8; 114] = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
    const HIDDEN: [u8; 114] = hex("6e2e359a2568f98041ba0728dd0d6981e97e7aec1d4360c20a27afccfd9fae0bf91b65c5524733ab8f593dabcd62b3571639d624e65152ab8f530c359f0861d807ca0dbf500d6a6156a38e088a22b65e52bc514d16ccf806818ce91ab77937365af90bbf74a35be6b40b8eedf2785e42874d");
    let mut b = [0; 128];
    stream(&KEY, &hex("000000090000004a00000000"), &mut b);
    is(b[64..] == BLOCK, "a block")?;
    for (at, key) in [(0, true), (31, true), (0, false), (11, false)] {
        let (mut k, mut n) = (KEY, hex("000000090000004a00000000"));
        if key { k[at] ^= 1 } else { n[at] ^= 0x80 }
        stream(&k, &n, &mut b);
        is(b[64..] != BLOCK, "a block, one bit changed")?;
    }
    let mut b = [0; 64 + 114];
    stream(&KEY, &hex("000000000000004a00000000"), &mut b);
    is(TEXT.iter().zip(&b[64..]).zip(&HIDDEN).all(|((t, k), h)| t ^ k == *h), "a text")
}

type Said = (Source, [u8; 32]);
/// A bit of everything: enough to be ready.
const ALL_KINDS: [Said; 5] = [(Source::Known, [1; 32]), (Source::Early, [2; 32]), (Source::Processor, [3; 32]), (Source::Moment, [4; 32]), (Source::Device, [5; 32])];
fn after(all: &[Said]) -> Random { let mut r = Random::new(); for (s, b) in all { r.mix(*s, b); } r }
fn next(r: &mut Random, now: u64) -> [u8; 32] { let mut b = [0; 32]; r.fill(now, &mut b); b }

/// The generator adds nothing of its own, and whatever it is given makes a difference: each bit, its order, where it came from.
fn the_same_gives_the_same() -> Result<(), &'static str> {
    let first = next(&mut after(&ALL_KINDS), 0);
    is(after(&ALL_KINDS).look(0) && first != [0; 32], "it isn't ready")?;
    is(next(&mut after(&ALL_KINDS), 0) == first, "the same gave something else")?;
    for i in 0..ALL_KINDS.len() {
        for bit in [0, 100, 255] {
            let mut other = ALL_KINDS;
            other[i].1[bit / 8] ^= 1 << (bit % 8);
            is(next(&mut after(&other), 0) != first, "a changed bit made no difference")?;
        }
    }
    let mut other = ALL_KINDS;
    other.swap(3, 4);
    is(next(&mut after(&other), 0) != first, "the order made no difference")?;
    // The same bytes in other pieces, and from elsewhere.
    let (mut whole, mut parts) = (after(&ALL_KINDS), after(&ALL_KINDS));
    whole.mix(Source::Known, b"abcd");
    parts.mix(Source::Known, b"ab");
    parts.mix(Source::Known, b"cd");
    is(next(&mut whole, 0) != next(&mut parts, 0), "where one piece ends made no difference")
}

/// Whoever gets hold of the state can't work out what was given before.
fn old_numbers_stay_secret() -> Result<(), &'static str> {
    let mut r = after(&ALL_KINDS);
    let given = [next(&mut r, 0), next(&mut r, 0), next(&mut r, 0)];
    is(given[0] != given[1] && given[1] != given[2] && given[0] != given[2], "numbers came twice")?;
    let mut twin = r.twin();
    is(next(&mut twin, 0) == next(&mut r.twin(), 0), "a twin goes another way")?;
    for _ in 0..1000 { let b = next(&mut twin, 0); is(!given.contains(&b), "an old number came again")?; }
    // Nor is what the state holds what was given last.
    is(!r.holds(&given[2]), "the last numbers are the key")?;
    // What is gathered later reaches the numbers, after a while and when it is enough.
    let (mut one, mut other) = (r.twin(), r.twin());
    one.mix(Source::Device, &[6; 32]);
    other.mix(Source::Device, &[7; 32]);
    is(next(&mut one, LASTS - 1) == next(&mut other, LASTS - 1), "too early")?;
    is(next(&mut one, LASTS) != next(&mut other, LASTS), "nothing new after a minute")?;
    let (mut one, mut other) = (r.twin(), r.twin());
    one.mix(Source::Device, &[6; 31]);
    other.mix(Source::Device, &[7; 31]);
    is(next(&mut one, LASTS) == next(&mut other, LASTS), "too little was used")
}

/// Before there is enough: different at every start and every time, and nothing in them is from what is being counted.
fn early_numbers() -> Result<(), &'static str> {
    const FEW: [Said; 4] = [(Source::Known, [1; 32]), (Source::Early, [2; 32]), (Source::Processor, [3; 32]), (Source::Moment, [4; 32])];
    let mut r = after(&FEW);
    let first = next(&mut r, 0);
    is(!r.ready() && first != [0; 32] && next(&mut r, 0) != first, "early numbers came twice")?;
    for (i, reaches) in [(0, true), (1, true), (2, false), (3, false)] {
        let mut other = FEW;
        other[i].1[9] ^= 1;
        is((next(&mut after(&other), 0) != first) == reaches, if reaches { "a changed bit made no difference early" } else { "what is counted was given away early" })?;
        // Later it counts all the same.
        let (mut a, mut b) = (after(&FEW), after(&other));
        for r in [&mut a, &mut b] { next(r, 0); r.mix(Source::Device, &[5; 32]); }
        is(next(&mut a, 0) != next(&mut b, 0), "what came early was forgotten")?;
    }
    // Asking early uses nothing up.
    let before = r.bits();
    for _ in 0..100 { next(&mut r, 0); }
    is(before == r.bits() && before == 128, "asking used something up")
}

fn not_before_256_bits() -> Result<(), &'static str> {
    let mut r = Random::new();
    for _ in 0..1000 { r.mix(Source::Processor, &[1; 32]); r.mix(Source::Known, &[2; 32]); r.mix(Source::Early, &[3; 32]); }
    is(r.bits() == 128 && !r.look(LASTS * 9), "the processor was enough alone")?;
    for i in 0..128 * MOMENTS { is(!r.look(0), "too early")?; r.mix(Source::Moment, &i.to_le_bytes()); }
    is(!r.ready() && r.look(0) && r.ready() && r.bits() == 0, "not ready with enough")?;
    let mut r = Random::new();
    for i in 0..256 * MOMENTS { is(!r.look(0), "too early with moments alone")?; r.mix(Source::Moment, &i.to_le_bytes()); }
    is(r.look(0), "moments alone are never enough")?;
    let mut r = Random::new();
    r.mix(Source::Device, &[1; 31]);
    is(!r.look(0), "31 bytes were enough")?;
    r.mix(Source::Device, &[1]);
    is(r.look(0), "32 bytes weren't enough")?;
    // The setting for tests only ever makes it take longer.
    let mut r = Random::new();
    r.slower(1);
    r.mix(Source::Moment, &[]);
    is(r.bits() == 0, "it became faster")?;
    r.slower(MOMENTS * 2);
    for _ in 0..MOMENTS * 2 - 2 { r.mix(Source::Moment, &[]); }
    is(r.bits() == 0, "it became no slower")?;
    r.mix(Source::Moment, &[]);
    is(r.bits() == 1, "it stopped counting")
}

fn any_length() -> Result<(), &'static str> {
    let r = after(&ALL_KINDS);
    let mut long = [0; 4096];
    r.twin().fill(0, &mut long);
    for n in [0, 1, 31, 32, 33, 63, 64, 65, 127, 129, 4095] {
        let mut b = [0; 4096];
        r.twin().fill(0, &mut b[..n]);
        is(b[..n] == long[..n] && b[n..].iter().all(|b| *b == 0), "a length went wrong")?;
    }
    // Two requests aren't one that was cut in half, because the key changed between them.
    let (mut r, mut b) = (r.twin(), [0; 4096]);
    let (x, y) = b.split_at_mut(2048);
    r.fill(0, x);
    r.fill(0, y);
    is(b[..2048] == long[..2048] && b[2048..] != long[2048..], "the key stayed the same")?;
    // As many ones as zeros, about.
    let ones: u32 = long.iter().map(|b| b.count_ones()).sum();
    is((15900..16900).contains(&ones), "far from even")
}
