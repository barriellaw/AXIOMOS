# Roadmap

What AXIOM does not have yet, why each gap matters, and the order to close them. Written
2026-12-26 from the code as it was at commit `7710354`, and items 22 to 36 at `9b17f8e`. Those came
from looking for things that seem to work and don't. Items 37 to 62 were written at `cbe00a4`, for
the goal in `docs/MAIN_OS.md`: AXIOM as a main OS. Every item here is **not built**, except
01, 02, 03, 05 and 21, which are kept in the table because other specs refer to them.
`docs/STATUS.md` stays the record of what has run.

Each numbered item has a spec in `docs/specs/`. Read `docs/specs/README.md` before building
from one.

## How to read this

- **Foundations** are parts nothing else in AXIOM offers yet and several later items stand on.
- **The owner's list** is the six items `docs/STATUS.md` named, in the owner's order.
- **Completeness**, **new kinds of program** and **quality** are gaps found by reading the code.
- **Gates 1 to 3** are what a main OS needs, for techies, then everyone, then companies.
  `docs/MAIN_OS.md` has the checks that pass each gate.
- **Deferred** items have a reason and no spec.

## What the code shows is missing

| Gap | Where it shows |
|---|---|
| No IPv6, and no network but QEMU's | `sock.rs` answers error 97 for family 10. `net/card.rs` knows one card. Spec 44 |
| A program cannot watch a folder for changes | `sys::call` declines 253, 254, 294 (inotify). Stage 4 of spec 02 |
| No pseudo-terminals | `fs::init` makes `null`, `zero`, `random`, `urandom`, `full`, `tty`, `console` and no `ptmx` |
| Linux programs cannot open windows | Nothing answers at the other end of an X11 socket. `desktop::win_create` is reachable only through AXIOM's own calls |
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
| **It runs in a virtual computer only** | The only disk driver is `virtio.rs`; keys and mouse are PS/2 (`ps2.rs`); the crash log goes to a serial line (`log!`) |
| One processor is used, however many there are | `arch::Global` is sound on one only |
| All files are held in memory | `fs::Data`; the save disk is a log that is read whole at each start (`save/`) |
| Nothing knows about batteries, lids or heat | No code reads the ACPI tables; `main::power` turns off in ways QEMU offers |
| **Everybody is the administrator, and calls that change that say yes and do nothing** | Run inside AXIOM: `setuid(1000)` answers 0 and the user stays 0; a file with mode 000 opens; `chown` answers 0 and changes nothing |
| **A program that switches on a filter for its own calls is told yes and gets none** | Arm 157 (`prctl`) in `sys::call` answers 0 to everything. Browsers build their sandbox on it. Spec 46 |
| Any program can read every file, the screen's windows and other programs' sockets | No check exists anywhere. Spec 51 |
| Saved files aren't encrypted; the system isn't checked at start | `README.md`; the loader starts whatever `/axiom/kernel.elf` is |
| No installer, updates, backups, app store, search, help or notices | Nothing in `desktop.rs` or `system/userland/` |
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
20 security review   (alone)        01 devices, 02 waiting, 03 sockets, 05 files, 06 networking, 21 testing   (built)

22 tracing ─ ─► makes 23, 24, 32 and 34 easier
23 file calls ──► 32 Windows sharing ◄── 03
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

Gate 2   40, 49 ──► 50 accounts ──► 51 permissions ──► 56 app store ◄── 19, 49
         39, 49, 50 ──► 52 encryption          39, 40, 49 ──► 53 updates ──► 55 installing
         40, 49 ──► 54 backup                  35 ──► 57 finding, 58 accessibility, 59 languages
         38, 51 ──► 60 printers, sticks, phones

