# Build and test

## What you need on this computer

- Rust 1.98.1 with the `rust-src` component. `rust-toolchain.toml` pins it and rustup installs
  it on first use.
- `qemu-system-x86_64`.
- OVMF firmware. `src/lib.rs` (`firmware`) looks in six usual places, including
  `/usr/share/ovmf/OVMF.fd` and `/usr/share/OVMF/OVMF.fd`.
- Optional: `sfdisk` (package `fdisk`), a second opinion on the ISO's partition table.
- Optional: BusyBox at `/usr/bin/busybox` or `/bin/busybox`. `build.rs` copies it onto the
  disk and links every command it offers into `/bin`. Without it, AXIOM's own shell covers
  the basics.
- Optional: `/usr/bin/bash` and `/usr/bin/perl`, used by one test, and `bc`, `jq`, `rg`, `gh` and `timeout` in
  `/usr/bin`, used by another.
- A C compiler (`cc`). `ring`, a library for secure connections, has C and assembly in it.
- `openssl` 3.0 or newer: the other side in the tests of secure connections, which are skipped without it.
- Optional: `aplay` and `speaker-test` (package `alsa-utils`), `ffplay` (`ffmpeg`) and ALSA's plugin for `/dev/dsp` (`libasound2-plugins`), used by the tests for sound of Linux programs. With the plugin here, Linux programs in `/programs` are heard too.
- Optional: `rpmbuild` (package `rpm`), `cpio`, and `mksquashfs` and `unsquashfs` (`squashfs-tools`), to compare packages with. `ffmpeg`, to compare letters of font files with FreeType's. `xeyes`, `xclock` and `xlogo` (package `x11-apps`), `xclip`, `kcalc`, `kdialog`, `zenity`, `yad`, `fonts-dejavu-core` and `Xvfb`, used by the tests for Linux programs with windows. `ckbcomp` (`console-setup`), to compare keyboards with. `dbus-daemon` and `dbus-send`, used as a service. `libreoffice-writer`, `libreoffice-calc`, `fonts-liberation` and `fonts-opensymbol`, for the tests of LibreOffice, which also run this computer's own without a window and with a profile of their own.
- For GTK programs in `/programs`: `update-mime-database` (`shared-mime-info`) and `glib-compile-schemas` (comes with GLib, `libglib2.0-0t64` in Ubuntu 24.04), and `librsvg2-common` for SVG. Without them the disk is made all the same, and GTK 3 programs may end at their first picture or box.
- `cargo run -- --apps` also needs `sha256sum`.

No cross-compilers and no linker scripts beyond the two in the tree.

## How the build works

`cargo build` compiles `build.rs` first. `build.rs` then:

1. Renders the fonts from `system/font/font.rs` into `$OUT_DIR/fonts` (`mono.bin`, `ui.bin`,
   `bold.bin`, `big.bin`, and `strokes.bin` with every letter) and passes that folder to the nested builds as `AXIOM_FONTS`.
2. Starts six nested `cargo build --release` runs side by side, one per part:

   | Part | Target | Extra flags | `-Zbuild-std` |
   |---|---|---|---|
   | `system/loader` | `x86_64-unknown-uefi` | none | `core,alloc,compiler_builtins` |
   | `system/kernel` | `x86_64-unknown-none` | static relocation, kernel code model, frame pointers, older symbol names, `-T system/kernel/link.ld`, and `--cfg chacha20_backend="soft"`, `--cfg sha2_backend="soft"` | `core,alloc,compiler_builtins` |
   | `system/userland` | `x86_64-unknown-linux-gnu` | `+crt-static` | not used |
   | `system/samples` | `x86_64-pc-windows-msvc` | linker is `rust-lld` | `core,compiler_builtins` |
   | `system/dos` | `x86_64-unknown-none` | static relocation, `-T system/dos/com.ld` | `core,compiler_builtins` |
   | `system/linux32` | `i686-unknown-linux-gnu` | `+crt-static`, static relocation, linker is `rust-lld` with `ld.lld` | `core,compiler_builtins` |

3. Copies the results into `$OUT_DIR/system`, laid out as on the disk, and writes
   `axiom/links`.
   It also gathers the licences of the libraries in `system/crypto/vendor` into `/axiom/licences/crypto.txt`, and lays out the list of whom to trust on the Internet from `system/certs`,
   whose `README.md` says how to renew it.
4. Exports that folder to the host crate as `AXIOM_SYSTEM` (`env!` in `src/lib.rs`).

The disk image itself is made later, at run time, by `axiom_host::make_disk`.

### Things that look wrong and are not

- **`$OUT_DIR/libraries`** is a folder of links to the source of every library: ours in `system/crypto/vendor`, and those that Rust's own `core` needs,
  which come with `rust-src`. Cargo wants all of them in one place, and the kernel builds `core` itself. With that folder every part is
  built with `--locked --offline`: nothing comes from the network. There is no `.cargo/config.toml`, because every nested build would follow it.
- **`system/crypto/nothing/windows-sys`** is an empty library. `ring` names one for Windows on ARM, which with its companions would put over 50 MB into git. Nothing here is ever built for that.
- **Changing a library:** its version in `system/crypto/Cargo.toml`, then `cargo vendor --versioned-dirs vendor` in `system/crypto`, then `cargo generate-lockfile --offline` is not enough
  for the other two: give `system/kernel/Cargo.lock` and `system/userland/Cargo.lock` the same versions. `one_version_of_each` says when they differ. A new name also goes into `deny.toml`, after spec 49's list.
- **`-Csymbol-mangling-version=legacy`** on the kernel. `src/symbol.rs` reads the older way of
  writing names, which takes a few lines; the newer one takes a few hundred. It needs
  `-Zunstable-options`.
- **`RUSTC_BOOTSTRAP=1`** on the nested builds lets a stable toolchain use `-Zbuild-std`. The
  kernel and loader need `core` and `alloc` compiled for their own targets.
- **Removed environment variables.** The nested builds drop `CARGO_ENCODED_RUSTFLAGS`,
  `CARGO_TARGET_DIR`, `CARGO_BUILD_TARGET` and `RUSTC_WORKSPACE_WRAPPER` so that the outer
  build's settings do not leak into parts built for a different machine.
- **Separate target folders.** Each part builds into `$OUT_DIR/target-<name>`, so the five
  runs do not wait on each other's lock.
- **The DOS programs are Rust files.** `system/dos/src/bin/*.rs` hold 16-bit machine code
  placed in a `.com` section; `com.ld` writes that section out as a flat file starting at
  `0x100` and throws the rest away.
- **`[workspace] exclude = ["system"]`** in the root `Cargo.toml`, and an empty `[workspace]`
  in each part, keep the parts from being pulled into the host build.

### When a build misbehaves

- A part fails to compile: `build.rs` prints `AXIOM's <part> didn't compile:` followed by that
  part's own compiler output.
- An edit has no effect: the path is missing from the `cargo:rerun-if-changed` list at the top
  of `main` in `build.rs`.
- To build one part by hand, copy the flags from the table. It is rarely worth it; let
  `cargo build` do it.

## Saved builds

`./save-build.sh` makes an ISO file and keeps it in `builds/`. `--note TEXT` adds a remark and
`--to FOLDER` saves it elsewhere, which is how to try the script out. It:

1. Builds the last commit in its own copy of the code, `target/iso-source`. Uncommitted changes are
   listed and left out.
2. Gets the source of the packages whose libraries go on the disc, about 450 MB, from Launchpad into `target/iso-packages`. What is
   there already isn't fetched again. It stops when a library that Brave needs is missing here ("Get Brave" in 46).
3. Runs every test on that copy, as `AXIOM_NO_SKIP=1 cargo test` does, so this computer needs
   everything the tests use. What they print is in `target/save-build-tests.txt`.
4. Describes the commit and everything since the previous build. The text is in `details.md`, on
   the disc as `BUILD.TXT`, and inside AXIOM as `/axiom/build.txt`.
5. Starts AXIOM from the ISO, with a new file for its files, and runs a Linux, a Windows and a DOS program. It also refuses an ISO
   that has your home folder's name in it, has Brave itself on it or is over GitHub's limit of 100 MB. It has about 96 MB.
6. Stores BusyBox's source in `builds/sources` when this version isn't there yet. That needs the
   internet, and Ubuntu's `busybox-static` package.
7. Saves the build with the first 4 KB of a file for AXIOM's files, from which two commands in the README make a whole one. Writes
   `builds/README.md` again and points `builds/latest` at it. When a step before this fails, the list stays as it was.
8. Puts the sources into one file, `target/axiom-….tar`, and says how to publish it as a release on GitHub. **That comes before the
   disc is pushed:** `details.md` says that the source is there.

It never commits and never publishes.

