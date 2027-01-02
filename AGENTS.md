# AXIOM OS: instructions for agents

AXIOM is an operating system written from scratch in Rust: its own UEFI boot loader, its own
x86-64 kernel, and translators that let it run programs made for Linux, Windows and DOS. It
runs in QEMU only. The long-term goal is a main OS that anyone can trust and find easy, from
beginners to large companies, and that runs programs made for any system. People who play games
are one of the groups it is for (gate G). `docs/MAIN_OS.md` says
what that takes.

Git history up to `21f1d38` describes a different project (a Fedora-based, documentation-only
design). The owner reversed that. Do not restore those documents and do not follow them.

Deeper reference, read when the task needs it:

| File | Read it when |
|---|---|
| `docs/ARCHITECTURE.md` | You need to know how boot, memory, programs or the desktop fit together |
| `docs/BUILD_AND_TEST.md` | The build fails, or you are adding or debugging a test |
| `docs/EXTENDING.md` | You are adding a system call, a Windows function, a DOS service, a program or an app |
| `docs/STATUS.md` | You need to know what has actually run and what is missing |
| `docs/MAIN_OS.md` | You are deciding how something should behave for a person, or whether AXIOM may claim something |
| `docs/ROADMAP.md` | You are choosing what to build next, need the order and what depends on what, or want to know which stages can go on side by side |
| `docs/specs/` | You are building one of the parts on the roadmap. Read `docs/specs/README.md` first |

## Map

