# 31. A Windows registry that remembers

**Status:** Not built.
**Needs first:** nothing. 05 (built) keeps it.
**Needed by:** 33 (components are looked up here), 114 (stage 4).

## Why

Windows programs keep their settings in the registry, and many read it before they show
anything. AXIOM has none. A small Windows program run on 2026-12-26 got error 5, "access
denied", from `RegCreateKeyExW` for its own key under `HKEY_CURRENT_USER`, and error 2, "not
found", for `Software`, which exists on every Windows computer.

In `winrun/kernel.rs` and `extra.rs` each of the 12 registry functions is one line with a
fixed answer. A program that can't save its settings either forgets them or refuses to start.
The other old way to keep settings, `.ini` files through `GetPrivateProfileStringW`, isn't
there at all.

## In scope

- The registry functions, on a store kept in files.
- The few keys Windows itself always has and programs look for.
- `.ini` files. A small `reg` command.

## Out of scope

- Real registry files (`NTUSER.DAT`). Security on keys. Another computer's registry.
- Separate 32-bit and 64-bit views. Spec 08 brings the need. Accept the flags and ignore them.
- Following Windows' own services and devices.

## Design

**Each top-level part is one text file**, close to the form of Windows' own `.reg` files. It can be
read and mended in Notes, and `reg export` has little to change. One file for each key was turned
down: programs make thousands of keys, and names hold characters a path can't.

**Changes are added to the end of the file.** A program that writes 50 values shouldn't write
the whole file 50 times, and a cut-off last line loses one value, not all. When the file is
over twice what it needs, it is written anew beside the old one and renamed over it.

**Programs share the file under a lock.** Each keeps the registry in memory with the length it
has read. Before a read it checks the file's length and time and reads what is new; to write
it takes the lock, reads what is new, and adds. That needs `flock` to be true (spec 23). Until
then two programs writing at the same moment can lose one's change; say so in the code.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/winrun/reg.rs` | **new**. The Windows functions, and handles |
| `system/userland/src/hive.rs` | **new**. The store: reading, writing, the tree. No Windows types |
| `system/userland/src/bin/winrun/ini.rs` | **new**. `GetPrivateProfile*`, `WritePrivateProfile*` |
| `system/userland/src/bin/winrun/kernel.rs`, `extra.rs` | The fixed answers go |
| `system/userland/src/bin/reg.rs` | **new**. The command; put at `/bin/reg` by `build.rs` |
| `tests/hive.rs` | **new**. Includes `hive.rs` by `#[path]` |

## Contracts

### Where things are

| Key | File |
|---|---|
| `HKEY_CURRENT_USER` (`0x80000001`) | `/home/.windows/user.reg` |
| `HKEY_LOCAL_MACHINE` (`0x80000002`) | `/home/.windows/machine.reg` |
| `HKEY_USERS` (`0x80000003`) | `.DEFAULT` and the user's number both lead to the user's file |
| `HKEY_CLASSES_ROOT` (`0x80000000`) | Reads `HKCU\Software\Classes`, then `HKLM\Software\Classes`; writes to the second, unless the key is already in the first |
| `HKEY_CURRENT_CONFIG` (`0x80000005`) | `HKLM\System\CurrentControlSet\Hardware Profiles\Current` |

Handles to these arrive sign-extended (`0xFFFFFFFF80000001`); compare the low 32 bits. Other
handles come from `add`, as `Obj::Key(path)` in `HANDLES`, so `CloseHandle` errors don't mix
them up: `RegCloseKey` on a top-level key answers 0.

### The file

```
AXIOM registry 1
[Software\\Probe]
"Size"=dword:00000020
"Name"="text with \"quotes\" and \\ and \n"
@="the unnamed value"
"Raw"=hex:01,02
"List"=hex(7):41,00,00,00
"Size"=-
[-Software\\Probe\\Old]
```

