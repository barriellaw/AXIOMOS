//! The processor of the first PCs (8086, with the 80186 additions), one step at a time.
pub const AX: usize = 0; pub const CX: usize = 1; pub const DX: usize = 2; pub const BX: usize = 3; pub const SP: usize = 4; pub const BP: usize = 5; pub const SI: usize = 6; pub const DI: usize = 7;
pub const ES: usize = 0; pub const CS: usize = 1; pub const SS: usize = 2; pub const DS: usize = 3;
pub const CF: u16 = 1; const PF: u16 = 4; const AF: u16 = 16; pub const ZF: u16 = 64; const SF: u16 = 128; const TF: u16 = 256; pub const IF: u16 = 512; const DF: u16 = 1024; const OF: u16 = 2048;

pub struct Cpu { pub r: [u16; 8], pub s: [u16; 4], pub ip: u16, pub f: u16, pub mem: Vec<u8>, pub halted: bool, seg: Option<usize> }
/// What the outside world must take care of after a step.
pub enum Stop { None, Int(u8), In(u16, bool), Out(u16, u16, bool), Unknown(u8) }
#[derive(Clone, Copy)] enum Rm { Reg(usize), Mem(u16, u16) }

impl Cpu {
    pub fn new() -> Cpu { Cpu { r: [0; 8], s: [0; 4], ip: 0, f: 0xF202, mem: vec![0; 0x110000], halted: false, seg: None } }
    fn at(s: u16, o: u16) -> usize { ((s as usize) << 4) + o as usize }
    pub fn rb(&self, s: u16, o: u16) -> u8 { self.mem[Self::at(s, o) & 0xFFFFF] }
    pub fn wb(&mut self, s: u16, o: u16, v: u8) { self.mem[Self::at(s, o) & 0xFFFFF] = v }
    pub fn rw(&self, s: u16, o: u16) -> u16 { self.rb(s, o) as u16 | (self.rb(s, o.wrapping_add(1)) as u16) << 8 }
    pub fn ww(&mut self, s: u16, o: u16, v: u16) { self.wb(s, o, v as u8); self.wb(s, o.wrapping_add(1), (v >> 8) as u8) }
    pub fn get8(&self, n: usize) -> u8 { if n < 4 { self.r[n] as u8 } else { (self.r[n - 4] >> 8) as u8 } }
    pub fn set8(&mut self, n: usize, v: u8) { if n < 4 { self.r[n] = self.r[n] & 0xFF00 | v as u16 } else { self.r[n - 4] = self.r[n - 4] & 0xFF | (v as u16) << 8 } }
    pub fn push(&mut self, v: u16) { self.r[SP] = self.r[SP].wrapping_sub(2); self.ww(self.s[SS], self.r[SP], v) }
    pub fn pop(&mut self) -> u16 { let v = self.rw(self.s[SS], self.r[SP]); self.r[SP] = self.r[SP].wrapping_add(2); v }
    pub fn flag(&self, b: u16) -> bool { self.f & b != 0 }
    pub fn set(&mut self, b: u16, on: bool) { if on { self.f |= b } else { self.f &= !b } }
    /// Goes to an interrupt routine set up by the program.
    pub fn enter(&mut self, n: u8) { self.push(self.f); self.push(self.s[CS]); self.push(self.ip); self.set(IF | TF, false); self.ip = self.rw(0, n as u16 * 4); self.s[CS] = self.rw(0, n as u16 * 4 + 2); self.halted = false; }
    pub fn leave(&mut self) { self.ip = self.pop(); self.s[CS] = self.pop(); self.f = self.pop() | 0xF002; }

