# 36. Care of saved files, and giving AXIOM to someone

**Status:** Not built.
**Needs first:** 05 (built).

## Why

- **The files in `axiom-data.img` can only be reached from inside AXIOM.** `src/main.rs` can make
  the file, lock it and start AXIOM with it. It can't list it, copy a file out or in, or check it.
  If AXIOM doesn't start after a change to its code, the owner's files are out of reach, though
  they are intact.
- **There is no way back.** The save disk holds the newest state only. Nothing makes a copy before
  a new version of AXIOM writes to it, and the kernel is changed every day. A command that deletes
  the wrong folder is final 2 seconds later (`save::tick`).
- **The room is fixed.** `ROOM` in `src/main.rs` is 256 MB for new disks, in two halves. There is
  no way to enlarge one.
- **A saved build doesn't keep files by itself.** `save-build.sh` makes an ISO that anyone with
  QEMU can start, but new files are lost when it is turned off unless they also have this
  repository and Rust (`builds/README.md`). And `src/image.rs` copies this computer's own programs
  and libraries onto the disk; nobody sees a list of what goes out.

## In scope

- `cargo run -- --files ...`: look into a save disk from this computer.
- A copy kept automatically, and going back to one. A bigger disk.
- A saved build that keeps files on another Linux computer with QEMU, and a list of what is on it.

## Out of scope

- Changing `save/format.rs`. Everything here reads and writes the format as it is.
- Copies on the network. Encryption.
- A Windows or Mac package. Real hardware: spec 37. Installers: spec 55. Backups on a real PC:
  spec 54.
- Making the ISO itself: built (`src/iso.rs`, `save-build.sh`).

## Design

**The host uses the kernel's own reader.** `save/format.rs` is already compiled into the host
library as `axiom_host::save`. A second reader would drift away from the first.

**Never write into a disk that is in use, and never in place.** Commands that change something
write a whole new file beside the old one and rename it, holding the lock `keep` uses.

**Copies are whole files.** A save disk has holes where nothing was written, so a copy takes the
room of what is in it. Keeping older states inside the disk was turned down: it would change the
format and take room from the files.

## Where it goes

| File | Change |
|---|---|
| `src/files.rs` | **new**. Reading a save disk into a tree, and the commands |
| `save-build.sh` | Puts the start script, the empty save disk and the list beside the ISO |
| `system/start.sh` | **new**. The start script |
| `src/main.rs` | `Want`, `read`, `HELP`; the copy before starting; `keep` shares its lock |
| `src/lib.rs` | `new_save` with a size; `make_disk` can leave out this computer's programs |
| `tests/keeping.rs` | **new**. No QEMU needed for most of it |

## Contracts

### Commands

All take the disk from `--data FILE`, or `axiom-data.img`.

| Command | Does |
|---|---|
| `--files list [PATH]` | One line each: mode, size, time, path. Deleted start-up files are marked `deleted` |
| `--files get PATH TO` | Copies a file or folder out. Refuses to write over something: `<to> is already there.` |
| `--files put FROM PATH` | Copies a file or folder in |
| `--files check` | Reads everything; says how much is used, how many saves there are, and what is damaged |
| `--files grow SIZE` | Makes room for SIZE, such as `1G`. Never smaller |
| `--files copies` | Lists the copies, newest first |
| `--files back NUMBER` | Goes back to a copy, after keeping the present state as a new one |

Reading: `Header::newest`, then `replay` over the live half. Later entries win; `GONE` removes a
path and everything below it, as `save::init` has it: read `put_back` and do the same. Only files
that differ from the start-up disk are in there; `list` says so in its last line: `Files that came
with AXIOM and were never changed aren't listed.`

`get` with names from inside AXIOM: refuse a path that would leave the target folder. Links are
made as links only if they stay inside; others are skipped and named.

`put`, `grow` and `back` hold the lock. In use: the message `keep` gives today. `put` and `grow`
write a fresh disk with `fresh` and `Writer` from the merged tree. A damaged disk is never
rewritten: `check` first, `get` what is readable.

### Copies

- Before AXIOM starts with a save disk, `cargo run` copies it to `<name>.copies/1`, moving 1 to 2
  and so on, if it changed since the last copy. At most 5 are kept: the newest three, and one each
  at least a day and a week old when there is one.
- Use the file system's own cheap copy when it has one (`std::fs::copy` does on Linux), and keep
  holes.
- If there isn't room, say so and start anyway: `There wasn't room to keep a copy of your files
  first. AXIOM is starting without one.`
- `--no-copy` skips it. Scripts and tests make none unless asked.
- `.gitignore` already covers `axiom-data.img*`, and with it `axiom-data.img.copies/`. Same access
  rights as the disk: only the owner.

### A build that keeps files

`save-build.sh` already makes and checks the ISO. Beside it in the build's folder go:

- `start.sh`, a shell script that finds QEMU and the firmware as `computer_with` and `firmware`
  do, makes `axiom-data.img` beside itself from `empty.img.gz` on first use, and starts the ISO
  with it;
- `empty.img.gz`, a new save disk with nothing in it. Packed it is a few KB, because it is empty;
- in `details.md`, the full list of programs on the disc that came from this computer, with the
  package each is from.

`cargo run -- --iso FILE --own` leaves out everything from this computer: no BusyBox, bash, perl
or libraries, nothing from `programs/`. `save-build.sh` keeps BusyBox, with its source in
`builds/sources`, as it does now. A person's save disk is never put in.

The script's options must match `computer_with`. A test compares the two, or one will go stale.

Without BusyBox, `/bin/sh` is `/axiom/shell`, so scripts in an `--own` ISO need spec 25.

## Stages

1. **`list`, `get`, `check`.** They only read.
2. **Copies before starting, `copies`, `back`.**
3. **`put`, `grow`.**
4. **A saved build that keeps files.**

## Done when

- A file made in AXIOM's Notes can be copied out with AXIOM turned off, and is the same.
- After `rm -r /home` inside AXIOM, `back 1` brings everything from the last start back.
- A saved build started with its script on a Linux computer without Rust keeps a file over a
  restart.

## Tests

- `tests/keeping.rs`: write trees with `Writer`, read them with `files.rs`, compare; damage as in
  `tests/saves.rs`; `get` with `../` in a name and with a link that leads outside; `grow` twice.
  Which copies are kept, with pretended days.
- `files_survive_power_off`: also `list` and `get` on the disk it leaves.
- New test `a_saved_build_keeps_files`: an ISO, `start.sh` and `empty.img.gz` in a temporary
  folder; make a file, start again, read it. The window is switched off by an environment variable
  that the script passes to QEMU.
- **Never use `axiom-data.img` in a test.** Each makes its own disk in the temporary folder.

## Open questions

- **Is 5 copies right?** Default: yes. With `check` showing what they take, it can be changed.
- **What licence goes with a build?** The repository is under Apache 2.0. Default: `save-build.sh`
  puts `LICENSE` in the folder. The disc also holds parts of Rust's own library, whose notices
  have to go with it; collect them before giving a build to anyone.

## Documents to write from

- Spec 05, and the header of `system/kernel/src/save/format.rs`.
- `docs/ARCHITECTURE.md`, "Files". QEMU's manual, "Disk Images" and "Invocation".
