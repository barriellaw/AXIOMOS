//! Hands `acpi.rs` tables as firmware makes them, and damaged ones, without QEMU.
#[path = "../system/kernel/src/acpi.rs"]
mod acpi;
use acpi::*;

const BASE: u64 = 0x1000;
const RSDP: u64 = BASE;
const ROOT: u64 = BASE + 0x100;
const FACP: u64 = BASE + 0x200;
const DSDT: u64 = BASE + 0x400;
/// What QEMU writes: `Name (_S5, Package (4) { 0, 0, 0, 0 })`.
const S5: &[u8] = &[0x08, b'_', b'S', b'5', b'_', 0x12, 6, 4, 0, 0, 0, 0];

fn put(m: &mut [u8], at: u64, b: &[u8]) { m[(at - BASE) as usize..][..b.len()].copy_from_slice(b); }
/// Makes the sum of `len` bytes at `at` zero, using the byte at `into`.
fn sum(m: &mut [u8], at: u64, len: usize, into: usize) {
    let t = &mut m[(at - BASE) as usize..][..len];
    t[into] = 0;
    t[into] = t.iter().fold(0u8, |s, b| s.wrapping_add(*b)).wrapping_neg();
}
fn table_at(m: &mut [u8], at: u64, name: &[u8; 4], body: &[u8]) {
    let len = 36 + body.len();
    put(m, at, name);
    put(m, at + 4, &(len as u32).to_le_bytes());
    put(m, at + 36, body);
    sum(m, at, len, 9);
}
/// The body of a `FACP` of `len` bytes, as QEMU's `q35` fills it in.
fn facp(len: usize, change: impl Fn(&mut Vec<u8>)) -> Vec<u8> {
    let mut f = vec![0u8; 244];
    let set = |f: &mut Vec<u8>, at: usize, v: &[u8]| f[at..at + v.len()].copy_from_slice(v);
    set(&mut f, 40, &(DSDT as u32).to_le_bytes());
    set(&mut f, 48, &0xB2u32.to_le_bytes());
    f[52] = 2;
    set(&mut f, 56, &0x600u32.to_le_bytes());
    set(&mut f, 64, &0x604u32.to_le_bytes());
    set(&mut f, 80, &0x620u32.to_le_bytes());
    (f[88], f[92]) = (4, 16);
    set(&mut f, 112, &(1u32 << 10).to_le_bytes());
    set(&mut f, 116, &[1, 8, 0, 0]);
    set(&mut f, 120, &0xCF9u64.to_le_bytes());
    f[128] = 0x0F;
    change(&mut f);
    f[36..len].to_vec()
}
fn memory(revision: u8, len: usize, code: &[u8], change: impl Fn(&mut Vec<u8>)) -> Vec<u8> {
    let mut m = vec![0; 0x1000];
    put(&mut m, RSDP, b"RSD PTR ");
    put(&mut m, RSDP + 15, &[revision]);
    put(&mut m, RSDP + 16, &(if revision < 2 { ROOT as u32 } else { 0 }).to_le_bytes());
    if revision >= 2 {
        put(&mut m, RSDP + 20, &36u32.to_le_bytes());
        put(&mut m, RSDP + 24, &ROOT.to_le_bytes());
    }
    sum(&mut m, RSDP, 20, 8);
    if revision >= 2 { sum(&mut m, RSDP, 36, 32); }
    if revision < 2 { table_at(&mut m, ROOT, b"RSDT", &(FACP as u32).to_le_bytes()); } else { table_at(&mut m, ROOT, b"XSDT", &FACP.to_le_bytes()); }
    table_at(&mut m, DSDT, b"DSDT", code);
    table_at(&mut m, FACP, b"FACP", &facp(len, change));
    m
}
fn with<R>(m: &[u8], f: impl FnOnce(&Read) -> R) -> R {
    f(&|at, len| m.get(at.checked_sub(BASE)? as usize..)?.get(..len))
}
fn power_of(m: &[u8]) -> Power { with(m, |read| power(read, RSDP)) }
const Q35: Sleep = Sleep { a: 0x604, b: None, values: (0, 0), switch: Some((0xB2, 2)), status: [Some(0x600), None], events: [Some((0x620, 16)), None] };

