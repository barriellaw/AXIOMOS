# Extending AXIOM

Recipes. Each lists the files to touch, in order. Finish every one with `cargo test`.

## A Linux system call

A missing call returns error 38 and the kernel logs
`[axiom] <program> asked for unknown system call <number>` on the serial line, so a program
that "almost runs" usually names what to add.

1. `system/kernel/src/sys.rs`, function `call`: add an arm `N => ...` using the Linux x86-64
   number. Helpers in the same file cover most needs: `file(fd)`, `add_fd`, `text(addr)`,
   `path_at(dir, path)`, `meta`, `put_stat`.
2. Every address from the program goes through `mem::user`, `mem::user_mut`, `mem::get`,
   `mem::put` or `mem::cstr`. Never turn a program's number into a pointer yourself.
3. If the call can wait, wait with `task::block()` and return its error. After waiting, check
   any buffer you still hold with `mem::still`. A new kind of open file needs its own arms in
   `Open::readable`, `writable` and `arrivals`, or epoll programs waiting for it will hang.
   If the kernel keeps something for a program, however small, limit how much and ask `mem::tight` first.
   An arm that answers yes without doing what was asked calls `pretend`, so that it shows in the report. Prefer an error.
4. Return errors as positive Linux numbers in `Err`. (`sys::explain` puts the errors of
   starting a program into words; extend it only for those.)
5. If the call takes an address or a size, add a step to `attack` in `tests/axiom.rs` that
   passes a kernel address and a wrapping size.
6. If Linux's behaviour has fine points, add lines to a test program that runs on both systems:
   `waits.rs` for waiting, `files.rs` for files and folders, `locals.rs` for sockets, pipes and shared memory, `nets.rs` for Internet
   sockets. Names in it have to be
   different each time it runs, as it may run more than once at a time.

## One of AXIOM's own system calls

1. Take the number from `docs/ROADMAP.md`, decision 6. `0xA00F`, `0xA029` and `0xA02A` are in use, and
   those between the first two are promised to specs. A call that no spec names gets a new row there first.
   `system/kernel/src/sys.rs`: add the arm.
2. `system/userland/src/lib.rs`: add the constant with the same number.
3. `docs/ARCHITECTURE.md`: add a row to the table.

## A Windows function

Find out what is missing by running the program from AXIOM's terminal:

- A function the program imports and then calls stops it with `<exe> needs the Windows
  function <name> (from <dll>), which AXIOM doesn't have yet.`
- A function it asks for by name while running (`GetProcAddress`) fails quietly. After
  `export AXIOM_TRACE=1` each one prints as `[asked for NAME, not there]`, and each exception
  as `[raised 0x...]`.

1. Pick the file in `system/userland/src/bin/winrun/` by what the function belongs to:

   | File | Holds |
   |---|---|
   | `kernel.rs` | kernel32, ntdll, advapi32: files, memory, threads, handles, console, processes |
   | `crt.rs` | The C runtime: msvcrt, ucrtbase, vcruntime140 |
   | `gui.rs` | user32 and gdi32: windows, messages, controls, drawing |
   | `fonts.rs` | Fonts: what programs ask about them, and the box to choose one (a submodule of `gui`) |
   | `outlines.rs` | What only font files answer: adding them, numbers of letters, outlines, tables (a submodule of `gui`) |
   | `res.rs` | Resources: menus, dialogs, strings, bitmaps (a submodule of `gui`) |
   | `seh.rs` | Exceptions and unwinding |
   | `net.rs` | ws2_32 and wsock32: sockets, names, socket events |
   | `extra.rs` | Smaller functions real programs turned out to need |

2. Add the function inside that file's `api! { ... }` block, under its exact Windows name. The
   macro makes it `extern "win64"` and adds it to the file's `table()`.
3. A function that only has to answer yes, no or nothing goes in the file's `more()` list
   instead, pointing at one of the small helpers there (`one`, `zero`, `yes`, `no`,
   `unsupported`).
4. A function with a variable number of arguments is written as `name_(a: *const u64)` and
   wrapped with `variadic!(v_name => name_)` (`base.rs`); see `printf_` in `crt.rs`. Add
   `("name", v_name)` to that file's `more()` list, since the wrapper is outside `api!`.
5. If the function's DLL is not yet in `BUILT_IN` in `winrun/main.rs`, add the name there
   (lower case, no `.dll`). Names starting `api-ms-` and `ext-ms-` are already accepted.
