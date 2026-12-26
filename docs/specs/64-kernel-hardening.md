# 64. A kernel that limits its own mistakes

**Status:** Not built.
**Needs first:** nothing for stages 1 and 2; 41, stage 2 for stage 3; 20, stage 5 before stage 4 is
worth much.
**Needed by:** 62, stage 6 (the outside review looks at this first).

## Why

Spec 20 looks for mistakes. This one makes those it misses harder to use. Read in the code at
`09e55e1`:

| What | Where |
|---|---|
| The kernel can read and write a program's memory by accident at any time | `arch::init` turns on SMEP (`cr4` bit 20) and nothing else of the kind. No `stac` or `clac` anywhere |
| **All of the kernel's code can be written through a second address** | The loader maps all memory at `PHYS` with flags `3 \| 1 << 63`: writable. The kernel's own pages are part of it. `.text` is read-only only at its own address |
| A program can ask where the kernel's tables are (`sgdt`, `sidt`) | UMIP is never turned on |
| The kernel is always at the same address | `system/kernel/link.ld`: `0xffffffff80000000`; `-Crelocation-model=static` in `build.rs`; `PHYS`, `HEAP`, `SCREEN` and `DEVICES` are constants (`system/bootinfo.rs`, `mem.rs`) |
| A freed piece of memory can lead anywhere | `dealloc` in `mem.rs` writes the next free address into the freed slot; `alloc` follows it without a look. Freeing twice isn't noticed |

**Not missing, so don't build them again:** large heap runs, kernel stacks among them, have an
unmapped page after them; data can't be run; the kernel's own tables leave out the loader's low
mapping (`mem::init` copies entries 256 to 511 only).

## In scope

- The four processor or page-table protections above, and checks in the heap.
- A test for each that shows the protection stops something.

## Out of scope

- Finding mistakes: 20. What programs learn from the processor's timing: 51, stage 5.
- Random addresses for programs: 20, stage 5. Checking the kernel's file at start: 52.
- Control-flow protection (CET). Look again once the pinned compiler can build `core` with it.
- Splitting the kernel into parts that can't reach each other. AXIOM isn't that design.

## Design

**Turn on what the processor offers, and never require it.** A PC or virtual computer without a
feature runs without it, and `hardware` (37) says so. The loader refuses only for what 37 lists.

**A window for reaching programs' memory, opened and closed by the few functions that may.** Today
`mem::user` hands out a slice that points into the program, and anyone may keep it. With SMAP every
such use would fault. Leaving the window open during each whole system call was turned down: it is
one line and protects almost nothing. So this waits for 41, stage 2, which already goes through
every use and copies first.

**Stop, don't repair.** A heap that finds itself damaged panics with a message, as spec 48 decides
for the kernel's own mistakes.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/arch.rs` | `init`: UMIP, SMAP; `isr` clears the `AC` flag, where SMAP is offered (`clac` faults elsewhere); `fn window<R>(f: impl FnOnce() -> R) -> R` |
| `system/kernel/src/mem.rs` | `init`: rights of the window at `PHYS`; `copy_in`, `copy_out` as the only users of `arch::window`; heap checks |
| `system/bootinfo.rs` | Stage 4: `PHYS`, which the loader shares, becomes a field; `moved` and `windows` (ROADMAP, decision 8) |

| `system/loader/src/main.rs` | Stage 4: choose the place, apply the shifts |
| `build.rs`, `system/kernel/link.ld` | Stage 4: a kernel that can be moved |
| `src/symbol.rs`, `src/main.rs`, `tests/common/` | Stage 4: take the shift off an address before looking it up |

## Contracts

- **UMIP:** `cr4` bit 11, when CPUID leaf 7 says so in bit 2 of ECX. A program that uses `sgdt`,
  `sidt`, `sldt`, `smsw` or `str` then gets the fault for a forbidden instruction, as any other.
- **Rights at `PHYS`** after `mem::init`: pages that hold the kernel's `.text` and `.rodata` are
  read-only there too, the rest writable, none runnable. The loader maps in pieces of 2 MB, so
  split the pieces that hold the kernel into 4 KB ones; `link.ld` gives `TEXT_END` and
  `RODATA_END`. The kernel obeys read-only pages too, because `arch::init` already sets bit 16 of
  `cr0`.
