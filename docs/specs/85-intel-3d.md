# 85. 3D on Intel graphics

**Status:** Not built.
**Needs first:** 37, 42 (stage 4), 84; 52, stage 5 before anyone but its builder uses it; 43 and 90 for stage 6.
**Needed by:** 86, 87.

## Why

84 gives 3D inside QEMU, on another system's driver. On a real PC there is nothing under it. The reference PC (37) and this PC both
have Intel graphics of the same family: Tiger Lake, and the UHD 770 (PCI `8086:a780`). The owner chose Intel first, on 2026-12-26: its
manuals are public, and there is one to try it on.

It isn't a strong card. It is the shortest way to a real one, and enough for older and lighter games.

## In scope

- Drawing and computing with the graphics part of Tiger Lake, then of the UHD 770.
- Linux's `i915` interface, as far as Mesa's two Intel drivers (`iris`, `anv`) need it.
- Getting over a hang without a restart.

## Out of scope

- Intel's cards that go in a slot (Arc), and graphics before the 12th generation: a row in 65 when someone asks.
- The `xe` interface. Mesa for these chips works with `i915`.
- Choosing screen modes: 42. Showing without copying: 87. Decoding films with it: 92.

## Design

**Linux's `i915`, only what Mesa calls.** Traced here with Mesa 25.2.8: 20 kinds of `ioctl` in `vulkaninfo` and `glxgears` together. A real
game will ask for more; each new one is added when a program is seen asking.

**The chip's own page tables keep programs apart.** Each program that opens the card gets a table of its own, holding its buffers
and nothing else. The kernel hands over commands without reading them, marked as not privileged, so that the chip refuses the dangerous
ones. Checking commands in the kernel was turned down: older drivers did it, and holes in the check were found for years.

**The chip's queues directly, without its helper firmware (GuC), at first.** That is one thing less to load and trust. **Not confirmed**
that the UHD 770 can do without; Linux uses the firmware there. If not, stage 5 loads it by decision 14.

**Written for AXIOM, with the maker's open code beside it.** Decision 14 allows permissively licensed code for graphics. Most of
Linux's `i915` files carry the MIT licence; a file that doesn't isn't opened.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/drm/intel/mod.rs` | **new**. Finding the chip, starting, the `ioctl`s |
| `system/kernel/src/drm/intel/table.rs` | **new**. The chip's page tables. No kernel types; tested on the host |
| `system/kernel/src/drm/intel/queue.rs` | **new**. Contexts, handing over work, fences |
| `system/kernel/src/drm/intel/hang.rs` | **new**. Noticing and getting over it |
| `system/kernel/src/drm/intel/regs.rs` | **new**. Names of registers, with where each comes from |
| `system/kernel/src/drm/ORIGIN.md` | **new**. Each piece of outside code or firmware: address, version, licence, what was changed |
| `system/kernel/src/screen/intel.rs` | From 42. The one place that owns the chip's registers; hands a part to `drm/intel` |
| `tests/card.rs` | From 84. `table.rs` against a simple model |

## Contracts

- **Which chips:** a list of PCI numbers. Tiger Lake's `9a49`, `9a40`, `9a78`, and `a780`. Any other: no `/dev/dri`, and the log
  says `[axiom] graphics <number>: no 3D driver`.
- **`VERSION`:** name `i915`, 1.6.0.
- **`ioctl`s** (`DRM_COMMAND_BASE` + number, `i915_drm.h`, MIT): `GETPARAM`, `QUERY`, `GEM_CREATE`, `GEM_CREATE_EXT`, `GEM_MMAP_OFFSET`,
  `GEM_SET_DOMAIN`, `GEM_BUSY`, `GEM_WAIT`, `GEM_MADVISE`, `GEM_SET_TILING` and `GET_TILING`, `GEM_GET_APERTURE`, `GEM_CONTEXT_CREATE_EXT`, `DESTROY`,
  `GETPARAM`, `SETPARAM`, `GEM_VM_CREATE`, `DESTROY`, `GEM_EXECBUFFER2`, `REG_READ` (the one time counter only), `GET_RESET_STATS`. `GEM_USERPTR`: 19. Others: 22.
- **`GEM_EXECBUFFER2`:** every buffer has a place chosen by the program (`EXEC_OBJECT_PINNED`); `GTT_SIZE` answers 2^47, so that it chooses there; work that wants the kernel to choose places or
  to mend addresses: 22. At most 4,096 buffers and 64 fences. Places must be on a page, below 2^47, and not lie in each other: 22.