6. Text arrives in two encodings. Use `wstr`/`astr` to read and `out_w`/`out_a` to write
   (`base.rs`). Paths from a program go through `path_in`. Errors are set with `set_error`.
7. Write the function from Microsoft's public documentation. Do not copy code from Wine or
   ReactOS.

Some programs ask for a function by number. The numbers of ws2_32 are in `NUMBERS` in `winrun/net.rs`, and
those that differ in wsock32 in `OLDER`. For any
other library a number gets the stand-in that names it when it is called.

Functions are looked up by name only, across all DLLs. Two DLLs exporting the same name with
different behaviour would collide; none do so far.

## An X11 request or extension

1. `system/userland/src/bin/xserver/tree.rs`, `run`: an arm with the request's number. Keyboard, mouse and selections are in `input.rs`, the clipboard in `clip.rs`, shapes in
   `draw.rs`. Read numbers with `R`, which fails instead of reading too far. Check whose a thing is with `mine`, `drawable` or `gc`.
2. Memory a program can ask for goes through a `Meter`, and work that grows with its numbers through `costs`.
3. An extension also needs its name and first number in requests 98 and 99. `xi.rs` and `xkb.rs` show some with events of their own. A name in an answer comes from `atom`, or it goes with the program that made it. Before you announce one, run the
   programs that already work: they may use it too, or, as GTK 3 with XInput, fail where a second one is missing.
4. `tests/xserver.rs`: what it answers, what it refuses, and `a_hostile_program_does_no_harm`, which must send it too. Write from the protocol's
   documents, never from another server's code.

## A DOS or BIOS service

1. `system/userland/src/bin/dosrun/main.rs`. Interrupts arrive in `service`; `int 21h` goes on
   to `dos(ah, al)`. Add the arm there.
2. Results go back in the model's registers (`self.c.r[AX]`) and the carry flag
   (`self.c.set(CF, ...)`).
3. A missing processor instruction shows up as `Stop::Unknown`. Add it to `step` in `cpu.rs`
   and add a `same!` line to `tests/processor.rs`.

## A program that ships with AXIOM

1. Source in `system/userland/src/bin/<name>.rs` (or a folder with `main.rs`). It is an
   ordinary static Linux program and may use `std`. Shared helpers are in
   `system/userland/src/lib.rs`.
2. `build.rs`: add a `put(...)` line. System parts go to `axiom/<name>`, samples to
   `programs/<name>`.
3. To have it on the PATH, add a line to the `links` text in `build.rs`
   (`/bin/<name> /axiom/<name>`).
4. A new Windows sample also needs a line in `system/samples/build.rs`. A new DOS sample needs
   nothing more than its `put` line.

To add someone else's program for a session, copy it into `programs/` and run again. Its
shared libraries come along; its other support files do not.

## A service

A program that runs without a window, from the start on. `docs/specs/63-services.md` has every line its file may have.

1. The program stays in the foreground, prints what it has to say, and ends when it gets signal 15. With `socket` its socket is file 3; with
   `ready = "says-so"` it writes `ready` and a new line to file 4.
2. One of AXIOM's own: put `<name>.service` in `system/services/`. `build.rs` places it in `/axiom/services.d`. `if-off` is needed and says what a
   person misses without it. For your own computer: put it in `/etc/axiom/services` and type `services again <name>`.
3. At a time: `at = "03:30"`, `at = "sun 03:30"` or `every = "6h"` in the file makes it a job, which ends when it is done. It has six tries each time, so one that ends
   with something else than 0 without meaning it needs `again = "never"`. From Terminal, `services add "at 03:30" /home/backup.sh` writes such a file for the
   person. A new rule about jobs goes in `watch.rs`, with a week of it in `tests/services.rs`.
4. `services check FILE` says what is wrong with a file and how much memory and how many files its programs may have, `services log <name>` what the program said.
5. The mouse tests start AXIOM's own services too. In a test with a script, start the watcher yourself: `/axiom/services watch FILE... &`. `desk_starting` with
   `-rtc base=2026-12-28T22:00:00` sets the clock.

## A message for a file AXIOM can't run

1. `identify` in `system/kernel/src/exec.rs`: return `no(family, label, why)`. `label` is the
   short name shown in the Programs window. `why` is one or two plain sentences, and where
   possible says what the person can do instead.
