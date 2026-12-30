//! Things to do, kept in a file: the app that `docs/EXTENDING.md` shows, word for word.
use std::{fs, io::ErrorKind};
use userland::kit::{self, Key};

const FILE: &str = "/home/to-do.txt";
const NEW: &str = "/home/.to-do.new";

fn main() {
    let text = match fs::read_to_string(FILE) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        // Not an empty list: the next change would be written over it.
        Err(e) => { eprintln!("{FILE} can't be read: {e}"); std::process::exit(1) }
    };
    let mut things: Vec<String> = text.lines().map(String::from).collect();
    let (mut new, mut at, mut wrong) = (String::new(), 0, String::new());
    kit::run("To do", 420, 360, |ui| {
        let before = things.clone();
        ui.heading(&format!("{} things to do", things.len()));
        ui.row(|ui| {
            ui.text("new", &mut new);
            if (ui.button("Add") || ui.key(Key::Enter)) && !new.is_empty() { things.push(std::mem::take(&mut new)); ui.focus("new"); }
            if ui.button("Done") && at < things.len() { things.remove(at); }
        });
        ui.list("things", things.len(), &mut at, |i| things[i].clone());
        if things != before { wrong = fs::write(NEW, things.join("\n")).and_then(|_| fs::rename(NEW, FILE)).err().map_or(String::new(), |e| format!("This isn't saved: {e}")); }
        if !wrong.is_empty() { ui.label(&wrong); }
    })
}
