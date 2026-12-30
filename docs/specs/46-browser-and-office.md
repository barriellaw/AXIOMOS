# 46. Brave, the ArtCraft launcher and LibreOffice

**Status:** Stage 1 built 2026-12-30 (`eae3b97`, `f6dcf40`): `prctl` does what it says or is refused. Stage 2 built 2026-12-30 (`cd8f6c3`, `cca8744` and the commit after it): the ArtCraft launcher's window opens, and typing finds an app. The rest is not built. Stage 3 is next.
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
| `system/userland/src/bin/{seals,hello-x}.rs`, `winrun/kernel.rs`, `src/image.rs` | Stage 3: what tests use, the first thread that ends, the libraries |
| `system/userland/src/bin/xserver/{tree,xi,main}.rs` | Stage 3: a program of several processes, XInput 2.2, the first list of devices |
| `system/userland/src/bin/xserver/{xkb,randr,present}.rs` | **new**, stage 2. The keyboard, the screen and a window's size as newer programs ask for them |
| `src/image.rs` | `add_libraries`: what programs made with winit load by name |
| `system/kernel/src/filter.rs` | **new**. Runs a program's filter over its calls |
| `system/kernel/src/sys.rs` | `prctl` answers truthfully; `seccomp`, `capget`, `capset`, `unshare`, `clone3`, `sendmmsg`, `recvmmsg`, `mincore`, `inotify`, `chroot` |
| `system/kernel/src/task.rs` | A program's filter, its rights, its room |
| `system/kernel/src/fs.rs` | `/proc/self/maps`, `smaps`, `mountinfo`, `/proc/N/task/M/...`, a small `/sys` |
| `system/kernel/src/desktop.rs` | What opens a link and an `.html` file |
| `tests/apps.rs` | **new**. Ignored unless asked for, because of the size |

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
| 21, 22: filter | **22 until stage 4, before any address is looked at.** Browsers ask with a bad address, and take 14 for "there are filters" | |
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

**Known and left:** the launcher brings its own title bar and gets AXIOM's too; a window higher than what is free ends behind the taskbar; a click carries no shift keys, so the program that gets the keyboard by one hears first of those at the last key, and of the right ones before the next.

**Done when** the window shows its list of apps as on Linux, a click and a word typed into its search box do what they do there, also on a German keyboard, and closing it ends it with 0.

### Brave's window (stage 3)

Brave 1.101.68, from its package on this computer, was started in AXIOM on 2026-12-30 with a draft of what follows, its sandbox off. A page from the disk was there after 2.3 seconds; a click and
a typed word did what they should; `https://example.com` came too. With 1 GB of memory, the processor alone drawing, and none of the things in the list at the end. What it can't do without:

**Memory with seals.** `memfd_create` (319) takes 1 (closed by `exec`), 2 (seals allowed), 8 (never a program; seals allowed too) and 16 (may be one), 8 and 16 not together. Any other bit: 22, also 4, which asks for large
pages. The name is read (14; 22 when longer than 249 bytes) and kept nowhere. Its mode is 0777, or 0666 with 8. `fcntl` 1033 adds seals and 1034 tells them, for such memory only: 22 for everything else.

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
the same opening, with the old rights: Brave asks this way for one that can only read, looks, and stops. The last three led to whichever program had looked at `/proc` last, and `echo x > /dev/stdout` into a pipe replaced that name with a file, for everybody. What isn't a file (a pipe, a terminal, a
socket) stays the same opening. The flags count as in any `open`: a file isn't a folder (20), a folder isn't written (21), no link followed (40), nothing there before (17), emptied when asked. The new opening keeps the old one's path, by which `mmap` knows what is kept on a disk.
A number that isn't open is 2. It is written in one way only: no zeros before it, no sign, and none above 32 bits.
**So a number that can only read protects nothing:** whoever has it can open it again for writing, here as on Linux. Only seals do.

