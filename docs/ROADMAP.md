# Roadmap

What AXIOM does not have yet, why each gap matters, and the order to close them. Written
2026-12-26 from the code as it was at commit `7710354`, and items 22 to 36 at `9b17f8e`. Those came
from looking for things that seem to work and don't. Items 37 to 62 were written at `cbe00a4`, for
the goal in `docs/MAIN_OS.md`: AXIOM as a main OS. Items 63 to 74 were written at `09e55e1`, from what
those left to "a later spec", took for granted, or promised without a way to check it. Items 75 to 82 were written at `02dfb36`, from
what was left out everywhere or listed as in no spec. Items 83 to 96 were written at `694f24f`, so that AXIOM can be
what people who play games choose. Every item
here is **not built**, except 01, 02, 03, 05, 06, 21 and 22, which are kept in the table because other
specs refer to them. `docs/STATUS.md` stays the record of what has run.

Each numbered item has a spec in `docs/specs/`. Read `docs/specs/README.md` before building
from one.

## How to read this

- **Foundations** are parts nothing else in AXIOM offers yet and several later items stand on.
- **The owner's list** is the six items `docs/STATUS.md` named, in the owner's order.
- **Completeness**, **new kinds of program** and **quality** are gaps found by reading the code.
- **Gates 1 to 3** are what a main OS needs, for techies, then everyone, then companies.
  `docs/MAIN_OS.md` has the checks that pass each gate.
- **Gate G** is what people who play games need. It stands beside the other three and doesn't move anything in them.
- **Deferred** items have a reason and no spec.

## What the code shows is missing

| Gap | Where it shows |
|---|---|
| No IPv6, and no network but QEMU's | `sock.rs` answers error 97 for family 10. `net/card.rs` knows one card. Spec 44 |
| A program cannot watch a folder for changes | `sys::call` declines 253, 254, 294 (inotify). Stage 4 of spec 02 |
| No pseudo-terminals | `fs::init` makes `null`, `zero`, `random`, `urandom`, `full`, `tty`, `console` and no `ptmx` |
| Of Linux programs made with Qt or GTK, three small ones run | `tests/axiom.rs` uses `kcalc`, `zenity` and `yad`. Large ones want more: OpenGL, RENDER, XKEYBOARD, D-Bus, sound |
| 32-bit programs are refused | `exec::identify` lines for ELF class 1 and PE machine `0x14C`. The descriptor table in `arch.rs` has no 32-bit code entry |
| C++ exceptions through the runtime DLLs fail | `__CxxFrameHandler3` and `__CxxFrameHandler4` at `winrun/crt.rs` lines 420 and 421 |
| No sound | No sound device code. `Beep` in `winrun/gui.rs` has nowhere to send a tone |
| A program's support files do not reach the disk | `image::add_libraries` copies shared libraries only. python3 starts and fails |
| A program can only be added before the disk is built | The message in `exec::identify` says so. No shared folder. `wget` can fetch one |
| No AVX | `arch::init` turns XSAVE off on purpose. `task::Task` saves 512 bytes per thread |
| One clipboard per program; no selection; no open and save boxes | `docs/STATUS.md`. `winrun/gui.rs` keeps the clipboard inside the program |
| The clock shows UTC; the keyboard is US only | `desktop.rs` line 557. `PLAIN` and `SHIFT` in `ps2.rs`. `ps2::Key::ch` is one byte |
| Four named Windows programs fail | `docs/STATUS.md`: WordPad, Task Manager, Wine's `find`, signtool |
| DOS has had no outside program, has no mouse and no sound | `docs/STATUS.md`. `int 33h` in `dosrun/main.rs` answers "no mouse" |
| Windows scripts, WebAssembly, `.rpm` packages and AppImages are refused | `exec::identify` |
| The security review is unfinished | `AGENTS.md`, "Kernel" |
| Notes has no undo; Files can't rename, copy or delete | `desktop.rs`. Spec 28, stages 2 to 4 |
| Programs can't be stopped and continued; limits are ignored | `sys::leave` skips signal 19. Arms 97 and 302 |
| AXIOM's shell has no loops, conditions, `name=value` or `$( )` | `split` and `builtin` in `shell.rs` |
| `fork` copies all memory; running out of memory is blamed on the program | `Space::fork`, `Space::fault`, `task::fault` |
| Started from a CD, the whole disc is read into memory | `files_for_later` in the loader: the kernel has no driver for CDs |
| Files can only open things; program windows can't be resized; the menu leaves programs out | `Desk::key`, `Desk::click`, `Desk::menu_items` |
| Windows programs get one text size | `CreateFontW` and `LINE` in `winrun/gui.rs` |
| Windows programs can't keep settings, share named objects or use components | `Reg...` in `winrun/kernel.rs` and `extra.rs`; `CreateMutexW`; no `CoCreateInstance` |
| FreeBSD programs are refused | `exec::identify` |
| There is nothing to build AXIOM's own apps with, and pictures can't be opened | `system/userland/src/lib.rs` has only raw window calls |
| Saved files can't be reached, copied or brought back from this computer | `src/main.rs` can only make a save disk and start with it |
| **It runs in a virtual computer only** | The only disk driver is `virtio.rs`; keys and mouse are PS/2 (`ps2.rs`); the crash log goes to a serial line and is kept over a restart, tried in QEMU only (`log!`) |
| One processor is used, however many there are | `arch::Global` is sound on one only |
| New and saved files are held in memory | `fs::Data`; the save disk is a log that is read whole at each start (`save/`) |
| Nothing knows about batteries, lids or heat | No code reads the ACPI tables; `main::power` turns off in ways QEMU offers |
| **Everybody is the administrator, and calls that change that say yes and do nothing** | Run inside AXIOM: `setuid(1000)` answers 0 and the user stays 0; a file with mode 000 opens; `chown` answers 0 and changes nothing |
| **A program that switches on a filter for its own calls is told yes and gets none** | Arm 157 (`prctl`) in `sys::call` answers 0 to everything. Browsers build their sandbox on it. Spec 46 |
| Any program can read every file, the screen's windows and other programs' sockets | No check exists anywhere. Spec 51 |
| Saved files aren't encrypted; the system isn't checked at start | `README.md`; the loader starts whatever `/axiom/kernel.elf` is |
| No installer, updates, backups, app store, search, help or notices | Nothing in `desktop.rs` or `system/userland/` |
| No service has a user or a limit of its own | Services start with AXIOM and at their times since stage 3 of 63, all as the administrator; `prlimit` works since stage 3 of 24, and nobody uses it for them yet. Spec 63, stage 4 |
| The kernel does little to limit its own mistakes | `arch::init` turns on SMEP, not SMAP or UMIP; the window at `PHYS` can write the kernel's own code; the address never changes (`link.ld`). Spec 64 |
| Nobody can see what connected where, or what changed | `net::state` has two counters for the whole computer. Spec 74 |
| A dead thread's lock is never given on; folders' times don't change | Arm 273 in `sys::call`; `fs.rs`. Spec 75, stages 2 to 4 |
| Nothing knows of proxies or of networks that want a sign-in | No word of either in `system/` or, before spec 76, in `docs/` |
| Pointer shapes, wallpaper and shortcuts are fixed | `SetCursor` in `winrun/gui.rs` does nothing; `wallpaper` in `desktop.rs`. Spec 72 |
| **No game that needs a graphics card runs, and no game has been tried** | No `/dev/dri`, no GLX or DRI3 in the X11 server (`tree.rs`, request 98). `docs/STATUS.md` names none. Specs 83 to 86 |
| Controllers don't exist, and the mouse stops at the edge of the screen | No `/dev/input`; `ps2::Event::Mouse` leads to event 2 only, a place. Spec 88 |
| A program in front gets no more of the processor than one in the back, and waits end up to 1 ms late | `task::run_all`; `arch::idle`. Spec 90 |
| Nothing says when a picture was shown; each is copied twice | `win_paint` and `Desk::paint` in `desktop.rs`. Spec 87 |
| Steam's closed room can't be made | No arms for 155, 165, 166 and 272 in `sys::call`. Spec 89 |
| No help for people who can't see the screen, use a mouse or read English | Nothing draws or speaks for them; every text is in English in the code |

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
20 security review   (alone)        01 devices, 02 waiting, 03 sockets, 05 files, 06 networking, 21 testing, 22 tracing, 23 file calls   (built)

