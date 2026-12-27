# 89. Steam and Proton

**Status:** Not built.
**Needs first:** 07, 10, 11, 12, 26, 46 (stage 4); 02 (stage 4), 40, 45, 84, 88, 90 for stage 3 on; 08 for stage 6.
**Needed by:** 91, 93, 94.

## Why

For most people who play on a PC, their games are in Steam. An OS that can't open Steam has no games, whatever else it can do.
Steam has a client for Linux, and Proton, which Valve makes, runs Windows games on Linux. AXIOM runs Linux programs. So the work is to
be a good enough Linux for those two, and no work on DirectX is needed (decision 13).

Looked at on this PC on 2026-12-26, without starting Steam:

- The client has a 64-bit version, `~/.steam/debian-installation/steamrt64/steam`, beside the older one in `ubuntu12_32`. It names only the C library
  as needed and loads the rest, such as `libcef.so` (Chromium), from its own folder. **Not confirmed:** whether the 64-bit one starts alone.
- It starts games in a closed room made by its own copy of bubblewrap (`srt-bwrap` in `pressure-vessel`).
- `bwrap --ro-bind / / --dev /dev --proc /proc --unshare-pid true`, traced here, made 126 calls to `mount`, 2 to `pivot_root`, 2 to `umount2` and 1 to
  `unshare`, with `clone` flags for a user, a mount and a process room. **AXIOM has none of the four calls,** and 46 answers 22 for mount rooms.
- `clone3`, `rseq` and `sched_setscheduler` were asked for too and have no arm. The C library does without the first two.

## In scope

- Mount rooms, so that Steam's own closed room works.
- Installing Steam from Valve, signing in, installing a game, playing it: one made for Linux, then Windows ones through Proton.
- What Proton asks of the kernel beyond the specs named above.
- The Steam overlay, cloud saves and controller settings, as far as they work by themselves.

## Out of scope

- Giving Steam or Proton away with AXIOM. They are fetched from Valve, by the person's press, under Valve's terms.
- Changing either. A game that needs a changed Proton can be given one by the person, in Steam's own way.
- Anti-cheat: 94 and decision 16. Other shops' launchers: by recipe later; Heroic is the first to try.
- Games for virtual reality.

## Design

**Trace first, as 46 did.** Every guess below is checked in stage 1 before code is written.

**Rooms are lists of what lies where.** A program has a table of mounts; `fs::resolve` looks in it at each step. A new room copies the
table. Nothing on the disk changes. This is small, because AXIOM has one tree and few kinds of thing to mount.

