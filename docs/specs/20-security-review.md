# 20. Finish the system-call security review

**Status:** Not built.
**Needs first:** nothing. Do it again, in part, after every spec that adds system calls.

## Why

`AGENTS.md`, under "Kernel":

> The security work so far covered clone, signal handlers, exec, mremap, brk, waiting reads
> and writes, and `write_at`. It was not an audit of every system call. Treat the kernel as
> safe for trusted programs only.

`docs/STATUS.md` repeats it: "Run trusted programs only." AXIOM's purpose is to run programs
from anywhere, including downloaded ones. Until the review is finished, any one of them can
be the program that stops the whole system.

The `attack` test in `tests/axiom.rs` proves specific refusals. It does not show which calls
have never been looked at.

## In scope

- Reading every arm of `sys::call` against a written checklist, and recording the result.
- Limits on the kernel memory one program can use up.
- A random-call test that runs on every `cargo test`.
- Fixing what is found, each fix with an `attack` step.

## Out of scope

- Users and permissions (who may open which file). Specs 50 and 51.
- Defences against a program attacking *another program* through shared files or signals.
  Every program is user 0 today.
- The translators. `winrun`, `dosrun` and the others are ordinary programs; a hostile
  Windows program can crash `winrun`, and that harms only itself.
- Side channels in the processor. Spec 51, stage 5.

## Design

**The standard is: no program can make the kernel panic, hang, or read or write memory that
is not its own.** A panic counts as much as a leak, because in AXIOM a kernel panic takes
every program with it.

**Two methods, because each misses what the other finds.** Reading finds wrong logic.
Random calls find what nobody thought to read for.

**The record is a file in the repository**, so "was this call reviewed?" has an answer.

## Where it goes

| File | Change |
|---|---|
| `docs/SECURITY.md` | **new**. One row per system call: what it takes from the program, date reviewed, what was found, the `attack` step that covers it |
| `system/kernel/src/sys.rs`, `mem.rs`, `fs.rs`, `task.rs`, `desktop.rs` | Fixes |
| `system/userland/src/bin/storm.rs` | **new**. The random-call program; `put` to `programs/storm` |
| `tests/axiom.rs` | More `attack` steps; a new test `a_storm_of_calls_is_survived` |
| `AGENTS.md` | When done, replace the paragraph quoted above with what is true then |

## Contracts

### The checklist, for every arm of `sys::call`

1. **Every address goes through `mem::user`, `mem::user_mut`, `mem::get`, `mem::put` or
   `mem::cstr`.** No `as *const` on a program's number anywhere in the arm or what it calls.
2. **Every number used as an index, a count or a size is bounded before use.** Look
   especially for the same argument being narrowed in one place and not another.
3. **Sums and products of program-supplied numbers cannot wrap into something small.** The
   kernel's release profile (`system/kernel/Cargo.toml`) does not turn overflow checks on,
   so `a + b` wraps silently. Use `checked_add`, `saturating_mul` and friends, as
   `sys::deadline` and `Elf::parse` already do.
4. **After anything that waits** (`task::block`, `task::yield_now`, `Open::wait`), buffers
   are checked again with `mem::still`, and no `Global::get()` reference or `RefCell` borrow
   is still held.
5. **No loop's length is set by the program without a cap**, because interrupts are off in
   the kernel and a long loop stops everything.
6. **Memory the kernel allocates because a program asked has a limit per program.**
7. **A failure part-way leaves nothing half-made** (a file number given out for an object
   that then failed to build; a region added but not mapped).
8. **Nothing the program can pass makes an `unwrap`, `expect`, slice index or `RefCell`
   borrow panic.**

### Things seen while writing this roadmap

Found by reading `sys.rs` on 2026-12-26. Item 1 was confirmed by running it, and is fixed. The
others have not been confirmed by running them. For each:
write the `attack` step first, watch it fail, then fix.

| # | Where | What |
|---|---|---|
| 1 | `call`, arm 72 (`fcntl`), commands 1 and 2 | `file(a[0])` looks the file up with the number narrowed to 32 bits (`fd as u32 as usize`), then `fs.borrow()[a[0] as usize]` indexes with the full 64 bits. A file number of `1 << 32` passes the first as file 0 and indexes far past the end in the second, which is a kernel panic. **Fixed 2026-12-26**: both use the narrowed number. The `attack` step is "A file number with bits above the 32 that count" |
| 2 | Arms 23 (`select`), 202 (`futex`), 285 (`fallocate`), 230 | Unchecked `s * 1_000_000_000 + ...` and `a[2] + a[3]` on program numbers. 285 is done (spec 23). They wrap rather than panic today; check each wrapped result is harmless, then make them checked anyway |
| 3 | `fs::Node::write_at` and `truncate` | The limit is "no more than a third of free memory per call". Many files, or many calls, can still take all memory, including the 16 MB `mem::alloc_user` keeps back for the kernel, because file data comes from the kernel's heap and not through `alloc_user`. A kernel allocation that fails ends in a panic |
| 4 | `task::add`, `sys::clone` | Each thread takes a 40 KB kernel stack (`STACK` in `task.rs`) and each process a `Proc` with a 65-entry action table. Nothing limits how many |
| 5 | `mem::Space::add` | The region list grows by one for every mapping with different permissions. Nothing limits it (Linux stops at 65530) |
| 6 | `fs::pipe`, `What::Event`, `memfd_create` (319) | Each is kernel memory per object, limited only by the 4096 file numbers per program, times the number of programs. Since stage 3 of 24 a number is refused with less than 12 MB free |
| 7 | Arm 18 (`pwrite64`) | `user(a[1], a[2] as usize)` has no cap, where arms 0, 1 and 17 cap at `1 << 30`. The check walks page by page and stops at the first bad one, so it is bounded by what the program has mapped; confirm, then cap it like the others |
| 8 | `exec::exec` | Addresses are not random: a position-independent program always loads at `0x5555_5555_4000`, the stack always ends at `USER_TOP`, `Space::gap` is deterministic. This does not break the standard above but makes any other mistake easier to use. Stage 5 |

