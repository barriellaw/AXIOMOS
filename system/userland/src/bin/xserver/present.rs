//! Present, the extension for showing a finished picture at the right moment. Vulkan's library asks for it before it draws, and libxcb ends the
//! connection of whoever asks for an extension that isn't there. The pictures themselves come with `PutImage`, because nothing here shares
//! memory, so what there is of it is what comes before: a version, what it can do (nothing special), and news of a window's size.
//! Written from "The Present Extension", version 1.0.
use crate::{proto::*, tree::*};

/// So many windows a program can ask about.
const ASKS: usize = 64;

impl<D: Desktop> Server<D> {
    pub fn present(&mut self, who: u32, op: u8, r: &mut R) -> Res {
        match op {
            0 => { let v = (r.u32()?, r.u32()?).min((1, 0)); self.answer(who, reply(0, W::default().w(v.0).w(v.1).zeros(16))) }
            3 => {
                let (id, window, mask) = (r.u32()?, r.u32()?, r.u32()?);
                if mask > 15 { return Err((VALUE, mask)); }
                self.mine(who, window)?;
                let Some(c) = self.client(who) else { return Ok(()) };
                match c.shows.get(&id) { Some(of) if *of != window => return Err((MATCH, id)), None if mask & 1 == 1 && c.shows.len() >= ASKS => return Err((ALLOC, id)), _ => {} }
                // Its other news is about pictures that were shown this way, and there are none.
                if mask & 1 == 1 { c.shows.insert(id, window); } else { c.shows.remove(&id); }
                Ok(())
            }
            4 => { r.u32()?; self.answer(who, reply(0, W::default().w(0).zeros(20))) }
            _ => { self.say(format!("request {op} of Present isn't there yet")); Err((REQUEST, 0)) }
        }
    }
    /// A window has another place or size: whoever asked for it this way hears it this way too.
    pub fn tell_size(&mut self, window: u32, (x, y): (i32, i32), (w, h): (i32, i32)) {
        let who = self.owner(window);
        let Some(c) = self.client(who).filter(|c| !c.shows.is_empty()) else { return };
        let ids: Vec<u32> = c.shows.iter().filter(|s| *s.1 == window).map(|s| *s.0).collect();
        for id in ids {
            let mut e = reply(PRESENT, W::default().h(0).h(0).w(id).w(window).h(x).h(y).h(w).h(h).h(0).h(0).h(w).h(h).w(0));
            e[0] = 35;
            let _ = self.answer(who, e);
        }
    }
}
