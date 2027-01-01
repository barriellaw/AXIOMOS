# 19. Installer packages and AppImages

**Status:** Built. Stages 1, 2 and 5 on 2026-12-27 (`b77af90`, `3445154`, `c79d9f4`, `ae31a0f`, `5733121`), stages 3 (`ed1b26c`) and 4 (`0ba3055`, `19c8be6`) on 2026-12-29.
**Needs first:** nothing. Without spec 05 an unpacked program lasts until power-off.

## Where what was built differs

- Before a program is started, the kernel is asked whether it can (`EXPLAIN`). Without that, `exec` in the C library hands what the kernel refuses to
  `/bin/sh`, which reads a program as a script. A real package showed it: no made-up one had a missing loader.
- Unpacked on this computer, 39 of its 44 real packages are the same as `dpkg-deb` makes them, up to 432 MB; the other 5 are for 32-bit processors and refused.
- Ten million spoiled inputs for each of the three decoders did no harm.
- A package that holds itself did start for ever before stage 3: its program was a `.deb` of the same name, and AXIOM didn't come to rest. What `unpack` starts may not be a package any more.
- A review found what the first version of stages 3 and 4 got wrong, and it is mended: a package with one folder under `/usr/lib` and `/usr/lib64` was refused, files that pass the check for memory didn't always fit, a failed `--to` deleted what
  somebody else had put there, small files could keep `unpack` busy for hours, and a program lost its files when its starter ended before it.
- The four real AppImages here unpack as `unsquashfs` does it, in 3 MB of memory besides the files. Three of them fit into AXIOM's. One real `.rpm` is the same as `rpm2cpio` and `cpio` make it.

## Why

Before this was built, `exec::identify` refused four kinds of file that are a program in a wrapper:

| Kind | Line in `exec.rs` then | Message then |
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

- `.msi`, which 114 opens. It is a database in a compound file with compressed cabinets and an install
  script. Until then it stays refused; the message is right as it is.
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
| `system/userland/src/bin/unpack/boxes.rs` | **new**. Readers for `ar`, `tar`, `cpio` and the `.rpm` header |
| `system/userland/src/squeeze.rs` | **new**. Decompressors. No imports from the rest, so a host test can include it |
| `system/userland/src/bin/unpack/squash.rs` | **new**, stage 4. The file system in an AppImage, read through a function that `main.rs` gives it |
| `system/kernel/src/exec.rs` | `Family::Package`; `identify` returns it for each kind once its stage is built, with labels `Linux package (.deb)`, `Linux package (.rpm)`, `AppImage`; `exec` routes it to `/axiom/unpack` |
| `system/kernel/src/desktop.rs` | `badge` gets an arm |
| `system/kernel/src/sys.rs`, `system/kernel/src/save/mod.rs` | `statfs` and `fstatfs` (137, 138) tell what can still be kept |
| `system/kernel/src/task.rs` | `PATH` gets `/usr/local/bin:/usr/games` at its end, so that no package can stand in front of `/bin` |
| `build.rs` | `put` for `axiom/unpack`; links `/bin/unpack` and, with stage 3, `/usr/lib64` to `/usr/lib`: Fedora's packages put their libraries there, and the loader from this computer doesn't look there |
| `tests/squeeze.rs` | **new**. Includes `squeeze.rs` and `boxes.rs` by `#[path]` |

Only `main.rs` makes system calls. In `exec`, `Family::Package` goes with Windows and DOS; the arm for everything else hands files to `/bin/sh`.

## Contracts

### Command line

| Command | Does |
|---|---|
| `unpack FILE` | What running the file does: see "Running a package" |
| `unpack --list FILE` | Prints the paths inside; changes nothing |
| `unpack --to FOLDER FILE` | Unpacks under `FOLDER` instead of `/`; no record kept, nothing started. For an AppImage `FOLDER` has to be new or empty. When it fails, only what it made there goes |
| `unpack --installed` | Lists package names that have a record |
| `unpack --remove NAME` | See "Taking a package out" |

### Formats

`unpack` tells the kinds by their first bytes, never by a file's ending. For an AppImage it needs the ELF file and `hsqs` where the file system has to begin; the kernel goes by the
mark `AI`. Some tools blank that mark out (one of four real files here): such a file is an ordinary program for the kernel, and says itself that it can't mount anything. `unpack FILE` opens it.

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
Then the payload, to the end of the file. Of a list of texts at most 200,000 are taken. Tags are read from the second only: in the first, a signature, the same numbers mean other things.

