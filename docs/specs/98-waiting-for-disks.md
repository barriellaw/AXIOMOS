# 98. A disk that keeps nobody waiting

**Status:** Not built.
**Needs first:** nothing for stages 1 to 4; 39 for a real disk's own queue.

## Why

While AXIOM waits for a disk, nothing else runs: no program, no pointer, no picture. `Disk::ask` in `blk.rs` goes round in a loop until the answer is there, for up to 10 seconds. `docs/STATUS.md` has a save that took 2.2 seconds with
everything standing still, and letters that were lost while the disk was busy. On a disk of a virtual computer that is a nuisance. On the reference PC, with a program of 500 MB read from a USB stick, it is a computer that hangs. Specs 01, 27 and 39 keep
the wait; 39 says that 41 will add queues, and 41 doesn't mention them.

## In scope

- Other programs, the pointer and the screen go on while a program waits for a disk.
- Several requests at once. Reading ahead.
- Saving without standing still.

## Out of scope

- Interrupts from disks. The tick looks 1,000 times a second; see Design.
- The drivers for real disks: 39. A new way of keeping files: 40, which gets what is built here.
- Which program's request goes first: 90, if a game shows that it matters.

## Design

**Wait before the work, not in the middle of it.** The code that reads a file holds things while it does: a `RefCell` of the file, the program's address space, places in `lazy`'s table. Letting another program run there would break the first rule in `AGENTS.md`, in a hundred places. So all that code stays as it is. New is
one function, `lazy::warm`, that is called **earlier**, where nothing is held: it finds out which pieces will be needed, asks the disk for them, and lets others run until they are in memory. Then the old code runs and finds everything there.

**If that fails, today's way still works.** A piece can be given back between the two, there can be no memory to keep it, or a caller can have been forgotten: then `piece` waits on the spot, as now. So `warm` can be left out anywhere without anything being wrong, only slow. That is what makes this safe to build in small steps.

