# Roadmap

What AXIOM does not have yet, why each gap matters, and the order to close them. Written
2026-12-26 from the code as it was at commit `7710354`, and items 22 to 36 at `9b17f8e`. Those came
from looking for things that seem to work and don't. Every item here is **not built**, except
01, 02, 05 and 21, which are kept in the table because other specs refer to them.
`docs/STATUS.md` stays the record of what has run.

Each numbered item has a spec in `docs/specs/`. Read `docs/specs/README.md` before building
from one.

## How to read this

- **Foundations** are parts nothing else in AXIOM offers yet and several later items stand on.
- **The owner's list** is the six items `docs/STATUS.md` named, in the owner's order.
- **Completeness**, **new kinds of program** and **quality** are gaps found by reading the code.
- **Deferred** items have a reason and no spec.

## What the code shows is missing

| Gap | Where it shows |
|---|---|
| No network | `src/lib.rs` passes `-net none`. System calls 41 to 55 answer error 97 or 88 in `sys::call` |
| No sockets, not even between two programs | Same arms. `fs::Kind` has `File`, `Dir`, `Link`, `Dev` and nothing else |
| No memory shared between programs | `sys::mmap` answers error 19 for a shared writable file mapping. `Space::fork` copies every page |
| A program cannot watch a folder for changes | `sys::call` declines 253, 254, 294 (inotify). Stage 4 of spec 02 |
| No pseudo-terminals | `fs::init` makes `null`, `zero`, `random`, `urandom`, `full`, `tty`, `console` and no `ptmx` |
| Linux programs cannot open windows | Follows from no sockets. `desktop::win_create` is reachable only through AXIOM's own calls |
| 32-bit programs are refused | `exec::identify` lines for ELF class 1 and PE machine `0x14C`. The descriptor table in `arch.rs` has no 32-bit code entry |
| C++ exceptions through the runtime DLLs fail | `__CxxFrameHandler3` and `__CxxFrameHandler4` at `winrun/crt.rs` lines 420 and 421 |
| No sound | No sound device code. `Beep` in `winrun/gui.rs` has nowhere to send a tone |
| A program's support files do not reach the disk | `image::add_libraries` copies shared libraries only. python3 starts and fails |
| A program can only be added before the disk is built | The message in `exec::identify` says so. No shared folder, no download |
| No AVX | `arch::init` turns XSAVE off on purpose. `task::Task` saves 512 bytes per thread |
| One clipboard per program; no selection; no open and save boxes | `docs/STATUS.md`. `winrun/gui.rs` keeps the clipboard inside the program |
| The clock shows UTC; the keyboard is US only | `desktop.rs` line 557. `PLAIN` and `SHIFT` in `ps2.rs`. `ps2::Key::ch` is one byte |
| Four named Windows programs fail | `docs/STATUS.md`: WordPad, Task Manager, Wine's `find`, signtool |
| DOS has had no outside program, has no mouse and no sound | `docs/STATUS.md`. `int 33h` in `dosrun/main.rs` answers "no mouse" |
| Windows scripts, WebAssembly, installer packages and AppImages are refused | `exec::identify` |
| The security review is unfinished | `AGENTS.md`, "Kernel" |
| **Some file calls say yes and don't do it; one destroys a file** | `sys::call`: `renameat2` honours only flag 1, `fallocate` ignores its mode, locks always succeed, 280 is missing. Spec 23 has the table of what was run |
| **Notes closes without asking, and changes a file it saves** | `Desk::close`, `Desk::act` and `Desk::save` in `desktop.rs`. Run by hand; spec 28 |
| Nobody can see which calls a Linux program makes, or read the kernel's messages inside AXIOM | `AXIOM_TRACE` is read only in `winrun`. System call 103 is unknown |
| Programs can't be stopped and continued; limits are ignored | `sys::leave` skips signal 19. Arms 97 and 302 |
| AXIOM's shell has no loops, conditions, `name=value` or `$( )` | `split` and `builtin` in `shell.rs` |
| `fork` copies all memory; running out of memory is blamed on the program | `Space::fork`, `Space::fault`, `task::fault` |
| The whole start-up disk is read into memory | `read_dir` in the loader. A file of 400 MB nobody opened took 400 MB |
| Files can only open things; program windows can't be resized; the menu leaves programs out | `Desk::key`, `Desk::click`, `Desk::menu_items` |
| Letters outside ASCII are drawn as `?`, and Windows programs get one text size | `Font::glyph` in `gfx.rs`; `CreateFontW` and `LINE` in `winrun/gui.rs` |
| Windows programs can't keep settings, share named objects or use components | `Reg...` in `winrun/kernel.rs` and `extra.rs`; `CreateMutexW`; no `CoCreateInstance` |
| FreeBSD programs are refused | `exec::identify` |
| There is nothing to build AXIOM's own apps with, and pictures can't be opened | `system/userland/src/lib.rs` has only raw window calls |
| Saved files can't be reached, copied or brought back from this computer | `src/main.rs` can only make a save disk and start with it |