`src/iso.rs` writes the disc. The start-up volume is too long for the length field in the disc's
start-up list, so the length is 0, which UEFI reads as "to the end of the disc". Only the second
copy of the stick's partition table follows the volume, which has its own size. `cargo test --test iso`
starts the file as a CD and as a USB stick.

## Brave, as a person gets it

`AXIOM_PICTURES=FOLDER cargo test --test axiom the_real_brave -- --ignored --nocapture` installs the real one over the Internet, 160 MB, opens a page, saves it, looks at `brave://sandbox` and
starts AXIOM again. With `AXIOM_FULL=FOLDER/README.md`, where `save-build.sh --to FOLDER` saved a disc, it starts that disc with the commands that stand there. Everything else about it is tested with a made-up package (`tests/axiom/get_brave.rs`).

**A day in Brave** (46, stage 9), with `ffmpeg` and `pdftotext` on this computer:

```
AXIOM_DAY=FOLDER AXIOM_PICTURES=FOLDER cargo test --test axiom day_ -- --ignored --nocapture --test-threads=1 --skip day_long
AXIOM_DAY=FOLDER AXIOM_PICTURES=FOLDER cargo test --test axiom day_long -- --ignored --nocapture      # 8 hours
```

`AXIOM_DAY` takes 3 GB: the save disk with Brave, installed once. Delete `brave.version` there to install anew. Each test prints `DAY item | passed or failed | numbers` and leaves AXIOM's log as `log.txt` beside the pictures, and whether the pages look right only somebody who looks at the pictures can say.
`day_long` writes `long.tsv` beside the pictures, a line a minute. `AXIOM_DAY_HOURS=1 AXIOM_DAY_ROUND=3` tries it in 20 minutes; it then says `tried` and not `passed`, because that is too short to see whether something grows. A processor with fast and slow cores: the tests stay on the fast ones by themselves (`taskset`), because the film fails on a slow one. `AXIOM_DAY_ANY_CORE=1` leaves that out.

## The launcher, and the full image

`apps/artcraft-launcher/get.sh` gets the ArtCraft launcher from its makers, checks it with `gpg` and puts it into `apps/built/`. With that file there, `cargo run -- --iso FILE --apps` makes the full image. It can't be written into `builds/`.
To see it start as a person would: `AXIOM_FULL=FILE AXIOM_PICTURES=FOLDER cargo test --test axiom a_full_image -- --ignored --nocapture`, and the same with `AXIOM_HOW=stick`. A new working tree has no `apps/built/`: copy it there, or the tests with the launcher's recipe say `SKIPPED`.

## Running

```
cargo run                       # QEMU window, desktop; files are kept in axiom-data.img
cargo run -- --log              # the same, with the kernel's messages in this terminal
cargo run -- --log FILE         # the kernel's messages in a file instead
cargo run -- --script FILE      # no window: run a script inside AXIOM, exit with its code
cargo run -- --data FILE        # keep AXIOM's files in this file; made when missing
cargo run -- --new-data FILE    # only make such a file, empty
cargo run -- --no-data          # keep nothing
cargo run -- --no-net           # start without a network
cargo run -- --add PATH         # also put a file or folder in /programs; may repeat
cargo run -- --apps             # also bring the programs of apps/ along; ends with a sentence when one hasn't been built. Takes 1 GB of memory here and some 20 seconds more
cargo run -- --where ADDRESS    # name the kernel function at an address, start nothing
cargo run -- --disk axiom.img   # write the disk image and stop
cargo run -- --iso axiom.iso    # write an ISO file and stop; --about FILE describes it, --apps brings the apps along
cargo run -- --packages         # list the packages whose libraries such a disc has, for Brave
cargo run -- --cd FILE.iso      # start from an ISO file; goes with --script, --log and --data
```

Without `--log`, the kernel's messages from the last window are in `target/axiom-last.log`. If the kernel crashed,
`cargo run` says so and names the functions. That log stops at 16 MB for each start; `busybox dmesg` inside AXIOM has the newest 256 KB.

`axiom-data.img` is in the repository's folder and ignored by git. It is 2,560 MB long but only takes
up what is used. One made before 2027-01-01 has 256 MB, in which Brave has no room. Delete it to start over. A script keeps nothing unless `--data` is given, so that
it does the same every time. One file can be used by one AXIOM at a time; `--no-data` starts a second.

A file changed or deleted inside AXIOM stays so after a rebuild, even when the new disk image has a
newer version. If a program you added doesn't show up, look for this first, with `--no-data`.

`--script` prints everything AXIOM prints as it arrives. It exits with 1 when AXIOM stopped
before the script did. `--add` works with every other flag. A flag that doesn't exist prints
the list and exits with 2.

`AXIOM_READ_ALL=1` in front of `cargo run` or `cargo test` makes the loader read every file at the start, as it does from a CD.
The tests have to pass both ways.

`axiom_host::computer` builds the QEMU command: machine `q35`, 1024 MB (`cargo run` with a window or with kept files: 2560), standard VGA, a
network that leads nowhere, the disk as a virtio drive that forgets what is written to it (`snapshot=on`).
`computer_with` adds a second disk, which keeps what is written: the save disk. It uses KVM when `/dev/kvm` can be opened
for reading and writing, otherwise slower emulation.

`computer_on` takes the kind of network. `Net::Open` is what `cargo run` uses: programs in AXIOM reach the Internet, the home
network and this computer's own services, because QEMU's built-in network can't allow the first without the others.
`Net::Closed` has an address and a name server but no way out (`restrict=on`), so that no program under test
reaches the real Internet; every test uses it unless it says otherwise. `Net::None` has no card.

## The tests

`cargo test` runs the unit tests in `src/` and the files in `tests/`.

### `tests/crypto.rs`

Runs the program `knows`, which checks AXIOM's cryptography against published examples and the generator of random numbers against its own rules. The checks are in
`system/crypto/src/known.rs` and `known_secrets.rs` (sealing, signatures, passwords), because they also run inside AXIOM and in the kernel (`known_answers_inside`; the setting `opt/axiom/knowntest`). The workshop itself doesn't use the crate. It also
compares the three lock files with `system/crypto/vendor`. Whether a library has a known flaw is asked by `cargo deny`, and whether `vendor/` is what the makers published by `cargo vendor` and `diff`, both on GitHub, because that takes the network; `deny.toml` has the command.

The tests of secure connections start servers with `openssl s_server`, through `tests/common/tls.rs`, which makes new keys on every run: no secret key may ever be in the repository. They ask
with `knows web`, which can be told whom to trust and what time it is. `fetch` can't, and mustn't. The roots in `system/certs` are compared with what its README says of them.

`axiom_host::with_less` takes sources of random numbers away from a virtual computer, and `opt/axiom/moments` makes more moments count one bit, never fewer. `a_gigabyte_of_random_numbers` in
`tests/network.rs` is ignored: run by hand, it writes 1 GB to `target/random.bin` for `dieharder` or `PractRand`.

### `tests/acpi_tables.rs`

Includes `acpi.rs` directly and hands it ACPI tables as QEMU writes them, then with every byte, length and address
wrong. In `tests/axiom.rs`, `turning_off_goes_through_the_acpi_tables` and `restarting_goes_through_the_acpi_tables`
use a virtual computer of the older kind (`-machine pc`) where needed, because on `q35` the old fixed port still works.
`a_computer_that_lacks_something_is_refused_with_the_reason` and `a_wrong_clock_is_put_right` take features away from the
virtual processor and make the clock's figures wrong with `opt/axiom/tsc` and `opt/axiom/drift`. Tests that run AXIOM with
less than 900 MB set `opt/axiom/anymemory`.

### `tests/sound.rs`

Includes `system/kernel/src/snd/mix.rs` directly: every rate and format keeps its tone, however the bytes are cut up, and nothing a program says does harm. What is played is tested in `tests/axiom.rs`, where
QEMU writes it to a file (`wav`) or takes its time without being heard (`none`). A card that stops at once is `none,timer-period=30000000`. That file never shows that the card ran dry: it is only shorter. So the kernel counts
that, and says it when AXIOM turns off. The setting `opt/axiom/tone` has the kernel play one tone by itself and turn off. Scripts and other tests have no sound card.

### `tests/kept.rs`

Includes `system/kept.rs` directly and hands it memory as a restart may leave it: noise, every field wrong, and every 97th byte of the text.
It also reads the kernel's own code: lines with names in them have to use `log_passing!`. In
`tests/axiom.rs` the setting `opt/axiom/crash` with the value `once` makes AXIOM crash only when nothing was kept, and restart even when a
script is to run, so that one run of QEMU has a crash and the start after it. `later` does so after the desktop was drawn, `twice` crashes
again while it reports, `full` uses up all memory first. Any other value crashes and turns off.

