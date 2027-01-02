# Roadmap

What AXIOM does not have yet, why each gap matters, and the order to close them. Written
2026-12-26 from the code as it was at commit `7710354`, and items 22 to 36 at `9b17f8e`. Those came
from looking for things that seem to work and don't. Items 37 to 62 were written at `cbe00a4`, for
the goal in `docs/MAIN_OS.md`: AXIOM as a main OS. Items 63 to 74 were written at `09e55e1`, from what
those left to "a later spec", took for granted, or promised without a way to check it. Items 75 to 82 were written at `02dfb36`, from
what was left out everywhere or listed as in no spec. Items 83 to 96 were written at `694f24f`, so that AXIOM can be
what people who play games choose. Items 97 to 105 were written at `93fc600`, from what older specs rely on or leave to nobody; 106 to 111 at `9bfff6f`, from faults in `docs/STATUS.md` that no spec had taken on; 112 to 117 at `4197172`, from what programs asked for and didn't get, and from what builders needed and didn't have; 118 and 119 at `314c224`, from the owner's wish for a shell that understands bash and a language of AXIOM's own. Every item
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
| Of Linux programs made with Qt or GTK, four small ones run | `tests/axiom.rs` uses `kcalc`, `kdialog`, `zenity` and `yad`, and the ArtCraft launcher, which is made with neither. Large ones want more: OpenGL, RENDER, D-Bus, sound |
| No 32-bit program from elsewhere runs | Linux ones that bring everything along can start since 2027-01-02, but `sys32.rs` has fourteen calls. Those that need shared libraries, and all Windows ones, are refused in `exec::identify`. 08, stages 2 to 5 |
| C++ exceptions through the runtime DLLs fail | `__CxxFrameHandler3` and `__CxxFrameHandler4` at `winrun/crt.rs` lines 420 and 421 |
| A program's support files do not reach the disk | `image::add_libraries` copies shared libraries only. python3 starts and fails |
| A program can only be added before the disk is built | The message in `exec::identify` says so. No shared folder. `wget` can fetch one |
| No AVX | `arch::init` turns XSAVE off on purpose. `task::Task` saves 512 bytes per thread |
| Letters that take two keys can't be typed, and only time zone, clock and keyboard can be set in a window | `has_dead` in `system/keys.rs`. `Page` in `desktop.rs` |
| Four named Windows programs fail | `docs/STATUS.md`: WordPad, Task Manager, Wine's `find`, signtool |
| DOS has had no outside program, has no mouse and no sound | `docs/STATUS.md`. `int 33h` in `dosrun/main.rs` answers "no mouse" |
| Windows scripts and WebAssembly are refused | `exec::identify` |
| The security review is unfinished | `AGENTS.md`, "Kernel" |
| Notes has no undo; Files can't rename, copy or delete | `desktop.rs`. Spec 28, stages 2 to 4 |
| Programs can't be stopped and continued; limits are ignored | `sys::leave` skips signal 19. Arms 97 and 302 |
| AXIOM's shell has no loops, conditions, `name=value` or `$( )` | `split` and `builtin` in `shell.rs` |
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
| A program can't get rooms for its folders | Filters, and rooms for users, numbers and the network, work since 2026-12-30 (46, stage 4), so a browser's pages can be shut in, as Brave's were. A folder tree of its own, which `bwrap`, Steam and containers want, doesn't. Spec 89, stage 2 |
| Any program can read every file, the screen's windows and other programs' sockets | No check exists anywhere. Spec 51 |
| Saved files aren't encrypted; the system isn't checked at start | `README.md`; the loader starts whatever `/axiom/kernel.elf` is |
| No installer, updates, backups, app store, search, help or notices | Nothing in `desktop.rs` or `system/userland/` |
| No service has a user of its own | Services start with AXIOM and at their times, and are held to limits since 2026-12-28, but all run as the administrator. Spec 63, stage 4 |
| The kernel can use a program's memory by accident, and always lies at the same address | `arch::init` turns on SMEP and UMIP, not SMAP; `link.ld`. Since 2026-12-29 its code can't be written at a second address, and its heap notices damage. Spec 64, stages 3 and 4 |
| Nobody can see what connected where, or what changed | `net::state` has two counters for the whole computer. Spec 74 |
| A dead thread's lock is never given on; folders' times don't change | Arm 273 in `sys::call`; `fs.rs`. Spec 75, stages 2 to 4 |
| Nothing knows of proxies or of networks that want a sign-in | No word of either in `system/` or, before spec 76, in `docs/` |
| Pointer shapes, wallpaper and shortcuts are fixed | `SetCursor` in `winrun/gui.rs` does nothing; `wallpaper` in `desktop.rs`. Spec 72 |
| **No game that needs a graphics card runs, and no game has been tried** | No `/dev/dri`, no GLX or DRI3 in the X11 server (`tree.rs`, request 98). `docs/STATUS.md` names none. Specs 83 to 86 |
| Controllers don't exist, and the mouse stops at the edge of the screen | No `/dev/input`; `ps2::Event::Mouse` leads to event 2 only, a place. Spec 88 |
| A program in front gets no more of the processor than one in the back, and waits end up to 1 ms late | `task::run_all`; `arch::idle`. Spec 90 |
| Nothing says when a picture was shown; each is copied twice | `win_paint` and `Desk::paint` in `desktop.rs`. Spec 87 |
| Steam's closed room can't be made | No arms for 155, 165, 166 and 272 in `sys::call`. Spec 89 |
| Nothing can set the clock, and a PC's clock on local time is taken for UTC | No arm for 227, 159, 164 or 305 in `sys::call`; the loader's `epoch`. Spec 97 |
| While a disk is read, everything stands still | `Disk::ask` in `blk.rs`. Spec 98. For saving: 40 |
| A child can leave its service, and memory limits count each program by itself | `docs/STATUS.md`; `Proc::limits`. Spec 99 |
| Wrong answers to Linux programs are found one at a time, by hand | Specs 23 and 75; `docs/STATUS.md`. Spec 100 |
| Without a person nobody can press a button, and many tests of the desktop still wait for fixed times | `docs/STATUS.md`; `Remote::events` in `tests/common/mod.rs`. Spec 101 |
| The clipboard holds text only; nothing can be dragged between windows | `CLIP` in `desktop.rs`. Spec 102 |
| Turning off asks about Notes only | `ask_stop` in `desktop.rs`. Spec 103 |
| A mistake in Files, Notes, Monitor or Settings stops the computer | They are in `desktop.rs`. Spec 104 |
| Nothing says what fills the disk | `save/mod.rs` says only that it is full. Spec 105 |
| The kernel sleeps a millisecond although there is work, and one long call stops everybody | `task::run_all`, `Open::read` in `fs.rs`; measured in `docs/STATUS.md`. Spec 106 |
| The terminal says it is an `xterm` and never answers, has no mouse and misreads some signs | `csi` in `term.rs`, `Tty::out`. Spec 107 |
| More than a dozen calls are known to answer otherwise than Linux | `docs/STATUS.md`. Spec 108 |
| Fonts with PostScript outlines are refused, coloured emoji are boxes | `fonts` and `describe` in `system/font/truetype.rs`. Spec 109 |
| GIFs stand still, colour profiles are ignored, WebP doesn't open | `system/userland/src/picture/`. Spec 110 |
| Text boxes of Windows programs have no undo, and there is no box for colours | `control` in `winrun/gui.rs`; no `ChooseColorW`. Spec 111 |
| A Linux terminal can end with part of a line, the middle button reaches no window, and a program that asks to fill the screen gets no answer | `fits` in `xserver/tree.rs`; request 25 in `xserver/input.rs`; `Desk::mouse`. Spec 112 |
| Windows programs that let the network go on by itself fail, and none can check a website | `listed` in `winrun/net.rs`; `CreateIoCompletionPort` in `winrun/extra.rs`. Spec 113 |
| `.msi` packages are refused | `exec::identify`. Spec 114 |
| The same commit gives different discs on two computers | `add_libraries` in `src/image.rs` copies what the builder's computer has. Spec 115 |
| Linux programs that ask for a file over D-Bus get no box | No bus is started; `file-box` answers to `zenity` only. Spec 116 |
| A test that failed once leaves nothing to look at | `docs/STATUS.md`, four times; `temp` in `tests/common/mod.rs`. Spec 117 |
| The prompt knows no loop, no variable and nothing that a website tells people to paste | `split` and `builtin` in `shell.rs`. Spec 118 |
| AXIOM has no programming language of its own | Nothing in `system/`. Spec 119 |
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
12 AVX   17 Windows scripts   18 WebAssembly   19 packages   (each alone)
20 security review   (alone)        01 devices, 02 waiting, 03 sockets, 05 files, 06 networking, 07 Linux windows, 13 clipboard, 21 testing, 22 tracing, 23 file calls   (built)