- **SMAP:** `cr4` bit 21, when leaf 7 says so in bit 20 of EBX. `arch::window` does `stac`, calls,
  `clac`, and must not wait, block or call anything that may switch tasks; debug builds check that.
  In use only in `copy_in`, `copy_out` and the loop in `cstr`. `mem::user` and `user_mut` are gone
  by then, or give back copies. The time page and other pages the kernel shares are reached through
  `PHYS`, not through the program's address.
- **`AC` can be set by a program** (`popf`). It is cleared on every way into the kernel: the flag
  mask for `syscall` (`0x40700` in `arch.rs` has it already) and by hand in `isr`. Forgetting one
  turns SMAP off for whoever asks.
- **Heap, small slots:** the stored next address is kept turned over with a random number made at
  start and with the slot's own address. When taken out it must lie in the `PHYS` window and be a
  multiple of the slot's size, else
  `KERNEL PANIC: the heap's list of free pieces is damaged (size <n>)`. A second word, for slots of
  32 bytes and more, holds a mark while the slot is free: freeing a slot that has the mark panics
  with `freed twice`; taking one without it panics too. Debug builds also fill freed slots with
  `0xDE` and look at them again when they are taken.
- **The place of the kernel:** one of the 2 MB steps between `0xffffffff80000000` and
  `0xffffffffbfe00000`, less its own size, chosen by the loader from `RDSEED` or `RDRAND`, else
  from the firmware's random service, else from the time counter. That is at most 512 places, so it
  slows down guessing and no more; **don't describe it as more.** The build keeps the list of
  places to change (`-Crelocation-model=pie`); the loader applies the plain relative ones and
  refuses any other kind. `HEAP`, `PHYS`, `SCREEN` and `DEVICES` move by a random number of 1 GB
  steps in the same change, each inside its own top-level entry of 512 GB: `mem::init` makes those
  entries once, and every program's table copies them.
- **Finding a crash again:** the first log line and every panic say `moved by 0x<n>`.
  `--where ADDRESS` takes the number from `target/axiom-last.log` unless `--moved N` is given. **No
  program may learn it:** `/proc`, `dmesg` for anyone but the administrator, and messages on the
  desktop leave it out.
- `opt/axiom/fixed` (read as `main::setting` reads the others) keeps the old place, for a debugger.

## Stages

1. **UMIP, and the kernel's code read-only everywhere.** Small, and useful at once.
2. **Heap checks.** Measure: `cargo test`'s counts from 48, stage 1, before and after; at most 3%.
3. **SMAP,** right after 41, stage 2.
4. **The kernel moves.**

## Done when

- Each row of the first table has a test that fails when the protection is taken out again.
- A program that only makes system calls is at most 5% slower with stages 1 to 3 than without.
- AXIOM still starts on a processor without any of these (QEMU with `-cpu qemu64,+smep`: 37 makes
  the loader refuse a processor without SMEP).

## Tests

- `the_kernel_limits_itself`: a debug build with `opt/axiom/hurt=<n>` does one wrong thing on
  purpose: writes to its own code through `PHYS`; reads a program's page outside the window; frees
  twice; writes into a freed slot. Each must end in a panic that names it, never in a kernel that
  goes on.
- `attack`: `sgdt` and `sidt` end the child by a signal; a child that sets `AC` with `popf` and
  then makes each kind of call; a search of `/proc` and the log for anything above
  `0xFFFF_8000_0000_0000`.
- `two_starts_differ` (49) also compares where the kernel is, over 20 starts.
- `cargo run -- --where` on an address from a moved kernel gives the right name.

## Open questions

- Some old Windows and DOS-era programs use `sidt` or `smsw` and only want any answer. Default:
  they get the fault; add an answer made up by the kernel when a named program needs it, and log
  it.
- Keep the heap checks in builds given to people? Default: yes, except filling with `0xDE`. A stop
  with a reason is better than a damaged disk.

## Documents to write from

- Intel Software Developer's Manual, volume 3, sections on `CR4`, protection keys and SMAP; volume
  2 on `CPUID`, `STAC`, `CLAC`. The bit in ECX for UMIP was taken from a description of Linux's
  code and not from Intel's own table. **Check it there first.**
- The ELF specification for x86-64, on `R_X86_64_RELATIVE`.