    fn f8(&mut self) -> u8 { let v = self.rb(self.s[CS], self.ip); self.ip = self.ip.wrapping_add(1); v }
    fn f16(&mut self) -> u16 { let a = self.f8() as u16; a | (self.f8() as u16) << 8 }
    fn modrm(&mut self) -> (usize, Rm) {
        let m = self.f8();
        let (md, reg, rm) = (m >> 6, (m >> 3 & 7) as usize, (m & 7) as usize);
        if md == 3 { return (reg, Rm::Reg(rm)); }
        let r = &self.r;
        let (mut o, mut s) = match rm { 0 => (r[BX].wrapping_add(r[SI]), DS), 1 => (r[BX].wrapping_add(r[DI]), DS), 2 => (r[BP].wrapping_add(r[SI]), SS), 3 => (r[BP].wrapping_add(r[DI]), SS), 4 => (r[SI], DS), 5 => (r[DI], DS), 6 => (r[BP], SS), _ => (r[BX], DS) };
        match md { 0 if rm == 6 => { o = self.f16(); s = DS; } 1 => o = o.wrapping_add(self.f8() as i8 as u16), 2 => o = o.wrapping_add(self.f16()), _ => {} }
        (reg, Rm::Mem(self.s[self.seg.unwrap_or(s)], o))
    }
    fn get(&self, m: Rm, w: bool) -> u16 { match m { Rm::Reg(n) => if w { self.r[n] } else { self.get8(n) as u16 }, Rm::Mem(s, o) => if w { self.rw(s, o) } else { self.rb(s, o) as u16 } } }
    fn put(&mut self, m: Rm, w: bool, v: u16) { match m { Rm::Reg(n) => if w { self.r[n] = v } else { self.set8(n, v as u8) }, Rm::Mem(s, o) => if w { self.ww(s, o, v) } else { self.wb(s, o, v as u8) } } }
    fn szp(&mut self, v: u16, w: bool) { let v = if w { v } else { v & 0xFF }; self.set(ZF, v == 0); self.set(SF, v & if w { 0x8000 } else { 0x80 } != 0); self.set(PF, (v as u8).count_ones() % 2 == 0); }
    fn alu(&mut self, op: usize, a: u16, b: u16, w: bool) -> u16 {
        let (mask, top) = if w { (0xFFFFu32, 0x8000u32) } else { (0xFF, 0x80) };
        let (x, y) = (a as u32 & mask, b as u32 & mask);
        let c = self.flag(CF) as u32;
        let r = match op {
            0 | 2 => { let c = if op == 2 { c } else { 0 }; let r = x + y + c; self.set(CF, r > mask); self.set(OF, (x ^ r) & (y ^ r) & top != 0); self.set(AF, (x ^ y ^ r) & 16 != 0); r }
            3 | 5 | 7 => { let c = if op == 3 { c } else { 0 }; let r = x.wrapping_sub(y).wrapping_sub(c); self.set(CF, x < y + c); self.set(OF, (x ^ y) & (x ^ r) & top != 0); self.set(AF, (x ^ y ^ r) & 16 != 0); r }
            _ => { self.set(CF | OF | AF, false); match op { 1 => x | y, 4 => x & y, _ => x ^ y } }
        } & mask;
        self.szp(r as u16, w);
        r as u16
    }
    fn shift(&mut self, op: usize, v: u16, n: u8, w: bool) -> u16 {
        let n = n & 31;
        if n == 0 { return v; }
        let bits = if w { 16 } else { 8 };
        let mask = if w { 0xFFFFu32 } else { 0xFF };
        let top = 1u32 << (bits - 1);
        let mut v = v as u32 & mask;
        let old = v;
        for _ in 0..n {
            let c = self.flag(CF) as u32;
            let (nv, cf) = match op { 0 => (v << 1 | v >> (bits - 1), v & top), 1 => (v >> 1 | v << (bits - 1), v & 1), 2 => (v << 1 | c, v & top), 3 => (v >> 1 | c << (bits - 1), v & 1), 4 | 6 => (v << 1, v & top), 5 => (v >> 1, v & 1), _ => (v >> 1 | v & top, v & 1) };
            v = nv & mask;
            self.set(CF, cf != 0);
        }
        let o = match op { 0 | 2 | 4 | 6 => (v & top != 0) != self.flag(CF), 1 | 3 => (v & top != 0) != (v & top >> 1 != 0), 5 => old & top != 0, _ => false };
        self.set(OF, o);
        if op >= 4 { self.szp(v as u16, w); }
        v as u16
    }
    fn cond(&self, c: u8) -> bool {
        let f = |b| self.flag(b);
        let r = match c >> 1 & 7 { 0 => f(OF), 1 => f(CF), 2 => f(ZF), 3 => f(CF) || f(ZF), 4 => f(SF), 5 => f(PF), 6 => f(SF) != f(OF), _ => f(ZF) || f(SF) != f(OF) };
        r != (c & 1 != 0)
    }
    fn string(&mut self, op: u8, rep: Option<bool>) {
        let w = op & 1 != 0;
        let d = if self.flag(DF) { if w { 0xFFFEu16 } else { 0xFFFF } } else { w as u16 + 1 };
        let from = self.s[self.seg.unwrap_or(DS)];
        loop {
            if rep.is_some() { if self.r[CX] == 0 { break; } self.r[CX] -= 1; }
            let (si, di) = (Rm::Mem(from, self.r[SI]), Rm::Mem(self.s[ES], self.r[DI]));
            match op & 0xFE {
                0xA4 => { let v = self.get(si, w); self.put(di, w, v); self.r[SI] = self.r[SI].wrapping_add(d); self.r[DI] = self.r[DI].wrapping_add(d); }
                0xA6 => { let (a, b) = (self.get(si, w), self.get(di, w)); self.alu(7, a, b, w); self.r[SI] = self.r[SI].wrapping_add(d); self.r[DI] = self.r[DI].wrapping_add(d); }
                0xAA => { self.put(di, w, self.r[AX]); self.r[DI] = self.r[DI].wrapping_add(d); }
                0xAC => { let v = self.get(si, w); self.put(Rm::Reg(AX), w, v); self.r[SI] = self.r[SI].wrapping_add(d); }
                _ => { let b = self.get(di, w); self.alu(7, self.r[AX], b, w); self.r[DI] = self.r[DI].wrapping_add(d); }
            }
            match rep { None => break, Some(z) => if matches!(op & 0xFE, 0xA6 | 0xAE) && self.flag(ZF) != z { break; } }
        }
    }

