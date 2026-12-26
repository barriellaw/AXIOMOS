# Status

Last checked 2026-12-26. Update this file when something new runs or stops running. Every
"ran" line names a program that actually ran inside AXIOM.

## Verified on 2026-12-26

`cargo test` with `AXIOM_NO_SKIP=1`: 21 passed, 2 ignored (`attack` and `ask`, which run inside
AXIOM), on a host with KVM and on GitHub's runner. The outside-program tests for `windows`,
`dos`, `cxx`, `wasm` and `packages` pass without checking anything until someone adds programs.

## What has run

**Linux, 64-bit, terminal**

- Ran: bash, perl, bc, jq, ripgrep, BusyBox (sh, seq, sort, gzip, md5sum, sha256sum, awk).
- bash, perl, BusyBox, bc, jq and ripgrep are compared with this computer's output on every test
  run.
- Did not run: python3. The disk gets a program's shared libraries but not its other support
  files, such as Python's standard library.

**Windows, 64-bit**

- Console, ran: ripgrep, esbuild (Go), sleigh and decompile (C++, including a caught
  exception), lzfse, a name demangler, and Wine's cmd, findstr, fc, attrib, hostname, whoami.
- Console, help and version only: rustup-init, sqlite3-editor.
- With windows, ran: Wine's Notepad, Clock and Minesweeper; AXIOM's own `clicker.exe`.
- Did not run: signtool (needs MFC), Wine's WordPad (missing window parts), Wine's Task
  Manager (exits with an error), Wine's find (rejects its switch).

**DOS**

- Ran: AXIOM's own `hello-dos.com` and `colours.com`, and `hello-dos` repacked as an `.exe`.
- No third-party DOS program has been tried.

**Devices**

- The kernel lists the devices on the PCI bus and reads, writes and flushes virtio disks. A test
  checks what it wrote from outside, and again after a restart. Tried with and without KVM.
- Tried once by hand: with a disk that can't be read, and with disks that only have the old virtio
  layout, AXIOM says so, starts, and runs a script. A disk that fails writes or flushes gives an
  error, and one that stops answering is given up after 10 seconds. The kernel carried on.
- Not shown: that a flush survives this computer losing power.

**Refused with a reason** (by `exec::identify`): 32-bit Linux and Windows, other processors,
.NET, 16-bit Windows, DOS extenders, macOS, Android, Java, WebAssembly, AppImage, installer
packages, Windows scripts.

## Known gaps

- Files live in memory. The loader reads the disk once at start. The kernel can write to a
  second disk, but nothing saves files there yet.
- No networking, no sound.
- Linux programs cannot open windows.
- One processor. No AVX. No epoll.
- Windows text boxes have no selection, copy, or open and save boxes. The clipboard is per
  program.
- `__CxxFrameHandler3` and `__CxxFrameHandler4` in `winrun/crt.rs` are stubs, so programs that
  need the Visual C++ runtime DLLs for exceptions fail. Statically linked ones work through
  `seh.rs`.
- The clock shows UTC.
- Only QEMU has been tried. A real PC would need a USB keyboard and mouse driver, which does
  not exist. The owner has said a virtual computer is enough for now.
- The kernel's address checks were hardened after one security review and are tested by
  `attack`. That review did not cover every system call. Run trusted programs only.

## What to build next

In the order the last handoff gave, most valuable first. Each has a spec to build from:

1. Files that survive power-off. `docs/specs/05-persistent-files.md`
2. Networking. `docs/specs/06-networking.md`
3. Linux programs with windows. `docs/specs/07-linux-windows.md`
4. 32-bit programs. `docs/specs/08-32-bit.md`
5. `vcruntime140` and `msvcp140` (C++ exceptions through the runtime DLLs).
   `docs/specs/09-vc-runtime.md`
6. Sound. `docs/specs/10-sound.md`

Several of these stand on parts that do not exist yet (sockets, epoll).
`docs/ROADMAP.md` gives the full list of 21 parts, what each needs first, and what was put
off and why. Parts 01 (devices) and 21 (testing and diagnosis) are built. The other
19 are not.

The owner's goal is every kind of program except, for now, macOS and Android. Most of that is
still ahead.

## Loose ends in the repository

- `craft.json` records the stack as "Rust + egui (eframe)". The code uses neither.
- The owner prefers that decisions are made and stated plainly, so that they can be changed,
  over being asked about each one.
