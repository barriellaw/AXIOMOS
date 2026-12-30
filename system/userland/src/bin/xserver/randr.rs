//! RANDR, the extension that says which screens there are: here always one, of the size it has. Written from "The X Resize, Rotate and
//! Reflect Extension", version 1.5. Nothing changes the screen, so there is never an event.
use crate::{proto::*, tree::*};

/// What shows the picture, where it goes out, and how large it is there.
const CRTC: u32 = 0x21;
const OUTPUT: u32 = 0x22;
const MODE: u32 = 0x23;
/// The time all of it was set up.
const SINCE: u32 = 1;
const RATE: u32 = 60;
const CALLED: &[u8] = b"AXIOM";

impl<D: Desktop> Server<D> {
    pub fn screens(&mut self, who: u32, op: u8, r: &mut R) -> Res {
        let (w, h) = (self.screen.0 as i32, self.screen.1 as i32);
        let out = |id: u32| if id == OUTPUT { Ok(()) } else { Err((NO_SCREEN, id)) };
        let crtc = |id: u32| if id == CRTC { Ok(()) } else { Err((NO_SCREEN + 1, id)) };
        let v = W::default();
        let v = match op {
            0 => { let (a, b) = (r.u32()?, r.u32()?).min((1, 5)); v.w(a).w(b) }
            4 => { let id = r.u32()?; r.u16()?; return self.mine(who, id).map(|_| ()); }
            5 | 6 | 8 | 25 | 31 | 32 | 42 => {
                let id = r.u32()?;
                self.mine(who, id)?;
                match op {
                    5 => return self.answer(who, reply(1, v.w(ROOT).w(SINCE).w(SINCE).h(1).h(0).h(1).h(RATE as i32).h(2).h(0).h(w).h(h).h(mm(w)).h(mm(h)).h(1).h(RATE as i32))),
                    6 => v.h(w).h(h).h(w).h(h),
                    8 | 25 => {
                        let name = format!("{w}x{h}");
                        let v = v.w(SINCE).w(SINCE).h(1).h(1).h(1).h(name.len() as i32).zeros(8).w(CRTC).w(OUTPUT);
                        v.w(MODE).h(w).h(h).w(w as u32 * h as u32 * RATE).h(w).h(w).h(w).h(0).h(h).h(h).h(h).h(name.len() as i32).w(0).b(name.as_bytes())
                    }
                    31 => v.w(OUTPUT),
                    32 => v.w(SINCE),
                    _ => { let name = self.atom(CALLED); v.w(SINCE).w(1).w(1).zeros(12).w(name).b(&[1, 1]).h(1).h(0).h(0).h(w).h(h).w(mm(w) as u32).w(mm(h) as u32).w(OUTPUT) }
                }
            }
            9 => { out(r.u32()?)?; v.w(SINCE).w(CRTC).w(mm(w) as u32).w(mm(h) as u32).b(&[0, 0]).h(1).h(1).h(1).h(0).h(CALLED.len() as i32).w(CRTC).w(MODE).b(CALLED) }
            // It has no properties.
            10 | 15 => { out(r.u32()?)?; v }
            11 => { out(r.u32()?)?; return Err((NAME, 0)); }
            20 => { crtc(r.u32()?)?; v.w(SINCE).h(0).h(0).h(w).h(h).w(MODE).h(1).h(1).h(1).h(1).w(OUTPUT).w(OUTPUT) }
            22 | 23 => { crtc(r.u32()?)?; v }
            // Shown as it is, once now and once for what is to come.
            27 => { crtc(r.u32()?)?; let one = |v: W| (0..9).fold(v, |v, i| v.w(if i % 4 == 0 { 1 << 16 } else { 0 })); one(one(v).w(0)).zeros(12) }
            28 => { crtc(r.u32()?)?; v.w(SINCE).zeros(24) }
            // Their answers have room for a no: it failed.
            2 | 21 | 29 => return self.answer(who, reply(3, v.w(SINCE).w(SINCE).w(ROOT))),
            // How bright the colours are, and which screen is the first: taken without doing it, because most programs end at any error.
            24 | 30 => return Ok(()),
            7 | 12..=14 | 16..=19 | 26 | 43 | 44 => { self.say("a program would like to change the screen, which it can't".into()); return Err((ACCESS, 0)); }
            _ => { self.say(format!("request {op} of RANDR isn't there yet")); return Err((REQUEST, 0)); }
        };
        self.answer(who, reply(0, v))
    }
}
