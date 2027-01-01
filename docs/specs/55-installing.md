# 55. Installing, first start and moving in

**Status:** Not built.
**Needs first:** 35, 50, 52, 53; 46, stage 8 for the apps that come with it.
**Needed by:** none.

## Why

Installing is `disks install` in a terminal (39). The people AXIOM wants next have never installed
an operating system. They have a PC with Windows on it, their life in its folders, and one
evening.

## In scope

- Trying AXIOM from a stick without changing the computer.
- Installing instead of, or beside, Windows.
- The first start: language, network, account, backup.
- Bringing files and browser settings over.
- **"Will my programs work?"**, answered before anything is changed.

## Out of scope

- Macs. Changing a Windows partition that is encrypted with BitLocker. Installing on 500
  computers: 61.
- A program for Windows that makes the stick: see open questions.

## Design

**Try first.** The stick starts a full AXIOM. `Install` is one icon on it. What the person set up
while trying comes along.

**Few questions, one on each page, each with a good answer already chosen,** and `Back` always
works. Nothing is written until the last page, which says in one sentence what will happen.

**Windows is never made smaller by AXIOM.** Changing NTFS is a project of its own, and a mistake
loses everything. Windows can make itself smaller; AXIOM shows how, in steps with pictures, and
then uses the free space.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/setup.rs` | **new**. The installer and the first start, with spec 35's kit |
| `system/userland/src/bin/move-in.rs` | **new**. Files and browser settings from another system |
| `system/userland/src/ntfs.rs` | **new**. Reading NTFS. No writing, anywhere in it |
| `system/userland/src/regf.rs` | **new**. Reading Windows' own registry files. No writing |
| `apps/known.toml` | **new**. Windows programs people have, and what to say about each |
| `system/kernel/src/desktop.rs` | `Install AXIOM` on a stick |
| `docs/INSTALL.md` | **new**. For people: with pictures, in plain words |

## Contracts

### The pages

| Page | Asks | Chosen already |
|---|---|---|
| 1 | Language, keyboard, with a field to try it | From the PC's firmware, else English |
| 2 | Help with seeing, hearing or using the keyboard (58) | Off; one key turns the voice on from the very first picture |
| 3 | `Try AXIOM` or `Install it` | None |
| 4 | Network | Wired, if there |
| 5 | Which disk, and `Erase it` or `Keep Windows and use the free space` | Keep, if there is room |
| 6 | Your name and password | None |
| 7 | The recovery key (52) | |
| 8 | `Ready. AXIOM will <erase everything on Samsung 512 GB, including Windows and all files on it>.` | The button says what it does: `Erase and install` |

- After the system is copied, the apps that come with it are copied to `/apps` on Files. In the full image they lie unpacked under `/apps/` (46).
- Then a bar with true progress and `<n> minutes left` once it can be known. The stick may come
  out when the page says so.
- **Checks before page 8:** charger in or battery above 50%; disk healthy (39); at least 40 GB;
  the hardware AXIOM needs (37), with a list in plain words of what won't work on this PC: `Wi-Fi
  won't work on this computer yet. You can go online with a cable.`
- **Erasing** also needs a tick: `I have copies of everything I want to keep.` If files were
  found: `There are about 41,000 files on this disk, the newest from yesterday.`
- **Beside Windows:** its start entry stays. AXIOM's own list at start shows both for 5 seconds.
  Clock: Windows keeps local time in the PC's clock, and AXIOM leaves it so: `pc-clock local` (97).
- **BitLocker or a Windows that is only asleep:** seen by their marks. `Windows on this disk is
  locked or only asleep. Start Windows, turn it off fully, and come back.`

### Will my programs work?

The commonest reason to go back is one program that doesn't run. So it is asked first. On the stick's
desktop, and as a button on page 5: `Look at the programs on this computer`.

- Reads, and only reads, the Windows disk: the lists under `Uninstall` in the registry files
  `SOFTWARE` and each person's `NTUSER.DAT`, and the Start menu's folders. An encrypted disk: the
  BitLocker sentence below, and a field to type program names in.
