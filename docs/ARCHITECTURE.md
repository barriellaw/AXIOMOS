# Architecture

How AXIOM is put together. Paths are relative to the repository root.

## The idea

The kernel speaks one interface: Linux system calls, with Linux numbers. Unmodified Linux
programs therefore run directly. Every other kind of program is handled by a translator that
is itself an ordinary Linux program:

```
Linux program  ─────────────────────────────►  kernel (Linux system calls)
Windows .exe   ──►  /axiom/winrun  ──────────►  kernel
DOS .com/.exe  ──►  /axiom/dosrun  ──────────►  kernel
.deb .rpm AppImage ► /axiom/unpack  ─────────►  kernel, then the program in it
```

Adding support for another system means writing another translator, not changing the kernel.
The kernel adds eighteen calls of its own (`0xA000` to `0xA00F`, `0xA029` and `0xA02A`) so that translators can put
windows on the desktop, share the clipboard and let a person choose a file.

## From power-on to desktop

1. **Firmware** loads `EFI/BOOT/BOOTX64.EFI` from the FAT32 disk.
2. **Loader** (`system/loader/src/main.rs`, `efi_main`):
   - sets aside 64 KB where the kernel's messages outlive a restart, at a fixed place (`keep`, `system/kept.rs`);
   - listens for a second whether the person holds Shift (a safe start) or presses Escape (`menu`), unless a script is to run (`choose`). After
     three failed starts the menu opens by itself;
   - reads the list of files, `/axiom/files`, if the kernel will be able to read this disk by itself
     (`files_for_later`: a virtio disk, in QEMU). If it won't, or anything about the list is wrong, it
     reads every file into memory now (`read_dir`). A start from a CD always goes this second way;
   - loads `/axiom/kernel.elf`;
   - measures the processor's tick rate over 20 ms, reads the clock, finds the screen;
   - builds page tables: all physical memory mapped at its own address and again at
     `PHYS` (`0xFFFF_8000_0000_0000`), in 2 MB pages; the kernel's segments at the addresses
     its ELF header asks for;
   - leaves the firmware's boot services and jumps to the kernel with a `BootInfo` pointer.
3. **Kernel** (`system/kernel/src/main.rs`, `start`), in this order: `tty::keep` (takes over what the last start said), `arch::init`,
   `mem::init`, `desktop::init` (so that there is a screen to say what goes wrong), `dev::disks`, `random::init`,
   `lazy::init`, `fs::init`, `ps2::init`, `dev::network`, `desktop::letter` (the welcome text),
   `save::init`, `random::keep` (the secret from the last start), and then `/var/log/last-start.txt`, if anything was kept.
4. Then one of two modes:
   - **Desktop**: `start_services` starts `/axiom/services watch`, and `desktop::welcome()` opens the Programs window.
   - **Script**: when QEMU passes a `fw_cfg` entry named `opt/axiom/script`, the kernel saves
     it as `/tmp/script`, runs `/axiom/shell /tmp/script` on the serial line, prints
     `script finished with N` and powers off. The tests use this.
5. The main loop repeats `desktop::tick()`, `services()` (looks after the watcher), `save::tick()`, `random::tick()`, `task::run_all()`, and `arch::idle()` when
   nothing was busy.

**After a crash** `panic` notes it in the kept memory, logs the reason, shows it for 30 seconds or until a key, and restarts the
computer. The next start finds the messages in that memory, because a restart leaves memory as it is; losing power doesn't. It believes
nothing there before `Kept::sound` has checked it, and even then whatever ran before may have written it. `power` notes that the stop was
on purpose, and the first picture of the desktop that the start came that far, so the next start can tell a crash, a reset and a wish apart.
The text stays with the start that said it: if the next one ends in the loader, the one after that still reports it.
A start counts as failed until the desktop has been up for a minute. The loader counts them in the same memory, also the
ones that never reach the kernel, and offers a safe start after three.

**A safe start** is a bit in `BootInfo.flags`, which `safe()` in `main.rs` reads. The loader then leaves the screen's mode alone, and the kernel never
touches the network card. The watcher gets `--own` and starts only AXIOM's own services. A driver that the desktop doesn't need, or a program that starts by itself, asks `safe()` and stays off.

`BootInfo` (`system/bootinfo.rs`) is the whole contract between loader and kernel. Both
compile the same source file through `#[path]`. Change it in one place and both follow.

## Memory

| Range | Use | Defined in |
|---|---|---|
| `0x1000` to `mem::USER_TOP` (`0x7FFF_FFFF_F000`) | A program's own memory | `mem.rs` |
| `exec::STACK` to `USER_TOP` | First thread's stack (8 MB) | `exec.rs` |
| `0x5555_5555_4000` | Where a position-independent Linux program is placed | `exec.rs` |
| `mem::CLOCK` (`0x7FFE_0000`) | The page Windows programs read the time from | `mem.rs` |
| `PHYS` (`0xFFFF_8000_0000_0000`) | All physical memory, for the kernel. Its own code and constants can only be read here (`protect_kernel`) | `bootinfo.rs` |
| `SCREEN` (`0xFFFF_A000_0000_0000`) | The screen | `mem.rs` |
| `DEVICES` (`0xFFFF_A040_0000_0000`) | Device registers, uncached (`mem::device`) | `mem.rs` |
| `HEAP` (`0xFFFF_C000_0000_0000`) | The kernel's own heap | `mem.rs` |
| `0xFFFF_FFFF_8000_0000` | Kernel code and data | `system/kernel/link.ld` |