2. `tests/axiom.rs`, `trouble_is_explained_and_stays_contained`: write a file with the right
   first bytes and assert on part of the message.

## Another kind of program altogether

For a system AXIOM doesn't run yet (32-bit Windows, macOS, Android):

1. Write a translator as a new program under `system/userland/src/bin/`.
2. Add a `Family` and make `identify` return it without a problem.
3. In `exec::exec`, route that family to the translator the way `Windows`, `Dos` and `Package` are routed. Without it,
   the file ends up in `/bin/sh`.
4. Add a sample and a test. Do not describe it as working until a program that was not written
   for the purpose has run.

## A desktop app

A program with a window, made with the kit in `system/userland/src/kit/`. This one keeps a list of things to do, and is `system/userland/src/bin/to-do.rs`:

```rust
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
```

1. Copy it to `system/userland/src/bin/NAME.rs`. Every file there is a program of its own.
2. Try it: `cargo build`, then `cargo run -- --add "$(ls -t target/debug/build/*/out/target-userland/*/release/NAME | head -1)"`. In AXIOM it is then in the menu.
3. To have it on every disk, add its name in `build.rs` where `viewer` is: that puts it at `/axiom/NAME`. In `/programs` it would be a line in the menu, and the tests count those.

What the example can't show:

- **The function runs several times for each event**, once to hear it, once to measure and once to draw. What isn't inside an `if ui.button(..)` or another answer happens that often. So the example writes its file only when something has changed.
- A file that can't be read isn't an empty one. And a new one gets the old one's name only when all of it is written, or a full disk loses both.
- Say what is there, always. `if wrong { ui.label(..) }` is fine, but `a && ui.button("Go")` takes the button away while `a` isn't true, and `ui.button("Go") && a` leaves it there.
- `row` puts things beside each other, `fill` takes what is left between them. Lists, text boxes and pictures grow by themselves.
- What takes long belongs into another thread, or the window doesn't answer and AXIOM offers to end it. The thread calls `kit::ring()` when it has something. `viewer.rs` does that.
- `ui.wake_in(1000)` calls the function again in a second, once. A clock says it each time, outside of any `if ui.button(..)`: `if started.is_some() { ui.wake_in(1000); }`.
- A button's words are its name. One that counts, `Stop (9)`, is another button a second later, and a click that began on the old one is lost: put what changes into a label.
- After a click a button has the keys. `ui.focus("new")` in the answer gives them back to the text box.
- Words in a row that is too long are cut, with three dots. By themselves they go on in the next line.
- When the window closes the program ends at once: a thread that is writing is cut off, and a `BufWriter` isn't emptied.
- An app that has something to lose asks `if ui.on_close()`, says what would be lost, and ends with `ui.close()`. One that doesn't ask ends at once.
- `docs/specs/35-app-kit.md` lists all there is, under "The kit".

### A large program by others

1. `apps/NAME/recipe.toml`: `name`, `version`, `released`, `licence`, `source`, `tag`, `file` (a `.tar.zst` or `.tar.gz` in `apps/built/`), its `sum` and `start`, the program's path in it. Also `icon`, a picture in it; `opens`, of `http`, `https`, `html` and `pdf`; `person = true` when it refuses to be user 0; `needs`, `asks` and `comes`. `docs/specs/46-browser-and-office.md` says what each is for, and the two recipes there are can be copied.
2. Beside it the script that makes the file: `build.sh`, which builds it from its source, or `get.sh`, as the launcher has it, which checks the makers' signature (`signed-by`). Neither replaces a file that is there.
3. `cargo run -- --apps --data NEW_FILE`: its line is in the menu. What it lacks is in the log and in `target/axiom-missing.txt`.
4. A test that clicks on that line (`desk_with_apps` in `tests/axiom.rs`), and lines in `docs/STATUS.md` for what ran.

### An app inside the kernel

Only for what needs kernel data, as Monitor does: a mistake there stops the whole computer. In `system/kernel/src/desktop.rs`:

1. Add a variant to `Body` for what the window holds and one to `Do` for the action that
   opens it.
2. Handle the new `Do` where the others are handled, draw the new `Body` in `Win`'s drawing
   code, and handle its keys and clicks beside the others.
3. For a desktop icon, add to `ICONS` and `icon_do`, and its drawing to `icon`. A line in the menu goes into `menu_items`: the tests count lines from below, by the names at `TERMINAL` in `tests/axiom.rs`.
4. What needs the desktop to be free, as `settings::choose` does, goes into the queue and is done in `tick`, not in a method of `Desk`.

