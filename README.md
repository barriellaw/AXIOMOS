# AXIOM OS

An operating system written from scratch in Rust, with its own boot loader and its own kernel. Its goal is to run programs made for other systems. Today that means many terminal programs for Linux, Windows and DOS, and simple Windows programs with a window. It runs in a virtual computer, not on a real PC yet. The aim is a main operating system that anyone can trust, from beginners to large companies, and one that people who play games choose. No game has been played in it yet, and 3D doesn't work; `docs/MAIN_OS.md` says what is still missing.

To try it without building anything, download the latest build from [getaxiomos.org](https://getaxiomos.org).

## Start it

You need Rust, a C compiler, QEMU for x86-64 and its OVMF firmware. Then:

```
cargo run
```

A window opens with AXIOM's desktop. To add a program, copy it into `programs/` and start AXIOM again.

## Saved builds

`builds/` holds finished versions as ISO files, each with a description of what changed. The newest one is recommended; `builds/README.md` names it and says how to start it without Rust.

`./save-build.sh` makes the next one from the last commit. It runs every test and starts AXIOM from the new file before saving it, and leaves committing it to you.

## What runs

| Made for | Runs now | Not yet |
|---|---|---|
| Linux (64-bit) | Terminal programs, including ones that use shared libraries, threads and the Internet; simple programs with windows (X11), and a few made with Qt and GTK, such as the calculator `kcalc` | Large apps with windows, sound of programs that know only PulseAudio |
| Windows (64-bit) | Many terminal programs; small programs with windows, menus and dialog boxes | Large apps, installers, .NET, 32-bit, the sound of most games, programs that need the Visual C++ add-on files |
| DOS | 16-bit .com and .exe programs, text and 320x200 pictures | Programs that need a 386 or more memory than the first PCs had |
| macOS, Android | Nothing | Planned for later |

AXIOM usually says why when it can't run a file. 

## Your files

What you make, change or delete in AXIOM is still so the next time you start it. It is kept in `axiom-data.img`, next to this file. That file isn't encrypted.

- Turn AXIOM off from its own menu. Closing the window is like pulling the plug: changes from the last 30 seconds may be lost.
- If AXIOM doesn't start properly, press Shift for a safe start, or Escape for a menu, when it says `Hold Shift for a safe start`. You have one second. Shift doesn't count if you held it before that, so let go and press it again. After three failed starts the menu comes by itself. A safe start leaves the network off and keeps your files.
- To start over, delete `axiom-data.img`. `cargo run -- --no-data` starts AXIOM once without keeping anything.
- `cargo run -- --data FILE` keeps the files somewhere else.

## The Internet

AXIOM is on the Internet when you start it with `cargo run`. Programs in AXIOM can then also reach your home network and services on this computer itself, so run programs you trust, or start AXIOM with `cargo run -- --no-net`. Nothing outside AXIOM can connect to programs in it.

## How it works

- `system/loader`: starts from the PC's firmware and loads the kernel.
- `system/kernel`: memory, programs, files, keyboard, mouse, screen and desktop. Programs talk to it the way Linux programs talk to Linux, so those run directly.
- `system/userland/src/bin/winrun`: loads Windows programs and answers their Windows calls.
- `system/userland/src/bin/xserver`: shows the windows of Linux programs.
- `system/userland/src/bin/dosrun`: models the first PC's processor and answers DOS calls.
- `system/samples`, `system/dos`: small Windows and DOS programs to try.
- `src`: packs everything into a disk image and opens the virtual computer.

If this computer has BusyBox, a copy of it goes onto AXIOM's disk for the usual Linux commands.

## Working on it

`AGENTS.md` has the instructions for coding agents, and `docs/` explains how AXIOM is built, tested and extended.

## Check it

```
cargo test
```

This starts AXIOM in the background, runs programs of each kind inside it and compares the results. If a Windows program won't start, run it from the terminal after `export AXIOM_TRACE=1` to see which functions it asked for. For a Linux program, `export AXIOM_TRACE=calls` and then `busybox dmesg` show every request it made and the answer. `cargo run -- --disk axiom.img` only writes the disk image.
