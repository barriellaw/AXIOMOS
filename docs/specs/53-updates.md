# 53. Updates that can be undone

**Status:** Not built.
**Needs first:** 39, 40, 44, 49; 63 to look for updates by itself.
**Needed by:** 55, 61, 62, 78, 81, 82.

## Why

A flaw found in AXIOM can only be fixed by building it again. Nobody but its author does that. And
updates are what people fear most: the one that breaks the computer the morning it is needed.

## In scope

- Getting, checking and installing a new version of AXIOM while it is in use.
- Going back by itself when the new one doesn't work, and by hand when it works badly.
- Telling people what changed.
- New microcode for the processor, and new firmware for the PC itself (stages 7 and 8).

## Out of scope

- Apps: 56. Who signs and how often: 62. The firmware of docks, disks and other devices:
  `docs/ROADMAP.md`, "Deferred".

## Design

**Two copies of the system.** The running one is never touched. The new version goes to the other;
the next start tries it. If it doesn't prove itself, the start after that takes the old one. Files
are on their own part of the disk and stay as they are.

Replacing files one by one, as Linux distributions do, was turned down: it can stop halfway, and no
two computers end up the same.

**A version says when it is good.** Not "it started" but "someone signed in and the desktop, disk
and network worked".

**No server that knows people.** Updates are plain files at an address. Everyone gets the same
answer, and a computer decides for itself whether it is its turn.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/update.rs` | **new**. `/axiom/update`: look, fetch, check, write, tell |
| `system/loader/src/main.rs` | Chooses the copy, counts tries |
| `system/kernel/src/sys.rs` | `0xA017` `SYSTEM_COPY` |
| `system/copies.rs` | **new**. The small record of copies, shared by loader, kernel and `src/` |
| `src/release.rs` | **new**. `cargo run -- --release FOLDER`: makes the files below |
| `system/microcode/` | **new**. Intel's and AMD's files as they publish them, with their licences |
| `system/userland/src/bin/firmware.rs` | **new**. `/axiom/firmware`: reads the list, checks, hands over |
| `docs/RELEASES.md` | **new**. How a release is made, step by step |

## Contracts

- **The record,** on the start partition, twice, with a sum: for each copy its version, when it was
  put in (a number that rises by one), `tries` left (0 to 3), `good` (yes or no). The loader takes
  the one installed last that is good or has tries left, takes one try off before starting it, and
  else the other. Neither: recovery. Beside them one byte for 78: 1 offline, 2 programs are held.
  **While AXIOM runs only the kernel writes the record;** `/axiom/update` asks for its part by op 3.
  The loader changes `tries` and nothing else.
- **The loader is outside both copies, so it has its own two:** `EFI/AXIOM/a.efi` and `b.efi` on
  the start partition, each with a start entry in the firmware. A new loader is written over the
  one not in use, flushed, read back, and tried once with the firmware's `BootNext`. If that start
  is found good, `BootOrder` puts it first; if not, the next start has the old one again by itself.
  `EFI/BOOT/BOOTX64.EFI`, which some firmware insists on, is replaced last. A new loader must be
  able to start the older system copy, and is only sent when it changed.
- `SYSTEM_COPY(op, version)` (`0xA017`): 0 state, 1 "this one is good", 2 "start the other one next",
  3 "the other one is now `version`, with 3 tries". 1 and 2 only from user 0, 3 only from
  `/axiom/update`.
- **Good** is said by `/axiom/update` when, within 10 minutes, someone has signed in, or the
  welcome screen has been up for 2 minutes; files can be written; and no service of AXIOM's was
  given up. Jobs don't count (63: those with a next time): a backup also fails when its disk is away.
- **At the address:** `latest` (signed, purpose 1): version, date, the oldest version still
  allowed, size, sum, words for people, share of computers in percent. Then the image, whole, and
  differences from the last three versions in 4 KB pieces.
- With 82, new lists of keys are fetched before `latest`, which names the number of the newest as a
  hint, is signed by as many keys as that list asks for, and "oldest allowed" is taken over only
  from a version that was installed and found good.
- **Never backwards** by an attacker: a version older than "oldest allowed" isn't started, and one
  older than the running one isn't taken, except by the person in recovery with the password, and when a
  key that signed the running one is `gone` (82). A `latest` older than 30 days:
  `AXIOM hasn't heard about updates since <date>.`
- **Share:** each computer picks a number from 0 to 99 by itself for each version, tells nobody,
  and waits until the share is above it. Security fixes start at 100.
- What was fetched and the newest `latest` lie in `/var/lib/axiom/keep/update/`: a station (81) throws
  away all else in `/var`.