An entry is tag, kind, offset, count, each a big-endian `u32`. Kinds: 4 `u32`, 5 `u64`, 6 text, 8 list of texts, 9 text in several languages, of which the first counts. A tag of another kind than expected is damaged. At most 65,535 entries;
every offset with its data lies inside `size`, and every text ends inside it.

| Tag | Holds |
|---|---|
| 1000 | The name |
| 1001, 1002, 1003 | Version, release, epoch (`u32`). The version here is `<epoch>:<version>-<release>`, without the epoch when it is missing or 0. A version may have `^` in it |
| 1009, 5009 | Size of all files in **bytes**, `u32` or `u64` |
| 1021, 1022 | System, which has to be `linux`, and processor |
| 1047, 1049 | What it brings and what it needs. Not named: what it brings itself, and names that begin with `/`, `(`, `rpmlib(`, `config(` or `rtld(`. Of the others what stands before the first `(`: `libc.so.6(GLIBC_2.34)(64bit)` is `libc.so.6` |
| 1106 | Is there in a package of source text: `<file> holds a program's source text, not the program. Look for the same name without .src.` So does a 1 at offset 6 of the lead |
| 1124, 1125 | Kind of archive, `cpio` when it is there; the name of the packing, for messages |
| 5092, 5093 | SHA-256 of the packed payload (list of texts, the first counts) and the kind of sum, 8. When both are there it has to fit |

The payload is a packed `cpio` archive. Its first bytes say how: `1F 8B` gzip, `FD 37 7A 58 5A 00` xz, `28 B5 2F FD` zstd, `07070` not at all. Anything else is refused by the name in 1125 (`bzip2`, `lzma`).
Signatures aren't checked, and nothing says they were. Owners, capabilities and what `& 0o777` leaves out are dropped, install scripts aren't run, as for `.deb`. A `.deb` and an `.rpm` with one name are the same package.