32 Windows sharing ◄── 03, 23
24 job control ──► 118 bash in the shell ──► 119 Nova, AXIOM's own language        25 a shell language without bash   (alone)
26 shared pages ◄── 03 (stage 3)        27 disk on demand ◄── 01
30 text ──► 14 settings, stage 3
31 Windows registry ──► 33 Windows components ◄── 13
28 Files and Notes   29 windows and drawing   34 FreeBSD   36 saved files   (each alone)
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
         97 the right time   98 waiting for disks   99 groups   100 same answers   101 driving AXIOM   117 test runs   (each alone)

Gate 2   40, 49 ──► 50 accounts ──► 51 permissions ──► 56 app store ◄── 19, 49
         39, 49, 50 ──► 52 encryption          39, 40, 49 ──► 53 updates ──► 55 installing
         40, 49 ──► 54 backup                  35 ──► 57 finding, 58 accessibility, 59 languages
         38, 51 ──► 60 printers, sticks, phones
         41, stage 2 ──► 64 kernel limits, stage 3        38, 46, 49, 50 ──► 67 passkeys
         35, 46, 56 ──► 66 everyday apps                  50, 51, 57 ──► 69 help from afar, 70 families
         40, 44, 63 ──► 71 two computers                  40, 47, 51 ──► 73 try and undo, 74 what happened
         73, 74 ──► 79 assistants                         52, 53, 54, 57, 74 ──► 78 is it all right?
         35, 56 ──► 80 making apps                        52, 67 ──► 77 fingerprints and cards
         101 ──► 104 the desktop's apps ◄── 29, 103, 28, 33, 102      39, 40 ──► 105 room on the disk
         102 pictures, files and dragging   103 turning off   113 Windows programs on the network   (each alone)
         29 ──► 112 Linux windows, stages 3 and 4        31 ──► 114 Windows packages, stage 4        116 session bus ──► 51, stage 4

