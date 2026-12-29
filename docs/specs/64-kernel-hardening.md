# 64. A kernel that limits its own mistakes

**Status:** Stage 1 built 2026-12-29 (`ee8abee`): UMIP, and the kernel's code and constants read-only at `PHYS` too. Stage 2 built the same day (`bec248a`, `5179c64`,
`58d7cd1`): checks in the heap. What a review found: `23b9c78`. Stages 3 and 4 aren't built. The table under "Why" says how it was before.
**Needs first:** 41, stage 2 for stage 3, which is next; 20, stage 5 before stage 4 is worth much. Stages 1 and 2 needed nothing.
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

**What stages 1 and 2 don't do.** They stop accidents, not somebody who can already write where they
like: page tables can be written through `PHYS`, and one write there makes the code writable again.
The descriptor tables stay writable too. UMIP hides nothing before stage 4: the kernel always lies at
the same address, and every program can read `/axiom/kernel.elf`. The loader's own tables, which the
kernel takes up again only to turn off through the firmware, still show the code writable at its low
address. **Don't claim more than that anywhere.**

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/arch.rs` | `init`: UMIP, SMAP; `isr` clears the `AC` flag, where SMAP is offered (`clac` faults elsewhere); `fn window<R>(f: impl FnOnce() -> R) -> R` |
| `system/kernel/link.ld` | `RODATA_END` |
| `system/kernel/src/main.rs` | the setting `opt/axiom/hurt`, for tests |
| `system/kernel/src/mem.rs` | `init`: rights of the window at `PHYS`; the heap's numbers; `copy_in`, `copy_out` as the only users of `arch::window`; heap checks |
| `system/bootinfo.rs` | Stage 4: `PHYS`, which the loader shares, becomes a field; `moved` and `windows` (ROADMAP, decision 8) |
| `system/loader/src/main.rs` | Stage 4: choose the place, apply the shifts |
| `build.rs`, `system/kernel/link.ld` | Stage 4: a kernel that can be moved |
| `src/symbol.rs`, `src/main.rs`, `tests/common/` | Stage 4: take the shift off an address before looking it up |

## Contracts

- **UMIP:** `cr4` bit 11, when CPUID has a leaf 7 (leaf 0 says so) and that has bit 2 of ECX. A
  program that uses `sgdt`, `sidt`, `sldt`, `smsw` or `str` then gets trap 13, which is signal 11,
  as for any other instruction that only the system may use. Under KVM on an Intel processor
  without UMIP, KVM imitates it for all but `smsw`. The `processor:` line in the log shows `cr4`;
  `hardware` (37, stage 5) will say it to people.
- **Rights at `PHYS`** after `mem::init`: every page from the kernel's first to `RODATA_END`
  (`link.ld`), the table of functions it calls by address (`.got`) among them, is read-only there too, the rest writable, none runnable. Where these pages lie is
  read from the kernel's own mapping; one that is missing there or can be written stops the start.
  The loader maps in pieces of 2 MB, so split those that hold such a page into 4 KB ones:
  - with a walker of its own. `mem::entry` knows no large pieces and would take the kernel's own
    bytes for a table;
  - without bit 7. It means "large" in a piece and chooses the kind of memory in a page, where it
    would make up to 4 MB uncached for reading;
  - in two steps: split with the same rights and load `cr3`, then take the right to write and load
    `cr3` again. Intel's manual (volume 3, 5.10) wants size and rights not changed at once.
  The kernel obeys read-only pages too, because `arch::init` already sets bit 16 of `cr0`.
- **SMAP:** `cr4` bit 21, when leaf 7 says so in bit 20 of EBX. `arch::window` does `stac`, calls,
  `clac`, and must not wait, block or call anything that may switch tasks; debug builds check that.
  In use only in `copy_in`, `copy_out` and the loop in `cstr`. `mem::user` and `user_mut` are gone
  by then, or give back copies. The time page and other pages the kernel shares are reached through
  `PHYS`, not through the program's address.
- **`AC` can be set by a program** (`popf`). It is cleared on every way into the kernel: the flag
  mask for `syscall` (`0x40700` in `arch.rs` has it already) and by hand in `isr`. Forgetting one
  turns SMAP off for whoever asks.
- **Heap, two numbers:** made first thing in `mem::init`, before the heap is used for the first
  time: from `RDSEED`, else `RDRAND`, each only if CPUID has it, and always with the time counter.
  `random::for_keys` can't give them, because it begins later. Without either instruction they can
  be guessed; the checks still find accidents then. **Never log them, nor what a slot holds.**
- **Heap, small slots** (16 to 2,048 bytes): a free slot's first word is the next free slot's
  address, 0 for none, turned over with the first number and with the slot's own address, whose
  bytes are reversed first, because a slot and the next one mostly share a page and so nearly all
  of their addresses. The second word is a check of the first, made with the second number and the
  slot's address. The smallest slot has room for both.
  - Taking a slot whose check is wrong panics with
    `the heap's list of free pieces is damaged (size <n>)`. That finds a change to either word, so
    nothing else about the address is looked at.
  - Giving back a slot whose check is right panics with `freed twice (size <n>)`.
  - Whoever takes a slot gets both words as 0. Otherwise a slot whose owner never wrote to them
    would look free when it comes back. Slots newly cut from a page get both words too.
  - With a fixed number in place of the second one, a file whose name holds it would stop the
    kernel. That was tried.
