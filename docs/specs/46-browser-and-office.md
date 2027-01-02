# 46. Brave, the ArtCraft launcher and LibreOffice

**Status:** Stage 1 built 2026-12-30 (`eae3b97`, `f6dcf40`): `prctl` does what it says or is refused. Stage 2 built 2026-12-30 (`cd8f6c3`, `cca8744` and the commit after it): the ArtCraft launcher's window opens, and typing finds an app. Stage 3 built 2026-12-30 (`98f06e7` and the commits after it): Brave shows pages from the disk and the web, with its sandbox off. Stage 4a built 2026-12-30 (`8196560` and the commits after it): a program can put filters over its own calls. Stage 4b built 2026-12-30 (`9ec1754` and the commits after it): rooms, and Brave with its sandbox on. Stage 5 built 2026-12-30 (`5d2c449` and the commits after it): the launcher installs AniCraft, which opens and saves a picture. Stage 6 built 2026-12-31 (`73ba195` and the commits after it): LibreOffice opens, changes and saves a text and a table. Stage 7 built 2026-12-31 (`dd8226a` and the commits after it): Brave from its source, brought along with `--apps`. Stage 8 built 2027-01-01 (`16e0b35` and the commits after it): both apps in the menu, links and pages open in Brave, and an image with all of it. **Brave was taken out again on 2027-01-01 (`b604829`), until Brave Software has said yes:** see "Putting Brave back". Since the same day AXIOM offers at its first start to fetch Brave's own build from its makers (`58bd413` and the commits after it): see "Get Brave". What stages 7 and 8 say of Brave below is how it was built and how it returns. Stage 9 works in QEMU, measured there on 2027-01-01 and 2027-01-02, except that in eight hours too much memory goes, which waits for 40, and that the film passes on a fast core only. On the reference PC: not run, waits for 40 and for drivers.
**Needs first:** 06, 07, 10, 19, 26, 27, 30; 40 on a real PC. Stage 1 needs none of them.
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
  `GLX`. **Not known then:** `SHAPE`, because the test server left it on although told not to, and
  `XFIXES`, because the server crashed without it. Never tried: all of them off at once.
- **Brave with its sandbox on was never followed to the end:** it stopped under the tracing
  program. What the sandbox needs is read from the first calls of that run, from Firefox, and from
  its documentation.

So the missing calls are not the main work. The rest of Linux was still there: the X server,
`/proc`, `/sys`, fonts, D-Bus. What AXIOM answers in those places is.

**One thing was worse than missing,** and is mended (stage 1): `prctl` (157) answered 0 to every request. One
of them switches on a filter for a program's own calls (`seccomp`). A small program that forbade
itself `getppid` this way was run on both on 2026-12-26: Linux refused the call afterwards, AXIOM said yes and
allowed it. A browser that asked that way had no sandbox and didn't know. Now it is told that there are no filters.

## In scope

- What these three need from the kernel, the window server and the disk.
- The filter and the separate rooms that Brave's sandbox is made of.
- The recipe that builds Brave from source, and the one for the launcher.
- The launcher present and ready on a full AXIOM, Brave offered at the first start; Brave as what opens links.

## Out of scope

- Video decoding by the graphics chip; films that need Widevine. Both are left off.
- Brave's own services: its VPN, wallet and rewards may work or not. Nothing is done for or
  against them.
- Building Brave inside AXIOM. Updating and removing apps: 56. Questions before an app reaches
  files or the camera: 51.

## Design

**Brave runs almost unchanged (stage 7 says what is), and is built on another computer.** The source is `brave/brave-core`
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
and use it, not pass it on. The way out until Brave says yes, and if it says no: the image holds no
Brave, and the first start offers to fetch the package from Brave's own address to that person's
computer, with its signature checked ("Get Brave" below).

**The launcher is a small Rust program.** It draws by itself (`egui`), needs no browser parts, and
is offered under MIT or Apache 2.0. Its own page calls it early alpha. It installs apps with `apt`
or `dnf` when it finds them, else as a Flatpak, else as an AppImage in `~/Applications`. AXIOM has
the last (spec 19).

**The sandbox must be real or absent, never pretended.** Brave starts without one only if told to,
with a warning. That is used while building the first stages and never in a build given to anyone.

## Where it goes

| File | Change |
|---|---|
| `apps/brave/recipe.toml`; stage 8: `apps/artcraft-launcher/recipe.toml`; 56: `apps/libreoffice/recipe.toml` | **new**. Version, addresses, sums, licence, files, needs |
| `apps/brave/{build.sh,Containerfile,unofficial.patch}` | **new**, stage 7. Builds in a container on a host; prints the sum |
| `src/apps.rs`, `src/main.rs` | Stage 7, **new**. `cargo run -- --apps`: finds what the recipes name, checks it, puts it on the disk |
| `system/userland/src/bin/{seals,hello-x}.rs`, `winrun/kernel.rs`, `src/image.rs` | Stage 3: what tests use, the first thread that ends, the libraries |
| `system/userland/src/bin/xserver/{tree,xi,main}.rs` | Stage 3: a program of several processes, XInput 2.2, the first list of devices |
| `system/userland/src/bin/xserver/{xkb,randr,present}.rs` | **new**, stage 2. The keyboard, the screen and a window's size as newer programs ask for them |
| `src/image.rs` | `add_libraries`: what programs made with winit load by name; stage 5: `libasound.so.2` for one that starts AppImages |
| `system/userland/src/bin/file-box/{main,ask}.rs` | **new**, stage 5. AXIOM's answer to `zenity` |
| `system/userland/src/bin/unpack/main.rs` | Stage 5: says in a window why an AppImage can't start |
| `system/kernel/src/{sys,task}.rs`, `system/userland/src/lib.rs`, `system/userland/src/bin/xserver/{main,tree}.rs` | Stage 5: `WIN_FOR`, `MESSAGE`'s limits, who started a program |
| `src/image.rs` | Stage 6: tables for GTK and the usual typefaces |
| `system/userland/src/bin/xserver/{tree,main}.rs`, `system/kernel/src/{desktop,sys}.rs`, `docs/ARCHITECTURE.md` | Stage 6: a window fits the screen; `SCREEN` with 1, `WIN_SIZE` moves |
| `build.rs`, `docs/ARCHITECTURE.md` | Stage 5: `/axiom/file-box` and its other name; the table of calls |
| `system/kernel/src/filter.rs` | **new**, 4a. Checks a filter's list and runs it. Imports nothing |
| `system/kernel/src/{signal,sock,exec,main}.rs`, `net/` | 4a: signal 31. 4b: numbers and users as the reader sees them, each room's own network |
| `system/userland/src/bin/as-person.rs` | **new**, 4b. Starts a program as user 1000 of a user room, until 50 |
| `system/kernel/src/sys.rs` | `prctl` answers truthfully; `seccomp`, `capget`, `capset`, `unshare`, `chroot` |
| `system/kernel/src/task.rs` | A program's filter, its rights, its room |
| `system/kernel/src/fs.rs` | `/proc/self/maps`, `smaps`, `mountinfo`, `/proc/N/task/M/...`, a small `/sys` |
| `system/kernel/src/desktop.rs` | Stage 5: whose window it is, and who asks in the box. Stage 8: apps in the menu, with their icons; an `.html` file goes to `/axiom/open` |
| `system/apps.rs` | **new**, stage 8. Reads what the desktop is told about an app. Imports nothing. In the workshop, the kernel and `open` |
| `system/userland/src/bin/open/{main,what}.rs` | **new**, stage 8. `/axiom/open`, also `/usr/local/bin/xdg-open`: what opens a link and a page from the disk. `what.rs` makes no system calls |
| `apps/artcraft-launcher/{get.sh,release-signing-key.asc}` | **new**, stage 8. Gets the published file and checks it |
| `src/{apps,lib,main}.rs`, `build.rs` | Stage 8: `.tar.gz`, `icon`, `person`, `signed-by`; `--iso` with `--apps`; memory for `--cd` |
| `tests/apps.rs` | **new**, stage 7. Recipes and packed files, also damaged ones, without QEMU |

## Contracts

### `prctl` tells the truth

As `man 2 prctl` says, for a program without special rights. Looked at on Linux 7.0 on 2026-12-30. The request is an `int`, what comes with it 64 bits wide.
Arguments that a request doesn't use are looked at only by 38, 39 and 47: programs leave rubbish in the others.

| Request | Answer | Belongs to; what `fork`, a new thread and `exec` do with it |
|---|---|---|
| 1, 2: a signal when the parent ends | 0 (none) to 64, else 22 | thread; 0, 0, kept |
| 3, 4: may be looked into | 1 at first. 4 takes 0 and 1, else 22 | memory, so a `vfork` child changes it for both; kept, the same, 1 |
| 7, 8: keep rights when the user changes | 8 takes 0 and 1, else 22 | thread; kept, kept, 0 |
| 15, 16: name | At most 15 bytes, any but 0; the rest is cut. A bad address: 14, and the name stays. 16 writes 16 bytes | thread; the calling thread's, the same, the last part of the path that was asked for |
| 21, 22: filter | See stage 4a. Browsers ask with a bad address, and take 14 for "there are filters" | |
| 23, 24: rights it may ever have | 23: 0 for 0 to 40, else 22: programs count the rights until they are refused. 24: error 1, always | |
| 27, 28: bits about rights | 27: 16 when 8 is on, else 0. 28: error 1 | |
| 36, 37: take over children | 36: anything but 0 is on | program; off, the same, kept |
| 38, 39: no new rights | 38: only (1, 0, 0, 0), else 22. Never taken back | thread; kept, kept, kept |
| 47: rights that stay | The last two not 0: 22. 1 and 3: 0 for 0 to 40, else 22. 2: error 1 for these. 4, with 0 behind it: 0. Others: 22 | |

Anything else: 22 for now, also where Linux answers something, such as 13 and 14 (how time is counted), 30 (how late a timer may be), 33 and 34 (broken memory) and 41 and 42 (large pages): a no that is true. `ping` and `setpriv` end when 8 is refused, `bwrap` when 38 is, Perl when 15 is.

**The signal (1)** comes when the *thread* that made the program ends, not only when the parent does. Another living thread of the parent then
counts as its maker. When all end at once, it comes once. It goes to the whole program, once for each number that its threads asked for, with code 0 and the parent's number.
Linux sends one for each thread; from 32 on they all arrive there, but AXIOM keeps only one of a number (24).
It stays asked for: it comes again when the one that took it over ends. Asked for too late, it never comes.

**Children (36)** go to the nearest living ancestor of the one that ended that asked for it; without one they have no parent (0; Linux has 1 there, which
is a gap). Those that have already ended go too: the new parent gets signal 17 for them and can wait for them, and when it ignores 17 they are gone. Who takes over is found
once for each program that ends, and no signal is sent while the table of programs is walked. The new parent of a stopped group can still let it go on.
Thousands of programs or threads can end in one round, and nobody else has a turn until it is over: what is done at one end is a few walks through all programs, never one for each child, group or thread; only the first 18 that a program gets looks through all threads.

