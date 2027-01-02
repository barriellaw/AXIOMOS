# 47. AXIOM for developers

**Status:** Not built.
**Needs first:** 04, 06, 24, 40; 46, stage 4, for stage 2 and later; 49, stage 4, for stage 2.

## Why

Techies come first, and they will ask one question: can I do my work here? Today there is no
compiler in AXIOM, no debugger's call (`ptrace` answers 38), and AXIOM itself
can only be built on Linux.

## In scope

- Git, C and Rust compilers, Python and Node, unchanged from Linux.
- Terminal work: `tmux`, `ssh`, `vim`.
- An editor with a window (VS Code or one like it).
- Debugging and measuring programs.
- Containers, by running existing tools.
- Building AXIOM inside AXIOM, and trying it there.

## Out of scope

- Compilers of AXIOM's own for C, Rust and other languages that exist. AXIOM's own language, Nova, has one, in a repository of its own: 119. A package manager: apps come from 56; programmers' tools bring their
  own (`cargo`, `npm`, `pip`).
- Running other whole systems fast (hardware virtualization): 68. Kubernetes. Developing for
  Windows.

## Design

**A normal Linux tree in a folder, not AXIOM pretending to be Debian.** `/linux/<name>/` holds a
small distribution's files, made from its published image. `linux` in the terminal steps into it
with `chroot`, which 89, stage 2, builds: 46 has only an empty root. Compilers and libraries come from there with the distribution's own tools,
and AXIOM's own disk stays clean.

Copying every tool's support files by hand (spec 11) was turned down for this: a compiler has
thousands.

**Building AXIOM in AXIOM is the best test there is.** It uses many programs, much memory and many
small files, and the result can be checked: same bytes as on Linux (62).

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/linux.rs` | **new**. `/axiom/linux`: get, list, enter and remove a tree |
| `system/kernel/src/trace.rs` | **new**. `ptrace`: stop, look, change, go on |
| `system/kernel/src/sys.rs` | `ptrace`; `perf_event_open` for one counter; `mount` of a folder on a folder, `proc` and `tmpfs`; `pivot_root`; watching folders (02, stage 4) |
| `system/kernel/src/fs.rs` | Layers: one folder shown over another (`overlay`) |
| `system/userland/src/bin/shell.rs` | `linux` starts it with the folder the person is in |
| `docs/BUILD_AND_TEST.md` | "Building inside AXIOM" |

## Contracts

- `linux get debian` fetches the published container image over HTTPS, checks its sum against the
  one in AXIOM's own recipe for it (`apps/debian/recipe.toml`, **new**), unpacks to
  `/linux/debian`. `linux` alone enters the last one used. `/home` is the same inside; `/programs`
  is there read-only.
- **Not settled (2026-12-30):** `apt` fetches as a user of its own and `podman` wants a range of users, and 46's rooms know one user. Whoever builds stage 2 adds ranges to the maps there, or says that `apt` runs with its sandbox off.
- Inside, the person is `root` of that room only (46, user rooms). `apt install` works and changes
  nothing outside `/linux/debian`.
- **`ptrace`** requests: trace me, attach, seize, continue, step, look at and change memory and
  registers, hear of calls, signals, clone and exec, detach. Only a program of the same user, and
  never one with more rights; a company may switch it off (61). When it is another program's child
  the first time: allowed; attaching to a running one asks `admin`.
- **Limits a compiler needs:** 65,536 open files for all of AXIOM and 4096 for one program (89 raises both), 32,768
  programs (24 allows one for each MB of memory, at most 4096, so this raises it), files of 4 GB and more in `/tmp`, names of 255 bytes, paths of 4096.
- **Layers** behave as Linux's `overlayfs`, so container tools run unchanged. 73 stands on them
  too.
  - A program in a mount room of its own (`CLONE_NEWNS`: `rooms.rs`, as 89 describes it; whoever is
    first of 47 and 89 builds it so) calls
    `mount("overlay", at, "overlay", 0, "lowerdir=A:B,upperdir=U,workdir=W")`. An empty
    list of mounts is today's behaviour. 93 adds limits and `userxattr`.
  - Looked for in U, then A, then B. Folders show the names of all, U first.
  - **Copied up** to U, with owner, mode, times and attributes, when first opened for writing, or
    when its mode, owner, name or links change. The lower one is never touched. A file number
    opened for reading before that goes on showing the lower file. A shared writable mapping copies
    up at `mmap`.
  - **Deleted:** a character device 0:0 of that name in U. A folder deleted and made again has the
    attribute `trusted.overlay.opaque` = `y`. Both are kept by 40 like any file.
  - Renaming a folder that is also in A or B (not in an assistant's layer: 79) answers 18 (another disk), as Linux does unless told
    otherwise; `mv` then copies.
  - A full U answers 28. U or W inside another layer: 22.
- Speed, measured against the same reference PC running Linux: starting 1000 programs at most 2
  times as long; `git status` in a tree of 50,000 files at most 2 times; a full `cargo build` of
  AXIOM at most 1.5 times.

## Stages

1. **`git`, `vim`, `tmux`, `ssh`** as single programs.
2. **`linux get debian`**, `apt install gcc`, hello world.
3. **Rust:** `cargo build` of a crate with 50 dependencies.
4. **AXIOM in AXIOM:** `cargo build`, then the image compared with one made on Linux. Trying it
   needs QEMU inside AXIOM without KVM: slow, but it works in the same way.
5. **An editor with a window**, its terminal and its search. VS Code is built on the same base as
   Brave, so 46 has done most of it.
6. **`gdb`, `strace`**, and `perf` for one counter.
7. **Containers:** `podman run` without rights: rooms for mounts and names, layers. 73 uses the
   same layers.

## Done when

- A change to AXIOM is written, built, tested and committed on the reference PC without any other
  system.
- A programmer who doesn't work on AXIOM does a week's work in it and lists what was missing.

## Tests

- `git`'s own tests that need no network, run nightly; count what passes, and never let the count
  fall.
- `builds_itself`: ignored unless asked for; nightly.
- `ptrace` compared with Linux by a small program, as `waits` does.
- `attack`: `ptrace` on a program of another user, on the kernel's addresses, on itself; mounts in
  a circle; layers 100 deep.

## Open questions

- Which distribution? Default: Debian stable: small image, signed lists, long support. Others by
  name if their image is in the same form.
- KVM inside AXIOM? Default: 68, and not before gate 1 has passed.

## Documents to write from

- `man 2 ptrace`, `man 2 mount`, `man 7 mount_namespaces`, `man 2 perf_event_open`.
- The OCI Image Format Specification 1.1.
- Debian's page on its container images and on checking its signatures.