Tests that press a key while the loader listens set `opt/axiom/patient`: it then listens for 5 seconds instead of one. Only
`shift_gives_a_safe_start` goes without, so that the second a person gets is tested too. Press nothing before
`Hold Shift` is in the log: keys sent earlier hold up the firmware, by up to half a minute.

### `tests/packets.rs`

Includes `net/wire.rs` and `net/tcp.rs` directly. Millions of random and damaged packets go through the reader,
and two TCP ends exchange data through a line that loses, doubles, reorders and delays, always in the same way.
QEMU's network does none of that, so only this test tries it.

### `tests/driven.rs`

The words on the line on which AXIOM can be asked what is on its screen (101): every question, nonsense and lines that are too long, quoting with every byte, and answers in pieces.

### `tests/docs.rs`

Reads `docs/` and nothing else. Every spec has its sections in order; links lead somewhere; status and
needs are the same in the specs and in `docs/ROADMAP.md`, without circles; tests don't sleep in more places than before; call numbers, window
events and permissions are given out once; every file a spec wants to change exists or is made by a
spec; and "What can be started now" lists exactly what can. When it fails it names the line to change. After
building a stage, change the spec's status and the roadmap's row together.

### `tests/fetch.rs`

How `fetch` reads addresses and what web servers say, without a network and without QEMU: `system/userland/src/bin/fetch/http.rs`. Add a lie here for whatever is newly believed from a server.

### `tests/signed.rs`

Who signed a text (`system/crypto/src/signed.rs`): signatures that GnuPG makes here with keys of its own, and the same changed, cut, of another kind and by somebody else. Without QEMU. By hand, one of Brave's own lists.

### `tests/get_brave.rs`

What Brave's lists say, and what is left out of them (`get-brave/index.rs`): versions, sizes, sums, damaged lists, and when there is too little room or memory. Without QEMU.

### `tests/network.rs`

| Test | Checks |
|---|---|
| `internet_sockets_work_as_they_do_on_linux` | `nets` prints the same on this computer and inside AXIOM, through `127.0.0.1` |
| `windows_sockets_work_as_microsoft_describes_them` | `sockets.exe`, which asks for half its functions by number |
| `the_network_reaches_this_computer` | With an open network: 20 MB with the right checksum, and a UDP answer |
| `names_are_found_and_tests_cannot_get_out` | Names from a server inside AXIOM, the list of certificates, and that nothing gets out |
| `fetch_knows_who_answers` | With an open network: `fetch` against a server on this computer. Every refusal word for word, and what is on the disk afterwards |
| `fetch_while_other_things_happen` | Somebody deletes, replaces or makes the files while `fetch` still waits; a silent server and an address where nobody is. Takes a minute and a half |
| `fetch_goes_by_the_clock` | The same server when AXIOM's clock says 2040 |
| `a_hostile_network_does_no_harm` | The test is the other end of the cable. Add a step here for anything new that is read from outside |
| `a_silent_network_does_not_stop_the_start` | Nobody answers, and AXIOM starts all the same |

### `tests/saves.rs`

Compiles `save/format.rs` directly. 20,000 rounds of saves cut short with random sectors missing,
and 20,000 of damaged ones. What comes back is always some number of whole saves, and never less
than what was flushed.

### `tests/file_box.rs`

What `/axiom/file-box` makes of the arguments that programs give `zenity`: every row of the table in spec 46, stage 5, names that aren't text, and 200,000 lists of arguments made at random. No QEMU.

### `tests/files_list.rs`

No QEMU. Compares the start-up disk's list of files with the disk, and throws damaged lists at its reader.

### `tests/font.rs`

Uses `draw.rs`, and the kernel's own `gfx.rs` and `term.rs`, without a virtual computer. It holds the ready-made letters still by a checksum, compares
drawn ones with them, draws them at all sizes from 6 to 200, bold, slanted, narrow and of equal width (`target/sizes.ppm` shows some), looks for letters that are missing, leave their cell or look like another, throws damaged files at the reader, and writes nonsense
to a terminal to see that no half of a wide letter is ever left. How many cells a letter takes is compared with this computer's C library.

It also reads font files with `truetype.rs`. `tests/common/made_font.rs` makes small ones, so what must come out is worked out by hand and no one's font is needed. The same files and DejaVu Sans, when it is here, are compared with FreeType, which `ffmpeg` brings
(without `ffmpeg` that part is skipped). Files cut at every length, with random bytes and with lies about each number that is believed must do no harm, in a time limit.

### `tests/notes.rs`

Compiles `notes.rs` directly. 20,000 random texts come back byte for byte, and random edits do what they do to a plain
list of characters and line ends.

### `tests/rooms.rs`

Compiles `rooms.rs` directly: who may write a room's maps and with what in them, rights that only become fewer, numbers in rooms inside rooms, and what a room forgets of numbers that are gone.

### `tests/filter.rs`

Compiles `filter.rs` directly. 4,000 random lists of a filter are put over a program on this computer: Linux takes and refuses the same ones, and says the same about a call with random arguments.
300,000 lists of nonsense do no harm, also those that were refused, and thousands of lists that hang on each other are let go of on a stack of 64 kB.

### `tests/locks.rs`

Compiles `lock.rs` directly. 20,000 random locks by three owners do what they do to a plain list of bytes. Also limits, places that
wrap around, and programs that wait for each other in a circle.

### `tests/apps.rs`

Reads recipes with every kind of mistake and unpacks files that lie: links, `..`, names twice, too large, cut off, and changed at random. Nothing of those may get on a disk. Every recipe in `apps/` has to be readable, and none may come from the future.
Programs with wild numbers in their headers may do no harm, nor say where libraries go.

`apps/artcraft-launcher/get.sh` runs with a key made for the test: a changed archive, a changed list, another key and a link in the file's place give a sentence and leave nothing.

### `tests/open.rs`

Compiles `open/what.rs` directly: which addresses and files are taken, which sentence each other gets, and arguments made at random, none of which may come out as something that an app could take for an option.

### `tests/names.rs`

Compiles `name.rs` directly: every byte, every pair, cut-off letters and 100,000 random names come back as they were, and no two are kept as one.

### `tests/kit.rs`

Compiles `kit/ui.rs` and what it draws with directly and hands it the kernel's events: each control with keys and mouse, a list of a billion lines, a picture moved by hand, and `anything_at_all`,
300 made-up apps with 60 events each. What is drawn afterwards has to be what is drawn a second time. `what_nobody_has_seen_is_not_answered` presses Enter twice before anything is drawn. `colours_are_the_desktops` compares `look.rs` with `desktop.rs`.

### `tests/pictures.rs`

Compiles `picture/` and `squeeze.rs` directly. About 800 JPEGs made by `cjpeg` and 530 files made by ImageMagick (`magick`, or `convert` in older versions) come out as ImageMagick
reads them, to the last dot. PNG, GIF and BMP are also made by the test itself, with the odd things that no tool writes. 15,600 cut or changed files do no harm: memory is
counted, and each may take 2 seconds. Versions 6.9 and 7.1 were compared; the older one reads 16-bit BMP one off and its own run-length files wrongly.

### `tests/squeeze.rs`

Compiles `unpack`'s decoders and archive readers directly. What this computer's `gzip`, `xz`, `zstd`, `tar`, `cpio`, `rpmbuild` and `mksquashfs` pack comes back; a changed or cut file is an
error; 100,000 to 200,000 spoiled inputs for each do no harm. For whoever changes a decoder, ten million for each, in about 20 seconds with 16 processors:
`cargo test --test squeeze ten_million -- --ignored`.

### `tests/settings.rs`

Compiles `settings/text.rs` directly: the settings file with everything odd in it, names of zones good and harmful, what the clock says with 24 and 12 hours, a line changed while every other byte stays, and the list of places, this computer's and damaged ones.

### `tests/keys.rs`

Compiles `system/keys.rs` directly: every key of each layout, compared with this computer's `ckbcomp` where it is there; Shift, Caps Lock, Control and the third level; numbers for Windows; that each sign has a drawing; and every
number a key, a layout or a level could have, sensible or not.

### `tests/services.rs`