- Compares with `apps/known.toml` and the store's list (56), both **on the stick**. Nothing is sent.
- Four groups, in this order:

  | Group | Means |
  |---|---|
  | `Works in AXIOM` | The app or the Windows program itself was tried: version, date |
  | `Use this instead` | Another app opens the same files; says which files were tried |
  | `Doesn't work` | Tried and failed, or known to need what AXIOM lacks. From 68 on: `It works in a Windows window` |
  | `Nobody has tried it` | Everything else. **Never a guess** |

- On top one sentence: `Of your 34 programs, 12 work, 9 have a good replacement, 3 don't work, and
  nobody has tried 10.` Helpers of drivers and Windows' own parts are left out, behind `Show all`.
- `Save this list` puts it on the stick, to ask someone. If anything is under `Doesn't work`, page 5
  has `Keep Windows` chosen.
- A line in `known.toml`: the name as Windows lists it, with `*` allowed at the end, the group, the
  version tried, the date, the AXIOM version, a sentence. A line without a date is refused by
  `tests/apps.rs` (46).

### First start

The desktop, with a small window: `Welcome, <name>.` Three things, each can be left out: bring
your files over; set up a backup (54); a two-minute look round. It comes back in Settings, not by
itself. The ArtCraft launcher is in the menu and is **not** opened by itself. Brave is offered in a window of its own until
Brave Software lets it come along ("Get Brave" in 46, built 2027-01-01); that question belongs on this page then, as a fourth thing.

### Moving in

- **From Windows on the same computer or an outside disk:** the people found there, each with
  their folders and sizes, ticked. Copied, never moved. Names Windows allows and Linux programs
  don't mind stay. A report at the end names each file that wasn't copied and why.
- **Browser:** bookmarks from Firefox, Chrome, Edge and Brave files, given to Brave to import.
  Passwords can't be read from another system's locked store: `Your passwords stay in your old
  browser. Here is how to bring them.`
- **From an AXIOM backup:** 54.
- **Leaving again:** the same tool copies everything to an outside disk in ordinary folders. That
  is promise 5 in `docs/MAIN_OS.md`.

## Stages

1. **Try and install on an empty disk** in QEMU, with the pages.
2. **First start.**
3. **Beside Windows.** Tested with a disk picture the owner makes from their own Windows; it is
   never committed.
4. **NTFS reading, moving in, and "Will my programs work?"**
5. **The reference PC.**
6. **Five people** who have never done it, on the reference PC, without help. Watch, say nothing,
   write down where they stop. Change, repeat with five others.

## Done when

- Gate 2's check: at least four of five finish within 30 minutes.
- After installing beside Windows, Windows starts and its files are the same.
- For ten Windows PCs of different people, every program they name as important is in the list, in
  the right group.

## Tests

- `install_and_start`: every page through QEMU's keyboard, then a start from the disk alone. Again
  with the mouse, and once with the voice on.
- Power cut at every write after page 8: the computer starts AXIOM, or Windows, or the stick's
  page that says `Installing was interrupted. Start again?`
- NTFS pictures made with `mkntfs` on this computer: small, large, broken in every field, deep
  folders.
- `regf.rs` on the host: files made for the test, cut at 200 places, lists that lead in a circle,
  lengths that lie.
- `attack`: an NTFS file name with `/`, `..` and zeros in it.

## Open questions

- Making the stick from Windows? Default: `docs/INSTALL.md` explains it with a known free tool. A
  page of our own comes with 62.
- Ask for the time zone? Default: no, choose by language and network time, show it, and let it be
  changed (14).

## Documents to write from

- UEFI Specification 2.10 on start entries. Microsoft's public pages on fast startup and on
  shrinking a volume.
- The published notes on NTFS's layout (Russon and Fledel, "NTFS Documentation").
- GOV.UK Service Manual, "one thing per page".
