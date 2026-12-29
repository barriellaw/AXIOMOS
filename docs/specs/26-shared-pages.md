# 26. Memory that is shared until it is written

**Status:** Built 2026-12-29: the honest message and the size rule (`f9ce492`), `fork` that shares (`1b26d38`), pages of start-up files (`4e932d2`). What a review found: `b69d57e`.
"Why" and the line numbers there say how it was before.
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

Measured again on 2026-12-29, inside AXIOM with 1024 MB and KVM: a `fork` at 128 MB takes 16 to 22 ms and 131.8 MB. The largest program that can `fork` holds
480 MB. Ten waiting copies of `bash` take 1,612 kB each.

## In scope

- `fork` that shares pages until one side writes.
- File pages from the start-up disk mapped straight from memory.
- An honest message when memory runs out, and refusing requests that can never fit.

## Out of scope

- Swap (`docs/ROADMAP.md`, "Deferred"). 2 MB pages.
- Choosing which program to close when memory runs out: 48. Until then it is the one that asks.
- Keeping written files (`Data::Own`) in pages. Spec 03 does that for shared files only.

## Design

**Count users of a page in a table beside the free list.** One `u16` for each page. Keeping `Rc`s was turned down: page tables hold addresses, not Rust
values. Finding other users by searching all address spaces was turned down as too slow on each write. **Mappings are counted, not programs:** one program
mapped one page 70,000 times.

**Marks in a page entry, each with one meaning.**

| Bit | Mark | Meaning | Owner |
|---|---|---|---|
| 9 | kept | There is a page here though the program can't reach it | since the beginning |
| 10 | not ours | Never free or count this page here | spec 03 |
| 11 | copy first | Others may see this page. Whoever may write gets a copy first | this spec |

**A page that others may see never has bit 1, and always has bit 11, whatever its region allows.** Rights change later: a page that could only be read, or not even
that, at the `fork` is made writable by `mprotect`, and a mark that was left out then can't be made up for.

**Pages of the start-up disk have two kinds of owner.**

| File | Whose pages | In a program's table |
|---|---|---|
| `Data::Disk` (from a CD, or `AXIOM_READ_ALL`) | The loader's, there for good | 10 and 11, not counted |
| `Data::Later` (`lazy.rs`) | Pieces of 64 KB that go when memory runs low | 11, counted. The table of pieces is one more user |

When a piece goes, the pages that programs map stay with them, and the rest are free. Holding a piece for as long as one of its pages is mapped was turned down (27
asked for it): one page would hold 64 KB. **The price:** once a piece has gone, the next program reads it again, and the same code is in memory twice.

