# 46. Brave, the ArtCraft launcher and LibreOffice

**Status:** Not built.
**Needs first:** 06, 07, 10, 19, 26, 27, 30; 40 on a real PC.
**Needed by:** 51, 55, 56, 89, 93, 95, and 47 for editors.

## Why

People live in a browser. The owner chose Brave, built from its source, as the one that comes with
AXIOM, and the ArtCraft launcher from getartcraft.com beside it. LibreOffice stands for documents.
All three are Linux programs with windows, and none has run in AXIOM.

What they need was looked at on this computer's Linux on 2026-12-26, with an empty profile and one
page. **None of this ran inside AXIOM.**

| Program | What was run | Kinds of system call | Of those, refused or unknown in AXIOM |
|---|---|---|---|
| Brave 1.101 (491 MB) | Window, one page, its sandbox **off** | 126 | `capset`, `clone3`, `inotify` (3), `landlock_create_ruleset`, `pkey_alloc`, `pkey_mprotect`, `ptrace`, `recvmmsg`, `rseq`, `rt_sigtimedwait`, `sched_setscheduler`, `shmget`, `shmat`, `shmctl`, `shmdt`, `utimensat` |
| Firefox (332 MB) | No window, one page | 108 | `clone3`, `mincore`, `quotactl`, `rseq`, `sched_getparam`, `sched_getscheduler`, `sched_setscheduler`, `seccomp`, `sendmmsg`, `unshare`, `waitid` |
| LibreOffice | No window, text to PDF | 83 | `clone3`, `lgetxattr`, `rseq` |

