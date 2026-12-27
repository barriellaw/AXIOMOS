# 54. Backup, restore and reset

**Status:** Not built.
**Needs first:** 40, 49; 38 for a stick or outside disk, 44 for a network folder, 63 to
run by itself.
**Needed by:** 78. 55 for moving in from another AXIOM.

## Why

Spec 36 keeps copies of the save disk on the Linux computer around AXIOM. On a real PC there is no
computer around it. Snapshots (40) bring back a file deleted by mistake, but live on the same disk
and die with it.

## In scope

- Copies of a person's files to an outside disk, a network folder or a server, by themselves,
  encrypted.
- Bringing back one file, or a whole computer.
- Starting afresh without losing files; wiping a computer before it is sold.

## Out of scope

- AXIOM's own cloud. Keeping two computers the same all the time: 71. Backups of whole companies: 61
  sets the rules, this does the work.

## Design

**Pieces named by what is in them.** Files are cut where their contents say so, each piece is
stored once, encrypted. A second backup only adds what is new, a renamed film costs nothing, and
any backup can be deleted without the others.

**The place isn't trusted.** Whoever runs the server or finds the disk sees sizes and times, no
names and no contents.

**A backup that was never restored isn't one.** AXIOM tries by itself: each week it reads back
some files and compares.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/backup/` | **new**. The format: `pieces.rs`, `store.rs`, `mod.rs`. No windows, usable from `src/` |
| `system/userland/src/bin/backup.rs` | **new**. `/axiom/backup`, command and service |
| `system/kernel/src/desktop.rs` | "Earlier versions" in Files; the page in Settings |
| `system/recovery/` | **new**. What the recovery partition starts: bring back, start afresh, wipe, a terminal |
| `tests/backup.rs` | **new**. The format, without QEMU |

## Contracts

- **What:** the person's home and their apps' folders and list, from a snapshot, so that nothing
  changes meanwhile. Not caches, not what an app marks as "can be made again". Settings lists what
  is left out and why.
- **Format,** version 1, written down in full in `docs/BACKUP_FORMAT.md` so that someone without
  AXIOM can read their files: pieces of 256 KB to 4 MB; names are keyed sums; packs of about 16
  MB; lists of files as pieces too; one small signed file for each backup.
- **Key:** random, wrapped by the backup's own password and by the recovery key (52). `If you
  forget this password and lose the recovery key, nobody can open this backup.`
- **Places:** a folder on any disk; SFTP; a store that speaks the S3 interface; a Windows share
  (60).
- **When:** outside disk: as soon as it is plugged in, at most hourly. Network: daily, on the
  charger, not where it costs money. Kept: 24 hours, 30 days, 12 months, then yearly, until the
  place is nine tenths full.
- **Said:** nothing when all is well. After 7 days without one: `Your files haven't been backed up
  since <day>. Plug in <disk name>.` Set-up offers it once.
- **One file back:** in Files, right button, `Earlier versions`: a list with dates, from snapshots
  and backups together, a look before choosing, and the old one is put beside the new one.
- **Whole computer:** set-up and recovery ask `Do you have a backup?` People, files, settings and
  list of apps come back; apps are fetched anew. The permissions (51) are asked again.
- **Reset:** `Start afresh, keep my files` puts the system and settings as new. What 51's list "What runs later, or
  lets someone in" names isn't left in place but goes to a folder `Set aside` (78). Fingers in the reader
  (77) are deleted by both. `Erase everything`
  wipes the key slots (52), then the start of the disk: `This can't be undone. Everything on this
  computer will be gone, for everyone who uses it.` Type the word ERASE.
- **Against programs that encrypt files for ransom:** apps can't reach backups or remove
  snapshots; and if more than a third of a person's files change in an hour, older backups are
  kept until the person has answered: `Many of your files changed at once. Was that you?`

## Stages

1. **The format,** to a folder; back again; compare.
2. **Outside disk, by itself.**
3. **Earlier versions** in Files.
4. **Recovery:** a whole computer back.
5. **SFTP and S3.**
6. **Reset and erase.**
7. **Reading back each week.** The question about many changes.

## Done when

- The reference PC is erased and brought back from an outside disk; every file, time and right is
  equal.
- A Python script of under 300 lines, written from `docs/BACKUP_FORMAT.md` by someone else, gets
  the files out on Linux.

## Tests

- `tests/backup.rs`: a pretend place that loses, repeats and damages files; stopped at every
  write; two computers writing to one place.
- `comes_back`: back up in one QEMU, bring back in another, compare all.
- Pieces changed, swapped and left out by whoever runs the place: noticed, and named.
- `attack`: an app that tries to read the place's password, or delete.

## Open questions

- Where a beginner without a disk puts it? Default: set-up says that a disk of twice the size of
  their files is needed; AXIOM runs no servers.
- Photos on two computers? Default: not here; that is 71. The same files in two places aren't a
  backup: a mistake reaches both.

## Documents to write from

- FastCDC (Xia and others, 2016), for cutting by contents.
- The restic project's published design document, for what such a format must think of. The format
  here is AXIOM's own.
- NIST SP 800-88 revision 1 (wiping).
