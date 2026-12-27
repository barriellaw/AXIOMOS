# 26. Memory that is shared until it is written

**Status:** Not built.
**Needs first:** stage 3 of 03 (shared mappings), or agreement with whoever builds it: both change
the same functions.

## Why

- **Starting a program from a big one copies all of its memory.** `Space::fork` copies every
  page. Run on 2026-12-26: a program holding 128 MB took 20 ms to `fork` and 128 MB more were
  in use; on this computer 2 ms and almost nothing. The child usually calls `exec` at
  once and throws the copy away. A program holding over half the memory can't `fork` at all.
- **Ten programs hold ten copies of the C library.** `Space::fault` takes a new page for each
  file page and copies into it, although `fs::Data::Disk` already has those bytes in memory.
- **Running out of memory is blamed on the program.** `alloc_user` stops 16 MB before the end,
  `fault` then answers `false`, and the program is told off for something else. A program
  that kept taking memory was closed with: `eat touched memory that isn't its own and was
  closed.` That isn't what happened.

## In scope

- `fork` that shares pages until one side writes.
- File pages from the start-up disk mapped straight from memory.
- An honest message when memory runs out, and refusing requests that can never fit.

## Out of scope

- Swap (`docs/ROADMAP.md`, "Deferred").
- Choosing another program to close when memory runs out.
- 2 MB pages.
- Keeping written files (`Data::Own`) in pages. Spec 03 does that for shared files only.

## Design

**Count users of a page in a table beside the free list.** One `u16` for each page, made in
`mem::init`, holding how many address spaces map it beyond the first. Keeping `Rc`s was turned
down: page tables hold addresses, not Rust values. Finding other users by searching all
address spaces was turned down as too slow on each write.

**Two marks in a page entry, each with one meaning.**

| Bit | Mark | Meaning | Owner |
|---|---|---|---|
| 9 | kept | There is a page here though the program can't reach it | today |
| 10 | not ours | Never free this page here | spec 03 |
| 11 | copy first | The program may write, but must get its own copy first | this spec |

A page from the start-up disk carries 10, and 11 as well if its region may be written. A page
shared by `fork` carries only 11 and is counted.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/mem.rs` | The table; `share_frame`; `free_frame` counts down first; `Space::{fork, fault, protect, resident}`; `Drop for Space`; `Fault` |
| `system/kernel/src/fs.rs` | `Node::frame(off) -> Option<u64>`: the page behind a page-aligned offset of a `Data::Disk` or `Data::Later` file |
| `system/kernel/src/arch.rs` | Page faults act on the three answers of `fault` |
| `system/kernel/src/sys.rs` | `mmap`, `clone` |
| `system/kernel/src/task.rs` | The new story |

## Contracts

### `Space::fork`

For each page in a region:

1. Marked "not ours": leave it out. The child brings it in itself (spec 03 says the same).
2. The page at `mem::CLOCK`: copy it, as now. `show_time` writes to it from the kernel.
3. Otherwise count one more user. If the region may be written, clear bit 1 and set bit 11 in
   **both** spaces. Copy the entry.

Then load `cr3` again: the parent's old translations still allow writing. If a count is
already at its limit, copy that page instead.

### `Space::fault`

```rust
pub enum Fault { Ready, Refused, NoMemory }
```

- An entry that is present, for a write, with bit 11 set and the region writable: if it is
  ours and has no other user, clear 11 and set 1; else take a page, copy, count down (unless
  "not ours"), and replace. `invlpg` either way.
- A missing page of a `Back::File` region where all 4096 bytes come from the file and
  `Node::frame` has it: map that page with bits 9 and 10, and 11 if the region is writable.
  A region's last, partly filled page is always copied, because the rest must read as zeros.
- `check` and `Space::poke` go through `fault` for a write whenever bit 1 is clear, so the
  kernel's own writes also get a copy first. `mem::still` after a wait then covers a
  `fork` by another thread; that is one more reason for the rule in `AGENTS.md`.

### `Space::protect`

Keeps bits 9 to 11. It must never set bit 1 on an entry with bit 11: a program that asks for
write permission twice would otherwise write to a page it shares.

### `resident`

Counts pages as now, shared ones included, as Linux's RSS does.

### Out of memory

- `Fault::NoMemory` in a program ends it with signal 9 and the story:
  `<name> needed more memory than this computer has left and was closed. AXIOM and your other
  programs are fine.`
- `Fault::NoMemory` inside a system call answers 12, not 14.
- `mmap` of writable memory longer than all the memory there is, without flag `0x4000`,
  answers 12. Reserving with permission 0 is always allowed; large runtimes do that.

## Stages

1. **The honest message.** Needs none of the rest.
2. **Counting, and `fork` that shares.**
3. **File pages mapped directly.**

## Done when

- The probe above takes under 3 ms and under 2 MB for its `fork`.
- Free memory in `/proc/meminfo` is the same before and after 1000 `fork`s that write, `exec`
  or just end.
- Starting ten copies of a dynamically linked program takes memory for its data ten times and
  for its code once.

## Tests

- New sample `pages`: parent and child each write to pages the other reads, before and after
  `mprotect` to read-only and back, with a third process from a `fork` of a `fork`; prints
  `pages ok`. New test `memory_is_shared_until_written`, comparing with this computer.
- `trouble_is_explained_and_stays_contained`: a program that takes memory without end; assert
  the story, and that the next command runs.
- `everyday_linux_programs_agree_with_this_computer` covers libraries mapped directly.
- `attack`: `fork`, then `read` into the shared page from a file: the other side must not
  change. A thread that forks while another waits in `read` with its buffer in a shared page.
  70,000 mappings of one page can't be made, but 5000 `fork`s that stay alive must end in
  error 11 or 12, not a wrapped count. `mprotect` to writable on a page of a file from the
  start-up disk, write, then run that file again: it must be unchanged.

## Open questions

- **Does the count table fit?** Two bytes for each 4 KB is 512 KB for 1024 MB. Size it from
  the highest page in `BootInfo::map` that is usable memory, not from `max_phys`, which is
  at least 4 GB. Default: that.
- **Is the last page of a start-up file clean after its end?** The loader's `pages` zeroes
  memory first, so yes; spec 27 must keep it so. Default: map only full pages anyway.

## Documents to write from

- AMD64 Architecture Programmer's Manual, volume 2, "Page Translation and Protection".
- `docs/ARCHITECTURE.md`, "Memory". Spec 03, "Shared memory".