32 Windows sharing ◄── 03, 23
24 job control ──► 25 shell scripts, stage 4
26 shared pages ◄── 03 (stage 3)        27 disk on demand ◄── 01
30 text ──► 14 settings, stage 3
31 Windows registry ──► 33 Windows components ◄── 13
28 Files and Notes   29 windows and drawing   34 FreeBSD   35 app kit   36 saved files   (each alone)
```

For the three gates. "Needs first" in the tables is exact; this shows the main lines.

```
Gate 1   37 real PC ──┬─► 38 USB ──► 45 sound, camera, Bluetooth ◄── 10
                      ├─► 39 real disks ──► 40 file system ◄── 27, 49
                      ├─► 41 more processors      42 screens      43 battery and sleep
                      └─► 44 networks ◄── 06, 38, 49
         06, 07, 10, 19, 26, 27, 30 ──► 46 browser and office ──► 47 developers ◄── 04, 24, 40
         37, 40, 41 ──► 48 staying up                              49 cryptography   (alone)
         63 services, stage 4   (24, 43, 44, 50, 51; the rest is built, before 44, 48, 49's keeper, 53, 54, 56, 61)
         65 more PCs, stage 1   (alone)     14, 29 ──► 72 making it yours
         75 calls that say yes  (alone)

Gate 2   40, 49 ──► 50 accounts ──► 51 permissions ──► 56 app store ◄── 19, 49
         39, 49, 50 ──► 52 encryption          39, 40, 49 ──► 53 updates ──► 55 installing
         40, 49 ──► 54 backup                  35 ──► 57 finding, 58 accessibility, 59 languages
         38, 51 ──► 60 printers, sticks, phones
         41, stage 2 ──► 64 kernel limits, stage 3        38, 46, 49, 50 ──► 67 passkeys
         35, 46, 56 ──► 66 everyday apps                  50, 51, 57 ──► 69 help from afar, 70 families
         40, 44, 63 ──► 71 two computers                  40, 47, 51 ──► 73 try and undo, 74 what happened
         73, 74 ──► 79 assistants                         52, 53, 54, 57, 74 ──► 78 is it all right?
         35, 56 ──► 80 making apps                        52, 67 ──► 77 fingerprints and cards

Gate 3   50, 51, 53, 56 ──► 61 many computers       53, 56 ──► 62 releases
         gate 1, 47 ──► 68 whole systems             44, 63 ──► 76 company networks
         61 ──► 81 shared computers                  82 without its makers, stage 1   (alone)

Gate G   83 games without a card, stage 1   88 controllers   90 speed   94 which games work   (each alone)
         11 ──► 84 3D for programs ──┬─► 85 Intel ──► 86 AMD ◄── a card to try it on
                37, 42 ──────────────┘
         29, 88 ──► 87 frames on time ──► 92 numbers, clips, streams ◄── 66
         04, 07, 10, 11, 12, 26, 46 ──► 89 Steam and Proton ◄── 08, 84, 88, 90 (stage 3)
         35, 88, 90 ──► 91 the game page     40, 46, 83, 88, 90 ──► 93 saves and mods     44, 46, 88 ──► 95 playing from elsewhere
         38, 43, 65, 88, 91 ──► 96 handheld PCs ◄── 86, 87 (stage 3)
```

| # | Spec | Needs first | Size | Why now |
|---|---|---|---|---|
| 01 | [Devices](specs/01-devices.md) | none | medium | **Built 2026-12-26** |
| 02 | [Waiting for many things](specs/02-waiting.md) | none | small | **Built 2026-12-26**, except stage 4 |
| 03 | [Local sockets and shared memory](specs/03-local-sockets.md) | 02 | medium | **Built 2026-12-26** |
| 04 | [Pseudo-terminals](specs/04-pseudo-terminals.md) | none | small | **Built 2026-12-28** |
| 05 | [Files that survive power-off](specs/05-persistent-files.md) | 01 | medium | **Built 2026-12-26**, except stage 4 |
| 06 | [Networking](specs/06-networking.md) | 01, 02, 03 | large | **Built 2026-12-26** |
| 07 | [Linux programs with windows](specs/07-linux-windows.md) | 02, 03 | large | Owner's item 3. Stages 1, 2 and 4 built 2026-12-26. Stage 3 waits for 13 |
| 08 | [32-bit programs](specs/08-32-bit.md) | none | very large | Owner's item 4 |
| 09 | [Visual C++ runtime DLLs](specs/09-vc-runtime.md) | none | medium | Owner's item 5 |
| 10 | [Sound](specs/10-sound.md) | 01 | medium | Owner's item 6 |
| 11 | [Support files and a shared folder](specs/11-support-files.md) | none; 01 for the folder | small, then medium | python3; adding a program without rebuilding |
| 12 | [AVX](specs/12-avx.md) | none | small | Programs built for newer processors stop with "used an instruction this computer doesn't have" |
| 13 | [Clipboard, selection, file boxes](specs/13-clipboard.md) | none | medium | Copying between two programs is basic desktop use |
| 14 | [Settings, time zone, keyboard](specs/14-settings.md) | none; 05 to remember; 30 for stage 3 | medium | The clock is wrong for most people; non-US keyboards type the wrong letters |
| 15 | [The Windows programs that failed](specs/15-windows-failures.md) | none; 09 for signtool | medium | Each is a named, repeatable failure |
| 16 | [DOS completeness](specs/16-dos.md) | none; 10 for sound | medium, then large | No outside DOS program has been tried |
| 17 | [Windows scripts](specs/17-windows-scripts.md) | none | small | Many Windows programs start from a `.bat` |
| 18 | [WebAssembly](specs/18-webassembly.md) | none | medium | A whole kind of program for one self-contained translator |
| 19 | [Packages and AppImages](specs/19-packages.md) | none; 05 to keep them | medium | Stages 1, 2 and 5 (`.deb`) built 2026-12-27. Next: `.rpm`, stage 3 |
| 20 | [Finish the security review](specs/20-security-review.md) | none | medium | AXIOM is "safe for trusted programs only" until this is done |
| 21 | [Testing and diagnosis](specs/21-testing.md) | none | small | **Built 2026-12-26** |
| 22 | [Call tracing, and a log that is kept](specs/22-tracing.md) | none | small | **Built 2026-12-26** |
| 23 | [File calls that tell the truth](specs/23-file-truth.md) | none | medium | **Built 2026-12-26** |
| 24 | [Job control and process accounting](specs/24-job-control.md) | none | medium | Stages 1 to 3 built 2026-12-28: stopping, Control+Z, limits. No POSIX timers |
| 25 | [A shell that can run scripts](specs/25-shell-scripts.md) | none | medium | Without BusyBox no `#!/bin/sh` script with a loop runs |
| 26 | [Memory shared until written](specs/26-shared-pages.md) | 03, stage 3 | medium | Every program started from a big one copies all its memory first |
| 27 | [Start-up disk read on demand](specs/27-disk-on-demand.md) | 01; agree with 26 | medium | **Built 2026-12-27** |
| 28 | [Files and Notes that are safe to use](specs/28-files-and-notes.md) | none; 13 for "Save as" | medium | Stage 1 built: Notes loses nothing. Next: undo, then renaming, copying and a bin in Files |
| 29 | [Window handling and drawing cost](specs/29-windows-and-drawing.md) | none; 28, stage 1 | medium | Programs beyond the tenth can't be found in the menu |
| 30 | [Text at any size, in more alphabets](specs/30-text.md) | none | large | Stages 1 and 2 built 2026-12-27: names from most of Europe can be read |
| 31 | [Windows registry](specs/31-windows-registry.md) | none; 05 keeps it | medium | Many Windows programs read it before anything else |
| 32 | [Windows objects shared between programs](specs/32-windows-sharing.md) | 03, 23 | medium | "Only one copy may run" doesn't hold; Windows file locks aren't real |
| 33 | [Windows components and shell calls](specs/33-windows-components.md) | 31; 13 for stage 4 | large | The modern file box, and opening a document from a program |
| 34 | [FreeBSD programs](specs/34-freebsd.md) | none; 22 helps; 11 for programs that need more files | large | The nearest system AXIOM still refuses |
| 35 | [A kit for AXIOM's own apps, and a picture viewer](specs/35-app-kit.md) | none; 30 and 29 improve it | medium | Every app lives in the kernel for want of it |
| 36 | [Care of saved files, and giving AXIOM to someone](specs/36-saved-files-and-sharing.md) | 05 | small | No copy exists of the owner's files |

### Gate 1: a techie can use it every day

It also needs 04, 07, 10, 19, 23 to 28 and 30 from the table above.

| # | Spec | Needs first | Size | Why now |
|---|---|---|---|---|
| 37 | [Starting on a real PC](specs/37-real-pc.md) | none | large | Stages 1 to 3 built 2026-12-27: a stick, off and restart, checks at start, messages kept over a crash, a safe start |
| 38 | [USB, and the laptop's own keyboard and touchpad](specs/38-usb.md) | 37 | large | No keyboard or mouse on most PCs without it |
| 39 | [Real disks and partitions](specs/39-real-disks.md) | 37 | medium | AXIOM can't be kept on a PC |
| 40 | [A file system for big disks](specs/40-file-system.md) | 27, 39; 49, stage 1 | very large | Files must fit in memory today |
| 41 | [More than one processor](specs/41-processors.md) | 37 | very large | A PC with 8 processors runs as if it had one |
| 42 | [Screens and graphics](specs/42-screens.md) | 37 | very large | One size, chosen by the firmware; no second screen |
| 43 | [Battery, sleep and heat](specs/43-power.md) | 37 | large | A laptop would run hot and flat |
| 44 | [Networks on real PCs](specs/44-real-networks.md) | 06, 38; 49 for stage 7; 63 | very large | Spec 06 reaches only QEMU's network |
| 45 | [Real sound, camera and Bluetooth](specs/45-sound-camera-bluetooth.md) | 10, 38; 43 for some microphones | large | No video calls |
| 46 | [Brave, the ArtCraft launcher and LibreOffice](specs/46-browser-and-office.md) | 06, 07, 10, 19, 26, 27, 30; 40 on a real PC | very large | Without a browser nobody switches |
| 47 | [AXIOM for developers](specs/47-developers.md) | 04, 06, 24, 40; 46 and 49 for stage 2 on | large | Techies are the first users |
| 48 | [Speed and staying up](specs/48-staying-up.md) | none for stages 1 and 2; 37, 40, 41; 63 | medium | Nothing has run for longer than a test |
| 49 | [Cryptography, keys and certificates](specs/49-cryptography.md) | none; 63 for the keeper | medium | Stages 1, 2 and 4 built 2026-12-28: random numbers, sums, sealing, signatures, passwords, certificates and `fetch`. The keeper of secrets (5) comes after 50: before there are accounts it would protect nothing |
| 63 | [Services and timed jobs](specs/63-services.md) | 24, 43, 44, 50, 51 for stage 4 | medium | Stage 1 built 2026-12-27, stages 2 and 3 on 2026-12-28: programs run by themselves, and at a time. Limits and users of their own are stage 4 |
| 65 | [More PCs, and other virtual computers](specs/65-more-computers.md) | none for stage 1; 38, 39, 44 for stage 2; 37 to 45 for stage 4; 41 for stage 5 | large, in pieces | One laptop isn't "anyone"; most people try a new system in a virtual computer first. Stages 4 and 5 are for gate 2 |
| 72 | [Making it yours](specs/72-making-it-yours.md) | 14, 29; 35, 50, 56 for later stages | medium | Techies set up a computer from a file; an arrow stays an arrow over text |
| 75 | [Calls that still say yes, and file times](specs/75-calls-that-say-yes.md) | none; 40 to keep creation times | medium | Stage 1 (names) is built. SQLite with a write-ahead log fails in `/home` |

### Gate 2: everyone can use it, and trust it

It also needs 14, 20 and 35.

| # | Spec | Needs first | Size | Why now |
|---|---|---|---|---|
| 50 | [Accounts, sign-in and screen lock](specs/50-accounts.md) | 40, 49 | large | Everybody is the administrator |
| 51 | [Apps that ask before they reach](specs/51-permissions.md) | 46, 50 | very large | Any program can read every file |
| 52 | [Encrypted disk and a checked start](specs/52-encryption.md) | 39, 40, 49, 50 | large | A lost laptop gives everything away |
| 53 | [Updates that can be undone](specs/53-updates.md) | 39, 40, 44, 49; 63 | medium | There is no way to fix a flaw on somebody's computer |
| 54 | [Backup, restore and reset](specs/54-backup.md) | 40, 49; 38, 44, 63 | medium | One broken disk loses everything |
| 55 | [Installing, first start and moving in](specs/55-installing.md) | 35, 50, 52, 53; 46, stage 8 | large | Needs a techie today |
| 56 | [App store](specs/56-app-store.md) | 19, 44, 49, 51; 46, 63 | large | Nothing finds, checks or updates apps |
| 57 | [Finding, help, notices and undo](specs/57-finding-and-help.md) | 14, 28, 35 | medium | A beginner has nobody to ask |
| 58 | [Accessibility](specs/58-accessibility.md) | 10, 30, 35, 42 | large | Many people can't use it at all |
| 59 | [Languages](specs/59-languages.md) | 14, 30, 35 | large | English only |
| 60 | [Printers, scanners, USB sticks and phones](specs/60-printers-and-phones.md) | 38, 44, 51 | large | None work |
| 64 | [A kernel that limits its own mistakes](specs/64-kernel-hardening.md) | none for stages 1 and 2; 41 for stage 3; 20 before stage 4 | medium | The kernel's code can be written through a second address |
| 66 | [Everyday apps](specs/66-everyday-apps.md) | 35 for stage 1; 19 for stage 2; 07, 46, 56 for stage 3 on; 45 | large | Mail, films, photos, archives, a picture of the screen: none |
| 67 | [Passkeys, security keys and passwords](specs/67-passkeys-and-passwords.md) | 38, 46 for stage 1; 49, 50, 51, 52 for later stages | large | Many people can't sign in to their bank or work without one |
| 69 | [Reaching a computer from elsewhere, and getting help](specs/69-remote-help.md) | 44, 49, 50, 63 for stage 1; 51, 57 for stages 2 to 4, 61 for stage 5 | large | A beginner's help is usually somewhere else |
| 70 | [Families](specs/70-families.md) | 50, 51, 52, 56, 57; 43 | medium | A home has children |
| 71 | [The same files on two computers](specs/71-two-computers.md) | 40, 44, 63; 02, stage 4; 51 | medium | People have a laptop and a PC |
| 73 | [Try a program and take it all back](specs/73-try-and-undo.md) | 40, 47, 50, 51; 44, 57, 63, 74; 31 | large | "Is this program all right?" has no answer anywhere |
| 74 | [What this computer did](specs/74-what-happened.md) | none for stage 1; 44, 51, 14, 63, 40, 53, 56 for later stages | medium | Promise 1 can't be checked; "what changed since yesterday?" |
| 77 | [Fingerprints and smart cards](specs/77-fingerprints-and-cards.md) | 38, 49, 50, 51, 52, 63, 67; 43 for stages 3 and 4; 46 for the closed room; 61 for stage 5 | large | A long password thirty times a day ends in a short one |
| 78 | [Is this computer all right?](specs/78-is-it-all-right.md) | 52, 53, 54, 57, 74; 39, 40, 44, 49, 50, 51, 56, 63, 69 | medium | Six specs can each say what is wrong; nobody answers the question. Nothing helps someone who was tricked |
| 79 | [An assistant that works for you, within limits](specs/79-assistants.md) | 51, 73, 74; 40, 57, 58, 61, 76 | large | One started in a terminal gets every file and key. Few systems can say what one may touch and take it back |
| 80 | [Making apps for AXIOM](specs/80-making-apps.md) | 35, 56; 51, 57, 58, 62 | medium | Nobody outside can begin |

### Gate 3: a company can depend on it

| # | Spec | Needs first | Size | Why now |
|---|---|---|---|---|
| 61 | [Managing many computers](specs/61-managing-many.md) | 50, 51, 52, 53, 56; 63, 69 | very large | A company can't set up 500 computers by hand |
| 62 | [Releases a company can rely on](specs/62-releases.md) | none for stages 1 to 3; 53, 56; 20, 64 for stage 6 | medium | No promise exists about support, flaws or what is inside |
| 68 | [Another whole system in a window](specs/68-whole-systems.md) | 37, 40, 41, 42, 47; 51 | very large | The way out for the one program AXIOM can't run |
| 76 | [Company and school networks](specs/76-company-networks.md) | 44, 49, 51, 63; 46, 74 for stage 2; 52 for stage 3; 61 for stage 5 | large | A company's computer couldn't join the network it is meant to be managed from |
| 81 | [Computers many people use](specs/81-shared-computers.md) | 47, 49, 50, 51, 52, 53, 60, 61, 63; 58, 59 for stage 4; 69, 74 for stage 5; 76 | medium | Classrooms, libraries, front desks |
| 82 | [AXIOM without its makers](specs/82-without-its-makers.md) | none for stage 1; 49 for stages 2 and 3; 37, 52, 53, 55, 57 for stage 4; 62 for stage 5 | medium | The first thing a company asks: and if you stop? Stage 1 is two papers |

### Gate G: people who play

Beside the other gates, by the owner's decision of 2026-12-26: nothing above waits for it.

| # | Spec | Needs first | Size | Why now |
|---|---|---|---|---|
| 83 | [Games that need no graphics card](specs/83-games-without-a-card.md) | none for stages 1 and 2; 10 for stage 3; 16, 88 for stage 4; 07; 11, 46, 56 for stage 5 | medium | **The first thing a player can try,** long before a real card works |
| 84 | [3D for programs](specs/84-3d-for-programs.md) | 11; 42 for stage 2 on; 52 before a real card | very large | Everything with 3D stands on it. Stage 1 needs no card |
| 85 | [3D on Intel graphics](specs/85-intel-3d.md) | 37, 42, 84; 52; 43, 90 for stage 6 | very large | The one card family there is a PC to try on |
| 86 | [3D on AMD graphics](specs/86-amd-3d.md) | 85; 52 for stage 2 on; 42, 87 for stage 4; 43, 90 for stage 5 | very large | What most PCs for games and handhelds have. Needs a card to be bought |
| 87 | [Frames on time](specs/87-frames.md) | 29, 88; 42, 84 for stage 3 on; 85 for stages 5 and 6 | large | 31 ms from program to desktop today; 16.7 is the most there may be |
| 88 | [Controllers and the mouse in games](specs/88-controllers.md) | none for stages 1 to 3; 38 for stage 4; 45 for stage 5; 51 | medium | No controller, and no game where the mouse turns the head |
| 89 | [Steam and Proton](specs/89-steam-and-proton.md) | 04, 07, 10, 11, 12, 26, 46; 02, 08, 40, 45, 51, 56, 84, 88, 90 for stage 3 on | very large | That is where people's games are |
| 90 | [Speed while playing](specs/90-speed-while-playing.md) | none for stages 1 and 3; 88 for stage 2; 41 for stage 4 | medium | A backup takes four fifths of the processor from a game |
| 91 | [The game page, and playing from the sofa](specs/91-game-home.md) | 35, 88, 90; 56, 83, 89, 93, 94 for stage 2 on; 50, 58 for stage 3; 43 for stage 4 | large | Games lie between a calculator and a terminal |
| 92 | [Numbers, clips, streams and talking](specs/92-overlay-clips-and-streams.md) | 66, 87; 43; 45, 46, 51, 84 for stage 2 on; 85 for stage 5 | large | People show each other what they play |
| 93 | [Saves, mods and big game libraries](specs/93-saves-shaders-and-mods.md) | 40, 46, 83, 88, 90; 19, 47, 89 for stage 3; 54, 56, 91 for stages 4 and 5 | medium | No other system looks after saves |
| 94 | [Which games work, and anti-cheat](specs/94-which-games-work.md) | none for stages 1 and 2; 89 for stage 3; 55, 56, 91 for stage 4 | medium | "Will my games work?" is the first question, and the answer usually comes too late |
| 95 | [Playing from another computer](specs/95-playing-from-elsewhere.md) | 44, 46, 51, 56, 88; 45 for stage 2; 87 for stage 3; 85 for stage 4 | medium | The way out for games that can't work here |
| 96 | [Handheld PCs for games](specs/96-handheld-pcs.md) | 38, 43, 65, 88, 91; 44, 45 for stage 2; 86, 87, 92, 94 for stage 3; 53, 55 for stage 5 | large | Where people already play on something that isn't Windows |

In order of worth: 90 and 88 first, being small, needed by all, and useful outside games; then 83 and stage 1 of 94, which can be shown to people;
then stage 1 of 84. 85 is the large one, and waits for 37 and 42 as everything on a real PC does.

Suggested order, if one agent works alone: the limits in stage 4 of 63, which can go first now that the kernel has them: `memory` and `files` in a service's file are read and not held to. Then stage 4 of 24, timers and who sent a signal. The keeper of secrets, stage 5 of 49, comes after 50: without accounts every program could ask it for everything (decided 2026-12-28). 04, stages 1 to 3 of 24, stages 1, 2 and 4 of 49, stages 1 to 3 of 63, 23, 27, stages 1 to 3
of 37, stage 1 of 28, all of 07 but the clipboard, stages 1 and 2 of 30, and `.deb` packages (19) are built. Spec 26 changes the same functions in `mem.rs` as stage 3 of 03 did; read both before building it. 37 needs a real PC to finish; 49 and most of 46 don't, so they can go on beside it.

## What can be started now

Every stage here has what it needs. `tests/docs.rs` keeps the list true: when a spec is built, or its
needs are, `cargo test --test docs` says which row to add or take out.

**Building side by side.** Take a row, and work in a tree of your own (`git worktree add`). The third
column names the files that many stages change; it is read from the whole spec, so one stage may need
fewer. Two rows that share none can go on together. Two that share one:

- `sys.rs`: usually fine. Add your arms to `call` beside those of their kind, and bring in `dev` often.
- `desktop.rs`, `task.rs`, `fs.rs`: agree first which functions each of you changes.
- `mem.rs`, `arch.rs`: one at a time. A mistake there shows up in somebody else's test.
- `docs/STATUS.md`, `tests/axiom.rs` (`attack`) and the tables on this page are shared by all. Change
  them in the last commit of a stage.

| # | Start with | Shared files | Note |
|---|---|---|---|
| 02 | Stage 4, watching folders | `fs.rs`, `sys.rs`, `task.rs` | 47 and 71 need it |
| 05 | Stage 4, reading files when opened | `desktop.rs`, `fs.rs`, `sys.rs` | Read 40 first: it replaces the save disk on real PCs |
| 07 | Stage 3, the clipboard, together with 13 | `desktop.rs`, `fs.rs`, `sys.rs`, `task.rs` | The rest is built. Take 13 first |
| 08 | Stage 1 | `arch.rs`, `mem.rs`, `sys.rs`, `task.rs` | Very large |
| 09 | Stages 1 to 4 | none |  |
| 10 | Stages 1 to 4 | `fs.rs`, `gui.rs`, `sys.rs` |  |
| 11 | Part A, then B | `fs.rs` |  |
| 12 | Both stages | `arch.rs`, `sys.rs`, `task.rs` |  |
| 13 | Stages 1 to 4 | `desktop.rs`, `gui.rs`, `sys.rs` |  |
| 14 | Stages 1 and 2 | `desktop.rs`, `fs.rs`, `mem.rs`, `sys.rs` | Stage 3 can follow: its letters are there |
| 15 | WordPad, Task Manager, `find` | `gui.rs` | signtool waits for 09 |
| 16 | Stages 1 to 3 | none | Sound waits for 10 |
| 17 | All stages | `desktop.rs` | Little contact with others |
| 18 | All stages | `desktop.rs` | Little contact with others |
| 19 | Stages 3 and 4 | `desktop.rs`, `sys.rs`, `task.rs` | Little contact with others. The kernel's part is done but for `identify` |
| 20 | Stages 1 to 5 | `desktop.rs`, `fs.rs`, `mem.rs`, `sys.rs`, `task.rs` | Row by row; tell the others which arm you are in |
| 24 | Stage 4 | `desktop.rs`, `fs.rs`, `sock.rs`, `sys.rs`, `task.rs` | Stages 1 to 3 are built. What is left touches `sys.rs` and `task.rs` |
| 25 | Stages 1 to 4 | none |  |
| 26 | Stages 1 to 3 | `arch.rs`, `fs.rs`, `mem.rs`, `sys.rs`, `task.rs` | Not together with 20, stage 4. A mapped piece of `lazy.rs` must not be given back |
| 28 | Stages 2 to 4 | `desktop.rs`, `fs.rs` | Stage 1 is built |
| 29 | All stages | `desktop.rs`, `gui.rs`, `sys.rs` |  |
| 30 | Stages 3 and 4 | `gui.rs` | Sizes for Windows programs, then font files |
| 31 | Stages 1 to 4 | none | Stage 1 touches the host only |
| 32 | All stages | none | Only `winrun`. The locks it needs are in 23 |
| 34 | Stages 1 to 4 | `desktop.rs`, `sys.rs`, `task.rs` | Large |
| 35 | Stages 1 to 4 | `desktop.rs` | 57, 58 and most pages wait for it |
| 36 | Stages 1 to 4 | none | Host only |
| 37 | Stage 5 in QEMU | `arch.rs`, `desktop.rs` | Stage 4 needs the owner and the reference PC |
| 48 | Stages 1 and 2 | `desktop.rs`, `mem.rs` | Measures only |
| 49 | Stage 3 with its first user, 40 or 52; 5 after 50 | `arch.rs`, `fs.rs`, `sys.rs`, `task.rs` | 40, 50, 52 to 54 wait for it |
| 62 | Stages 1 to 3 | none | Papers and the same bytes twice |
| 64 | Stages 1 and 2 | `arch.rs`, `mem.rs` | Small, and useful at once |
| 65 | Stage 1 | `arch.rs`, `task.rs` | Needs a person with VirtualBox, VMware or Hyper-V |
| 74 | Stage 1, the Monitor's numbers | `desktop.rs`, `fs.rs`, `sock.rs`, `sys.rs`, `task.rs` |  |
| 75 | Stages 2 to 6 | `fs.rs`, `mem.rs`, `sock.rs`, `sys.rs`, `task.rs` | Stage 1 is built. Stages 2 to 5 leave `mem.rs` alone. Stage 6 not together with 26 |
| 82 | Stage 1, two papers | none | The owner reads them before they are public |
| 83 | Stages 1 and 2 | none | Needs the programs from a Linux PC. Sound waits for 10 |
| 88 | Stages 1 to 3 | `desktop.rs`, `fs.rs`, `gui.rs`, `sock.rs`, `sys.rs`, `task.rs` | Stage 1 builds `Proc::family`, `front_family()` and the arm for `PLAY`, which 90's stage 2 needs |
| 90 | Stages 1 and 3; 2 after 88's stage 1 | `arch.rs`, `desktop.rs`, `fs.rs`, `sys.rs`, `task.rs` | Stage 1 helps every program. Not together with 64, stage 1 |
| 94 | Stages 1 and 2 | none | Host only. Meets nobody |

**Of 75 to 82,** none goes before the path to gate 1: 37, 49, 30, 19. The one exception, stage 1 of
75, is built. In order of weight: the rest of 75, stage 1 of 82
and 76 are ground others stand on; 79 and 78 are what sets AXIOM apart, and rest on 73 and 74; 80, 77 and 81
widen who can use it.

With several agents, a first round that meets rarely: 32, 49, 30, 18, 62 (stage 1)
and 36. Then 07, 64 (stage 1), 19, 28 and 35.

## Decisions that shape several specs

Made here so the specs agree. Each can be changed; change it here and in the specs that cite it.

1. **The kernel has no outside crates and keeps none, with one exception: cryptography.**
   `system/kernel/Cargo.toml` names one, `system/crypto`, which holds them. The network stack, the disk format and the
   drivers are AXIOM's own. Cryptography is not written here, because mistakes in it don't show. Only
   the libraries on spec 49's list may be used, each pinned to an exact version. The owner decided
   this on 2026-12-26. Decision 14 adds a second exception, for graphics cards.
2. **Devices are polled, not interrupt-driven, at first.** The kernel runs with interrupts off
   except in `arch::idle`, and the tick already polls the keyboard a thousand times a second.
   Polling devices the same way needs no change to that rule. Spec 01 keeps device interrupts
   as a later stage. On a battery, polling a thousand times a second is too costly: spec 43 lets a
   device's interrupt **wake** the processor from `arch::idle` and do nothing else. The work is still
   done by the same poll, so the rule stands.
3. **The start-up disk stays read-only.** Saved files go to a second disk in AXIOM's own
   format. A failed write can then never stop AXIOM from starting. On an installed computer the same
   idea holds with one disk: two copies of the system, of which the running one is never written, and
   a separate part for files (specs 39, 40 and 53).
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
   | `0xA012` | `SCREENS` | 42 |
   | `0xA013` | `POWER` | 43 |
   | `0xA014` | `ACCOUNT` | 50 |
   | `0xA015` | `ALLOW` | 51 |
   | `0xA016` | `SNAPSHOT` | 40 |
   | `0xA017` | `SYSTEM_COPY` | 53 |
   | `0xA018` | `NOTICE` | 57 |
   | `0xA019` | `DESCRIBE` | 58 |
   | `0xA01A` | `COMPOSE` | 59 |
   | `0xA01B` | `DEVICES` | 38 |
   | `0xA01C` | `DISKS` | 39 |
   | `0xA01D` | `FIREWALL` | 44 |
   | `0xA01E` | `AUDIT` | 61 |
   | `0xA01F` | `REMOTE` | 69 |
   | `0xA020` | `POINTER` | 72 |
   | `0xA021` | `TRY` | 73 |
   | `0xA022` | `FLOWS` | 74 |
   | `0xA023` | `FRAMES` | 87 |
   | `0xA024` | `PLAY` | 90 |

   Take the next free number after `0xA024` for anything new and add it to this table.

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
   | 10 | The window's scale changed (it moved to a sharper screen) | 42 |
   | 11 | Text from an input method | 59 |
   | 12 | An assistant asks to press or change a control | 58 |
   | 13 | How far the mouse moved while a window holds the pointer, or that it was let go | 88 |

   And so are the bits of a page entry the processor leaves to the kernel: 9 "there is a page here"
   (built), 10 "never free this page here"
   (built), 11 "copy before writing" (26).
7. **Third-party programs used by tests are never committed.** A test looks for them on this
   computer, prints `SKIPPED: <name>` when one is missing, and the spec says where to get it.
8. **What the loader tells the kernel** grows only at the end of `BootInfo`, in this order:

   | Field | Holds | Spec |
   |---|---|---|
   | `list`, `list_len` | The start-up disk's list of files | 27 |
   | `acpi` | Address of the ACPI root table (RSDP), 0 if none | 37 |
   | `kept`, `kept_len` | Memory for messages that outlive a restart | 37 |
   | `flags` | Bit 0: safe start. Bit 1: started from a removable disk. Bit 2: the start was checked | 37, 52 |
   | `part` | The 16-byte number of the partition AXIOM started from, zeros for a CD | 39 |
   | `copy` | Which copy of the system this is: 0 none, 1 A, 2 B | 53 |
   | `moved`, `windows` | How far the kernel moved, and where `PHYS` and the other windows begin | 64 |

9. **Partitions** use the GPT layout. AXIOM's own kinds, made at random for this purpose:

   | Kind | Number |
   |---|---|
   | AXIOM system (copy A and copy B) | `397fece8-6e39-4535-aa48-45fa1fa3a6d6` |
   | AXIOM files | `df584374-097d-49c2-b799-cb68f3cea23f` |
   | AXIOM recovery | `924cc067-6f48-46d3-a673-1bec6efbb2c2` |

10. **Permissions have one list of names**, used by specs 45, 46, 51, 56, 57, 60, 61, 67 to 81, 88, 89, 92 and 95: `files`,
    `network`, `local-network`, `camera`, `microphone`, `screen`, `input`, `bluetooth`, `usb`,
    `printer`, `card`, `location`, `notices`, `background`, `start-up`, `assist`, `admin`, `machines`. Spec 51
    says what each allows (`machines`: 68). A new one is added here first.
11. **Other people's apps are apps, not parts of AXIOM.** Brave, the ArtCraft launcher and LibreOffice
    run unchanged as Linux programs. Their recipes live in `apps/` (spec 46); their source and built
    files are never committed, and never go in `builds/`, which grows for good. An image that holds
    them is made on request.
12. **One real PC first**: the one named in spec 37. Every hardware spec has two sets of checks: a test
    in QEMU that runs with `cargo test`, and a list to go through by hand on that PC. Neither stands in
    for the other.
13. **Windows games run through Steam and Proton, unchanged.** They are other people's Linux programs (decision 11), and so is Mesa,
    which draws. AXIOM offers what they ask Linux for: `/dev/dri`, `/dev/input`, `/dev/ntsync`, mount rooms. `winrun` gets no DirectX; it
    stays for small Windows programs, which run with it alone. Writing our own was turned down: Wine, DXVK and
    VKD3D-Proton are many years of work by many people, and doing the same again would never catch up.
14. **Graphics cards are the second exception to decision 1.** The owner decided this on 2026-12-26. For 3D and screens only, under
    `system/kernel/src/drm/` and `system/kernel/src/screen/`: lists of registers and driver code may be taken over when their licence is MIT, BSD or Apache 2.0. Each
    piece keeps its licence text and has a row in `system/kernel/src/drm/ORIGIN.md` with address and version. **Never code that is under the GPL
    only,** and a file whose licence isn't clear isn't opened. A card's firmware may be used unchanged when its licence allows
    passing it on; otherwise the person fetches it. `docs/specs/README.md` has the same exception.
15. **A card may reach more than its driver's own pages, under these rules.** For every other device the rule in `AGENTS.md` stands.
    - A buffer's pages belong to the driver and are mapped into the program. The card never gets pages that a program had first.
    - Each program has page tables of its own in the card, so it reaches its own buffers only. On QEMU's card, which has none, a context of its own does that (84).
    - A page goes back only when no program has it, the last work that names it is done, and the card has said it forgot the
      address (84, `free_now`). If a card can't say so any more, the pages are lost until the next start, on purpose.
    - Nothing is believed that is read from memory a program or the card can write. One exception: the number of the last finished work, in a page no
      program can reach, and only when it goes forward and not past the last one given out.
    - A card that hangs is reset, with the programs beside it going on. It never stops AXIOM. On QEMU's card a reset ends all 3D work, and the
      desktop goes on.
16. **AXIOM doesn't get round protection against cheating, and doesn't pretend to be another system for it.** Where a maker allows Proton, its Linux part runs
    like any program. Where it doesn't, AXIOM says so by name and date (94), before somebody switches if it can. No one's kernel part is
    ever loaded.
17. **`/dev/input` has controllers only.** Keyboards and mice aren't there: a file with every key would be a way to read passwords. Only the family of
    programs in front reads a controller, and making up a keyboard or mouse takes 51's `input` (88).

## Deferred, with reasons

| Item | Why not now |
|---|---|
| ARM programs (`exec::identify` names them) | They need a model of a whole other processor, as `dosrun/cpu.rs` is for the 8086 but far larger, and they would run many times slower. Most of them also exist for this processor |
| macOS and Android programs | The owner has excluded them for now |
| .NET, Java | Each needs a whole runtime, far larger than a translator. Revisit after 06 and 08, when an existing runtime built for Linux could simply be run |
| 16-bit Windows | Needs 16-bit protected mode inside a 64-bit kernel and a second Windows interface. Low use |
| DirectX of our own | Proton brings it as an ordinary program (decision 13) |
| NVIDIA's cards | Newer ones need about 60 MB of closed firmware that runs a system of its own (**not confirmed**), and the part in Mesa that would use an open driver (`nvk`) is young. After 86. Until then the firmware's screen, 84's drawing by the processor, and 95 |
| Phones, tablets and ARM laptops | One PC family first (decision 12) |
| Dictation and voice commands | They need speech recognition, which is a large model made by others and hours of tuning for each language. When 45 and 66 have run, an existing Linux program can be tried by recipe. It must work without sending the voice anywhere |
| Games protected by a driver for Windows' kernel | Their makers' choice, not ours (decision 16). 94 says so, 95 is the way round, and 68 isn't one: such games refuse whole systems in a window too |
| Virtual reality | Headsets need a screen of their own with exact beats, and few people have one. After 87 on a real card |
| Lighting on keyboards, cards and fans | Every maker does it differently, mostly unpublished. An outside program can, through `usb` (51) |
| A shop for games, friends, points | People have those where they bought their games. It would also mean knowing who plays what (promise 1) |
| "Game boosters" | Closing programs and changing settings without a measured gain. 90 gives the gain and 87 the measure |
| Making up pictures between a game's own | Games and drivers bring that themselves. Done by the system it adds delay and hides a low number |
| AXIOM as the computer that others play from | After 86 and 92, with the program Sunshine (95) |
| A cloud of AXIOM's own, for files, settings or reaching computers | It would hold people's lives, cost money each month and need someone awake at night. 54, 69 and 71 work without one |
| Turning off with everything kept (hibernation) | Memory with its keys would lie on the disk, and each driver would have to start again in the state it was in. 43 saves and turns off when the battery is nearly empty |
| Mobile modems in laptops | Each maker's differs, and a phone by cable or its hotspot does it (44) |
| Several disks as one (RAID) | A laptop has one disk. Copies elsewhere (54) also help against theft and mistakes, which a second disk doesn't |
| Writing NTFS | A mistake there loses somebody's Windows. Reading is in 55 and 60; exFAT carries files both ways |
| Firmware of docks and other devices | Each maker has its own way, and a failed one can't be undone. 53 does the PC's own first |
| Films decoded by the graphics chip | It comes after the chip's driver (85); 92 makes films with it first. The processor does it until then, at the cost of battery |
| Servers | The goal is a main OS for people. 63, 69 and 47 make small ones possible; nobody promises more |
| Swap | 1024 MB is enough for the programs that run. `mem::alloc_user` already refuses politely |

## Keeping this file true

When an item is built, move its line from here to `docs/STATUS.md` under "What has run", with
the program that proved it, and set the spec's status line to `Built` with the commit. When a gate's
check passes, record it as `docs/MAIN_OS.md` says.
