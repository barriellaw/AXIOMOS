# 41. More than one processor

**Status:** Not built.
**Needs first:** 37 for the list of processors.
**Needed by:** 48, 64 (stage 2 only), 65, 68.

## Why

The reference PC has 8 logical processors and AXIOM would use one. A browser runs dozens of
threads. The kernel's safety rests on there being one: `arch::Global` gives out `&mut` to anyone,
`Rc` and `RefCell` are everywhere, and `AGENTS.md` says that is sound only on one processor with
interrupts off.

## In scope

- Starting the other processors and running programs on all of them.
- Keeping the kernel sound while that happens.
- Then, step by step, letting more of the kernel run at once where measuring shows it pays.

## Out of scope

- Different kinds of core in one processor (12th generation Intel and later), several sockets,
  more than 64 processors.
- Real-time promises.

## Design

**First one lock round the whole kernel.** Any number of processors run programs; at most one runs
kernel code. Every rule in `AGENTS.md` stays true, because it was about the kernel. Programs that
compute gain at once.

Making every structure safe on its own first was turned down: it means rewriting `task.rs`,
`fs.rs`, `mem.rs` and `sock.rs` before anything runs, with no way to test halfway.

**But one thing is new, and it is dangerous.** Today, while the kernel reads a program's memory,
no other thread of that program runs. With several processors one does. A size that was checked
can change before it is used. So: **copy first, then check the copy, and never read the program's
memory twice for one decision.** `mem::user` gives a slice into the program's memory, and every
use of it must be looked at.

**Unmapping needs the others to forget.** Each processor remembers page entries. Before a page is
given to anyone else, every processor that may remember it is told and has answered.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/smp.rs` | **new**. Finds, starts and stops processors; messages between them |
| `system/kernel/src/arch.rs` | Each processor gets its own stack, descriptor tables, `TSS`, timer. The kernel lock: taken on entry, let go on return and in `idle`. `Global` checks the lock is held in debug builds |
| `system/kernel/src/task.rs` | `CUR` for each processor; `run_all` picks for one; `load_fx` and `save_fx` as today, on whichever processor |
| `system/kernel/src/mem.rs` | `forget(space, range)` after every change that takes rights away; `user`, `user_mut` reviewed at each call |
| `system/kernel/src/sys.rs` | 203 and 204 (which processors a thread may use), 309, and `/proc/cpuinfo` tell the truth |
| `docs/ARCHITECTURE.md`, `AGENTS.md` | The new rules |

## Contracts

- Processors come from the `APIC` table (types 0 and 9, enabled). Start with INIT, then two start
  messages, each with its waiting time; one that doesn't answer in 100 ms is skipped and logged.
  The start code sits in one page below 1 MB, which the loader sets aside.
- **Lock order** (from stage 4 on), taken only downwards: tasks, address space, file tree, file,
  sockets, devices, memory, log. Write it at the top of `smp.rs`. A debug build panics on a wrong
  order.
- **`forget`:** the sender waits until all have answered. A processor waiting for the kernel lock
  answers while it waits, or two will wait for each other for ever.
- **Files changed through memory** (75, stage 6): `mem::written` and `Space::collect` take a mark off a page, so they
  call `forget` for it before they return; a processor that still holds the old entry would write without setting
  the mark again, and the change would never be saved. A program can also write while its file is being saved:
  take the marks off **before** reading the pages, so that a later write marks them anew and the next save
  has it. Bit 6 is cleared in one step that can't be parted (`lock and`). **Where a page is taken away or its rights
  change,** that isn't enough, because another processor can set the mark once more before the entry goes: swap the
  whole entry out (`xchg`), call `forget`, and read the mark from the old one.
- `sched_setaffinity` (203) keeps the list from here on; 75 answered for one processor.
- Page fault, `clone`, `futex`: the word a futex compares is read once, under the lock that its
  wakers take.
- `Space` counts the processors using it; its last page table is freed only at zero.
- The clock is the same on all: check that the time counters agree within 1 microsecond at start;
  if they don't, use one processor and log it.
- A crash stops every processor first, then writes the message.
- Interrupts stay off in the kernel. The keyboard, screen and timers are looked after by processor
  0.
- Settings: `--cpus N` for `cargo run`. Default 4, or the number this computer has if that is
  less. Tests: 4, and once a night 1.

## Stages

1. **They start and sleep.** `/proc/cpuinfo` shows them. Nothing runs on them.
2. **Copy, then check.** Go through every `mem::user`, `user_mut`, `get` and `cstr` in `sys.rs`,
   `sock.rs`, `wait.rs`, `tty.rs` and `desktop.rs`. List each in this spec's table, with what was
   done. This is useful on its own and can be tested with one processor by changing memory on
   purpose between the two reads.
3. **Programs on all of them, one lock.** `forget` with it.
4. **Split what measuring shows is worth it.** Expected order: pages for programs (each processor
   keeps a small stock), then futex and pipes, then reading files that are in the cache. One at a
   time, each with a number before and after. Stop when gate 1's figure is reached.
5. **Fairness:** threads move to idle processors, but not back and forth; a program the person is
   using goes first.

## Done when

- `cargo test` passes with 1, 2, 4 and 8 processors.
- A build with 8 jobs is at least 3 times as fast as with 1, on 4 cores.
- A program that does only system calls isn't slower than before by more than 10%.

## Tests

- New program `many` in `system/userland/src/bin/`, only for tests: threads that map, unmap and
  touch the same pages; that change a path, a length and a pointer while another thread makes the
  call; that open and close the same file number. For an hour each night, a minute in `cargo
  test`.
- `attack` runs with 4 processors, and gets one step for each kind of call that reads the
  program's memory twice today.
- Compare `many`'s results with this computer's Linux, as `waits` and `locals` do.
- **On the reference PC, by hand. Not run yet.** The night run of `many`; a day's use; `cargo
  build` with 1, 2, 4 and 8 jobs, times written down.

## Open questions

- Use both threads of a core? Default: yes; spec 51, stage 5 decides again, because of what one
  thread can learn about the other.
- How long may a call hold the lock? Default: 1 ms; longer ones (`fork`, large copies) let go in
  between, as `yield_now` allows. Log those over 5 ms in debug builds.

## Documents to write from

- Intel Software Developer's Manual, volume 3: chapters on multiple processors, the local APIC,
  and paging ("Propagation of Paging-Structure Changes to Multiple Processors").
- ACPI Specification 6.5, `MADT`.
- The Rust Reference and the Rustonomicon on `Send`, `Sync` and data races.