- **When:** fetched at once unless the network costs money or the battery is under 30%. Installed in
  the background with little effort. Started at the next restart that happens anyway. After 7 days:
  `An update is ready. Restart when it suits you. It takes about a minute.` **AXIOM never restarts a
  computer on its own while someone is signed in,** but for a station (81), which restarts after
  each use. For a hole that is being used by attackers, the message is red and comes daily.
- **After it:** one notice, `AXIOM was updated to <version>.` with `What changed`. After going
  back:
  `The update to <version> didn't work on this computer, so the version you had is back. Your files are as they were.`
- **Going back by hand:** Settings, 30 days long. File formats: a new version must not write a form
  the previous one can't read until it has been good for 30 days.
- **Without a network:** `update from <file or stick>`.

### Microcode

A processor's own mistakes, some of them holes, are fixed by a file its maker publishes. The PC's
firmware often brings an old one.

- The files are part of a system copy, unchanged, so they are signed, tried and undone with it. The
  loader picks the one whose processor numbers match and loads it **before the kernel starts**; 41
  does the same on each further processor before it takes work, and 43 on every processor when
  waking from S3, before anything else runs: the processor forgets it while asleep. Never at
  another time: loading it under running programs is known to be unsafe, and Linux turned that off
  by default.
- Loaded only if newer than what is there, and read back. Not taken: go on, one line in the log.
- `hardware` (37) shows the number before and after. In a virtual computer: nothing is tried.
- Both makers let their files be passed on unchanged. AMD's text was read on 2026-12-26; Intel's
  wasn't. **Read both before the first file is added.**

### The PC's firmware

- From the Linux Vendor Firmware Service, where PC makers publish. **Its terms for others who fetch
  from it aren't confirmed; ask them first.** The whole list is fetched, as with apps (56), so
  nobody learns which PC asks, and only when the person presses `Look for firmware`: it isn't among
  what 44 lets AXIOM ask for by itself.
- The maker's file, taken out of its `.cab`, goes to `EFI/UpdateCapsule/` on the start partition,
  and bit 2 (`FILE_CAPSULE_DELIVERY_SUPPORTED`) is set in the variable `OsIndications`; without it
  the file is ignored. The firmware checks its signature and installs it at the next start. Where
  `OsIndicationsSupported` lacks that bit, the loader hands the file to `UpdateCapsule()` instead.
  Check both in the UEFI specification, 8.5, before writing it. AXIOM never writes to the PC's
  chips itself. The table `ESRT` lists the parts, their versions and how the last try ended.
- **Never by itself.**
  `Lenovo has new firmware for this computer. It fixes 3 security holes. The computer restarts and may look dead for up to 10 minutes. Don't turn it off.`
  Only with the charger in, the battery above 50%, and a recovery key at hand if the disk is locked
  by the chip (52), since new firmware changes what the chip sees.
- AXIOM can't undo this one, and says so: `This can't be undone from AXIOM.`

## Stages

1. **The record and the loader,** in QEMU, with copies written by hand.
2. **`--release` and `update from <file>`.**
3. **Good, tries, going back.**
4. **From an address,** with differences.
5. **Messages, Settings, share.**
6. **Practice on the reference PC:** ten updates in a row, two of them broken on purpose.
7. **Microcode.** Can start without the rest: the loader, one file, `hardware`.
8. **Firmware,** after asking the service. One update on the reference PC, by the owner.

## Done when

- A version that can't start, one that starts without a desktop, and one that can't write files are
  each undone by themselves.
- The power cut at any moment of an update leaves a computer that starts.
- An image with one changed byte, a wrong purpose, an old date or another product's signature is
  refused.

## Tests

- `a_bad_update_goes_away`: three broken builds, made by the test.
- Power cuts at every write to the record and the copy.
- A pretend server that answers slowly, wrongly, endlessly, with an old `latest`.
- Microcode: choosing the file is a function without firmware calls, tested on the host with cut
  and damaged files. QEMU's processors take none, so the loading itself is by hand only.
- `attack`: `SYSTEM_COPY` from an app and from user 1000.
- **On the reference PC, by hand. Not run yet.** Stage 6.

## Open questions

- Where are the files kept? Default: GitHub's releases of this repository. It sees addresses of
  computers that ask, as any server does; Settings says so.
- Updates off altogether? Default: allowed, with `This computer isn't getting security fixes.` in
  Settings.

## Documents to write from

- The Update Framework (TUF) specification, for the attacks to think of.
- UEFI Specification 2.10 on start options, on capsules from the disk and on `ESRT`. The LVFS and
  `fwupd` documentation.
- Intel Software Developer's Manual, volume 3, on microcode updates; AMD's own notes for its files.
- `docs/specs/36-saved-files-and-sharing.md`, `save-build.sh` and `src/iso.rs`.
