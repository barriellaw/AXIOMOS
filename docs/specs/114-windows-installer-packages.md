# 114. Windows installer packages

**Status:** Not built.
**Needs first:** nothing for stages 1 to 3; 31 for stage 4.
**Needed by:** nothing yet.

## Why

Many Windows programs come as an `.msi` file. AXIOM says of each: `AXIOM can't open installer packages yet. If the program has a portable .exe version, try that.` (`exec::identify`). 19 and 56 leave them out, and nobody else has them.

An `.msi` is a table of files with the files in it. Most of what it does is to put them in a folder, and `unpack` does that for Linux packages already, with a list of what it placed and a way to take it back.

Two were read whole with a small script on 2027-01-01: 7-Zip 25.01 and PuTTY 0.83, as their makers publish them for 64 bits. Every table came out to its last byte. **Nothing of them has run in AXIOM.**

## In scope

- Reading `.msi` files; showing what is in them; placing and removing the files; a line in the menu for what the package puts into the Start menu; starting its program.
- Saying what was left out.

## Out of scope

- **Anything in the package that is a program for installing:** it never runs. See "What would run".
- Installers that are programs themselves (`setup.exe`, NSIS, Inno Setup), `.msix`, patches (`.msp`), changes to a package (`.mst`).
- The package's own windows, and its choice of parts. Services, drivers, fonts for all programs. Updating a package in place.
- `msiexec` and `msi.dll` for programs that call them.

## Design

**In `unpack`, by its rules.** Everything is checked before anything is changed (`plan`), the record of what was placed is the same, and `unpack --remove` takes it out. Turned down: a program of its own, which would need all of that again.

**AXIOM reads the tables and does what they say about files. It doesn't obey the list of steps.** Windows' installer is a machine that runs a list, in which a package may put its own code. Doing only the parts that mean "this file goes there" covers a package like those two whole, and can't do harm.

**What was left out is said, not guessed about.** A package whose program needs a step that didn't run may not work. The person hears that before starting it.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/unpack/msi.rs` | **new**. The compound file, the tables, conditions, what goes where. No system calls |
| `system/userland/src/bin/unpack/cab.rs` | **new**. Cabinets. No system calls |
| `system/userland/src/squeeze.rs` | `mszip` and `lzx`; `blocks` is told how far back it may copy |
| `system/userland/src/bin/unpack/main.rs` | `Package::open` knows the third kind; `unpacked`, `place`, `programs`, `wrapped`, `list`, `remove` for it |
| `system/userland/src/bin/unpack/boxes.rs` | `Bad::Says(String)`, a whole sentence, for whatever names something out of the package. The other three stay as they are, or today's tests and `squash.rs` don't compile |
| `system/kernel/src/exec.rs` | `identify`: `.msi` is a `Family::Package` |
| `system/userland/src/bin/winrun/kernel.rs` | `environment`: `ProgramFiles`, `ProgramW6432`, `CommonProgramFiles`, `ProgramData` |
| `tests/msi.rs` | **new**. Without QEMU |
| `tests/squeeze.rs`, `tests/axiom.rs` | Below |
| `.github/workflows/test.yml` | Installs the four tools under "Tests" |
| `docs/EXTENDING.md`, `AGENTS.md` | The new files |

## Contracts

### The compound file

Begins with `D0 CF 11 E0 A1 B1 1A E1`. Sectors of 512 bytes (version 3) or 4,096 (version 4), a list of which sector follows which, folders and streams of 128 bytes each, and streams below 4,096 bytes in small sectors of 64. Only streams right under the root count: those reached from the root's child through each entry's left and right, each once, whatever their order. A package can hold folders with tables of their own in them (packed changes to itself), and these are never looked into.