Gate 3   50, 51, 53, 56 ──► 61 many computers       53, 56 ──► 62 releases
```

| # | Spec | Needs first | Size | Why now |
|---|---|---|---|---|
| 01 | [Devices](specs/01-devices.md) | none | medium | **Built 2026-12-26** |
| 02 | [Waiting for many things](specs/02-waiting.md) | none | small | **Built 2026-12-26**, except stage 4 |
| 03 | [Local sockets and shared memory](specs/03-local-sockets.md) | 02 | medium | **Built 2026-12-26** |
| 04 | [Pseudo-terminals](specs/04-pseudo-terminals.md) | none | small | Terminal programs inside windows, `script`, `tmux`, `ssh` |
| 05 | [Files that survive power-off](specs/05-persistent-files.md) | 01 | medium | **Built 2026-12-26**, except stage 4 |
| 06 | [Networking](specs/06-networking.md) | 01, 02, 03 | large | **Built 2026-12-26** |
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

### Gate 1: a techie can use it every day

It also needs 04, 06, 07, 10, 19, 22 to 28 and 30 from the table above.

| # | Spec | Needs first | Size | Why now |
|---|---|---|---|---|
| 37 | [Starting on a real PC](specs/37-real-pc.md) | none | large | Nothing else on real PCs can be tried before it |
| 38 | [USB, and the laptop's own keyboard and touchpad](specs/38-usb.md) | 37 | large | No keyboard or mouse on most PCs without it |
| 39 | [Real disks and partitions](specs/39-real-disks.md) | 37 | medium | AXIOM can't be kept on a PC |
| 40 | [A file system for big disks](specs/40-file-system.md) | 27, 39, 49 | very large | Files must fit in memory today |
| 41 | [More than one processor](specs/41-processors.md) | 37 | very large | A PC with 8 processors runs as if it had one |
| 42 | [Screens and graphics](specs/42-screens.md) | 37 | very large | One size, chosen by the firmware; no second screen |
| 43 | [Battery, sleep and heat](specs/43-power.md) | 37 | large | A laptop would run hot and flat |
| 44 | [Networks on real PCs](specs/44-real-networks.md) | 06, 38, 49 | very large | Spec 06 reaches only QEMU's network |
| 45 | [Real sound, camera and Bluetooth](specs/45-sound-camera-bluetooth.md) | 10, 38 | large | No video calls |
| 46 | [Brave, the ArtCraft launcher and LibreOffice](specs/46-browser-and-office.md) | 06, 07, 10, 19, 26, 27, 30 | very large | Without a browser nobody switches |
| 47 | [AXIOM for developers](specs/47-developers.md) | 04, 06, 24, 40; 46 and 49 for stage 2 on | large | Techies are the first users |
| 48 | [Speed and staying up](specs/48-staying-up.md) | 37, 40, 41 | medium | Nothing has run for longer than a test |
| 49 | [Cryptography, keys and certificates](specs/49-cryptography.md) | none | medium | 44, 50, 52, 53, 54 and 56 stand on it |

### Gate 2: everyone can use it, and trust it

It also needs 14, 20 and 35.

| # | Spec | Needs first | Size | Why now |
|---|---|---|---|---|
| 50 | [Accounts, sign-in and screen lock](specs/50-accounts.md) | 40, 49 | large | Everybody is the administrator |
| 51 | [Apps that ask before they reach](specs/51-permissions.md) | 46, 50 | very large | Any program can read every file |
| 52 | [Encrypted disk and a checked start](specs/52-encryption.md) | 39, 40, 49, 50 | large | A lost laptop gives everything away |
| 53 | [Updates that can be undone](specs/53-updates.md) | 39, 40, 44, 49 | medium | There is no way to fix a flaw on somebody's computer |
| 54 | [Backup, restore and reset](specs/54-backup.md) | 40, 49 | medium | One broken disk loses everything |
| 55 | [Installing, first start and moving in](specs/55-installing.md) | 35, 50, 52, 53 | large | Needs a techie today |
| 56 | [App store](specs/56-app-store.md) | 19, 44, 49, 51 | large | Nothing finds, checks or updates apps |
| 57 | [Finding, help, notices and undo](specs/57-finding-and-help.md) | 14, 28, 35 | medium | A beginner has nobody to ask |
| 58 | [Accessibility](specs/58-accessibility.md) | 10, 30, 35, 42 | large | Many people can't use it at all |
| 59 | [Languages](specs/59-languages.md) | 14, 30, 35 | large | English only |
| 60 | [Printers, scanners, USB sticks and phones](specs/60-printers-and-phones.md) | 38, 44, 51 | large | None work |

### Gate 3: a company can depend on it

| # | Spec | Needs first | Size | Why now |
|---|---|---|---|---|
| 61 | [Managing many computers](specs/61-managing-many.md) | 50, 51, 52, 53, 56 | very large | A company can't set up 500 computers by hand |
| 62 | [Releases a company can rely on](specs/62-releases.md) | 53, 56 | medium | No promise exists about support, flaws or what is inside |

Suggested order, if one agent works alone: 22, 23 and stage 1 of 28 first, because they are cheap and
23 and 28 stop files from being lost. Then 06. Spec 26 changes the same functions in
`mem.rs` as stage 3 of 03 did; read both before building it. Then 07, 30, 19 and 27, and stage 1 of
37. 37 needs a real PC to finish; 49 and most of 46 don't, so they can go on beside it.

## Decisions that shape several specs

Made here so the specs agree. Each can be changed; change it here and in the specs that cite it.

1. **The kernel has no outside crates and keeps none, with one exception: cryptography.**
   `system/kernel/Cargo.toml` has no dependencies today. The network stack, the disk format and the
   drivers are AXIOM's own. Cryptography is not written here, because mistakes in it don't show. Only
   the libraries on spec 49's list may be used, each pinned to an exact version. The owner decided
   this on 2026-12-26.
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

   Take the next free number after `0xA01E` for anything new and add it to this table.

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

9. **Partitions** use the GPT layout. AXIOM's own kinds, made at random for this purpose:

   | Kind | Number |
   |---|---|
   | AXIOM system (copy A and copy B) | `397fece8-6e39-4535-aa48-45fa1fa3a6d6` |
   | AXIOM files | `df584374-097d-49c2-b799-cb68f3cea23f` |
   | AXIOM recovery | `924cc067-6f48-46d3-a673-1bec6efbb2c2` |

10. **Permissions have one list of names**, used by specs 45, 46, 51, 56, 57, 60 and 61: `files`,
    `network`, `local-network`, `camera`, `microphone`, `screen`, `input`, `bluetooth`, `usb`,
    `printer`, `location`, `notices`, `background`, `start-up`, `assist`, `admin`. Spec 51 says what
    each allows. A new one is added here first.
11. **Other people's apps are apps, not parts of AXIOM.** Brave, the ArtCraft launcher and LibreOffice
    run unchanged as Linux programs. Their recipes live in `apps/` (spec 46); their source and built
    files are never committed, and never go in `builds/`, which grows for good. An image that holds
    them is made on request.
12. **One real PC first**: the one named in spec 37. Every hardware spec has two sets of checks: a test
    in QEMU that runs with `cargo test`, and a list to go through by hand on that PC. Neither stands in
    for the other.

## Deferred, with reasons

| Item | Why not now |
|---|---|
| ARM programs (`exec::identify` names them) | They need a model of a whole other processor, as `dosrun/cpu.rs` is for the 8086 but far larger, and they would run many times slower. Most of them also exist for this processor |
| macOS and Android programs | The owner has excluded them for now |
| .NET, Java | Each needs a whole runtime, far larger than a translator. Revisit after 06 and 08, when an existing runtime built for Linux could simply be run |
| 16-bit Windows | Needs 16-bit protected mode inside a 64-bit kernel and a second Windows interface. Low use |
| Graphics cards' 3D, DirectX | Spec 42 draws 3D with the processor. Each maker's 3D hardware is a project of its own; look again when gate 1 has passed |
| Phones, tablets and ARM laptops | One PC family first (decision 12) |
| Swap | 1024 MB is enough for the programs that run. `mem::alloc_user` already refuses politely |

## Keeping this file true

When an item is built, move its line from here to `docs/STATUS.md` under "What has run", with
the program that proved it, and set the spec's status line to `Built` with the commit. When a gate's
check passes, record it as `docs/MAIN_OS.md` says.