UTF-8. A key line without values after it makes the key. The last two forms take away a value,
and a key with everything in it, as in a `.reg` file. A real `.reg` file differs in its first line
(`Windows Registry Editor Version 5.00`, then an empty line), in being UTF-16, and in writing the
top-level key in front of each name with single `\`. `reg export` and `reg import` convert.

Lines that make no sense are skipped and kept in place until the file is written anew, when they
go to `<file>.lost`. A last line without its end is ignored.

### Rules

- Names keep their capitals but are compared without them, with `char::to_uppercase` for each
  character. A key's name has at most 255 characters, a value's 16,383, one value 1 MB.
- `RegQueryValueExW` with no buffer answers 0 and the length; with one too small 234 and the
  length. Text is given back as it was stored, with a closing zero only if it had one; the `A`
  forms count bytes in the program's code page.
- `RegGetValueW` always closes text, checks the type against its flags (1630 if wrong) and
  fills in `%NAME%` for type 2 unless told not to.
- `RegDeleteKeyW` with keys inside answers 5; `RegDeleteTreeW` takes them all.
- `RegEnumKeyExW` and `RegEnumValueW` go in order of name and answer 259 at the end. A number
  for `RegCreateKeyExW`'s last argument: 1 made, 2 was there.
- `RegNotifyChangeKeyValue`: sets the event when this program itself changes the key. For
  changes by others, check the file's length every second while something waits.
- Also: `RegOpenKeyExA/W`, `RegOpenKeyA/W`, `RegCreateKeyA/W`, `RegSetValueExA/W`,
  `RegSetKeyValueW`, `RegDeleteValueA/W`, `RegDeleteKeyExW`, `RegQueryInfoKeyA/W`,
  `RegQueryValueA/W`, `RegFlushKey` (now `fsync`), `RegOpenCurrentUser`, `SHGetValueW`,
  `SHSetValueW`, `SHDeleteKeyW`.
- On a disk that can't be written: 5, as today, and one line with `AXIOM_TRACE`.

### Always there

Kept in the program, not the file, and a value in the file wins. In
`HKLM\Software\Microsoft\Windows NT\CurrentVersion`: `ProductName`, `CurrentVersion`,
`CurrentBuild`, matching what `RtlGetVersion` in `winrun` says. In
`HKLM\Software\Microsoft\Windows\CurrentVersion`: `ProgramFilesDir`, `CommonFilesDir`. In
`HKCU\...\Explorer\Shell Folders` and `User Shell Folders`: what `SHGetFolderPathW` answers.
`HKCU\Control Panel\Desktop` and `International`: the same values `SystemParametersInfoW` and
`GetLocaleInfoW` give. Don't invent others: a program that finds a key acts on it.

### `.ini` files

`GetPrivateProfileStringW/A`, `IntW/A`, `SectionW/A`, `SectionNamesW/A`,
`WritePrivateProfileStringW/A`, `SectionW/A`, and `GetProfileStringW`. A name without a folder
means `C:\Windows`, which leads to `/home/.windows`. Comments and order stay when one value
changes. UTF-16 files with a mark at the start are read and written as such.

### The command

`reg query KEY [/v NAME] [/s]`, `reg add KEY [/v NAME] [/t TYPE] [/d DATA] [/f]`,
`reg delete KEY [/v NAME] [/f]`, `reg export KEY FILE`, `reg import FILE`. Messages in plain
words: `There is no key called <key>.`

## Stages

1. **`hive.rs` and its host test.**
2. **The functions**, `W` first, `A` through them.
3. **The keys that are always there, `.ini` files.**
4. **The command, `RegNotifyChangeKeyValue`.**

## Done when

- `target/axiom-missing.txt` names no `Reg` function after the whole test run.
- A program not written for AXIOM remembers a setting after a restart. Try Wine's Notepad, which
  asks for `Software\Microsoft\Notepad`; with `AXIOM_TRACE`, log the keys a program opens to see
  what it keeps.
- Cutting `user.reg` at any byte loses at most the last change.

## Tests

- `tests/hive.rs`: the example above; cut at every length; random edits compared with a plain
  map; names that differ only in capitals; 100,000 values under 2 seconds.
- Extend `system/samples/src/bin/hello-windows.rs`, or add a sample `settings`, that writes,
  reads, lists and deletes. `linux_windows_and_dos_programs_run` asserts its lines.
- `files_survive_power_off`: the sample writes before, reads after.
- No new system calls, so no `attack` steps.

## Open questions

- **Should `HKLM` be writable?** On Windows it needs an administrator. Default: yes; AXIOM has
  one user and installers expect it.

## Documents to write from

- Microsoft's pages on the registry functions, "Predefined Keys", "Registry Element Size
  Limits" and the `.reg` file format; and on `GetPrivateProfileStringW`.
