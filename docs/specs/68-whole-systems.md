# 68. Another whole system in a window

**Status:** Not built.
**Needs first:** 37, 40, 41, 42, 47; 51 for the question. Not before gate 1 has passed.
**Needed by:** none.

## Why

AXIOM's translators will never run every Windows program. Drivers, `.msi` installers with services,
copy protection and programs that need .NET are out (specs 15, 56, "Deferred" in
`docs/ROADMAP.md`). A company with one such program can't switch, and neither can the person who
needs one tax program a year. **A whole Windows in a window answers all of those at once.** For
techies it is a daily tool. Today it is half a sentence in 47, stage 7, and an open question there
with the default "not before gate 1 has passed", which stays.

## In scope

- The processor's own help for running other systems at full speed, offered to programs as Linux
  offers it.
- An app that makes, starts, stops and shows whole systems, simple enough for one Windows.
- Sharing the clipboard, one folder, sound and the network with it.

## Out of scope

- Windows itself: the person brings their own copy and licence. AXIOM never fetches, includes or
  unlocks one.
- Giving a graphics card to a guest; 3D in it. 84 to 86 are for AXIOM's own programs. Games in a guest: 95 is the better way. Moving a running system to another computer. Macs'
  system.
- A system inside a system inside AXIOM.

## Design

**Offer Linux's `/dev/kvm`, and run QEMU unchanged.** QEMU already knows how to be a PC: firmware,
disks, network, screen. Writing that part ourselves was turned down: it is years of work, and every
mistake in it is a hole from the guest into AXIOM. What AXIOM writes is the kernel's half, which is
small in number of calls and large in care.

**The kernel's rule about interrupts holds.** The guest runs like a program: `task::run_all` enters
it, and it is left at the next tick, just as a program is. Nothing in the kernel runs "beside" it.