- Each program has a `mem::Space`: a page table and a list of `Region`s. Pages are brought in
  on first use by `Space::fault`, from a file or as zeroes.
- Shared memory: the pages belong to the file (`Data::Shared` in `fs.rs`), and a region points at it
  (`Back::Shared`). Bit 10 of a page entry, `NOT_OURS`, marks them, so that no program frees them. `fork`
  leaves them out, and the child brings them in itself. They go when nobody has the file any more.
- Everything else is shared until somebody writes. `fork` gives both the same pages, and a page of a start-up file that is only read is the kernel's own (`Node::frame`): from
  `lazy.rs`, or from the loader when it read all files, and those have bit 10 too. Bit 11, `COPY`, marks such a page. It can never be written, whatever its region allows;
  `Space::fault` makes the copy, or gives the page itself to the last one who has it.
- `mem::USERS` counts who has each page beyond the first, one number for each place in a page table. `lazy.rs` is one of them (`KEPT`). `free_frame` takes one away and frees the page
  after the last; giving back a free page stops the kernel. What programs have of the kernel's pieces of files isn't free memory (`shown`).
- A file becomes shared when a program maps it that way. Only memory files and files in places that
  aren't kept can be shared for writing: `save` can't see a change made through memory.
- A futex in shared memory is known by its place in the computer's memory, any other by its address.
- The kernel keeps the last 16 MB of free memory for itself (`alloc_user`). It can't recover from
  running out, so whatever it keeps for a program asks `mem::tight` first. Only the watcher over services may use some of it (`needed`).
- A program for which there is no memory (`Fault::NoMemory`) is closed with signal 9 and a message that says so. In a system call it is error 12.
- `mem::init` cuts the 2 MB pieces of `PHYS` that hold the kernel's code and constants into pages and takes the right to write from them. `mem::entry` knows
  no large pieces: for an address in `PHYS` there are `piece` and `page_of`.
- The kernel's heap hands out slots of 16 to 2,048 bytes and, above that, whole pages with an unmapped one behind them. The first two words of a free slot are the next
  slot and a check, both turned over with two random numbers and the slot's address. A wrong check, or something given back twice, stops the kernel with a message.
  It finds accidents. It doesn't stop somebody who can already write where they like. Spec 64 lists what it misses.
- QEMU is started with 1024 MB (`src/lib.rs`), and by `cargo run` with a window or with kept files with 2560 (`src/main.rs`), which installing Brave needs (46).

## Programs and taking turns

- `task::Proc` is what the threads of one program share. `task::Task` is one thread.
- Scheduling is cooperative inside the kernel and timed outside it: `task::run_all` gives each
  thread a turn; a timer tick that lands in a program ends its turn (`slice_over`).
- A program has two ways into the kernel, `syscall` and `int 0x80`. The second has the numbers of 32-bit Linux (`sys32.rs`), and programs of both widths can use it. Both end in
  `sys::made`, which asks the program's filters, carries the call out once in `sys::call`, and leaves through `sys::leave`. The way back is always `iretq` (`trap_return`).
- The selectors are those of Linux: `0x33` for 64-bit code, `0x23` for 32-bit code, `0x2B` for data. Any program can jump from one kind of code into the other.
  Whether a program is a 32-bit one says only its memory, which then ends below 4 GB (`Space::top`).
- A system call that has to wait calls `task::block()`, which lets others run and fails with
  an interrupt error when a signal arrives. A waiting thread still gets its turns, to look again.
- A thread that waits only for a time, a signal or a futex calls `task::doze()` instead and gets no
  turns until then. Whoever ends such a wait early has to clear `Task::wake_at`.
- `task::alarms` rings `alarm` and `setitimer` once per round, before anyone gets a turn.
- epoll (`system/kernel/src/wait.rs`) is a list of open files that is asked again every turn. To
  report edges it compares `Open::arrivals`, two counts that go up when something comes in or room
  appears. timerfd and signalfd are kinds of open file (`fs::What`).
- A local socket (`system/kernel/src/sock.rs`) is a queue of messages: bytes, open files, and who
  sent them. Sending puts a message in the other side's queue. A stream joins messages, but never past
  one that carries files. A name in the file tree (`Kind::Sock`) holds its socket weakly; names
  without a file are in a table.
- An open file may sit in a message and nowhere else. A socket that has sockets waiting in it can't be
  sent, nor can one be sent to a socket that is on its way (`Sock::may_take`). So they can't form a loop
  that is never freed, or a row that needs more stack than the kernel has when it is.
- An Internet socket is the same `Sock` with an `inet::End` in it. What arrives goes into the queue every
  socket has, so receiving hardly differs. See "The network" below.
- A file's name is a `String` in the kernel, and any bytes for a program. `system/kernel/src/name.rs` keeps each byte that isn't part of a letter as a sign of its own
  (U+10FE80 to U+10FEFF) and gives the byte back. `sys::path` reads every path, `name::raw` writes every name, `name::shown` is for people. The save disk has the kernel's form.
- File locks (`system/kernel/src/lock.rs`) belong to the file, not to its path, and are gone with it. The file has no kernel in it, so
  `tests/locks.rs` includes it. A lock on a whole file belongs to the open file and goes in `Drop for Open`. A range belongs
  to the program and goes when it closes any number for that file (`sys::shut`) or ends (`Proc::locked`).