Compiles `system/zone.rs`, the service file reader and `watch.rs`, which decides what the watcher does, directly. The example in spec 63 is read from the spec itself; every line right and wrong, with its
message word for word; 100,000 spoiled files; 20,000 random orders; when a job is due, against a walk that tries every minute over two years in eight
zones. The watcher's rules run against a made-up clock: weeks of jobs, missed, failing, changed, with a clock that jumps; tries, `ready`, `after`, stopping, requests, what is remembered, logs, and 100,000 random orders of
events without ever two copies of one service. What `services add` writes for 20,000 random commands is read back word for word. Every time zone of this computer is compared with what `zdump` says from 1970 to 2060, and its yearly rule with that. Needs `tzdata` and `zdump` (in Debian's `libc-bin`).

### `tests/xserver.rs`

Compiles the X11 server's core directly, without QEMU. Every kind of request, what is refused, limits on memory and work, and 150 programs that send
nonsense. `core_drawing_agrees_with_xvfb` draws the same on Xvfb: pictures, rectangles and copies must be equal, and lines, shapes and arcs may
differ along their edges. `real_programs_draw_their_windows` serves this computer's own programs. Both use a display number that is free, never
the one in use here. `both_ways_say_the_same_of_every_key` reads the keyboard's map as a library does and types every key of every layout with Shift, Caps Lock and the third level; `real_programs_read_the_keyboard` has `xkbcomp`, `setxkbmap` and `xrandr` ask. `AXIOM_PICTURES=FOLDER` keeps the pictures. For the clipboard `Desk` plays AXIOM's, and `Copies` a program that copies, answers late, wrongly or not at all.

### `tests/processor.rs`

Includes `dosrun/cpu.rs` directly and runs 20,000 rounds of random values through each listed
instruction, on the model and on this computer's real processor, comparing results and flags.
Flags the processor manual leaves undefined are masked. Needs an x86-64 host and nothing else.

### `tests/axiom.rs`

Each test builds a disk, boots AXIOM in QEMU with no window, and checks what happened.

| Test | Checks |
|---|---|
| `linux_windows_and_dos_programs_run` | The samples of each kind run and return the right exit codes; the DOS sample also as an `.exe` |
| `everyday_linux_programs_agree_with_this_computer` | bash, perl and BusyBox print exactly what they print on this computer |
| `waiting_works_as_it_does_on_linux` | `waits` (epoll, timers, signals, alarms, sleeping) prints the same on this computer and inside AXIOM |
| `file_calls_do_what_they_say` | `files` (swapping names, clearing pieces of files, listing while deleting, times, links, locks, copying) prints the same on this computer and inside AXIOM |
| `odd_names_survive_a_restart` | Names that aren't text stay apart over a restart, and the shell deletes them; names that are too long, written to the save disk by the test, can be read, renamed and deleted, but not made |
| `old_zip_comes_out_whole` | BusyBox's `unzip` with two names that differ in one byte |
| `programs_with_odd_names_start` | A Linux program, a package, a script and the shell with such a name and such a word after it. Windows and DOS programs are refused, also through a link and from such a folder |
| `the_shell_runs_no_programs_as_scripts` | `axiom FILE` with a program or other data: refused, and nothing in it runs |
| `the_shell_keeps_odd_values` | `rm -r $PLACE/old`, `cd` and `PATH` with values that aren't text. Once such a value counted as empty, and `/old` was deleted |
| `windows_names_that_are_not_text_are_refused` | `names.exe` gives functions half a letter in 60 ways, and some a name that is too long. It also shows what it gets of variables that aren't text, and that no two files are listed under one name |
| `a_file_copied_onto_itself_stays` | `copies.exe` and the shell's own `cp` copy a file onto itself by the same name, other capitals, another way there and links. They are refused and the file stays; another file of the same size is copied |
| `listings_come_out_short_without_memory` | Listings kept open until memory is full. It runs `many_listings` inside AXIOM, the way `attack` is run, in a start of its own: see "small pieces of memory" in `docs/STATUS.md` |
| `git_keeps_a_history` | This computer's `git` commits, goes back, cleans up and checks itself, and prints the same as here |
| `a_full_memory_can_be_emptied` | Files fill the memory; `rm -r` still removes them, and writing works again |
| `local_sockets_work_as_they_do_on_linux` | `locals` (sockets, named pipes, shared memory and its locks, passing open files) prints the same on this computer and inside AXIOM |
| `one_program_is_the_terminal_of_another`, `whose_terminal_it_is` | `terms` (pseudo-terminals: opening, reading, writing, closing, waiting, full queues, what is typed; size, signals, sessions) prints the same on this computer and inside AXIOM. `terms PART` runs one part of it |
| `trouble_is_explained_and_stays_contained` | Files AXIOM can't run get a plain reason; a crashing program doesn't take anything else down |
| `prctl_tells_the_truth`, `a_name_says_nothing_about_memory`, `others_go_on_when_many_end` | `asks` (names, the signal at a parent's end, taking over children) prints the same on this computer and inside AXIOM. `asks PART` runs one part: `flags`, `names`, `signals`, `makers`, `children`; `crowd`, `others` (how long nobody else has a turn while hundreds end) and `list` are for AXIOM alone, and Linux ends a program that does `list` |
| `stopping_works_as_it_does_on_linux`, `who_may_use_a_terminal` | `jobs` (stopping, going on, what the parent hears, what a child used, who may read and change a terminal) prints the same on this computer and inside AXIOM. `jobs PART` runs one part of it |
| `a_stopped_program_can_go_on_from_the_shell`, `control_z_stops_and_fg_goes_on` | `jobs at PROGRAM KEYS` types into AXIOM's shell at a pseudo-terminal and prints its screen: `fg`, `bg`, `jobs`, Control+Z, `exit` with something stopped |
| `a_stopped_program_leaves_the_terminal_in_order` | A program that changed how the terminal takes keys is stopped: the next one gets the terminal as it was, and the first one gets its own way back |
| `a_line_that_fails_leaves_the_shell_in_front` | Lines typed in AXIOM's shell of which nothing, or not everything, can start. The shell goes on, and a file AXIOM can't run is refused with its reason, not read as a script |
| `a_script_ends_where_it_says` | `exit` in a script isn't held back by a stopped program |
| `control_z_stops_a_program_in_a_window` | The same with the keyboard, in Terminal on the desktop |
| `control_z_ends_what_a_windows_program_reads` | In Windows that key ends what is typed. Afterwards it stops programs again, also when Control+C ended the program in the middle of a line |
| `limits_work_as_they_do_on_linux` | `limits` (what a program may have, and what it hears at the end of it) prints the same on this computer and inside AXIOM. `limits PART` runs one part of it, and has to print into a pipe: one part limits the length of files |
| `memory_is_shared_until_written` | `pages` (memory together with a child until one writes, rights that change, what the system writes, threads that wait, a start-up file's pages) prints the same here and inside AXIOM, there also on QEMU's own processor, which keeps a page's old rights until told. Then kilobytes: starting a program from one with 128 MB, 750 starts, ten waiting `bash`, one that has 88% of memory |
| `a_tone_reaches_the_speaker`, `two_beeps_one_after_the_other`, `two_programs_are_heard_at_once` | The right tones, as long and as loud as they should be, in the file that QEMU writes |
| `sound_goes_on_beside_busy_programs`, `sound_goes_on_while_saving` | The card is given more in time beside 20 programs that never rest, during a save of 200 MB, and with a disk that takes 5 MB in a second |
| `programs_use_the_sound_device` | `the_sound_device`, inside AXIOM: every control call, waiting, epoll, how many there may be, bad addresses, memory that goes away meanwhile. With a card, without one, and with one that stops |
| `windows_programs_beep_and_play_files`, `windows_programs_play_piece_by_piece`, `windows_programs_stop_and_go_on` | `sounds.exe` (`system/samples`): what each function answers, how long it takes, and what is in the file. With a card and without |
| `a_window_hears_at_once_that_a_sound_ended` | On the desktop, because in a script nothing waits for windows |
| `a_windows_program_is_heard_beside_busy_ones`, `a_dos_program_is_heard_beside_busy_ones` | Coming too late with the next piece leaves no hole in a file, it only takes longer |
| `sound_comes_back` | A card that stands still at times is used again, and QEMU stopped for a second and a half isn't taken for one |
| `windows_games_are_heard` | Little ahead, filled again when it is done; a slow function of the program; a short sound beside music and right before the end |
| `linux_programs_play_with_alsa`, `linux_programs_play_side_by_side_and_through_sdl` | `aplay`, `speaker-test` and `ffplay` of this computer: the tone, how long it is, and on which side |
| `dos_programs_use_the_speaker`, `dos_programs_can_do_what_they_like_to_the_speaker` | `tones.com` (`system/dos`): a scale, the clock, the lowest tone, a short one right before the end, a million changes, the ports |
| `without_a_card_sound_takes_as_long`, `only_a_way_that_works_is_used`, `beep_says_what_is_wrong` | No card, and a sound server that isn't there |
| `a_program_that_finds_no_room_never_starts`, `the_watcher_stays_small` | With 20 MB left the menu says that there isn't enough memory, the kernel goes on, and the watcher comes back when there is. 256 service files of 64 KB cost it a few MB at most |
| `much_from_many_services_is_written_down_early` | What services print is written down when all of it together is 1 MB, not only after 30 seconds |
| `a_program_without_end_is_closed_with_the_reason`, `services_outlast_a_program_that_takes_all_memory` | The message when memory runs out, and that services and turning off go on while a program takes all of it |
| `timers_ring_as_they_do_on_linux`, `who_sent_a_signal` | `rings` (timers that send a signal; who sent one, to a handler, a signal file and call 128; faults) prints the same on this computer and inside AXIOM. Its part `chip` needs KVM: QEMU's own processor raises neither of the two faults in it as a real one does |
| `the_log_says_who_gave_up` | A program that ends by signal 4 to 8, 11 or 31 is named in the log, and one that somebody ended with 1, 2, 9, 13 or 15 isn't |
| `some_timers_there_are_not` | Clocks AXIOM has no timers for, and the 33rd timer. Also a timer without a signal that is off, where Linux before October 2026 answers wrongly |
| `programs_and_threads_have_a_limit` | The rest of `limits`, only inside AXIOM: threads and programs, what the shell says, and what is kept back for programs that the kernel started |
| `a_program_larger_than_its_limit_doesnt_start` | `limits` with 100 MB more in its header starts without a limit and with 128 MB, and is refused with 64 MB |
| `a_windows_program_hears_that_memory_is_short` | `memory.exe` sets memory aside and asks for it under a limit. What it gets can be written, and for the rest it hears error 8 |
| `a_service_is_held_to_its_limits` | Services with and without `memory` and `files` in their files print what they may have, can't raise it, and one that is too large says which line it is |
| `a_program_that_starts_others_without_end` | On the desktop: the menu answers within a second, another terminal works, closing the window ends all of them, and AXIOM turns off |
| `the_watcher_cannot_be_stopped` | Signals that stop don't reach the watcher over services, its limits can't be changed, and a stopped service doesn't hold up turning off |
| `a_hostile_program_cannot_reach_the_kernel` | Damaged programs are refused, and the `attack` steps are all refused |
| `attack` (ignored) | Not run on this computer. The test above copies the test binary into AXIOM and runs this function there. |
| `what_a_program_misses_is_written_down` | A refused and an unknown system call reach the report. It runs `ask` inside AXIOM, the way `attack` is run |
| `calls_can_be_traced` | `AXIOM_TRACE=calls` writes a program's calls to the log, wrong paths included, and nothing without it. It runs `traced` inside AXIOM, the way `attack` is run |
| `a_kernel_fault_names_its_function` | A kernel crash, asked for with the `fw_cfg` entry `opt/axiom/crash`, is reported with function names |
| `the_kernel_limits_itself` | With the `fw_cfg` entry `opt/axiom/hurt` the kernel does one wrong thing on purpose: writes to its own code, constants and table of functions, damages its heap, gives something back twice. Each stops it with the right message |
| `a_32_bit_linux_program_says_the_same_as_on_linux` | `hello-linux32`, here and inside AXIOM. This and the next five are in `tests/axiom/narrow.rs`, and need a Linux that runs 32-bit programs |
| `a_hostile_32_bit_program_gets_nowhere` | `attack32`: addresses and sizes that aren't its own (as on Linux), numbers that nobody knows, and seven instructions that end it |
| `odd_32_bit_files_are_explained` | Two dozen program files with headers that lie, for another processor, or that need what isn't there |
| `a_program_has_no_table_of_its_own` | A 64-bit program with its own descriptors at 0x1000, where the processor looks for a program's table after it is turned on: neither data nor a gate into the kernel |
| `programs_of_both_widths_take_turns` | A thousand turns between a program of each kind, where one throws away what the other needs in `ds` and `es` |
| `other_processors_have_no_other_door` | The steps of `attack` about 32-bit code (`doors`) and both small programs, on QEMU's `max` and on `qemu64`, an AMD, both emulated: with KVM the processor is of this computer's make, and an Intel's `syscall` in 32-bit code never reaches the kernel |
| `any_processor_will_do` | AXIOM starts on a processor without UMIP, and uses it on QEMU's best one |
| `a_crash_leaves_its_reason` | AXIOM crashes, restarts by itself, and the reason is in `/var/log/last-start.txt`, with addresses that can be named. Also after the desktop, and when it crashes again on the way |
| `a_crash_waits_for_a_key` | With no memory left the crash's screen still says why, and stays until a new key, not one pressed at once or held. The desktop then says what happened, and names no file that isn't there. After a restart from the menu it says nothing |
| `a_crash_doesnt_wait_for_ever` | With nobody there it restarts after 30 seconds. Without a save disk two messages follow, and both can be read |
| `known_answers_inside` | The published examples, in a program inside AXIOM and in the kernel |
| `random_numbers_have_sources` | The log names them; without device and `RDRAND` it takes some seconds until there are enough |
| `a_silent_random_device_does_not_stop_the_start` | A device that never answers costs a second |
| `the_kept_secret_is_replaced` | Mode, another one after each start, none on a full disk or without one, a folder in its place |
| `two_starts_differ` | One picture and one clock, twice |
| `waits_for_numbers` | Who waits, what ends it, what `poll` and `epoll` hear. Takes 16 seconds |
| `large_reads` | 32 MB at most, with turns for others in between |
| `registers_survive` | The kernel leaves the sixteen SSE registers alone, a million times |
| `windows_programs_hear_when_there_are_no_numbers` | Four Windows functions say no when they gave nothing |
| `the_last_start_takes_nobodys_place` | A folder named like the file stays, and a nearly full save disk keeps its room for the person's files |
| `a_reset_is_noticed` | A reset from outside is reported at the next start. The file stays on the save disk, and no question AXIOM asked is in it. `AXIOM_PICTURES=FOLDER` keeps pictures, as in the test above |
| `shift_gives_a_safe_start` | With Shift pressed when the loader asks there is no network, the desktop says why, and files are still saved. The next start is an ordinary one |
| `a_safe_start_leaves_the_screen_alone` | A first screen of 800 by 600 stays that way in a safe start, and only there |
| `escape_shows_the_choices` | Each of the menu's three lines does what it says |
| `three_failed_starts_lead_to_a_safe_start` | After three resets, not after two, the menu opens by itself. A key starts its 30 seconds anew |
| `a_script_is_never_asked` | With a script there is no question and no menu, also after three resets |
| `names_and_traces_are_not_kept` | Neither traced calls nor a program's name outlive a restart. It runs `ask` and `falls` inside AXIOM |
| `a_second_disk_keeps_what_is_written` | AXIOM's disk driver, asked for with the `fw_cfg` entry `opt/axiom/disktest`. The test reads the disk's file itself, then starts AXIOM again on it |
| `files_survive_power_off` | Three starts on one save disk: new, changed, renamed, linked and deleted files, modes, a compact copy, and a file that was made bigger |
| `a_power_cut_at_any_write_leaves_a_whole_save` | QEMU logs every disk write in order. The test cuts the power after each, also with unflushed writes missing |
| `a_cut_off_save_keeps_what_was_there` | QEMU stopped by force while saving |
| `shared_files_survive_power_off` | Files whose bytes programs shared, moved to `/home`, one of them mostly holes |
| `a_damaged_save_disk_is_survived` | Cut short, bytes flipped, random bytes, harmful paths, folders 2,000 deep |
| `a_full_save_disk_is_explained` | Full: said once, `fsync` fails, and it goes on after a file is deleted |
| `large_and_odd_programs_are_recognised` | Programs whose important parts lie far into a large file get the same answer as small ones |
| `a_disk_larger_than_memory_starts` | A computer with 256 MB reads a 300 MB file correctly, then runs programs |
| `memory_comes_back_from_the_disk_cache` | What was kept of files counts as free memory, and is given back when a program needs it |
| `a_start_up_disk_that_fails_is_explained` | A part that can't be read closes only the program that needs it, says why, and loses no memory |
| `a_disk_the_kernel_cannot_read_is_read_at_the_start` | On other kinds of disk, and with a list that doesn't fit, the loader reads everything itself |
| `a_moved_start_up_file_is_never_lost` | A file that is moved but can't be read, or is larger than the free memory, is there after a restart |
| `a_new_copy_of_the_saves_drops_nothing` | Writing the save disk anew never loses what only the old copy had |
| `a_strange_disk_is_left_alone` | A disk that isn't AXIOM's is unchanged |
| `turning_off_waits_when_something_cannot_be_saved` | Turning off with a full save disk: AXIOM stays on to say so, and turns off the second time |
| `services_start_and_come_back` | A script with fourteen services: tries and giving up, `ready`, `after`, a socket asked before its service is there, a child left behind, no terminal, signals at their defaults, logs and their modes, every command, and clients that flood, stay or never read |
| `a_socket_changes_hands` | Two services and one path: the later one gets it once the first has let go, and keeps it. A name somebody deleted is made again |
| `a_pipe_doesnt_stop_the_watcher` | Named pipes in the place of the watcher's own files: it goes on and answers |
| `logs_leave_room_for_files` | Two services that never stop printing, one a person's, on a small save disk: a file written afterwards is saved |
| `a_person_has_services_too` | One service each in both folders, one name in both, a link and a pipe there, and where state and logs lie |
| `all_folders_share_the_256` | 256 services for everybody together, the administrator's first. `add` refuses one more |
| `a_folder_that_cannot_be_read_stops_nobody` | A folder of services that answers with an error: what runs goes on, and the list says why nothing new counts |
| `a_command_becomes_a_job` | What `services add` writes, says and refuses |
| `a_job_runs_after_a_night_off` | Gate 1: put in from Terminal in the evening, off at its time, on in the morning and at noon. It ran once, and its log says when |
| `a_job_runs_while_axiom_is_on` | At half past three it runs, and not before. Without KVM this takes five minutes more |
| `a_job_runs_by_the_clocks_here` | The zone changes from Athens to Kolkata while AXIOM is on: planned anew, run once when clocks there show its time, and its log in UTC |
| `the_clock_shows_local_time`, `linux_programs_see_local_time` | Lisbon at the moment clocks go forward: the taskbar's pixels, `date`, and `/etc/timezone` |
| `a_chosen_zone_stays` | By the file and by a link: the clock follows, it is still there at the next start, and a third start saves nothing |
| `windows_programs_see_local_time`, `windows_and_dos_programs_follow_the_clock` | `times.exe` (`system/samples`) in seven zones, compared with this computer's `date`; and with `hours.com` (`system/dos`) while clocks go forward |
| `a_job_that_takes_axiom_along_runs_once` | The power goes as soon as the job has begun: at the next start it doesn't run again |
| `without_services_nothing_is_written` | The watcher without a service leaves nothing in `/var` |
| `the_watcher_comes_back` | Killed from Terminal, it is there again with one copy of each service, and what a person started goes on. One with `at = "start"` ran once |
| `turning_off_waits_for_services` | A service that ignores signal 15 gets its 10 seconds, a window says so, and what is typed meanwhile does nothing |
| `axiom_works_without_services` | A watcher that ends at once is given up, one that can't be started is tried again, and one that never ends holds AXIOM up for 15 seconds, no longer |
| `one_given_up_is_told` | A window says which of AXIOM's own services stopped, and what is missing without it |
| `a_safe_start_has_only_axioms_own_services` | With Shift held, a service from `/etc/axiom/services` or a person's folder doesn't start, and `services` and `services add` say why |
| `the_last_save_is_not_lost_in_silence` | A service writes more on its way out than the save disk holds: AXIOM stays on, says so, and can be used |
| `dbus_runs_as_a_service` | This computer's `dbus-daemon`, unchanged, answers `dbus-send` through a socket AXIOM holds |
| `the_desktop_can_be_used_with_a_mouse` | Opens `clicker.exe` by double-click, draws in it, makes a file in Terminal, turns AXIOM off from the menu, and finds the file at the next start |
| `what_is_typed_while_a_disk_is_slow_arrives` | QEMU lets the save disk write only 100 KB a second. A line typed while a large file is being saved arrives whole, although the mouse moves all the time |
| `the_line_says_what_is_there`, `the_line_is_dead_without_its_setting` | What AXIOM answers about its screen agrees with the picture; without the setting nothing answers and nothing changes |
| `settled_tells_the_truth` | It says yes only when what was printed or pressed is drawn, also for a program that takes its time; `stuck deaf` is named, and left out when asked |
| `a_lost_click_is_told_apart` | The kernel loses the third press on purpose: the test says that it never arrived. A click that does nothing is said to have been taken |
| `keys_and_clicks_keep_their_order` | `slow_rounds` keeps the desktop from its turn for seconds. Keys, a click, 600 movements, a press that is let go of elsewhere, and keys count in that order, and the press where it was made |
| `an_ordinary_mouse_takes_no_key_away` | The same with a mouse that shares the keyboard's line, not QEMU's own pointer. The pointer stays where it belongs |
| `one_clipboard_for_all_programs` | `clip` and `clip --paste`: 1 MB, one byte more, bytes that aren't text |
| `text_is_copied_out_of_the_terminal`, `notes_copies_cuts_and_pastes`, `a_shaky_hand_saves_what_is_there` | With the mouse and the keys: from Terminal into Notes, saved and compared, and one step back |
| `a_paste_runs_nothing_unseen` | Several lines at AXIOM's prompt, also after Escape, and in programs that don't know of marks, whoever claims that they do |
| `a_german_keyboard_types_what_is_printed_on_it` | In Terminal, a box for a name, Files and Notes, with keys let go of in every order, and `DE` on the bar |
| `a_uk_keyboard_works_in_a_safe_start` | Somebody may have to type a repair. The bar has room for `UK` beside "Safe start" |
| `a_keyboard_that_isnt_valid_changes_nothing` | The one in use stays, the log says so once and not what was written, and a choice is there after a restart |
| `settings_are_chosen_in_a_window` | All three choices with the mouse and with keys, what they do at once and after a restart, and that looking saves nothing |
| `a_choice_destroys_no_file` | A folder, a large file, a link and a link to nowhere in the place of `/etc/axiom/settings`, and a folder in that of `/etc/localtime` |
| `a_zone_of_ones_own_stays_until_another_is_chosen`, `the_list_of_places_may_be_missing` | A zone without a name, a full save disk, and no `zone.tab` |
| `settings_fit_on_a_small_screen` | A safe start on 640 by 480: the whole menu, a second column of icons, and a zone that isn't in the list |
| `a_gtk_program_knows_a_german_keyboard`, `an_older_gtk_program_knows_it_too`, `a_qt_program_knows_a_german_keyboard`, `a_qt_programs_shortcuts_know_it_too` | `zenity`, `yad`, `kdialog` and `kcalc` |
| `a_windows_program_knows_a_german_keyboard` | `pad.exe k` lists every key it hears of: right Alt as Control and Alt, no shortcut set off by an `@`, and nothing that stays down, also when a menu was open meanwhile |
| `dos_programs_know_a_german_keyboard` | `keys.com` (`system/dos`), in a window and in a terminal: letters in code page 437, and no key for a sign that isn't in it |
| `x11_programs_start_with_a_german_keyboard` | `hello-x --key` asks before any key was typed |
| `a_windows_program_gets_another_keyboard_with_a_key_down` | The layout changes while right Alt is down: what it was on the old one comes up |
| `dos_programs_get_bytes_as_they_are` | From a file and from pipes, early and late: bytes from 0x80 up aren't taken for text |
| `a_paste_ends_where_a_letter_has_no_room` | A line that is one byte short of a letter ends the paste, and its Enter isn't sent |
| `dos_programs_get_letters_whole` | `keys.com` in a terminal of the test's own, which sends letters in two parts and bytes that aren't text |
| `windows_programs_get_the_font_they_ask_for`, `windows_programs_show_text_in_the_size_they_ask_for`, `a_windows_program_asks_for_a_font` | `sizes.exe` (`system/samples`; its last letter says what it does): what it hears of AXIOM's lettering against what is drawn, and the box |
| `windows_programs_use_font_files`, `a_font_added_again_and_again_takes_little_memory`, `a_windows_program_asks_for_a_font_from_a_file` | The same with files made by `tests/common/made_font.rs`, in which 1,000 units are 100 dots: every number is worked out by hand. Also things that aren't fonts |
| `windows_programs_share_the_clipboard`, `a_windows_text_box_copies_and_pastes` | `pad.exe` (`system/samples`): formats, promises, positions, a password, a program that is busy when the keys come |
| `x11_programs_share_the_clipboard`, `xclip_copies_and_pastes` | `hello-x`, a Windows program and `xclip`, both ways, without any window event: the server has to wake up by itself |
| `the_launcher_opens` | The ArtCraft launcher (egui, winit, Vulkan drawn by the processor): its list, a search typed on a German keyboard, closing. Skipped without `/usr/bin/artcraft-launcher`, also with `AXIOM_NO_SKIP=1` |
| `a_craft_app_saves_a_picture`, `a_full_disk_saves_no_half_picture` | The launcher opens AniCraft 0.4.0 twice, which loads a picture through AXIOM's box and saves one; the same with a save disk that is full. Skipped, also with `AXIOM_NO_SKIP=1`, without the launcher, without the AppImage (below) and without KVM: the launcher draws about once a second then, and takes no press for a click that lasted longer than 0.8 seconds, on Linux too |
| `libreoffice_saves_a_text_and_a_table`, `a_full_disk_keeps_the_old_document` | LibreOffice from `/usr/lib/libreoffice`: a text, a table and a Word file, read afterwards by this computer's own; the same with a full save disk. Before typing they press a key until it shows (`listens`), because LibreOffice drops what comes too early. Skipped, also with `AXIOM_NO_SKIP=1`, without LibreOffice and without KVM |
| `a_window_fits_the_screen` | `hello-x --fits`: a window that asks for too much, one that says how large it must be, and one that grows at the edge |
| `the_launcher_installs` | By hand: `AXIOM_PICTURES=folder cargo test --test axiom the_launcher_installs -- --ignored --nocapture` clicks on `Install` and `Open` over the real Internet and fetches 37 MB. With `AXIOM_CUT=1` the network goes away in the middle, and nothing may be left that looks installed |
| `a_linux_program_asks_for_a_file`, `a_box_opens_over_the_app_that_asked`, `a_message_has_limits`, `an_app_that_cannot_start_says_why`, `an_app_that_axiom_closes_has_a_reason`, `a_reason_takes_no_keys` | `zenity` as AXIOM answers it, from Terminal and from `hello-x --asks`; `MESSAGE` from anybody; an AppImage that is too large, without a terminal; an app with a window that takes all memory |
| `apps_are_in_the_menu`, `a_link_opens_in_an_app`, `without_an_app_notes_opens_pages`, `what_a_link_opened_stays`, `a_full_disc_has_its_apps` | The menu, `xdg-open` and Files with an app made of `hello-x`, so that they run everywhere: its icon, what it is told, that Control+C and closed windows don't touch it, and the same from a disc and a stick |
| `programs_come_forward` | `hello-x --forward`, twice: both want to lie above all others, and after a key each gets there once |
| `a_box_comes_forward_with_its_program` | The same program while it waits for a file: its box comes along and gets the next key |
| `lies_under_apps_do_no_harm`, `lies_under_apps_open_nothing` | What a program may write under `/apps`: links, pipes, 40 MB, paths that lead out, 3,000 folders. The menu keeps its own lines and `open` starts nothing. Whatever is newly believed there needs a lie in `LIES` |
| `the_launcher_opens_from_the_menu` | The real one. Skipped without `apps/built/`, also with `AXIOM_NO_SKIP=1` |
| `brave_is_fetched_at_the_first_start` | `tests/axiom/get_brave.rs`, like the next five: a server on this computer with keys, lists and a small "Brave" of its own. Installing at the first start, opening from the window and the menu, and an update while the old one is open |
| `what_goes_wrong_with_brave_leaves_nothing` | A list signed by somebody else, changed files, a cut connection, too much sent, `Cancel`, a closed window, and turning off in the middle |
| `not_now_is_remembered` | The window stays away and the menu keeps its line; half-installed versions go, and what `App` starts stays |
| `brave_isnt_offered_where_it_has_no_room` | A small save disk, 1 GB of memory, no save disk, a safe start |
| `too_little_memory_loses_nothing` | 300 MB of files and 256 MB of memory: AXIOM says so, and the save disk isn't touched |
| `the_real_brave` | By hand: see "Brave, as a person gets it" |
| `day_pages`, `day_video`, `day_download`, `day_tabs`, `day_pdf`, `day_clipboard`, `day_long` | `tests/axiom/day.rs`, by hand: a day in Brave, see there |
| `a_full_image_shows_the_launcher` | By hand, see "The launcher, and the full image" |
| `folders_are_shared`, `user_rooms`, `an_empty_root_is_empty`, `process_rooms`, `network_rooms` | `rooms PART`, each against a list taken from the manual pages: `folders` (which prints the same here), `users`, `values`, `root`, `numbers`, `counts`, `nets`. Not to be compared with a Linux whose AppArmor gives new user rooms no rights, such as Ubuntu's |
| `a_room_holds` | `rooms holds`: a program shuts itself in as Chromium's zygote does and tries to get out, with rooms alone and with a filter, and once without either, where the same tries have to work |
| `a_hostile_program_cannot_leave_its_rooms` | `attack_rooms`: the part of `attack` about rooms, in an AXIOM of its own. Rooms that end while everything in them starts programs, each number there is, rights that were given up |
| `as_person_starts_a_program` | `/axiom/as-person`: who the program is then, and what is said when it can't be started |
| `filters_hold` | `filters` (which lists are taken, what each answer does, the signal and its registers, children, `exec`, all threads at once, another program's threads, how programs with several threads end, and bits that nobody knows) prints the same here and inside AXIOM, and so it does about `int 0x80`. `filters PART` runs one part: `arguments`, `lists`, `answers`, `signal`, `older`, `heirs`, `together`, `threads`, `ends`, `odd`; `own` and `end` are for AXIOM alone |
| `seals_hold`, `a_number_is_opened_again`, `a_program_lists_its_threads` | `seals` prints the same here and inside AXIOM: every seal against every way to change memory, names of numbers, the list of threads. `seals PART` runs one part: `seals`, `busy`, `opened`, `threads` |
| `a_programs_own_helper_draws_in_its_window` | `hello-x --family`, the helper it starts, and two strangers, one of which has a name that looks like the family's |
| `the_wheel_scrolls_in_a_qt_program` and two more | `kdialog`, `zenity` and `yad` with a long text |
| `a_programs_first_thread_ends_before_the_others` | `sounds.exe l`: `ExitThread` on the first thread while another works and a sound plays for ever |
| `far_ahead_is_not_over` | Waiting until a time centuries ahead, in five ways, isn't over at once |
| `a_gtk_program_shares_the_clipboard`, `an_older_gtk_program_shares_it_too`, `a_qt_program_shares_the_clipboard` | `zenity`, `yad` and `kcalc`, with the keys a person would press |
| `a_program_asks_for_a_file`, `a_box_for_a_file_means_what_it_shows`, `a_box_for_a_file_takes_nothing_by_surprise`, `a_service_asks_nobody_for_a_file` | `waits pick` asks. What is typed there, the question before a file is replaced, and everything that can end the wait |
| `a_windows_program_opens_and_saves` | The two Windows functions in both kinds of text, a buffer that is too small, a name that isn't text |
| `notes_keeps_what_was_typed` | Closing and turning off ask first. Tabs, `\r\n`, the missing last line end and mode 755 are still there afterwards |
| `notes_asks_before_it_writes_over` | Terminal changes a file that is open in Notes: `Cancel`, `Save mine` and `Don't save` |
| `notes_never_shows_a_file_as_empty` | With the memory full, Notes says it can't open a file instead of showing nothing |
| `free_space_is_what_can_be_kept` | `statfs` counts the save disk where files are kept, and memory elsewhere |
| `packages_are_opened_and_taken_out` | A `.deb` runs, by its own name too, also after a restart; another version, two packages with one file, a half-placed one; an edited file stays when it is taken out |
| `a_harmful_package_does_nothing` | 22 packages that try to get out of their folders, lie, or are damaged. The list of all files is the same before and after |
| `packages_wait_for_each_other` | A second package waits while one is being placed. It runs `holds_on` inside AXIOM, the way `attack` is run |
| `packages_share_and_let_go` | Two packages with the same file: the last one taken out deletes it. The longest path, 495 folders deep, and a record that says while taking out that only a part is there |
| `a_package_that_cannot_be_kept_is_refused` | Too large for the save disk: refused, and what is written later is still saved |
| `a_package_opens_with_the_mouse` | A double click on a `.deb` opens a window with its program. `AXIOM_PICTURES=FOLDER` keeps a picture |
| `an_app_made_with_the_kit` | `stuck kit`: the time, a bell from another thread, cutting and pasting, a question before it ends, and that it isn't asked while nothing happens. `AXIOM_PICTURES=FOLDER` keeps a picture |
| `the_app_that_the_guide_shows` | `to-do` from `docs/EXTENDING.md`: typed, clicked, closed and opened again. `tests/docs.rs` compares it with the guide |
| `a_picture_opens_with_a_double_click` | A BMP in Files, larger, dragged, and with the arrow keys past a pipe to a damaged PNG and a JPEG. `AXIOM_PICTURES=FOLDER` keeps pictures |
| `a_picture_that_memory_is_too_small_for` | 50 million dots with 256 MB: the viewer says so and goes on to the next |
| `a_picture_is_told_from_a_text` | A text and a DOS program that begin with "BM" are what they are |
| `a_program_is_asked_to_close` | `stuck` reads the wish to close and stays, and no question comes; or never reads it, and then `Close it anyway` ends it |

Helpers, in `tests/common/mod.rs` so that every test file can use them:

- `ready()` returns false, prints `SKIPPED`, and lets the test pass when QEMU or OVMF is
  missing. **A run that skipped is not a pass.** Look for `SKIPPED` with
  `cargo test -- --nocapture`, or set `AXIOM_NO_SKIP=1`, which turns every such skip into a
  failure, a missing bash, perl or BusyBox included.
- `inside(name, script, extra)` builds a disk with the extra files, hands the script to the
  kernel through QEMU's `fw_cfg` as `opt/axiom/script`, waits for power-off, and returns the
  serial output from `Starting AXIOM` on.
- `inside_with` is the same with a save disk. `save_disk(name, kb)` in `tests/axiom.rs` makes one.
- `has(text, wanted)` asserts each string is present and prints everything AXIOM said when one
  is missing.
- `attempt` is `inside` for scripts that may never end: it returns what there was, and false.
- `limit()` is how long one start may take: 50 seconds with KVM, 400 without. `finish` stops
  QEMU after that and prints what AXIOM had said.
- `Remote` talks to QEMU's control socket (QMP): `click(x, y, times)` and `colour(x, y)`,
  which takes a screen dump and reads one pixel.

**Measuring what a change costs.** Time differs from run to run by more than most changes. With `-accel tcg -icount shift=0,sleep=off` QEMU counts instructions, and the
time a program inside AXIOM reads is that count: two runs agree to 0.1%. Waiting takes whole ticks there, so measure calls that don't wait.

On the reference machine the whole suite takes about a minute and a half with KVM (95 seconds on 2026-12-28).

### Adding a test

- **A program should run and print something**: add lines to an `inside` script and strings to
  `has`. Put extra files on the disk through the `extra` argument as
  `("/programs/name", &path)`.
- **A program from elsewhere should keep working**: add a `.expect` file, see "Outside
  programs" below. No test code.
- **The kernel should refuse something**: add a step to `attack`. It runs as a Linux program
  inside AXIOM and uses raw system calls through the `call!` macro. Then check, by undoing your
  kernel change, that the step fails without it.
- **Something on the desktop**: follow `the_desktop_can_be_used_with_a_mouse`, and build the disk from `SYSTEM` alone so that items are where
  the clicks expect. Coordinates assume 1280 by 800. Don't sleep; `tests/docs.rs` counts the sleeps, and their number may only fall. `click`, `keys` and `menu` come back when AXIOM is through with them. What a program makes of it can take longer:
  `until_waits` after a command in Terminal, `until_window("Title")` after starting something with a window, `shows` and `goes` for words on the screen. For what only time brings (a clock, a question after five seconds) there is `pass(ms, why)`.
  A window that never finishes with its events goes into `but`, or everything that waits for `settled` fails and names it. `blind` sends without asking: for what has to come in while AXIOM is busy.
  Whoever turns AXIOM off by typing sets `ends` before it: otherwise it is a failure when AXIOM is gone. The menu's lines do that themselves.
- **A new 8086 instruction**: add a `same!("asm text", [bytes], mask)` line in
  `tests/processor.rs`.

### Outside programs

`tests/outside.rs` runs programs that weren't written for AXIOM, one test per kind: `linux`,
`windows`, `dos`, `cxx`, `wasm`, `packages`. A program takes part when it has a `.expect` file.

```
tests/outside/<kind>/<name>.expect       committed; names a program on this computer with from:
programs/outside/<kind>/<name>           a program, ignored by git and left off other disks
programs/outside/<kind>/<name>.expect    how to run it
programs/outside/<kind>/<name>.files/    optional: what has to lie beside it, such as DLLs
```

One program there has no `.expect` file, because it needs clicks. `a_craft_app_saves_a_picture` and `a_full_disk_saves_no_half_picture` want AniCraft 0.4.0 as it came, and check its SHA-256; another version is skipped:

```
cd programs/outside/linux && curl -LO https://github.com/storytold/anicraft/releases/download/v0.4.0/anicraft-0.4.0-linux-x86_64.AppImage
```

| Line | Meaning | Without it |
|---|---|---|
| `#` | a comment; say first where the program came from and its licence | |
| `from:` | a program on this computer, by full path | the file beside the `.expect` |
| `args:` | arguments, split at spaces; double quotes keep words together | none |
| `stdin:` | one line fed to it | nothing to read |
| `exit:` | the exit code | 0 |
| `contains:` | text it has to print; may repeat | |
| `lacks:` | text it must not print; may repeat | |
| `same-as-here:` | `yes`: its output must equal what it prints on this computer | `no` |
| `needs:` | a spec's number; skipped until that spec's status line says `Built` | |

Any other line is an error, so a typing mistake can't go unnoticed. With `-- --nocapture` each
program gets one line: `ran:`, `FAILED:` with the reason, or `SKIPPED:` with the reason. All
programs of a kind share one start of AXIOM, in name order. One that never ends is named, and
those after it are reported as not reached. `AXIOM_NO_SKIP` doesn't affect these skips. Never
commit someone else's program.

### What programs asked for and didn't get

Every test that runs a script adds to `target/axiom-missing.txt`: system calls AXIOM doesn't
know, system calls it knows and refuses, system calls it says yes to without doing them, and Windows functions it lacks, each with the programs
that asked. It is a list of things to build. It never fails a test, and many programs manage
without: nearly every Linux program asks for 334 (`rseq`), for example.

- The kernel prints refused calls (`<program> was refused system call <n>`) and untrue answers
  (`<program> was told yes to system call <n>, which does nothing`) when a script ends, each once and at
  most 256 of each.
- Each test's part is kept in `target/axiom-missing/<test>` until that test runs again. Delete
  the folder to start afresh.
- A translator that prints `[<what>, not there]` on a line of its own gets into the report
  without further work.

### One test many times

`./again.sh NAME [TIMES] [AT ONCE] [busy]` builds the tests, runs that one as often as you say and counts: `./again.sh a_shaky_hand 200 16 busy`. `NAME` can be a part, if it fits only one test; `crypto:nonsense_does_no_harm` says in which file, when two have one of that name. `busy` keeps every processor of
this computer at work beside it and makes `limit()` in the tests four times as long; times that a test sets itself stay as they are. All of it runs behind your other programs. For each run that failed there is a folder with what it said, and with a picture of the screen when AXIOM wasn't turned off
(it ends in `stuck.ppm`). Ends with 1 when one failed, and with 2 when it couldn't be run. Don't change files or build while it runs: it uses the disk that was built.

Use it before you call a failure luck. A lost click and a slow computer look the same to a test: it waits until its time is over.

### When a test fails

- A test of the desktop says what AXIOM itself knows, under `What AXIOM says itself:`: the last click and what was on the screen before and after it, how much came in (`took`), the windows, and what it isn't through with. `the click never reached AXIOM` means the way to AXIOM; a click that was taken and changed nothing means AXIOM, or the
  place that was clicked at.
- `missing: <text>` followed by AXIOM's output: read the output. The kernel's own lines start
  with `[axiom]`.
- `AXIOM didn't finish`: it hung or did not power off. Rerun that one test with
  `cargo test --test axiom <name> -- --nocapture`.
- A Linux program does something else than on Linux: put `export AXIOM_TRACE=calls` before it in the script. Each
  call is a line, `[trace] cat(5) 257(0xffffffffffffff9c, "/etc/passwd", 0x0, 0x0) = 3`, with an error as a
  negative number. A script gets at most 20,000 of them, and `= ?` means that the call never came back. The names of
  the numbers are in `tests/common/calls.txt`.
- `AXIOM didn't start`: the loader or early kernel failed; the serial text is printed.
- With a window AXIOM restarts after a crash. What it said before is in `/var/log/last-start.txt` inside AXIOM, and in
  `target/axiom-last.log` here.
- `KERNEL PANIC` in the output: in script mode the kernel powers off straight after logging
  it, so the message is the last thing printed. Below it the kernel logs `called from:` and
  the addresses on its stack. The tests and `--script` turn those into names, innermost first:

  ```
  The kernel stopped at 0xffffffff8003725e kernel::crash_on_purpose + 0xe
    called from 0xffffffff800468aa kernel::arch::trap + 0x2e9
    called from 0xffffffff800374ac kernel::start + 0x18b
  ```

  For an address from anywhere else, such as the panic screen, use `cargo run -- --where`
  with the same build that crashed. A function the compiler folded into its caller shows
  under the caller's name.

## Tests on GitHub

`.github/workflows/test.yml` runs `cargo test` on every push to `dev` and `testing` and on every
pull request, with `AXIOM_NO_SKIP=1`. The list of missing calls is kept with the run as
`axiom-missing`. It has read access only and publishes nothing. The repository is public, so
anyone can read the logs. A second job, `libraries`, compares `system/crypto/vendor` with what the makers published and runs `cargo deny`: only the libraries on spec 49's list, none with a known flaw. It is by itself so that a flaw that
becomes known doesn't hide what the tests say.