**A guest is less trusted than a program.** Its QEMU runs as an app of its own (51), with the disk
file, the shared folder and the network it was given, and nothing else.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/vm/mod.rs` | **new**. `/dev/kvm`, a system, its processors, its memory |
| `system/kernel/src/vm/vmx.rs` | **new**. Intel's side |
| `system/kernel/src/vm/svm.rs` | **new**. AMD's side (65) |
| `system/kernel/src/vm/chip.rs` | **new**. The interrupt controller and timer a guest needs in the kernel for speed |
| `system/kernel/src/mem.rs` | A second set of page tables for each system; `forget` (41) reaches those too |
| `system/kernel/src/task.rs` | A thread that is inside a guest; what is saved on the way in and out |
| `system/kernel/src/sys.rs` | The `ioctl`s below; `eventfd` joined to them |
| `apps/qemu/recipe.toml` | **new**. QEMU, OVMF and a TPM made of software (`swtpm`), from their makers |
| `system/userland/src/bin/systems.rs` | **new**. `/axiom/systems`: the window and the command |
| `tests/systems.rs` | **new**. Ignored unless this computer can nest (`/sys/module/kvm_intel/parameters/nested`) |

## Contracts

### `/dev/kvm`

- Opening it needs `machines` (51), and a processor that offers it with the firmware's switch on.
  Otherwise:
  `This computer's processor can run other systems, but its firmware has that turned off. Look for "Virtualization" in the firmware's settings.`
  or `This computer's processor can't run other systems.`
- `KVM_GET_API_VERSION` answers 12. The calls QEMU needs to start a PC, taken from a trace of QEMU
  on this computer (`strace -e ioctl`) **as the first step of stage 1**, and written here as a
  table with who built each. Expected: create system and processor, memory regions, run, registers
  of each kind, CPUID, MSRs, interrupt chip, `irqfd`, `ioeventfd`, clock. `KVM_CHECK_EXTENSION`
  answers 0 for everything that isn't there. **Never yes to one that isn't done.**
- Second-level page tables are required (EPT, or AMD's NPT). Without them: `ENODEV`.
- **Memory of a guest** is ordinary memory of its QEMU, reached with `mem`'s own checks. A page
  taken from QEMU leaves the second tables first, on every processor, before anyone else gets it.
- **On every way out of a guest,** before any other kernel work: AXIOM's own segment, control and
  MSR values, its extended registers, and the cures 51, stage 5 lists for this processor.
- **Before every way in, as the last step:** clear the first-level cache where L1TF applies. On the
  way out would be too early: what the kernel loads in between could be read.
- A guest that causes an exit the kernel doesn't know: that system stops with
  `KVM_EXIT_INTERNAL_ERROR`, AXIOM goes on.
- The guest sees the processor less what AXIOM can't save for it (for example AVX-512 until 12
  covers it), and never the bits for running systems of its own.
- Limits: 8 systems, 16 processors each, at most 3/4 of the memory for all of them; past that
  `ENOMEM`, before anything is taken.

### `Systems`, the app

- `New`: `Windows from a file or disc`, `Linux`, `Something else`. For Windows it asks for the ISO
  the person has, a name, and shows what it chose: half the processors, a third of the memory
  between 4 and 16 GB, 64 GB of disk that takes only what is used.
- It says once, before the first start:
  `You need your own copy of Windows and a licence for it. A licence covers one installation, on a real or a virtual computer.`
  That is what Microsoft's terms for preinstalled Windows 11 said when we read them. **The terms
  for boxed copies and for companies differ; the page links to Microsoft and doesn't advise.**
- Windows 11 asks for a TPM 2.0 and Secure Boot: `swtpm` and OVMF give both, and the state of that
  TPM is kept with the system's disk and in its backup.
- Kept in `~/Systems/<name>/`: `disk.qcow2`, `system.toml`, `tpm/`. Turning off AXIOM asks the
  guest to turn off and waits 60 seconds:
  `Windows is still shutting down. Wait, or turn it off as if by the switch?`
- `Remember this moment` and `Go back to <time>` use 40's snapshots with the system turned off.
- **Shared:** text on the clipboard when the window is in front; one folder, off at first,
  read-only unless ticked; sound; network through AXIOM's own (the guest can't be reached from
  outside); a USB device picked by hand. The guest's own small tools (`virtio-win`,
  `qemu-guest-agent`) are fetched by recipe and offered as a disc.
- **A Windows program in AXIOM's menu:** `Open in Windows` for a file, and icons picked by the
  person that start the system, then the program. The whole of Windows is still in one window at
  first.
- In a file AXIOM refuses (`exec::identify`), when a system is there:
  `... It may run in your Windows.` `Open it there`.

## Stages

1. **Trace QEMU here, write the table.** Then Intel, one processor: a 200-line test guest prints
   and stops.
2. **QEMU starts Linux** to a prompt, in AXIOM, with `-accel kvm`.
3. **Several processors, the interrupt chip, `irqfd`.** A Linux desktop.
4. **Windows 11** installs and stays up for a day.
5. **`Systems`,** sharing, and AXIOM in AXIOM at full speed, which makes 47's stage 4 quick.
6. **AMD.**
7. **Outside look** at `system/kernel/src/vm/`, as part of 62's review.

## Done when

- A person who isn't a techie gets their Windows into a window from an ISO and prints from the
  program they needed.
- Building AXIOM in a Linux guest takes at most 1.3 times as long as in AXIOM itself (47).
- 24 hours of three guests doing random things, among them one made to misbehave, and AXIOM's own
  checks (48) still pass.

## Tests

- `tests/systems.rs`: AXIOM in this computer's QEMU with its processor passed through, and inside
  that the test guest: each kind of exit, wrong control values, memory taken away while it runs.
- A guest that asks for every MSR and every port; one that never lets go (no `hlt`, interrupts
  off): the desktop stays smooth.
- `attack`: every `ioctl` with bad addresses and sizes; memory regions that overlap, wrap, or point
  at the kernel; registers with forbidden bits; `run` from a thread that isn't the processor's.
- **On the reference PC, by hand. Not run yet.** Stages 4 and 5; sleep and wake with a guest
  running.

## Open questions

- Is it worth it before gate 3's other parts? Default: build it after 61's stage 3, unless a first
  company needs it sooner. It is large, and 51 matters to more people.
- Several of the guest's windows among AXIOM's own ("seamless")? Default: no; look again when stage
  5 has been used for a month.

## Documents to write from

- Linux's published documentation of the KVM interface ("The Definitive KVM API Documentation").
  The interface, not the code.
- Intel Software Developer's Manual, volume 3, the chapters on VMX. AMD64 Architecture Programmer's
  Manual, volume 2, on SVM.
- Red Hat's and Microsoft's pages on Windows 11 as a guest (Q35, TPM 2.0, Secure Boot). Microsoft's
  licence terms.