    pub fn step(&mut self) -> Stop {
        if self.halted { return Stop::None; }
        self.seg = None;
        let mut rep = None;
        let start = self.ip;
        let op = loop {
            match self.f8() { 0x26 => self.seg = Some(ES), 0x2E => self.seg = Some(CS), 0x36 => self.seg = Some(SS), 0x3E => self.seg = Some(DS), 0xF0 => {} 0xF2 => rep = Some(false), 0xF3 => rep = Some(true), o => break o }
        };
        let w = op & 1 != 0;
        match op {
            0x00..=0x3F if op & 7 < 6 => {
                let k = (op >> 3) as usize;
                match op & 7 {
                    0..=3 => { let (reg, m) = self.modrm(); let (d, s) = if op & 2 == 0 { (m, Rm::Reg(reg)) } else { (Rm::Reg(reg), m) }; let (a, b) = (self.get(d, w), self.get(s, w)); let v = self.alu(k, a, b, w); if k != 7 { self.put(d, w, v); } }
                    _ => { let b = if w { self.f16() } else { self.f8() as u16 }; let v = self.alu(k, self.r[AX], b, w); if k != 7 { self.put(Rm::Reg(AX), w, v); } }
                }
            }
            0x06 | 0x0E | 0x16 | 0x1E => self.push(self.s[(op >> 3) as usize]),
            // The commonest later additions, in their 16-bit form.
            0x0F => match self.f8() {
                c @ 0x80..=0x8F => { let d = self.f16(); if self.cond(c) { self.ip = self.ip.wrapping_add(d); } }
                c @ 0x90..=0x9F => { let (_, m) = self.modrm(); let v = self.cond(c) as u16; self.put(m, false, v); }
                0xAF => { let (r, m) = self.modrm(); let v = self.r[r] as i16 as i32 * self.get(m, true) as i16 as i32; self.r[r] = v as u16; self.set(CF | OF, v != v as i16 as i32); }
                0xB6 => { let (r, m) = self.modrm(); self.r[r] = self.get(m, false); }
                0xBE => { let (r, m) = self.modrm(); self.r[r] = self.get(m, false) as u8 as i8 as u16; }
                0xB7 | 0xBF => { let (r, m) = self.modrm(); self.r[r] = self.get(m, true); }
                _ => { self.ip = start; return Stop::Unknown(op); }
            },
            0x07 | 0x17 | 0x1F => { let v = self.pop(); self.s[(op >> 3) as usize] = v; }
            0x27 | 0x2F => { let (a, c) = (self.get8(0), self.flag(CF)); let mut v = a; let k = if op == 0x27 { 1i16 } else { -1 }; let low = a & 15 > 9 || self.flag(AF); if low { v = v.wrapping_add((6 * k) as u8); } let high = a > 0x99 || c; if high { v = v.wrapping_add((0x60 * k) as u8); } self.set8(0, v); self.szp(v as u16, false); self.set(AF, low); self.set(CF, high); }
            0x37 | 0x3F => { let on = self.get8(0) & 15 > 9 || self.flag(AF); if on { let k = if op == 0x37 { 0x106u16 } else { 0xFEFA }; self.r[AX] = self.r[AX].wrapping_add(k); } self.set(AF | CF, on); let v = self.get8(0) & 15; self.set8(0, v); }
            0x40..=0x4F => { let n = (op & 7) as usize; let c = self.flag(CF); let v = self.alu(if op < 0x48 { 0 } else { 5 }, self.r[n], 1, true); self.r[n] = v; self.set(CF, c); }
            0x50..=0x57 => { let n = (op & 7) as usize; let v = if n == SP { self.r[SP].wrapping_sub(2) } else { self.r[n] }; self.push(v); }
            0x58..=0x5F => { let v = self.pop(); self.r[(op & 7) as usize] = v; }
            0x60 => { let sp = self.r[SP]; for n in 0..8 { let v = if n == SP { sp } else { self.r[n] }; self.push(v); } }
            0x61 => for n in (0..8).rev() { let v = self.pop(); if n != SP { self.r[n] = v; } },
            0x62 => { self.modrm(); }
            0x68 => { let v = self.f16(); self.push(v); }
            0x6A => { let v = self.f8() as i8 as u16; self.push(v); }
            0x69 | 0x6B => { let (reg, m) = self.modrm(); let a = self.get(m, true) as i16 as i32; let b = if op == 0x69 { self.f16() as i16 as i32 } else { self.f8() as i8 as i32 }; let v = a * b; self.r[reg] = v as u16; self.set(CF | OF, v != v as i16 as i32); }
            0x70..=0x7F => { let d = self.f8() as i8 as u16; if self.cond(op) { self.ip = self.ip.wrapping_add(d); } }
            0x80..=0x83 => { let (k, m) = self.modrm(); let b = if op == 0x81 { self.f16() } else if op == 0x83 { self.f8() as i8 as u16 } else { self.f8() as u16 }; let a = self.get(m, w); let v = self.alu(k, a, b, w); if k != 7 { self.put(m, w, v); } }
            0x84 | 0x85 => { let (r, m) = self.modrm(); let (a, b) = (self.get(m, w), self.get(Rm::Reg(r), w)); self.alu(4, a, b, w); }
            0x86 | 0x87 => { let (r, m) = self.modrm(); let (a, b) = (self.get(m, w), self.get(Rm::Reg(r), w)); self.put(m, w, b); self.put(Rm::Reg(r), w, a); }
            0x88 | 0x89 => { let (r, m) = self.modrm(); let v = self.get(Rm::Reg(r), w); self.put(m, w, v); }
            0x8A | 0x8B => { let (r, m) = self.modrm(); let v = self.get(m, w); self.put(Rm::Reg(r), w, v); }
            0x8C => { let (r, m) = self.modrm(); self.put(m, true, self.s[r & 3]); }
            0x8E => { let (r, m) = self.modrm(); self.s[r & 3] = self.get(m, true); }
            0x8D => { let (r, m) = self.modrm(); if let Rm::Mem(_, o) = m { self.r[r] = o; } }
            0x8F => { let (_, m) = self.modrm(); let v = self.pop(); self.put(m, true, v); }
            0x90..=0x97 => { let n = (op & 7) as usize; self.r.swap(AX, n); }
            0x98 => self.r[AX] = self.get8(0) as i8 as u16,
            0x99 => self.r[DX] = if self.r[AX] & 0x8000 != 0 { 0xFFFF } else { 0 },
            0x9A => { let (o, s) = (self.f16(), self.f16()); self.push(self.s[CS]); self.push(self.ip); (self.ip, self.s[CS]) = (o, s); }
            0x9B => {}
            0x9C => self.push(self.f),
            0x9D => self.f = self.pop() | 0xF002,
            0x9E => self.f = self.f & 0xFF00 | self.get8(4) as u16 & 0xD5 | 2,
            0x9F => self.set8(4, self.f as u8),
            0xA0 | 0xA1 => { let o = self.f16(); let v = self.get(Rm::Mem(self.s[self.seg.unwrap_or(DS)], o), w); self.put(Rm::Reg(AX), w, v); }
            0xA2 | 0xA3 => { let o = self.f16(); let v = self.get(Rm::Reg(AX), w); self.put(Rm::Mem(self.s[self.seg.unwrap_or(DS)], o), w, v); }
            0xA8 | 0xA9 => { let b = if w { self.f16() } else { self.f8() as u16 }; self.alu(4, self.r[AX], b, w); }
            0xA4..=0xA7 | 0xAA..=0xAF => self.string(op, rep),
            0xB0..=0xB7 => { let v = self.f8(); self.set8((op & 7) as usize, v); }
            0xB8..=0xBF => self.r[(op & 7) as usize] = self.f16(),
            0xC0 | 0xC1 | 0xD0..=0xD3 => { let (k, m) = self.modrm(); let n = if op < 0xD0 { self.f8() } else if op < 0xD2 { 1 } else { self.get8(1) }; let a = self.get(m, w); let v = self.shift(k, a, n, w); self.put(m, w, v); }
            0xC2 | 0xC3 => { let n = if op == 0xC2 { self.f16() } else { 0 }; self.ip = self.pop(); self.r[SP] = self.r[SP].wrapping_add(n); }
            0xCA | 0xCB => { let n = if op == 0xCA { self.f16() } else { 0 }; self.ip = self.pop(); self.s[CS] = self.pop(); self.r[SP] = self.r[SP].wrapping_add(n); }
            0xC4 | 0xC5 => { let (r, m) = self.modrm(); if let Rm::Mem(s, o) = m { self.r[r] = self.rw(s, o); self.s[if op == 0xC4 { ES } else { DS }] = self.rw(s, o.wrapping_add(2)); } }
            0xC6 | 0xC7 => { let (_, m) = self.modrm(); let v = if w { self.f16() } else { self.f8() as u16 }; self.put(m, w, v); }
            0xC8 => { let (n, l) = (self.f16(), self.f8() & 31); self.push(self.r[BP]); let fp = self.r[SP]; for i in 1..=l { if i < l { self.r[BP] = self.r[BP].wrapping_sub(2); let v = self.rw(self.s[SS], self.r[BP]); self.push(v); } else { self.push(fp); } } self.r[BP] = fp; self.r[SP] = self.r[SP].wrapping_sub(n); }
            0xC9 => { self.r[SP] = self.r[BP]; self.r[BP] = self.pop(); }
            0xCC => return Stop::Int(3),
            0xCD => return Stop::Int(self.f8()),
            0xCE => if self.flag(OF) { return Stop::Int(4); },
            0xCF => self.leave(),
            0xD4 => { let b = self.f8(); if b == 0 { return Stop::Int(0); } let a = self.get8(0); self.r[AX] = ((a / b) as u16) << 8 | (a % b) as u16; self.szp(self.r[AX], false); }
            0xD5 => { let b = self.f8(); let v = self.get8(4).wrapping_mul(b).wrapping_add(self.get8(0)); self.r[AX] = v as u16; self.szp(v as u16, false); }
            0xD6 => { let v = if self.flag(CF) { 0xFF } else { 0 }; self.set8(0, v); }
            0xD7 => { let v = self.rb(self.s[self.seg.unwrap_or(DS)], self.r[BX].wrapping_add(self.get8(0) as u16)); self.set8(0, v); }
            0xD8..=0xDF => { self.modrm(); } // no maths chip fitted: these do nothing, as on a real PC without one
            0xE0..=0xE3 => { let d = self.f8() as i8 as u16; if op != 0xE3 { self.r[CX] = self.r[CX].wrapping_sub(1); } let z = self.r[CX] == 0; if match op { 0xE0 => !z && !self.flag(ZF), 0xE1 => !z && self.flag(ZF), 0xE2 => !z, _ => z } { self.ip = self.ip.wrapping_add(d); } }
            0xE4 | 0xE5 => return Stop::In(self.f8() as u16, w),
            0xE6 | 0xE7 => { let p = self.f8() as u16; return Stop::Out(p, self.r[AX], w); }
            0xEC | 0xED => return Stop::In(self.r[DX], w),
            0xEE | 0xEF => return Stop::Out(self.r[DX], self.r[AX], w),
            0xE8 => { let d = self.f16(); self.push(self.ip); self.ip = self.ip.wrapping_add(d); }
            0xE9 => { let d = self.f16(); self.ip = self.ip.wrapping_add(d); }
            0xEA => { let (o, s) = (self.f16(), self.f16()); (self.ip, self.s[CS]) = (o, s); }
            0xEB => { let d = self.f8() as i8 as u16; self.ip = self.ip.wrapping_add(d); }
            0xF4 => self.halted = true,
            0xF5 => self.f ^= CF,
            0xF6 | 0xF7 => {
                let (k, m) = self.modrm();
                let a = self.get(m, w);
                match k {
                    0 | 1 => { let b = if w { self.f16() } else { self.f8() as u16 }; self.alu(4, a, b, w); }
                    2 => self.put(m, w, !a),
                    3 => { let v = self.alu(5, 0, a, w); self.put(m, w, v); }
                    4 => if w { let v = self.r[AX] as u32 * a as u32; self.r[AX] = v as u16; self.r[DX] = (v >> 16) as u16; self.set(CF | OF, v >> 16 != 0); } else { let v = self.get8(0) as u16 * a; self.r[AX] = v; self.set(CF | OF, v >> 8 != 0); },
                    5 => if w { let v = self.r[AX] as i16 as i32 * a as i16 as i32; self.r[AX] = v as u16; self.r[DX] = (v >> 16) as u16; self.set(CF | OF, v != v as i16 as i32); } else { let v = self.get8(0) as i8 as i16 * a as u8 as i8 as i16; self.r[AX] = v as u16; self.set(CF | OF, v != v as i8 as i16); },
                    _ => {
                        // Dividing by zero, or a result that doesn't fit, raises interrupt 0.
                        if a == 0 { return Stop::Int(0); }
                        if w {
                            let n = (self.r[DX] as u32) << 16 | self.r[AX] as u32;
                            let (q, r) = if k == 6 { let (q, r) = (n / a as u32, n % a as u32); if q > 0xFFFF { return Stop::Int(0); } (q, r) } else { let (n, d) = (n as i32 as i64, a as i16 as i64); let q = n / d; if q != q as i16 as i64 { return Stop::Int(0); } (q as u32, (n % d) as u32) };
                            (self.r[AX], self.r[DX]) = (q as u16, r as u16);
                        } else {
                            let n = self.r[AX];
                            let (q, r) = if k == 6 { let (q, r) = (n / a, n % a); if q > 0xFF { return Stop::Int(0); } (q, r) } else { let (n, d) = (n as i16 as i32, a as u8 as i8 as i32); let q = n / d; if q != q as i8 as i32 { return Stop::Int(0); } (q as u16, (n % d) as u16) };
                            self.r[AX] = r << 8 | q & 0xFF;
                        }
                    }
                }
            }
            0xF8 | 0xF9 => self.set(CF, w), 0xFA | 0xFB => self.set(IF, w), 0xFC | 0xFD => self.set(DF, w),
            0xFE | 0xFF => {
                let (k, m) = self.modrm();
                let a = self.get(m, w);
                match k {
                    0 | 1 => { let c = self.flag(CF); let v = self.alu(if k == 0 { 0 } else { 5 }, a, 1, w); self.put(m, w, v); self.set(CF, c); }
                    2 => { self.push(self.ip); self.ip = a; }
                    4 => self.ip = a,
                    3 | 5 => if let Rm::Mem(s, o) = m { let to = (a, self.rw(s, o.wrapping_add(2))); if k == 3 { self.push(self.s[CS]); self.push(self.ip); } (self.ip, self.s[CS]) = to; },
                    6 => self.push(a),
                    _ => { self.ip = start; return Stop::Unknown(op); }
                }
            }
            _ => { self.ip = start; return Stop::Unknown(op); }
        }
        Stop::None
    }
}