Turned down: switching tasks inside `Disk::ask`. The header of `blk.rs` gives one reason (it can't tell which stack it is on) and stage 1 removes it, but the borrowed things remain. Turned down too: unwinding with "not yet" and starting the call again, which every call with an effect before its first read would do twice.

**Asked on the tick, not told by an interrupt.** `AGENTS.md`: interrupts are off but in `arch::idle`. A request on the reference PC's disk takes about a tenth of a millisecond (**not confirmed**, measure in stage 2), and a tick 1 ms, so somebody who waits alone would lose nine tenths. So the main loop looks at the disks
each time round, and `arch::idle` isn't entered while a request is less than 1 ms old.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/blk.rs` | Requests that are begun and collected later; several slots |
| `system/kernel/src/lazy.rs` | `warm`; the list of pieces on their way |
| `system/kernel/src/task.rs` | `on_own_stack()` |
| `system/kernel/src/arch.rs` | The page fault asks for its piece first; the stack pointer |
| `system/kernel/src/sys.rs` | Reading, `sendfile` and its kin, `execve`: `warm` before the work |
| `system/kernel/src/dev.rs`, `system/kernel/src/main.rs` | `blk::poll` in the loop |
| `system/kernel/src/save/mod.rs`, `system/kernel/src/save/format.rs` | Stage 4: a batch that is written a little at a time |
| `src/lib.rs`, `tests/axiom.rs` | A slow disk, below |

## Contracts

### `blk`

- `begin(disk, sector, len) -> Option<Ticket>`: a read of at most 64 KB. None: no slot is free. `poll()`: looks at every disk and marks what is done. `collect(ticket, out: &[u64]) -> Option<Result<(), i32>>`: None while it isn't; copies into the pages and frees the slot. It asks for no memory.
- **Slots:** 8 for each disk, each with a page for the header and the answer and 16 for data, taken at the start and never freed. A disk whose queue is shorter gets fewer, at least one.
- `read`, `read_pages`, `write` and `flush` keep their shape and go on waiting on the spot. **What `Queue::done` gives them may belong to somebody else:** then they mark that slot and go on waiting for their own.
- `flush` begins only when no write is under way, and none begins until it is done.
- **10 seconds for each request,** counted from its beginning. After that the disk is given up as now, and everything under way on it answers 5. Its slots aren't used again: the device could still write into them.
- The generator hears `random::moment` when an answer is seen, as today.

### `lazy::warm(file: Later, from: u64, len: u64) -> bool`

True: go on, whatever happened. False: the thread is to end (`Task::dying`), so give up.

1. **Not on the thread's own stack: true at once.** `task::on_own_stack()` is whether there is a current task **and** the stack pointer lies in its `stack`. `task::spawn` runs `exec` on the boot stack with a current task set, which is why `try_cur` alone isn't enough.
2. The first piece that isn't in the table is looked for among those on their way (`COMING`, at most 8 for each disk). There: wait for that one. Else `room()` for its pages, then `begin`. No room or no slot: true, and the old way does it.
3. Wait with `task::yield_now(true)` until it is there, never with `block`: a signal must not cut a read from a file short, as on Linux. Then `enter` it.
4. Up to 8 pieces for each call, so that they can be on their way together, and nothing is thrown out to make place for what comes behind it. A larger read is a loop of `warm` and work in the arm.

- **Whoever collects is anybody.** `COMING` belongs to the kernel, not to the thread that asked, which may have been ended. `blk::poll` calls `lazy::landed`, which copies and enters.
- **While a piece is on its way its pages belong to `COMING`** and `give_back` doesn't know them. At most 8 times 64 KB for each disk, so memory can't run out by it.
- A piece that `piece()` needs on the spot and that is on its way: `piece()` waits for that request, and doesn't ask a second time. Two copies of one piece would both be put in the table.
- **Reading ahead:** when a thread's read begins where its last one of that open file ended, and 128 KB went that way, `warm` also begins the next 4 pieces, if there are slots and more than twice `LOW` pages are free. Nobody waits for them. A page fault begins the piece behind its own.

### Who calls it

| Where | What with |
|---|---|
| Read, `pread`, `readv` and `preadv` (0, 17, 19, 295), from an `Open` on a `Data::Later` | Offset and length, piece by piece. The place in the file is moved as today, by the work |
| 40, 326 and the first write to a start-up file, which reads all of it | The same |
| A page fault, before `space().borrow_mut().fault(..)` in `mem.rs` | A short look says whether the page is one of a file that isn't there. **The look is let go before the wait,** and the fault is worked out from the beginning afterwards: another thread may have unmapped it |
| `exec` when a program asks for it | The first 4 KB, and what `PT_INTERP` names |
| Everything else, above all `mem::user` on memory that is a file, and the desktop | Nothing. The old way |

### Saving

`save::tick` runs on the boot stack and has no task, so it can't wait. It becomes a piece of work that does a little in each round: `Save` keeps a `Batch` with the list of names, files (`NodeRef`) and their `State`, and where it is.

- Each round adds up or writes at most 256 KB, begins it with `blk::begin_write`, and returns. Nothing is borrowed between two rounds.
- **A batch counts only if it is a picture of one moment.** Before `finish`, and before each file goes on, the file's `State` is compared with the one in the list. Different, or a name of the batch was given or taken away: **the whole batch is dropped** and begins again when things are quiet. The format allows that: nothing counts until `finish`, and the next batch goes over it.
- Dropped 3 times, or older than 30 seconds: as today, in one go, with everything standing still. Otherwise a program that writes without end would keep everything from being saved.
- `save::now`, `fsync` and `may_stop` finish what is under way on the spot. They answer only when it is flushed.
- When 40, stage 3 is in `dev` by then, leave this stage out: 40 writes in the background by its own rules.

### What a person sees

After 1 second of waiting for a disk that program's window has ` (reading from the disk)` after its title, until it goes on. After the 10 seconds, once: `The disk with your programs has stopped answering. Save what you can to another place and restart.`

## Stages

1. **Slots, `begin`, `poll`, `collect`,** `on_own_stack`. Nothing uses them but the old way, which now begins and waits. Everything passes as before; `blk::self_check` gets 8 reads at once.
2. **`warm` for page faults and reading.** Measured before and after.
3. **Reading ahead.** Kept only where the numbers below get better.
4. **Saving a little at a time.**

## Done when

- With a disk that takes 200 ms for each request, a program that reads 20 MB and one that counts: the counter does at least nine tenths of what it does alone, and the pointer moves at least 30 times a second.
- Saving 200 MB stops no program for more than 20 ms.
- Starting a large program (`kcalc`) from an ordinary disk takes no longer than before.

## Tests

- **A slow disk:** QEMU's `throttle` group on the start-up disk (`iops-total=5`), as `axiom_host::Slow`. It counts requests, so 64 KB is one.
- `a_slow_disk_stops_only_who_reads`: the two programs above; ten threads that fault in the same piece (one request, by the kernel's own count); a thread that is killed while it waits, whose program ends within one request's time.
- `a_disk_that_stops_answering`: QEMU's `blkdebug` or a stopped backend while 8 requests are under way: every reader gets 5 or signal 7 with 27's sentence, and the desktop goes on.
- `a_save_while_somebody_writes`: a program that changes one of two files all the time; after pulling the plug at any write (as `a_power_cut_at_any_write_leaves_a_whole_save` does) the save is one moment's picture.
- Everything once with `AXIOM_READ_ALL=1`, and once with 96 MB of memory, where there is seldom room to keep a piece.
- `attack`: a mapped start-up file read by one thread while another unmaps it, cuts the file short, and forks; `readv` with 1,024 parts across 40 pieces; `pread` with a buffer that is unmapped while its piece is on its way.

## Open questions

- 8 slots? Default: 8. Try 4 and 16 in stage 2 and write the numbers here.
- Should `mem::user` warm what it is about to look at? Default: no, until a program shows that it matters: it is called where things are held.
- With several processors (41)? Default: `COMING` and the slots are under the kernel's one lock, and `warm` lets go of it as every wait does.

## Documents to write from

- [27, files read when needed](27-disk-on-demand.md), "Reading"; [05, files that last](05-persistent-files.md), the log.
- Virtual I/O Device (VIRTIO) 1.2, "Split Virtqueues" and "Block Device".
- QEMU's documentation: `throttle`, `blkdebug`.