**The name** shows in `/proc/N/comm`, `stat` and `status`, and nowhere else: windows, messages and the log go by the program's file, or a program could call itself something else in
AXIOM's own words. It is the main thread's, also after that thread or the program has ended. In `status` a line end is `\n` and `\` is `\\`, or a name could be a line of its own there. It needn't be text: cut at
15 bytes, a letter can be cut in half. Who reads these files reads bytes.

**4 with 0** promises that nobody attaches to the program and that its memory isn't written to a file when it breaks. AXIOM does neither for anybody. Linux also hides `maps`, `fd`, `exe`
and `cwd` in `/proc` from other people's programs, but not from user 0, and that is everybody here until 50.

### The launcher's window (stage 2)

Version 0.21.3 was started in AXIOM on 2026-12-30, with its libraries put there by hand: it ran until it asked for `RANDR`, and ended. What it asks
of an X server was recorded on Linux then, and also what `kcalc`, `kdialog`, `zenity` and `yad` ask when a server has more than AXIOM's: `XKEYBOARD`, `RANDR` and `Present`
are what is missing. `Present` nobody looks for first: Mesa's Vulkan asks it for every window, and libxcb ends the connection of whoever asks for an extension that isn't there. It draws with Vulkan, by the processor (Mesa's `lvp`), and shows its pictures with `PutImage` when there is no `MIT-SHM`. Without D-Bus it goes on.

**Once there is `XKEYBOARD`, every program uses it,** also those that work today. Its signs come from `keys::sign`, as the core's do, and what Caps Lock does comes from
`keys::gives`. The core's own rule for Caps Lock can't say that: by it, `é` on a French keyboard became `É`, so programs come closer to the rest of AXIOM with the extension.

Numbers, which 84 continues: requests `RANDR` 131, `XKEYBOARD` 132, `Present` 133; events from 85 (`XKEYBOARD`) and 89 (`RANDR`, never sent); errors 137 (no such keyboard) and 140 to 143 (`RANDR`). Unused fields hold rubbish and aren't checked.

`XKEYBOARD` 1.0 (`xkb.rs`), for the one keyboard. 3 and 0x100 ("the keyboard, whichever it is", which most programs send) both mean it; answers and events say 3, and any other number is its
error (`Keyboard`). Requests:

| Request | Answer |
|---|---|
| 0 `UseExtension` | Yes for version 1, whatever comes behind it |
| 1 `SelectEvents` | Kept: new keyboard, map and state, each with its details. The other kinds are read past, for they never happen |
| 3 `Bell` | Nothing sounds, as with the core one |
| 4 `GetState` | Shift keys and Caps Lock as this program was last told, buttons as `QueryPointer` tells them; group 1 always |
| 5, 7 (pressing shift keys, how keys repeat) | Taken, logged once, and nothing done, as with the core's: most programs end at any error |
| 9, 11, 14, 16, 18, 20 (another keyboard map) | `Access`: it would change the keyboard for all |
| 23 `GetKbdByName` | Nothing found and nothing loaded, without an error: its answer has room for that |
| 6 `GetControls` | One group; repeating on, after 500 ms, every 33 ms |
| 8 `GetMap` | Kinds of key, signs, shift keys and the names behind them (`Alt` is Mod1, `LevelThree` is Mod5), only the parts and keys asked for. No actions, no behaviours. A part that was asked for is marked as there, also when it is empty: libraries give up otherwise |
| 10 `GetCompatMap` | One rule, for Caps Lock, that does nothing: libX11 fails at none |
| 12, 13, 15 (lamps) | One lamp, `Caps Lock` |
| 17 `GetNames` | `evdev`'s names of keys, which toolkits know, and the layout's as the group's |
| 19 `GetGeometry` | There is none |
| 21 `PerClientFlags` | A key that is held comes as presses only (1), which is so already and can't be turned off |
| 24 `GetDeviceInfo` | Its number, 3, and its name |
| Any other | `Request` |

- A key has one, two or four signs. Right Alt is `ISO_Level3_Shift` on Mod5 where the layout has a third level. Core requests go on saying `Mode_switch` to all, and XInput's group is 0 for programs that asked for the extension.
- **Kinds of key:** `ONE_LEVEL`, `TWO_LEVEL`, `ALPHABETIC` and `KEYPAD` first, because libraries know these by their place, then AXIOM's own for four signs. Caps Lock works on the keys on which it does in `keys::gives`. Where it doesn't, and a sign has any capital
  (`é`, `ù`, also `µ`), the kind names Lock and leads nowhere with it: libraries make the capital themselves otherwise.
- **Names** in an answer are the server's own from then on, also when a program made them first. Otherwise they would go with that program, and their numbers to somebody else's.
- Events: number 85, the kind in the second byte. State goes to a program only while it has the keyboard, and when it gets it: after a shift key's own event, before any other key's, and only when it is something new.
  With another layout: a new keyboard and a new map to those that chose them; the core's event to all.

`RANDR` 1.5 (`randr.rs`): one screen, one output called `AXIOM`, one mode of the desktop's size at 60 pictures a second. Requests 0, 4 to 6, 8 to 11, 15, 20, 22, 23, 25, 27, 28, 31, 32 and 42 answer. What would change the
screen is "failed" where the answer has room for that (2, 21, 29), taken without doing it for brightness and the first screen (24, 30), and else `Access` (7, 12 to 14, 16 to 19, 26, 43, 44). Any other number is `Request`. Millimetres are those of 96 dots an inch. Nothing ever changes, so no events. The screen's size stays the one it started with.

`Present` 1.0 (`present.rs`): its version (0), what it can do for a window (4: nothing special), and news of a window's size (3), for at most 64 windows of a program, only its own. Pictures come with `PutImage`; showing one through `Present` (1) and waiting for a moment (2) are `Request`
until 84 adds them.

**The libraries.** A program that carries the name `libxkbcommon-x11.so.0` in it, but in no list, opens its windows as this one does: winit, which most window programs written in Rust use. `add_libraries` then puts beside it
`libX11.so.6`, `libX11-xcb.so.1`, `libXcursor.so.1`, `libXi.so.6`, `libxkbcommon.so.0`, `libxkbcommon-x11.so.0`, and, where it also has `vkGetInstanceProcAddr` in it, `libvulkan.so.1`, `libvulkan_lvp.so` and its file in `/usr/share/vulkan/icd.d`
(the library's own name isn't in the launcher in one piece). Wherever `libxkbcommon.so.0` goes, the folder `/usr/share/X11/xkb` goes too, with one small file: the library doesn't start without it and reads nothing there. That makes the start-up disk about 200 MB
larger, most of it LLVM, and only when such a program is on it.

**Waiting for a time far ahead.** Mesa waits for the next picture until a time that is nearly 300 years ahead. A time that a program gives is never allowed to run over in the kernel, or it is over at once.

**Known and left:** the launcher brings its own title bar and gets AXIOM's too; a window higher than what is free ended behind the taskbar until stage 6; a click carries no shift keys, so the program that gets the keyboard by one hears first of those at the last key, and of the right ones before the next.

**Done when** the window shows its list of apps as on Linux, a click and a word typed into its search box do what they do there, also on a German keyboard, and closing it ends it with 0.

### Brave's window (stage 3)

Brave 1.101.68, from its package on this computer, was started in AXIOM on 2026-12-30 with a draft of what follows, its sandbox off. A page from the disk was there after 2.3 seconds (1.8 as it is built); a click and
a typed word did what they should; `https://example.com` came too. With 1 GB of memory, the processor alone drawing, and none of the things in the list at the end. What it can't do without:

**Memory with seals.** `memfd_create` (319) takes 1 (closed by `exec`), 2 (seals allowed), 8 (never a program; seals allowed too) and 16 (may be one), 8 and 16 not together. Any other bit: 22, also 4, which asks for large
pages. The name is read (14; 22 when longer than 249 bytes) and kept nowhere. Its mode is 0777, or 0666 with 8. `fcntl` 1033 adds seals and 1034 tells them, for such memory only: 22 for everything else, also for an ordinary file that programs share.

| Seal | From then on, error 1 for |
|---|---|
| 1 | any new seal. There from the start unless 2 or 8 was asked for |
| 2 | making it shorter |
| 4 | making it longer, also by writing: the whole pages of a write that lie before the end still go in, and 1 comes when there are none. `fallocate` past the end gets 1 also where it would change no length (mode 1) |
| 8 | writing, clearing, and a new shared place in memory that can be written. Its length may still change. It can't be added (16, busy) while any program has a shared place that it may write to, also one that is only read now but was made through a number opened for writing |
| 16 | the same, but the places that are there go on, and one of them that is only read now can still be made writable |
| 32 | changing whether it is a program (`fchmod`). There from the start with 8. Added to memory that is one, it means 2, 4, 8 and 16 too: all of them or none, so 16 (busy) counts here as well |

Adding needs a number opened for writing (1, asked first of all), and other bits are 22. A shared place made after seal 8 or 16 can never be made writable (`mprotect`: 13), and doesn't count as busy. A seal is never taken away. Between programs that
share memory this is a promise: whoever checks it and then reads twice relies on it. So every way to a file's bytes goes past the seals, before it changes anything: `write_at`, `truncate`, `zero` and `replace` in `fs.rs`, `fallocate` in `sys.rs`, and the pages.
Who has a place is found by looking through the places of all programs, which `/proc` did at every look until now.

**A number opened again.** Opening `/proc/self/fd/N`, `/proc/<own number>/fd/N`, `/dev/fd/N`, `/dev/stdin`, `/dev/stdout` or `/dev/stderr` gives a file or a folder a new opening, with the rights asked for, at its beginning, as Linux does. Until now the first and the third were
the same opening, with the old rights: Brave asks this way for one that can only read, looks, and stops. The last three led to whichever program had looked at `/proc` last, and `echo x > /dev/stdout` into a pipe replaced that name with a file, for everybody. The same holds when a person's own link leads to one of these names, so they are looked for each time a link was followed (`walk` in `fs.rs`). What isn't a file (a pipe, a terminal, a
socket) stays the same opening. The flags count as in any `open`: a file isn't a folder (20), a folder isn't written (21), no link followed (40), nothing there before (17), emptied when asked. The new opening keeps the old one's path, by which `mmap` knows what is kept on a disk.
A number that isn't open is 2, and nothing is made in its place. It is written in one way only, and so is the program's own: no zeros before it, no sign, and none above 32 bits.
Whoever makes a file through a link that leads nowhere gets the file that the link names; until now the link itself was replaced. With "only something new" (0o300) a link is 17, wherever it leads.
**So a number that can only read protects nothing:** whoever has it can open it again for writing, here as on Linux. Only seals do.

**A program's threads.** `/proc/N/task/M` with `comm`, `stat` and `status` (with `Tgid` and `NSpid`), for each thread M that hasn't ended. The folder `task` counts as many links as threads and two more (`stat`, or `fstat` on it), by which programs find out whether they have only one.
A folder held open shows what was there when it was opened, also its count of links, however often somebody looks at `/proc` meanwhile. Writing there is refused (13): it would be lost, and `pthread_setname_np` would say that it had worked. Error 12 when there isn't memory for the list.
`/proc` is made anew at each look. From now on a look fills only the folder of the program it leads to, `task` only when it leads there, and of the threads only the one it leads to. When a link in `/proc` leads on to another program or to threads (`/proc/self/fd/N/stat`, `/proc/N/cwd/…`), it is filled again for those. Before, each look cost everything about all programs.
Windows programs whose first thread ends (`ExitThread`) waited for this folder to have one thread, and ended at once as there was none. `winrun` counts the program's own threads now: the one that plays a sound isn't one, nor is the one behind an open sound device.

**The window server.**

- XInput gives the lower of the version asked for and 2.2. What is new there is touch screens and turning wheels smoothly, and no device here has either, which its lists say. Brave takes no mouse events at all below 2.2. A touch that is waited for (kind 4) is taken and never begins.
- **From 2.1 on, Qt 5 turns the wheel only for a device of the kind "slave pointer".** So there is a third one: 4, the mouse, with the pointer's five buttons and two directions. Every event of the pointer says that it comes from it. Events may be chosen for it, but what happens is told as the pointer's (2) alone.
- The first version's list of devices names 2 and 3, without saying what they can do. Brave ends when it is empty.
- **A program can be several processes,** and a browser draws from one of its own. So 07's rule, that programs can't reach each other, gets one exception: a connection may *look at the size of* and *draw in* a window of its own process or of one that started it, up to 15 back.
  That is `GetGeometry`, `GetWindowAttributes`, `QueryTree` (without what lies in it), `CreateGC`, and as the place drawn **on**: `CopyArea`, `CopyPlane`, 64 to 72 and 74 to 77. `ChangeWindowAttributes` is taken when it asks for nothing but to hear of the window's size, and nothing is told.
  Everything else stays refused as if the window weren't there: `GetImage` (73), copying *from* it, a picture made for it (53), its keys, its properties, other windows made in it, changing or closing it. The other way round nothing is allowed: a browser can't draw in what it started, nor two programs that one shell started in each other.
  So a program that a browser starts can draw over the browser's window, as it could end it. It can't read it.
- Drawing after the window has gone is error 9, as on every X server. Whoever draws from another process has to expect that anyway.
- Which process a connection is comes from the kernel (`SO_PEERCRED`), and who started it from `/proc/N/stat`, read from the last `)` on, because a program chooses what is before it. It is asked once for a connection, when it first names a window of another one. If one in between had ended by then, the line ends there: orphans get another parent.
  Numbers of processes are never given out again, so the answer stays right. The core asks `Desktop` for it.

