# 65. More PCs, and other virtual computers

**Status:** Not built.
**Needs first:** nothing for stage 1; 38, 39 and 44, stage 1 for stage 2; 37 to 45 on the reference
PC for stage 4; 41 for stage 5.
**Needed by:** none.

## Why

Decision 12 in `docs/ROADMAP.md` picks one real PC first, and that stays right. But nothing says
what comes second, and two groups are left out today:

- **People who only want a look.** `docs/STATUS.md` names QEMU and nothing else. A techie on
  Windows or a Mac with VirtualBox, VMware or Hyper-V is likelier to try AXIOM there than to empty
  a PC, and it has never been tried. A company tries everything in a virtual computer first.
- **People whose PC isn't a ThinkPad T14 Gen 2 Intel.** Spec 41 leaves out processors with two
  kinds of core, which Intel has sold since its 12th generation. No spec mentions AMD. A main OS
  for "anyone" can't mean one laptop.

And nobody could look up whether their PC works.

## In scope

- Starting and being usable in VirtualBox, VMware Workstation and Fusion, and Hyper-V.
- A second and a third PC, chosen to differ as much as possible: AMD, and Intel with two kinds of
  core.
- A public list of computers that were tried, with dates, and a way for people to add theirs.

## Out of scope

- The drivers themselves, where a spec has them: 38, 39, 42 to 45. This spec says which come next.
- ARM. Macs. Being a host for virtual computers: 68. Guest tools such as shared folders for each
  maker.

## Design

**Standards first, makers second.** NVMe, AHCI, xHCI, `virtio` and the Intel 82574 cover most of
what virtual computers offer. Each maker's own faster devices come only where nothing standard is
there, which is expected for Hyper-V alone.

**A computer is on the list only because someone tried it.** "Should work" isn't a row. Guessing
from the parts inside was turned down: it is how other lists came to be wrong.

**No quirk without a name.** Where one PC needs a special case, it goes in one table with the PC's
name, the reason and a date, never as an `if` in a driver.

## Where it goes

| File | Change |
|---|---|
| `docs/COMPUTERS.md` | **new**. The list, and how to add to it |
| `system/kernel/src/quirks.rs` | **new**. One table: maker and model from the firmware's SMBIOS tables, or a PCI number, and what to do differently |
| `system/kernel/src/ps2.rs` | `vmware`: today it asks for the pointer at start in every computer; fine, but write down where it answers |
| `system/kernel/src/main.rs` | `setting` and `power`: other virtual computers have no `fw_cfg` and turn off through ACPI (37) |
| `system/kernel/src/hyperv.rs` | **new**. Stage 3: VMBus, with disk, network, keyboard, pointer and screen on it |
| `system/kernel/src/arch.rs`, `task.rs` | Stage 5: which kind of core this is, and who runs where |
| `src/main.rs` | `cargo run -- --for virtualbox\|vmware\|hyperv FILE`: the disk in the form each opens |
| `tests/machines.rs` | **new**. QEMU dressed as other computers |

## Contracts

### What each virtual computer offers

What we expect; **not confirmed** until stage 1 has written down what `hardware` prints in each.

| | Disk | Network | Keys and pointer | Needs |
|---|---|---|---|---|
| VirtualBox 7.2 | AHCI, NVMe | `virtio-net`, to be chosen. Its Intel cards are older than the 82574 | PS/2, USB | Its EFI switch turned on |
| VMware Workstation, Fusion | NVMe | `e1000e` (82574) | PS/2, and the pointer `ps2::vmware` already speaks | UEFI firmware chosen |
| Hyper-V, generation 2 | On VMBus only | On VMBus only | On VMBus only | Secure Boot off, until 52 |
| Hyper-V, generation 1 | | | | Refused: it has no UEFI. `docs/COMPUTERS.md` says so |

- Files made by `--for`: a fixed `.vdi` or `.vmdk` description beside the raw picture, and a
  `.vhdx` for Hyper-V. No tool of theirs is needed to make them.
- **The time counter** may jump when the host sleeps or moves the computer. Spec 37's check against
  `HPET` or the ACPI timer is used; a jump of more than 2 seconds is taken as a sleep (43), so
  nothing waits for ever.
- A virtual computer copied while running must not repeat random numbers: 49.

### Processors

