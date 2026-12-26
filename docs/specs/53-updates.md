# 53. Updates that can be undone

**Status:** Not built.
**Needs first:** 39, 40, 44, 49.
**Needed by:** 55, 61, 62.

## Why

A flaw found in AXIOM can only be fixed by building it again. Nobody but its author does that. And
updates are what people fear most: the one that breaks the computer the morning it is needed.

## In scope

- Getting, checking and installing a new version of AXIOM while it is in use.
- Going back by itself when the new one doesn't work, and by hand when it works badly.
- Telling people what changed.

## Out of scope

- Apps: 56. The PC's own firmware (its maker's tools; look again after gate 2). Who signs and how
  often: 62.

## Design

**Two copies of the system.** The running one is never touched. The new version goes to the other;
the next start tries it. If it doesn't prove itself, the start after that takes the old one. Files
are on their own part of the disk and stay as they are.

Replacing files one by one, as Linux distributions do, was turned down: it can stop halfway, and
no two computers end up the same.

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
| `docs/RELEASES.md` | **new**. How a release is made, step by step |

## Contracts

- **The record,** on the start partition, twice, with a sum: for each copy its version, `tries`
  left (0 to 3), `good` (yes or no). The loader takes the newest that is good or has tries left,
  takes one try off before starting it, and else the other. Neither: recovery.
- **The loader is outside both copies, so it has its own two:** `EFI/AXIOM/a.efi` and `b.efi` on
  the start partition, each with a start entry in the firmware. A new loader is written over the
  one not in use, flushed, read back, and tried once with the firmware's `BootNext`. If that start
  is found good, `BootOrder` puts it first; if not, the next start has the old one again by
  itself. `EFI/BOOT/BOOTX64.EFI`, which some firmware insists on, is replaced last. A new loader
  must be able to start the older system copy, and is only sent when it changed.
- `SYSTEM_COPY(op)` (`0xA017`): 0 state, 1 "this one is good", 2 "start the other one next". 1 and
  2 only from user 0.
- **Good** is said by `/axiom/update` when, within 10 minutes, someone has signed in, or the
  welcome screen has been up for 2 minutes; files can be written; and no service of AXIOM's was
  given up.
- **At the address:** `latest` (signed, purpose 1): version, date, the oldest version still
  allowed, size, sum, words for people, share of computers in percent. Then the image, whole, and
  differences from the last three versions in 4 KB pieces.
- **Never backwards** by an attacker: a version older than "oldest allowed" isn't started, except
  by the person in recovery with the password. A `latest` older than 30 days: `AXIOM hasn't heard
  about updates since <date>.`
- **Share:** each computer picks a number from 0 to 99 by itself for each version, tells nobody,
  and waits until the share is above it. Security fixes start at 100.
- **When:** fetched at once unless the network costs money or the battery is under 30%. Installed
  in the background with little effort. Started at the next restart that happens anyway. After 7
  days: `An update is ready. Restart when it suits you. It takes about a minute.` **AXIOM never
  restarts a computer on its own while someone is signed in.** For a hole that is being used by
  attackers, the message is red and comes daily.
- **After it:** one notice, `AXIOM was updated to <version>.` with `What changed`. After going
  back: `The update to <version> didn't work on this computer, so the version you had is back.
  Your files are as they were.`
- **Going back by hand:** Settings, 30 days long. File formats: a new version must not write a
  form the previous one can't read until it has been good for 30 days.
- **Without a network:** `update from <file or stick>`.

## Stages

1. **The record and the loader,** in QEMU, with copies written by hand.
2. **`--release` and `update from <file>`.**
3. **Good, tries, going back.**
4. **From an address,** with differences.
5. **Messages, Settings, share.**
6. **Practice on the reference PC:** ten updates in a row, two of them broken on purpose.

## Done when

- A version that can't start, one that starts without a desktop, and one that can't write files
  are each undone by themselves.
- The power cut at any moment of an update leaves a computer that starts.
- An image with one changed byte, a wrong purpose, an old date or another product's signature is
  refused.

## Tests

- `a_bad_update_goes_away`: three broken builds, made by the test.
- Power cuts at every write to the record and the copy.
- A pretend server that answers slowly, wrongly, endlessly, with an old `latest`.
- `attack`: `SYSTEM_COPY` from an app and from user 1000.
- **On the reference PC, by hand. Not run yet.** Stage 6.

## Open questions

- Where are the files kept? Default: GitHub's releases of this repository. It sees addresses of
  computers that ask, as any server does; Settings says so.
- Updates off altogether? Default: allowed, with `This computer isn't getting security fixes.` in
  Settings.

## Documents to write from

- The Update Framework (TUF) specification, for the attacks to think of.
- UEFI Specification 2.10 on start options.
- `docs/specs/36-saved-files-and-sharing.md`, `save-build.sh` and `src/iso.rs`.