- `sys::leave` runs on every return to a program. It ends the program or delivers its signals.
- Signals wait in a `Waits` (`system/kernel/src/signal.rs`), the program's or a thread's, each with what its sender said (`Told`). A handler, a signal file and call 128 all get that with `Task::take`. A timer that rang (`Ring`) isn't in there: it
  marks itself, and `Waits::rung` only says that there is one, so that two timers with one signal give two. How often it rang is counted when it is delivered. `Proc::plan` notes when the next one is due, and `task::alarms` looks at nothing else.
- A program can put filters over its own calls (`seccomp`, `prctl` 22). `filter.rs` checks a list once and runs all of a thread's lists before each call; `filtered` in `sys.rs` does what the strictest says, before anything else looks at the call. The lists hang on each other
  (`Lists`), and threads and children share them; `exec` keeps them. Only a program that gave up new rights (`prctl` 38, `Task::bound`) may, so that no filter can be put over a program that has more rights. It can go no way round: the only door into the kernel is `syscall`.
- A program can shut itself in (46). `rooms.rs` knows the rules and imports nothing from the kernel; four things hang on programs and threads:
  - `Proc::users`, a user room: what users are called, and over what `Task::rights` count. It keeps nothing safe by itself. `/proc/N/uid_map` and its kin are open files of their own kind (`Kind::Map`).
  - `Proc::room`, a process room (`Numbers`). In the kernel a number is always the outermost one. `Task::shown` and `Task::meant` translate it where a program reads or names one, and `named` in `sys.rs` finds a program that way. What waits in a queue keeps the outermost number until somebody reads it.
    Number 1 takes over the orphans of its room (`adopter`) and hears only signals it has a handler for. When it ends, `end_room` ends everybody in there in one walk, and `Proc::told` holds back how it ended until the last one is gone.
  - `Task::wires`, a network room. There is nothing in it. A socket keeps the one in which it was made, and `inet::all`, which everything that arrives asks, knows only sockets of the outermost one.
  - `Base::void`, an empty root. A `Base` (folder, mask for new files, root) is shared by whoever was made with `CLONE_FS`; so a helper can put its maker into the empty root.
- Every path of a program is a `Way`: where it leads (`Spot`: the text, and in which of the two trees) and for whom (`Eyes`: which root it has, and which room it sees in `/proc`). `path_at` in `sys.rs` makes them. The functions in `fs.rs` that take only a text are for the kernel's own look-ups, which never go by a program's root.
- What a program may have is in `Proc::limits`; children get a copy. Nothing is counted along the way: `task::may_add` counts threads and programs when `clone` asks, `room_for` looks for a free file number, `Space::within` adds up memory and `Space::private` the part that can be written. The watcher over services sets limits 2 and 7 in `child`, last before `execve`.
  64 programs are kept back for the watcher and for what the kernel started (`Proc::first`), so that a person can still open a terminal and put things right.
- Signals 19 to 22 stop a program: all its threads stay in `sys::leave`, or in the middle of the call they wait in, until 18 or 9. `task::send` is the only way a signal gets to a program,
  because 18 and the ones that stop take each other's place. `task::tell` lets the parent know, and `Proc::report` holds what `wait4` and `waitid` haven't told yet.
- `task::ask_front` is asked before a program reads its own terminal or changes it. Whoever isn't in front (`Tty::pgrp`) is stopped there and asks again later. When the last program that could
  bring a stopped group back ends, the group gets signals 1 and 18 (`task::orphaned`). Its children go to the nearest program above it that asked for that with `prctl` (`adopter`), else they have no parent. A child that
  asked for a signal then gets it when the thread that made it ends (`mourners`). The name in `/proc/N` (`Proc::comm`) is the program's own choice; `Proc::name` is AXIOM's, from its file.
- A program that does something impossible gets a signal. If it has no handler, only that
  program ends, and `task::fault` tells the console why in plain words.

## The network

| File in `system/kernel/src/net/` | Holds |
|---|---|
| `wire.rs` | Reads and builds packets. No kernel in it, so `tests/packets.rs` can include it |
| `tcp.rs` | One end of a TCP connection: segments and the time go in, segments and bytes come out. No kernel either |
| `card.rs` | The virtio network card. It only ever gets the driver's own pages |
| `mod.rs` | The address, asked for at start; who is where on the cable; what happens to a packet |
| `inet.rs` | Internet sockets, called from `sock.rs`, and the list of connections |

- `dev::poll` runs from the main loop: it takes what the card received and sends again what was lost. No
  program is running then, so nothing it calls may use `task::cur()`.
- A packet from one program here to another goes into a queue, which `net::settle` empties in a loop. It never
  calls back in, because a kernel stack is small.
- A connection (`Line`) belongs to a list and not to its socket. It has to say goodbye after the program is gone, for
  10 minutes at most.
- TCP takes every byte it promised room for, even when the socket's queue has become fuller since. Taking less
  makes the other side wait for a timer.
- Nothing from outside is believed without a reason: a sender that claims to be AXIOM, an answer about a
  neighbour that nobody asked for, or word that something was lost which AXIOM never sent.
- The disk gets Mozilla's public list of certificates from `system/certs`, and never this computer's own, which
  could have private ones in it. Linux programs read all of it in `/etc/ssl/certs`; AXIOM's own read `/axiom/roots.pem`,
  without those that Mozilla trusts only in part.
