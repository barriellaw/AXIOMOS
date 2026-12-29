//! Converts and mixes sound the way the kernel does. No virtual computer is needed: the kernel and this test use the same file.
extern crate alloc;
#[path = "../system/kernel/src/snd/mix.rs"]
#[allow(dead_code)]
mod mix;
use mix::*;

struct Dice(u64);
impl Dice { fn below(&mut self, n: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as usize % n } }
fn voice(rate: u32, channels: u8, wide: bool) -> Voice { let mut v = Voice::new(); v.set_rate(rate); v.set_channels(channels); v.set_wide(wide); v }
/// Everything that is waiting in a voice.
fn all(v: &mut Voice) -> Vec<[i16; 2]> {
    let mut heard = vec![];
    while v.waiting() > 0 { let (mut sum, n) = ([[0; 2]; PIECE], v.waiting().min(PIECE)); v.add(&mut sum); heard.extend(sum[..n].iter().map(|f| f.map(|s| s as i16))); }
    heard
}
fn sine(hertz: f64, rate: f64, n: usize) -> Vec<f64> { (0..n).map(|i| (i as f64 * hertz * std::f64::consts::TAU / rate).sin()).collect() }
fn upward(s: &[[i16; 2]]) -> usize { s.windows(2).filter(|w| w[0][0] < 0 && w[1][0] >= 0).count() }