**A program's threads.** `/proc/N/task/M` with `comm`, `stat` and `status` (with `Tgid` and `NSpid`), for each thread M that hasn't ended. The folder `task` counts as many links as threads and two more (`stat`, or `fstat` on it), by which programs find out whether they have only one.
A folder held open shows what was there when it was opened. Writing there is refused (13): it would be lost, and `pthread_setname_np` would say that it had worked. Error 12 when there isn't memory for the list.
`/proc` is made anew at each look. From now on a look fills only the folder of the program it leads to, `task` only when it leads there, and of the threads only the one it leads to. Before, each look cost everything about all programs.
Windows programs whose first thread ends (`ExitThread`) waited for this folder to have one thread, and ended at once as there was none. `winrun` counts the program's own threads now: the one that plays a sound isn't one.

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

**The libraries.** A program that carries the name `libxkbcommon-x11.so.0` in it, but in no list, opens its windows as this one does: winit, which most window programs written in Rust use. `add_libraries` then puts beside it
`libX11.so.6`, `libX11-xcb.so.1`, `libXcursor.so.1`, `libXi.so.6`, `libxkbcommon.so.0`, `libxkbcommon-x11.so.0`, and, where it also has `vkGetInstanceProcAddr` in it, `libvulkan.so.1`, `libvulkan_lvp.so` and its file in `/usr/share/vulkan/icd.d`
(the library's own name isn't in the launcher in one piece). Wherever `libxkbcommon.so.0` goes, the folder `/usr/share/X11/xkb` goes too, with one small file: the library doesn't start without it and reads nothing there. That makes the start-up disk about 200 MB
larger, most of it LLVM, and only when such a program is on it.

**Waiting for a time far ahead.** Mesa waits for the next picture until a time that is nearly 300 years ahead. A time that a program gives is never allowed to run over in the kernel, or it is over at once.

**Known and left:** the launcher brings its own title bar and gets AXIOM's too; a window higher than what is free ends behind the taskbar; a click carries no shift keys, so the program that gets the keyboard by one hears first of those at the last key, and of the right ones before the next.

**Done when** the window shows its list of apps as on Linux, a click and a word typed into its search box do what they do there, also on a German keyboard, and closing it ends it with 0.

### Brave's window (stage 3)

Brave 1.101.68, from its package on this computer, was started in AXIOM on 2026-12-30 with a draft of what follows, its sandbox off. A page from the disk was there after 2.3 seconds; a click and
a typed word did what they should; `https://example.com` came too. With 1 GB of memory, the processor alone drawing, and none of the things in the list at the end. What it can't do without:

**Memory with seals.** `memfd_create` (319) takes 1 (closed by `exec`), 2 (seals allowed), 8 (never a program; seals allowed too) and 16 (may be one), 8 and 16 not together. Any other bit: 22. The name is
read (14; 22 when longer than 249 bytes) and kept nowhere. `fcntl` 1033 adds seals and 1034 tells them, for such memory only: 22 for everything else.

| Seal | From then on, error 1 for |
|---|---|
| 1 | any new seal. There from the start unless 2 or 8 was asked for |
| 2, 4 | making it shorter; making it longer, also by writing behind its end |
| 8 | writing, clearing, and a shared place in memory that can be written. 16 (busy) while any program has such a place, also one that it only reads now but opened for writing |
| 16 | the same, but the places that are there go on |
| 32 | changing whether it is a program (`fchmod`). There from the start with 8. Added to memory that is one, it brings 2, 4, 8 and 16 along |

Adding needs a number that can be written (1), and other bits are 22. A sealed file's shared place can't be made writable later (`mprotect`: 13). A seal is never taken away. Between programs that share memory this is a promise:
whoever checks it and then reads twice relies on it. So every way to a file's bytes goes past the seals: `write_at`, `truncate`, `zero` and `replace` in `fs.rs`, and the pages.

**A number opened again.** Opening `/proc/self/fd/N`, `/dev/fd/N` or `/dev/stdin` gives a file or a folder a new opening, with the rights asked for, at its beginning, as Linux does. Until now it was the same opening, with the old
rights: Brave asks this way for one that can only read, looks, and stops. What isn't a file (a pipe, a terminal, a socket) stays the same opening as before. The flags count as in any `open`: a file isn't a folder (20), a folder isn't written (21),
no link followed (40), emptied when asked.

