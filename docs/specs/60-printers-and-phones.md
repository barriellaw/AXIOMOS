# 60. Printers, scanners, USB sticks and phones

**Status:** Not built.
**Needs first:** 38, 44, 51.
**Needed by:** none.

## Why

The first thing many people do with a computer besides the web is print a form, scan a letter or
copy photos from a phone. None of it is possible: AXIOM has no printing, reads one file format of
its own, and drops a stick's files on the floor.

## In scope

- Printing to and scanning from printers that need no driver of their own.
- Sticks, cards and disks in the formats people have.
- Photos and files from Android phones, iPhones and cameras.
- Windows shares.

## Out of scope

- Printers that only work with their maker's driver. The page says so and names what to look for
  (`AirPrint`, `IPP Everywhere`, `Mopria`).
- Writing NTFS: `docs/ROADMAP.md`, "Deferred". Syncing a phone, messages, calls. Fax.

## Design

**Only what every new device understands.** Since about 2013 most printers accept IPP with plain
picture formats. One path for all, over the network or USB, instead of thousands of drivers.

**Foreign disks are read by programs, not by the kernel.** A stick from a stranger can hold a file
system made to break its reader. A program that fails closes; a kernel that fails takes
everything. The kernel gets one small door: a folder whose files are answered by a program.

**"Safe to pull out" by default.** Sticks are written through at once; it is slower and nobody
loses a file by pulling.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/print.rs` | **new**. Finding, the queue, IPP, scanning |
| `system/userland/src/bin/volume/` | **new**. FAT32, exFAT, ext4 (read), NTFS (read, from 55), CD |
| `system/kernel/src/served.rs` | **new**. A folder answered by a program, as FUSE does on Linux |
| `system/userland/src/bin/phone.rs` | **new**. MTP and PTP |
| `system/userland/src/bin/share.rs` | **new**. SMB 3 |
| `system/kernel/src/desktop.rs` | Devices in Files, with a button to take them out |
| `tests/volumes.rs`, `tests/printing.rs` | **new**. Without QEMU |

## Contracts

- **A stick arrives:** a notice, `<name>: 32 GB.` `Open`. Nothing on it is ever started by itself.
  It appears in Files and at `/media/<person>/<name>`. Programs on it ask as downloads do (57).
- **A folder answered by a program** speaks the FUSE protocol, version 7.31, over `/dev/fuse`, so
  that Linux's own such programs work as well. Every wait has a limit of 30 seconds, then error 5.
  Its files never have setuid, devices, or an owner other than the person.
- **Not clean, or damaged:** opened for reading only: `<name> wasn't taken out safely last time.
  You can read it. Repair it?`
- **Formatting:** exFAT for sticks, FAT32 up to 32 GB if the person asks for "old devices". Type
  the word ERASE.
- **Printers** are found by mDNS (`_ipps._tcp`, `_ipp._tcp`, `_uscan._tcp`) with the permission
  `local-network`, and over USB (class 7, IPP over USB). By hand: an address.
- **Pages** go as PWG Raster or `image/urf`, as the printer says, or PDF where it takes it.
  Colours, both sides, size, number, which pages. The window shows how it will look. AXIOM's own
  programs draw through the kit; Linux programs find a CUPS socket (`/run/cups/cups.sock`) that
  knows the few requests they send.
- **Trouble,** in words: `The printer is out of paper.` `The printer isn't answering. Is it on?` A
  job waits a day and can be stopped at once. Nothing printed is kept.
- **Scanning:** eSCL: one page or from the feeder, to PDF or JPEG, colour or grey, 75 to 600 dots.
- **Phones:** Android by MTP; the phone must say yes itself: `Unlock your phone and choose "File
  transfer".` iPhones and cameras: photos by PTP. `Copy new photos` remembers by name, size and
  date what came before, and never deletes from a phone.
- **Windows shares:** SMB 3.0 and up with encryption and signing. Version 1 never: `This device
  uses an old and unsafe way of sharing files.` Passwords in the keeper (49).

## Stages

1. **FUSE's door,** with a program from Linux (`sshfs` or `fuse2fs`).
2. **exFAT and FAT32,** in Files, in and out.
3. **ext4 and NTFS,** reading.
4. **Printing** over the network, first to a printer that is a program (`ippeveprinter` from CUPS
   on this computer).
5. **CUPS socket:** Brave and LibreOffice print.
6. **Scanning. IPP over USB.**
7. **Phones and cameras.**
8. **Windows shares.**

## Done when

- Gate 2's check on the reference PC: print and scan with three makes of printer, one stick from
  Windows and one from a Mac, photos from one Android phone and one iPhone. `docs/STATUS.md` names
  each.

## Tests

- `tests/volumes.rs`: pictures made with `mkfs.exfat`, `mkfs.vfat`, `mkfs.ext4`; each field
  damaged; what AXIOM writes is checked with `fsck.exfat` and `fsck.vfat`.
- `tests/printing.rs`: pages drawn, compared dot for dot; answers from a pretend printer that
  lies.
- Phones: a recorded conversation, and QEMU's `usb-mtp`.
- `attack`: a FUSE program that never answers, answers for another's request, says a file is 2^63
  long, or removes itself while in use.

## Open questions

- Printers from before 2013? Default: a note on how to share them from another computer; look
  again if many people ask.
- `image/urf` is Apple's format without a public description? Default: use PWG Raster, and `urf`
  only if a printer takes nothing else and a published description is found.

## Documents to write from

- PWG 5100.14 (IPP Everywhere 1.1), 5102.4 (PWG Raster); RFC 8010, 8011, 6762, 6763. The eSCL
  specification, mopria.org. "IPP over USB", usb.org.
- Microsoft's published exFAT specification, `[MS-SMB2]`; the ext4 layout pages (kernel.org
  documentation).
- MTP 1.1, usb.org; ISO 15740 (PTP). `man 4 fuse`.