#[test]
fn what_needs_no_change_stays_as_it_is() {
    let mut v = voice(48000, 2, true);
    let bytes: Vec<u8> = (0..1000i16).flat_map(|i| [i * 30, -i * 30]).flat_map(i16::to_le_bytes).collect();
    assert_eq!(v.write(&bytes), bytes.len());
    // The last frame waits for the one after it.
    assert_eq!(all(&mut v), (0..999i16).map(|i| [i * 30, -i * 30]).collect::<Vec<_>>());
}
#[test]
fn every_format_keeps_its_tone() {
    for rate in [4000, 8000, 11025, 22050, 44100, 48000, 96000, 192000] { for channels in [1, 2] { for wide in [false, true] {
        let mut v = voice(rate, channels, wide);
        let n = rate as usize * 4 / 10;
        let bytes: Vec<u8> = sine(440.0, rate as f64, n).iter().flat_map(|s| {
            let one = if wide { ((s * 12000.0) as i16).to_le_bytes().to_vec() } else { vec![(128.0 + s * 47.0) as u8] };
            one.repeat(channels as usize)
        }).collect();
        assert_eq!(v.write(&bytes), bytes.len(), "{rate} {channels} {wide}");
        let s = all(&mut v);
        let what = format!("{rate} Hz, {channels} channels, wide {wide}: {} frames", s.len());
        // One frame of the program's is still waiting for the next.
        assert!(s.len() <= 19200 && s.len() + 48000 / rate as usize + 1 >= 19200, "{what}");
        assert!((174..=177).contains(&upward(&s)), "{what}, {} times upward", upward(&s));
        assert!(s.iter().all(|f| f[0] == f[1]), "{what}");
        let peak = s.iter().map(|f| f[0]).max().unwrap();
        assert!((10800..=12100).contains(&peak), "{what}, peak {peak}");
    } } }
}
#[test]
fn cut_anywhere_it_is_the_same() {
    let mut d = Dice(77);
    for (rate, channels, wide) in [(44100, 2, true), (8000, 1, false), (11025, 2, false), (192000, 1, true)] {
        let bytes: Vec<u8> = (0..4001).map(|_| d.below(256) as u8).collect();
        let mut whole = voice(rate, channels, wide);
        assert_eq!(whole.write(&bytes), bytes.len());
        let whole = all(&mut whole);
        for most in [1, 2, 3, 5, 7, 700] {
            let (mut v, mut at) = (voice(rate, channels, wide), 0);
            while at < bytes.len() { let n = (1 + d.below(most)).min(bytes.len() - at); assert_eq!(v.write(&bytes[at..at + n]), n); at += n; }
            assert!(all(&mut v) == whole, "{rate} {channels} {wide}, up to {most} at a time");
        }
    }
}
#[test]
fn it_takes_what_it_says_and_no_more() {
    for rate in [4000, 8000, 44100, 48000, 192000] { for channels in [1, 2] { for wide in [false, true] {
        let mut v = voice(rate, channels, wide);
        let (free, whole) = (v.room(), v.whole());
        assert_eq!(free, whole);
        let half = rate as usize / 2 * channels as usize * if wide { 2 } else { 1 };
        assert!(whole >= half && whole <= half + 16, "{rate} {channels} {wide}: {whole}, half a second is {half}");
        assert!(v.block().is_power_of_two() && v.block() >= 256 && v.block() * 8 <= whole.max(2048), "{rate}: {}", v.block());
        assert_eq!(v.write(&vec![9; 1 << 20]), free, "{rate} {channels} {wide}");
        assert_eq!((v.room(), v.write(&[1; 4096])), (0, 0), "full, {rate} {channels} {wide}");
        assert!(v.waiting() <= MOST);
        // As much time as was played is free again.
        v.add(&mut [[0; 2]; PIECE]);
        let one = rate as usize / 100 * channels as usize * if wide { 2 } else { 1 };
        assert!(v.room().abs_diff(one) <= 8, "{rate} {channels} {wide}: {} against {one}", v.room());
        assert!(v.delay().abs_diff(half - one) <= 16, "{rate} {channels} {wide}: {} are left", v.delay());
    } } }
}
/// A program that asks for few small blocks is heard sooner, because less waits before what it writes.
#[test]
fn no_more_waits_than_was_asked_for() {
    for (rate, channels, wide, blocks, power) in [(48000, 2, true, 4, 10), (44100, 2, true, 8, 11), (44100, 1, true, 3, 9), (8000, 1, false, 2, 9), (22050, 2, false, 16, 10), (192000, 2, true, 4, 13)] {
        let what = format!("{rate} {channels} {wide}, {blocks} blocks of {}", 1 << power);
        let mut v = voice(rate, channels, wide);
        v.set_shape(blocks << 16 | power);
        let (all, frame) = ((blocks << power) as usize, channels as usize * if wide { 2 } else { 1 });
        let least = rate as usize / 50 * frame;
        assert!(v.room().abs_diff(all.max(least)) <= 2 * frame, "{what}: room for {}", v.room());
        assert_eq!((v.block(), v.blocks()), (1 << power, blocks as usize), "{what}");
        let room = v.room();
        assert_eq!((v.write(&vec![7; 1 << 20]), v.room()), (room, 0), "{what}");
    }
    // Neither nothing nor for ever, whatever it asks for.
    for n in [0, 1, 4, 16, 0xFFFF, 0xFFFF_0000, 0x7FFF_0004, 0x7FFF_0010, 0x7FFF_FFFF, u32::MAX, 0x0002_0010, 0x0001_0004] {
        let mut v = voice(48000, 2, true);
        v.set_shape(n);
        assert!((PIECE * 2 * 4..=MOST * 4 + 8).contains(&v.room()) && v.block() >= 16 && v.blocks() >= 1 && v.block() * v.blocks() <= v.whole().max(v.block() * 2), "{n:x}: {} in {} of {}", v.room(), v.blocks(), v.block());
    }
}
/// The rest of a piece is waited for, but one that writes a little at a time may not cost the others what they have ahead.
#[test]
fn a_trickle_is_not_waited_for() {
    let (mut v, mut sum) = (voice(48000, 1, false), [[0; 2]; PIECE]);
    assert!(!v.short());
    v.write(&[9; PIECE + 100]);
    assert!(!v.short());
    v.add(&mut sum);
    assert!(v.short(), "a hundred are left of a sound that goes on");
    v.add(&mut sum);
    for _ in 0..50 { v.write(&[9; 5]); assert!(!v.short(), "it never has a whole piece"); v.add(&mut sum); }
    v.write(&[9; PIECE * 2 + 50]);
    v.add(&mut sum); v.add(&mut sum);
    assert!(v.short(), "now it has whole ones again");
}
/// ALSA learns from these three numbers what it may write, and stops when they are wrong.
#[test]
fn it_says_how_far_the_card_has_got() {
    for rate in [4000, 8000, 11025, 22050, 44100, 48000, 96000, 192000] { for (blocks, power) in [(4u32, 10u32), (2, 12), (30, 9), (0x7FFF, 11)] {
        let mut v = voice(rate, 2, true);
        v.set_shape(blocks << 16 | power);
        let what = format!("{rate}, {blocks} of {}", 1 << power);
        let round = if blocks == 0x7FFF { v.block() * v.blocks() } else { (blocks << power) as usize };
        let (mut wrote, mut before, mut counted) = (0, 0, 0);
        let mut d = Dice(rate as u64 + power as u64);
        while before < round * 5 / 2 {
            if d.below(2) == 0 { wrote += v.write(&vec![1; 1 + d.below(5000)]); } else { v.add(&mut [[0; 2]; PIECE]); }
            // The card can take all blocks at once. Once round exactly would look as if nothing had moved, and ALSA would wait for ever.
            loop {
                let [took, whole, at] = v.place();
                assert!(took >= before && took <= wrote && (took == before || (took - before) % round != 0), "{what}: {before}, then {took} of {wrote}");
                counted += whole;
                assert_eq!((counted, at), (took / v.block(), took % round), "{what}");
                if took == before { break; }
                before = took;
            }
            assert!(wrote - before <= v.whole() + 8, "{what}: {before} of {wrote}");
        }
        while v.waiting() > 0 { v.add(&mut [[0; 2]; PIECE]); }
        let end = (0..2).map(|_| v.place()[0]).last().unwrap();
        assert!(wrote - end < 4, "{what}: all {wrote} were taken, not {end}");
        v.reset();
        assert_eq!(v.place(), [0; 3], "{what}");
        // Whoever asks seldom is told everything all the same.
        let mut all = 0;
        for _ in 0..200 { all += v.write(&vec![1; 1 << 18]); v.add(&mut [[0; 2]; PIECE]); }
        let said = v.place()[0];
        assert!(all - said <= v.whole() + v.block() + 8, "{what}: {said} of {all}");
    } }
}
#[test]
fn a_new_format_counts_from_then_on() {
    let mut v = voice(48000, 2, true);
    assert_eq!(v.write(&[0u8, 16, 0, 16].repeat(500)), 2000);
    v.write(&[1]); // a frame that never gets its end
    v.set_rate(24000); v.set_channels(1); v.set_wide(false);
    v.write(&[160; 500]);
    let s = all(&mut v);
    assert!(s[..499].iter().all(|f| *f == [4096; 2]) && s[505..].iter().all(|f| *f == [8192; 2]), "{:?}", &s[495..510]);
    assert!(s.len().abs_diff(1500) < 4, "{}", s.len());
}
#[test]
fn the_loudest_stay_the_loudest() {
    let mut many: Vec<Voice> = (0..32).map(|_| { let mut v = voice(48000, 1, true); v.write(&i16::MIN.to_le_bytes().repeat(PIECE + 1)); v }).collect();
    let mut sum = [[0; 2]; PIECE];
    for v in &mut many { v.add(&mut sum); }
    assert!(sum.iter().all(|f| *f == [-32768 * 32; 2]));
    assert!(sum.iter().all(|f| f.map(held) == [i16::MIN; 2]));
    assert_eq!((held(40000), held(-5), held(32767)), (32767, -5, 32767));
}
#[test]
fn nothing_a_program_says_does_harm() {
    let mut d = Dice(4711);
    let mut v = Voice::new();
    for _ in 0..200_000 {
        match d.below(11) {
            9 => v.set_shape([0, u32::MAX, 0x7FFF_000A, 0x0002_0004, 0x0004_000A, 0xFFFF_0010, d.below(1 << 32) as u32][d.below(7)]),
            10 => { let [_, _, at] = v.place(); assert!(at <= i32::MAX as usize); assert!(v.block() >= 16 && v.blocks() >= 2); }
            0 => { let r = v.set_rate([0, 1, 3999, 4000, 8000, 11025, 44100, 192000, 192001, u32::MAX, 1 << 31][d.below(11)]); assert!((4000..=192000).contains(&r)); }
            1 => { let c = v.set_channels([0, 1, 2, 3, 255][d.below(5)]); assert!(c == 1 || c == 2); }
            2 => v.set_wide(d.below(2) == 0),
            3 if d.below(20) == 0 => { v.reset(); assert_eq!((v.waiting(), v.delay()), (0, 0)); }
            4 | 5 => { v.add(&mut [[0; 2]; PIECE]); }
            _ => { let (room, n) = (v.room(), d.below(9000)); let b: Vec<u8> = (0..n).map(|i| (i * 31) as u8).collect(); assert_eq!(v.write(&b), n.min(room)); }
        }
        // After 192,000 Hz the next few frames may lie before the card's next one, whatever the rate is now.
        assert!(v.waiting() <= MOST && v.room() <= v.whole() + 12, "{} waiting, room {} of {}", v.waiting(), v.room(), v.whole());
    }
}