## Build order

```
01 devices ──┬─► 05 files that last ──► 14 settings
             ├─► 06 networking ◄── 02, 03
             ├─► 10 sound ──► 16 DOS
             └─► 11 shared folder
02 waiting ──► 03 local sockets ──► 07 Linux windows
04 pseudo-terminals            (alone)
08 32-bit programs             (alone, large)
09 Visual C++ runtime ──► 15 failed Windows programs
12 AVX   13 clipboard   17 Windows scripts   18 WebAssembly   19 packages   (each alone)
20 security review   (alone)        01 devices, 02 waiting, 05 files, 21 testing   (built)

22 tracing ─ ─► makes 23, 24, 32 and 34 easier
23 file calls ──► 32 Windows sharing ◄── 03
24 job control ──► 25 shell scripts, stage 4
26 shared pages ◄── 03 (stage 3)        27 disk on demand ◄── 01
30 text ──► 14 settings, stage 3
31 Windows registry ──► 33 Windows components ◄── 13
28 Files and Notes   29 windows and drawing   34 FreeBSD   35 app kit   36 saved files   (each alone)
```

| # | Spec | Needs first | Size | Why now |
|---|---|---|---|---|
| 01 | [Devices](specs/01-devices.md) | none | medium | **Built 2026-12-26** |
| 02 | [Waiting for many things](specs/02-waiting.md) | none | small | **Built 2026-12-26**, except stage 4 |
| 03 | [Local sockets and shared memory](specs/03-local-sockets.md) | 02 | medium | Windows for Linux programs, and the socket layer networking reuses |
| 04 | [Pseudo-terminals](specs/04-pseudo-terminals.md) | none | small | Terminal programs inside windows, `script`, `tmux`, `ssh` |
| 05 | [Files that survive power-off](specs/05-persistent-files.md) | 01 | medium | **Built 2026-12-26**, except stage 4 |
| 06 | [Networking](specs/06-networking.md) | 01, 02, 03 | large | Owner's item 2 |
| 07 | [Linux programs with windows](specs/07-linux-windows.md) | 02, 03 | large | Owner's item 3 |
| 08 | [32-bit programs](specs/08-32-bit.md) | none | very large | Owner's item 4 |
| 09 | [Visual C++ runtime DLLs](specs/09-vc-runtime.md) | none | medium | Owner's item 5 |
| 10 | [Sound](specs/10-sound.md) | 01 | medium | Owner's item 6 |
| 11 | [Support files and a shared folder](specs/11-support-files.md) | 01 for the folder | small, then medium | python3; adding a program without rebuilding |
| 12 | [AVX](specs/12-avx.md) | none | small | Programs built for newer processors stop with "used an instruction this computer doesn't have" |
| 13 | [Clipboard, selection, file boxes](specs/13-clipboard.md) | none | medium | Copying between two programs is basic desktop use |
| 14 | [Settings, time zone, keyboard](specs/14-settings.md) | 05 to remember; 30 for stage 3 | medium | The clock is wrong for most people; non-US keyboards type the wrong letters |
| 15 | [The Windows programs that failed](specs/15-windows-failures.md) | 09 for signtool | medium | Each is a named, repeatable failure |
| 16 | [DOS completeness](specs/16-dos.md) | 10 for sound | medium, then large | No outside DOS program has been tried |
| 17 | [Windows scripts](specs/17-windows-scripts.md) | none | small | Many Windows programs start from a `.bat` |
| 18 | [WebAssembly](specs/18-webassembly.md) | none | medium | A whole kind of program for one self-contained translator |
| 19 | [Packages and AppImages](specs/19-packages.md) | none | medium | "The program inside may still work" is something AXIOM can check itself |
| 20 | [Finish the security review](specs/20-security-review.md) | none | medium | AXIOM is "safe for trusted programs only" until this is done |
| 21 | [Testing and diagnosis](specs/21-testing.md) | none | small | **Built 2026-12-26** |
| 22 | [Call tracing, and a log that is kept](specs/22-tracing.md) | none | small | Shows in minutes what takes an hour to guess; finds the next false "yes" |
| 23 | [File calls that tell the truth](specs/23-file-truth.md) | none | medium | **Loses data today** |
| 24 | [Job control and process accounting](specs/24-job-control.md) | none; 04 for full use | medium | Control+Z does nothing; limits are ignored |
| 25 | [A shell that can run scripts](specs/25-shell-scripts.md) | none; 24 for `fg` and `bg` | medium | Without BusyBox no `#!/bin/sh` script with a loop runs |
| 26 | [Memory shared until written](specs/26-shared-pages.md) | 03, stage 3 | medium | Every program started from a big one copies all its memory first |
| 27 | [Start-up disk read on demand](specs/27-disk-on-demand.md) | 01 | medium | 11, 14 and 30 make the disk larger |
| 28 | [Files and Notes that are safe to use](specs/28-files-and-notes.md) | none; 13 for "Save as" | medium | **Loses data today** |
| 29 | [Window handling and drawing cost](specs/29-windows-and-drawing.md) | none | medium | Programs beyond the tenth can't be found in the menu |
| 30 | [Text at any size, in more alphabets](specs/30-text.md) | none | large | Most of the world's names show as `?` |
| 31 | [Windows registry](specs/31-windows-registry.md) | none | medium | Many Windows programs read it before anything else |
| 32 | [Windows objects shared between programs](specs/32-windows-sharing.md) | 03, 23 | medium | "Only one copy may run" doesn't hold; locks aren't real |
| 33 | [Windows components and shell calls](specs/33-windows-components.md) | 13, 31 | large | The modern file box, and opening a document from a program |
| 34 | [FreeBSD programs](specs/34-freebsd.md) | none; 22 helps | large | The nearest system AXIOM still refuses |
| 35 | [A kit for AXIOM's own apps, and a picture viewer](specs/35-app-kit.md) | none; 30 improves it | medium | Every app lives in the kernel for want of it |
| 36 | [Care of saved files, and giving AXIOM to someone](specs/36-saved-files-and-sharing.md) | 05 | small | No copy exists of the owner's files |

Suggested order, if one agent works alone: 22, 23 and stage 1 of 28 first, because they are cheap and
23 and 28 stop files from being lost. Then 03 and 06. Stage 3 of 03 and spec 26 change the same functions
in `mem.rs`; read both before building either.

## Decisions that shape several specs

Made here so the specs agree. Each can be changed; change it here and in the specs that cite it.

1. **The kernel has no outside crates and keeps none.** `system/kernel/Cargo.toml` has no
   dependencies today. The network stack, the disk format and the drivers are AXIOM's own.
2. **Devices are polled, not interrupt-driven, at first.** The kernel runs with interrupts off
   except in `arch::idle`, and the tick already polls the keyboard a thousand times a second.
   Polling devices the same way needs no change to that rule. Spec 01 keeps device interrupts
   as a later stage.
3. **The start-up disk stays read-only.** Saved files go to a second disk in AXIOM's own
   format. A failed write can then never stop AXIOM from starting.
4. **New kinds of program get a translator in userland**, as `docs/ARCHITECTURE.md` says. The
   kernel changes only where a translator cannot do the job (32-bit code, sockets, devices).
5. **Linux windows use X11 first.** Its core needs one local socket and nothing else. Wayland
   needs shared memory and passing open files between programs on day one.
6. **AXIOM's own system-call numbers** are given out here so two specs never take the same one:

   | Number | Name | Spec |
   |---|---|---|
   | `0xA00B` | `CLIP_SET` | 13 |
   | `0xA00C` | `CLIP_GET` | 13 |
   | `0xA00D` | `PICK_FILE` | 13 |
   | `0xA00E` | `SETTINGS` | 14 |
   | `0xA00F` | `WIN_WAIT` | 07 |
   | `0xA010` | `WIN_RULES` | 29 |
   | `0xA011` | `OPEN_PATH` | 33 |

   Take the next free number after `0xA011` for anything new and add it to this table.

   Kinds of window event (the second value of what `WIN_EVENT` gives) are given out the same way:

   | Kind | Event | Spec |
   |---|---|---|
   | 1, 6 | Key down, key up | built |
   | 2 | Pointer moved | built |
   | 3, 4 | Button down, button up | built |
   | 5 | The person wants to close the window | built |
   | 7 | Wheel | built |
   | 8 | Click outside a menu | built |
   | 9 | The window has a new size | 29 |

   And so are the bits of a page entry the processor leaves to the kernel: 9 "there is a page here"
   (built), 10 "never free this page here" (03), 11 "copy before writing" (26).
7. **Third-party programs used by tests are never committed.** A test looks for them on this
   computer, prints `SKIPPED: <name>` when one is missing, and the spec says where to get it.

## Deferred, with reasons

| Item | Why not now |
|---|---|
| More than one processor | `arch::Global` and every `Rc`/`RefCell` in the kernel are sound only on one processor with interrupts off. It is a rewrite of the kernel's sharing rules, and nothing on the list needs it |
| ARM programs (`exec::identify` names them) | They need a model of a whole other processor, as `dosrun/cpu.rs` is for the 8086 but far larger, and they would run many times slower. Most of them also exist for this processor |
| Real hardware (USB keyboard and mouse, AHCI, NVMe) | The owner has said a virtual computer is enough for now (`docs/STATUS.md`) |
| macOS and Android programs | The owner has excluded them for now |
| .NET, Java | Each needs a whole runtime, far larger than a translator. Revisit after 06 and 08, when an existing runtime built for Linux could simply be run |
| 16-bit Windows | Needs 16-bit protected mode inside a 64-bit kernel and a second Windows interface. Low use |
| Graphics cards, OpenGL, DirectX | No driver for one, and each is a large project. Software drawing through `WIN_PAINT` covers the programs that run today |
| Users and permissions | Every program runs as user 0 and file modes are stored but not enforced (`sys::call` arms 102, 104, 107, 108). AXIOM has one person at one desktop; spec 20 matters more |
| Swap | 1024 MB is enough for the programs that run. `mem::alloc_user` already refuses politely |
| Screen size chosen from inside AXIOM | The loader picks the mode from the firmware and the kernel has no display driver (see spec 14, "Out of scope") |

## Keeping this file true

When an item is built, move its line from here to `docs/STATUS.md` under "What has run", with
the program that proved it, and set the spec's status line to `Built` with the commit.