#[test]
fn good_tables_give_the_ports() {
    for revision in [0, 2] {
        let m = memory(revision, 244, S5, |_| {});
        assert_eq!(power_of(&m), Power { off: Some(Q35), reset: Some((0xCF9, 0x0F)) }, "revision {revision}");
        with(&m, |read| {
            assert_eq!(table(read, RSDP, b"FACP").unwrap().len(), 244);
            assert_eq!(table(read, RSDP, b"APIC"), None);
        });
    }
    // The other computer's table ends just before the reset register.
    assert_eq!(power_of(&memory(2, 116, S5, |_| {})), Power { off: Some(Q35), reset: None });
    // The newer fields are believed before the old ones, unless they speak of memory.
    let newer = |space: u8| move |f: &mut Vec<u8>| { f[172] = space; f[176..184].copy_from_slice(&0xB004u64.to_le_bytes()); };
    assert_eq!(power_of(&memory(2, 244, S5, newer(1))).off.unwrap().a, 0xB004);
    assert_eq!(power_of(&memory(2, 244, S5, newer(0))).off.unwrap().a, 0x604);
}
#[test]
fn what_cannot_be_used_is_left_alone() {
    let off = |change: &dyn Fn(&mut Vec<u8>)| power_of(&memory(2, 244, S5, change)).off;
    let reset = |change: &dyn Fn(&mut Vec<u8>)| power_of(&memory(2, 244, S5, change)).reset;
    assert_eq!(off(&|f| f[114] |= 0x10), None, "reduced hardware");
    assert_eq!(off(&|f| f[64..68].fill(0)), None, "no register");
    assert_eq!(off(&|f| f[66] = 1), None, "a port past the last one");
    assert_eq!(off(&|f| f[40..44].fill(0)), None, "no DSDT");
    assert_eq!(off(&|f| f[52] = 0).unwrap().switch, None);
    assert_eq!(reset(&|f| f[113] = 0), None, "not said to be there");
    assert_eq!(reset(&|f| f[116] = 0), None, "a register in memory");
    assert_eq!(reset(&|f| f[122] = 1), None, "a port past the last one");
}
#[test]
fn only_a_clear_value_for_off_is_used() {
    let values = |code: &[u8]| sleep_values(code);
    assert_eq!(values(S5), Some((0, 0)));
    assert_eq!(values(&[0x08, b'\\', b'_', b'S', b'5', b'_', 0x12, 0x46, 0, 4, 0x0A, 5, 1, 0, 0]), Some((5, 1)));
    assert_eq!(values(&[0x08, b'_', b'S', b'5', b'_', 0x12, 4, 2, 0x0A, 8, 0]), None, "8 is too much");
    assert_eq!(values(&[0x08, b'_', b'S', b'5', b'_', 0x12, 2, 1, 0]), None, "one value");
    assert_eq!(values(&[b'_', b'S', b'5', b'_', 0x12, 6, 4, 0, 0, 0, 0]), None, "not a name");
    assert_eq!(values(&[S5, S5].concat()), Some((0, 0)));
    assert_eq!(values(&[S5, &[0x08, b'_', b'S', b'5', b'_', 0x12, 4, 2, 0x0A, 5, 0][..]].concat()), None, "two that disagree");
    assert_eq!(values(b""), None);
    for n in 0..S5.len() { let _ = values(&S5[..n]); }
}
#[test]
fn damaged_tables_do_no_harm() {
    let good = memory(2, 244, S5, |_| {});
    // Every byte changed in turn, in several ways, and the memory cut short at every length.
    for at in 0..0x500 {
        for v in [0, 1, 2, 0x7F, 0x80, 0xFF] {
            let mut m = good.clone();
            m[at] = v;
            let _ = power_of(&m);
            let c = with(&m, |read| clocks(read, RSDP));
            assert!(c.hpet.is_none_or(|a| a >= 0xF000_0000 && a < 1 << 32));
        }
    }
    for n in 0..0x500 { let _ = power_of(&good[..n]); let _ = with(&good[..n], |read| clocks(read, RSDP)); }
    // Lengths and addresses that lie, with the sums put right again, so that only the checks on them stand.
    for bad in [0u32, 1, 35, 37, 4096, 1 << 20, (1 << 20) + 1, u32::MAX] {
        for (at, name_len) in [(ROOT, 44), (FACP, 244), (DSDT, 36 + S5.len())] {
            let mut m = good.clone();
            put(&mut m, at + 4, &bad.to_le_bytes());
            if (36..=name_len).contains(&(bad as usize)) { sum(&mut m, at, bad as usize, 9); }
            let _ = power_of(&m);
        }
    }
    for bad in [0, 1, BASE - 1, BASE + 0xFFF, RSDP, ROOT, FACP, DSDT + 1, u64::MAX - 8, u64::MAX] {
        let mut m = good.clone();
        put(&mut m, RSDP + 24, &bad.to_le_bytes());
        sum(&mut m, RSDP, 36, 32);
        let _ = power_of(&m);
        let mut m = good.clone();
        put(&mut m, ROOT + 36, &bad.to_le_bytes());
        sum(&mut m, ROOT, 44, 9);
        let _ = power_of(&m);
        let p = power_of(&memory(2, 244, S5, |f| f[140..148].copy_from_slice(&bad.to_le_bytes())));
        assert_eq!(p.off.is_some(), bad == 0 || bad == DSDT, "DSDT at {bad:#x}");
    }
    // A wrong sum makes a table missing.
    let mut m = good.clone();
    m[(FACP - BASE) as usize + 9] ^= 1;
    assert_eq!(power_of(&m), Power::default());
    assert_eq!(with(&good, |read| tables(read, RSDP + 1).count()), 0);
}