- **Lists of extensions** (`next_extension`, in `GEM_CREATE_EXT`, `GEM_CONTEXT_CREATE_EXT`, `GEM_VM_CREATE`, `GEM_EXECBUFFER2`): at most 32 in a chain, else 7, because one may point to itself. An unknown name: 22.
- **Without a working IOMMU (52)** the driver doesn't start and there is no `/dev/dri`, unless AXIOM was started with `card-without-iommu`. The log and the start screen then say so.
- **Addresses:** 48 bits in four levels, pages of 4 KB; larger ones once 26's successor has them. An entry is written only by
  `table.rs`. An empty place points to an empty page that belongs to that table alone. **One page of zeros for all would be a way to
  pass data between programs:** read-only pages don't hold on generations 11 and 12, for which reason Linux turns them off (`gen8_ppgtt.c`).
- **Taking a buffer out:** wait for its last fence; clear the entries; have the chip forget old addresses (its TLB, for each kind of
  engine); only then `free_now` (84) may be true. In that order, and `tests/card.rs` checks it.
- **Work:** a round of at most 2 queued for each engine, 64 waiting for each program. The family in front (90) goes first; another family's work
  is parted from it at the next place where the chip can stop.
- **A hang:** 2 seconds without progress on the same work. Stop the engine, log the first 64 registers, reset that engine, mark that context
  as guilty (`GET_RESET_STATS`), go on with others. If that fails: the whole chip. If that fails: the firmware's screen (42) and 3D off, with
  the text in 84. Buffers of a chip that can't be reset are never given back.
- **Speed and heat:** the chip's own control, between the least and greatest it lists; 43's plan sets a limit. After 100 ms without work it sleeps.
- **What isn't read:** the kernel never acts on something it reads back from a buffer that a program can write.

### Outside code

Every file with a line from elsewhere begins with its licence text, its address and its version, and has a row in `ORIGIN.md`. MIT, BSD
and Apache 2.0 only. Firmware lies on the disk under `/axiom/firmware/`, unchanged, with its licence beside it, and its SHA-256 is in the
code. `cargo test --test card` compares the rows with the files.

## Stages

1. **Look:** read what the chip is, its engines and memory. Nothing is written to it.
2. **One engine, one job:** the kernel's own work fills a page with a number.
3. **Page tables and contexts.** `vulkaninfo` says the same as on Linux on the same PC, apart from names and times.
4. **Drawing:** `glxgears`, `vkcube`, then a named open-source 3D game for an hour.
5. **The UHD 770.** Its firmware, if it can't do without.
6. **Hangs, on purpose,** and sleeping and waking (43).

## Done when

- On the reference PC, three named open-source 3D games play for an hour each, and the average of pictures a second is at least 0.9 of
  Linux's with the same Mesa.
- A program made to hang the chip is stopped, and a game beside it goes on within 5 seconds, 20 times.

## Tests

- `tests/card.rs`: tables under random orders; a place taken out is never readable before the forgetting; each page belongs to one
  program; the empty page too.
- **There is no test in QEMU:** it has no Intel graphics. This chip could be given to QEMU (`vfio-pci`) only while this PC's own screen
  does without it; ask the owner first.
- **By hand, on the reference PC. Not run yet.** Khronos' `vk-gl-cts` for Vulkan, the parts of 1.3; every failure compared with Linux's. A
  program that reads the whole of its own space of addresses finds nobody else's bytes.
- `attack`: each `ioctl` as in 84; places that wrap, that overlap, on the last page; 4,097 buffers; a chain of extensions that points to itself; a buffer closed while its work waits;
  a context of another opening.

## Open questions

- **Is the reference PC still Tiger Lake when this begins?** Default: whichever spec 37 names; if it has no Intel graphics, this PC takes its
  place and the owner is asked.
- **Compressed layouts for speed?** Default: not before stage 4 is measured.

## Documents to write from

- Intel Open Source Graphics Programmer's Reference Manuals for the 11th to 13th Generation Core, intel.com: "Memory Views", "Command Stream
  Programming", "Register Reference".
- `i915_drm.h` (MIT). Linux's `drivers/gpu/drm/i915/`, only files whose first line says MIT, at one named version.
- "drm/i915 Intel GFX Driver", docs.kernel.org.