Then the programs were run on Linux with the calls AXIOM lacks made to answer error 38 (all but
`sendfile` and `rt_sigtimedwait`, which weren't tried):

- **Brave's window opened with all of them refused except `capset` and `capget`.** With `capset`
  refused it stopped: `GPU process isn't usable. Goodbye.` The sandbox was off in all of these.
- **Firefox's and the ArtCraft launcher's windows opened with all of them refused.**
- Display extensions were switched off one at a time. Brave and Firefox each opened without
  `RENDER`, `RANDR`, `MIT-SHM` or `GLX`, Firefox also without `Composite`, the launcher without
  `GLX`. **Not known:** `SHAPE`, because the test server left it on although told not to, and
  `XFIXES`, because the server crashed without it. Never tried: all of them off at once.
- **Brave with its sandbox on was never followed to the end:** it stopped under the tracing
  program. What the sandbox needs is read from the first calls of that run, from Firefox, and from
  its documentation.

So the missing calls are not the main work. The rest of Linux was still there: the X server,
`/proc`, `/sys`, fonts, D-Bus. What AXIOM answers in those places is.

**One thing is worse than missing.** `prctl` (157) answers 0 to every request in `sys::call`. One
of them switches on a filter for a program's own calls (`seccomp`). A small program that forbids
itself `getppid` this way was run on both: Linux refuses the call afterwards, AXIOM says yes and
allows it. A browser that asks that way has no sandbox and doesn't know.

## In scope

- What these three need from the kernel, the window server and the disk.
- The filter and the separate rooms that Brave's sandbox is made of.
- The recipe that builds Brave from source, and the one for the launcher.
- Both present and ready on a fresh AXIOM; Brave as what opens links.

## Out of scope

- Video decoding by the graphics chip; films that need Widevine. Both are left off.
- Brave's own services: its VPN, wallet and rewards may work or not. Nothing is done for or
  against them.
- Building Brave inside AXIOM. Updating and removing apps: 56. Questions before an app reaches
  files or the camera: 51.

## Design

**Brave runs unchanged, and is built on another computer.** The source is `brave/brave-core`
(Mozilla Public License 2.0), which fetches Chromium. Chromium asks for an x86-64 Linux computer
with at least 8 GB of memory, better more than 16, and 100 GB of disk; a build takes hours.
AXIOM's repository holds only the recipe, the version and the sums.

**What building it ourselves costs. The owner should know this:**

- **Speed of fixes.** Brave brings out security versions about once a week, within about a day of
  Chromium's. Each needs a new build, or people browse with known holes.
- **Services.** A moderator's reply in Brave's forum says that only Brave has the keys used to
  fetch ad-block lists and components, and that without them people "will get ads". Not checked by
  us.
- **The name.** The same reply says that building and passing on is fine if it is clear that it is
  unofficial. Brave's terms say its names and logos may not be used without written consent. Those
  two don't settle it. **Written permission is needed before such a build is given to others.**

Brave's own signed Linux package has fixes at once, the keys and the name. But it isn't what the
owner asked for, and **it can't simply go in an image either**: Brave's terms let a person install
and use it, not pass it on. The way out if Brave says no: the image holds no Brave, and the first
start with a network offers `Get Brave`, which fetches the package from Brave's own address to
that person's computer and checks its signature.

**The launcher is a small Rust program.** It draws by itself (`egui`), needs no browser parts, and
is offered under MIT or Apache 2.0. Its own page calls it early alpha. It installs apps with `apt`
or `dnf` when it finds them, else as a Flatpak, else as an AppImage in `~/Applications`. AXIOM has
the last (spec 19).

**The sandbox must be real or absent, never pretended.** Brave starts without one only if told to,
with a warning. That is used while building the first stages and never in a build given to anyone.

## Where it goes

| File | Change |
|---|---|
| `apps/brave/recipe.toml`, `apps/artcraft-launcher/recipe.toml`, `apps/libreoffice/recipe.toml` | **new**. Version, addresses, sums, licence, files, needs |
| `apps/brave/build.sh` | **new**. Builds in a container on a host; prints the sums |
| `src/apps.rs` | **new**. `cargo run -- --apps`: fetches or finds what the recipes name, checks it, puts it on the disk |
| `system/kernel/src/filter.rs` | **new**. Runs a program's filter over its calls |
| `system/kernel/src/sys.rs` | `prctl` answers truthfully; `seccomp`, `capget`, `capset`, `unshare`, `clone3`, `sendmmsg`, `recvmmsg`, `waitid`, `mincore`, `inotify`, `chroot` |
| `system/kernel/src/task.rs` | A program's filter, its rights, its room |
| `system/kernel/src/fs.rs` | `/proc/self/maps`, `smaps`, `mountinfo`, `/proc/N/task/M/...`, a small `/sys` |
| `system/kernel/src/desktop.rs` | What opens a link and an `.html` file |
| `tests/apps.rs` | **new**. Ignored unless asked for, because of the size |

## Contracts

### `prctl` tells the truth

Known: 1, 2 (signal when the parent ends), 3, 4 (may be looked into), 15, 16 (name), 22 (filter),
23, 24 (rights), 36, 37 (take over children), 38, 39 (no new rights), 47. Each does what it says.
Anything else: 22. **This stage stands alone and should be built at once.**

### The filter (`seccomp`, 317 and `prctl` 22)

- The program gives a list of "classic BPF" instructions; the kernel checks it once (at most 4096,
  jumps only forwards and inside, loads only from the 64-byte description of the call) and runs it
  before each call. Several: all run, the strictest answer wins.
- Answers: allow, an error number, a signal (31) with the call's details, end the thread, end the
  program, and tell a listener (17 means "not offered").
- **All threads at once** (flag 1, `TSYNC`): Firefox asked for it each time, some times with flag
  4 (`SPEC_ALLOW`). 1: every thread of the program gets the filter, or none does and the answer is
  the number of the thread that has another one. 4: accepted, changes nothing. Flags 2 (`LOG`) and
  8 (`NEW_LISTENER`): 22 until something needs them.
- Needs "no new rights" first, or `admin`. Passed on by `fork`, `clone` and `exec`. Never taken
  away.
- The kernel's own numbers (`0xA00B` and on) pass the filter like any other call.

### Rooms (`unshare`, `clone` flags)

User (`0x10000000`), process numbers (`0x20000000`), network (`0x40000000`), and `chroot` inside a
user room. Mount rooms (`0x20000`): 89, stage 2. Other kinds: 22. In a user room a program has all rights over that room and none
outside. Its map of users (`/proc/N/uid_map`) can be written once, with one line for the user who
made it; `/proc/N/gid_map` likewise, after `deny` was written to `/proc/N/setgroups`. A room in a room maps
the numbers of the one round it: `bwrap` makes such a second one. At most 32 deep: 28. A network room starts with nothing in it, not even a way to itself.

### Files these programs read

`/sys/devices/system/cpu/{possible,present,online}`, `/sys/fs/cgroup` absent, `/sys/dev/char` and
`/dev/dri` empty until 84, `/etc/machine-id` made at first start and different for each install,
`/etc/fonts` with AXIOM's own settings, `/usr/share/X11/xkb`, `/usr/share/zoneinfo`,
`/etc/ssl/certs`. D-Bus: a session bus that `dbus-daemon` serves (it has run, see
`docs/STATUS.md`).

### A recipe

```
name = "Brave"            version = "1.102.x"        licence = "MPL-2.0"
source = "https://github.com/brave/brave-core"       tag = "v1.102.x"
built = "unofficial build for AXIOM"
sum = "<SHA-256 of the packed result>"
start = "/apps/brave/brave"          opens = ["http", "https", "html", "pdf"]
needs = ["network", "notices"]       asks = ["camera", "microphone", "screen", "location"]
```

More lines, `assistant`, `reaches`, `sign-in` and `assist-safe`, are for programs that work on a task by themselves: 79.

- `build.sh` takes the tag from the recipe, uses `pnpm run init` and a `Static` or `Release` build
  as Brave's own pages describe, and packs only what is needed to run.
- **Build within 3 days** of each Brave release version. If the newest is older than 14 days:
  `This version of Brave is <n> days old and may have known problems.`
- About says `Brave, unofficial build for AXIOM, version <n>` until permission says otherwise.
- The launcher: its published `linux-x86_64.tar.gz` (25 MB packed in version 0.21.3), checked
  against the release's `SHA256SUMS.txt` **and** its signature, whose key is stored in the recipe.
  If the owner wants it built from source too, `cargo build --locked` at the tag; default: the
  published file.
- The launcher's own update button works until 56 is built. After that the store updates it.

### Two images

`axiom.iso` stays small and is what `save-build.sh` makes. `cargo run -- --iso FILE --apps` makes
the full one, about 550 MB larger before packing, with Brave and the launcher in it. **The full
image never goes in `builds/`**, and isn't given to anyone before Brave's answer. The full one is
what a person who installs AXIOM should get; the small one is for work on AXIOM.

In the image the apps are packed files under `/axiom/with/`. Installing (55) unpacks them to
`/apps` on the Files partition, where they are apps like any other: 56 updates and removes them.
When AXIOM is only being tried, they run from the image.

## Stages

1. **`prctl` answers truthfully.** No other stage or spec needed.
2. **The launcher's window** in AXIOM, with spec 07. The smallest of the three, so the first.
3. **Brave without its sandbox**, from Brave's own package on this computer, only to find what is
   missing. One page from the disk, then the web.
4. **The filter, then rooms.** Brave with its sandbox: `brave://sandbox` says so.
5. **The launcher installs and starts a Craft app** as an AppImage.
6. **LibreOffice** opens, changes and saves a text and a table. Its files open the same on Linux.
7. **The Brave recipe**: built from source, sums recorded, that build used in all tests.
8. **On from the start:** the full image, icons in the menu, links open in Brave.
9. **A day in it:** ten named web pages, a video, a download, 30 tabs, printing to PDF, copy and
   paste with Notes.

## Done when

- Everything in stage 9 works with the sandbox on, for 8 hours, on the reference PC.
- A fresh full image shows Brave and the ArtCraft launcher in the menu, and both open without a
  download.
- PhotoCraft or another Craft app, installed by the launcher inside AXIOM, opens and saves a
  picture.

## Tests

- `prctl_tells_the_truth`: each request, compared with this computer's Linux through a small
  program.
- `filters_hold`: programs that switch on a filter and then try what it forbids, also after `exec`
  and from a second thread; compared with Linux.
- `tests/apps.rs`, with `AXIOM_APPS=1`: each app starts, shows its window, does one thing. Prints
  `SKIPPED: <name>` when the files aren't there.
- `attack`: filters with jumps outside, loads outside, 4097 instructions, a list that changes
  while it is read (41); rooms made 10,000 deep; `uid_map` written twice.

## Open questions

- **Will Brave Software allow a self-built Brave under its name, and give it keys for its lists?**
  Only the owner can ask. Default: build it, call it unofficial, give it to nobody outside the
  project until there is a written yes. If the answer is no: `Get Brave` at the first start, as
  described under Design.
- Where does the build run? GitHub's free runners don't have the disk or the hours. Default: the
  owner's computer, by hand, until there is something better.
- The launcher's paid parts? The apps it installs are free; making pictures with AI in ArtCraft
  uses services that cost money. Default: AXIOM says nothing and pays nothing; the launcher tells
  people itself.
- MIT-SHM makes drawing faster. Default: no at first, since Brave opened without it; look at it
  when measuring stage 9.

## Documents to write from

- `brave/brave-core`, `README.md`, and the pages "Linux Development Environment" and "Brave
  Release Schedule" in `brave/brave-browser`'s wiki. Chromium's "Checking out and building
  Chromium on Linux" and "Linux Sandboxing".
- `storytold/craft-launcher`, `README.md`.
- `man 2 seccomp`, `man 2 prctl`, `man 7 user_namespaces`, `man 7 pid_namespaces`, `man 2 clone`.
- McCanne and Jacobson, "The BSD Packet Filter" (1993), for the instructions.
