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

- After the system is copied, the apps that come with it (46) are unpacked to `/apps` on Files.
- Then a bar with true progress and `<n> minutes left` once it can be known. The stick may come
  out when the page says so.
- **Checks before page 8:** charger in or battery above 50%; disk healthy (39); at least 40 GB;
  the hardware AXIOM needs (37), with a list in plain words of what won't work on this PC: `Wi-Fi
  won't work on this computer yet. You can go online with a cable.`
- **Erasing** also needs a tick: `I have copies of everything I want to keep.` If files were
  found: `There are about 41,000 files on this disk, the newest from yesterday.`
- **Beside Windows:** its start entry stays. AXIOM's own list at start shows both for 5 seconds.
  Clock: Windows keeps local time in the PC's clock, and AXIOM notices and leaves it so.
- **BitLocker or a Windows that is only asleep:** seen by their marks. `Windows on this disk is
  locked or only asleep. Start Windows, turn it off fully, and come back.`

### First start

The desktop, with a small window: `Welcome, <name>.` Three things, each can be left out: bring
your files over; set up a backup (54); a two-minute look round. It comes back in Settings, not by
itself. Brave and the ArtCraft launcher are in the menu and are **not** opened by themselves.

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
4. **NTFS reading and moving in.**
5. **The reference PC.**
6. **Five people** who have never done it, on the reference PC, without help. Watch, say nothing,
   write down where they stop. Change, repeat with five others.

## Done when

- Gate 2's check: at least four of five finish within 30 minutes.
- After installing beside Windows, Windows starts and its files are the same.

## Tests

- `install_and_start`: every page through QEMU's keyboard, then a start from the disk alone. Again
  with the mouse, and once with the voice on.
- Power cut at every write after page 8: the computer starts AXIOM, or Windows, or the stick's
  page that says `Installing was interrupted. Start again?`
- NTFS pictures made with `mkntfs` on this computer: small, large, broken in every field, deep
  folders.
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