**Steam is one app to 51,** and so are its games: they share its folder and start as its children. Splitting them would break the
overlay, cloud saves and controllers. So the question that Steam gets says so.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/rooms.rs` | **new**. The table of mounts. No kernel types; tested on the host |
| `system/kernel/src/fs.rs` | `resolve` goes through it; `/proc/self/mountinfo`, `/proc/self/mounts` |
| `system/kernel/src/sys.rs` | `mount` 165, `umount2` 166, `pivot_root` 155, and the flag `0x20000` in `unshare` and `clone`; what stage 1 finds |
| `system/kernel/src/task.rs` | A program's room |
| `apps/steam/recipe.toml` | **new**. Fetched from Valve; `licence = "Valve's own"`; nothing kept in AXIOM's image |
| `apps/umu/recipe.toml` | **new**. Runs one Windows game with Proton without Steam, for the tests (stage 4) |
| `docs/GAMES.md` | From 94. What was played, when, how |
| `tests/rooms.rs` | **new**. The table, without QEMU |
| `tests/apps.rs` | From 46. Steam's own checks, only when asked for |

## Contracts

### Mount rooms

- Made with `CLONE_NEWNS` in a user room (46), or by an administrator (50). Without either: 1.
- **`mount`:** binding a file or folder, also with everything below it; `tmpfs`; `proc` (shows only the room's own processes); `devpts`; changing one to
  read-only, `nosuid`, `nodev`, `noexec`; and `MS_PRIVATE` and `MS_SLAVE`, which are accepted and mean what is already so, since rooms never
  tell each other. `MS_SHARED`: 22. Any real file system, `overlay`, `mqueue`, `sysfs`: 19; 93 adds `overlay`.
- **Read-only holds by the mount, not by the file:** two ways to the same file can differ. Every call that changes something asks the room,
  also through a folder opened earlier. What was read-only when a room was made can't be made writable from inside: 1.
- **`..`** at a mount's root goes to where it is mounted, and never above the room's root. `pivot_root` as its manual says; the old root is then
  at a place in the new one until `umount2` with `MNT_DETACH`.
- Limits: 4,096 mounts for a room, 1,024 rooms, 32 deep: 28. A mount of a mount of itself doesn't loop: the table is a list, and binding copies the
  part of it below.
- `tmpfs` counts as the memory of the program that made it, half the computer's at most.
- Rooms made for one app can't widen what 51 allows: 51 looks at the real path, after the room.

### Steam in AXIOM

- `apps install steam`: `Steam comes from Valve and isn't part of AXIOM. Valve's terms apply, and Steam sends Valve data about you and your computer.`
  Buttons `Get Steam`, `Cancel`. That second half is there because of promise 1.
- Its permissions at first: `network`, `notices`. The rest is asked for when used. Its question for `files` adds `Games started from Steam will see
  them too.`
- What Steam is told about the computer is true: the kernel's version, the card, the memory. **`/etc/os-release` says AXIOM.** If Steam refuses to
  start for that, say so to Valve and to the person; don't pretend to be another system.
- Its library lies in `~/.local/share/Steam` or on another disk (93).

### What Proton needs

| It | Needs | From |
|---|---|---|
| Wine | Fixed places in memory below 4 GB, `MAP_FIXED_NOREPLACE` (`0x100000`), memory that is set aside but not there yet (`PROT_NONE`, 128 GB of it) | `mem.rs`; count set-aside memory as nothing |
| Wine | The `GS` base changed by the program: `arch_prctl` 0x1001 | Built (158); check with threads |
| Wine | `/dev/ntsync`, else `futex_waitv` | 90 |
| Wine | Signals with the whole state of the processor, AVX's too, that can be changed and gone back to | 12 |
| Games of older make | 32-bit code inside a 64-bit program | 08, stage 6 here |
| DXVK, VKD3D-Proton | Vulkan 1.3 with a list of extensions | 84 to 86. **Not confirmed** which; `vulkaninfo` against DXVK's `README` in stage 1 |
| Some games' copy protection | System calls made by the game itself, sent back to it: `prctl` 59 (`SYSCALL_USER_DISPATCH`) | Here, stage 5 |
| All | 1,048,576 open files allowed, 1,048,576 mappings | Limits in `sys.rs` told truthfully |

## Stages

1. **A trace** of Steam starting, signing in and installing on this PC, and of one Linux and one Proton game. It needs an account: the
   owner signs in or makes one for this; an agent never types a password. Write what is missing into this spec, by number.
2. **Mount rooms.** `bwrap` and `srt-bwrap` run `true`, then BusyBox, as on Linux.
3. **Steam opens** and shows the shop and the library, with its own closed rooms on.
4. **Without Steam:** a free Windows game or a 3D demo through Proton by `umu-launcher`. This finds what Proton lacks with nothing else in the way.
5. **Through Steam:** a Linux game, then a Windows one. An hour each. Sound, controller, overlay, cloud save.
6. **Games of older make** (08).
7. **Twenty named games,** chosen before the first is tried: old and new, large and small, from what people play most. Each gets its row in
   `docs/GAMES.md`, also when it fails.

## Done when

- Someone who knows Steam, and not AXIOM, installs it, signs in and plays a game within 20 minutes, without help.
- Twenty named games for an hour each on one real PC; at least 18 without any change by hand.
- Steam's own update installs itself, and Steam still starts.

## Tests

- `tests/rooms.rs`: random orders of mounting, binding, changing and turning over, against Linux's answers recorded once.
- `a_closed_room_holds`: a program in `bwrap` tries every call that writes, on a path that is read-only there, also through `/proc/self/fd` and a folder
  opened before.
- With `AXIOM_APPS=1`: Steam's window opens as far as the sign-in, without an account.
- `attack`: `mount` with kernel addresses, 4,097 mounts, a room 33 deep, `..` out of the new root, `pivot_root` on a file, making a read-only place
  writable, a folder opened outside and used inside.
- **By hand, on a real PC. Not run yet.** Stage 7.

## Open questions

- **Does Valve mind?** Steam's terms are for its users, and nothing here changes its files. Default: go on, and have the owner write to Valve before
  AXIOM names Steam in public.
- **Does the client still need 32-bit code?** Default: assume no, because of the 64-bit one; stage 1 answers it. If yes, 08 moves to "Needs first" and
  the roadmap says so.
- **Fossilize and shader files fill the disk?** Default: as Steam sets it; 93 shows the size and can delete them.

## Documents to write from

- `man 2 mount`, `man 2 pivot_root`, `man 7 mount_namespaces`, `man 2 prctl`, "Syscall User Dispatch" on docs.kernel.org.
- `docs/` in Valve's `steam-runtime-tools`, above all `container-runtime.md` in `pressure-vessel`; Proton's `README.md` and `docs/`; DXVK's and
  VKD3D-Proton's `README.md`. Read for what they need; no code is copied.
- Valve's page "Proton" for makers of games, partner.steamgames.com.