Gate 3   50, 51, 53, 56 ──► 61 many computers       53, 56 ──► 62 releases ◄── 115 the same libraries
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
| 07 | [Linux programs with windows](specs/07-linux-windows.md) | 02, 03 | large | Owner's item 3. **Built 2026-12-29**: windows, keys and mouse, XInput 2, one clipboard with everybody else |
| 08 | [32-bit programs](specs/08-32-bit.md) | none | very large | Owner's item 4. Stage 1 is built (2027-01-02): a small Linux program of AXIOM's own runs. BusyBox is stage 2, Windows programs stage 4 |
| 09 | [Visual C++ runtime DLLs](specs/09-vc-runtime.md) | none | medium | Owner's item 5 |
| 10 | [Sound](specs/10-sound.md) | 01 | medium | Owner's item 6. **Built 2026-12-29** through QEMU's card: `/dev/dsp`, ALSA, Windows programs, the DOS speaker |
| 11 | [Support files and a shared folder](specs/11-support-files.md) | none; 01 for the folder | small, then medium | python3; adding a program without rebuilding |
| 12 | [AVX](specs/12-avx.md) | none | small | Programs built for newer processors stop with "used an instruction this computer doesn't have" |
| 13 | [Clipboard, selection, file boxes](specs/13-clipboard.md) | none | medium | **Built 2026-12-29**: Terminal, Notes, Windows programs, `clip`, and the box for files. X11 programs came with 07 |
| 14 | [Settings, time zone, keyboard](specs/14-settings.md) | none; 05 to remember; 30 for stage 3 | medium | **Built 2026-12-29**: local time, ten keyboards, and the Settings window |
| 15 | [The Windows programs that failed](specs/15-windows-failures.md) | none; 09 for signtool | medium | Each is a named, repeatable failure |
| 16 | [DOS completeness](specs/16-dos.md) | none; 10 for sound | medium, then large | No outside DOS program has been tried |
| 17 | [Windows scripts](specs/17-windows-scripts.md) | none | small | Many Windows programs start from a `.bat` |
| 18 | [WebAssembly](specs/18-webassembly.md) | none | medium | A whole kind of program for one self-contained translator |
| 19 | [Packages and AppImages](specs/19-packages.md) | none; 05 to keep them | medium | **Built 2026-12-29**: `.deb` and `.rpm` packages, and AppImages |
| 20 | [Finish the security review](specs/20-security-review.md) | none | medium | AXIOM is "safe for trusted programs only" until this is done |
| 21 | [Testing and diagnosis](specs/21-testing.md) | none | small | **Built 2026-12-26** |
| 22 | [Call tracing, and a log that is kept](specs/22-tracing.md) | none | small | **Built 2026-12-26** |
| 23 | [File calls that tell the truth](specs/23-file-truth.md) | none | medium | **Built 2026-12-26** |
| 24 | [Job control and process accounting](specs/24-job-control.md) | none | medium | **Built 2026-12-28** |
| 25 | [A shell that can run scripts](specs/25-shell-scripts.md) | none | medium | Without BusyBox no `#!/bin/sh` script with a loop runs. For disks without bash only, since 118 |
| 26 | [Memory shared until written](specs/26-shared-pages.md) | 03, stage 3 | medium | **Built 2026-12-29** |
| 27 | [Start-up disk read on demand](specs/27-disk-on-demand.md) | 01; agree with 26 | medium | **Built 2026-12-27** |
| 28 | [Files and Notes that are safe to use](specs/28-files-and-notes.md) | none; 13 for "Save as" | medium | Stage 1 built: Notes loses nothing. Next: undo, then renaming, copying and a bin in Files |
| 29 | [Window handling and drawing cost](specs/29-windows-and-drawing.md) | none; 28, stage 1 | medium | Programs beyond the tenth can't be found in the menu |
| 30 | [Text at any size, in more alphabets](specs/30-text.md) | none | large | **Built 2026-12-29**: names from most of Europe can be read, Windows programs choose size, bold and slant, and use font files |
| 31 | [Windows registry](specs/31-windows-registry.md) | none; 05 keeps it | medium | Many Windows programs read it before anything else |
| 32 | [Windows objects shared between programs](specs/32-windows-sharing.md) | 03, 23 | medium | "Only one copy may run" doesn't hold; Windows file locks aren't real |
| 33 | [Windows components and shell calls](specs/33-windows-components.md) | 31; 13 for stage 4 | large | The modern file box, and opening a document from a program |
| 34 | [FreeBSD programs](specs/34-freebsd.md) | none; 22 helps; 11 for programs that need more files | large | The nearest system AXIOM still refuses |
| 35 | [A kit for AXIOM's own apps, and a picture viewer](specs/35-app-kit.md) | none; 30 and 29 improve it | medium | **Built 2026-12-30** |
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
| 45 | [Real sound, camera and Bluetooth](specs/45-sound-camera-bluetooth.md) | 10 for stages 1 and 2; 38 for stage 3 on; 43 for some microphones | large | No video calls |
| 46 | [Brave, the ArtCraft launcher and LibreOffice](specs/46-browser-and-office.md) | 06, 07, 10, 19, 26, 27, 30; 40 on a real PC | very large | Without a browser nobody switches. Stages 1 and 2 built 2026-12-30: a program that asks for a filter is no longer told that it has one, and the launcher shows its window. Stages 3 and 4 built 2026-12-30: Brave shows pages, and each page is shut into rooms and a filter. Stage 5 built 2026-12-30: the launcher installs AniCraft, which opens and saves a picture. Stage 6 built 2026-12-31: LibreOffice opens, changes and saves a text and a table. Stage 7 built 2026-12-31: Brave from its source. Stage 8 built 2027-01-01: Brave and the launcher in the menu, links and pages open in Brave, and an image with both. Brave was taken out the same day, until Brave Software has said yes; since then the first start offers to fetch it from its makers. Stage 9, a day in Brave, measured in QEMU 2027-01-02: pages, a film (on a fast core), a download, 30 tabs, a PDF, Notes, and eight hours without a crash. Left: too much memory goes in eight hours, because files lie in memory (40), and the same day on the reference PC |
| 47 | [AXIOM for developers](specs/47-developers.md) | 04, 06, 24, 40; 46 and 49 for stage 2 on | large | Techies are the first users |
| 48 | [Speed and staying up](specs/48-staying-up.md) | none for stages 1 and 2; 37, 40, 41; 63 | medium | Nothing has run for longer than a test |
| 49 | [Cryptography, keys and certificates](specs/49-cryptography.md) | none; 63 for the keeper | medium | Stages 1, 2 and 4 built 2026-12-28: random numbers, sums, sealing, signatures, passwords, certificates and `fetch`. The keeper of secrets (5) comes after 50: before there are accounts it would protect nothing |
| 63 | [Services and timed jobs](specs/63-services.md) | 24, 43, 44, 50, 51 for stage 4 | medium | Stage 1 built 2026-12-27, stages 2 and 3 and the limits of stage 4 on 2026-12-28: programs run by themselves, and at a time. Users of their own are the rest of stage 4 |
| 65 | [More PCs, and other virtual computers](specs/65-more-computers.md) | none for stage 1; 38, 39, 44 for stage 2; 37 to 45 for stage 4; 41 for stage 5 | large, in pieces | One laptop isn't "anyone"; most people try a new system in a virtual computer first. Stages 4 and 5 are for gate 2 |
| 72 | [Making it yours](specs/72-making-it-yours.md) | 14, 29; 35, 50, 56 for later stages | medium | Techies set up a computer from a file; an arrow stays an arrow over text |
| 75 | [Calls that still say yes, and file times](specs/75-calls-that-say-yes.md) | none; 40 to keep creation times | medium | Stage 1 (names) is built. SQLite with a write-ahead log fails in `/home` |
| 97 | [The right time](specs/97-the-right-time.md) | none; 49 for stage 3; 51 | medium | With a dead battery on the mainboard no certificate counts, and beside Windows every time is hours off |
| 98 | [A disk that keeps nobody waiting](specs/98-waiting-for-disks.md) | none; 39 | medium | One slow read stops the whole computer, for up to 10 seconds |
| 99 | [Groups nobody can leave](specs/99-groups.md) | none; 88, 73, 51 | medium | 48, 63, 73, 78 and 88 each need one, and would each make their own |
| 100 | [The same answers as Linux](specs/100-same-answers.md) | none; 20 | medium | Makes a list of work by itself: each fault with the few lines that show it |
| 101 | [An AXIOM that tests and agents can use](specs/101-driving-axiom.md) | none; 58 for stage 5 | medium | Stages 1 and 2 built 2026-12-30: `again.sh`, clicks stay behind the keys typed before them, and tests ask AXIOM whether a click arrived and is done with. An agent can't look at its own window |
| 106 | [Nobody waits for a long call](specs/106-long-calls.md) | none | medium | Every start of a program costs a millisecond, a pipe stops at 64 MB a second, and 200 reading threads freeze the screen for 12 seconds |
| 107 | [A terminal that programs can rely on](specs/107-terminal.md) | none | medium | `vim` and `tmux` ask the terminal questions that it never answers; no mouse in any of them |
| 108 | [The known differences from Linux, mended](specs/108-known-differences.md) | none | medium, in small pieces | Twenty-one differences with nobody to mend them, one of which hands out the kernel's addresses |
| 117 | [Test runs that leave evidence](specs/117-test-runs-that-leave-evidence.md) | none | small | A test that guards the kernel failed once, and what it said is gone. Every other builder gains by it |
| 118 | [Bash in AXIOM's shell](specs/118-bash-in-the-shell.md) | none | medium | Nothing copied from a website runs at the prompt. Nova stands on it |

### Gate 2: everyone can use it, and trust it

It also needs 14, 20 and 35.

| # | Spec | Needs first | Size | Why now |
|---|---|---|---|---|
| 50 | [Accounts, sign-in and screen lock](specs/50-accounts.md) | 40, 49 | large | Everybody is the administrator |
| 51 | [Apps that ask before they reach](specs/51-permissions.md) | 46, 50; 116 for stage 4 | very large | Any program can read every file |
| 52 | [Encrypted disk and a checked start](specs/52-encryption.md) | 39, 40, 49, 50 | large | A lost laptop gives everything away |
| 53 | [Updates that can be undone](specs/53-updates.md) | 39, 40, 44, 49; 63 | medium | There is no way to fix a flaw on somebody's computer |
| 54 | [Backup, restore and reset](specs/54-backup.md) | 40, 49; 38, 44, 63 | medium | One broken disk loses everything |
| 55 | [Installing, first start and moving in](specs/55-installing.md) | 35, 50, 52, 53; 46, stage 8 | large | Needs a techie today |
| 56 | [App store](specs/56-app-store.md) | 19, 44, 49, 51; 46, 63 | large | Nothing finds, checks or updates apps |
| 57 | [Finding, help, notices and undo](specs/57-finding-and-help.md) | 14, 28, 35 | medium | A beginner has nobody to ask |
| 58 | [Accessibility](specs/58-accessibility.md) | 10, 30, 35, 42 | large | Many people can't use it at all |
| 59 | [Languages](specs/59-languages.md) | 14, 30, 35 | large | English only |
| 60 | [Printers, scanners, USB sticks and phones](specs/60-printers-and-phones.md) | 38, 44, 51 | large | None work |
| 64 | [A kernel that limits its own mistakes](specs/64-kernel-hardening.md) | 41 for stage 3; 20 before stage 4 | medium | Stages 1 and 2 built 2026-12-29: its code can't be written at a second address, and its heap notices damage. Stage 3 waits for 41 |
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
| 102 | [Copying and dragging pictures and files](specs/102-pictures-files-and-dragging.md) | none; 28 for stage 3; 51 | large | A picture can't be pasted into a letter. 66, 51 and 73 count on it |
| 103 | [Turning off without losing work](specs/103-turning-off-without-losing-work.md) | none; 40, 50, 51, 90 | medium | What isn't saved in any program but Notes is lost without a word |
| 104 | [Files, Notes, Monitor and Settings as programs](specs/104-the-desktops-apps-as-programs.md) | 101; 29 for stage 2; 103 for stage 3; 28, 33, 102 for stage 4 | large | They run in the kernel: a wrong index in a list stops the computer |
| 105 | [Room on the disk](specs/105-room-on-the-disk.md) | 39, 40; 35, 28, 57, 63, 50, 56, 73, 93 | medium | 40 keeps earlier versions, and nobody would know why nothing is free |
| 109 | [Fonts of every common kind](specs/109-font-kinds.md) | none | medium | The fonts that Linux brings for Chinese, Japanese and Korean are refused |
| 110 | [More kinds of picture](specs/110-picture-kinds.md) | none | medium | Most pictures saved from a website are WebP and don't open |
| 111 | [What small Windows programs still miss](specs/111-small-windows-programs.md) | none for stages 1 to 3; 09 for stage 4 | medium | Control+Z does nothing in any Windows text box |
| 112 | [Linux windows that behave](specs/112-linux-windows-that-behave.md) | none for stages 1 and 2; 29 for stages 3 and 4 | medium | Half a line at the bottom of a terminal; the middle button does nothing; two titles on one window |
| 113 | [Windows programs on the network](specs/113-windows-programs-on-the-network.md) | none | large | Only curl has run. Tools written in Go and Rust ask for what is refused today |
| 114 | [Windows installer packages](specs/114-windows-installer-packages.md) | none for stages 1 to 3; 31 for stage 4 | medium | Many programs come as `.msi` and in no other way |
| 116 | [A session bus, and boxes for files](specs/116-a-session-bus-and-file-boxes.md) | none | medium | Programs that know only the portal can't open a file. 51, 57, 72, 80 and 92 count on a bus |
| 119 | [Nova, AXIOM's own language](specs/119-nova.md) | 118; 41, 28 | very large | The owner wants a language that beginners can read, beside bash at one prompt |

### Gate 3: a company can depend on it

| # | Spec | Needs first | Size | Why now |
|---|---|---|---|---|
| 61 | [Managing many computers](specs/61-managing-many.md) | 50, 51, 52, 53, 56; 63, 69 | very large | A company can't set up 500 computers by hand |
| 62 | [Releases a company can rely on](specs/62-releases.md) | none for stages 1 and 3; 115 for stage 2; 53, 56; 20, 64 for stage 6 | medium | No promise exists about support, flaws or what is inside |
| 68 | [Another whole system in a window](specs/68-whole-systems.md) | 37, 40, 41, 42, 47; 51 | very large | The way out for the one program AXIOM can't run |
| 76 | [Company and school networks](specs/76-company-networks.md) | 44, 49, 51, 63; 46, 74 for stage 2; 52 for stage 3; 61 for stage 5 | large | A company's computer couldn't join the network it is meant to be managed from |
| 81 | [Computers many people use](specs/81-shared-computers.md) | 47, 49, 50, 51, 52, 53, 60, 61, 63; 58, 59 for stage 4; 69, 74 for stage 5; 76 | medium | Classrooms, libraries, front desks |
| 82 | [AXIOM without its makers](specs/82-without-its-makers.md) | none for stage 1; 49 for stages 2 and 3; 37, 52, 53, 55, 57 for stage 4; 62 for stage 5 | medium | The first thing a company asks: and if you stop? Stage 1 is two papers |
| 115 | [The same Linux libraries on every disc](specs/115-the-same-libraries.md) | none | medium | Nobody chose the versions that go out, and two builders can't get the same disc |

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

Suggested order, if one agent works alone: stage 2 of 08 (32-bit programs) is next, the first of "What to build next" in `docs/STATUS.md`. What is left of 46 (a browser) waits for 40, and for drivers on a real PC. The keeper of secrets, stage 5 of 49, comes after 50: without accounts every program could ask it for everything (decided 2026-12-28). 04, 07, 10, 13, 14, 19, 24, 26, 35, stages 1, 2 and 4 of 49, stages 1 to 3 of 63 and the limits of its stage 4, 23, 27, stages 1 to 3
of 37, stages 1 and 2 of 64, stage 1 of 28 and of 30, and stages 1 to 8 of 46, with most of 9, are built. Whoever changes `mem.rs` reads 03, stage 3, and 26 first. 37 needs a real PC to finish; 49 and most of 46 don't, so they can go on beside it.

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
| 08 | Stage 2, static programs for real | `arch.rs`, `mem.rs`, `sys.rs`, `task.rs` | Stage 1 is built. Read the spec again with fresh eyes first: only stage 1 was mended |
| 09 | Stages 1 to 4 | none |  |
| 11 | Part A, then B | `fs.rs` |  |
| 12 | Both stages | `arch.rs`, `sys.rs`, `task.rs` |  |
| 15 | WordPad, Task Manager, `find` | `gui.rs` | signtool waits for 09 |
| 16 | Stages 1 to 3 | none | Sound can come along: 10 is built |
| 17 | All stages | `desktop.rs` | Little contact with others |
| 18 | All stages | `desktop.rs` | Little contact with others |
| 20 | Stages 1 to 5 | `desktop.rs`, `fs.rs`, `mem.rs`, `sys.rs`, `task.rs` | Row by row; tell the others which arm you are in |
| 25 | Stages 1 to 3 | none | After 118, which moves `shell.rs` and does more for people |
| 28 | Stages 2 to 4 | `desktop.rs`, `fs.rs` | Stage 1 is built |
| 29 | All stages | `desktop.rs`, `gui.rs`, `sys.rs` |  |
| 31 | Stages 1 to 4 | none | Stage 1 touches the host only |
| 32 | All stages | none | Only `winrun`. The locks it needs are in 23 |
| 34 | Stages 1 to 4 | `desktop.rs`, `sys.rs`, `task.rs` | Large |
| 36 | Stages 1 to 4 | none | Host only |
| 37 | Stage 5 in QEMU | `arch.rs`, `desktop.rs` | Stage 4 needs the owner and the reference PC |
| 45 | Stages 1 and 2 | `sys.rs` | Recording, and sound for programs that know only PulseAudio. 10 is built; no USB is needed for these two |
| 46 | Stage 9, what is left of it | `desktop.rs`, `fs.rs`, `sys.rs`, `task.rs` | Waits for 40: in eight hours of Brave too much memory goes, and on a real PC nothing of the day was tried. All else is built and measured in QEMU |
| 48 | Stages 1, 2 and 7 | `desktop.rs`, `mem.rs` | Stage 1 only measures. Stage 7: the kernel's heap gives pages back |
| 49 | Stage 3 with its first user, 40 or 52; 5 after 50 | `arch.rs`, `fs.rs`, `sys.rs`, `task.rs` | 40, 50, 52 to 54 wait for it |
| 59 | Stages 1 to 4 | `sys.rs` | Large. Touches every text a person sees, so agree with whoever changes one |
| 62 | Stages 1 and 3 | none | Papers and the list of parts. Stage 2, the same bytes twice, comes after 115 |
| 65 | Stage 1 | `arch.rs`, `task.rs` | Needs a person with VirtualBox, VMware or Hyper-V |
| 66 | Stages 1 and 2 | `desktop.rs` | The rest waits for 46 and 56 |
| 74 | Stage 1, the Monitor's numbers | `desktop.rs`, `fs.rs`, `sock.rs`, `sys.rs`, `task.rs` |  |
| 75 | Stages 2 to 6 | `fs.rs`, `mem.rs`, `sock.rs`, `sys.rs`, `task.rs` | Stage 1 is built. Stages 2 to 5 leave `mem.rs` alone. Stage 6: read 26 first |
| 82 | Stage 1, two papers | none | The owner reads them before they are public |
| 83 | Stages 1 and 2 | none | Needs the programs from a Linux PC. Sound can come along: 10 is built |
| 88 | Stages 1 to 3 | `desktop.rs`, `fs.rs`, `gui.rs`, `sock.rs`, `sys.rs`, `task.rs` | Stage 1 builds `Proc::family`, `front_family()` and the arm for `PLAY`, which 90's stage 2 needs |
| 90 | Stages 1 and 3; 2 after 88's stage 1 | `arch.rs`, `desktop.rs`, `fs.rs`, `sys.rs`, `task.rs` | Stage 1 helps every program |
| 94 | Stages 1 and 2 | none | Host only. Meets nobody |
| 97 | Stages 1 to 3; 4 in QEMU | `desktop.rs`, `fs.rs`, `sys.rs`, `task.rs` | Stage 3 stays off until the owner has published the address |
| 98 | Stages 1 to 3 | `arch.rs`, `desktop.rs`, `fs.rs`, `mem.rs`, `sys.rs`, `task.rs` | Read the rules for `lazy.rs` and `blk.rs` in `AGENTS.md` first |
| 99 | Stages 1 to 3 | `arch.rs`, `fs.rs`, `mem.rs`, `sys.rs`, `task.rs` | Whoever builds 88 or 73 should know of it |
| 100 | Stages 1 to 5 | none | Hardly meets anybody. What it finds is work for others |
| 101 | Stages 3 and 4 | `desktop.rs`, `sys.rs`, `task.rs` | Stage 4 lets an agent look at its own window |
| 102 | Stages 1 and 2 | `desktop.rs`, `gui.rs`, `sys.rs` | 3 to 5 after 28's stage 3 |
| 103 | Stages 1 to 4 | `desktop.rs`, `gui.rs` |  |
| 106 | All stages | `fs.rs`, `sock.rs`, `sys.rs`, `task.rs` | Agree with whoever builds 90: both change `run_all` |
| 107 | All stages | `desktop.rs`, `sys.rs`, `task.rs` | Stage 1 is nearly all in `term.rs`; only its keys are in `desktop.rs`. `sys.rs` and `task.rs` change a little, in stage 2 |
| 108 | All stages, row by row | `fs.rs`, `sock.rs`, `sys.rs`, `task.rs` | Good for a first piece of work. Tell the others which row you are in |
| 109 | All stages | none | Hardly meets anybody |
| 110 | All stages | none | Hardly meets anybody |
| 111 | Stages 1 to 3 | `gui.rs` | Stage 4 waits for 09 |
| 112 | Stages 1 and 2 | `desktop.rs`, `gui.rs`, `sys.rs` | Stage 1 is one function in `xserver`. 3 and 4 after 29 |
| 113 | All stages | none | Most of it in `winrun`; stage 3 also in `system/crypto/src/web.rs`, stage 4 in `fetch/http.rs`. Agree with whoever builds 32: both change how work that goes on ends |
| 114 | Stages 1 to 3 | none | Stages 1 and 2 need no QEMU. Stage 3 changes one function of `winrun/kernel.rs`, which 113 changes too |
| 115 | All stages | none | Host only. Before stage 2 of 62 |
| 116 | All stages | `desktop.rs`, `sys.rs`, `task.rs` | Stage 2, the box, and stage 1, the bus, can go on side by side |
| 117 | All stages | none | **First.** Touches the tests' shared file, so tell the others when it goes in |
| 118 | All stages | `desktop.rs`, `sys.rs` | Moves `shell.rs`. Changes what `exec` answers for refused files in `exec.rs` |

**Of 75 to 82,** none goes before the path to gate 1: 37, 49. The one exception, stage 1 of
75, is built. In order of weight: the rest of 75, stage 1 of 82
and 76 are ground others stand on; 79 and 78 are what sets AXIOM apart, and rest on 73 and 74; 80, 77 and 81
widen who can use it.

**Of 97 to 105,** 101 and 100 come first: they make what everybody else builds easier to trust. Then 99, before 88, 73 and 48's stage 2 make groupings of their own; then 97 and 98, the riskiest, which touches `mem.rs` and `arch.rs`. Then 103 and 102. 104 waits for 101, and most of it for 29 and 103; 105 for 40.

**Of 106 to 111,** 106 comes first: it makes every script, every build and every test of AXIOM's own quicker, and its first stage only measures. Then row 5 of 108, which stops handing out the kernel's addresses, and stages 1 and 2 of 107. 109, 110 and 111 meet hardly anybody, so they can go on beside anything.

**Of 112 to 117,** 117 comes first: after it, a failure that happens once can be looked into. Then 115, which 62 needs and which says what is on a disc. 112's first two stages are small. 113, 114 and 116 each open AXIOM to programs that can't be used at all today, and they hardly meet: 113 and 114 both change `winrun/kernel.rs`, in different functions, and 115 and 116 both change `src/image.rs`. Whoever comes second there takes the first one's work in before beginning.

**Of 118 and 119,** 118 comes first: it is the smaller, people gain by it at once, and Nova's place at the prompt stands on it. The language itself is built in a repository of its own, by its own roadmap, and needs hardly any QEMU; 119 only ties it in. **Neither may be started yet:** the owner is still designing both.

With several agents, a first round that meets rarely: 100, 32, 49, 18, 62 (stage 1)
and 36. Then 28.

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
   | `0xA025` | `GROUP` | 99 |
   | `0xA026` | `CLIP_KINDS` | 102 |
   | `0xA027` | `WIN_FILE` | 104 |
   | `0xA028` | `REPLACE` | 104 |
   | `0xA029` | `WIN_FOR` | 46 |
   | `0xA02A` | `WIN_RAISE` | 46 |

   Take the next free number after `0xA02A` for anything new and add it to this table.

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
   | 14 | Something is dragged over the window, dropped on it, or a drag from it is over | 102 |
   | 15 | The computer is about to turn off, or the person signs out | 103 |

   And so are the bits of a page entry the processor leaves to the kernel: 9 "there is a page here"
   (built), 10 "never free this page here"
   (built), 11 "copy before writing" (26, built).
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
    run as the Linux programs they are. Only Brave's recipe changes anything: whose build it says it is, and that it reports
    nothing unless a person turns that on (46). Their recipes live in `apps/` (spec 46); their source and built
    files are never committed, and never go in `builds/`, which grows for good. An image that holds
    them is made on request. BusyBox and bash (118) are on the disk itself, unchanged, and their source is published beside it.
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
18. **Nova is a project of its own, and its machine code comes from Cranelift at first.** The owner decided both on 2027-01-01. It has its own repository and website, and AXIOM names one exact commit of it (119). Cranelift takes the place of "a generator of our own", decided earlier that day, which may still follow. Decision 1 stands: it is a library for a program, and the kernel has nothing of it.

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
| Wayland | X11 serves the programs that have run (decision 5). A second display server in the same words as `xserver` is worth it when a program people need has given X11 up |
| `io_uring` | A second way to make every call, with its own history of flaws. Programs that use it have another way when it is refused. Again when 47 or 89 shows one that hasn't |
| DirectSound and WASAPI outside Proton | `winmm` serves the Windows programs that have run. Games come through Proton, which brings its own |
| Pens and drawing tablets | No program was seen that missed one, and they come by USB (38). Then XInput 2, which `xserver` has, can carry pressure |
| Installers that are programs (NSIS, Inno Setup) | Many are 32-bit (**not confirmed** how many), so after 08. 114 opens the kind that is a table |
| Music in MIDI | It needs a synthesizer and recorded instruments whose licence allows passing them on. 45 first: there it gets a place to play |
| Noticing that a virtual computer was copied (`vmgenid`) | Two copies would make the same random numbers for a moment. It matters when many copies of one saved state are started, which nobody does with AXIOM yet. Then a rule for 49 |
| Certificates that were taken back | Browsers bring their own lists. For `fetch`, updates and the store a list has to come from somewhere every day; 53 can carry one when 62 has somebody who keeps it |
| Servers | The goal is a main OS for people. 63, 69 and 47 make small ones possible; nobody promises more |
| Swap, or packing memory when it is short | The large programs that were tried take most of QEMU's 1024 MB: AniCraft 842 MB, and PhotoCraft doesn't fit (`docs/STATUS.md`). But a real PC has 8 GB or more, and `mem::alloc_user` refuses politely until then. Again when the diary of 48 has more than two programs closed for lack of memory. Then packing in memory comes first: it needs no disk and wears none out |
| `RENDER`, more ways to draw for X11 programs | Every program that was tried goes on without it, LibreOffice too (46, stage 6), and draws by itself. Again when another program that people need shows otherwise; then it is a stage of 46 |
| Small pictures beside the clock for programs in the back | No program that ran asked for them. They need D-Bus on Linux and `Shell_NotifyIcon` on Windows, and 57 has a better place for what a program wants to say |

## Keeping this file true

When an item is built, move its line from here to `docs/STATUS.md` under "What has run", with
the program that proved it, and set the spec's status line to `Built` with the commit. When a gate's
check passes, record it as `docs/MAIN_OS.md` says.
