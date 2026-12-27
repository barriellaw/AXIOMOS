# 52. Encrypted disk and a checked start

**Status:** Not built.
**Needs first:** 39, 40, 49, 50.
**Needed by:** 55, 61, 77, 78.

## Why

`README.md` says that saved files aren't encrypted. Whoever has the disk has the files. And the
loader starts any `/axiom/kernel.elf` it finds, so someone with five minutes alone with a laptop
could change AXIOM to send away the password typed next.

## In scope

- Encrypting all files, with a password, a recovery key, and the PC's security chip.
- A chain of checks from the firmware to the last system file.
- Keeping devices out of memory they weren't given.

## Out of scope

- Someone who takes a running, unlocked computer; changed hardware; the maker of the PC. The page
  says so to people too.
- Hiding that there is anything. Encrypting single files.

## Design

**What it protects from, in one line:** a computer that is off and gets lost or stolen, and changes
made to it while its owner was away.

**Encrypt below the file system, check inside it.** Each 4 KB block is encrypted with AES-XTS. XTS
doesn't notice changes; spec 40's sums do, and they are inside the encryption.

**One key for the disk, wrapped several times.** The key never changes when a password does. Each
way in (password, recovery key, chip) is a small wrapped copy.

**The owner's own Secure Boot keys.** Setting up puts AXIOM's public key in the PC. Microsoft's
signature would make starting easier for strangers, but it goes through "shim", another project's
code, and a yearly review by outsiders. That is an open question for 62.

**The system parts are read-only and checked as they are read,** by a tree of sums whose top is
signed. Checking everything at start would take minutes.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/crypt.rs` | **new**. Encrypts between `blk` and the file system; the key slots |
| `system/seal.rs` | **new**. The header with the slots, and the tree of sums. Shared with `src/` and the loader |
| `system/loader/src/main.rs` | Checks the kernel's signature, writes what it started into the chip |
| `system/kernel/src/tpm.rs` | **new**. The security chip: measure, wrap, unwrap |
| `system/kernel/src/iommu.rs` | **new**. Which device may reach which memory |
| `src/main.rs` | `--sign KEY`; test keys are made fresh each time |
| `tests/seal.rs` | **new**. Damaged headers and trees |

## Contracts

- **Header:** in the 16 MB that spec 40 leaves empty at the start of the files partition, two
  copies. Mark `AXCRYPT1`, version, disk number, 8 slots, sum. A slot: kind (0 empty, 1 password, 2
  recovery, 3 chip, 4 chip and PIN, 5 company, 6 security key with `hmac-secret`, 67), salt,
  Argon2id settings, the disk key sealed with XChaCha20-Poly1305. Wiping a slot overwrites it, both
  copies, and flushes.
- **Disk key:** 64 random bytes, for AES-256-XTS. The block's number is the tweak. Used only for
  this.
- **Each person's key:** 32 random bytes, for their folder and their keeper (49). It is stored
  twice, wrapped: by their password (Argon2id, own salt), and for recovery; and once more for each
  security key (67) or card (77) that may stand in for the password. A new password wraps the same
  key again; nothing is encrypted anew. For recovery, set-up makes an X25519 pair: the public half
  is stored openly, the secret half only wrapped by the recovery key. So a person can be added later
  without the recovery key at hand. **Whoever has the recovery key can open every person's files on
  this computer.** Set-up says so. An administrator alone can't.
- **At start the kernel asks, not the loader:** the system parts aren't encrypted, only signed, so
  the kernel, its keyboards and the reader (58) are there before Files is opened, and no key is
  ever handed over in `BootInfo`. `Password for this computer:` takes the password of any person
  who has a slot, and signs that person in as well. The first account has one. An administrator can
  give one to others, `<name> may start this computer`, while slots are free; that person types
  their password for it. Someone without a slot signs in after another person, or the chip, has
  opened the disk. Changing a password replaces its slot in the same step. Argon2id with 1 GB or
  half the memory, about one second.
- **Recovery key:** 48 digits in 8 groups, each with a check digit. Set-up shows it once:
  `Write this down and keep it away from the computer. It is the only way in if you forget your password. We can't help you without it.`
  It asks for two of the groups before going on.