- Windows programs reach all this through `winrun/net.rs`, which calls the Linux sockets and translates the numbers.

## Starting a program

`exec::exec` in `system/kernel/src/exec.rs`:

1. `identify` looks at the first bytes and the file name and returns an `About`: the `Family`
   (`Linux`, `Windows`, `Dos`, `Script`, `Mac`, `Android`, `Package`, `Other`, `Document`, `Picture`), a label, and
   a `problem` in plain words if AXIOM can't run it.
2. A problem stops here with that text. The shell and the desktop show it.
3. `Windows`, `Dos` and `Package` files are not loaded by the kernel. The command line is rewritten to
   `/axiom/winrun <file> ...`, `/axiom/dosrun <file> ...` or `/axiom/unpack <file> ...` and the loop runs again.
4. Scripts are rewritten to their `#!` program, or `/bin/sh`.
5. A Linux program, of 64 or 32 bits, is parsed (`Elf::parse`), checked (`Elf::fits`), mapped (`Elf::map`), and
   given a stack with arguments, environment and the auxiliary values Linux programs expect.
   A dynamic program's loader (its `PT_INTERP`) is mapped as well and started first. For 32 bits only static ones yet, with words of 4 bytes on that stack.

The same `identify` feeds the Programs window's labels and the `EXPLAIN` system call.

## Files

`system/kernel/src/fs.rs`.

- Files from the start-up disk stay there (`Data::Later`). `lazy.rs` reads them in pieces of 64 KB when
  they are used, and keeps the pieces in at most half of memory. `mem::alloc_frame` takes them back when
  fewer than 8192 pages are free, so `mem::usage` counts them as free. If the loader read everything,
  the files are used in place (`Data::Disk`).
- New or changed files are `Data::Own`, whole in memory, and `save` keeps them (next section).
- `fs::init` creates `/dev`, `/tmp`, `/proc`, `/bin`, `/etc`, `/home`, `/programs`,
  `/usr/bin`, `/var/tmp`, `/root`, a few `/etc` files, and the device files.
- `/axiom/links` is a text file written by `build.rs`: one link per line, `where what`.
  `fs::init` turns each into a symbolic link. This is how `/bin/sh` and the BusyBox commands
  appear.
- `/proc` is refreshed on demand (`refresh_proc`), and only what the path leads to: one program's folder, one thread's. The others are there with nothing in them until somebody looks into them.
- `/dev/stdin`, `/dev/fd/N` and `/proc/self/fd/N` end at a number of the program's own. `walk` in `fs.rs` looks for one each time a link was followed; `find` gives what is open there, and `open` makes a new opening when it is a file.
- Memory from `memfd_create` can be sealed (`Pages::seals`): what a seal forbids is asked with `Node::unsealed`.

## Keeping files

`system/kernel/src/save/`. The start-up disk is never written to. A second disk, the save disk,
holds a log of what became different, and `save::init` puts that back on top at every start. The
layout is in `docs/specs/05-persistent-files.md`.

- `mod.rs` walks the tree and compares each path's node number, version, mode and time with what
  it last wrote. `save::tick` does this 2 seconds after the last change, or 30 seconds after the
  first. `sync`, `fsync` and turning off do it at once. Nothing else in AXIOM runs meanwhile.
- `format.rs` has the layout and uses nothing from the kernel. The launcher and the tests compile
  the same file.
- A save is one batch and counts only when its end is on the disk. When a half of the disk is
  full, a compact copy goes to the other half, and only then does a new header point there.
- `/tmp`, `/var/tmp`, `/proc`, `/dev` and `/axiom` are not kept.
- The kernel never formats a disk: `axiom_host::new_save` does. A disk without AXIOM's header is
  left alone.
- After an error, or when the log couldn't be read to its end, nothing more is written until the
  next start.

## The disk

`build.rs` lays out this tree and exports its path as the `AXIOM_SYSTEM` compile-time
variable. `axiom_host::make_disk` adds `programs/` from the repository and the shared
libraries those programs need.

```
EFI/BOOT/BOOTX64.EFI      loader
axiom/kernel.elf          kernel
axiom/shell               command line (also /bin/sh)
axiom/winrun              Windows translator
axiom/dosrun              DOS translator
axiom/unpack              opens .deb and .rpm packages and AppImages (also /bin/unpack)
axiom/file-box            answers to `zenity`: shows AXIOM's box for a file (also /usr/local/bin/zenity)
axiom/links               symbolic links to create at start
axiom/files               where every file lies on the disk; written by src/image.rs, layout in system/list.rs
bin/busybox               copied from this computer when it has one
programs/hello-linux      samples
programs/hello-windows.exe
programs/clicker.exe
programs/hello-dos.com
programs/colours.com
lib/x86_64-linux-gnu/...  shared libraries, found by image::add_libraries
apps/<name>/<version>/... only with --apps: what apps/built/ has, checked and unpacked by src/apps.rs
apps/<name>/App, Icon     what the menu, Files and /axiom/open know about it, written by src/apps.rs
```