**The libraries.** Whatever has `libnss3.so` in its list gets `libsoftokn3.so`, `libfreebl3.so`, `libfreeblpriv3.so` and `libnssckbi.so` beside it: it loads them by name, and without them no secure connection comes about.

**Asked for, missing, and not needed for this** (so later stages and other specs know):

| Missing | What Brave does then |
|---|---|
| A shared place in memory for writing, of a file that is kept (error 19) | Has no store on the disk for what it fetched: everything is fetched again |
| `inotify` (253), `mincore` (27), `clone3` (435), `rseq` (334), `pkey_alloc` (330), `landlock` (444), `recvmmsg` (299), `name_to_handle_at` (303), `sched_*` (143, 145), `readahead`-like calls | Goes another way. `mincore` is asked for hundreds of times |
| `ptrace` (101) | Can't report its own crashes |
| `/proc/N/oom_score_adj`, `/sys`, netlink sockets, D-Bus, `udev` | Says so in its messages |
| The extensions `GLX`, `DRI3`, `RENDER`, `MIT-SHM`, `SYNC`, `SHAPE`, `XTEST`, `MIT-SCREEN-SAVER`, all at once | Draws by the processor, with `PutImage` |
| Letters beyond DejaVu's | Chinese and the like are boxes |

Its sandbox is off in all of this, so **this isn't a browser for anybody yet**, and it says so itself under its address line. Nothing in AXIOM offers it.

**Done when** Brave shows a page from the disk whose script runs, does what the page says at a click and at a typed word, follows a link to a page from a server, and ends with 0 when its window is closed; and, by hand, a page from a real secure website.

### The filter (stage 4a: `seccomp` 317, `prctl` 21 and 22)

A program gives a list of "classic BPF" instructions, and the kernel runs it before each of the program's calls. Everything here was asked of Linux 7.0 on 2026-12-30
unless it says "AXIOM's own".