**What gets worse, on purpose.**
- A `fork` whose two sides then write everything is slower than copying at once. With 256 MB: 0.6 ms for the `fork` and 75 to write it all, where copying took 33.
- `fork` promises memory that may not be there. Where it used to say 12, a program can now be closed later, for writing to memory it has had all along. Linux does the same.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/mem.rs` | The table; `share_frame`, `free_frame`; `Space::{fork, fault, protect}`; `Fault`; `check` answers 12; `Space::own` goes |
| `system/kernel/src/lazy.rs` | `frame`; `droppable`, `give_back` and `enter` know of pages that programs map |
| `system/kernel/src/fs.rs` | `Node::frame(off)`: the page behind a page-aligned offset of a `Data::Disk` or `Data::Later` file, and whether it is counted |
| `system/kernel/src/arch.rs` | `trap`: what happens at `NoMemory` |
| `system/kernel/src/sys.rs` | `more`, `mmap`, `clone`, `leave`, `wait4`, `waitid`, `rt_sigtimedwait` |
| `system/kernel/src/task.rs` | The new story |
| `system/kernel/src/exec.rs` | The story when the new program's stack doesn't fit |

## Contracts

### Out of memory (stage 1)

- `Fault` gets a sixth answer, `NoMemory`. The five others stay: `Nothing`, `PastEnd` and `Unreadable` each lead to a signal or error of their own. It is given when there is no page, no
  page table, or no page for a shared file.
- In a program it means signal 9, which can't be caught, and the story
  `<name> needed more memory than this computer has left and was closed. AXIOM and your other programs are fine.` The same where a system call can't go back: a signal's frame that
  doesn't fit, the stack of a program that `exec` starts.
- In a system call it is error 12, not 14.
- **A call that uses something up makes room for its answer first:** `wait4` and `waitid` before the child is forgotten, `rt_sigtimedwait` before the signal is taken; after their last wait, so
  that nothing runs in between. The same for calls that set something and give back what was there before (timers, limits, blocked signals), and for a window's next event.
  `readv` whose later part has no room answers with what the parts before it got. **Only for 12.** At an address that isn't the program's, Linux forgets the child and answers 14 (tried on 2026-12-29), and AXIOM does the same.
- Private memory that can be written, asked for in one piece and longer than all the memory there is (`usage().1`), is refused with 12: in `more`, so that `mmap`, `brk`, `mremap` and `mprotect` all ask.
  Shared memory without a file too. Not with `mmap`'s flag `0x4000`, nor with permission 0: large runtimes reserve that way. A region remembers that it was asked for (`Region::asked`): one reserved with `0x4000`, or writable
  before, can be made writable whatever its length, as on Linux. Several that fit one by one are allowed.

### The table (stage 2)

- As long as the highest page of usable memory in `BootInfo::map` asks for (512 KB for 1024 MB), not `max_phys`, which is at least 4 GB. A page beyond it can't be shared and is copied.
- 0 is one user. Bit 15 says that `lazy` has the page too. At 32,766 more users nothing is added: the page is copied, in `fork` and in `fault`.
- A free page has a value of its own. Giving a free page back, or sharing one, panics with `a page was given back twice` or `a free page was shared`.

### `Space::fork` (stage 2)

For each page in a region:

1. Of a `Back::Shared` region: leave it out, the child finds it by itself. **Only there:** a child that read a `Back::File` page again could get what the file has become since.
2. At `mem::CLOCK`: copy it. `show_time` writes to it from the kernel.
3. With bit 10: hand the entry on as it is.
4. Otherwise count one more user, clear bit 1 and set bit 11 in both. If the count is at its limit, copy.

- Then load `cr3` again, **also when it failed halfway:** the parent has lost the right to write by then.
- Every page table and every copy is only taken while `!tight(0)`. Without that a program with 9,432 pages, each 2 MB from the next, used up the kernel's own memory and stopped it.
- `clone` no longer asks for room for the program's pages (`own`), or a program over half the memory still couldn't `fork`. This and the line above belong in one commit: each hides or
  undoes the other.
- `clone` writes the new number into the program after the `fork`, which made that page read-only. It fits because `fork` stops at 24 MB (`tight`) and pages for programs at 16 (`alloc_user`).
- **The watcher over services** forks for each of them, and turning off waits for it. Its pages may come from the kernel's reserve, as file numbers do (`scarce`). Without that a program that took all memory again and again had it closed six times
  in a row, and AXIOM gave up on services. So nobody may make it keep much: all service files together count up to 1 MB (63).
- **When the kernel itself starts a program** and there is no room for its first words, `exec` has come too far to say no, and `spawn` says it: the program never gets a turn. Until the
  review of 2026-12-29 it got one, with nowhere to go on from, and the kernel stopped. When that is the watcher, it is tried every 5 seconds until there is memory.

### `Space::fault` (stages 2 and 3)

- An entry that is present, a write, and bit 11: with one user and not bit 10, clear 11 and set 1. Else take a page, copy, count down unless bit 10, replace, and clear 10. `invlpg` either way. It isn't one more page.
- **For a write `Ready` means that bit 1 is set.** The kernel obeys read-only pages, so `read` into a page that only looked ready would stop it, and `poke` goes past the entry.
- A missing page of a `Back::File` region, all 4096 bytes from the file: for a read, map the file's page with bit 11 and without bit 1. For a write, copy it at once.
  A partly filled last page is always copied, because the rest must read as zeros.
- The order: the place in the page table, then the page from `Node::frame`, then the count. Nothing may ask for memory after the second.
- Mapping a piece's page takes it from what counts as free. It needs no check of its own: when memory gets low, `give_back` has dropped every piece it could before the last 16 MB are touched.

### `Space::protect`

Keeps bits 9 to 11, and never sets bit 1 on an entry with bit 11.

### `lazy` (stage 3)

- `droppable` leaves out pages that programs map. Otherwise `tight` and `alloc_user` promise memory that isn't there.
- `give_back` takes pieces that nobody maps first. It ends at once when nothing can be given back: it is called at every request while memory is low.
- The spare piece is never given out: the next read writes over it.

### `resident`

Counts pages as now, shared ones included, as Linux's RSS does. Ten programs then add up to more than there is.

## Stages

1. **The honest message,** and refusing what can never fit.
2. **Counting, and `fork` that shares.**
3. **File pages mapped directly.**

## Done when

- A `fork` at 128 MB takes under 2 MB, and under 3 ms with KVM. A program that holds 900 of 1024 MB can `fork`.
- After a first round, free memory is the same before and after 1000 `fork`s that write, `exec` or just end.
- Of ten waiting copies of `bash`, the second and later ones take under 500 kB each.

## Tests

Kilobytes are asserted, never milliseconds: GitHub's computers may have no KVM.

- Stage 1. `trouble_is_explained_and_stays_contained`: a program that takes memory without end; the story, word for word, and the next command runs. In `attack`: 12 from a system call when memory is gone, `wait4`
  then finds the child still there, and the size rule through all four calls.
- Stage 2. New sample `pages`, which prints the same here and inside AXIOM: parent, child and grandchild each write to pages the others read; `mprotect` to writable from the other side of a `fork`, for pages that
  could only be read and that couldn't be reached. New test `memory_is_shared_until_written`: that, and free memory falls by less than 2 MB. In `attack`: 9,000 pages 2 MB apart and little memory left;
  a parent that writes after a `fork` that failed; `fork`, then `read` from a file into the shared page; a thread that forks while others wait in `read`, `poll`, at a terminal and at a socket.
  A job of a service begins while a program holds all memory, and AXIOM still turns off. `the_kernel_limits_itself`: a page given back twice.
- Stage 3. In `attack`: `read`, and `clone`'s number for the child, into a page of a file that wasn't touched yet; `mprotect` to writable on a start-up file, write, and the file is unchanged; one page mapped 70,000 times, then the
  file and free memory looked at; a child that reads a page after the file was changed. A file stays right while memory fills up. Ten copies of a program, measured.
- `everyday_linux_programs_agree_with_this_computer` passed with every fault above in the kernel. It proves nothing here.
- Each stage also with `AXIOM_READ_ALL=1`: nothing else runs `Data::Disk`.

## Measured

On the reference machine with KVM and 1024 MB, 2026-12-29, before and after.

| What | Before | After |
|---|---|---|
| `fork` at 128 MB, memory | 131.8 MB | 0.4 MB |
| `fork` at 256 MB, time | 29 to 38 ms | 0.5 to 0.8 ms |
| The largest program that can `fork` | 480 MB | 88% of all memory in the tests, 960 MB by hand |
| Second to tenth waiting `bash`, each | 1,612 to 1,756 KB | 400 to 416 KB |
| A new page; `fork` and `exec` of a small program | 0.85 to 0.96 µs; 1 ms | the same |

## Open questions

- **Do large Windows programs start with the size rule?** Go (`gh`) and Node do. No large Windows program was tried. Default: the rule stays.
- **Does the X11 server outlive a program that takes all memory?** It can be closed like any other. Default: yes, until 48 chooses better.
- **More than 1 GB of memory:** 3 and 5 GB were tried by hand on 2026-12-29. No test does. Default: 40 (real PCs) brings one.

## Not together with

20, stage 4, and 75, stage 6: the same functions.

## Documents to write from

- AMD64 Architecture Programmer's Manual, volume 2, "Page Translation and Protection".
- `docs/ARCHITECTURE.md`, "Memory". Spec 03, "Shared memory". Spec 27, "Contracts".
