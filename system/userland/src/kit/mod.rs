//! For AXIOM's own apps with a window: `run` makes one and calls a function that says what is in it. `ui.rs` has the buttons, lists and text boxes, and the rules an app has to know.
//! `docs/EXTENDING.md` begins with an app of 30 lines.
pub mod canvas;
pub mod look;
pub mod ui;
use crate::{WIN_CREATE, WIN_EVENT, WIN_PAINT, WIN_TITLE, WIN_WAIT, clip_get, clip_set, cstr, syscall};
use std::{sync::OnceLock, time::{Duration, Instant}};
pub use ui::{Event, Fit, Key, Seen, Ui};

/// Rung by another thread, it makes `run` call the app, however many rings there were. The number is a file of the kernel's that counts, or none.
static BELL: OnceLock<i64> = OnceLock::new();
fn bell() -> i64 { *BELL.get_or_init(|| syscall(290, [0, 0x80800, 0, 0, 0, 0])) }
/// For a thread that has something for the app.
pub fn ring() { syscall(1, [bell() as u64, &1u64 as *const u64 as u64, 8, 0, 0, 0]); }

/// Shows a window until the app closes it, or the person does. Its inside is `w` by `h`.
pub fn run(title: &str, w: u32, h: u32, mut frame: impl FnMut(&mut Ui)) -> ! {
    let win = syscall(WIN_CREATE, [cstr(title).as_ptr() as u64, w as u64, h as u64, 0, 0, 0]);
    let (events, bell) = (syscall(WIN_WAIT, [0; 6]), bell());
    if win <= 0 || events < 0 || bell < 0 { eprintln!("There can't be another window now. Close something and try again."); std::process::exit(1); }
    let mut ui = Ui::new(w as i32, h as i32, |s| clip_set(s).is_ok());
    let (mut called, mut due) = (title.to_string(), None::<Instant>);
    loop {
        if ui.stale {
            ui.draw(&mut frame);
            if !ui.ended { syscall(WIN_PAINT, [win as u64, ui.canvas.px.as_ptr() as u64, 0, 0, 0, 0]); }
            // A point in time, not a stretch of it: a mouse that keeps moving would begin the stretch again and again.
            due = ui.wake.and_then(|ms| Instant::now().checked_add(Duration::from_millis(ms)));
        }
        if ui.ended { std::process::exit(0); }
        // After what it shows: whoever reads the new title sees what belongs to it.
        if let Some(t) = ui.title.take() && t != called { syscall(WIN_TITLE, [win as u64, cstr(&t).as_ptr() as u64, 0, 0, 0, 0]); called = t; }
        // Two of the kernel's `pollfd`: the number, and what is waited for (1: something to read).
        let mut wait = [events as u64 | 1 << 32, bell as u64 | 1 << 32];
        // Rounded up, or the last part of a millisecond is spent asking.
        let left = due.map_or(u64::MAX, |d| d.saturating_duration_since(Instant::now()).as_micros().div_ceil(1000).min(i32::MAX as u128) as u64);
        syscall(7, [wait.as_mut_ptr() as u64, 2, left, 0, 0, 0]);
        // All that waits is heard before anything is drawn, but a mouse that never rests doesn't keep the window from changing.
        let mut e = [0u32; 6];
        for _ in 0..256 {
            if ui.ended || syscall(WIN_EVENT, [e.as_mut_ptr() as u64, 0, 0, 0, 0, 0]) != 1 { break; }
            let Some(mut e) = ui.read(e) else { continue };
            if ui.pastes(&e) { e = match clip_get() { Ok((s, _)) => Event::Paste(s), Err(_) => continue } }
            ui.hear(e, &mut frame);
        }
        let rung = wait[1] >> 48 != 0;
        if rung { syscall(0, [bell as u64, &mut 0u64 as *mut u64 as u64, 8, 0, 0, 0]); }
        if !ui.ended && (rung || due.is_some_and(|d| d <= Instant::now())) { ui.hear(Event::Nothing, &mut frame); }
    }
}