- A chain that is longer than the file has sectors, that comes back to itself, or that leads past the end: `it is damaged`. At most 65,536 entries; a stream at most 2 GB.
- Without a `_StringPool` right under the root, as in an old `.doc`: `<file> isn't an installer package.`
- A name is written in letters from `0x3800` to `0x483F`, one or two of `0-9A-Za-z._` in each: below `0x4800` the lower 6 bits are the first and the next 6 the second; from `0x4800` on it is one. A name that begins with `0x4840` is a table.

### The tables

`_StringPool`: pairs of 16 bits, length and how often used. The first pair is the code page (lower 31 bits; the highest says that texts are numbered with 3 bytes, not 2). `_StringData` has the texts one after the other. A length of 0 that is used means a long text: the next four bytes are its length. **Not confirmed,** because neither file has one.

`_Tables` and `_Columns` say what there is. A table lies column by column: all values of the first, then the second. Bit `0x800` of a column's type: a text, by number. Otherwise a number of 2 bytes, or of 4 when the lower 8 bits are 4, stored with its highest bit turned over; 0 is none. Type `0x900` is a stream, and takes 2 bytes, also where a text's number takes 3 (**not confirmed** for 3).

- A table whose bytes don't divide evenly by a row is damaged. A missing table is an empty one, a missing column makes its table empty.
- Code pages: 0 and 65001 (UTF-8), 1252, and plain ASCII in any other. A letter above 127 elsewhere, in a text that is used for a path, a name or something shown: `Bad::Says`, with today's sentence of `unknown` and `code page 932` in it. In others it doesn't matter.
- At most 1,000,000 rows, 200,000 files, 64 MB of text.
- What a person sees of a package's own words (`ProductName`, `Manufacturer`, `LaunchCondition`, names of steps) has no control characters, and at most 300 letters.

### May it be opened

From `\5SummaryInformation`, property 7, such as `x64;1033`: `x64` or `AMD64` go on. `Intel` or nothing: `<file> was made for 32-bit Windows, which AXIOM can't run yet.` Anything else: `made for a different kind of processor`, as for `.deb`.

`LaunchCondition`: each has to be true, else its own text is shown after `<file> says it can't be installed here:`. One that can't be read is taken for true, and counted under "Left out": nothing harmful hangs on it.

A step of kind 19 in `InstallExecuteSequence` whose condition is true is the same refusal, with the text in its `Target`.

### Conditions

`NOT`, `AND`, `OR`, `XOR`, `EQV`, `IMP`, brackets, `= <> < > <= >= >< << >>`, `~` for "capitals don't matter", numbers, `"texts"`, `%variables`, and names of properties. A property that isn't there is the empty text, and alone it is false.