**`cpio`** ("new ASCII" form): each entry starts `070701`, or `070702` (the same with a sum in the 13th field, which isn't checked), then thirteen 8-character
hexadecimal fields, digits only (the 1st is the file's number, the 2nd the mode, the 5th how many names it has, the 6th the time, the 7th the size, the 8th and 9th the device, the 12th the length of the name, 1 to 4,096),
then the name with a zero byte at its end, padded so the header plus name is a multiple of 4, then data padded to 4. The kind is in the mode: `040000` folder, `100000` file, `120000` link, whose data is the target. The
name `TRAILER!!!` ends it; without it the archive is damaged.

Of several names for one file (more than one name, same number and device), only the last carries the data. `boxes.rs` sorts that out: the first of them becomes the file, the others hard links to it, because `plan` wants a
hard link's target earlier. Two of them with different data: damaged. None: an empty file.

`rpm`'s format 6, and packages with a file over 4 GB, use `07070X`, where names and sizes come from the header. Refused until there is a real one to test with: `<file> is packed in a way AXIOM can't open yet (rpm 6).`

**AppImage** (type 2): an ELF program with a SquashFS file system stuck on the end. The file
system starts at the larger of the end of the section table (offset plus count times entry size, which is 64) and the end of the last section (not for kind 8, which takes no room). It is never searched for. The kernel's `identify`
answers `Family::Package` for `41 49 02` at 8, after its checks for 32 bits and other processors, and for `41 49 01`: `This is an AppImage of the old kind, which AXIOM can't open. Look for a newer version of the program.`

**SquashFS** 4.0. All numbers are little-endian; positions count from the start of the file system.

- **Superblock** (96 bytes): 0 `hsqs`, 4 number of inodes, 12 block size, 16 number of fragments (`u32` each); 20 packing, 22 log2 of the block size, 24 flags, 26 number of ids, 28 and 30 version, 4 and 0
  (`u16` each); 32 root inode, 40 bytes used, 48 id table, 56 extended attributes, 64 inode table, 72 folder table, 80 fragment table, 88 export table (`u64` each; all bits set: not there).
- **Packing:** 1 zlib, 4 xz, 6 zstd. 2 (`lzma`), 3 (`lzo`) and 5 (`lz4`) are refused by name. Each block is a whole stream of its kind.
- **Metadata block:** a `u16`, the low 15 bits the length, the top bit "stored as it is"; unpacked at most 8,192 bytes, and all but the last of a table exactly that. A record may go over from one into the next.
- **A reference to an inode:** the position of its metadata block in the inode table `<< 16`, plus the offset in the unpacked block.
- **Inode:** `u16` kind, mode, owner, group; `u32` time, number. Then, by kind:
  1 folder: `u32` block, links; `u16` size, offset; `u32` parent.
  8 large folder: `u32` links, size, block, parent; `u16` index count, offset; `u32` attributes.
  2 file: `u32` start, fragment, offset, size; then block sizes.
  9 large file: `u64` start, size, sparse; `u32` links, fragment, offset, attributes; then block sizes.
  3 and 10 link: `u32` links, length; then the target. Any other kind is refused. `mksquashfs` makes 8 for long folders and 9 for sparse files and those with several names by itself.
- **Block sizes** (`u32` each): one for each whole block in the size, and one more for a rest when there is no fragment (`FFFFFFFF`). The low 24 bits are the length, bit 24 means stored as it is, and 0 is a block of
  zeros that takes no room. The blocks follow each other from `start`. With a fragment the rest of the file lies at `offset` in that fragment block.
- **Fragment table:** a list of `u64` positions of metadata blocks with 512 entries each: `u64` start, `u32` length (as above), `u32` unused.
- **Folder:** at `block` and `offset` in the folder table, `size - 3` bytes; 3 or less is empty. Headers of three `u32`: number of entries **less 1** (at most 255), inode block, inode number. Then the entries: `u16`
  offset, `i16` difference to the inode number, `u16` kind, `u16` length of the name **less 1**, the name.

Names whose entries lead to the same inode are one file. All of this is checked before anything is written:

- `bytes used` lies inside the file, and every table and block inside `bytes used`. The block size is a power of two from 4 KB to 1 MB and fits its log2.
- The tables are at most 64 MB unpacked, all together, and each metadata block is unpacked once.
- Nothing packed is longer than what comes out of it, and all metadata and fragment blocks together are no longer than `bytes used`. Real ones are stored as they are when they don't get shorter, and don't lie in each other. Without this a few MB
  could take days.
- Each folder's inode is met at most once: a folder inside itself has no end. The tree is walked with a list.
- The limits for names, paths and numbers of files are those of packages. Refused as damaged: a name with `/` or a zero byte, an empty one, `.` and `..`, two alike in one folder.
- The number of block sizes a file claims fits into the rest of the inode table, before memory is asked for.
- Sizes count in full, also where files share blocks or are sparse: 100 bytes can stand for terabytes.

While writing, every block unpacks to exactly the length it must have. The largest files come first (see "Running an AppImage"). Those shorter than a block are written in the order of their fragments, and the last fragment block is kept: otherwise one of 1 MB would be unpacked for each of 200,000 small files.

### Decompression

```rust
pub fn gunzip(input: &[u8], limit: usize) -> Result<Vec<u8>, &'static str>;
pub fn unxz(input: &[u8], limit: usize, sha256: fn(&[u8]) -> [u8; 32]) -> Result<Vec<u8>, &'static str>;
pub fn unzstd(input: &[u8], limit: usize) -> Result<Vec<u8>, &'static str>;
pub fn unzlib(input: &[u8], limit: usize) -> Result<Vec<u8>, &'static str>;   // RFC 1950, in SquashFS: a header of 2 bytes, no dictionary, Adler-32
```

`rpm` puts a SHA-256 behind everything it packs with xz. `squeeze.rs` imports nothing, so `main.rs` hands it `crypto::sum`.

- Each stops with an error as soon as the output would pass `limit`.
- Each checks the checksum the format carries (CRC-32 for gzip; CRC-32, CRC-64, SHA-256 or none for
  xz; Adler-32 for zlib; the optional checksum for zstd).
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
4. When the package names others it needs: `It may also need: <list>.` (from the `Depends:` line of the `control` file, or tag 1049 as above), names only, each once,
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

### Running an AppImage

It is never read whole, and what is in it is never all in memory twice. First the tables are read and everything is checked. All sizes together, and 1,024 bytes for each entry, have to fit into the memory that is
available less 64 MB: `/tmp` is memory. The kernel keeps a file in one piece and copies it to make it longer, so each file also has to fit into memory twice beside those written before it, the largest first. On the save disk, with `--to`, each counts once. Then one file at a time gets its whole length and is
written, one block at a time.

1. Hold the lock on `/axiom/unpack`. Delete folders that nobody uses any more: each `/tmp/.appimage-*` that is a folder, not a link, and whose lock can be had. Make a new one, `/tmp/.appimage-<name>-<n>`, mode 0700, with the first `n`
   that is free, and lock it (`flock`). A name that is there is never used, whatever it is. Let go of `/axiom/unpack`. Whoever waits for that lock for a second says `Waiting until another package is done.`, and any signal ends it as usual. `<name>` is the file's name with only letters, digits and `+ - . _`, at most 50.
2. Unpack into it. If that fails, or a person ends it meanwhile, delete the folder.
3. `AppRun` in it may be a link. After all links it has to be a file inside the folder: otherwise `<file> is damaged: its starter is missing.` Other links may lead anywhere: nothing is written through them, the folder being new.
4. Start it as a child, with the remaining arguments and with `APPIMAGE` (the file's path after all links), `APPDIR` (the folder), `ARGV0` (the path that was started) and `OWD` (the working folder, which stays as it is). The child
   inherits the folder's lock.
5. Wait. 1, 2 and 3, which a terminal sends to the child as well, don't end `unpack`, and 15 is handed on. What was ignored before stays so, for the child too. Then delete the folder without following links, unless something that the child
   started still holds its lock: a program may go on after its starter. And only if it is still the same folder: once the lock is free, the same AppImage may have cleared it away and made another of that name. End with the child's exit code, or 128 and the signal's number.

A terminal window that is closed ends everything in it with 9, so nobody deletes the folder then, and nobody does when a program goes on after its starter. The lock is gone with the last program that had it, and the next AppImage clears the folder away. Until then, or until AXIOM is turned off, it takes memory.

An AppImage has no name or version of its own: messages use the file's name, there is no record, and `--installed` and `--remove` don't know it. Who it is, for 51 and 56, is decided by its file, never by the folder.
Options of its own beginning with `--appimage-` aren't there: `Only the AppImage's own starter knows <option>. To unpack it: unpack --to FOLDER <file>`.

**What `unpack` starts may not be a package or an AppImage again,** or one that holds itself would start for ever: `<name>: it is another package, not a program.` Nor may it be `unpack` itself. Looked at after all links, and for a script also with what it names as its interpreter. A script that calls `unpack` in one of its lines isn't noticed.

### What a person sees when it goes wrong

- `<file> is damaged: <what>.` for any format or checksum error.
- `<file> isn't safe to unpack: it tries to write outside its own folders.` Or: `it has a name that can't be shown.`, `it doesn't have a proper name.`,
  `it holds something that isn't a file, a folder or a link.`, `it has a name that is too long.`,
  `it holds more files and folders than AXIOM can keep track of.`
- `<file> needs <n> MB, and the save disk has room for <m> MB. Nothing was added.` Or `and AXIOM has memory for <m> MB.` `more than <m> MB` when the
  package didn't say how large it is.
- `<file> is packed in a way AXIOM can't open yet (<kind>).` for an unknown compression, a filter or a checksum of `xz` that AXIOM lacks.
- `<file> isn't safe to unpack: two things in it would get the same place.` when two names lead to one place through a link that was there. Two folders that do are one.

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
- Stage 3, `tests/squeeze.rs`: with `rpmbuild` one package for each of gzip, xz, zstd and no packing, with a link, a file with three names, an empty one, a ghost and a setuid file; the same as `rpm2cpio` and `cpio` give. `bzip2` is
  refused by name. Inside AXIOM an `.rpm` that the test makes itself, whose program needs a library that it brings in `/usr/lib64`.
- Stage 4, `tests/squeeze.rs`: with `mksquashfs` one tree in zlib, xz (also with `-Xbcj x86`) and zstd, with and without fragments, blocks of 4 KB and 1 MB; the same as `unsquashfs` gives. `lz4` and `lzo` are refused by name.
- Spoiled input with a fixed seed for both readers.
- `a_harmful_package_does_nothing` gets both, made by the test without those tools: a text without an end, a count of `FFFFFFFF`, a folder in itself, an inode in two folders, a name with `/`, 1 TB of zeros, a table outside the file, an `AppRun`
  that leads to `/bin/sh`, one that is an AppImage, a package that holds itself, a folder prepared in `/tmp`.
- Closing the window, Ctrl+C and an ordinary end, each with a look at `/tmp` afterwards.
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

- **An AppImage unpacks at every start,** which takes time and memory. Default: accept it. Keeping it needs a place on the save disk, which is far too small today.
- **The same program as a stranger's folder in `/tmp`.** Programs can write into each other's folders until 51. Default: accept it.

## Documents to write from

- `deb(5)` and `ar(5)` manual pages; the POSIX description of the `ustar` and `pax` formats.
- "RPM Package Format" (the rpm.org file format reference); the `cpio(5)` manual page.
- The AppImage specification (type 2); the SquashFS binary format description.
- RFC 1950, 1951, 1952 (deflate, zlib, gzip); the ".xz file format" and LZMA2 descriptions;
  RFC 8878 (Zstandard).
