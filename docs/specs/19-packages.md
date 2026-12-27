# 19. Installer packages and AppImages

**Status:** Stages 1, 2 and 5 built 2026-12-27 (`b77af90`, `3445154`, `c79d9f4`, `ae31a0f`, `5733121`). Stages 3 and 4 aren't.
**Needs first:** nothing. Without spec 05 an unpacked program lasts until power-off.

## Where what was built differs

- `inflate_raw` isn't there: only stage 4 needs it, and what SquashFS really holds has to be looked at first.
- Before a program is started, the kernel is asked whether it can (`EXPLAIN`). Without that, `exec` in the C library hands what the kernel refuses to
  `/bin/sh`, which reads a program as a script. A real package showed it: no made-up one had a missing loader.
- Unpacked on this computer, 39 of its 44 real packages are the same as `dpkg-deb` makes them, up to 432 MB; the other 5 are for 32-bit processors and refused.
- Ten million spoiled inputs for each of the three decoders did no harm.

## Why

Before this was built, `exec::identify` refused four kinds of file that are a program in a wrapper:

| Kind | Line in `exec.rs` | Message today |
|---|---|---|
| AppImage | 27 | "AppImages unpack themselves with a feature of the Linux kernel that AXIOM doesn't have yet." |
| `.rpm` | 55 | "AXIOM can't open installer packages yet. The program inside may still work on its own." |
| `.deb` | 64 | the same |
| `.msi` | 54 | "AXIOM can't open installer packages yet. If the program has a portable .exe version, try that." |

Most Linux programs a person can download come as one of the first three. "The program
inside may still work" is something AXIOM can find out for itself.

## In scope

- A translator, `/axiom/unpack`, for `.deb`, `.rpm` and AppImage files.
- AXIOM's own readers for the containers and compression those files use.
- Putting a package's files in place, listing what it brought, and taking it out again.
- Running an AppImage directly.

## Out of scope

- `.msi`. It is a database in a compound file with compressed cabinets and an install
  script. It stays refused; the message is right as it is.
- Finding and fetching the other packages a package depends on. `unpack` names them. Finding,
  checking and updating apps is spec 56.
- Running a package's install scripts. They assume a full Linux system and run as its
  administrator.
- Snap and Flatpak. Both need services AXIOM lacks.
- Windows installers that are `.exe` files. Those are Windows programs; `winrun` runs or
  fails them like any other.

## Design

**AXIOM reads the formats itself.** BusyBox, when this computer has it, offers `dpkg-deb`,
`rpm2cpio`, `tar` and `unxz`, but it is optional (`build.rs` copies it only when found) and
AXIOM should open a package without it.

**A package's files go where the package says** (`/usr/bin/...`, `/usr/share/...`), merged
into AXIOM's tree, and never on top of a file that is already there. Programs look for their
own data by absolute path, so unpacking into a private folder leaves most of them unable to
find anything.

**What can't be kept isn't placed.** The save disk (05) holds about 128 MB, and once it is full nothing new is saved, the person's
own files included. So a package has to fit on it with room left over, or nothing of it is placed.

**The file is the program.** A person opens the same `.deb` again to start what is in it. The second time nothing is placed; it starts. When a package
brings several programs, the one that its `.desktop` files name is the one the person wants.

Turned down: a private folder per package with path tricks at run time. It needs a way to
give each program its own view of the file tree, which the kernel does not have.

**An AppImage is not installed.** It is unpacked to a temporary folder and its starter is
run from there, which is what the format is for.