## A shell command

`builtin` in `system/userland/src/bin/shell.rs`. Most are written `"name" if !have("name")`
so that the BusyBox version wins when it is on the disk. Add the command to `HELP`.

## A library for cryptography

Only for a stage of a spec that needs it, and only one on the list in `docs/specs/49-cryptography.md`. That spec's "Contracts" say what each function promises.

1. In `system/crypto/Cargo.toml`: its exact version (`"=1.2.3"`), without default features. Look the version up in rustsec.org's list first.
2. `cargo vendor --versioned-dirs vendor` there, and the same versions in the lock files of `system/kernel` and `system/userland`.
3. Behind the feature `full` unless the kernel needs it. A function in `system/crypto/src/secrets.rs`, or in `lib.rs` for the kernel, whose name says what it is for, never which method it uses, and doesn't panic because of what it is given. What a secure connection needs is behind `web`, which the kernel never gets.
4. Published examples in `known_secrets.rs`, or `known.rs` for the kernel, each also with one bit changed. A new name there is run in all three places by itself; add it to `tests/crypto.rs`.
5. The names in `deny.toml`. If the kernel uses it, look for SSE in the kernel's code (`objdump -d`, `xmm`): there must be none.

## A program of AXIOM's that uses the Internet

Copy how `fetch` does it (`connect` in `system/userland/src/bin/fetch/main.rs`): `Trust::read` with `/axiom/roots.pem`, a limit on how long to wait, `crypto::web::web`, and `http::refusal` for what a person reads. No option,
variable or setting may change whom it trusts or skip the check, and there is no button to go on. What a server says is read in a file without system calls, tested with damaged answers.

## Numbers for keys

Whatever makes a key, a salt or a nonce in the kernel takes it from `random::for_keys`, never from `random::fill`.

## A driver for a virtio device

`blk.rs` is the example.

1. Write `system/kernel/src/<name>.rs` and call its `init()` from `dev::init`, after `blk::init`.
2. In `init`, find the device in `pci::all()` (vendor `0x1AF4`; numbers are in
   `docs/specs/01-devices.md`) and pass it to `virtio::Device::open` with the feature bits you
   want as a mask. `None` means it can't be used, and the log already says why.
3. Take queues with `queue(n)`, then call `start()`.
4. Give the device only pages from `mem::alloc_frame`, and never free them. Copy between those and
   a program's buffer in the system call, after the usual `mem::user` checks.
5. A device whose data arrives unasked needs a turn in the main loop: call it from `dev::poll`, which
   `main.rs` calls each time round. Nothing there may use `task::cur()`, because no program is running.
6. Don't call `task::yield_now` while waiting for a device. The comment at the top of `blk.rs`
   says why.

## A keyboard layout

In `system/keys.rs`, each at the end of its list (the place is its number, which programs see, so none is moved or used twice): its name in `NAMES`, what Settings calls it in `TITLES`, its two letters for the bar in `BAR`, and its chart, taken from Microsoft's published one: a key's number and up to four signs, a dot for none. Then:

1. In `tests/keys.rs`, add it to the comparison with `ckbcomp`, with what differs on purpose. That test also wants a drawing for every sign: see the next part.
2. Add what is on its keys for Windows to `windows`.
3. Its line in `docs/specs/14-settings.md`. Until 59, a dead key gives nothing or its sign at once, as on `de`; a layout with such keys counts in `has_dead`, and Settings says what can't be typed.

## A font change

Letters are pen strokes in `system/font/font.rs`: ASCII in `GLYPHS`, the rest in `MORE`. One that looks like another goes into `SAME`, one with a
mark into `MARKED`: name the mark, the letter and the new letter. Capitals are 10 high and start at 0, small letters start at 3.4, tails end at 13; nothing
may go above -1.2 or below 13.5. Then:

1. Add the letter to `alphabets` in `tests/font.rs` and run `cargo test --test font`. It says when a letter leaves its cell or looks like another.
2. Look at it in `target/letters.ppm`, which that test writes.

The kernel (`gfx.rs`) and programs (`system/userland/src/text.rs`) find new letters by themselves. ASCII at the four sizes in `write_all` is drawn when
AXIOM is built, and a checksum holds it still. The same numbers are in `draw.rs`, so change both.