/// Events left over from before would wake a computer at once, so the registers that hold them are wanted too.
#[test]
fn the_event_registers_are_found_and_checked() {
    let off = |change: &dyn Fn(&mut Vec<u8>)| power_of(&memory(2, 244, S5, change)).off.unwrap();
    let s = off(&|f| { f[60..64].copy_from_slice(&0x700u32.to_le_bytes()); f[84..88].copy_from_slice(&0x720u32.to_le_bytes()); f[93] = 8; });
    assert_eq!((s.status, s.events), ([Some(0x600), Some(0x700)], [Some((0x620, 16)), Some((0x720, 8))]));
    assert_eq!(off(&|f| f[92] = 0).events[0], None, "a block of no length");
    assert_eq!(off(&|f| f[80..84].copy_from_slice(&0xFFF8u32.to_le_bytes())).events[0], None, "past the last port");
}
/// The limits on a table's length and on the root's entries, which the small memory above never reaches.
#[test]
fn too_long_and_too_many_are_refused() {
    let mut m = memory(2, 244, S5, |_| {});
    m.resize((2 << 20) + 0x1000, 0);
    let big = BASE + 0x1000;
    for (len, taken) in [(1 << 20, 1), ((1 << 20) + 1, 0)] {
        table_at(&mut m, big, b"BIGT", &vec![0; len - 36]);
        table_at(&mut m, ROOT, b"XSDT", &big.to_le_bytes());
        assert_eq!(with(&m, |read| tables(read, RSDP).count()), taken, "a table of {len} bytes");
    }
    for (entries, found) in [(128, true), (129, false)] {
        let mut list = vec![0u8; (entries - 1) * 8];
        list.extend(FACP.to_le_bytes());
        let root = BASE + 0x800;
        table_at(&mut m, root, b"XSDT", &list);
        put(&mut m, RSDP + 24, &root.to_le_bytes());
        sum(&mut m, RSDP, 36, 32);
        assert_eq!(with(&m, |read| table(read, RSDP, b"FACP").is_some()), found, "{entries} entries");
    }
}

#[test]
fn the_clocks_are_found_and_checked() {
    let timer = |f: &mut Vec<u8>| { f[76..80].copy_from_slice(&0x608u32.to_le_bytes()); f[91] = 4; };
    let found = |m: &[u8]| with(m, |read| clocks(read, RSDP));
    assert_eq!(found(&memory(2, 244, S5, timer)), Clocks { hpet: None, timer: Some((0x608, 24)) });
    assert_eq!(found(&memory(2, 244, S5, |f| { timer(f); f[113] |= 1; })).timer, Some((0x608, 32)));
    assert_eq!(found(&memory(2, 244, S5, |f| { timer(f); f[91] = 0; })).timer, None);
    // An HPET in place of the DSDT's neighbour: the root lists it, and only a chipset's address is believed.
    for (space, at, ok) in [(0u8, 0xFED0_0000u64, true), (1, 0xFED0_0000, false), (0, 0x10_0000, false), (0, 0xFED0_0001, false), (0, 1 << 32, false), (0, 0, false)] {
        let mut m = memory(2, 244, S5, |_| {});
        let mut body = vec![0u8; 20];
        body[4] = space;
        body[8..16].copy_from_slice(&at.to_le_bytes());
        table_at(&mut m, BASE + 0xC00, b"HPET", &body);
        table_at(&mut m, ROOT, b"XSDT", &[FACP.to_le_bytes(), (BASE + 0xC00).to_le_bytes()].concat());
        assert_eq!(found(&m).hpet, ok.then_some(at), "space {space}, address {at:#x}");
    }
}