- **AMD:** the same kernel. What differs is listed in `docs/ARCHITECTURE.md` as it is found: at
  least temperature and speed control (43), the table for shielding memory from devices (`IVRS`
  where Intel has `DMAR`; 52, stage 5), new microcode (53), and which leaks need which cure (51,
  stage 5).
- **Two kinds of core:** CPUID leaf 7 says so in bit 15 of EDX; leaf `0x1A`, asked on each
  processor, gives the kind in bits 31 to 24 of EAX: `0x20` the small kind, `0x40` the large. All
  of them run the same instructions as far as AXIOM may use them: at start, take what **every**
  core offers and tell programs only that.
- **Who runs where:** the program in front goes to a large core; what runs with `idle` or in the
  background (63) to a small one; a program's own wish (call 203) is followed. A large core that is
  free while a small one has a waiting thread takes it. No use of Intel's hints ("Thread Director")
  at first.
- More than 64 processors: the first 64 are used, and `hardware` says so.

### The list

A row in `docs/COMPUTERS.md`: maker, model, year, processor, AXIOM's version, date, who tried it,
and for each of start, keys, touchpad, screen, disk, wired, Wi-Fi, sound, camera, sleep, battery:
`yes`, `no`, `partly: <what>`, `not tried` or `isn't there` (a desktop has no battery). Then a link
to the output of `hardware`, with serial numbers and addresses taken out by `hardware --to-share`.

- **Words for the state of a computer:** `Tried` (one person, one day), `Works` (every line `yes`
  or `isn't there`, 7 days of use, two people; Wi-Fi counts once 44 has built it, and until then
  the row says `no Wi-Fi in AXIOM yet`), `Looked after` (someone tests each release on it; the
  reference PC is one). Only the last may be used on the website without a date beside it.
- Adding one is a change to that file, looked at like any other. **AXIOM never sends it by
  itself.**
- A `Works` that failed in a later version goes back to `partly` the same day.

## Stages

1. **Look:** AXIOM's ISO in each of the three virtual computers, by a person. Write down what
   happens and what `hardware` prints. Nothing is fixed in this stage. QEMU dressed as each goes in
   `tests/machines.rs`.
2. **VirtualBox and VMware** to the desktop, with files kept and network. `--for`.
3. **Hyper-V.**
4. **A second PC, with an AMD processor.** Its checks are those of 37 to 45, by hand.
5. **A third, with two kinds of core.**
6. **The list is open** to others, with `hardware --to-share`.

## Done when

- Someone who has never seen AXIOM gets it to its desktop in VirtualBox from `docs/INSTALL.md` (55)
  within 10 minutes, on Windows.
- Three PCs, from two makers of processors, are `Works` or `Looked after`.
- With two kinds of core, `cargo build` with as many jobs as cores takes at most 1.15 times what
  the same PC needs under Linux.

## Tests

- `tests/machines.rs`: QEMU with only AHCI, `e1000e` and PS/2; with `-cpu EPYC`, and
  `-cpu qemu64,+smep` (37 refuses without SMEP); with no `fw_cfg`. Each starts, writes a file,
  starts again and finds it.
- The two kinds of core can't be had in QEMU. The choice of core is a function without kernel
  types, tested by `#[path]` with made-up lists of cores and threads.
- `attack`: none new; what the firmware says (SMBIOS, `IVRS`) is damaged in every byte in
  `tests/acpi_tables.rs` (37).
- **By hand. Not run yet.** Stages 1 to 5, one row of `docs/COMPUTERS.md` each.

## Open questions

- Which second PC? Default: the AMD computer that is easiest for the owner or a tester to have for
  a month. Only they can say.
- Hyper-V before VirtualBox? Default: no, though companies would like it: it needs five new drivers
  where the others need none, once VirtualBox's network is set to `virtio-net`. `docs/INSTALL.md`
  says how; stage 1 finds out whether AXIOM's driver speaks its kind.

## Documents to write from

- Microsoft, "Hypervisor Top-Level Functional Specification". The Linux documentation's page on
  VMBus describes the idea; don't copy code.
- DMTF DSP0134 (SMBIOS). AMD64 Architecture Programmer's Manual, volumes 2 and 3; AMD I/O
  Virtualization Technology specification.
- Intel Software Developer's Manual, volume 2, `CPUID`, leaves 7 and `1AH`. The numbers above came
  from others' descriptions of it. **Check them there first.**
- VirtualBox's and VMware's manuals, for the devices each offers.