### Limits to add (item 6 of the checklist)

| Thing | Limit | Answer when passed |
|---|---|---|
| Threads and processes in the whole system | 4096, and with 24 one for each MB of memory if that is less | `clone` answers 11 |
| Regions in one program | 65530 | `mmap` and `mprotect` answer 12 |
| Bytes held in files a program created, pipes and other kernel objects | Total kernel-side use never lets free memory fall below 32 MB | The call answers 28 or 12 |
| Open files in the whole system | 16384 | 23 |

Implement the memory limit at the one place all such allocations can be counted. The
simplest is in the kernel allocator (`GlobalAlloc for Kernel` in `mem.rs`): when free memory
is under the reserve and the caller is inside a system call (`task::try_cur()` is some),
return null for large requests. Then find every place a failed allocation would panic on
that path and make it return an error instead: `Vec::try_reserve` in `Node::write_at`,
`truncate`, pipes and `cstr`. Small allocations (under a page) may still dip into the
reserve; that is what it is for.

### The random-call program

`/programs/storm SEED COUNT` (it looks for crashes; wrong answers are 100's):

- A fixed pseudo-random sequence from the seed (so a failure can be repeated).
- Each round: pick a call number from the Linux numbers 0 to 460 and AXIOM's `0xA000` to
  the highest in use, weighted towards calls that exist; pick each argument from: 0, 1, -1,
  small numbers, a valid file number, an address inside a buffer it owns, an address just
  below the end of that buffer, an unmapped address, a kernel address
  (`0xFFFF_8000_0000_0000` and up), `USER_TOP`, values with only high bits set, and fully
  random.
- Never called: 60 and 231 (exit), `0xA006` (power), 62 with targets other than itself or
  its children, 57/58/56 more than 64 times in total.
- It runs each batch of 1000 rounds in a child process, so a signal that ends the child is
  expected and counted, not a failure. It prints `storm <seed>: <n> rounds, <k> children
  ended by signals` and exits 0.
- A window it happened to open is closed when the child ends (`desktop::program_gone`).

## Stages

1. **`docs/SECURITY.md` with every call listed and marked "not reviewed".** The `storm`
   program and its test, with whatever it finds fixed.
2. **The items seen above**, each with its step.
3. **The read-through**, arm by arm, in file order, filling the record.
4. **The limits.**
5. **Random addresses** for the program, its loader, the stack top (within 16 MB below
   `USER_TOP`) and the mapping area, from `fs::random`. Check that `Elf::fits` still holds
   after the shift, and that the tests which compare output with this computer still pass.

## Done when

- Every row of `docs/SECURITY.md` has a date and either "nothing found" or a fix and a step.
- `storm` runs 200,000 rounds across 20 seeds in the test with no `KERNEL PANIC` and the
  script finishing.
- A program that tries to use all memory (files, pipes, threads, regions, in turn) is
  refused with an error each time, and afterwards the shell still starts a new program.
- `AGENTS.md` and `docs/STATUS.md` say what was reviewed and when, in place of today's
  warning. They keep a warning if anything remains.

## Tests

- `attack`, new steps (each passes a value, expects an error, and the kernel must survive):
  - Done: `fcntl` commands 1 and 2 with `(1 << 32) | n`. Unlike the other steps, an open `n`
    must succeed, because Linux ignores the upper bits; a closed `n` gets error 9.
  - `select` with a time of `u64::MAX` seconds; `futex` wait with the same; Done: `fallocate`
    with offset and length that sum past `u64::MAX`.
  - `pwrite64` with length `1 << 62`.
  - Loop: create files of 16 MB until an error; expect 28; then `fork` and `exec` still work.
  - Loop: `clone` threads until an error; expect 11.
  - Loop: map single pages with alternating permissions until an error; expect 12.
  - Loop: `pipe` until an error, in 64 children at once.
- New test `a_storm_of_calls_is_survived`: the test writes a script of 20 lines,
  `/programs/storm 1 10000` to `/programs/storm 20 10000`, then `echo still here`. (Scripts run in
  `/axiom/shell`, which has no loops until spec 25.) Assert
  `still here` and no `KERNEL PANIC`. Keep it under the 50-second limit `finish` allows; lower
  the count rather than raise the limit.
- When `storm` finds a panic, turn the failing call into a named `attack` step before
  fixing, so it can never come back unnoticed.

## Open questions

- **Should `storm` run a different seed each time, to keep finding things?** Default: fixed
  seeds in `cargo test` so a red run can be repeated; a separate
  `cargo test --test axiom storm_long -- --ignored` with a seed from the clock, printed
  first.
- **The reserve size.** Default: 32 MB. The kernel keeps 16 MB today
  (`alloc_user`); the extra is for the kernel's own work while a program is at its limit.
- **Does turning overflow checks on in the kernel help or hurt?** It turns silent wraps into
  panics, which are worse in a kernel. Default: leave off; fix the arithmetic.

## Documents to write from

- `AGENTS.md`, "Kernel". `docs/EXTENDING.md`, "A Linux system call".
- Linux manual pages for each call's documented errors, so that refusals use the right
  number.
