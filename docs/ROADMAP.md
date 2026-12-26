# Roadmap

What AXIOM does not have yet, why each gap matters, and the order to close them. Written
2026-12-26 from the code as it was at commit `7710354`. Every item here is **not built**.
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
| The kernel cannot talk to any device except the screen, the PS/2 keyboard and mouse, and the serial line | No PCI or virtio code under `system/`. `arch::init` masks both interrupt controllers; `arch::trap` handles only the tick (vector 32) |
| The kernel cannot read or write a disk | `system/loader/src/main.rs` (`read_dir`) reads every file through the firmware before the kernel starts |
| Nothing survives power-off | `fs::Data` is `Disk` (the start-up copy) or `Own` (memory). System calls 74, 75, 162 and 306 answer 0 and do nothing. QEMU runs with `-snapshot` |
| No network | `src/lib.rs` passes `-net none`. System calls 41 to 55 answer error 97 or 88 in `sys::call` |
| No sockets, not even between two programs | Same arms. `fs::Kind` has `File`, `Dir`, `Link`, `Dev` and nothing else |
| No memory shared between programs | `sys::mmap` answers error 19 for a shared writable file mapping. `Space::fork` copies every page |
| A program cannot wait on many things at once the modern way | `sys::call` declines 213, 232, 233, 281, 291 (epoll), 283 (timerfd), 282 and 289 (signalfd), 253, 254, 294 (inotify). 36, 37, 38 (timers and alarm) are unknown |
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
| No program corpus, no kernel log on `cargo run`, no CI | `tests/axiom.rs` has six tests. `src/main.rs` takes one flag |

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
20 security review   21 testing and diagnosis   (alone; do 21 early, it helps every other item)
```

| # | Spec | Needs first | Size | Why now |
|---|---|---|---|---|
| 01 | [Devices](specs/01-devices.md) | none | medium | Four later items cannot start without it |
| 02 | [Waiting for many things](specs/02-waiting.md) | none | small | Most network and window programs use epoll |
| 03 | [Local sockets and shared memory](specs/03-local-sockets.md) | 02 | medium | Windows for Linux programs, and the socket layer networking reuses |
| 04 | [Pseudo-terminals](specs/04-pseudo-terminals.md) | none | small | Terminal programs inside windows, `script`, `tmux`, `ssh` |
| 05 | [Files that survive power-off](specs/05-persistent-files.md) | 01 | medium | Owner's item 1 |
| 06 | [Networking](specs/06-networking.md) | 01, 02, 03 | large | Owner's item 2 |
| 07 | [Linux programs with windows](specs/07-linux-windows.md) | 02, 03 | large | Owner's item 3 |
| 08 | [32-bit programs](specs/08-32-bit.md) | none | very large | Owner's item 4 |
| 09 | [Visual C++ runtime DLLs](specs/09-vc-runtime.md) | none | medium | Owner's item 5 |
| 10 | [Sound](specs/10-sound.md) | 01 | medium | Owner's item 6 |
| 11 | [Support files and a shared folder](specs/11-support-files.md) | 01 for the folder | small, then medium | python3; adding a program without rebuilding |
| 12 | [AVX](specs/12-avx.md) | none | small | Programs built for newer processors stop with "used an instruction this computer doesn't have" |
| 13 | [Clipboard, selection, file boxes](specs/13-clipboard.md) | none | medium | Copying between two programs is basic desktop use |
| 14 | [Settings, time zone, keyboard](specs/14-settings.md) | 05 to remember | medium | The clock is wrong for most people; non-US keyboards type the wrong letters |
| 15 | [The Windows programs that failed](specs/15-windows-failures.md) | 09 for signtool | medium | Each is a named, repeatable failure |
| 16 | [DOS completeness](specs/16-dos.md) | 10 for sound | medium, then large | No outside DOS program has been tried |
| 17 | [Windows scripts](specs/17-windows-scripts.md) | none | small | Many Windows programs start from a `.bat` |
| 18 | [WebAssembly](specs/18-webassembly.md) | none | medium | A whole kind of program for one self-contained translator |
| 19 | [Packages and AppImages](specs/19-packages.md) | none | medium | "The program inside may still work" is something AXIOM can check itself |
| 20 | [Finish the security review](specs/20-security-review.md) | none | medium | AXIOM is "safe for trusted programs only" until this is done |
| 21 | [Testing and diagnosis](specs/21-testing.md) | none | small | Makes every other item cheaper to build and check |

Suggested first five, if one agent works alone: 21, 01, 05, 02, 03.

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

   Take the next free number after `0xA00F` for anything new and add it to this table.
7. **Third-party programs used by tests are never committed.** A test looks for them on this
   computer, prints `SKIPPED: <name>` when one is missing, and the spec says where to get it.

## Deferred, with reasons

| Item | Why not now |
|---|---|
| More than one processor | `arch::Global` and every `Rc`/`RefCell` in the kernel are sound only on one processor with interrupts off. It is a rewrite of the kernel's sharing rules, and nothing on the list needs it |
| Real hardware (USB keyboard and mouse, AHCI, NVMe) | The owner has said a virtual computer is enough for now (`docs/STATUS.md`) |
| macOS and Android programs | The owner has excluded them for now |
| .NET, Java | Each needs a whole runtime, far larger than a translator. Revisit after 06 and 08, when an existing runtime built for Linux could simply be run |
| 16-bit Windows | Needs 16-bit protected mode inside a 64-bit kernel and a second Windows interface. Low use |
| Graphics cards, OpenGL, DirectX | No device layer yet (01). Software drawing through `WIN_PAINT` covers the programs that run today |
| Users and permissions | Every program runs as user 0 and file modes are stored but not enforced (`sys::call` arms 102, 104, 107, 108). AXIOM has one person at one desktop; spec 20 matters more |
| Swap | 1024 MB is enough for the programs that run. `mem::alloc_user` already refuses politely |
| Screen size chosen from inside AXIOM | The loader picks the mode from the firmware and the kernel has no display driver (see spec 14, "Out of scope") |

## Keeping this file true

When an item is built, move its line from here to `docs/STATUS.md` under "What has run", with
the program that proved it, and set the spec's status line to `Built` with the commit.