- **What is measured:** the firmware fills registers 0 to 7 (itself, its settings, the loader in 4,
  Secure Boot in 7). The loader adds the kernel and what it was told to 8, and the top of the tree
  of sums to 9. 61 reports 0, 2, 4, 7, 8 and 9.
- **Chip (TPM 2.0):** releases its copy only if firmware, Secure Boot state and loader are what
  they were, and only with a PIN by default; without one on a station (81). After an
  update, the new values are added before the restart (53). If they don't match:
  `Something about how this computer starts has changed. This can happen after a firmware update. Enter your recovery key.`
- **In memory:** the key is in one page, wiped on turning off, on sleep if the person chose so, and
  on a crash. The kept messages (37) never hold it. A station's layer (81) has a key of its
  own, 32 random bytes made at each start, that is never written anywhere.
- **Tree of sums:** SHA-256 over 4 KB, 128 to a block; the top, the size and the version are signed
  (49, purpose 1). A block that doesn't fit answers 5; if it is one that AXIOM needs:
  `AXIOM's own files were changed or damaged. Starting the other copy.` (53)
- **Secure Boot:** the loader is one signed file, with the `boot` key that the firmware knows
  (X.509, RSA-2048; 82). The loader starts only a system whose tree is signed by AXIOM's working
  keys (49, purpose 1; how many: 82), unless Secure Boot is off, and then it says so on the screen
  for two seconds and in Settings.
- **Techies:** `Settings > Security > Allow my own system` turns the checks off, after the password
  and a warning; the start screen then always says so. Never hidden, never removed.
- **IOMMU:** from the `DMAR` table. Each device reaches only its driver's pages. Thunderbolt
  devices reach nothing until allowed, and never while locked.
- **Already in use:** encrypting a disk that has files goes on while it is used, one region at a
  time, and survives a power cut.

## Stages

1. **The header and encryption,** with a password, in QEMU.
2. **Recovery key, changing the password, wiping a slot.**
3. **The tree of sums and signatures,** Secure Boot in QEMU with OVMF's own key store.
4. **The chip.** QEMU has one with `swtpm`.
5. **IOMMU** in QEMU (`intel-iommu`), then on the reference PC.
6. **Encrypting a disk in use.**
7. **The reference PC,** with its own keys in the firmware.

## Done when

- The disk read in another computer shows nothing but the header. No file name, no size.
- One changed byte in the loader, the kernel or a system file is noticed.
- Copying is at most 10% slower than without.

## Tests

- `nothing_readable`: write known words everywhere, turn off, search the disk file.
- `tests/seal.rs`: each byte of the header and tree changed; both copies damaged in different
  places.
- Power cuts at every write of changing a password and of stage 6: always one way in, never the old
  password after "done".
- `a_changed_kernel_doesnt_start`, with Secure Boot on in OVMF.
- A device that reads all memory: QEMU's `edu` device, with and without the IOMMU.
- `attack`: read the key's page through every way `attack` knows.
- **On the reference PC, by hand. Not run yet.** Keys in the firmware, a firmware update, the chip
  cleared, the disk in another PC.

## Open questions

- Microsoft's signature too? Default: no before gate 3. Until then set-up explains, with a picture
  for the reference PC, how to put AXIOM's key in.
- Encrypted for everyone? Default: yes, unless the person has no password (50).

## Documents to write from

- UEFI Specification 2.10, chapter 32 (Secure Boot). TCG "PC Client Platform Firmware Profile" and
  "TPM 2.0 Library".
- IEEE 1619-2018 (XTS). NIST SP 800-38E. Intel "Virtualization Technology for Directed I/O".
- cryptsetup's "LUKS2 On-Disk Format Specification", for what a header needs; the format here is
  AXIOM's own.
