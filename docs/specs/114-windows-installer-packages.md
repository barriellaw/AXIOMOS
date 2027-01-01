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
| `system/userland/src/squeeze.rs` | `mszip` and `lzx` |
| `system/userland/src/bin/unpack/main.rs` | `Package::open` knows the third kind; `place`, `programs`, `list`, `remove` for it |
| `system/userland/src/bin/unpack/boxes.rs` | `Entry::what` can hold a file's bytes of its own, because those of a cabinet lie in no one piece of the package |
| `system/kernel/src/exec.rs` | `identify`: `.msi` is a `Family::Package` |
| `system/userland/src/bin/winrun/kernel.rs` | `environment`: `ProgramFiles`, `ProgramW6432`, `CommonProgramFiles`, `ProgramData` |
| `tests/msi.rs` | **new**. Without QEMU |
| `tests/squeeze.rs`, `tests/axiom.rs` | Below |
| `docs/EXTENDING.md`, `AGENTS.md` | The new files |

## Contracts

### The compound file

Begins with `D0 CF 11 E0 A1 B1 1A E1`. Sectors of 512 bytes (version 3) or 4,096 (version 4), a list of which sector follows which, folders and streams of 128 bytes each, and streams below 4,096 bytes in small sectors of 64. Streams are found by going through all entries, not through the tree, whose order files get wrong.

- A chain that is longer than the file has sectors, that comes back to itself, or that leads past the end: `it is damaged`. At most 65,536 entries; a stream at most 2 GB.
- A name is written in letters from `0x3800` to `0x483F`, one or two of `0-9A-Za-z._` in each: below `0x4800` the lower 6 bits are the first and the next 6 the second; from `0x4800` on it is one. A name that begins with `0x4840` is a table.

### The tables

`_StringPool`: pairs of 16 bits, length and how often used. The first pair is the code page (lower 31 bits; the highest says that texts are numbered with 3 bytes, not 2). `_StringData` has the texts one after the other. A length of 0 that is used means a long text: the next four bytes are its length. **Not confirmed,** because neither file has one.

`_Tables` and `_Columns` say what there is. A table lies column by column: all values of the first, then the second. Bit `0x800` of a column's type: a text, by number. Otherwise a number of 2 bytes, or of 4 when the lower 8 bits are 4, stored with its highest bit turned over; 0 is none.

- A table whose bytes don't divide evenly by a row is damaged. A missing table is an empty one, a missing column makes its table empty.
- Code pages: 0 and 65001 (UTF-8), 1252, and plain ASCII in any other. A letter above 127 elsewhere: `Unknown("code page 932")`.
- At most 1,000,000 rows, 200,000 files, 64 MB of text.

### May it be opened

From `\5SummaryInformation`, property 7, such as `x64;1033`: `x64` or `AMD64` go on. `Intel` or nothing: `<file> was made for 32-bit Windows, which AXIOM can't run yet.` Anything else: `made for a different kind of processor`, as for `.deb`.

`LaunchCondition`: each has to be true, else its own text is shown after `<file> says it can't be installed here:`.

### Conditions

`NOT`, `AND`, `OR`, `XOR`, `EQV`, `IMP`, brackets, `= <> < > <= >= >< << >>`, `~` for "capitals don't matter", numbers, `"texts"`, `%variables`, and names of properties. A property that isn't there is the empty text, and alone it is false.

- Known from the start: everything in `Property`; `VersionNT` and `VersionNT64` 603, as Windows 10 gives them (**not confirmed** here); `Privileged` and `AdminUser` 1; `ALLUSERS` 1; `UILevel` 5; `INSTALLLEVEL` 1 if the package has none. `Installed` and `REMOVE` aren't there.
- `$ ? & !` before a name ask about parts that are there. Such a condition, or one that can't be read, makes its row count as left out, and is said.
- At most 64 brackets deep and 4,096 letters.

### What goes where

1. Parts (`Feature`): those with a level from 1 to `INSTALLLEVEL`, after the rows of `Condition`, and only under a part that is in too. Their components by `FeatureComponents`, and of those the ones whose own condition is true.
2. Each component's folder by `Directory`. **A name that Windows gives a meaning wins over what its row says:** in both packages the row of `ProgramFiles64Folder` has the upper folder `TARGETDIR` and the name `PFiles` or `Files`, which nobody should see.

   | Name | Folder |
   |---|---|
   | `ProgramFiles64Folder`, `ProgramFilesFolder` | `/Program Files` |
   | `CommonFiles64Folder`, `CommonFilesFolder` | `/Program Files/Common Files` |
   | `CommonAppDataFolder` | `/ProgramData` |
   | `AppDataFolder`, `LocalAppDataFolder` | `/home`, where `winrun` says they are |
   | `TARGETDIR` | `/Program Files/<name>`, for files right in it |
   | `ProgramMenuFolder`, `DesktopFolder`, `StartupFolder` | No files; see "The menu" |
   | `WindowsFolder`, `System64Folder`, `SystemFolder`, `FontsFolder`, `TempFolder` and any other `...Folder` | Left out, and said |

   `C:\` is `/` in AXIOM, so a program that looks for `C:\Program Files` finds it.
3. Other rows: the part of `DefaultDir` before a `:`, of that what comes after a `|`, and `.` for "the same folder". A value from `Property` with the row's name, or from a step of kind 51 or 35 whose condition is true, goes before, if it is `[Name]something` and leads under one of the folders above. At most 64 deep, and never in a circle.
4. Files by `File.Component_`, named by what comes after `|` in `FileName`. `fitting` has the last word on every path, so `..`, `/`, `\` and control characters can't get through.
5. Two files with one path, also when only capitals differ: `two things in it would get the same place`.

Files get mode 644, `.exe` and `.com` 755, and the time from the cabinet. `File.Attributes` with `0x2000` or the cabinet's own number of a file decide nothing.

### Cabinets

`Media.Cabinet` beginning with `#` names a stream. Without `#` it is a file beside the package: `A part of it, <name>, is in another file, which AXIOM can't use yet.` Files are found by their name in the cabinet, which is `File.File`.

