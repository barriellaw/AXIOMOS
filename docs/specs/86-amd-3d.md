# 86. 3D on AMD graphics

**Status:** Not built.
**Needs first:** 85; 52 (stage 5) for stage 2 on; 42, 87 for stage 4; 43, 90 for stage 5.
**Needed by:** 96.

## Why

Most PCs built for games have a card in a slot, and most handheld ones have AMD's graphics inside. Intel's (85) is too weak for a current
game. AMD comes before NVIDIA for one reason: Linux's driver for it is open and mostly under the MIT licence, and its Vulkan driver in
Mesa (`radv`) is what Valve's own handheld uses. NVIDIA needs large closed firmware and a user part that isn't in Mesa in the same state;
see "Deferred" in the roadmap.

**Nobody can build past stage 1 without the hardware.** The owner has none today.

## In scope

- One card and one built-in chip, both of the second generation of AMD's RDNA: by default the Radeon RX 6600 (Navi 23) and the chip
  in Valve's handheld (Van Gogh).
- Linux's `amdgpu` interface, as far as Mesa's `radv` and `radeonsi` need it.
- A card's own memory. Its screens, fan, speed and heat.

## Out of scope

- Other generations: rows in 65, one at a time, each tried on that card. NVIDIA. Two cards sharing one game.
- Going past the maker's limits for speed or power. Lighting on cards.
- Computing with AMD's own tools (ROCm).

## Design

**The same shape as 85:** a table of addresses for each program, commands that the kernel doesn't read, resets that touch one program. What
differs is behind `drm/amd/`.

**The maker's firmware is needed,** and there is no way round it: the card checks its signature itself. It is taken unchanged from the
`linux-firmware` collection by decision 14. **Not confirmed:** that `LICENSE.amdgpu` there allows passing it on inside another system's
image. Read it before stage 2; if it doesn't, AXIOM fetches it from that address at the person's press.

**The card is a guest that can be hostile.** It has a processor of its own and firmware nobody can read. So the IOMMU (52) goes on
before the card may reach memory, for its builder too, from stage 2 on. 52 builds Intel's kind. PCs with an AMD processor describe theirs in another table
(`IVRS`, 65), and whoever is first of 65 and this spec's stage 2 writes that.

**The maker's lists of registers are taken over,** as decision 14 allows: they are tens of thousands of lines that no one should type again.
The code around them is written here.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/drm/amd/mod.rs` | **new**. Finding the card, the order of starting, the `ioctl`s |
| `system/kernel/src/drm/amd/firmware.rs` | **new**. Reads firmware files. No kernel types; tested on the host with damaged ones |
| `system/kernel/src/drm/amd/memory.rs` | **new**. The card's memory, its page tables, moving buffers in and out |
| `system/kernel/src/drm/amd/queue.rs` | **new**. Work, fences, resets |
| `system/kernel/src/drm/amd/power.rs` | **new**. Speed, heat, fan |
| `system/kernel/src/screen/amd.rs` | **new**. Its screens, behind 42's interface |
| `system/kernel/src/drm/amd/regs/` | **new**. Taken over unchanged, with licence and version |
| `system/kernel/src/drm/ORIGIN.md` | From 85. The rows |
| `build.rs` | `put` for `/axiom/firmware/amdgpu/`, only the files these two chips need |
| `tests/firmware.rs` | **new**. `firmware.rs`, without QEMU |

## Contracts

- **`VERSION`:** name `amdgpu`, 3.x with the number whose features are really there. Mesa turns things on by it: never claim more.
- **`ioctl`s** (`amdgpu_drm.h`, MIT): `GEM_CREATE`, `GEM_MMAP`, `CTX`, `BO_LIST`, `CS`, `INFO`, `GEM_METADATA`, `GEM_WAIT_IDLE`, `GEM_VA`, `WAIT_CS`, `GEM_OP`,
  `WAIT_FENCES`, `VM`, `FENCE_TO_HANDLE`. `SCHED`: 1. `GEM_USERPTR`: 19. Others: 22.
- **Where a buffer lies:** in the card's memory, or the computer's. When the card's is full, the buffers used longest ago by families that aren't in
  front go out first. Both full: 12 to the program.
- **Moving a buffer:** its last fence is done; its entries go from every program's space (`table.rs` keeps the list of who maps it, since `mem.rs` has no way back from a page) and from the card's tables; the card forgets the
  addresses; it is copied; only then is the old place free. The next touch finds it at the new one.
- **The card's memory is wiped** before another program gets it, by the card itself, and until that is done the new owner can neither map the place nor use it in work.
- **Firmware:** sizes and places inside a file are checked against the file; its SHA-256 against the list in the code. One that doesn't fit isn't
  sent: `The files this graphics card needs are damaged. AXIOM shows the desktop without 3D.`
- **Heat and fan:** the card's own control does it. AXIOM reads and limits, never raises. If the card can't be read for 2 seconds it is reset; if
  that fails it is turned off, and 3D with it.
- **A hang:** as in 85. After a reset of the whole card its memory counts as lost: every program is told (`CTX`'s query), and the desktop
  draws anew.
- **Pulled out, or gone after sleep:** all reads give ones. That is noticed at the next poll, all fences end with an error, and the firmware's
  screen or another card takes over.

## Stages

1. **`firmware.rs` and the list,** on the host. The licences read, `ORIGIN.md` written. No card needed.
2. **The card starts:** its firmware runs, its memory can be written and read. The firmware's screen stays.
3. **Work and page tables.** `vulkaninfo`, then `vkcube`.
4. **Its screens,** with 42's checks and 87's beats.
5. **A named game for an hour** on the card. Speed, heat, sleep, resets.
6. **The built-in chip** (Van Gogh). Built as stage 3 of 96, since it needs that machine to start.

## Done when

- The checks of 85, on the card, with three named games of the last five years; at least 0.9 of Linux's pictures a second.
- An hour at full load keeps the card below its maker's limit, and the fan is no louder than under Linux (same speed, within a tenth).

## Tests

- `tests/firmware.rs`: each file, cut at every place and with each byte of its head wrong. The reader is called without the check of the sum, which would refuse them all first.
- `tests/card.rs`: moving buffers under random orders; nobody reads what another wrote, by the card or by a mapping kept from before the move.
- `attack`: as in 85.
- **By hand, with a card. Not run yet.** `vk-gl-cts`; pulling the plug of a screen; 50 times asleep and awake; a program made to
  hang it, 20 times.

## Open questions

- **Which card?** Only the owner can buy one. Default: a Radeon RX 6600, used, because it is common and current drivers still look after it.
- **Will the shared part of 85 fit?** Default: move what both use to `drm/` when stage 3 begins, not before.

## Documents to write from

- AMD's published manuals: "RDNA 2 Instruction Set Architecture" and the register references, gpuopen.com.
- `amdgpu_drm.h` (MIT). Linux's `drivers/gpu/drm/amd/`, only files under the MIT licence, at one named version.
- "drm/amdgpu AMDgpu driver", docs.kernel.org. `LICENSE.amdgpu` in `linux-firmware`.