| Path | What it is |
|---|---|
| `Cargo.toml`, `src/` | The host "workshop" crate (`axiom-os` binary, `axiom_host` library). Packs the disk and starts QEMU. Not part of the OS. |
| `build.rs` | Compiles every part under `system/` with its own nested cargo run and lays out the disk tree |
| `src/image.rs` | FAT32 disk image writer; copies the shared libraries Linux programs need from this computer |
| `system/list.rs` | `/axiom/files`, the start-up disk's list of its files. Compiled into the workshop, the loader and the kernel |
| `system/bootinfo.rs` | `BootInfo`, the struct the loader hands the kernel. Compiled into both. |
| `system/kept.rs` | The memory where the kernel's messages outlive a restart. Compiled into the loader and the kernel |
| `system/zone.rs` | Time zones: offsets, and when clocks first show a time. and the yearly rule for Windows. The kernel's clock, `winrun`, `dosrun` and `services` use it |
| `system/apps.rs` | What the desktop is told about an app (46): reads `/apps/<name>/App`, and the variables that every program started by the desktop gets. The workshop, the kernel and `open` use it |
| `system/keys.rs` | Keyboard layouts: what a key gives with Shift, Control and the third level, and its number for Windows. The kernel, `xserver` and `winrun` use it |
| `system/crypto/` | AXIOM's cryptography, for the kernel and for programs: the only place that names libraries for it (`lib`; `random`, the generator; `secrets`, sealing, signatures and passwords, not in the kernel; `web`, secure connections, and `signed`, OpenPGP signatures on lists of packages, never in the kernel; `known` and `known_secrets`, published examples). `vendor/` is other people's code: **never edit it** |
| `system/certs/` | Whom to trust on the Internet: Mozilla's list, and `renew.py`, which gets a new one. Never edit the certificates by hand. `brave/` has the keys whose signature counts for Brave (46), and how to renew them |
| `system/services/` | One file for each service of AXIOM's own. `build.rs` puts them at `/axiom/services.d`. None yet |
| `system/loader/` | UEFI boot loader (`x86_64-unknown-uefi`) |
| `system/kernel/` | The kernel (`x86_64-unknown-none`): `arch`, `mem`, `task`, `exec`, `fs`, `lazy`, `lock`, `name`, `signal`, `sys`, `sys32`, `tty`, `term`, `ps2`, `gfx`, `desktop`, `notes`, `dev`, `pci`, `virtio`, `blk`, `save`, `wait`, `sock`, `net`, `acpi`, `clock`, `settings`, `random`, `snd`, `driven`, `filter`, `rooms` |
| `system/userland/` | Programs that run inside AXIOM, built as static Linux programs: `shell`, `winrun`, `dosrun`, `unpack`, `xserver`, `services`, `fetch`, `beep`, `clip`, `viewer`, `as-person`, `file-box`, `open`, `hello-linux`, and `hello-x`, `waits`, `files`, `locals`, `terms`, `jobs`, `asks`, `limits`, `rings`, `nets`, `serves`, `knows`, `pages`, `stuck`, `seals`, `filters`, `rooms` and `to-do` (the app in `docs/EXTENDING.md`), which only tests use |
| `system/userland/src/bin/winrun/` | Windows translator: PE loader plus AXIOM's own Win32 (`kernel`, `crt`, `time`, `gui`, `fonts`, `outlines`, `clip`, `res`, `seh`, `net`, `sound`, `extra`, `fmt`, `base`) |
| `system/userland/src/bin/xserver/` | X11 display server for Linux programs with windows: `main` (sockets, AXIOM's windows) and a core without system calls (`proto`, `tree`, `draw`, `input`, `xi` for XInput 2, `xkb` for XKEYBOARD, `randr`, `present`, `clip` for the clipboard and XFIXES) |
| `system/userland/src/bin/dosrun/` | DOS translator: 8086 model (`cpu.rs`), the PC's speaker (`speaker.rs`), DOS and BIOS services (`main.rs`) |
| `system/userland/src/bin/unpack/` | Opens `.deb` and `.rpm` packages and AppImages: `main` (placing, taking out, starting) and two files without system calls, `boxes` (archives, headers, the record) and `squash` (the file system in an AppImage) |
| `system/userland/src/bin/file-box/` | AXIOM's answer to `zenity`, by which Linux programs ask for a file (46): `main` (the box) and `ask` (the arguments), which makes no system calls. The portal of 51 takes its place |
| `system/userland/src/bin/open/` | `/axiom/open`, which Linux programs know as `xdg-open` and `x-www-browser` (46): `main` (finds the app and starts it) and `what` (what may be opened), which makes no system calls |
| `system/userland/src/begin.rs` | Starts an app that has nothing to do with whoever asked, for `open` and `get-brave` |
| `system/userland/src/bin/get-brave/` | `/axiom/get-brave` (46), the window that fetches Brave from its makers: `main` (the window and the steps) and `index` (what their lists say), which makes no system calls |
| `system/userland/src/squeeze.rs` | Decompressors for `unpack` and for PNG: gzip, zlib, xz, zstd. No system calls |
| `system/userland/src/kit/` | For AXIOM's own apps with a window (35): `mod` (`run`, the only one with system calls), `ui` (the controls), `canvas`, `look` |
| `system/userland/src/picture/` | Reads pictures (35): `png`, `jpeg`, `gif`, `bmp`; `show` lays one into a window. No system calls. Never in the kernel |
| `system/userland/src/bin/services/` | Services (63): `main` (the watcher the kernel starts, and the command `services`) and three files without system calls, `read` (the files, their order, when a job is due), `watch` (what to do when) and `add` (what is typed after `services add`) |
| `system/userland/src/bin/fetch/` | Gets a file from a website it is sure of: `main` (the connection, the file) and `http` (addresses and answers), which makes no system calls |
| `system/samples/`, `system/dos/` | Small Windows and DOS programs used by the tests |
| `system/linux32/` | Two small 32-bit Linux programs, only for the tests and not on the disk |
| `system/font/font.rs` | AXIOM's lettering as pen strokes; `build.rs` makes bitmaps of ASCII and one file of all strokes |
| `system/font/draw.rs` | Draws letters from that file, and says how many cells one takes. In the kernel and in programs; whole numbers only |
| `system/font/truetype.rs` | Reads font files (TrueType) and draws their letters. In programs only, never in the kernel |
| `system/userland/src/typefaces.rs` | Finds font files, keeps them within limits, and says which goes with a name. `text.rs` beside it draws text with them or with AXIOM's strokes |
| `programs/` | Anything copied here lands in `/programs` on AXIOM's disk |
| `apps/` | Recipes for large programs by others that come with AXIOM (46): one folder for each, so far only `apps/artcraft-launcher/`, with what builds or gets it. Brave's was taken out on 2027-01-01 until Brave Software has said yes: "Putting Brave back" in 46 says how it returns. The built files go to `apps/built/`, which git ignores. **Never commit, upload or pass on a built Brave, nor its makers' package:** Brave Software hasn't said yes. AXIOM fetches that package for whoever asks ("Get Brave" in 46) |
| `src/apps.rs` | Reads the recipes, checks the packed files and lays them out for the disk |
| `src/iso.rs` | Writes AXIOM as an ISO file that starts from a CD or a USB stick |
| `again.sh` | Runs one test many times, also on a busy computer, and counts how often it fails |
| `save-build.sh`, `builds/` | Makes a checked ISO of the last commit and keeps every one. Never edit or delete anything in `builds/` by hand |
| `site/` | The website, getaxiomos.org: pages made from `builds/`, and the Cloudflare Worker for downloads. Uses Bun, not cargo. Ignored here, because it is its own git repository, `barriellaw/axiomossite` on GitHub: commit its changes there, and **never delete it**. `site/README.md` says how to test and publish it. Publish only when the owner asks |
| `nova/` | AXIOM's own language, Nova (119): its papers, and later its compiler. Ignored here, because it is its own git repository: commit its changes there, and **never delete it**. Its website will be thenovalang.org. **v0.1 is being built since 2027-01-01** (the owner said to start): `nova/AGENTS.md` has its rules. What ties it into AXIOM waits for that |
| `src/line.rs` | Asks a running AXIOM what is on its screen, on the second serial port (101). `system/kernel/src/driven.rs` answers |
| `src/symbol.rs` | Names the kernel function at an address, for crash reports |
| `tests/axiom.rs` | Boots AXIOM headless and uses it |
| `tests/iso.rs` | Starts AXIOM from an ISO file, as a CD and as a USB stick |
| `tests/saves.rs` | Throws damaged save disks at `save/format.rs`, without QEMU |
| `axiom-data.img` | The owner's own files from inside AXIOM. Ignored by git. **Never delete it or use it in a test** |
| `tests/notes.rs` | Opens, edits and saves texts with `notes.rs`, without QEMU |
| `tests/font.rs` | Every letter, what the terminal does with wide ones, and font files, also damaged ones, without QEMU. Writes all letters to `target/letters.ppm` |
| `tests/signed.rs` | Signatures made by GnuPG, and damaged ones, beside `system/crypto/src/signed.rs`, without QEMU |
| `tests/get_brave.rs` | Lists of packages, also odd and damaged ones, beside `get-brave/index.rs`, without QEMU |
| `tests/axiom/get_brave.rs` | Part of `tests/axiom.rs`: how Brave gets on a disk, from a server with a made-up one |
| `tests/axiom/day.rs` | Part of `tests/axiom.rs`, by hand: a day in the real Brave (46, stage 9) |
| `tests/filter.rs` | Filters that programs put over their own calls: `filter.rs` in the kernel beside this computer's Linux, without QEMU |
| `tests/rooms.rs` | The rules for rooms that programs make: users, rights and numbers in `rooms.rs`, without QEMU |
| `tests/locks.rs` | Takes and lets go of file locks with `lock.rs`, without QEMU |
| `tests/settings.rs` | The settings file's text and changing it, names of zones, the list of places, and what the clock says, without QEMU |
| `tests/keys.rs` | Keyboard layouts, compared with this computer's, without QEMU |
| `tests/services.rs` | Service files, their order, what the watcher does when, time zones and when a job is due, without QEMU |
| `tests/kit.rs` | The kit for apps: every control, and anything at random, without QEMU |
| `tests/pictures.rs` | Pictures of every kind against ImageMagick and libjpeg, dot for dot, and damaged ones, without QEMU |
| `tests/squeeze.rs` | Unpacks what this computer's tools pack, and throws nonsense at `unpack`'s readers, without QEMU |
| `tests/xserver.rs` | Uses the X11 server's core, compares its drawing with Xvfb, and throws nonsense at it, without QEMU |
| `tests/packets.rs` | Throws damaged packets and a bad line at `net/wire.rs` and `net/tcp.rs`, without QEMU |
| `tests/acpi_tables.rs` | Damaged ACPI tables at `acpi.rs`, without QEMU |
| `tests/crypto.rs` | Published examples, the generator of random numbers, and the versions of the libraries, without QEMU |
| `tests/fetch.rs` | Addresses, and damaged and lying answers of web servers, without QEMU |
| `deny.toml` | Which libraries there may be. GitHub checks it, and asks for known flaws |
| `tests/sound.rs` | Converts and mixes sound with `snd/mix.rs`, without QEMU |
| `tests/apps.rs` | Recipes and packed files, also harmful and damaged ones, without QEMU |
| `tests/names.rs` | Names that aren't text, kept and given back with `name.rs`, without QEMU |
| `tests/driven.rs` | The words on that line, without QEMU |
| `tests/kept.rs` | Damaged kept memory at `system/kept.rs`, without QEMU |
| `tests/network.rs` | The network inside AXIOM, to this computer, and against one that means harm |
| `tests/file_box.rs` | What `file-box` makes of a program's arguments, without QEMU |
| `tests/open.rs` | Which addresses and files `open` takes, without QEMU |
| `tests/files_list.rs` | The start-up disk's list, and lies in it, without QEMU |
| `tests/outside.rs`, `tests/outside/` | Runs programs not written for AXIOM, from `.expect` files |
| `tests/common/` | What the test files share |
| `.github/workflows/test.yml` | Runs the tests on GitHub for `dev`, `testing` and pull requests |
| `tests/docs.rs` | Checks that the specs, the roadmap and the numbers they share agree, without QEMU |
| `tests/processor.rs` | Checks the 8086 model against this computer's processor |

`system/*` crates are not workspace members. Each has its own `Cargo.toml`, `Cargo.lock` and
target. Only `build.rs` builds them.

## Commands

```
cargo run                         # build everything, open AXIOM in a QEMU window
cargo run -- --script FILE        # no window: run a script inside AXIOM, exit with its code
cargo run -- --data FILE          # keep AXIOM's files here, not in axiom-data.img (scripts keep none without it)
cargo run -- --no-data            # keep nothing
cargo run -- --no-net             # no network; with one, programs in AXIOM reach the Internet, the home network and this computer
cargo run -- --log                # the window, plus the kernel's messages in this terminal
cargo run -- --add PATH           # also put a file or folder in /programs
cargo run -- --apps               # also bring the programs of apps/ along; ends with a sentence when one hasn't been built
cargo run -- --where ADDRESS      # name the kernel function at an address
cargo run -- --disk axiom.img     # only write the disk image
cargo run -- --iso axiom.iso      # only write an ISO file, from the code as it is now; with --apps the full one, which can't go into builds/
cargo run -- --cd FILE.iso        # start AXIOM from an ISO file
./again.sh NAME 200 16 busy       # one test 200 times, 16 at once, with every processor kept busy beside it
./save-build.sh                   # save a checked ISO of the last commit in builds/
cargo test                        # build, boot AXIOM headless, run every check
cargo test --test axiom <name>    # one end-to-end test, by function name
cargo test --test outside         # programs from elsewhere, from .expect files
cargo test --test processor       # only the 8086 comparison (no QEMU needed)
cargo test --test packets         # packets and TCP (no QEMU needed)
cargo test --test network         # everything else about the network
cargo test --test acpi_tables     # only reading ACPI tables (no QEMU needed)
cargo test --test crypto          # only cryptography and random numbers (no QEMU needed)
cargo test --test fetch           # only what fetch makes of addresses and answers (no QEMU needed)
cargo test --test kept            # only the messages kept over a restart (no QEMU needed)
cargo test --test driven          # only the words on the line on which AXIOM can be asked (no QEMU needed)
cargo test --test saves           # only the save disk's format (no QEMU needed)
cargo test --test xserver         # only Linux programs' windows (no QEMU needed)
cargo test --test docs            # only that docs/ agrees with itself (no QEMU needed)
cargo test --test notes           # only the text in Notes (no QEMU needed)
cargo test --test font            # only the lettering, font files and the terminal's cells (no QEMU needed)
cargo test --test kit             # only the kit for apps (no QEMU needed)
cargo test --test pictures        # only reading pictures (no QEMU needed)
cargo test --test squeeze         # only reading packages (no QEMU needed)
cargo test --test services        # only service files, the watcher's rules, time zones and when a job is due (no QEMU needed)
cargo test --test settings        # only the settings file's text and the clock's (no QEMU needed)
cargo test --test keys            # only keyboard layouts (no QEMU needed)
cargo test --test file_box        # only what file-box makes of arguments (no QEMU needed)
cargo test --test open            # only what open makes of its argument (no QEMU needed)
cargo test --test files_list      # only the start-up disk's list of files (no QEMU needed)
cargo test --test filter          # only filters over a program's own calls, beside this computer's Linux (no QEMU needed)
cargo test --test rooms           # only the rules for rooms that programs shut themselves into (no QEMU needed)
cargo test --test locks           # only the rules for file locks (no QEMU needed)
cargo test --test sound           # only converting and mixing sound (no QEMU needed)
cargo test --test apps            # only recipes and packed files (no QEMU needed)
cargo test --test names           # only names that aren't text (no QEMU needed)
cd site && bun run test           # only the website
```

Needs: Rust 1.98.1 with `rust-src` (pinned in `rust-toolchain.toml`), `qemu-system-x86_64`,
OVMF firmware, a C compiler, `openssl` 3 for the tests of secure connections. BusyBox, bash, perl and `sfdisk` are used when this computer has them.

The end-to-end tests print `SKIPPED` and pass when QEMU or OVMF is missing. A green run on a
machine without them proves nothing. Set `AXIOM_NO_SKIP=1` to make a skip fail. Large programs by others (LibreOffice, the ArtCraft launcher and its app) are still skipped then.

There is no separate lint or typecheck step. `cargo build` is the check.

## Rules that are not visible in any one file

**Kernel**

- The kernel runs on one CPU with interrupts off everywhere except `arch::idle`. That is the
  only reason `arch::Global` is sound. Never keep a `Global::get()` reference across a task
  switch, a `task::block()`, or a call that uses the same global again.
- Every address a program supplies goes through `mem::user`, `mem::user_mut`, `mem::get`,
  `mem::put` or `mem::cstr`. After anything that waits, check the buffer again with
  `mem::still`: another thread may have unmapped it.
- What is typed and what is clicked goes through the one queue in `ps2.rs`, in the order in which it came. A device that brings a third kind puts it there too, and whatever takes long asks for both (`ps2::listen`). What is left out for lack of room is a movement, never a press or a release: a click counts where it was made.
- Every window event goes through `tell` in `desktop.rs`, which raises the count behind `events_seen`. Without it, a program waiting with `WIN_WAIT` hangs.
- What `driven.rs` says goes out on its own line, never into the log, and it never waits for that port. A new way to wait for a terminal or a window calls `Open::waited_for`, only when it really waits. Whatever the desktop newly keeps for later (a queue, a drawing, a time in which it takes no press) belongs into `unsettled` in `desktop.rs`, or tests go on too early.
  In tests of the desktop don't sleep after an event: `until_waits` after a command in Terminal, `until_window` after starting a program, `pass(ms, why)` where only time will do.
- In `xserver`, only `main.rs` makes system calls. Nothing in the other files may panic, or use memory or time that a program chose without `Meter` and `costs`.
  Walk windows inside windows once per request, never once per window: 4,000 can lie in each other.
  What one program is asked to do in another's window, or in the server's `COPIER`, is never an error for it, however late: most programs end at any error. AXIOM's clipboard is changed only through `share`
  in `clip.rs`, which first looks whether somebody else has copied. What has to happen at some time without an event belongs into `next`, or it never does.
  A name in an answer comes from `atom`, which makes it the server's own: another program could free its number and give it to another name. What is held is told as `held_by` or the last event said, never from `input` directly. What a request would change for all is
  taken without doing it, or answered with a no where the answer has room: an error ends most programs.
  A question that one program has put to another (`Lent`) isn't dropped before it is answered while the asking window is there. Some are never answered: no limit may count those for ever against others who ask.
- Graphics cards follow decision 15 in `docs/ROADMAP.md` instead of the next rule. No other device does.
- A device gets only pages the driver owns, never a program's memory, and those pages are never
  freed. Don't switch tasks while waiting for a device (`blk.rs` says why). A driver that waits for an answer while AXIOM is in
  use calls `ps2::listen` in that loop. Without it, what a person types meanwhile is lost.
- `snd::poll` has to be called at least every 50 ms, or sound breaks off: work that takes longer, in which no program gets a turn, calls it. It asks for memory, so never while something is read from a disk.
  Once the card runs it is never left without a piece, not even when nobody plays (`QUIET`), or time runs wrong for whoever counts what was heard.
  `Voice::place` never says that all blocks were taken at once: ALSA would wait for ever.
  `snd/mix.rs` imports nothing from the kernel. QEMU's sound card gets `streams=1`: with more it opens this computer's microphone.
- Every change to a file goes through `fs::Node` (`own`, `insert`, `take`, `chmod`, `set_time`). `save` finds
  changes by the version and the count those raise; anything else is lost at power-off.
- A path or a link's text from a program is read with `sys::path`, never `text`, and leaves the kernel through `name::raw`, never as the kernel's own bytes. Otherwise two files become one, and one is lost.
  In `winrun` a file's name comes in through `wname`, `aname`, `wpath` or `apath`, never `wstr` or `astr`. `winrun` and `dosrun` read their command line with `userland::words`, which refuses what isn't text, change folders with `userland::enter`, which refuses to go where a whole path would lie, and
  `winrun` lists them with `userland::listed`, which never shows two files under one name.
  In AXIOM's shell, whatever can fail in a line is done before its first program starts: that one is in front of the terminal then, and a shell behind can't read. It starts programs with `execv`; the
  standard library's way hands a file that can't run to `/bin/sh`.
  In AXIOM's shell a variable is read with `value`, never `env::var`: one that isn't text would count as empty, and `rm -r $PLACE/old` delete another folder.
- `fs::copy` empties the place it writes to before it reads. Ask `userland::same_file` first, or a file copied onto itself, also by a link or in other capitals, is lost.
- Whatever takes a file's number from a program hands it to `sys::shut`, after the borrow of the table has ended. Otherwise
  the program's locks on that file stay.
- Whatever makes an open file readable or writable raises a count that `Open::arrivals` gives out.
  Without it, a program waiting with edge-triggered epoll hangs.
- Whatever is a new way to a file's bytes or its length asks `Node::unsealed` before it changes anything. A place in memory that a sealed file must not be written through is made `ro`: `mprotect` goes by that.
- A path that may end at one of the program's own numbers (`/dev/stdin`, `/proc/self/fd/N`, a link to them) is looked up with `fs::find`; `resolve` knows only files and folders. The text of those links helps nobody: a pipe has no name.
  A new file is made where `fs::future` says, never at the path itself: that may be a link.
- `refresh_proc` fills only what the path leads to. Whatever goes through all programs there shows empty folders for the others; ask `task::procs` instead.
- In `xserver`, who may draw in another process' window is decided by `near`, and only `paper` and the requests in spec 46 ask it. Whatever reads a window, or changes more than its dots, goes through `drawable`, `mine` or `owner`.
  An event of the pointer names device 4 as where it comes from (`source`): without it Qt's wheel stops.
- How large an X11 program's window gets is decided in `fits` in `xserver/tree.rs`, nowhere else, and before anything is counted or drawn for it. Whenever that is less than was asked for, `configured` tells the program, also when nothing changes: GTK 3 draws nothing before.
- In `winrun` the program's threads are counted in `THREADS`, never by `/proc`. A thread that is AXIOM's own starts with `own_thread` or the standard library, or the program waits for it for ever when its first thread leaves.
- Whose terminal it is, is asked with `task::holder` and nowhere noted. A terminal is given and taken only by `take_terminal`, `lose_terminal` and `leave_terminal`.
- What a program calls itself (`comm`) is shown by `/proc` and nowhere else; everything AXIOM says goes by `Proc::name`. It can be any bytes: who reads `/proc/N/comm`, `stat` or `status` reads bytes.
- An arm of `prctl` (`ask` in `sys.rs`) does what it says or is refused.
- A program's filters (`filter.rs`) are asked first, in `made` in `sys.rs`, before anything looks at the call, with the 32-bit number that the program said and whose number it is. Both ways in, `syscall` and `int 0x80` (`sys32.rs`), lead there. Another way in, or a second look at a register, goes round them.
  What a filter lets through must be safe by itself: a call that takes a program's number and a thread's (`tgkill`) checks that they belong together. `clone` and `unshare` refuse rooms and what else they don't do: a yes would be believed.
  A bit that nobody knows, or that would be left undone, is 22: `strange` in `sys.rs` has the calls whose bits are a plain list, and `odd` in `filters.rs` compares them with Linux. A new call with flags goes into both.
- Nothing catches an `iretq` that the processor refuses: it faults in the kernel and AXIOM stops. Whoever writes a `Frame` answers for `rip`, `cs` and `ss` together: with `cs` `0x23` (`UCS32`) `rip` is below 4 GB, and any 64-bit program can be there.
  Every thread gets `ds`, `es`, `fs` and `gs` anew at each turn (`set_selectors`): the last program may have left anything in them. Instructions of AMD and Intel differ in 32-bit code, so whatever changes there runs in `other_processors_have_no_other_door` too.
- Where a program's memory ends is `Space::top`, and where its stack begins `Space::stack`. `USER_TOP` is only for what holds for every program. A call in `sys32.rs` has no word that can be below 0 unless the 64-bit call reads it as 32 bits, and no address inside a structure, or it needs more than its number.
- In the kernel the number of a program, thread, group or session is always the outermost one. Whatever a program reads or names goes through `Task::shown` or `Task::meant` (`named` in `sys.rs` finds the program), at the moment when it reads: what waits keeps the outermost number.
  A new call that takes or gives such a number, a path, a user number, a port or a name without a file needs that, and a try in `rooms holds`, or it is a way out of a browser's sandbox.
- Whoever is told no about a program outside its room is told the same as about one that nobody has, by every call and in every number that counts: `Way::place` and `getdents` leave it out before anything is looked at.
- A program's path is a `Way`, made by `path_at`. The functions in `fs.rs` that take only a text (`resolve`, `lookup`, `parent`, `create`) are for what AXIOM itself looks up: with a program's path they lead out of its empty root. A path that is kept is a `Spot`: the text alone doesn't say in which tree it is.
- A new call of AXIOM's own lies between `0xA000` and `0xAFFF`, or `walled` lets rooms use it. A new kind of socket goes by `Sock::wires`, never by the room of who holds it. Rights are asked with `Who::may`, for the room that the thing belongs to.
- `rooms.rs` imports nothing from the kernel. Whatever is newly believed there needs a case in `tests/rooms.rs` and a try in `attack_rooms`, which is the part of `attack` about rooms.
- How a program ended is told only by `Proc::told`: number 1 of a room has ended when nobody is left in it. `/axiom/as-person` protects nothing and goes with 50.
- How a program ends is set once, in `Proc::ends`, by `exit_all`. Ending one thread goes through `exit_one`, which looks whether another goes on, and never through `Proc::threads`: that still counts threads which `exec` left behind.
  A new thread begins at `first_turn`, so that `leave` looks before its first step. In `finish`, `Proc::files` is handed to a thread that goes on, or a file stays open for nobody.
  Whatever makes a thread hands the caller's `filters` and `bound` on. Nobody counts as an administrator there before 50, though all are user 0.
  `filter.rs` imports nothing from the kernel and never panics or loops because of a list. Whatever is newly believed from a list is compared with Linux in `tests/filter.rs`.
- When a program ends, who takes over its children is found once, all of them are moved, and only then are signals sent. Thousands can end in one round of `run_all`, in which nobody else has a turn: `finish` may walk
  through all programs or threads a few times, but never once for each child, group or thread (only the first 18 in `send` does).
- A signal is sent only through `task::send` (`signal_proc`, `signal_group`, `Task::raise`), never by setting a bit, and never while `PROCS` is walked. Nothing it calls may use `task::cur()`:
  whoever sends says who it is (`Told`).
- A waiting signal is taken with `Task::take` and dropped with `Proc::forget`, never in `Waits` alone, or a timer that rang never rings again. Whatever changes a timer calls `Proc::plan`.
- `clone` asks for everything before it makes anything: `may_add`, then memory. Whatever it copies from now on is added to `need` there.
- Whatever gives a program a new file number asks `sys::room_for` before it makes, empties or takes anything. `add_fd` alone comes too late: the file would be empty, or the connection lost.
- `sys::TOO_LONG` is how a write past the program's own limit is told inside the kernel. Only the end of `made` makes 27 and signal 25 of it, because `writev` may still answer with a part.
- Memory a program gets in a new way asks `more` in `sys.rs`, with only what is new: once for all of it, and once for what is private and can be written, also when memory that was there becomes writable.
- In `winrun` a lock that is taken in the head of an `if let` or a `match` is held to the end of its body: `st()` there, and a call in the body that takes it too, and the program hangs for ever.
  Text is drawn and measured only with the font that the drawing area or the control has (`Dc::font`, `Win::font`), never with one looked up by its number: the program may have deleted it.
- `system/font/truetype.rs` imports nothing, makes no system calls and never gets into the kernel. Nothing in it may panic, run over, loop for ever or take memory because a file says so. Whatever is newly believed from a font needs a lie about it in `lies_in_a_font_file_are_refused`.
  Font files are read through `typefaces.rs` alone, which never maps them and never waits for one. Letting go of a `File` takes no lock: it can happen anywhere.
  Whether a letter is the file's or AXIOM's own is decided in `source` in `text.rs`, nowhere else, or a text is measured otherwise than it is drawn.
  In `winrun` a font that may be a file's is made with `Font::find` before `st()` is taken; under it only `Font::own`.
- In `winrun/sound.rs` no lock is held while the program is told something, and a header is touched only while it waits: afterwards the program frees it.
- `mprotect` can fail for lack of memory. In `winrun` its answer is looked at, or a Windows program gets an address it can't write to.
- What is on the clipboard is never logged, not even with `log_passing!`. Whatever puts text into Notes goes through `put` in `desktop.rs`, which asks for memory first, and a cut
  takes the text out only when the clipboard has it.
- Text goes into a terminal by itself only through `Paste`: marked when `Tty::marked` says so, otherwise asked about when it has line ends. What counts as asking for marks is decided in `Tty::out` alone.
  A marked paste that stops early still sends its end, or its program takes all that follows for more of it.
- `PICK_FILE` clears the box, its question and its answer in one place, `unpick`, however the wait ended. The question before a file is replaced is about that very file (its number and version), and
  nothing changes the name after it. A program whose box is open hears of nothing else: a new kind of event needs that check too.
- A box for a file belongs to `Pick::of`, a program with windows, and whatever a waiting program must not hear is asked of that and of `Body::Program`'s `of`, never of `pid`: an X11 program's windows are all the X server's. `WIN_FOR` sets that and gives no right to anything.
  Who is named in a box comes from `Proc::was`, and who is gone from `Proc::starter`, which never changes, not from `ppid`. When either program ends, `program_gone` takes the box away.
  A window that comes in front asks `under_its_box`, or it covers the box and the next key is lost. What nobody waited for (`reason`) takes neither the front nor a key from somebody who types.
- `file-box` never says yes for a person: what it can't ask ends with 255, and a message with 1. In it only `main.rs` makes system calls, and nothing in `ask.rs` may panic because of an argument.
- In `winrun` which window gets a key is decided when the key is taken out of the queue (`aim`), never when it comes: a Tab before it may still wait.
- In `winrun`, whether Shift or Control is down is asked of `State::keys`, which goes with the message that is being handled, not of `held`.
- A stopped program is woken by 9 and 18 only. Any new way to wait goes through `rest`, or a stop does nothing there. The watcher over services can't be stopped (`is_watcher`): turning off waits for it.
- A page that comes into a program's space or leaves it is counted in `Space::pages`, at the same place.
- `Drop for Open` can close the last end of a pseudo-terminal, also while a program ends. Nothing in it may use `task::cur()`, look up a path or look at a table of files, and files are let go only
  when no table is borrowed. What prints or types into a `Pty` has a limit, and `Tty::reserve` asks for all that memory when it is made: nothing may grow
  those queues later. Only a program that writes waits for room, and `Tty::out` drops the rest.
- `mem::entry` is never asked about an address in the window at `PHYS`: the loader mapped it in pieces of 2 MB, and `entry` would take what lies there for a table. `piece` and `page_of` know them.
- A new way through the kernel's heap checks a slot before it takes it and wipes both words, or a slot whose owner never wrote comes back as "freed twice". It needs a case in `mem::hurt`
  and in `the_kernel_limits_itself`. The heap's two numbers and what a slot holds are never logged.
- A page entry with `mem::NOT_OURS` belongs to a shared file, or to a start-up file that the loader read. Give pages back with `let_go`, never with
  `free_frame` directly.
- A page that others may see has `mem::COPY` and never the right to write, whatever its region allows: `mprotect` can change that later. Whoever puts a page into a second place asks `share_frame`
  first, and copies when that says no. `Space::fault` answers `Ready` for a write only when the page can be written: the kernel obeys such pages, and would stop.
- `Node::frame` gives a page that is good until the next request for memory. Find its place in the page table first, then ask for it, then count it.
- A `fork` by another thread makes a program's pages read-only while a call waits. A buffer that is written after a wait is checked again with `still(.., true)`, not `false`.
- A call that uses something up, such as a child that ended or a waiting signal, asks `mem::room` for its answer's place first, after its last wait. So does one that sets something and gives back what was there before.
- After `exec::exec` said yes, the program may already have been ended for lack of memory. Whoever isn't a program itself (`spawn`) looks at `killed`: a new task has nowhere to go on from then.
- The watcher over services may use the kernel's reserve (`needed`). Whatever it keeps because of a file or a client needs a limit.
- The kernel stops when it runs out of memory. Ask `mem::tight` before keeping bytes for a program. Bytes go into a pipe only with `Pipe::put`, after `Pipe::free` said how many: without memory a pipe stays small and its writer waits.
- What `log!` says outlives a restart and ends up in a file that every program can read. A line with a file's or a program's name, an
  address on a network or a person's words uses `log_passing!`. A panic's text is kept too: never put such a thing in one.
- Nothing `panic` calls may ask for memory. Nothing may be logged between `arch::wbinvd` and the reset after it.
- Turning off and restarting go through `leave` in `main.rs`, never straight to `power`: services write until they are told to end.
- What the desktop can do without asks `safe()` in `main.rs` and stays off in a safe start: a new driver, a program that starts by itself.
- `system/kept.rs` imports nothing. Whatever is newly believed from that memory needs a lie about it in `tests/kept.rs`; a new layout needs a new `MARK`.
- A socket may hold open files, sockets included. Whatever puts files in a queue asks `Sock::may_take`, and
  files are let go only when no queue and no table of files is borrowed.
- Nothing that `dev::poll` calls may use `task::cur()`: no program is running then. Packets between programs here
  wait in a queue that `net::settle` empties, and never call back in.
- TCP takes every byte it promised room for, whatever the socket's queue says by then. Otherwise transfers stall.
- `acpi.rs` imports nothing from the kernel. Whatever is newly believed from a table needs a lie about it in `damaged_tables_do_no_harm`.
- `settings/text.rs` imports nothing from the kernel. Whatever is newly believed from the settings file or a zone needs a lie about it in `attack`. A value that isn't valid is logged by its key alone, never its text.
  What a zone's name leads to is looked at after all links were followed. A read that failed changes nothing, and `apply` writes only what says something else: otherwise every start saves.
  Without a valid choice the kernel's clock goes by what programs find at `/etc/localtime`, whatever that is. What the watcher over services remembers of a time of day has a sum of the zone's rule with it (`mark`).
- The Settings window shows what is in use, never what the file says. A choice is carried out by `tick` alone (`Do::Choose`): `settings::choose` asks for the desktop itself. It changes one line and nothing else, and nothing at all where the file isn't an ordinary one.
- The builder's own zone never gets on a disk, an ISO or into a script: only a window is told it. Whatever copies zone files leaves out `localtime`.
- The kernel's time, the logs and `last-start.txt` are UTC. Local time is made only where a person or a program sees it: "now" with today's offset, any other time with the offset it had then.
- What a key gives is asked of `system/keys.rs`, nowhere else, with the layout that came with the event (its sixth value, only in kinds 1 and 6), never with one that was asked for earlier. It imports nothing, takes no memory and never panics.
  A layout's number stays its own for ever. Right Alt is Alt only where the layout has no third level. A letter is a `char`: what goes into a terminal, a line or a queue takes it whole or not at all, and a paste ends there.
  In `winrun` a key goes through `typed`, also from a loop of its own such as a menu's, or it stays down for ever.
- `system/zone.rs` imports nothing and takes no memory. Whatever is newly believed from a zone file needs a lie about it in `a_damaged_zone_file_does_no_harm`.
- Numbers for a key, a salt or a nonce come from `random::for_keys`. The heap's two are the only exception (`for_heap`): they are made before the generator is. `random::fill` also answers before there are enough. Nothing that counts may
  go into early answers, and a new source needs a rule in `nothing_counts_for_nothing`.
- The disk driver and the keyboard call `random::moment` too, so nothing in `random.rs` may hold `ALL` while it waits for a device.
- `random::moment` is called by the tick: it asks for no memory and logs nothing. Never log a number, only where it came from.
- `verify` is told by its caller what a signature must be for, never by the record. A new purpose gets the next number in 49's list, and none is used twice.
- `system/crypto` has no `unsafe`, makes no system calls and doesn't panic because of its input. Only its part `web` (feature of the same name) lets a library, `ring`, ask the
  system for random numbers: never turn it on in the kernel. `web` has no way round its check, and gets none: not for tests either, which use `knows web`.
  The kernel may not contain SSE instructions: the registers belong to the program that called it.
- `net/wire.rs` and `net/tcp.rs` import nothing from the kernel. Whatever is newly believed from the network needs a
  lie about it in `a_hostile_network_does_no_harm`.
- Tests run on a network that leads nowhere. Only a test that needs this computer uses `Net::Open`.
- When a person closes a window, call `ask_close`, never `close`, which loses what isn't saved. A new kind of window with
  something to lose needs its question there and in `ask_stop`.
- `Node::read` and `read_at` can fail: no memory, or a disk that doesn't answer. Never take that for an empty file or its end.
- `save` never writes that a name is gone before it has the contents under the new one, and never drops the only good copy of a file.
- Any request for memory can take back the pieces of files that `lazy.rs` keeps. Nothing may ask for memory between finding a piece and having copied
  from it, and `give_back` may do nothing but free pages.
- Change the loader's choice (`files_for_later`) together with what `virtio.rs` and `lazy::init` accept, and run the tests with `AXIOM_READ_ALL=1` too.
- Every program in `/programs` on the disk is a line in the desktop's menu, and the mouse tests count
  lines. A program only tests need goes in with `inside`'s extra files.
- `/proc` is made anew at every look, by filling the folder there. Never turn an existing node into another kind: a file's
  pages would be freed while programs have them mapped. Say what a list costs with `mem::heap_cost`, not a guess.
- `picture/` imports nothing but `squeeze`, has no `unsafe` and never gets into the kernel. Nothing in it may panic, run over, loop for ever or take memory because a file says so: `fits` and `room` are asked first,
  and what is kept besides the picture is counted. Whatever is newly believed from a picture needs a lie about it in `tests/pictures.rs`. A JPEG's numbers are libjpeg's to the last bit, or there is nothing to compare with.
  `viewer` opens only ordinary files, never waits for one on the thread that answers its window, and lets go of a picture before it reads the next.
- In `kit`, only `mod.rs` makes system calls, and nothing may panic whatever an app says or a person does. An app's function runs several times for an event: a control answers yes only in `Pass::Hear`, with the places that
  were drawn. What `Ui` keeps between two calls goes when its control goes (`measure`), or it grows for ever. A picture's dots are kept in `Seen`, one for each picture, or the last one is shown under the next one's name.
  What waits is heard only while every control is where the person saw it (`moved`); no event may go round `hear_all`.
- In `unpack`, only `main.rs` makes system calls. Nothing in the other two files, nor in `squeeze.rs`, may panic, loop for ever or take memory because a file says so.
  `plan` checks everything and changes nothing; whatever is new goes there first, with a harmful package in `a_harmful_package_does_nothing`.
  For an AppImage `Image::open` in `squash.rs` does that, with a lie in `a_harmful_file_system_is_refused`. Whatever several files may share there needs a limit on how often it is unpacked, not only on what comes out.
  A folder of an AppImage in `/tmp` is deleted only by whoever has its lock, and after its own lock was free only if its number is still the same.
- In `fetch`, only `main.rs` makes system calls. Nothing in `http.rs` may panic, loop for ever or take memory because a server says so, and an answer that can be read in two ways is refused.
  Whatever is newly believed from a server needs a lie about it in `tests/fetch.rs`. No option, variable or setting may change whom it trusts; tests put another list in the place of `/axiom/roots.pem`.
  Only the very file that a run wrote gets its name or is deleted: `Part` looks at the file's number, because a person may have replaced it.
- Nothing under `/apps` is believed: every program can write there until 50. The menu and Files ask `each_app` in `desktop.rs`, `open` has the same rules in `app_for`, and a change to one belongs into the other. Whatever is newly believed there needs a lie in `LIES` in `tests/axiom.rs`, which the menu and `open` are both shown.
  `system/apps.rs` imports nothing, takes no memory and never panics. An icon is decoded in the workshop, never in the kernel.
  Whether an app's program is there is looked up without following a link (`has_program` in both): a thousand chains of links would stop everything for seconds.
- A window comes to the front by its program's wish only through `win_raise`, once for each key or click, or two programs fight for the place without end.
- What `open` hands to an app begins with `http://`, `https://` or `/`, or a link could be an option such as `--no-sandbox`. Only `what` in `what.rs` decides that, and it makes no system calls and never panics.
  An app that it starts has nothing of whoever asked: no variable, no open file, no session. After `fork` there is only one thread, and it has to stay so, or the child may not ask for memory.
- In `services`, only `main.rs` makes system calls. Nothing in the other three files may panic, loop for ever or take memory because a file, a service or
  a client says so. `main.rs` never waits for one of them: whatever is new goes through its one `poll`. Between `fork` and `execve` (`child`) nothing may ask for memory.
  Its own files are opened with `open` there, never with `fs` directly: a service may have put a pipe in their place.
- A job begins at its time only in `read_again`, after the folders were read. Its last start is on the disk before it does, also with `start`. What sets a job's due time goes through `plan` in `watch.rs`.
  A folder that can't be read never counts as empty there: every service in it would be stopped.
- With no service files the watcher writes nothing, not even a folder: every start of the desktop has one, and save disks can be tiny.
- Folders can be 2,000 deep and the kernel's stack is small. Walk the tree with a list. Letting go of a folder is safe
  anywhere, because `Drop` for `fs::Node` does that.
- The layout in `save/format.rs` is on people's disks. Raise its version before changing it.
- Programs live below `mem::USER_TOP`. `exec` must pass `Elf::fits` before it maps anything.
- A change to any of these needs a matching step in the `attack` test in `tests/axiom.rs`.
- The security work so far covered clone, signal handlers, exec, mremap, brk, waiting
  reads and writes, `write_at`, local and Internet sockets and shared memory. It was not an audit of every system call. Treat the kernel
  as safe for trusted programs only.

**Build**

- `build.rs` is the only place nested builds are configured. A new source folder under
  `system/` needs its own `cargo:rerun-if-changed` line there, or edits will not rebuild.
- The nested cargo runs set `RUSTC_BOOTSTRAP=1` and use `-Zbuild-std`. Do not "fix" that:
  the kernel and loader compile `core` themselves, which is why the toolchain is pinned.
- `src/apps.rs` puts an app on the disk whole or not at all, and only under `/apps/<name>/<version>/`. Whatever is newly believed from a recipe or a packed file needs a lie about it in `tests/apps.rs`.
  Libraries that an app's programs need come from this computer, as for `programs/`. Where they lie on the disk is never the app's word: `add_libraries` in `src/image.rs` takes only plain paths in its `PLACES`, and any number in a program may be a lie.
  The full image (`--apps` with `--iso` or `--disk`) is refused in `builds/`, which is public; `not_public` in `src/main.rs` goes by the real folder.
  `build.sh` deletes and overwrites. Whatever it newly does to a folder or a file first makes sure that it is its own, with a try in `the_build_script_keeps_to_its_own`.
  Compiling an app has no network: what it needs is got in the step `fetch`. A recipe's sum is changed only for a file that has passed the app's tests.
- Every part is built from `system/crypto/vendor` and `rust-src`, never from the network. A library is added as `docs/EXTENDING.md` says.
- Tables that this computer's programs add to (kinds of files, settings, readers for pictures) are never copied to a disk, because disks get shared and they tell what is installed here. `add_gtk` in `src/image.rs` makes them from what every system has.
- A new file on the disk needs a `put` line in `build.rs`. Two disk paths that differ only in
  capital letters fail the image build on purpose.
- The Windows samples link with `/nodefaultlib` and `/entry:start` (`system/samples/build.rs`).
  They must not use `std`.

**Writing**

- Text a person sees says what happened and why, in plain words, with no jargon. Follow the
  messages in `exec::identify`. The tests assert on several of them word for word.
- Never claim a kind of program works unless that program has run inside AXIOM. Record what
  ran in `docs/STATUS.md`.
- Code style is dense: long lines, one `//!` header per file saying what it is for, `///` only
  where the reason is not obvious. Match the file you are in.

**Git**

- To build a stage of a spec, follow "From a stage to a commit" in `docs/specs/README.md`: a branch and a worktree of
  its own, then merged into `dev`. `cargo test --test docs what_to_build_next -- --ignored --nocapture` says what can be started.
- Work on `dev`. `testing` is the review branch. Do not push to `main` unless the owner says
  the work is production-ready.
- `builds/` is public once pushed and adds some 40 MB per build for good (GitHub takes no file over 100 MB, and a disc has 96). The source that `save-build.sh` leaves in `target/` has to be published first, as a release. Run `save-build.sh` only when
  the owner asks for a build.
- Never `git add -A` or `git add .`. Stage files by name.
- `craft.json`, `feed.json`, `usage.json`, `inbox/`, `investigation.cany/`, `pinned/`,
  `capture/`, `agent-session.jsonl` and `build-activity.log` are records written by the Craft
  Anything tool. Do not edit them. The last two are ignored by git.

## Where things go

One line each. `docs/EXTENDING.md` has the steps.

- Linux system call: an arm in `call` in `system/kernel/src/sys.rs`.
- AXIOM's own system call: the number `docs/ROADMAP.md`, decision 6, gives it, never simply the next one
  after `0xA00A`: those up to `0xA02A` are promised to specs. The same constant goes in
  `system/userland/src/lib.rs`.
- X11 request: `run` in `system/userland/src/bin/xserver/tree.rs`.
- Windows function: inside the `api!` block of the matching file in `winrun/`.
- DOS or BIOS service: `dosrun/main.rs`. Processor instruction: `dosrun/cpu.rs`.
- A message for a kind of file AXIOM can't run: `identify` in `system/kernel/src/exec.rs`.
- App with a window: the kit, as `docs/EXTENDING.md` shows. Only one that needs kernel data: `Do` and `Body` in `system/kernel/src/desktop.rs`.
- Shell command: `builtin` in `system/userland/src/bin/shell.rs`.

## Debugging

- The kernel logs to the serial line with `log!`. The tests capture that line in a file and
  print it when an assertion fails. `cargo run -- --script FILE` is the quickest way to try
  something and read the log; `--log` shows it beside the window.
- A kernel panic logs `called from:` with addresses. The tests and `--script` print the
  function names below it; `--where` names a single address.
- `export AXIOM_TRACE=calls` in AXIOM's terminal, or in a script, logs every system call of the programs started
  after it, with its answer. `busybox dmesg` shows the log inside AXIOM.
- `target/axiom-last.log` has what the kernel said in the last window, unless `--log` was given.
- `target/axiom-missing.txt`, rebuilt by `cargo test`, lists every system call and Windows
  function a program asked for and did not get, and the calls AXIOM says yes to without doing them.
- A Linux program that needs a system call AXIOM lacks gets error 38, and the kernel logs
  `[axiom] <program> asked for unknown system call <number>`.
- A Windows program that imports a function AXIOM lacks still starts. If it calls that
  function it stops with `<exe> needs the Windows function <name>, which AXIOM doesn't have
  yet.` (exit code 120).
- `export AXIOM_TRACE=1` in AXIOM's terminal adds two more kinds of line from `winrun`:
  functions a program asked for by name while running and did not get, and exceptions raised.

## State on 2027-01-02

Boots to a desktop in QEMU. Runs 64-bit Linux terminal programs (static and dynamic), 64-bit
Windows console programs and small windowed ones, X11 programs (`kcalc`, `kdialog`, `zenity` and `yad` of those made with Qt and GTK, and the ArtCraft launcher, which installs AniCraft and starts it; LibreOffice, when a disk brings it along; Brave showed pages and PDFs with its sandbox on, and doesn't come along until Brave Software has said yes: the first start offers to fetch it from its makers, `get-brave`, and it has run for eight hours in QEMU), and 16-bit DOS `.com` and `.exe` programs. A disk or an ISO file made with `--apps` has the launcher in its menu. Links and pages open in an app that says it opens them, and none that comes along does: Brave does once it is installed. Opens `.deb` and `.rpm` packages and starts AppImages. Starts programs without a window from files in `/etc/axiom/services` and a person's own folder, also at a time (`services add`). Gets files from websites it is sure of (`fetch`). A double-click opens a PNG, JPEG, GIF or BMP.
Opens pictures (PNG, JPEG, GIF, BMP) with a double-click.
Shows the time of the zone in `/etc/axiom/settings` or `/etc/localtime`, for all programs; the Settings window chooses zone, clock and keyboard. Ten keyboards: US, UK, German, French, Spanish, Portuguese, Italian, Swedish and Finnish, Danish, Norwegian. Letters that take two keys can't be typed yet.
Windows programs use TrueType files from `/home/fonts`, a path or their memory; nothing else does yet.
One clipboard for text, used by Terminal, Notes, Windows programs, X11 programs and `clip`; a box to choose a file, which Windows programs use to open and save.
The start-up disk is read as needed; new and changed files are held in memory and kept between starts on a second disk, `axiom-data.img`. IPv4 networking through QEMU. Sound for Windows and DOS programs and Linux programs that use ALSA or `/dev/dsp`, not for those that know only PulseAudio. Of 32-bit programs only small static Linux ones of its own, and no
large GTK and Qt programs. One processor. `docs/STATUS.md` has the full list and the order
of what to build next.