**A program's threads.** `/proc/N/task/M` with `comm`, `stat` and `status` (with `Tgid` and `NSpid`), for each thread M that hasn't ended. The folder `task` counts as many names as threads and two more, by which programs find out whether they have only one. It is filled only when
a path goes into it, and only that program's: otherwise each look at `/proc` would cost all threads there are. Error 12 when there isn't memory for the list.

**The window server.**

- XInput says 2.2 to whoever asks for that or more. What is new there is touch screens and turning wheels smoothly, and no device here has either, which its lists say. Brave takes no mouse events at all below 2.2.
- The first version's list of devices names the two that the second one's has, without saying what they can do. Brave ends when it is empty.
- **A program can be several processes,** and a browser draws from one of its own. So 07's rule, that programs can't reach each other, gets one exception: a connection may *look at the size of* and *draw in* a window of its own process or of one that started it, directly or through up to 15 others.
  That is `GetGeometry`, `GetWindowAttributes`, `QueryTree` (without what lies in it), `CreateGC`, and as the place drawn on `CopyArea`, `CopyPlane`, `PutImage` and the others from 64 to 77. `ChangeWindowAttributes` is taken when it only asks to hear of the window's size, and nothing is told.
  Everything else stays refused as if the window weren't there: what is in it, its keys, its properties, other windows made in it, changing or closing it. The other way round nothing is allowed: a browser can't draw in what it started, nor two programs that one shell started in each other.
  So a program that a browser starts can draw over the browser's window, as it could end it. It can't read it.
- Which process a connection is comes from the kernel (`SO_PEERCRED`), and who started it from `/proc`, asked for once for a connection, when it first names a window that isn't its own. The core asks `Desktop` for it.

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

1. **`prctl` answers truthfully.** No other stage or spec needed. Built.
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

- `others_go_on_when_many_end`: how long nobody else has a turn when hundreds of threads or programs end that are taken over and asked for signals.
- `prctl_tells_the_truth`: names, signals, children and flags compared with this computer's Linux through a small
  program; what is only true here (rights, filters, and each number from 0 to 100) against a list.
- `tests/xserver.rs`: every key of all ten keyboards with Shift, Caps Lock and the third level, read from the extension's map as libraries do, against `keys::gives`; what `xkbcomp` makes of the server; every answer of the three extensions; names that outlive the program that made them; what is held in another program's window; damaged requests.
- `far_ahead_is_not_over`: waiting until a time that is centuries ahead.
- `what_a_program_loads_by_name_comes_along`: the libraries and the two files beside them.
- `the_launcher_opens`: as under "Done when" of stage 2. Skipped where `/usr/bin/artcraft-launcher` is missing.
- `brave_shows_a_page`: as under "Done when" of stage 3, the server being one inside AXIOM. Skipped where `/opt/brave.com/brave` is missing.
- `seals_hold`: every seal, alone and together, against everything it forbids, compared with this computer's Linux through a small program; also with a second program that has the memory.
- `a_number_is_opened_again`, `a_program_lists_its_threads`: compared with this computer's Linux in the same way.
- `a_programs_first_thread_ends_before_the_others`: a worker, and a sound that never ends.
- `the_wheel_scrolls_in_…`: the wheel in `kdialog`, `zenity` and `yad`, which go by XInput's version each in its own way.
- `a_programs_own_helper_draws_in_its_window`: the same inside AXIOM, with one whose name looks as if the first had started it.
- `tests/xserver.rs`: a process, one it started and one it didn't, each with every request there is on the first one's window.
- `filters_hold`: programs that switch on a filter and then try what it forbids, also after `exec`
  and from a second thread; compared with Linux.
- `tests/apps.rs`, with `AXIOM_APPS=1`: each app starts, shows its window, does one thing. Prints
  `SKIPPED: <name>` when the files aren't there.
- `attack`: seals while another program has the memory, and thousands of threads listed (stage 3); filters with jumps outside, loads outside, 4097 instructions, a list that changes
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