**Everything in the file is hostile until checked.** Packages are downloaded.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/unpack/main.rs` | **new**. Command line, the three package kinds, placing files, the record |
| `system/userland/src/bin/unpack/boxes.rs` | **new**. Readers for `ar`, `tar`, `cpio`, the `.rpm` header, the AppImage file system |
| `system/userland/src/bin/unpack/squeeze.rs` | **new**. Decompressors. No imports from the rest, so a host test can include it |
| `system/kernel/src/exec.rs` | `Family::Package`; `identify` returns it for each kind once its stage is built, with labels `Linux package (.deb)`, `Linux package (.rpm)`, `AppImage`; `exec` routes it to `/axiom/unpack` |
| `system/kernel/src/desktop.rs` | `badge` gets an arm |
| `system/kernel/src/sys.rs`, `system/kernel/src/save/mod.rs` | `statfs` and `fstatfs` (137, 138) tell what can still be kept |
| `system/kernel/src/task.rs` | `PATH` gets `/usr/local/bin:/usr/games` at its end, so that no package can stand in front of `/bin` |
| `build.rs` | `put` for `axiom/unpack`; link `/bin/unpack` |
| `tests/squeeze.rs` | **new**. Includes `squeeze.rs` and `boxes.rs` by `#[path]` |

Only `main.rs` makes system calls. In `exec`, `Family::Package` goes with Windows and DOS; the arm for everything else hands files to `/bin/sh`.

## Contracts

### Command line

| Command | Does |
|---|---|
| `unpack FILE` | What running the file does: see "Running a package" |
| `unpack --list FILE` | Prints the paths inside; changes nothing |
| `unpack --to FOLDER FILE` | Unpacks under `FOLDER` instead of `/`; no record kept, nothing started |
| `unpack --installed` | Lists package names that have a record |
| `unpack --remove NAME` | See "Taking a package out" |

### Formats

