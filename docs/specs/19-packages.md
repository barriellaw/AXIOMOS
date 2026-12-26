# 19. Installer packages and AppImages

**Status:** Not built.
**Needs first:** nothing. Without spec 05 an unpacked program lasts until power-off.

## Why

`exec::identify` refuses four kinds of file that are a program in a wrapper:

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
| `system/kernel/src/exec.rs` | `Family::Package`; `identify` returns it for the three kinds with labels `Linux package (.deb)`, `Linux package (.rpm)`, `AppImage`; `exec` routes it to `/axiom/unpack` |
| `system/kernel/src/desktop.rs` | `badge` gets an arm |
| `build.rs` | `put` for `axiom/unpack`; link `/bin/unpack` |
| `tests/squeeze.rs` | **new**. Includes `squeeze.rs` by `#[path]` |

## Contracts

### Command line

| Command | Does |
|---|---|
| `unpack FILE` | What running the file does: see "Running a package" |
| `unpack --list FILE` | Prints the paths inside; changes nothing |
| `unpack --to FOLDER FILE` | Unpacks under `FOLDER` instead of `/`; no record kept |
| `unpack --installed` | Lists package names that have a record |
| `unpack --remove NAME` | Deletes the files the record lists that are unchanged since, then empty folders it made, then the record |

### Formats

**`.deb`**: an `ar` archive. It starts `!<arch>\n`. Each member has a 60-byte header: name
16 bytes, three fields not needed here, mode 8, size 10 (decimal text), then `` `\n ``. Data
follows, padded to an even length. Members: `debian-binary` (must start `2.`),
`control.tar.*`, `data.tar.*`, with endings `.gz`, `.xz`, `.zst` or none.

**`tar`**: 512-byte blocks. Name at 0 (100 bytes), mode at 100, size at 124 (octal text, 12
bytes), kind at 156 (`0` or zero byte: file, `5`: folder, `2`: link, `1`: hard link, `L`:
the next entry's long name, `x`: extended header with `path=` and `linkpath=` records),
link target at 157 (100 bytes), name prefix at 345 (155 bytes). Two zero blocks end it.

**`.rpm`**: a 96-byte lead starting `ED AB EE DB`; then two header structures, each starting
`8E AD E8 01`, then 4 unused bytes, an entry count and a data size (big-endian `u32`s), then
`count` 16-byte entries and `size` bytes of data; the first is padded to a multiple of 8.
In the second, tag 1000 is the name, 1001 the version, 1125 the payload compression
(`gzip`, `xz`, `zstd`), 1049 the names of required packages. The payload follows: a
compressed `cpio` archive.

**`cpio`** ("new ASCII" form): each entry starts `070701`, then thirteen 8-character
hexadecimal fields (the 2nd is the mode, the 7th the file size, the 12th the name length),
then the name padded so the header plus name is a multiple of 4, then data padded to 4. The
name `TRAILER!!!` ends it.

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

- Each stops with an error as soon as the output would pass `limit`.
- Each checks the checksum the format carries (CRC-32 for gzip; CRC-32, CRC-64 or none for
  xz, refusing SHA-256 with a plain message; the optional checksum for zstd).
- xz: the LZMA2 filter, and the x86 branch filter that some packages add in front of it.
- None may panic or loop for ever on any input. Bound every loop by the input or output
  length.

### Placing files

For each entry, in order:

1. Clean the path: drop a leading `./` or `/`; refuse the whole package if any part is `..`.
2. The target is the destination folder plus the path. Before writing, check that no folder
   on the way is a link that this package created (a package may hold a link `a -> /etc`
   and then a file `a/passwd`); refuse the package if so.
3. If something is already at the target: a folder over a folder is fine; anything else is
   skipped and counted.
4. Create it. Modes keep their permission bits and lose the set-user and set-group bits
   (`& 0o777`).
5. Stop, and remove what was placed so far, when the total placed would pass a third of free
   memory (read `/proc/meminfo`); files are memory in AXIOM.

A record goes to `/var/lib/axiom/packages/<name>.files`: one line per created path with its
size, so `--remove` can tell an unchanged file from one the person edited since.

### Running a package

`unpack FILE` for a `.deb` or `.rpm`:

1. Place the files.
2. Print: `<name> <version>: <n> files added.` and, when any were skipped,
   `<k> were already here and were left alone.`
3. When the package names others it needs: `It may also need: <list>.` (from the `Depends:`
   line of the `control` file, or tag 1049), with names only, no versions.
4. Find its programs: executable files it placed in `/usr/bin`, `/bin`, `/usr/games`,
   `/usr/local/bin`, and the `Exec=` line of any `.desktop` file under
   `/usr/share/applications`.
5. One program: run it with the remaining arguments. Several: print
   `It brought these programs: <names>. Run one by typing its name.` None:
   `It brought no programs, only files other programs use.`

A program that then lacks a shared library gets the existing message from `identify`.

`unpack FILE` for an AppImage: unpack to `/tmp/appimage-<name>-<size>/` unless that folder
is already there, set `APPIMAGE` (the file's path) and `APPDIR` (the folder), and run
`AppRun` from it with the remaining arguments.

### What a person sees when it goes wrong

- `<file> is damaged: <what>.` for any format or checksum error.
- `<file> isn't safe to unpack: it tries to write outside its own folders.`
- `<file> needs <n> MB and AXIOM has <m> MB free.`
- `<file> is packed in a way AXIOM can't open yet (<kind>).` for an unknown compression.

## Stages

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
  - a gzip stream that expands to 10 GB of zeros;
  - a truncated file.
  Assert the right message for each and that `/axiom/kernel.elf` and `/etc/passwd` are
  unchanged (`md5sum` before and after).
- `tests/squeeze.rs`: when `gzip`, `xz` and `zstd` exist on this computer, compress random
  and repetitive data at several sizes and check each decoder gives it back; print
  `SKIPPED: <tool>` for a missing one. Then ten million random and bit-flipped inputs per
  decoder with a fixed seed: no panic, no output past the limit.
- Outside packages under `programs/outside/packages/` with `.expect` files, as in spec 21.
- No `attack` step: `unpack` is an ordinary program.

## Open questions

- **Merging into `/` changes the system for every program.** Default: accept it, never
  replace an existing file, and keep the record so it can be undone. Revisit if the kernel
  gains per-program views of the file tree.
- **Which program to run when a package brings several.** Default: none; list them.
- **A package for another processor.** Default: read the `Architecture:` line (or tag 1022)
  and refuse anything but `amd64`, `x86_64`, `all`, `noarch` with
  `<file> was made for a different kind of processor (<name>).`

## Documents to write from

- `deb(5)` and `ar(5)` manual pages; the POSIX description of the `ustar` and `pax` formats.
- "RPM Package Format" (the rpm.org file format reference); the `cpio(5)` manual page.
- The AppImage specification (type 2); the SquashFS binary format description.
- RFC 1950, 1951, 1952 (deflate, zlib, gzip); the ".xz file format" and LZMA2 descriptions;
  RFC 8878 (Zstandard).