- **The number of a call is 32 bits** (`eax`), cut once at the entry, and that one value goes to the filter, the trace, the call and a new start of it. Until now all 64 counted: a filter would have seen another call than the one that was made.
- **The filter comes before anything else about a call,** also `rt_sigreturn` and `exit`, and before its arguments are looked at. A call that is started anew after a signal goes through it again, with its own number (AXIOM's own: Linux shows 219). All of AXIOM's own numbers pass it too, from `0xA000` on.
- **The list is copied into the kernel once; the copy is checked and kept.** 1 to 4096 instructions, jumps only forwards and inside, the last one a `return`, no cell read that nobody wrote. Loads only from the 64 bytes about the call (number, `0xC000003E`, address behind the call, six arguments), 4 bytes at an offset that 4 divides.
  Codes taken, all others 22: `00 01 02 03 04 05 06 07 0c 14 15 16 1c 1d 20 24 25 2c 2d 34 35 3c 3d 44 45 4c 4d 54 5c 60 61 64 6c 74 7c 80 81 84 87 a4 ac`. `80` and `81` give 64. A constant 0 to divide by, a shift by 32 or more, a cell above 15: 22. Dividing by X = 0 while it runs: the answer is 0, the end of the thread.
- **Errors, in this order:** operation or flags 22; address of the description 14; length 22; no "no new rights" 13; address of the list 22 when it is null, else 14; the list 22; no room 12. So `prctl(22, 2, 0)` and `seccomp(1, 0, 0)` are 14 whatever else is true: programs take that for "there are filters".
  **13 for everybody without `prctl` 38 until 50:** every program is user 0, and "the administrator may" would switch the rule off.
- **All lists run, the strictest answer wins:** end the program, end the thread, signal, error, listener, tracer, log, allow. Of equals the newest list's number counts. An answer that nobody knows ends the program.

| Answer | What happens |
|---|---|
| End the program; end the thread | As if by signal 31. When it was the last thread, the program ended by 31 |
| Signal | Signal 31 with code 1; the lower 16 bits as its error; the address behind the call; the number and `0xC000003E`. In the registers that the handler gets, `rax` holds the number, and what it leaves there is the call's answer. Blocked or without a handler, also ignored: it ends the program |
| Error | The lower 16 bits, at most 4095. 0: the call isn't made and answers 0 |
| Listener, tracer | 38: there is neither |
| Log | Allowed |

- **`seccomp` operation 1** takes the flags 1 (`TSYNC`: all threads of the program at once), 4 (changes nothing) and 16 (with 1: a failure is 3 instead of a thread's number). Operation 2 says 0 for an answer that does what it says and 95 for listener, tracer and what nobody knows.
  Strict mode (operation 0, `prctl(22, 1)`), flags 2 and 8, operation 3 and anything else: 22, AXIOM's own.
- **`TSYNC`:** every thread gets the caller's lists and "no new rights", or none does and the answer is the number of a thread whose lists aren't among the caller's. All are looked at before one is changed. A thread that waits in a call hears of it at its next one.
- A list belongs to a thread. `fork`, a new thread and `exec` hand it on, with "no new rights"; it is shared, never copied, and never taken away. What the kernel itself starts gets none. Letting go of a long chain goes in a loop, never by `Drop` within `Drop`: the kernel's stack is small.
- The new length and, for each list in force, its length and 8 more: at most 32,768 together, else 12. **This limit is AXIOM's own:** Linux takes as many lists of plain steps, but fewer of lists full of divisions or answers (1 and 3 of 4,096 steps, where AXIOM takes 7). One call costs up to about 90 microseconds here, with divisions.
- `prctl(21)`: 0 without a list; with one, 2, when the list lets it be asked.
- `/proc/N/status` gets `NoNewPrivs`, `Seccomp` (0 or 2) and `Seccomp_filters`.

**What a filter lets through must be safe by itself,** and three calls weren't: `tgkill` (234) never compared its first argument, so a page allowed to signal its own threads could have ended any thread in AXIOM: 3 when the thread isn't that program's, and 22 for numbers below 1.
`clone` said yes to rooms (`0x2000000`, `0x4000000`, `0x8000000`, `0x20000`, `0x10000000` to `0x40000000`) and made none, and dropped `CLONE_PIDFD` (0x1000) and `CLONE_PARENT` (0x8000): all of them 22 now, until 4b makes the three it needs. A thread without its program's memory and handlers, and handlers without the memory, are 22 as on Linux. `unshare` (272) is 22 for all rooms too, **never 38:** Chromium ends at that. It does 0 and `0x400` (its own table of files).

There is one other way into the kernel: `int 0x80`, since 08's first stage, for every program. It has other numbers, and it asks the same filters with the processor `0x4000_0003`; both doors lead to `sys::made`, and `filters_hold` compares them with Linux. Chromium's lists ask for the processor first and refuse this one (from memory of its source, not tried).
`sysenter` and the page for old programs aren't there, and `attack` says so.

**Done when** `filters_hold` says the same here and in AXIOM, except for what is AXIOM's own above; `attack` holds; and Brave without its sandbox still passes its test. Brave can't prove this half: with its sandbox on it asks for a room first and stops.
Bits that nobody knows are refused as Linux does, because filters are written for that: one that forbids `mprotect` with exactly 5 let 0x105 go by, and AXIOM did it. 39 calls were compared bit by bit on 2026-12-30, and 15 changed. Six things that Linux does and AXIOM doesn't are 22 instead of a yes:
`madvise` for a child that finds nothing there or lacks the piece (18, 10) and for bringing pages in now (22, 23), a fixed place for `mremap`, `pipe2` with whole messages (0x4000) or for the kernel's news (0x80), and `execveat` that only asks (0x10000).

**How a program ends** is said once, by whoever ends all of it or by its last thread that goes on. Threads that `exec` left behind don't change it. Whoever was ended before its first turn never has one.

### Rooms (stage 4b)

**What Brave needs, read in Chromium's source at 159.0.8154.113** (Brave's changes to it weren't read). It stops as user 0. It tries a user room in a child, with maps, gives up its rights, and makes a second one inside without any. Its zygote gets a user, a process and a network room in one `clone`; is number 1 there; makes another user room; puts itself into an empty root through a helper that
shares its root and memory; keeps `/proc` open from before; and makes each page's process in a process room of its own, where that is number 1 too. **`brave://sandbox` proves nothing about rooms:** its rows come from variables that the browser sets itself once `clone` said yes.

**A user room protects no file and no other program.** It gives rights over itself and changes what users are called. What it can't do from then on, error 1: turn off (`0xA006`), the settings (`0xA00E`), read the kernel's messages (103). Everything else the outer user may do goes on, as on Linux. Walls are only: a process room, a network room, an empty root and a filter.
**In each of the first three all of AXIOM's own calls answer 1**, but for the clock's page (`0xA00A`): the clipboard, message boxes, windows and the box for files are neither files nor numbers nor sockets, so nothing else would stop them.

**Flags.** User (`0x10000000`), process numbers (`0x20000000`), network (`0x40000000`), in `clone`, alone and together; user, network and the shared folder (`0x200`) also in `unshare`. `unshare` of process numbers and every other room: 22. Together with a new thread or, for a user room, `CLONE_FS`: 22. `unshare` of a user room with more than one thread: 22.
Process and network rooms need the right 21 in one's newest user room (1); a user room needs none. In an empty root a new user room is 1. More than 32 deep: 28. `setns`, `clone3`: 38. Mount rooms: 89, stage 2.

**Process numbers.** In the kernel a number is the outermost one, as today. It is translated only where a program reads or names one, by that program's room, at that moment: what waits in a queue keeps the outermost one. Out of sight is 0 when read and 3 when named. Numbers are never used again, in no room.
Places: 39, 186, 218, 110, the answers of 56 to 58 with `ptid` (the caller's) and `ctid` (the child's), 61, 247, 62 (-1: the caller's room without number 1), 200, 234, 129, 297, 109, 111, 112, 121, 124, a terminal's group and session, 302, 203, 204, timers told to a thread, `F_GETLK`, `SO_PEERCRED`, `SCM_CREDENTIALS` both ways (a number not one's own: 1), `si_pid`.
`/proc` shows outermost numbers until 89 can mount another, and to a program in a process room only what lies in it. That is asked at each step and each listing for whoever reads: there is one node for all.

**Number 1** of a room takes over its orphans, also when somebody outside asked for them (36). Signals from inside that it has no handler for are dropped, 9 and 19 too; from outside only 9 and 19 work without one. **A fault, or a filter's answer, always ends it:** every page's process is a number 1. With it ends everything in its room, deeper ones too, before `wait4` tells of it; `clone` into that room is 12.

**Where AXIOM is stricter or says less than Linux:** `kill(0)` and a group's number reach nobody outside the room, though number 1 begins in the group of whoever made it. (A terminal that it was handed does: changing its size, or reading from it in the background, tells the group there, as on Linux.) A room remembers the 1,024 newest numbers and all that somebody still goes by: an older one of a program that has long gone is 0 when a signal tells of it late.
A program that has ended has no `/proc/N/ns/net`, as on Linux.

**Users.** `/proc/N/uid_map`, `gid_map` and `setgroups` are open files of their own kind: a write reaches the room. Until 4b every other write into `/proc` went into a node that the next look threw away; now it is 13. One line, length 1, in one write from the start; the number inside may be another than the one outside. Written by whoever is in the room or in the one round it as the user who made it, asked of who opened the file and of who writes.
`gid_map` needs `deny` in `setgroups` first (1). Twice: 1. More lines, a range, pieces: 22. A number that isn't there outside: 1. Without a map a program is 65534.
What says who one is, all alike: 102, 104, 107, 108, 118, 120, 115, `stat` and `statx`, `/proc/N/status`, both socket ways, `si_uid`, the start-up values 11 to 14, 125. `setuid` and its kin: 0 for the number one has, else 22. `chown` to a number without a map: 22. A file belongs to the outermost user, whoever made it.
Rights (125, 126) belong to a thread, for its own room. A new room gives all; `exec` takes them unless one is user 0 inside.

**Networks.** A new room has nothing in it. A socket belongs to the room in which it was made, wherever it is handed. Ways out: 101. Names without a file are each room's own; those with a file go across, as on Linux.

**The empty root.** `chroot` to `/proc/self/fdinfo`, with the right 18, puts the caller and whoever shares its root (`CLONE_FS`) where nothing is and nothing can be made: `/`, `.` and `..` there are an empty folder, every name is 2, making one 13. There is no way back. **Any other `chroot`: 1.** Working folders are kept as text here, and a general one on top of text would leak: 89, stage 2, builds it with nodes.
A folder opened before works on, as on Linux: whoever goes in closes such folders first. The kernel's own look-ups (settings, saving, `/bin/sh`) never go by a program's root: the caller of `walk` hands it over.
Also there: `/proc/N/ns/{user,pid,net}` (found, read as a link, never opened: 13) and `/proc/N/fdinfo`.

**Who starts Brave.** `/axiom/as-person PROGRAM …` makes a user room with both maps `1000 0 1`, sets `HOME` and `USER`, and starts the program there. It is needed because every program is user 0 until 50, and goes with it. That a map may name the outer user 0 is an exception for the same time. It protects nothing: the browser itself, its GPU and its network process can do what any program in AXIOM can. What is won is that *pages* sit behind rooms and a filter.

**Done when** the text of `brave://sandbox` says `You are adequately sandboxed.`, `Namespace`, and yes for numbers, network, Seccomp-BPF and TSYNC (no twice for Yama, truly); a page's process has `Seccomp: 2` and other rooms than the terminal in `/proc`; `brave_shows_a_page` passes with the sandbox on; **a hostile program that takes Chromium's steps itself finds no way out,** with rooms alone and with both; and ending the zygote's number 1 leaves nobody of its room behind.
Rooms can't be compared with this computer's Linux, which gives a program in a new user room no rights. The answers come from the manual pages, each with its place, and the same test program runs on a Linux in QEMU when somebody has an image of one.

### The launcher installs an app (stage 5)

**Tried on 2026-12-30** with launcher 0.21.3 on the real Internet: without `apt`, `dnf` and Flatpak it fetches an AppImage from GitHub (one redirect), compares its SHA-256, puts it into `/home/Applications`
and writes `/home/.local/share/artcraft-launcher/installed.json`, a line for the menu and a picture. Its card then says `Open`, also after a restart without a network, and also when there is nothing but the AppImage in that folder.
Certificates, redirects and the free space it asks for needed nothing. A second click on `Open` gives a second window; closing one leaves the other running.

**The app is AniCraft 0.4.0** (39 MB, 96 MB unpacked, SHA-256 `5e0699ae4c7a91ecea39c05091e8d77cb02d5640f7cd7b5c817b916354f9cb88`), the launcher's current one. It loads a picture (`File`, `Import`, `Import to Stage`) and saves one into one file
(`Export`, `Export Frame as PNG`). With it and the launcher AXIOM uses 430 MB of memory, and the save disk 38 MB. PhotoCraft's current AppImage is 239 MB and doesn't fit into 1 GB. Its old one, 0.1.1-rc.5, drops unsaved work without asking, also on Linux.

**Four things were in the way:**

1. **`libasound.so.2`.** AppImages leave this library to the system. Without it the loader ends the app with 127.
2. **`zenity`.** These apps ask for a file through D-Bus's portal or, without it, through the program `zenity`. Without both, `Import` and `Export` do nothing and say nothing.
3. **The box would open behind the app.** `PICK_FILE` puts it in front only for the program that has the front window. Here that is the X server's, and who asks is a program that the app started. One click on the app would cover the box again.
4. **A failed start gives no reason.** The launcher says only `it quit as soon as it started (exit status: 1)`; what `unpack` printed is lost.

**1. The library.** A program that the rule of stage 2 recognizes (`libxkbcommon-x11.so.0` in it and in no list) and that has `.AppImage` in it starts AppImages. `add_libraries` then adds `libasound.so.2`, and with it, as always, its plugin and settings.

**2. `/axiom/file-box`**, a program of AXIOM's, also called `/usr/local/bin/zenity`. `/usr/bin` comes first in `PATH`, so a real `zenity` wins where there is one. `main.rs` makes the calls, `ask.rs` turns arguments into a request and makes none.
An option's value is behind `=` or is the next argument, whatever that looks like. One given twice counts as it was given last. Names are bytes from beginning to end.

| Asked | Answer |
|---|---|
| `--file-selection` | The box to open. The path and a line end on standard output, exit 0 |
| `--file-selection --save` | The box to save, with the suggested name |
| `--title T` | The box's title |
| `--filename P` | What lies before the last `/` is the folder, the rest the name; `/x` means the folder `/`. Without a folder it is the working folder, and `/home` where that is `/` |
| `--file-filter "NAME \| *.a *.b"`, several times; `NAME \|` may be missing | When saving: the ending for a name typed without one. That of the suggested name if it has one, else the first in the first filter. An ending is what follows `*.`, 1 to 16 letters or digits of ASCII, and anything else is none. The box shows all files all the same: `PICK_FILE` can't leave any out |
| `--confirm-overwrite`, `--no-markup`, `--modal`, `--width N`, `--height N`, `--attach N`; with a message also `--ok-label L`, `--icon I`, `--icon-name I`, `--no-wrap`, `--ellipsize` | Taken, and nothing follows. The box asks before it replaces a file, always |
| `--multiple`, `--separator S` | One file, which is a valid answer. If the path has the separator in it (`\|` when none was given), 255: who asked would take it for several |
| Cancelled | Nothing printed, exit 1 |
| `--info`, `--warning`, `--error`, with `--text T` | AXIOM's message box, and exit 1 at once: nobody has pressed OK, and 0 would say so. Titled `Information`, `Warning` or `Error` without `--title`. In `T` markup stays as it is |
| `--directory`, `--question`, `--version`, any other option or word, no kind at all, two kinds, a value missing, a value for an option that has none, an option of the other kind (`--text` with a file, `--save` with a message) | 255. **Never a made-up yes** |
| Any error of `PICK_FILE` or `MESSAGE`, and a path that can't be written to standard output | 255 |

**With 255 goes a sentence** on standard error that names what can't be done. Where standard error is no terminal, `MESSAGE` shows it too: programs that ask this way throw away what `zenity` says, and `Import` would again do nothing and say nothing.

AniCraft 0.4.0 calls it like this, each a separate argument: `--no-markup --file-selection --file-filter "Drawing, image or sound | *.svg *.png …"`, and
`--no-markup --file-selection --save --confirm-overwrite --file-filter "PNG image | *.png" --filename frame_0001.png`. It writes to the path it gets, whatever its ending, but cuts off what is empty at its end, as most programs do. So the box refuses a name to save under that ends with a space, and `file-box` gives none back (255): otherwise the box would ask about one file and the app replace another.
It asks about unsaved work in its own window and never through `--question`. An app that does ask that way gets 255, and what it makes of that is its own: such an app isn't claimed to work before that was tried.

**3. Whose window it is.** Every window of a program has an owner: at first the program that made it. A new call, `WIN_FOR` (`0xA029`: window, process; 0 when done), names another. Only who made the window may do that (9, also for a window that isn't there), then the number must be a program's that hasn't ended (3).
The X server calls it after every `WIN_CREATE`, menus too, with the number that `SO_PEERCRED` gave it, and goes on when the answer is an error or when it knows no number. It gives no rights and changes nothing but this:

- A box belongs to the first program, from the one that asks upwards through those that started it (64 steps), that owns a window. Nobody further up counts: the launcher started the app, but the app's box isn't the launcher's. Where nobody owns one, it belongs to who asks.
- What goes for a program that waits for a file goes for that owner and all its windows: the box comes in front when one of them is, and with them later; they hear of no key, no click and no wish to close until it is answered; a second box for the same owner is 16. The X server's other windows go on.
- A window that the owner opens while its box is there comes in front, and the box in front of it.
- **The name in the box** never comes from `WIN_FOR` or from the owner, or a program could borrow another's: `NAME asks for a file to open.` names who asks, and for `/axiom/file-box` the program that ran in its process before (`Proc::was`): the one that started it, or the one that became it. Who started a program is noted when it is made (`Proc::starter`) and never changed, whoever takes over orphans.
  A name is a file's name and no proof of anything. A script that calls `zenity` is named as its shell.
- When the program that started `/axiom/file-box` ends, its box goes, as if cancelled. If it has ended before the box is there, `PICK_FILE` answers 3. A shell between the app and `zenity` is who started it: when the app ends and the shell still waits for the answer, the box stays, as on Linux.

`WIN_FOR` is refused in a process room as all of AXIOM's own calls are.

**4. The reason.** When `unpack` can't start an AppImage, for whatever reason but an option that it doesn't know (`--appimage-…`), and standard error is no terminal, it shows the same sentence with `MESSAGE` too, titled with the file's name. The launcher hands its apps `/dev/null`.
Started from the desktop, a Linux program has a Terminal in which the sentence stands. That goes for `file-box` too: there an app that hands on its own standard error says it behind its window. The Craft apps catch it, and get the message.
A program that starts and ends at once for its own reasons, as for a missing library, isn't covered: nobody but the loader knows why.

**5. An app that AXIOM closes.** Found while it was built: AniCraft plays an animation, needs 842 MB for it (on this computer's Linux too), and was gone without a word. What AXIOM says about a program that it closed goes to the terminal, and an app from the launcher has none.
When AXIOM has closed a program that owns a window, and the desktop didn't start it itself, the same words come in a message, titled `NAME stopped`. Nothing comes when a program ends by itself or was ended by another.
Nobody waits for that message, and somebody may be typing: it lies behind the front window unless that was the program's own, no key closes it before they have paused for a second, and a second one about the same name takes the first one's place.

**`MESSAGE` gets limits** (`0xA007`; the kernel's own messages don't go through the call). Both texts are read first. Then: 6 for a script or a service, where nobody would read it, but not for the watcher over services; 24 when there are more than 60 windows and 12 when memory is short, as `PICK_FILE` has it.
Of a title 200 characters count and of a text 4,000, cut before it is put into lines; more than 24 lines were never shown.

**Stays out:** choosing a folder or several files, `--question`, the portal (51, which replaces `file-box`), the window that is higher than the free space (stage 6), updating the launcher, signing in.

**Done when** a person clicks `Install` and `Open` in the launcher, loads a picture in the app and saves another, and after a restart that is on the save disk and reads as a picture on this computer. The same without the Internet runs by itself with the AppImage already there.

### LibreOffice (stage 6)

**Tried on 2026-12-31** with LibreOffice 24.2.7 as Ubuntu 24.04 packages it, 350 MB in `/usr/lib/libreoffice` and `/etc/libreoffice` and 142 MB of libraries, started with `/usr/lib/libreoffice/program/soffice`. Without a window it made a PDF from a text at the first try.
With what is below, Writer and Calc open within 15 seconds in 1 GB. Typing, `=A1+A2`, menus, the boxes to open, save and print, saving as ODF and as Word's and Excel's kind, the question before unsaved work is lost, a second start beside the first, ending it from outside,
and getting a document back after it was killed all needed nothing more. With a full save disk AXIOM's message says so, and after a restart the old document is there to the byte. This computer's LibreOffice opened what was saved: the text, the formula and its value.

**Four things were in the way:**

1. **GTK's picture library knows a file's kind only from `/usr/share/mime/mime.cache`.** Without that file it takes no picture for one, not even the one it shows for a missing picture, and GTK 3 ends the program. LibreOffice says that it crashed.
2. **GTK 3's box for files needs its settings' descriptions** in `/usr/share/glib-2.0/schemas/gschemas.compiled`, and ends the program without them.
3. **The boxes to open and to save are 1124 by 879 dots,** on Linux too. There the window manager makes them smaller. AXIOM didn't: `Save` and the list of kinds lay below the screen, and on a screen of 1280 by 800 no mouse reached them.
4. **`fonts.conf` names no usual typeface.** Bold text came in Liberation Mono as soon as that was on the disk, because the one other typeface there has no bold letters.

**1 and 2. Files for GTK** (`add_libraries`). None of them is copied where it tells what this computer has: both tables list what every installed program added, and disks get shared.

| When the disk has | It gets | Made from |
|---|---|---|
| `libgdk_pixbuf-2.0.so.0` | `/usr/share/mime/mime.cache` | `update-mime-database` in a folder of its own with `/usr/share/mime/packages/freedesktop.org.xml` alone, and with `PKGSYSTEM_ENABLE_FSYNC=0`: 0.2 seconds instead of 6 |
| `libgtk-3.so.0` or `libgtk-4.so.1` | `/usr/share/glib-2.0/schemas/gschemas.compiled` | `glib-compile-schemas` in the same way with `org.gtk.Settings.*` and `org.gtk.gtk4.Settings.*` |
| `libgtk-3.so.0` | `libpixbufloader-svg.so`, what that needs, and `/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache` that names only it. GTK 3's check marks are SVG | Its own lines from this computer's file of that name |

A file that is on the disk already stays. Where a tool or a source is missing, the file is left out and the disk is made all the same, as with every library. Tests make several disks at once: each has a folder of its own for that, which is gone afterwards. A disk without these libraries, so also the ISO, gets none of them.

**3. A window fits the screen.** An X11 program's window that lies in no other and doesn't place itself (`override-redirect`) gets no larger than the free part. That is as wide as the screen and, in height, the screen without the bar (46), the title (34), and 4 dots above and below, as `Desk::open` has always placed windows: 1280 by 712 of 1280 by 800. Windows programs keep the limits that `winrun` has.

- The kernel says how much that is: `SCREEN` (`0xA008`) with 1 gives that size, in the form of the answer to 0, which stays the whole screen. Anything else is 22.
- **At least as large as the program says it must be:** `WM_NORMAL_HINTS` (32 bits wide, at least 7 numbers) with bit 16 has the least width and height as its 6th and 7th; without bit 16, but with bit 256 and 17 numbers, the 16th and 17th count. Numbers below 1 count as nothing. So in each direction: what was asked, but no more than the larger of free and least. Nothing gets larger than it was asked for. Steps and proportions in the hints are ignored: a terminal can get part of a line.
- When: at `MapWindow` and at each `ConfigureWindow` while it is shown, before any memory or work is counted for the size. More than 16,384 is refused as before, also when it would be cut. The hints are read then and not watched. A window that isn't shown keeps the size that it was given, as its program may read it back.
- **The program is told whenever a size was cut:** `ConfigureNotify` with the real one, also when that is the size the window has already and so nothing changes. GTK 3 waits for it and draws nothing before. In that case nothing is drawn or worked out anew: a program that asks for ever costs its own turn and nobody else's.
  It is an ordinary event, not one marked as sent: no window is ever put into another one here, so its place is the root's in both. What isn't cut is told as before. When `MapWindow` fails afterwards, the smaller size stays.
- The place that the server makes up for a window at 0, 0 is one at which it lies on the screen, if it can: programs push their menus aside from an edge that they believe near.
- What the server says elsewhere (`GetGeometry`, `Present`, the windows inside by their gravity) goes by the real size.
- `WIN_SIZE` moves a window without an owner that grows, each direction for itself: left or up by as much as the growth newly pushes beyond the free part, and never beyond the place at the left and upper edge where `Desk::open` begins. What a person has pushed off the screen stays there. One that gets smaller stays where it is.
  While a mouse button is held in it nothing moves: it would run away from a pointer that pulls at its corner. This goes for Windows programs too. The X server isn't told of the move, as of none that a person makes.

**4. Typefaces.** AXIOM's `fonts.conf` gives `sans-serif` to DejaVu Sans, `serif` to DejaVu Serif or Liberation Serif, `monospace` to DejaVu Sans Mono or Liberation Mono, in that order, takes `sans` for `sans-serif`, and gives any other name that isn't there to `sans-serif`. Before that, Arial, Times New Roman and Courier New go to Liberation Sans, Serif and Mono, which have the same widths: Word files name them. Where a typeface has no bold letters, fontconfig is told to have them made bolder (`embolden`), as on Linux. No more typefaces come along with it.

**What LibreOffice itself needs** beside its folders is Liberation and OpenSymbol, as its package says: without them its texts are laid out otherwise than on Linux. The tests bring them along, and the recipe will.

**Not mended, and only a warning or a flaw to look at:** no `/proc/self/mountinfo` (GLib calls it `/proc/mounts`), no word about changed files (`inotify`), no icon theme, so that folders in GTK's box have a stand-in, no Java, and a title above the picture shown while it starts.
Two starts at the same moment with no profile yet: one of them may say that it can't start.

**Stays out:** how a person gets LibreOffice (stages 7 and 8, 56); Impress, Draw, Base and Math; macros and extensions; printing on paper (60).

**Done when** a new text and a new table are typed and saved inside AXIOM, the text with the mouse alone from `Save` on, a Word file from Linux is changed and saved, and after a restart this computer's LibreOffice reads all three: the words, the formula and its value.

### Files these programs read

`/sys/devices/system/cpu/{possible,present,online}`, `/sys/fs/cgroup` absent, `/sys/dev/char` and
`/dev/dri` empty until 84, `/etc/machine-id` made at first start and different for each install,
`/etc/fonts` with AXIOM's own settings, `/usr/share/X11/xkb`, `/usr/share/zoneinfo`,
`/etc/ssl/certs`. D-Bus: a session bus that `dbus-daemon` serves (it has run, see
`docs/STATUS.md`).

### A recipe (stage 7)

`apps/<name>/recipe.toml`. The folder's name has 1 to 32 of `a` to `z`, digits and `-`, as for the services of apps (63), and is the app's name in every path. An app lies at `/apps/<name>/<version>/` (56).

```
name = "Brave"            version = "1.101.68"       released = "2026-12-22"
licence = "MPL-2.0"       built = "unofficial build for AXIOM"
source = "https://github.com/brave/brave-core"       tag = "v1.101.68"
commit = "<40 digits>"    chromium = "159.0.8154.113"    chromium-deps-sum = "<SHA-256>"    depot-tools = "<40 digits>"
file = "brave-1.101.68.tar.zst"                      sum = "<SHA-256 of that file>"
start = "brave"                      opens = ["http", "https", "html", "pdf"]
needs = ["network", "notices"]       asks = ["camera", "microphone", "screen", "location"]
```

One line each in the file. `opens`, `needs` and `asks` are for stages 8 and 51: Brave's recipe gets them then. More lines, `assistant`, `reaches`, `sign-in` and `assist-safe`, are for programs that work on a task by themselves: 79; `comes`: 56.

- **What a recipe may say:** lines of `key = "text"`, `key = ["text", …]`, `key = true` or `false`, empty ones, and ones that begin with `#`. No escapes. A key that is unknown or there twice, or a value of the wrong
  kind, is an error that names the line: a misspelt `sum` must not count as none. `name`, `version`, `released`, `licence`, `file`, `sum` and `start` have to be there. `start` is a path inside the packed file, `file` a name without `/`, `version` 1 to 32 of `a` to `z`, digits, `-` and `.`, and `name` has nothing in it that can't be seen.
- **A tag can be moved, a commit cannot.** `build.sh` stops when the tag leads to another commit.
- `released` is the day on which the maker brought this version out. From day 15 on whoever puts it on a disk reads: `This version of Brave is <n> days old and may have known problems.` It is said, not refused.
- **The packed file is never in git**, in `builds/` or anywhere on the Internet. It lies in `apps/built/`, which git ignores.

### Brave from its source (stage 7)

Which version: the newest that Brave has released. For this stage that is 1.101.68 (Chromium 159.0.8154.113), the same as the package with which stages 3 and 4 were tested: what is different then comes from the build.
**A new version within 3 days** is a promise for the time when people get this build (56). Nobody does yet, and nothing here does it by itself.

`apps/brave/build.sh FOLDER STEP`, with the steps `image`, `fetch`, `compile` and `pack`. Each can be started again and goes on where it was. FOLDER is a new one: `fetch` refuses one with something in it, the others one that `fetch` hasn't made, and all of them one in the repository.

| Step | What it does | Network |
|---|---|---|
| `image` | Ubuntu 24.04 by its sum, the packages that Chromium's own script names, Node and pnpm by their sums | yes |
| `fetch` | `brave-core` at the recipe's commit, then `pnpm run init --no-history` with the recipe's `depot-tools`, which gets Chromium. Without `ignore_patch_version_number=false` in Brave's own `.env` there, a build by others calls itself 1.101.0 | yes |
| `compile` | What we change in the source, then `pnpm run build Static` with the settings below. One tool in it, `wasm-pack`, asks cargo for libraries without saying that they are in the source; a setting for cargo says it instead | **none** |
| `pack` | Only what is needed to run, in `<file>`; prints its size and sum. Only what `compile` finished from what the recipe, the patch and the settings say now, and never over another file in `apps/built/` | none |

- **In a container** without rights, as an ordinary user, with a limit for processors and memory (`CPUS`, `MEMORY`). It gets only `FOLDER/build`: what the script itself writes and believes lies beside that, or a link left there by one of thousands of other people's scripts would lead it to any file of the builder. For the same reason `pack` takes no link for the packed file. The sources lie at `/build` there whatever the folder is called outside, so that no name of the builder's computer gets into the browser. `pack` looks for the builder's name, the computer's and the folder's in every file, also in letters of two bytes, and in the files' names, those of 6 letters and more, and stops when it finds one. That is a second look only: text in packed files isn't found.
- **Settings:** `Static`, without Chromium's checks for developers (`dcheck_always_on = false`), without symbols (`symbol_level = 0`; what is left is stripped), without video decoding by the graphics chip (`use_vaapi = false`). Widevine stays as Brave has it: never brought along, and fetched only when a person says yes. Left out (`enable_widevine = false`), Brave compiles and then stops at every start, because it still asks for that setting.
- **No keys.** What needs one of Brave's doesn't work: its lists and components may not arrive, sync doesn't, and Google's address for dangerous pages isn't asked. What of that is so is written down in `docs/STATUS.md` after looking.
- **It reports nothing about its use.** Brave's usage ping and its measurements (P3A) are on by default, with or without keys. An unofficial build has no business in Brave's numbers, and nobody was asked. Our patch turns both defaults off, and nothing is ticked beforehand on the welcome page, where Brave ticks its measurements and crash reports. A person can turn them on there or in Brave's settings. What else it contacts by itself is written down in `docs/STATUS.md` after looking.
- **`Static` isn't `Release`:** it lacks what `Release` adds against stolen control flow (CFI). For tests that is enough. **A build that people get has to be `Release`,** and that one doesn't compile without a key for Brave's services (`brave_services_key`): an open question below.
- **What we change:** where Brave's own page `brave://version` and its About say what kind of build it is, they say `unofficial build for AXIOM`; and what it reports, above. It is `unofficial.patch` beside the recipe, for files of `brave-core`: Brave's scripts write over Chromium's own texts. Everything else runs unchanged.
- **Whoever gets the file has to learn where its source is** (Mozilla Public License 2.0, 3.2): `LICENSE` and `SOURCE.txt` are in it, the latter with the address, the commit and our patch.
- **What is packed:** `brave`, the `.pak` files, `locales`, `resources`, `icudtl.dat`, `v8_context_snapshot.bin`, `chrome_crashpad_handler`, `libvk_swiftshader.so` with its `.json`, and `libvulkan.so.1`.
- **The packed file:** a tar archive of ordinary files and folders, in order of their names, all of the same time and of user 0, packed with zstd. No links, no program that starts with its owner's rights (`chrome-sandbox`): the sandbox is made of rooms (4b).
- Packing twice gives the same bytes. Whether two builds do isn't known, and nobody relies on it: the sum is that of the one file which was tested. Whoever builds again writes the new sum into the recipe, and runs the tests.

`cargo run -- --apps` puts every app of `apps/` on the disk, under `/apps/<name>/<version>/`. `src/apps.rs` does it:

1. It reads the recipe, then the whole packed file, and compares the sum **before it looks at anything in it**.
2. It takes only ordinary files and folders with plain relative names. Anything else, such as a link, `..`, two names that differ only in capitals, an empty folder, more than 10,000 things in one folder or an archive without its end, is an error: nothing is put on the disk.
3. `start` has to be among them.
4. Libraries that its programs need come from this computer, as for `programs/`, and only to where libraries lie, whatever a program says.

What it says, and then nothing is started: `Brave isn't here yet: apps/built/<file> is missing. apps/brave/build.sh makes it, which takes hours.` and `apps/built/<file> isn't the file that the recipe of Brave names. It was changed, or built again.`
With `--script`, `--disk`, `--add`, `--data` and, since stage 8, `--iso` it goes; with `--cd` never, because that is a finished disc.

**All tests of Brave use this build,** found and checked by the same functions. They print which it is. Without the file they print `SKIPPED: Brave is missing`, also with `AXIOM_NO_SKIP=1`; with a wrong sum they fail. Brave's own package on this computer is no longer looked at: a green run would say nothing about ours.

**Not in this stage:** the launcher's recipe, the menu, links and the full image (8), LibreOffice's recipe (56, which has the store), fetching packed files from an address (56).

- The launcher (stage 8): its published `linux-x86_64.tar.gz` (25 MB packed in version 0.21.3), checked
  against the release's `SHA256SUMS.txt` **and** its signature. The key lies beside the recipe, which has its fingerprint: a recipe's texts are one line long.
  If the owner wants it built from source too, `cargo build --locked` at the tag; default: the
  published file.
- The launcher's own update button works until 56 is built. After that the store updates it.

**Done when,** for stage 7: from an empty folder the four steps give a packed file whose sum is in the recipe; `brave_shows_a_page` and `brave_is_in_its_rooms` pass with it, also with `AXIOM_READ_ALL=1` and without KVM; its page `brave://version` says `unofficial build for AXIOM` and the recipe's version; a page from the web opens by hand; and a damaged recipe, a missing file, a changed file and an archive that means harm each end in one sentence, with nothing on the disk.

### On from the start (stage 8)

**What the desktop is told about an app.** The workshop has read the recipe and checked the packed file. It writes two small files beside the folder of the version, and the kernel and `open` read nothing else of an app. A version can't be called `app` or `icon`: the disk doesn't tell capitals apart.

| File | What is in it |
|---|---|
| `/apps/<id>/App` | At most 4,096 bytes of UTF-8. Lines `key value`, each ended by a line end: `name Brave`, `version 1.101.68`, `start /apps/brave/1.101.68/brave`, and, where the recipe says so, `person yes` and `opens http https html` |
| `/apps/<id>/Icon` | 24 times 24 dots of four bytes, `0xAARRGGBB` with the lowest byte first, from the top left: 2,304 bytes. Missing when the recipe names no icon |

- `system/apps.rs` reads the first: `parse(id, text)`. It imports nothing, takes no memory and never panics. `name`, `version` and `start` have to be there. A key that is unknown or there twice, an empty value, a last line without its end, a name of more than 40 letters or with one that can't be seen, a `start` that isn't below `/apps/<id>/<version>/` or has `.`, `..` or nothing between two slashes: all of it is no app. What the workshop writes it reads back with the same function, so a recipe that the desktop wouldn't take is an error there.
- New lines of a recipe: `icon = "<path in the packed file>"`, a picture that `picture/` reads, at most 1,024 dots on a side; `person = true`: it is started with `/axiom/as-person`, until 50; `signed-by = "<40 digits, 0 to 9 and A to F>"`, for the script that gets it. `file` may also end in `.tar.gz`. Pictures are read and made small **in the workshop**: `picture/` never gets into the kernel.
- Updating (56) writes a new folder and then a new `App`. That is the changed name of which 56 speaks.
- **Everything under `/apps` can be changed by every program until 50,** and such a change is kept like any other. So the menu, Files and `open` believe nothing there. Only folders and ordinary files count: a link, a pipe or a folder in the place of one of the two files is no app or no icon. Sizes are looked at before anything is read, and nothing is waited for.
  An app whose `start` isn't there is none, nor one to which a link leads on the way from the app's own folder, or that lies more than 32 folders deep: following a thousand chains of links would stop everything for seconds. With more than 1,000 things in `/apps` there are no apps, and the log says so.
- An app's line in the menu starts what it says with the rights of the person who clicks, which today is what any program can do by itself.

**The menu.** Apps come first, above Terminal, in the order of their names, at most 6, and never so many that one of AXIOM's own lines has no room. Then AXIOM's own lines, then `/programs` as far as there is room. An app's line has its icon in the place of the dot, or the dot where there is none, and all names begin at the same place.

- A click starts the program in `/home`, without a Terminal. If it ends with an error, what it said comes in a message, as for other programs with windows, under the app's own name.
- The desktop's six icons stay as they are. Nothing starts by itself. In a safe start the apps are in the menu too: only a person's click starts them.
- 29 makes the menu scroll and searches it; 56 adds the apps that are installed.

**What opens a link.** `/axiom/open WHAT`, also called `/usr/local/bin/xdg-open` and `/usr/local/bin/x-www-browser`, the names by which Linux programs look for it. The launcher's library (`webbrowser` 1.2.4) tries the variable `BROWSER`, which isn't set, then asks `xdg-settings`, which AXIOM doesn't have, and then starts `x-www-browser`; it never starts `xdg-open`.

| WHAT | What happens |
|---|---|
| `http://…` or `https://…`, in any capitals | The first app, by `id`, whose `opens` has `http` or `https` gets it |
| A file whose name ends in `.html` or `.htm`, in any capitals | The same with `html`. It gets the whole path. It has to be an ordinary file, also at the end of a link |
| The same with `.pdf` | The same with `pdf` |
| Anything else: an option, `file:`, `mailto:`, `javascript:`, a program, a folder, two of them, nothing | Refused with a sentence. Nothing starts |

- **What is asked for is hostile.** An address is UTF-8, has at most 8,192 bytes, something after `://`, and no space, no control character and no letter that can't be seen. An app gets one argument that begins with `http://`, `https://` or `/`, never one that it could take for an option: the part before `://` is handed on in small letters. No shell is involved.
- It starts the app apart from whoever asked: a session of its own, `/dev/null` for input and output, no other open file, `/home` as its folder, signals and the rights of new files as at any start, and the same variables that the desktop gives a program, **not those of the program that asked**: an AppImage has paths of its own libraries in them, and Brave would load those. The list of them is in `system/apps.rs`, which the kernel reads too. Control+C, the end of the program that had the link, or its closed terminal don't touch the app.
- It doesn't wait for the app, because many programs wait for it. For an app with `person yes` it makes the room itself, with the function that `as-person` uses, so that it knows whether the app's own program began. It ends with 0 when that is so, 1 for a wrong use, 2 when the file isn't there, 3 when nothing opens that, 4 when it couldn't be started. So does `xdg-open` elsewhere. Many programs read neither that nor what it says: where its errors don't go to a terminal, it also shows its sentence in a message.
- Without an app for it: `Nothing here opens web pages yet.`, and where `Get Brave` is, that it can be had there.
- Whether a browser is open already is the browser's business: Brave finds its first window through its profile and gives it the address. Then it asks to lie above all others (`ConfigureWindow`), and its window comes in front of what covers it, also after it was put away: otherwise a person who clicked would see nothing.
  For that there is `WIN_RAISE` (`0xA02A`: window; 0 when done, 9 for a window that isn't the caller's), which the X server calls for a shown window of a program that asks to be on top of all, not for menus and not above one certain other. A box for a file or a question comes along in front of its window. It gives no more than opening a new window does: whoever asks all the time can take the front, and with it the next keys, while a person types elsewhere. Once for each key or click, or two programs that both want to be in front would fight without end.
- **In Files,** a double-click on an `.html` or `.htm` file goes to `/axiom/open` when an app says that it opens `html`. That goes by the name alone, before anything looks into the file. Without such an app everything is as before, and Notes opens a page. `.pdf` the same, else what was said before. Brave says `pdf`, because one was seen in it on 2027-01-01.
- `OPEN_PATH` (33) is another thing: it does what a double-click does, and will lead here for these files. `ShellExecute` with a web address can use `/axiom/open`.

**The launcher's file.** `apps/artcraft-launcher/get.sh` gets the archive, `SHA256SUMS.txt` and `SHA256SUMS.txt.asc` of the recipe's version. `gpg`, with an empty folder of its own that knows only the key beside the recipe, has to say that the list is signed, and the fingerprint **of the main key** in its answer has to be `signed-by`, with exactly one good signature: that gpg ends with 0 isn't enough. Then the archive's sum has to be both the list's and the recipe's. Only a whole and checked file gets its name in `apps/built/`, never over another file and never through a link.
The key was published in the same release as the files and nowhere else that we found. So it says that later versions come from the same people, and nothing about the first. The archive itself is used unchanged: its sum is the one its makers publish.

**Brave is packed again** with `product_logo_64.png` of its source as `icon.png`, without compiling. The logo is Brave Software's, like the name: both are in the question that only the owner can ask.

**Memory.** Measured on 2027-01-01 with every file read at the start, as from a CD, and the launcher opened beside a page in Brave: with 1,536 MB both work and at least 346 MB stay free, with 2,048 MB 860 MB. So a disc file of more than 200 MB gets 2,048 MB wherever AXIOM is started from it, as a CD or as a stick, and any other 1,024 as before. Everything else keeps 1,024, also with `--apps`: those files are read when they are needed. A computer needs 2 GB for the full image, and the image's own text says so, and that reading it takes a while: the loader starts it with less, and then pages stop with "Error code: 5".

**Done when,** for stage 8: a disk and an image made with `--apps` show both apps with their icons in the menu, above Terminal; both open with one click, without a network, from a disk, a CD and a USB stick; a link opens in Brave, whether it is open or not, and also after AXIOM was turned off with Brave open; a click on a real link in the launcher does; an `.html` file opens in Brave from Files, and in Notes without an app; and lies under `/apps`, hostile links, a changed archive and a list signed with another key do nothing but give a sentence.

### Two images

`axiom.iso` stays small and is what `save-build.sh` makes. `cargo run -- --iso FILE --apps` makes
the full one, with the launcher in it (and Brave, once it is back). **The full
image never goes in `builds/`**, and isn't given to anyone before Brave's answer: making one says so, and a place in `builds/` is refused, also by way of a link, and also for a disk with `--apps`. The full one is
what a person who installs AXIOM should get; the small one is for work on AXIOM.

In the full image the apps lie **unpacked** under `/apps/`, as on a disk made with `--apps`, and run from there when AXIOM is only being tried: a packed file can't run. `/axiom/build.txt` names each with its version.
Installing (55) copies them to `/apps` on the Files partition, where they are apps like any other: 56 updates and removes them. Whether the image that installs also brings them packed, to save room, is for 55 to say.

### Get Brave

`/axiom/get-brave` is a window that fetches Brave's own package for Debian from `brave-browser-apt-release.s3.brave.com` and puts it under `/apps/brave`, as if the person had installed it. Nothing of Brave is on a disk or a disc. What the person clicks on is what Brave's terms ask for: the window names the makers and the address of the terms, and nothing is fetched before.

**It goes on a disk only together with the libraries that Brave asks a system for,** and the kernel looks only for that file. `cargo run`, `--disk` and `--iso` put both there; the disks of the tests and of `--script` don't have them. Where a library is missing on the computer that makes the disk, both stay out and a sentence says which (`image::browser_libraries`). They are 49 MB. GTK's reader of SVG pictures isn't among them: with it they would be about 45 MB more. A check mark in GTK's own windows is missing for that.

| When | What the person sees |
|---|---|
| First start with a desktop | The window opens by itself: what Brave is, how much is fetched and how much it takes, its terms, `Install` and `Not now` |
| `Install` | A bar with MB, `Checking`, `Installing`. `Cancel` until installing begins. Then `Open Brave` |
| `Not now` | The window doesn't come back by itself (`/var/lib/axiom/get-brave`). The menu has a line `Get Brave` while Brave isn't installed |
| No network, a wrong sum, a wrong signature, a cut connection | One sentence and `Try again`. Nothing is left behind, and the window comes back at the next start |
| Less than 522 MB of room on the save disk, or less than about 1,900 MB of free memory | It doesn't open by itself. From the menu it says what is missing, before anything is fetched |
| No save disk | It doesn't open by itself. From the menu it says that Brave will be gone when AXIOM is turned off |
| A safe start, a start with a script | Nothing |
| Brave is installed | Each start asks Brave's server once, quietly. If there is a newer version the window offers `Update`, for which Brave has to be closed. Never an older one |

**What it believes.** `InRelease` has to be signed by one of Brave's three keys in `system/certs/brave` (`crypto/src/signed.rs`: OpenPGP version 4, RSA, SHA-256, and nothing else). That names the sum of `Packages.gz`, which names version, size and sum of the package. `fetch` gets each of the three, `unpack --to` unpacks, both with no more rights than before.

**Nothing half done stays.** It is unpacked in `/tmp`, which isn't kept, and moved to `/apps/brave/<version>` in one step. `App` is written last, and without it the menu passes the folder over. At each start, folders whose names are versions and that `App` doesn't name are deleted. `Brave is ready` comes once all of it is on the save disk.

**Memory and room.** All kept files are in memory until 40 is built. So a start with a window or with kept files has 2,560 MB, and a new file for AXIOM's files is 2,560 MB long. Measured on 2027-01-01: the least that stayed free was 1,226 MB while installing and 730 MB during an update. With 2,048 MB an update fails and the old version stays. A disk with Brave starts with 1,024 MB too. A file made before has 256 MB, in which Brave has no room: whoever wants Brave makes a new one.

**The public disc** has the licence of each of the 93 packages that the libraries come from. Their source, about 450 MB, goes with a release on GitHub: `save-build.sh` collects it. Somebody who knows licences should look at this before a disc is published.

With Brave on the image again, as below, all that `get-brave` has to do is look for newer versions.

### Putting Brave back

Commit `b604829` took out only what is Brave's own: `apps/brave/`, its tests (`tests/axiom/brave.rs`, and the one of `build.sh` in `tests/apps.rs`), its part of `docs/BUILD_AND_TEST.md`, and the sentences that named it. What any app uses stayed.

1. `git revert b604829`: that commit, not the merge that brought it in. Tried on 2027-01-01: everything was as before, to the last byte. Then mend the papers that say that Brave is out: look for `taken out`.
2. `apps/built/brave-1.101.68.tar.zst` is the file that the recipe names. It lies only on the owner's computer, and nobody knows whether building it again gives the same bytes, so **don't delete it**. With it there, Brave's tests run at once.
3. That version will be old by then. Enter the newest in the recipe and build it, which takes about 21 minutes to fetch and 2 hours and 16 minutes to compile.
4. Before anybody else gets it: Brave Software's yes in writing, for the name and the logo; a `Release` build, which needs `brave_services_key`; and an answer about licences for H.264 and AAC. All of it is under "Open questions".

### A day in it (stage 9)

Written on 2027-01-01, before anything was measured. Each item is a test of its own in `tests/axiom/day.rs`, by hand, because they need the Internet, the real Brave, `ffmpeg` and `pdftotext`. Each is run three times, and all three have to pass.

**The same for all:** Brave is the makers' own package, installed by `Get Brave` and started from the menu with no options of ours. 2,560 MB of memory, KVM, a fast core where the processor has slow ones too (added after measuring, see below), a save disk of 2,560 MB, the network open. At the beginning of every run `brave://sandbox` says `You are adequately sandboxed.`, and `/proc` says of every page's process that it has no rights, a filter, and a room for numbers that nobody else is in: the first is only what Brave believes. A page's process is a copy of Brave's zygote and can't be told from it by its line, so every process with that line is looked at, and only the zygote and its one helper may be otherwise.
**No program may end in a way that it didn't choose.** AXIOM shows a message only for a program that owned a window, and a page's process owns none, so AXIOM's log is searched for `no memory left`, `fault vec`, `ended by its own filter` and `ended by signal`. The last is there since this stage: a program that finds a fault in itself calls `abort`, and nothing told of that (`the_log_says_who_gave_up`). One exception, because it is known and does no harm: Brave's graphics process ends twice at the start, for want of `libGL.so.1`.

| Item | Passes when |
|---|---|
| Ten pages, without signing in | The title is there within 60 seconds, the wheel moves the page, and somebody who looks at the pictures finds its text and pictures right |
| A film | 60 seconds of VP9, 1280 by 720, 30 pictures a second, with a tone of 440 Hz in Opus, from the disk and as wide as the page. It plays to its end within 66 seconds, loses at most a tenth of its pictures, and at least 55 seconds of sound with 440 Hz, 9 more or fewer, reach the sound card |
| A download | 50 MB from a server inside AXIOM are in `/home/Downloads`, and after a restart their SHA-256 is right |
| 30 tabs | 30 different pages from the disk, each with 200 paragraphs and a script that holds 5 MB. Ctrl+Tab through all of them shows each one's title and colour within 20 seconds. Brave may load one again; one that crashed has no colour |
| A PDF | Ctrl+P, `Save as PDF`, the box for the file. After a restart `pdftotext` on this computer finds the words of the page |
| Copy and paste | Two lines with `ü` and `€` go from a page to Notes, and with one letter more from there into a page's field, unchanged to the byte |
| Eight hours | As below |

**The pages:** `en.wikipedia.org/wiki/Operating_system`, `github.com/rust-lang/rust`, `bbc.com/news`, `developer.mozilla.org`, `doc.rust-lang.org/book`, `openstreetmap.org`, `archive.org`, `news.ycombinator.com`, `duckduckgo.com/?q=weather` and the film "Big Buck Bunny" on `youtube.com`.
To spare: `rust-lang.org`, `gutenberg.org`, `kernel.org`. One of them takes the place of a page that wants to know first whether a person is there, or shows nothing but a question about cookies.

**Eight hours:** ten tabs stay open: Brave's own first one, eight pages from the disk and the page that is clicked. Pages from the Internet are opened and closed again, so that a site that grows by itself isn't taken for AXIOM. Every ten minutes one of the pages above, a page from the disk, the film, and a line to Notes and back. Every hour a download, a PDF, a picture of the screen, and a look at each of the eight pages from the disk, which have to be there with their title and colour; the download and the PDF before them are deleted first. Without a file for the sound: eight hours are more than a WAV holds.
Every minute, but not in the middle of the film, a line says how much memory is free, how large `/home` and `/var/tmp` are (both lie in memory), how many programs there are, and how long it took from a click on a page until its title had changed. It passes when

- no item failed twice in a row, and nothing ended as above;
- the median of free memory in the last hour is at most a tenth below that of the second hour, whatever holds it. Files that grow without end are a failure too: in the last three hours they grow by at most a tenth of what was free in the second;
- the median click takes at most twice as long in the last hour as in the first, and none took more than 10 seconds. About 200 ms of each are Brave's own (*guessed*: Chromium collects changes of a title for that long);
- AXIOM then turns off, and after a restart the last download and the last PDF are there.

**What was measured on 2027-01-01,** with Brave 1.101.68 from its makers, on a computer with 28 processors and KVM, up to nine AXIOMs side by side:

| Item | Before anything was mended | After, three runs or more |
|---|---|---|
| Ten pages | One run: all ten came, and the three to spare | Passed six times. Titles after 0.4 to 1.1 s; all thirteen looked at, and right |
| A film | Five runs: 307 and 308 of 1,800 pictures lost, and on fast cores 409 to 446, **failed** | On fast cores passed 53 times out of 53: 3 to 113 lost, and 440 Hz for a minute. On slow cores **failed** every time, see below |
| A download | Two runs: 50 MB in 5.3 and 5.5 s. Whether they were right wasn't looked at | Passed: 5.0 to 5.5 s, the SHA-256 right after a restart |
| 30 tabs | Five runs, one of them with 4 GB: nothing could be typed after the ninth tab, **failed** | Passed. The slowest was there after 0.2 s. 188 to 225 MB free with all 30, 101 at the least |
| A PDF | Two runs: the file was made. Its text wasn't looked at | Passed: 52 KB, `pdftotext` finds the words |
| Copy and paste | Two runs: the text arrived unchanged | Passed, unchanged to the byte |
| Eight hours | Not run | Once, in the night to 2027-01-02: all passed but memory. 19% less was free at the end, **failed**, waits for 40, see below |

"Before" has fewer than three runs: nothing behind the ninth tab could be measured until the first fault was mended.
After the two mends one PDF and one copy were still counted as failed, by the test and not by AXIOM: it didn't allow for a line that `pdftotext` breaks, and it didn't answer Notes, which asks about text that isn't saved.
The last three runs of each are with a stricter look at the processes and the log, after a review. In one of them a page stayed open because Ctrl+W did nothing (*guessed*: the page was still busy).
**The film passes on a fast core, and fails on a slow one.** AXIOM has one processor, and this computer, an i7-14700, has fast cores and slow ones. Where Linux puts AXIOM makes a difference, so it was measured on each kind, pinned, three to six films at a time beside each other:

| Pictures lost of 1,800, 180 may be | At first | Shadows mended | The sound's place mended too |
|---|---|---|---|
| On fast cores | 409, 409, 446 | 66 films: 8 of them lost 191 to 281, the others 2 to 147 | 53 films: 3 to 113 |
| On slow cores | 797, 829, 832 | 343 to 407 in six films, 238 to 370 in six later ones | 252, 278, 279, 283, 290, 301 |

The last two columns on slow cores can be compared only by the six later films, which took turns with the mended ones on the same cores: there no clear difference was seen. The films of the runs of `day_long` aren't among these.

The rule was written without thinking of this. On 2027-01-01 the owner decided that the film counts on a fast core; `day.rs` stays on those by itself. They were told then that slow cores were the only cause. They aren't: the first run of eight hours stayed on fast cores and failed after two, because two films in a row lost 285 and 181. That was the third fault below. **On a slow core the film doesn't pass,** with or without it. What would help there wasn't looked into.
Cores that share their work, or the computer's power, with others are slower too: beside up to nine more AXIOMs a film lost 186 on a fast core, with a first version of the third mend, and 455 to 707 on slow ones.

**The eight hours,** with `f9f2781`, from 21:38 to 05:39. Afterwards only the sound of programs with little waiting was changed; for blocks like Brave's the old and the new reckoning gave the same answers, in 12 million tries. With the last version the five other items passed once more, and the film was played six times on fast cores: 24, 26, 33, 60, 63 and 83 of 1,800 pictures were lost, and one had a hole of 16 ms in its sound. Every ten minutes' page, leaf and line to Notes came, 48 of each, and all eight downloads and PDFs; the last ones were there after a restart. Nothing ended by itself. 45 of 48 films passed.

| Hour | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| Free, MB (median) | 913 | 800 | 712 | 693 | 690 | 662 | 659 | 651 |
| `/home` and `/var/tmp`, MB | 147 | 210 | 267 | 275 | 276 | 293 | 293 | 294 |
| A click, ms | 213 | 212 | 214 | 214 | 214 | 214 | 214 | 214 |

- *Memory.* From the second hour to the last, 149 MB less were free, and the files had grown by 84. That is 19% less, where a tenth may be. **So this doesn't pass.** When the run was made, this spec and `day_long` allowed for what the files grew by, and then it is 8% and `day_long` said `passed`; the plan that the owner had approved didn't allow for it. On 2027-01-02 the owner decided that the plan's rule stays, and that this waits for 40, which takes files out of memory. What holds the other 65 MB wasn't looked for in this run. Most of it went in the second and third hour; in the last three the files grew by 1 MB and 11 MB went. In tries of ten minutes only pages from the Internet made anything grow: Brave's store, which has up to twice its bytes in memory. 140 MB were free at the least.
- *The films that failed* lost 370, 359 and 652, never two in a row. They fell into times when other programs kept this computer 61, 62 and 93% busy; during the 45 others it was 31% at the most, and they lost 2 to 89. That the one comes from the other is *guessed*.
- The slowest click took 0.3 s.

**Three faults, all in what was built already:**

- *The keyboard went to nobody.* Brave gives it to a bubble without a frame, which it opens at the tenth tab, to go back to the window around it. Around a bubble is only the screen, and the X server then gave the keyboard to nobody, for good. Now that means the window in front, as it does everywhere else (`a_bubble_that_goes_gives_the_keyboard_back`).
- *The shadows of windows took half of the time.* For every new picture the desktop mixed eight layers of shadow over the whole area of each window, which then covered them. With four windows that took 15 ms of the 33 that a film has for a picture. Now a shadow is only drawn where it is seen, and looks the same to the dot (`a_shadow_is_only_drawn_where_it_is_seen`).
- *The sound's place jumped.* Brave takes a film's time from how far the sound card has got, and `/dev/dsp` told that in whole pieces of 10 ms, sometimes two at once. How these jumps lay against the screen's pictures stayed the same for a whole film, so most films lost few pictures and some lost hundreds. Now the place moves evenly ("The place moves evenly" in [10](10-sound.md); `the_place_moves_evenly`).

Not AXIOM's: the bubble takes what is typed at that moment, once, and Brave leaves out a click on a page that it hasn't drawn yet (*guessed* for the second). No item fails because of an emoji that is an empty box, or of the button in the bar, which loses its light while a hint is up; both are in `docs/STATUS.md`.

## Stages

1. **`prctl` answers truthfully.** No other stage or spec needed. Built.
2. **The launcher's window** in AXIOM, with spec 07. The smallest of the three, so the first.
3. **Brave without its sandbox**, from Brave's own package on this computer, only to find what is
   missing. One page from the disk, then the web.
4. **The filter (4a), then rooms (4b).** Brave with its sandbox: `brave://sandbox` says so, and a hostile program can't get out.
5. **The launcher installs and starts a Craft app** as an AppImage.
6. **LibreOffice** opens, changes and saves a text and a table. Its files open the same on Linux. Built.
7. **The Brave recipe**: built from source, its sum recorded, that build used in all tests. Built.
8. **On from the start:** the full image, icons in the menu, links open in Brave, the launcher's recipe ("On from the start" above). Built. Before anybody gets that image: Brave's answer, and a `Release` build.
9. **A day in it:** ten named web pages, a video, a download, 30 tabs, printing to PDF, copy and
   paste with Notes ("A day in it" above). In QEMU: done but for memory in eight hours, which waits for 40. On the reference PC: open, waits for 40 and for drivers.

## Done when

- Everything in stage 9 works with the sandbox on, for 8 hours, on the reference PC.
- A fresh full image shows the ArtCraft launcher in the menu, which opens without a download, and
  `Get Brave`, which installs Brave. With Brave back on the image ("Putting Brave back"), both open without a download.
- PhotoCraft or another Craft app, installed by the launcher inside AXIOM, opens and saves a
  picture.

## Tests

Tests named here that need a Brave on the disk went with `b604829` and come back with it ("Putting Brave back"). Stage 9 uses the makers' own package.

- `others_go_on_when_many_end`: how long nobody else has a turn when hundreds of threads or programs end that are taken over and asked for signals.
- `prctl_tells_the_truth`: names, signals, children and flags compared with this computer's Linux through a small
  program; what is only true here (rights, filters, and each number from 0 to 100) against a list.
- `tests/xserver.rs`: every key of all ten keyboards with Shift, Caps Lock and the third level, read from the extension's map as libraries do, against `keys::gives`; what `xkbcomp` makes of the server; every answer of the three extensions; names that outlive the program that made them; what is held in another program's window; damaged requests.
- `far_ahead_is_not_over`: waiting until a time that is centuries ahead.
- `what_a_program_loads_by_name_comes_along`: the libraries and the two files beside them.
- `the_launcher_opens`: as under "Done when" of stage 2. Skipped where `/usr/bin/artcraft-launcher` is missing.
- `brave_shows_a_page`: as under "Done when" of stage 3, the server being one inside AXIOM. Skipped where the packed file of stage 7 is missing.
- `seals_hold`: every seal, alone and together, against everything it forbids, compared with this computer's Linux through a small program; also with a second program that has the memory.
- `a_number_is_opened_again`, `a_program_lists_its_threads`: compared with this computer's Linux in the same way.
- `a_programs_first_thread_ends_before_the_others`: a worker, and a sound that never ends.
- `the_wheel_scrolls_in_…`: the wheel in `kdialog`, `zenity` and `yad`, which go by XInput's version each in its own way.
- `a_programs_own_helper_draws_in_its_window`: the same inside AXIOM, with one whose name looks as if the first had started it.
- `tests/xserver.rs`: a process, one it started and one it didn't, each with every request there is on the first one's window.
- `filters_hold`: programs that switch on a filter and then try what it forbids, also after `exec`
  and from a second thread; every wrong argument; signal 31 to the last register; compared with Linux.
- `tests/filter.rs`, without QEMU: lists made at random never panic and never take more steps than they are long; this computer's Linux takes and refuses the same ones.
- `a_room_holds`: the hostile program of 4b. The same tries once without any room, where they must work.
- `brave_is_in_its_rooms`: the text of `brave://sandbox`, `/proc`, and the end of the zygote's number 1.
- `user_rooms`, `an_empty_root_is_empty`, `process_rooms`, `network_rooms`, `folders_are_shared`: every answer of the contract above, against a list from the manual pages. `tests/rooms.rs`: the rules, without QEMU.
- `tests/file_box.rs`, without QEMU: every row of stage 5's table, names that aren't text, and arguments made at random.
- `a_linux_program_asks_for_a_file`: `zenity` from Terminal opens, saves, is cancelled and refuses; the path is that very file, and a no to replacing one leaves it whole.
- `a_box_opens_over_the_app_that_asked`: two X11 programs, one of which starts `zenity`. Its box is in front of it, a click or a key brings the box back, the app hears neither key, pointer, wheel nor closing, and the other program goes on. An app that another one started has its own boxes, and one that nobody who started it is left of belongs to nobody. The name in the box, a new window of the app, a second box (16), and the end of the app, with which its box goes.
- `a_message_has_limits`: messages without end from a program; one from a script and from a service, and one when memory is short. That the watcher's own still comes is `one_given_up_is_told`.
- `an_app_that_cannot_start_says_why`: an AppImage that is too large, started without a terminal, shows a box with the same words; started by a script it shows none.
- `a_reason_takes_no_keys`: that message while somebody types into another program, and into the very one that is closed, and a second one of the same name.
- `an_app_that_axiom_closes_has_a_reason`: a program with a window that takes all memory is gone, and a message says why; one that ends by itself leaves none, and neither does one without a window.
- `a_craft_app_saves_a_picture`: stage 5 from the launcher's `Open` to the picture on the save disk, read on this computer. `a_full_disk_saves_no_half_picture`: the same with a full save disk. Both `SKIPPED` without the launcher, that AppImage or KVM.
- `libreoffice_saves_a_text_and_a_table`: stage 6 as under its "Done when". `a_full_disk_keeps_the_old_document`: a changed Word file and a full save disk. Both `SKIPPED` without LibreOffice or KVM.
- `a_window_fits_the_screen`: `hello-x --fits`, which asks for more than the screen, says how large it must be, and grows at the edge, also with a button held.
- `tests/xserver.rs`: what a window gets for every kind of hint, that the program is told, that asking again draws nothing, and that menus, hidden windows and windows inside others stay as they are.
- `gtk_finds_its_files_and_they_tell_nothing`, `usual_names_of_typefaces_lead_somewhere` (`cargo test --lib image`): the made tables name nothing but what belongs to every system, and what fontconfig answers for the usual names.
- `the_launcher_installs`, by hand (`--ignored`): from an empty `/home` to the open app over the real Internet, and with the network cut in between.
- `tests/apps.rs`, without QEMU: every line a recipe may and may not have, how old a version is, a missing and a changed file, and archives with links, `..`, devices, two files of one name, lies about sizes and random damage.
- "Get Brave": `tests/signed.rs` and `tests/get_brave.rs`, without QEMU, for signatures made by `gpg` and for lists, whole, changed and cut. `brave_is_fetched_at_the_first_start`, `what_goes_wrong_with_brave_leaves_nothing`, `not_now_is_remembered` and `brave_isnt_offered_where_it_has_no_room`, with a small made-up package from a server on this computer; `too_little_memory_loses_nothing`; `a_browser_finds_its_libraries` and `a_normal_disk_offers_brave` for the disk. By hand `the_real_brave`, over the Internet.
- `brave_says_whose_build_it_is`: the text of `brave://version`.
- `libreoffice_saves_a_text_and_a_table`: as under "Done when" of stage 6. `a_full_disk_keeps_the_old_document`: a Word file is changed and saved with a full save disk; the message, and the old file after a restart. Both `SKIPPED` without LibreOffice or KVM.
- `a_window_fits_the_screen`: a program with a window larger than the screen, one that grows, and one that must be larger; what it is told, and that its last row can be clicked.
- `tests/xserver.rs`: sizes with and without hints, hints with every kind of nonsense, a request that is cut to what is there already, menus and windows not yet shown, which nothing cuts; without a limit everything as in Xvfb.
- `src/image.rs`: a disk with GTK has the three files, none of them names anything but the base packages, and a disk without GTK has none; what `fc-match` makes of `fonts.conf`.
- Stage 9, by hand: `day_pages`, `day_video`, `day_download`, `day_tabs`, `day_pdf`, `day_clipboard` and `day_long`, as in "A day in it". On every test run, for what they found: `a_bubble_that_goes_gives_the_keyboard_back` (`tests/xserver.rs`) and `a_shadow_is_only_drawn_where_it_is_seen` (`tests/font.rs`).
- Stage 8. `tests/apps.rs`: what the workshop writes, icons, lies in an `App` file, `.tar.gz`, and `get.sh` with changed files and another key. `tests/open.rs`: every row of the table, and arguments made at random. `programs_come_forward`, `a_box_comes_forward_with_its_program`, `apps_are_in_the_menu`, `a_link_opens_in_an_app`, `what_a_link_opened_stays` with a small app made for the test, so that they run everywhere; `lies_under_apps_do_no_harm` for the menu, `lies_under_apps_open_nothing` for `open`, and `a_full_disc_has_its_apps`, as a CD and as a stick.
  With the real ones, `SKIPPED` without their files: `brave_opens_from_the_menu`, `the_launcher_opens_from_the_menu`, `a_link_opens_in_brave`, `a_link_in_the_launcher_opens_in_brave`, `brave_shows_a_pdf`, `brave_opens_after_a_hard_end`. By hand `a_full_image_shows_brave_and_the_launcher`.
- `attack`: `SCREEN` with any number (stage 6); `WIN_FOR` for another program's window, for nobody and with any number, messages of a megabyte (5); seals while another program has the memory, and thousands of threads listed (stage 3); filters with jumps outside, loads outside, 4097 instructions, a list at a kernel's address, thousands of lists let go at once, another program's thread through `tgkill`, a number with more than 32 bits, `int 0x80` and `sysenter` (4a);
  `attack_rooms`: rooms without end, `uid_map` written twice, by another and in pieces, rights that were given up, rooms that end while everything in them starts programs, every number (4b).

## Open questions

- **Will Brave Software allow a self-built Brave under its name, and give it keys for its lists?**
  Only the owner can ask. Default: build it, call it unofficial, give it to nobody outside the
  project until there is a written yes. Until then, and if the answer is no: "Get Brave" above.
- **A build for people needs `brave_services_key`,** and H.264 and AAC, which Brave always builds in, may need a licence before the build is passed on. Both go into the same question to Brave Software.
  Default until then: `Static`, for tests only.
- Where does the build run? GitHub's free runners don't have the disk or the hours. Default: the
  owner's computer, by hand, until there is something better. So it was in stage 7.
- The launcher's paid parts? The apps it installs are free; making pictures with AI in ArtCraft
  uses services that cost money. Default: AXIOM says nothing and pays nothing; the launcher tells
  people itself.
- MIT-SHM makes drawing faster. Default: no. Measured in stage 9: while a film of 1280 by 720 runs, the X server takes 12 of 100 parts of the processor, and the film stays within its limit without it on a fast core. On a slow one it doesn't, and whether this would be enough there isn't known.

## Documents to write from

- `brave/brave-core`, `README.md`, and the pages "Linux Development Environment" and "Brave
  Release Schedule" in `brave/brave-browser`'s wiki. Chromium's "Checking out and building
  Chromium on Linux" and "Linux Sandboxing".
- `storytold/craft-launcher`, `README.md`.
- `man 2 seccomp`, `man 2 prctl`, `man 7 user_namespaces`, `man 7 pid_namespaces`, `man 2 clone`.
- McCanne and Jacobson, "The BSD Packet Filter" (1993), for the instructions.