`MSCF`, version 1.3; folders, files, then blocks of at most 32 KB. Ways of packing: 0 none, 1 MSZIP, 3 LZX with a window of 2^15 to 2^21 (bits 8 to 12); 2 (Quantum) is unknown. PuTTY has 1, 7-Zip 3 with 2^21. A cabinet that goes on in another is unknown. A block's sum is checked when it isn't 0.

```rust
/// Blocks that begin with `CK`, each packed by itself but able to copy from the 32 KB before it.
pub fn mszip(blocks: &[(&[u8], usize)], limit: usize) -> Out
pub fn lzx(blocks: &[(&[u8], usize)], window: u32, limit: usize) -> Out
```

`inflate` and `Codes` in `squeeze.rs` serve both. Limits are as for the others there: nothing is unpacked beyond what `File.FileSize` adds up to, and a cabinet that says otherwise is damaged.

### What would run

Steps of `CustomAction` that stand in `InstallExecuteSequence`, whose condition isn't plainly false, and whose kind (the lower 6 bits) isn't 19, 35 or 51 are code: libraries, programs, scripts. They are counted and named. Those in the sequences for windows aren't: no window is shown. PuTTY has two, both of that sort; 7-Zip has none.

Left out and named in the same way, by count: services (`ServiceInstall`), drivers, ODBC, fonts, libraries that register themselves (`SelfReg`), variables (`Environment`), and until stage 4 `Registry`.

### What a person sees

`unpack putty.msi`, or a double-click:

```
PuTTY release 0.83 (64-bit), from Simon Tatham. AXIOM didn't check who made it.
10 files added to /Program Files/PuTTY.
Left out: 12 settings in the registry, 1 variable. It may miss them.
It brought these programs: PuTTY, Pageant, PSFTP, PuTTYgen. They are in the menu.
```

With a step that is code the third line says first: `1 step that runs its own program was left out, so it may not work.`

`--list` shows folders and files as for `.deb`, and then the same "Left out" line. `--to` places the tree below the folder.

### The record, the menu, and taking out

- The name for the record: `ProductName`, each run of letters that `named` doesn't take as one `-`, none at the ends, at most 100 long. `ProductVersion` is the version.
- Beside `<name>.files` lies `<name>.msi` with `ProductCode` and `UpgradeCode`, one line each. A package with the same `UpgradeCode` under any name: the sentence of today, `... is already here. To take it out first: unpack --remove <name>`. Both files go together.
- **The menu:** for each row of `Shortcut` under `ProgramMenuFolder` or `DesktopFolder` whose target is a placed `.exe` and that has no arguments, a link `/programs/<its name>.exe`, once for each target. `Target` is `[#file]` or `[Folder]name`. The menu lists what is in `/programs`, `identify` follows the link, and `winrun` finds its folder by the real path. The links are in the record. A name that is there already gets none.
- `programs` takes those links for this kind, not its own four folders. With one, it is started; with more, they are named.

## Stages

1. **The reader:** compound file, tables, conditions, `--list`. In `tests/msi.rs` only, and then in `unpack`.
2. **Cabinets:** `mszip`, then `lzx`; `--to`.
3. **Placing, the menu, taking out,** and the new answer of `identify`.
4. **Registry rows,** into the store of 31, and out again with the package.

## Done when

- The packages of 7-Zip 25.01 and PuTTY 0.83 (sums below) are opened by a double-click, `7zFM.exe` and `putty.exe` are in the menu, and after `unpack --remove` a list of all files is as before. What the programs then can do is in `docs/STATUS.md`, whatever it is.

```
e7eb0b7ed5efa4e087b7b17f191797f7af5b7f442d1290c66f3a21777005ef57  7z2501-x64.msi
aa8e5036d973688f1e8622fbe9ab22e037346e0def0197bf5e7cdf37da4e223d  putty-64bit-0.83-installer.msi
```

## Tests

`tests/msi.rs`, without QEMU:

- Packages made by the test, `msi_of(tables, files)` with MSZIP by stored blocks: so that each lie is one changed value.
- **Lies,** each refused or left out as written above: a chain in a circle; a stream longer than the file; a column of a type that doesn't exist; a text's number past the end; a folder that is its own upper one; `..\..\axiom\kernel` as a file's name; a folder `/axiom`; a cabinet with more bytes than `FileSize` says; a file in the table and not in the cabinet; 65 brackets; two names that differ in capitals. Then `a_harmful_package_does_nothing` in `tests/axiom.rs` with three of them.
- 200,000 damaged copies: no panic, and never more memory than the limit.
- Against others' tools, when they are there: `msiinfo` and `msiextract` for the tables and files, `cabextract` for both ways of packing, on packages made with `wixl` and `gcab`. Ubuntu's packages are `msitools`, `wixl`, `gcab` and `cabextract`; GitHub installs them. None is on the reference computer, so here these print `SKIPPED`.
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
- "Microsoft Cabinet Format" and "[MS-PATCH]" for LZX; "[MS-MCI]" for MSZIP.
- How tables are stored isn't published by Microsoft. What stands above was checked on the two packages. msitools' and Wine's source (LGPL) may not be copied or followed line by line.