**`.deb`**: an `ar` archive. It starts `!<arch>\n`. Each member has a 60-byte header: name
16 bytes, three fields not needed here, mode 8, size 10 (decimal text), then `` `\n ``. Data
follows, padded to an even length. Members: `debian-binary` (must start `2.`),
`control.tar.*`, `data.tar.*`, with endings `.gz`, `.xz`, `.zst` or none, which can differ between the two. A name may end in `/`. Others, such as
`_gpgorigin`, are skipped.

**`tar`**: 512-byte blocks. Name at 0 (100 bytes), mode at 100, size at 124 (12 bytes: octal text, or a big-endian number
when the first byte is `80`), time at 136, checksum at 148 (the sum of the block's bytes with these 8 as spaces), kind at 156, link target at 157
(100 bytes). Kinds: `0`, `7` or a zero byte: file, but a folder when the name of a `0` or zero byte ends in `/`; `5`: folder; `2`: link; `1`: hard link; `L` and `K`: the next entry's long name and long link target, up to the first zero byte; `x`:
extended header with `path=`, `linkpath=` and `size=`; `g`: skipped. The magic at 257 is `ustar\0` or, from GNU tar and so in nearly every real package,
`ustar  \0`. Only the first has a name prefix at 345 (155 bytes). Two zero blocks or the end of the data end it.

**`.rpm`**: a 96-byte lead starting `ED AB EE DB`; then two header structures, each starting
`8E AD E8 01`, then 4 unused bytes, an entry count and a data size (big-endian `u32`s), then
`count` 16-byte entries and `size` bytes of data; the first is padded to a multiple of 8.
In the second, tag 1000 is the name, 1001 the version, 1125 the payload compression
(`gzip`, `xz`, `zstd`), 1049 the names of required packages. The payload follows: a
compressed `cpio` archive.

**`cpio`** ("new ASCII" form): each entry starts `070701`, then thirteen 8-character
hexadecimal fields (the 2nd is the mode, the 7th the file size, the 12th the name length),
then the name padded so the header plus name is a multiple of 4, then data padded to 4. The
name `TRAILER!!!` ends it. Of several names for one file (same number, 1st field), only the last carries the data.

**AppImage** (type 2): an ELF program with a SquashFS file system stuck on the end. The file
system starts where the ELF file ends: section header offset plus section header count times
entry size, from the ELF header. SquashFS version 4: a 96-byte superblock starting `hsqs`,
with the compression kind (1 gzip, 4 xz, 6 zstd), block size, and the positions of the inode
table, directory table, fragment table and id table. Tables are made of metadata blocks: a
2-byte length whose top bit means "stored as is", then up to 8192 bytes. Read folders,
plain files (including those ending in a shared "fragment" block) and links. Refuse device
files and anything else.

### Decompression

```rust
pub fn gunzip(input: &[u8], limit: usize) -> Result<Vec<u8>, &'static str>;
pub fn unxz(input: &[u8], limit: usize) -> Result<Vec<u8>, &'static str>;
pub fn unzstd(input: &[u8], limit: usize) -> Result<Vec<u8>, &'static str>;
pub fn inflate_raw(input: &[u8], limit: usize) -> Result<Vec<u8>, &'static str>;   // SquashFS blocks
```

For stage 4: SquashFS blocks of kind "gzip" probably have a zlib header and an Adler-32 at the end (RFC 1950). Look before writing `inflate_raw`.

- Each stops with an error as soon as the output would pass `limit`.
- Each checks the checksum the format carries (CRC-32 for gzip; CRC-32, CRC-64 or none for
  xz, refusing SHA-256 with a plain message; the optional checksum for zstd).
- xz: the LZMA2 filter, and the x86 branch filter that some packages add in front of it.
- All read several members, frames, streams or blocks after each other, as the formats allow.
- No memory is taken because a file states a size, a window or a dictionary. What has been written so far is the window; for xz before the x86 filter is
  undone, so that comes last.
- None may panic or loop for ever on any input. Bound every loop by the input or output
  length.

### Placing files

The whole package is checked before anything is placed. For each entry, in order:

1. Clean the path: drop leading `./` and `/`, empty parts and `.`. A folder of which nothing is left is the destination itself: skip it. Refuse the package if a part is `..`, or if a name or a link's target isn't UTF-8 or
   has control characters in it. A line break would forge a line in the record. A symbolic link's target may hold `..`: real packages need that.
   Refuse paths and targets over 1,000 bytes, also when a path only gets that long through a link that is there, and packages of more than 200,000 files and folders, or with over 32 MB of paths. Folders that are only on the way
   count: 121 KB can name 1.4 million of them.
2. Refuse the package if a folder on the way is a link that this package brings (it may hold a link `a -> /etc` and then a file `a/passwd`), and
   if the real place is in `/axiom`, `/proc`, `/dev` or `/var/lib/axiom`, where the records are.
3. A hard link is another name for a file that this package has already brought. Anything else is refused. So are devices and whatever else isn't a file, folder or link.
   A hard link to a file that was left alone gets the package's contents, never a second name for the system's file.
4. If something is already there, a link that leads nowhere included: a folder over a folder is fine; anything else is left alone and counted, and so is what
   would go into it. What another package's record lists and is the same as here goes into this record too: it belongs to both. Two things of one package with the same name, except folders: the package is damaged.

Then it has to fit. **Room** is what `statfs` says is free at the destination, less 16 MB for the person's own files, or less a quarter when that is smaller. Each
entry counts its data in whole 512 bytes, and 1,024 more; a hard link counts whole, because the save disk keeps each name as a file. The record counts too. While unpacking, the archive and the files are both in memory, so half of the free memory is the
other limit. `Installed-Size` in `control` is only believed when it says that a package is too large. Then:

5. Write the record, marked unfinished. It gets its real name when it is whole. One that couldn't be read back is refused: it could never be taken out.
6. Create folders, files and links. A file is made as `.part` beside the records (for `--to`, under a name in `FOLDER` that is free), with its contents, mode and time, and then renamed to where it belongs, only when
   nothing has that name (`renameat2` with 1). AXIOM can be turned off at any time, and half a file under its real name would stay for good. Modes keep `& 0o777`,
   and only what was made here gets one. Files get the package's times: Python compares them. A folder that exists by now is fine: the record made `/var/lib`.
7. Mark the record finished. If anything failed, take out what was placed.

From before the record is looked for until this is done, `/axiom/unpack` is locked with `flock`, and while taking out too. A second one waits, then finds the
first one's record: opening a package with two double-clicks starts its program twice and places it once.

**The record** is `/var/lib/axiom/packages/<name>.files`. The name comes from the package: letters, digits and `+ - . _`, at most 100, not starting with a dot;
anything else is refused, in `--remove` too. The version has the same signs and `: ~`. Lines, with a tab between the fields:

```
axiom package 1		finished | unfinished
name	<name>	<version>
d	<path>
f	<path>	<size>	<CRC-32, 8 hexadecimal digits>
l	<path>	<target>
```

It lists what is placed, never what was left alone, under real paths. A record that can't be read changes nothing: `The list of what <name> brought is damaged, so
nothing was changed.`

**`statfs`** on a path that is saved gives the smaller of free memory and what a compact copy on the save disk could still take. The kind of file system is
`tmpfs` (`01021994`) where nothing is kept: in the folders that aren't saved, and everywhere without a working save disk.

### Running a package

`unpack FILE` for a `.deb` or `.rpm`:

1. A record with the same version and `finished`: go to 5. `unfinished`, of whatever version: take out what it lists, then go on. With another version:
   `<name> <old> is already here. To take it out first: unpack --remove <name>`, exit code 1.
2. Place the files.
3. Print: `<name> <version>: <n> files added.`, when any were left alone `<k> were already here and were left alone.`, and
   `To take it out again: unpack --remove <name>`. Without a save disk also `It will be gone when AXIOM is turned off.`
4. When the package names others it needs: `It may also need: <list>.` (from the `Depends:` line of the `control` file, or tag 1049), names only, each once,
   `a | b` as `a or b`.
5. Find its programs among what the record lists: executable files, and links to them, in `/bin`, `/usr/bin`, `/usr/local/bin` and `/usr/games`, and the first word of
   `Exec=` under `[Desktop Entry]` in `/usr/share/applications/*.desktop`, when that is a file the package brought. A bare name there is looked for in those four folders,
   in that order. Only `.desktop` files that the package brought are read, and 64 KB of them: a link could lead to `/dev/zero`. Two names for one file count once.
6. One program, or one that all its `.desktop` files name: run it with the remaining arguments. Several: print
   `It brought these programs: <names>. Run one by typing its name.` Whole paths for those that `PATH` doesn't reach. None:
   `It brought no programs, only files other programs use.` If files are gone since: `Some of its files are gone. To start afresh: unpack --remove <name>, then open
   the package again.`

`identify` looks at a program's loader, not at its libraries. One that isn't there is named by the loader itself, in its own words
(`error while loading shared libraries: <name>`).

### Taking a package out

`--remove` marks the record unfinished, as a power cut from here on leaves only a part. It deletes each file whose size and CRC-32 are still the record's and each link whose target is, then the folders it made that are empty, deepest first, then the
record. What was changed stays, and so does what another package's record lists: the last of them takes it along. What is gone already is no error. A path that now leads through a link counts as changed. It prints
`<name>: <n> files removed.` and, when any stayed, `<k> were changed since and were left.` or `<k> are still needed by another package and were left.` Without a record: `There's no package called <name> here.`

`unpack FILE` for an AppImage: unpack to `/tmp/appimage-<name>-<size>/` unless that folder
is already there, set `APPIMAGE` (the file's path) and `APPDIR` (the folder), and run
`AppRun` from it with the remaining arguments.

### What a person sees when it goes wrong

- `<file> is damaged: <what>.` for any format or checksum error.
- `<file> isn't safe to unpack: it tries to write outside its own folders.` Or: `it has a name that can't be shown.`, `it doesn't have a proper name.`,
  `it holds something that isn't a file, a folder or a link.`, `it has a name that is too long.`,
  `it holds more files and folders than AXIOM can keep track of.`
- `<file> needs <n> MB, and the save disk has room for <m> MB. Nothing was added.` Or `and AXIOM has memory for <m> MB.` `more than <m> MB` when the
  package didn't say how large it is.
- `<file> is packed in a way AXIOM can't open yet (<kind>).` for an unknown compression.

## Stages

Built in the order 1, 5, 2, 3, 4: a package's files go among the system's own, so taking them out again comes early.

1. **`.deb` with gzip.** `ar`, `tar`, `gunzip`, placing, the record, running.
2. **xz and zstd.** Real `.deb` files open.
3. **`.rpm`.**
4. **AppImage.**
5. **`--remove` and `--installed`.**

## Done when

- A `.deb` built by the test, holding `hello-linux` as `usr/bin/hello-package`, runs when the
  `.deb` is typed as a command, and `hello-package` runs afterwards by name.
- A real `.deb` from this computer's package cache unpacks, and its program starts or says
  which library it lacks. Record which in `docs/STATUS.md`.
- A real AppImage starts or says what it lacks.
- Every hostile file in the tests gets a message; none writes outside its destination.

## Tests

- `linux_windows_and_dos_programs_run`: the test builds a `.deb` on this computer with a
  helper in the test file: an `ar` wrapper round a `tar` round the sample, with gzip using
  "stored" blocks (no compressor needed) and a correct CRC-32.
- `trouble_is_explained_and_stays_contained`, built by the same helper:
  - a member named `../../axiom/kernel.elf`;
  - a link `x -> /etc` followed by a file `x/passwd`;
  - a `tar` size field larger than the archive;
  - a gzip stream that expands to 1 GB of zeros;
  - a truncated file;
  - a hard link to `/etc/passwd`; a package called `../../x`; a line break in a name; a file in `/var/lib/axiom/packages`; an ARM package.
  Assert the right message for each and that `/axiom/kernel.elf` and `/etc/passwd` are
  unchanged (`md5sum` before and after).
- `tests/squeeze.rs`: when `gzip`, `xz` and `zstd` exist on this computer, compress random
  and repetitive data at several sizes and check each decoder gives it back; print
  `SKIPPED: <tool>` for a missing one. Then random and bit-flipped inputs with a
  fixed seed: no panic, no output past the limit. A few hundred thousand each time, ten million per decoder in a test that is run by hand.
- `unpack` is a Linux program: on this computer `--list` and `--to` have to agree with `dpkg-deb` on real packages.
- A package that doesn't fit on the save disk is refused, and what is written after that is still saved.
- Outside packages under `programs/outside/packages/` with `.expect` files, as in spec 21. No `needs: 19` in them: that waits for the whole spec.
- `unpack` is an ordinary program, but `statfs` now reads the path it is given: a step in `attack`.

## Open questions

- **Merging into `/` changes the system for every program.** Default: accept it, never
  replace an existing file, and keep the record so it can be undone. Revisit if the kernel
  gains per-program views of the file tree.
- **Which program to run when a package brings several.** Default: the one its `.desktop` files name; else none, and list them.
- **A package for another processor.** Default: read the `Architecture:` line (or tag 1022)
  and refuse anything but `amd64`, `x86_64`, `all`, `noarch` with
  `<file> was made for a different kind of processor (<name>).`

- **The same version with other contents,** as whoever makes a package has it. The old program starts. Default: accept it; `--remove` first.
- **A later AXIOM brings a file that a package placed before.** Taking the package out then hides AXIOM's own file too, because the save disk keeps "this is gone".
  Default: accept it until apps are updated by AXIOM (56).

## Documents to write from

- `deb(5)` and `ar(5)` manual pages; the POSIX description of the `ustar` and `pax` formats.
- "RPM Package Format" (the rpm.org file format reference); the `cpio(5)` manual page.
- The AppImage specification (type 2); the SquashFS binary format description.
- RFC 1950, 1951, 1952 (deflate, zlib, gzip); the ".xz file format" and LZMA2 descriptions;
  RFC 8878 (Zstandard).