`image::add_libraries` reads each ELF file's needed-library list and copies those libraries
from this computer, then repeats for the libraries themselves. A
program that needs other support files (Python's standard library, for example) will start and
then fail. For GTK there is `add_gtk`: it makes the tables without which GTK 3 ends a program (kinds of files, descriptions of
settings, the reader for SVG) from what belongs to every system. This computer's own tables name what is installed here and never get on a disk.

Large programs by others come as recipes (46): `apps/<name>/recipe.toml` names a packed file in `apps/built/`, its SHA-256 and what starts it. `src/apps.rs` checks the sum, unpacks the file with the
readers that `unpack` uses inside AXIOM, and gives the disk either all of it, under `/apps/<name>/<version>/`, or nothing. The libraries its programs need come from this computer, by `add_libraries`. Such a file is built by hand, by `build.sh` beside the recipe, or got from its makers and checked, by `get.sh`, and is never in git.

Beside the version's folder the workshop writes `App`, lines such as `name Some App`, `start /apps/some/1.2.3/bin/some` and `opens http https html pdf`, and `Icon`, 24 by 24 dots that are already decoded, because no reader of pictures gets into the kernel. `system/apps.rs` reads the first, in the workshop, the kernel and `open`.
Every program can write there until 50, so each of them leaves out what isn't exactly so: links, pipes, other sizes, a program that isn't there. `menu_items` in `desktop.rs` puts the apps above Terminal. `Desk::run` gives an `.html` or `.pdf` file to `/axiom/open` when an app opens that kind.
`/axiom/open`, which Linux programs know as `xdg-open` and `x-www-browser`, decides what may be opened (`what.rs`, without system calls) and starts the app in a session of its own, with the desktop's variables and not with those of whoever asked.

## Devices

`dev::init` finds the devices and starts their drivers. It runs before any program does.

- `pci.rs` lists what is on the PCI bus and logs a line for each.
- `virtio.rs` sets up a virtio device (version 1 layout only) and passes it buffers through
  queues. Device registers are mapped by `mem::device`.
- `blk.rs` reads, writes and flushes disks in sectors of 512 bytes. Only `save`
  uses it.

- `snd.rs` plays. Every open of `/dev/dsp` is a voice. What is written to it is converted at once (`snd/mix.rs`, which knows nothing of the kernel) and waits there, half a second at most. `snd::poll` gives the
  card six pieces of 10 ms ahead, all voices added up. It is called between any two turns of programs (`task::run_all`), and while `blk.rs` waits for something to be written. Without a card, or when it gave nothing back for
  half a second, the clock takes the pieces instead, so that programs take equally long. The translators are on top of `/dev/dsp`: `winrun/sound.rs` counts a piece as done when it was heard, and
  `dosrun/speaker.rs` makes the tone in a thread, because a DOS program sleeps while it lasts. Linux programs get there through ALSA's own plugin: `/etc/asound.conf` names it, and `add_libraries` in `src/image.rs` brings it along.

Rules the drivers follow:

- Devices never interrupt. The disk driver looks for the answer itself, and nothing else in AXIOM
  runs until it comes. After 10 seconds the disk is reset and not used again.
- A device only gets pages the driver took with `mem::alloc_frame`. They are never freed, because
  a device that stopped answering may still write into them. It never gets a program's memory.
- A disk whose first sector ends `0x55 0xAA` is a start-up disk and is never written to, whatever
  its number. The order of the disks depends on where the virtual computer puts them.

## Cryptography and random numbers

`system/crypto` is the one place that names libraries for cryptography, and its few functions are all that anything else calls: `sum`, `seal` and `open`, `sign` and `verify`, `password`, `same`.
None of them lets the caller pick a method. The kernel and the programs use the same source, but the kernel only has `sum` and the random numbers: the rest is behind the feature `full`. In the kernel the libraries are told to do without SSE, whose registers belong to the program that was running.

`web.rs` in the crate makes a secure connection over any line: `web(name, trust, now, line)`. It is behind a feature of its own, `web`, which the kernel can never have: `ring`
has C, assembly and SSE, and asks the system for random numbers itself. The caller brings the time and whom to trust, so that a test can lie about both; `fetch` always
takes the clock and `/axiom/roots.pem`. There is no way to go on after a refusal, not in the crate and not in a program. The end of a file counts only if the other side said over the secure connection that
it was the end, or if its size was known and reached.

`random.rs` in the crate is the generator, and knows no clock and no device. `random.rs` in the kernel asks the sources: the virtio device, the
processor, and moments, which `arch::trap`, `blk.rs` and `ps2.rs` hand over with `random::moment()`. There are two heaps. What **counts** goes on one, and nothing made from
it is given out before it holds 256 bits. The other is for those who can't wait. If early answers held what is being counted, a program that asks all the time could
guess each new moment from the answers before and after it.

`random::fill` never waits: the network's numbers, `machine-id`, a program's start value. `random::for_keys` refuses until there is enough; `getrandom` and
`/dev/random` wait and then use that one. A long read gives way to other programs after each megabyte.

## Screen, keyboard, mouse

- `ps2.rs` reads the keyboard and mouse, and QEMU's absolute pointer when it is offered. The tick does that while a program runs or nothing
  does, and `blk.rs` once a millisecond while it waits for a disk: the keyboard itself keeps only a few keys. Half the room for what was heard is for
  keys, and a mouse's message is kept whole or not at all. Keys and the pointer wait in one queue, in the order in which they came: otherwise a click overtakes the key before it when
  the desktop had no turn for a while, and the key closes the menu that the click opened. When there is little room, a movement takes the place of the movement before it, never that of a press or a release, so that a click still
  comes in its order and where it was made. What came between two looks has no order any more, and keys are taken first. The tick isn't served in the middle of a system call, nor when the virtual processor has no turn, so that
  can be long: a key that is pressed straight after a click then counts before it.
- What a key gives is said by `system/keys.rs` alone, for each layout: the sign with Shift and on the third level (right Alt on every keyboard but the US one), and the key's number for Windows. The kernel asks it when a key comes and hands on a whole
  `char`. A window event has the key's own number third, the letter fourth, what was held fifth (1 Shift, 2 Control, 4 Alt, 8 third level, 16 Caps Lock is on) and the layout sixth. `xserver` and `winrun` compile the same file, because their programs
  want to know more about a key than its letter. A letter typed with the third level is text: Control and Alt count as up. Control goes by the letter on the key.
- `gfx.rs` draws into a `Canvas`: pixels, rounded shapes, text. ASCII is ready-made bitmaps, included at
  compile time from the folder named by `AXIOM_FONTS`. Any other letter is drawn from its strokes by `system/font/draw.rs` when it is first
  needed, and kept. Programs that draw their own windows do the same through `system/userland/src/text.rs`, at any size, bold, slanted or all of one width: `Face::of` works out how. What they
  drew shares 8 MB there, and the look that wasn't used for longest goes first.
- Font files are read by programs only, never by the kernel: they are a stranger's bytes. `system/font/truetype.rs` reads one and draws its letters, without system calls. `system/userland/src/typefaces.rs` finds them, keeps them within
  limits and says which goes with a name. `text.rs` decides for each letter whether the file or AXIOM's strokes draw it, once for measuring and drawing. `winrun` is the only one that uses them so far.
- `tty.rs` is a console as programs see it. Its screen is a window, the serial line, or a queue that another program reads (`Pty`): that
  program holds the controlling end, `What::Master`, from `/dev/ptmx`, and types by writing to it. The other end is a console like any other. A terminal belongs to the session whose leader
  is alive and has it (`task::holder`); nothing else keeps that. `term.rs` is the terminal screen (escape
  sequences, colours, scrollback) behind a console that has a window. A wide letter has two cells there, the second marked `half`.
- `desktop.rs` owns the windows, the taskbar, the menu and the built-in apps. `Body` lists
  what a window can hold: `Term`, `Files`, `Notes`, `Monitor`, `Settings`, `About`, `Message`, `Program`,
  `Ask`. An `Ask` is a question about another window, which gets no clicks until it is answered. `ask_close` is how a
  person closes a window: it may ask, or tell the program. `close` takes the window away.
- `notes.rs` is the text in Notes: lines with their own ends, so that saving changes nothing else. It knows nothing of
  the kernel, and `tests/notes.rs` uses it directly.
  `Program` is a window owned by a running program, painted through AXIOM's own system calls.
- `driven.rs` answers questions on the second serial port, but only when `opt/axiom/driven` came from outside: what windows there are, what came in, and whether the desktop is through with it (`unsettled` in `desktop.rs`). It is looked at after each
  round of programs, takes 16 bytes and hands out 256 at most, and never waits for the port. `src/line.rs` asks; the tests of the desktop wait that way instead of for a time. What it says never gets into the log. Spec 101 has the words.
- The tests assume a 1280 by 800 screen.

## Checks at start and the clock

The loader refuses a computer that lacks what AXIOM needs (`check_computer`), before anything depends on it. `arch::init`
writes the processor's registers whole. `clock.rs` measures the processor's counter against a clock named in the ACPI tables
and, where the processor makes no promise, compares it again every second (`clock::check`, from the main loop). `now_ns`
never goes back: `arch::set_rate` takes a new rate and starting point together.

## Local time and settings

The line `keys` chooses the keyboard's layout. One that isn't known changes nothing.

The Settings window (`Body::Settings` in `desktop.rs`) shows what is in use (`settings::now`), not what the file says. A choice becomes a `Do::Choose`, which `tick` carries out when nobody has borrowed the desktop: `settings::choose` changes the one line
(`text::change`, every other byte stays) and then does the same as `SETTINGS`. The places come from `zone.tab` and `iso3166.tab` (`text::places`), read when the list is opened.

The kernel's time is UTC. `settings.rs` reads `/etc/axiom/settings` at the start, when a program calls `SETTINGS`, and when the minute changes and the file isn't the same any more; `settings/text.rs`, which imports nothing, says what
the text means. The chosen zone's file stays in memory, its offset now is worked out each minute by `system/zone.rs` and kept in an atomic for the timer. `/etc/localtime` (a link) and `/etc/timezone` follow the choice. Without a line `zone` the
link itself decides, and it leads to the zone that QEMU was told (`opt/axiom/zone`, only for a window) or to UTC.

Linux programs read `/etc/localtime` themselves. `winrun/time.rs`, `dosrun` and the watcher over services get its bytes from `userland::place` and calculate with the same `system/zone.rs`. The page Windows programs read has the offset at `0x20`; it is
written by the timer and whenever a program gets its turn.

## Services

`/axiom/services watch` (`system/userland/src/bin/services/`) starts what the files in `/axiom/services.d`, `/etc/axiom/services` and a person's `/home/.config/axiom/services` name.
`read.rs` reads them, `watch.rs` decides what to do when, and `main.rs` does it: it alone makes system calls. It makes every socket before it
starts anything, keeps logs in `/var/log/services`, and listens on `/run/axiom/services` for the command `services`. Without a service it writes nothing.
A job is a service with a time. Its last start is on the save disk before it begins, and its folder is read again first; with that, a night that AXIOM was off is made up
for once. While a job is on, the watcher looks at the clock every minute. `add.rs` turns what is typed after `services add` into a file.
`docs/specs/63-services.md` has the rules.

The kernel starts it and marks it (`Proc::service`); whatever it starts inherits the mark, and nothing can take it off. When the watcher ends, the
kernel sends signal 9 to everything marked, waits until that is gone, and only then starts it again, so there are never two copies of a service. After six ends
or failed starts in a minute it gives up, and AXIOM goes on without services. With a script there is no watcher.

## Turning off and restarting

The desktop and call `0xA006` go through `leave` in `main.rs`, never straight to `power`. It asks the watcher to end, which gives services 10 seconds, and
waits 15 at most. Meanwhile the desktop takes no new keys or clicks, and after a second a window says what it waits for. If the desktop asked, and
what services wrote last can't be saved, AXIOM stays on and starts the watcher again. The end of a script and a crash go to `power` at once.


The loader hands the kernel the address of the firmware's ACPI tables (`BootInfo.acpi`). `acpi.rs` reads them at the
start and `main::power` keeps only the ports. Off: the sleep registers, then the firmware. Restart: the reset
register, then port `0xCF9`, then a triple fault. Each way is logged before it is tried, and a crash in a script's run
turns off the same way.

## AXIOM's own system calls

Numbers are in `system/kernel/src/sys.rs`; the same constants are in
`system/userland/src/lib.rs`.

| Number | Name | Does |
|---|---|---|
| `0xA000` | `WIN_CREATE` | Makes a window (or, with an owner, a frameless menu) |
| `0xA001` | `WIN_PAINT` | Shows a picture in a window |
| `0xA002` | `WIN_EVENT` | Next key or mouse event for the program's windows |
| `0xA003` | `WIN_CLOSE` | Closes a window |
| `0xA004` | `WIN_TITLE` | Sets a window's title |
| `0xA005` | `EXPLAIN` | Why AXIOM can't run a file, or nothing |
| `0xA006` | `POWER` | Turns AXIOM off, or restarts it, once its services have ended |
| `0xA007` | `MESSAGE` | Shows a message box on the desktop. Not for a script or a service, not with more than 60 windows, and of a text 4,000 characters |
| `0xA008` | `SCREEN` | With 0 the screen's size, with 1 the largest size at which a window with a title lies on it whole. Anything else is 22 |
| `0xA009` | `WIN_SIZE` | Resizes a window. One without an owner that grows moves left or up by what would newly lie off the screen, but not while a button is held in it |
| `0xA00A` | `TIME_PAGE` | Maps the time page at `mem::CLOCK` |
| `0xA00B` | `CLIP_SET` | Puts a text on the clipboard, for all programs |
| `0xA00C` | `CLIP_GET` | The text on the clipboard, and how often it has changed |
| `0xA00D` | `PICK_FILE` | Waits until the person has chosen a file to open, or a place to save |
| `0xA00E` | `SETTINGS` | With 0, reads `/etc/axiom/settings` again and applies it. With 1, the number of the keyboard's layout |
| `0xA00F` | `WIN_WAIT` | A file that can be read when `WIN_EVENT` has something, for `poll` and epoll |
| `0xA029` | `WIN_FOR` | For which program a window is, said by the one that made it: the X server. A box for a file belongs to all windows of the program that asked, or of the nearest one above it that has any. It decides nothing else |
| `0xA02A` | `WIN_RAISE` | Brings a window of the program that asks to the front, also one that was put away; once for each key or click of the person |

## The Windows translator

`system/userland/src/bin/winrun/`. It is a static Linux program.

- `main.rs` loads the `.exe` (`load_image`), resolves each imported function against the `API`
  table, and starts the program. DLL names in `BUILT_IN` are answered from that table. Any
  other DLL is loaded from a file next to the program.
- Each module (`kernel`, `crt`, `gui`, `seh`, `extra`) defines its functions inside an `api!`
  block (`base.rs`), which also generates that module's `table()`. A `more()` function in each
  adds stubs and aliases.
- A function AXIOM doesn't have gets a stand-in (`stand_in`) that names itself and stops the
  program only if it is called.
- `base.rs` builds the per-thread block Windows programs read through the GS register.
- `seh.rs` implements Windows exceptions from the unwind tables in the program. Statically
  linked C++ exceptions work through it.
- `gui.rs` and `res.rs` implement windows, controls, menus, dialogs and drawing, on top of
  AXIOM's window system calls. `clip.rs` joins the Windows clipboard to AXIOM's: text is shared, other formats stay in the program.
- A file's name comes in through `wname` or `aname`, or `wpath` and `apath` for one to open. They refuse half letters, which `wstr` and `astr` would make alike.
- Windows paths map onto AXIOM's files: the whole disk is drive `C:` (`base::unix_path`).

## The X11 server

`system/userland/src/bin/xserver/`. Linux programs with windows talk to it over `/tmp/.X11-unix/X0`. The desktop starts it, and `task::spawn`
gives every program `DISPLAY=:0`.

- `main.rs` is the only file that makes system calls: the socket, the programs' connections, and AXIOM's windows. It waits for all of them with
  epoll and `WIN_WAIT`.
- The others know nothing of AXIOM. `tests/xserver.rs` compiles them on this computer, compares the drawing with Xvfb, and lets this computer's
  own programs talk to them. `Desktop` in `tree.rs` is all they need from outside.
- `proto.rs` reads requests and writes answers. Every read is checked and may fail; nothing takes a number from a program for granted.
- `tree.rs` has the programs, what each of them owns, windows inside windows, properties, and `run`, where every request is carried out.
- `draw.rs` has drawing contexts, shapes, text and colours. `Meter` counts memory and `spend` counts work, so that one program can't use up either.
- `input.rs` has the keyboard, the mouse, grabs, focus and selections. It decides who hears what, for the core events and for XInput 2 alike, so that nothing
  arrives twice. Its four signs for a key come from `system/keys.rs`; right Alt is `Mode_switch` where there is a third level. When a key event says another layout than the last, every program is told (`MappingNotify`) before it gets the key. `xi.rs` has what XInput 2 adds: its requests, what a program chose, and how its longer events look.
- `clip.rs` joins what X11 programs copy to AXIOM's clipboard. X11 only knows who *has* something. So the server asks whoever copies, at once, and puts the text on AXIOM's clipboard; when somebody else
  copies, it takes the selection away from the X11 program and answers in its place, through a window of its own (`COPIER`). It looks at the clipboard's count each time it wakes, before anything else.
  It also has XFIXES, which tells programs that something was copied.
- A program can be several processes, as browsers are. `near` in `tree.rs` says whether a window belongs to a process that this one comes from; then it may be drawn on and measured, nothing else. `Desktop::makers` finds out who started whom.
- `xkb.rs` tells newer programs about the keyboard (XKEYBOARD): the same signs, and besides them what Caps Lock does with each key, which the core's requests can't say. Shift keys are told as events, only to the program with the keyboard. `randr.rs` has the one
  screen (RANDR). `present.rs` has the beginning of Present: Vulkan's library asks for it before it draws, and libxcb ends the connection of whoever asks for an extension that isn't there. Nothing can be changed through any of them.
- All windows of X11 programs belong to one AXIOM program, the server. `ask_close` therefore asks the window itself.

## Pictures

`system/userland/src/picture/` reads PNG, JPEG, GIF (the first picture) and BMP into dots of 32 bits. `show.rs` beside it says how one lies in a window, and makes the dots for that. None of it is in the kernel.

- Rows are drawn as they come. A PNG is unpacked through a window of 32 KB, and a JPEG in one scan keeps two rows of blocks. Only a JPEG whose colours or numbers come in several rounds is kept whole.
- `read` is told how much memory there is. AXIOM refuses only a request for more than all there is. The rest it gives when it is used, and ends the program when none is left.
- What is missing is grey, and `whole` says so. After damage a JPEG goes on at its next restart marker.
- `/axiom/viewer` shows them. `identify` knows a picture by its first bytes (`Family::Picture`, always with a problem, because it can't be run), and `Desk::run` starts the viewer with its path. One thread answers the window, the other reads,
  one picture at a time, and the old one is let go of before the next is read. Meanwhile the window keeps the dots it showed.

## Apps with a window of their own

`system/userland/src/kit/` is for apps that don't live in the kernel; the viewer is the first. An app is one function that says what is in its window, and `kit::run` calls it after each event: to hear it, to
measure, and to draw. `ui.rs` holds the controls and keeps between two calls only who has the keys, how far lists are scrolled and where carets are; it makes no system calls. `canvas.rs` draws,
`look.rs` has the desktop's colours. `mod.rs` waits for the window's events, a time and other threads (`ring`) in one `poll`, and shows the whole window anew when something changed.

## Packages

`system/userland/src/bin/unpack/`.

- `system/userland/src/squeeze.rs` has the decompressors, which PNG uses too, `boxes.rs` the archives, the `control` file, the header of an `.rpm` and the record, and `squash.rs` the file system in an AppImage. None makes a system call, and `tests/squeeze.rs`
  includes all three. Everything they read was downloaded: sizes are compared with what is there, never believed.
- `main.rs` checks the whole package (`plan`) before it changes anything. A file is made as `.part` and gets its name when it is whole, since AXIOM can be
  turned off at any time. `/axiom/unpack` is locked meanwhile, so a second package waits.
- The record in `/var/lib/axiom/packages` is written first and marked finished last. One that isn't finished is taken out when the package is opened again.
- An AppImage goes another way: nothing is placed and there is no record. `squash.rs` reads it through a function, never whole, and checks all its lists before `main.rs` writes a file. Its folder in `/tmp` is locked (`flock`), and the program
  inherits the lock. Closing a window ends `unpack` with 9, so it can't clean up then, and a program may go on after its starter: the next AppImage deletes each such folder whose lock can be had.
- `statfs` tells how much the save disk can still keep (`save::space`), not how much memory is free. A package that doesn't fit is refused: once the
  save disk is full, nothing of the person's is saved either.

## The DOS translator

`system/userland/src/bin/dosrun/`.

- `cpu.rs` models an 8086 with the 80186 additions, one instruction per `step()`. A step
  returns a `Stop` when the outside world has to act: an interrupt, a port read or write, or an
  unknown instruction.
- `main.rs` holds the pretend PC (`Pc`): 1 MB of memory, the text screen, 320x200 graphics,
  and the DOS (`int 21h`) and BIOS services, answered from AXIOM's files and console.
- `tests/processor.rs` includes `cpu.rs` directly and compares it with the real processor.