- Known from the start: everything in `Property`, and over it, whatever the package says: `VersionNT` and `VersionNT64` 603, as Windows 10 gives them (**not confirmed** here), `WindowsBuild` as `RtlGetVersion` in `winrun` has it, `VersionMsi` `5.00`, `Msix64` and `Intel64` 6, `MsiNTProductType` 1, `Privileged` and `AdminUser` 1, `ALLUSERS` 1 (7-Zip's own is 2), `UILevel` 2, as without windows. `INSTALLLEVEL` is 1 if the package has none. The names of Windows' folders below are there, as `C:\...\`. `Installed` and `REMOVE` aren't.
- **Every comparison looks at the first 4,096 letters of each side,** `=` too, and all conditions of a package together may look at 16 million. What comes after that counts as one that can't be read. Without this, two long texts and some thousand conditions keep a processor busy for days. `><` is done in one pass, not by trying every place.
- A condition with the same text and the same properties is judged once; a step that changes a property begins anew.
- `$ ? & !` before a name ask about parts that are there. Such a condition, or one that can't be read, makes its row count as left out, and is said.
- At most 64 brackets deep and 4,096 letters.

### What goes where

1. Parts (`Feature`), whose upper parts go at most 64 deep and never in a circle: those with a level from 1 to `INSTALLLEVEL`, after the rows of `Condition`, and only under a part that is in too. Their components by `FeatureComponents`, and of those the ones whose own condition is true. So PuTTY's icon on the desktop, a part of level 2, stays out.
2. Each component's folder by `Directory`. **A name to which Windows gives a meaning wins over what its row says:** in both packages the row of `ProgramFiles64Folder` has the upper folder `TARGETDIR` and a name such as `PFiles` or `Files`, which nobody should see.

   | Name | Folder |
   |---|---|
   | `ProgramFiles64Folder` | `/Program Files` |
   | `ProgramFilesFolder`, which Windows keeps for 32 bits | `/Program Files (x86)` |
   | `CommonFiles64Folder`, `CommonFilesFolder` | `Common Files` in the one or the other |
   | `CommonAppDataFolder` | `/ProgramData` |
   | `AppDataFolder`, `LocalAppDataFolder` | `/home`, where `winrun` says they are. **A file whose first folder or own name there begins with `.` is left out,** and said: `.config/axiom/services` starts programs by itself, `.windows` is 31's store |
   | `TARGETDIR` | `/Program Files/<name>` with the record's name, for files right in it and for every folder below it that has no meaning of its own. Never `/`: a package could write to `/bin` |
   | `ProgramMenuFolder`, `DesktopFolder`, `StartupFolder` | No files; see "The menu" |
   | `WindowsFolder`, `System64Folder`, `SystemFolder`, `System16Folder`, `FontsFolder`, `TempFolder`, `WindowsVolume`, `AdminToolsFolder`, `CommonFiles6432Folder`, `FavoritesFolder`, `NetHoodFolder`, `PersonalFolder`, `PrimaryVolumePath`, `PrintHoodFolder`, `ProgramFiles6432Folder`, `RecentFolder`, `SendToFolder`, `StartMenuFolder`, `TemplateFolder` | Files there are left out, and said |

   Only these names have a meaning. `BinFolder` or `INSTALLFOLDER` is the package's own, and goes by 3. `C:\` is `/` in AXIOM, so a program that looks for `C:\Program Files` finds it.
3. Other rows: the part of `DefaultDir` before a `:`, of that what comes after a `|`, and `.` for "the same folder". A value from `Property` with the row's name goes before, and over that one from a step of kind 35 or 51 in `InstallExecuteSequence` whose condition is true; these are done in the order of `Sequence`, each condition judged when its turn comes, and all other conditions after the last. **The value:** every `[Name]` in it is filled in, as in `[ProgramFiles64Folder][Manufacturer]\[ProductName]`; it is split at `\`, empty pieces are skipped, and each piece is looked at as in 4. It has to begin with one of the folders above, or the step counts as left out. The step sets the property too. At most 64 deep, and never in a circle.
4. Files by `File.Component_`, named by what comes after `|` in `FileName`. **Each name is looked at before it is joined to a path:** one that is empty, `.` or `..`, or holds `/`, `\` or `:`, is `Unsafe`, in `Directory`, `File` and `Shortcut` alike. (`.` in `DefaultDir` is the one exception, by 3.) `fitting` then has the last word on the whole path. It alone isn't enough: it takes `/` for a new folder, and `\` for a letter.
5. Two files with one path, also when only capitals differ: `two things in it would get the same place`. `msi.rs` looks at that itself, because `plan` tells capitals apart. Two *folders* that differ only in capitals become the first of them.

Files get mode 644, `.exe` and `.com` 755, and the time from the cabinet. `File.Attributes` with `0x2000`, or a package whose property 15 in the summary doesn't have the bit of value 2 or does have that of value 4 (and no `0x4000` on the file), means a file that isn't packed: `Its files are beside it, which AXIOM can't use yet.`

### Cabinets

`Media.Cabinet` beginning with `#` names a stream. Without `#` it is a file beside the package: `A part of it, <name>, is in another file, which AXIOM can't use yet.` Files are found by their name in the cabinet, which is `File.File`.

`MSCF`, version 1.3; folders, files, then blocks of at most 32 KB. Ways of packing: 0 none, 1 MSZIP, 3 LZX with a window of 2^15 to 2^21 (bits 8 to 12); 2 (Quantum) is unknown. PuTTY has 1, 7-Zip 3 with 2^21. A cabinet that goes on in another is unknown.

**The same bytes are unpacked once.** In the compound file a sector belongs to one chain; in a cabinet a block belongs to one folder; each cabinet is unpacked once, however many rows of `Media` name it; and a block that gives no bytes is damaged. Otherwise a small file names the same blocks 65,535 times, or has blocks that never come up against a limit. A block's sum is checked when it isn't 0. Files may not lie over each other in a folder's bytes, and each ends within them.

```rust
/// Blocks that begin with `CK`, each packed by itself but able to copy from the 32 KB before it.
pub fn mszip(blocks: &[(&[u8], usize)], limit: usize) -> Out
pub fn lzx(blocks: &[(&[u8], usize)], window: u32, limit: usize) -> Out
```

- **`mszip`** uses `blocks`, which today refuses to copy from before where it began (`start = out.len()`): it gets that place from its caller. In PuTTY every block stands alone, so a test has to have one that copies from the block before.
- **`lzx`** shares nothing with the rest. It reads 16 bits at a time, lowest byte first, from the highest bit on, where `Bits` begins at the lowest; its codes can be 16 bits long, and `Codes` has room for 15. What a block gives is 32 KB but for the last, after each the reading goes on at a whole 16 bits, and the addresses after a byte `E8` are turned back in the first 1 GB, when the beginning says so.

`unpacked` gives back all folders' bytes one after the other, as it gives back a `.deb`'s, and the entries of `plan` borrow from there. So `Package::read`, a plain `fn(&[u8])` today, becomes an `enum` of the kinds, because this one needs the tables as well.

Before anything is unpacked, the sum of `File.FileSize` is held against `Room`. Nothing is unpacked beyond that sum, and a cabinet that says otherwise is damaged.

### What would run

Steps of `CustomAction` that stand in `InstallExecuteSequence`, whose condition isn't plainly false, and whose kind (the lower 6 bits) isn't 19, 35 or 51 are code: libraries, programs, scripts. They are counted and named. Those in the sequences for windows aren't: no window is shown. PuTTY has two, both of that sort; 7-Zip has none.

Left out and named in the same way, by count, in this order and only what isn't 0: `N files for Windows' own folders`, `N services` (`ServiceInstall`), `N drivers` (`MsiDriverPackages`, `ODBCDriver`), `N fonts` (`Font`), `N libraries that register themselves` (`SelfReg`), `N variables` (`Environment`), `N settings in the registry` (`Registry`, until stage 4), `N conditions AXIOM can't read`. Only rows whose component is in.

### What a person sees

`unpack putty.msi`, or a double-click:

```
PuTTY release 0.83 (64-bit), from Simon Tatham. AXIOM didn't check who made it.
10 files added to /Program Files/PuTTY.
Left out: 1 variable, 11 settings in the registry. It may miss them.
It brought these programs: PuTTY, Pageant, PSFTP, PuTTYgen. They are in Programs.
To take it out again: unpack --remove PuTTY-release-0.83-64-bit
```

By these rules, worked out with a script: PuTTY gives what stands here, and 7-Zip 106 files, one link and `16 settings in the registry`. The links in Programs aren't counted as files, though `Plan::files` counts links today. With a step that is code the third line says first: `1 step that runs its own program was left out, so it may not work.`

`--list` shows folders and files as for `.deb`, and then the same "Left out" line. `--to` places the tree below the folder.

### The record, the menu, and taking out

- The name for the record: `ProductName`, each run of letters that `named` doesn't take as one `-`, no `-` or `.` at the ends, at most 100 long; if nothing is left, `package`. `ProductVersion` is the version, `0` when `versioned` refuses it.
- Beside `<name>.files` lies `<name>.msi` with `ProductCode` and `UpgradeCode`, one line each, written before `.files`. Without `.files` it means nothing, and whoever holds `alone` next deletes it: `--list` and `--installed` don't, because they could come between the two writes. A `.deb` or `.rpm` that takes a name deletes a `<name>.msi` first. Both go together.
- **The same `ProductCode`** is the same package: what 19 says about opening one a second time, its program starts. **Another `ProductCode` with the same `UpgradeCode`,** or a record of that name from something else: today's sentence, `... is already here. To take it out first: unpack --remove <name>`. A package without an `UpgradeCode` is compared by name only.
- **The menu:** for each row of `Shortcut` under `ProgramMenuFolder` or `DesktopFolder`, or a folder below them, whose component is in, whose target is a placed `.exe` and that has no arguments, a link `/programs/<name of the shortcut>.exe`, once for each target, the first by `Shortcut.Shortcut`. Of two with one name and different targets the first gets it, before `plan` sees them: it would refuse the whole package. So 7-Zip's is `7-Zip File Manager.exe`. `Target` is `[#file]` or `[Folder]name`; a shortcut whose target is a part's name (an "advertised" one) means the component's `KeyPath`. `identify` follows the link, and `winrun` finds its folder by the real path. The links are in the record. A name that is there already gets none. With `--to` none are made.
- **The desktop's menu has room for 16 lines** and shows programs by name as far as they fit, so the sentence says "in Programs", which is the window with all of them.
- `programs` takes those links for this kind, not its own four folders. With one, it is started; with more, they are named.
- `wrapped` learns the first eight bytes, or a `.deb` whose only program is an `.msi` would have it installed without anybody asking for that.

### Rows of the registry (stage 4)

Into the store of 31 through its `hive.rs`, not through Windows functions.

- `Root`: 0 `HKEY_CLASSES_ROOT`, 1 `HKEY_CURRENT_USER`, 2 `HKEY_LOCAL_MACHINE`, 3 `HKEY_USERS`, -1 the same as 2, since `ALLUSERS` is 1.
- `Value`: `#x` and digits, bytes; `#%`, a text with variables in it; `#` and a number, 32 bits; `##`, a text that begins with `#`; with `[~]` in it, several texts; else a text. Without a value and with `Name` `+`, `*` or `-`: make the key, the same, or nothing now. With neither `Name` nor a value: make the key, as three of PuTTY's rows want.
- **Rows of a component for 32 bits** (`Component.Attributes` without `0x100`) are left out and counted. 7-Zip writes the same value twice, once for each kind of program, and on Windows they go to two places.
- In `Key`, `Name` and `Value`: `[Name]` a property, `[#file]` a file's path, `[$component]` its folder, `[\x]` the letter x. Paths are `C:\...`. Anything else in brackets leaves the row out, and it is counted.
- `<name>.msi` gets a line for each value: key, name, and the SHA-256 of what is written, the first two in the same way as `hive.rs` writes them; and a line for each key that wasn't there. **These lines are on the disk before the store changes,** and a package that was only half placed is undone by them. Taking the package out deletes a value only when it is still that one, and then each key that is empty and that the package made. Values that were there before are left alone when placing, and counted. So are those that 31 answers by itself without having them in the store, such as `CurrentBuild` and `Shell Folders`: what is in the store wins over them, and one package would change them for every program.
- At most 10,000 rows, 1 MB for one value, 16 MB for all: many rows can name one long text. Rows are written after the files, as one change of the store. When that fails, the files go out again.

## Stages

1. **The reader:** compound file, tables, conditions, `--list`. In `tests/msi.rs` only, and then in `unpack`.
2. **Cabinets:** `mszip`, then `lzx`; `--to`.
3. **Placing, the menu, taking out,** and the new answer of `identify`. Until this stage `unpack x.msi` says today's sentence.
4. **Registry rows,** into the store of 31, and out again with the package.

## Done when

- The packages of 7-Zip 25.01 and PuTTY 0.83 (sums below) are opened by a double-click, `7-Zip File Manager.exe` and `PuTTY.exe` are in Programs and start, and after `unpack --remove` a list of all files is as before. What the programs then can do is in `docs/STATUS.md`, whatever it is.

```
e7eb0b7ed5efa4e087b7b17f191797f7af5b7f442d1290c66f3a21777005ef57  7z2501-x64.msi
aa8e5036d973688f1e8622fbe9ab22e037346e0def0197bf5e7cdf37da4e223d  putty-64bit-0.83-installer.msi
```

## Tests

`tests/msi.rs`, without QEMU:

- Packages made by the test, `msi_of(tables, files)` with MSZIP by stored blocks: so that each lie is one changed value.
- **Lies,** each refused or left out as written above: a chain in a circle; a stream longer than the file; a column of a type that doesn't exist; a text's number past the end; a folder that is its own upper one, and a part; `..\..\axiom\kernel` as a file's name; a folder `axiom` and one `bin` below `TARGETDIR`, which land in the package's own; a service file below `AppDataFolder`; a step with three names in its value, and with `..` in one; 65,535 folders of a cabinet on one block; blocks without bytes; two equal texts of 16 MB compared 8,000 times; a cabinet with more bytes than `FileSize` says; a file in the table and not in the cabinet; two files over each other; 65 brackets; two names that differ in capitals; a folder in the package with a `_StringPool` of its own; a million rows with one long condition each. Then `a_harmful_package_does_nothing` in `tests/axiom.rs` with three of them.
- 200,000 damaged copies within a minute: no panic, and never more memory than the limit.
- A small packer for LZX in the test, with all three kinds of block, a code of 16 bits, a copy across two blocks and the turned addresses: `gcab` can't pack it, so nothing else would try `lzx` without the real packages.
- `.deb`, `.rpm` and AppImages: today's tests stay as they are. New: a `.deb` whose one program is an `.msi`.
- Against others' tools, when they are there: `msiinfo` and `msiextract` for the tables and files, `cabextract` for MSZIP, on packages made with `wixl` and `gcab`, and for the test's own LZX. Ubuntu's packages are `msitools`, `wixl`, `gcab` and `cabextract`; GitHub installs them. None is on the reference computer, so here these print `SKIPPED`.
- The two real packages, when somebody has put them in `target/msi/`: every file against `msiextract`.

`tests/axiom.rs`, `a_windows_package_is_placed_and_taken_out`: a package made by the test with `hello-windows.exe`, started from the menu; placed again; power cut in the middle; removed; a changed file stays.

No `attack` step: the kernel only learns a name.

## Open questions

- Check the signature (`\5DigitalSignature`)? Default: no, and say so. Trust in Windows' signers is a list AXIOM doesn't have.
- Packages for 32 bits whose programs are for 64? Default: refused. They exist, and nobody could tell why the next one fails.
- A package for one person only (`ALLUSERS` empty)? Default: placed like any other.
- Packages with `SourceDir` files that aren't packed? Default: refused, as with a cabinet beside it.

## Documents to write from

- "[MS-CFB]: Compound File Binary File Format", Microsoft.
- Microsoft's pages on the installer's database: `Directory`, `Component`, `File`, `Media`, `Shortcut`, "Conditional Statement Syntax", "Custom Action Types", "Summary Property Set", and "System Folder Properties".
- "Microsoft Cabinet Format" and "Microsoft LZX Data Compression Format", both from the Cabinet SDK; "[MS-MCI]" for MSZIP. "[MS-PATCH]" describes a changed LZX: where the two differ, it is wrong here.
- How tables are stored isn't published by Microsoft. What stands above was checked on the two packages. msitools' and Wine's source (LGPL) may not be copied or followed line by line.