- **Heap, large runs:** giving one back whose first page isn't there any more panics with
  `freed twice (size <n>)`, before anything is changed.
- **Not found:** writes behind the first 16 bytes of a free slot, writes past a slot into one in use,
  and a slot given back twice with a new owner in between. The list of free pages (`free_frame`) has
  no such check.
- **The place of the kernel:** one of the 2 MB steps between `0xffffffff80000000` and
  `0xffffffffbfe00000`, less its own size, chosen by the loader from `RDSEED` or `RDRAND`, else
  from the firmware's random service, else from the time counter. That is at most 512 places, so it
  slows down guessing and no more; **don't describe it as more.** The build keeps the list of
  places to change (`-Crelocation-model=pie`); the loader applies the plain relative ones and
  refuses any other kind. Such a build puts constants that hold addresses into `.data.rel.ro`, which `link.ld` would
  lay with the data: they belong before `RODATA_END`, and need a case of their own in the test. `HEAP`, `PHYS`, `SCREEN` and `DEVICES` move by a random number of 1 GB
  steps in the same change, each inside its own top-level entry of 512 GB: `mem::init` makes those
  entries once, and every program's table copies them.
- **Finding a crash again:** the first log line and every panic say `moved by 0x<n>`.
  `--where ADDRESS` takes the number from `target/axiom-last.log` unless `--moved N` is given. **No
  program may learn it:** `/proc`, `dmesg` for anyone but the administrator, and messages on the
  desktop leave it out.
- `opt/axiom/fixed` (read as `main::setting` reads the others) keeps the old place, for a debugger.

## Stages

1. **UMIP, and the kernel's code read-only everywhere.** Small, and useful at once.
2. **Heap checks.** Measure as below, before and after; at most 3% more for each kind of call.
3. **SMAP,** right after 41, stage 2.
4. **The kernel moves.**

## Done when

- Each row of the first table has a test that fails when the protection is taken out again.
- A program that only makes system calls is at most 5% slower with stages 1 to 3 than without.
- **How to measure:** QEMU's own processor with `-accel tcg -icount shift=0,sleep=off` counts
  instructions, and the time inside is that count; two runs agree to 0.1%. The calls: `getpid`; open
  and close; `stat`; pipe and close; writing and reading 100 bytes through a pipe and through a
  local socket; `poll` of 8; making and deleting a file; `mmap`, touch, `munmap`. Not `fork` and
  wait: it takes one tick whatever it does. (The counts of 48 would show nothing of this: the checks
  change neither calls nor faults.)
- AXIOM still starts on a processor without any of these (QEMU with `-cpu qemu64,+smep`: 37 makes
  the loader refuse a processor without SMEP).

## Tests

- `the_kernel_limits_itself`: with `opt/axiom/hurt=<what>`, which only whoever starts the virtual
  computer can give, the kernel does one wrong thing on purpose and logs `nothing stopped it` if it
  goes on. One start for each. **A panic alone proves nothing:** a damaged list already ended in one
  before, somewhere later.
  - Writes to its code, its constants, that table and the last protected byte through `PHYS`: the byte that is there already, after
    checking that it is the same one. Wanted: `trap 14 err 0x3` at exactly that address. `0x2` would
    only mean that nothing is there.
  - Gives back a slot of 16 and of 64 bytes and a large run twice, and changes the first or the
    second word of a free slot, also in one bit only. Copies one free slot into another, and forges
    one as somebody would who knows everything but the two numbers. Wanted: the message, word for word.
  - The page written to is still of the usual kind of memory (bits 3, 4 and 7 of its entry are 0), and
    nothing in it can be run.
  - Stage 3: reads a program's page outside the window.
- `attack`: `sgdt`, `sidt`, `sldt` and `str` end the child by signal 11 where CPUID has the bit; stage
  3: a child that sets `AC` with `popf` and then makes each kind of call; stage 4: a search of `/proc`
  and the log for anything above `0xFFFF_8000_0000_0000`.
- `any_processor_will_do`: `-accel tcg -cpu max` must have the bit, or the step above could be left out
  for ever. `-cpu qemu64,+smep` starts and runs a script without it.
- `two_starts_differ` (49) also compares where the kernel is, over 20 starts.
- `cargo run -- --where` on an address from a moved kernel gives the right name.

## Open questions

- Some old Windows and DOS-era programs use `sidt` or `smsw` and only want any answer, and Linux gives
  programs one for all five. Default:
  they get the fault; add an answer made up by the kernel when a named program needs it, and log
  it.
- Keep the heap checks in builds given to people? Default: yes. A stop with a reason is better than a
  damaged disk. There is only one kind of build: `build.rs` always makes the optimised one. Filling free
  slots with `0xDE` waits until there is another. **41 counts on debug builds in three places,** and
  SMAP's check here does too.

## Documents to write from

- Intel Software Developer's Manual, volume 3, sections on `CR4`, protection keys and SMAP; volume
  2 on `CPUID`, `STAC`, `CLAC`. The bit in ECX for UMIP is in volume 1, table 21-20.
- The ELF specification for x86-64, on `R_X86_64_RELATIVE`.
