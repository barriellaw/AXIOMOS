# 98. A disk that keeps nobody waiting

**Status:** Not built.
**Needs first:** nothing; 39 for a real disk's own queue.

## Why

While AXIOM waits for a disk, nothing else runs: no program, no pointer, no picture. `Disk::ask` in `blk.rs` goes round in a loop until the answer is there, for up to 10 seconds. `docs/STATUS.md` has letters that were lost while the disk was busy. On a disk of a virtual computer that is a nuisance. On the reference PC, with a program of 500 MB read from a USB stick, it is a computer that hangs. Specs 01, 27 and 39 keep
the wait; 39 says that 41 will add queues, and 41 doesn't mention them.

## In scope

- Other programs, the pointer and the screen go on while a program waits for something it reads.
- Several reads at once. Reading ahead.

## Out of scope

- **Saving.** It goes on standing still, up to 2.2 seconds in `docs/STATUS.md`, until 40 takes its place. Doing today's save in small steps was looked at and turned down: a batch of that log counts only as a picture of one moment, and in steps a file can change under it through mapped memory without any count rising, an old write can land over a new one, and `fsync` can say yes to a file that isn't in it. That is much risk for a format that 40 replaces.
  40 writes in the background by its own rules, and adds writing and flushing in the form of `begin` and `collect` below.
- Interrupts from disks. The drivers for real disks: 39, which implements the contract here.
- Which program's request goes first: 90, if a game shows that it matters.

## Design

**Wait before the work, not in the middle of it.** The code that reads a file holds things while it does: a `RefCell` of the file, the program's address space, places in `lazy`'s table. Letting another program run there would break the first rule in `AGENTS.md`, in a hundred places. So all that code stays as it is. New is
one function, `lazy::warm`, that is called **earlier**, where nothing is held: it finds out which pieces will be needed, asks the disk for them, and lets others run until they are in memory. Then the old code runs and finds everything there.

**If that fails, today's way still works.** A piece can be given back between the two, there can be no memory to keep it, or a caller can have been forgotten: then `piece` waits on the spot, as now. So `warm` can be left out anywhere without anything being wrong, only slow. That is what makes this safe to build in small steps.

Turned down: switching tasks inside `Disk::ask`. The header of `blk.rs` gives one reason (it can't tell which stack it is on) and stage 1 removes it, but the borrowed things remain. Turned down too: unwinding with "not yet" and starting the call again, which every call with an effect before its first read would do twice.

**The tick looks at the disks, 1,000 times a second,** also while a program runs, and so does the main loop each time round. Interrupts of their own aren't needed for that. A request on the reference PC's disk takes about a tenth of a millisecond (**not confirmed**, measure in stage 2), and somebody who waits alone would lose nine tenths of a tick: so
`arch::idle` isn't entered while a request is less than 1 ms old.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/blk.rs` | Requests that are begun and collected later; several slots |
| `system/kernel/src/virtio.rs` | A queue of up to 256, not 128: a full request has 18 parts, so only 7 fit |
| `system/kernel/src/lazy.rs` | `warm`; the list of pieces on their way |
| `system/kernel/src/task.rs` | `on_own_stack()`; the turn ends when a piece has landed |
| `system/kernel/src/arch.rs` | The tick calls `blk::poll`; a page fault keeps its address; the stack pointer |
| `system/kernel/src/mem.rs` | `user_fault` asks for its piece first |
| `system/kernel/src/fs.rs` | One reader at a time for the place in an open file; where the last read ended |
| `system/kernel/src/sys.rs`, `system/kernel/src/exec.rs` | Reading, `sendfile` and its kin, `execve`: `warm` before the work |
| `system/kernel/src/main.rs` | `blk::poll` in the loop; the message about a silent disk |
| `src/lib.rs`, `tests/axiom.rs` | A slow disk, below |

## Contracts

### `blk`

- `begin(disk, sector, len) -> Option<Ticket>`: a read of at most what one slot of that disk holds. None: no slot is free. `poll()`: looks at every disk and marks what is done. `collect(ticket, out: &[u64]) -> Option<Result<(), i32>>`: None while it isn't; copies into the pages and frees the slot. None of them asks for memory, waits or logs: the tick calls `poll`.
- **Slots:** 8 for each disk, each with a page for the header and the answer and 16 for data, taken at the start and never freed. A disk with a shorter queue gets fewer, at least 2. A disk without `PARTS` takes one page for each request: its slots hold 4 KB, there are 64 of them, and a piece of 64 KB is 16 tickets.
- **One slot is kept for requests on the spot** (`read`, `read_pages`, `write`, `flush`, whose shape stays): `begin` says None before it is touched. Otherwise somebody who has to wait on the spot could wait for a slot that only a program can free, and no program runs.
- **What `Queue::done` gives a request on the spot may belong to somebody else:** it marks that slot and goes on waiting for its own. Between two looks it holds no reference into `DISKS`. It never calls `landed`.
- `flush` and `write` begin only when no write is under way. Reads may be.
- **10 seconds for each request,** counted from its beginning. After that the disk is given up as now, and everything under way on it answers 5. Its slots aren't used again: the device could still write into them.
- The generator hears `random::moment` when an answer is seen, as today.

### `lazy::warm(file: Later, from: u64, len: u64, ahead: u32) -> bool`

True: go on, whatever happened. False: the thread is to end (`Task::dying`), so give up. `from` and `len` are cut to the file's end first.

1. **Not on the thread's own stack: true at once.** `task::on_own_stack()` is whether there is a current task **and** the stack pointer lies in its `stack`. `task::spawn` runs `exec` on the boot stack with a current task set, which is why `try_cur` alone isn't enough.
2. For each piece that isn't in the table, at most 8 for one call: is it among those on their way (`COMING`)? Else `room()` for its pages, then `begin`. No memory: true, and the old way does it. **No slot: the pages go back, and it waits for one with others running,** it doesn't go the old way.
3. Wait with `task::yield_now(true)` **until none of these requests is in `COMING` any more, whatever became of them.** Never "until the piece is there": a read can have failed, and a piece that came can have been given back already. This is a wait that goes round `rest` on purpose: neither a signal nor a stop cuts a read from a file short, as on Linux; signal 9 does.
4. A larger read is a loop of `warm` for 8 pieces and work, in the arm.

- **Only `landed` enters a piece.** The main loop calls it after `blk::poll`, never the tick: it collects, and enters or, after an error, frees the pages. `COMING` belongs to the kernel, not to the thread that asked, which may have been ended.
- **While a piece is on its way its pages belong to `COMING`** and `give_back` doesn't know them. At most 8 times 64 KB for each disk, so memory can't run out by it.
- A piece that `piece()` needs on the spot and that is on its way: `piece()` waits for that request, takes it out of `COMING` and enters it itself. It doesn't ask a second time. Two copies of one piece would both be put in the table.
- **Reading ahead:** `ahead` more pieces behind the last are begun and not waited for, if there are slots and more than twice `LOW` pages are free. `Open` remembers where its last read ended and how much went that way without a gap: from 128 KB on, `ahead` is 4. A page fault has 1.

### Who calls it

| Where | What with |
|---|---|
| Read, `pread`, `readv` (0, 17, 19), from an `Open` on a `Data::Later` | Offset and length, piece by piece |
| 40, 326, and the first change to a start-up file, which reads all of it | The whole file, 8 pieces at a time, before anything is borrowed. When it is larger than what the cache may keep, that is no use: then not at all |
| A page fault, in `arch.rs` and in `user_fault`, before the space is borrowed for `fault` | A short look says whether the page is one of a file that isn't there. **The look is let go before the wait,** and the fault is worked out from the beginning afterwards: another thread may have unmapped it. False: as when the thread is ended there today |
| `exec` when a program asks for it | The first 4 KB; then, inside, what `PT_INTERP` names, at a place where nothing is held |
| Everything else, above all `mem::user` on memory that is a file, saving, and the desktop | Nothing. The old way |

- **The address of a page fault is read once,** from CR2, before anything can wait, and handed on. Today it is read again behind (`arch.rs`, `task.rs`, `sys.rs`); by then another program's fault may have changed it.
- **A read that moves the place in the file is one at a time for each `Open`:** in a loop with waits two threads, or a parent and its child, would else get every other piece. Others wait until it is done; `pread` doesn't. The same for `readv`.
- The program's buffer goes through `mem::user_mut` again after each wait.

### What a person sees

After 1 second of waiting for a disk that program's window has ` (reading from the disk)` after its title, until it goes on. When the start-up disk is given up, once: title `The disk stopped answering`, text `The disk with your programs has stopped answering. Save what you can to another place and restart.` It is put aside and shown by the main loop, as `TELL` is.

## Stages

1. **Slots, `begin`, `poll`, `collect`,** `on_own_stack`, the address of a fault. Nothing uses them but the old way, which now begins and waits. Everything passes as before; `blk::self_check` gets as many reads at once as there are slots.
2. **`warm` for page faults and reading.** Measured before and after.
3. **Reading ahead.** Kept only where the numbers below get better.

## Done when

- With a disk that takes 200 ms for each request, a program that reads 20 MB and one that counts: the counter does at least nine tenths of what it does alone, and the pointer moves at least 30 times a second.
- Three programs that read at once keep a fourth from nothing.
- Starting a large program (`kcalc`) from an ordinary disk takes no longer than before.

## Tests

- **A slow disk:** QEMU slows it when the desktop is there, over QMP with `block_set_io_throttle`, as `typed_while_slow` does; from the start it would slow the firmware and the loader as well. `iops` 5 counts requests, so 64 KB is one. Almost no bytes a second is a disk that has stopped answering.
- `a_slow_disk_stops_only_who_reads`: the programs above; ten threads that fault in the same piece (one request, by the kernel's own count); a thread that is killed while it waits, whose program ends within one request's time; more readers than slots, and a save among them.
- `a_disk_that_stops_answering`, with all slots under way: every reader gets 5 or signal 7 with 27's sentence, and the desktop goes on. With `blkdebug`, which gives errors: the same, for that piece alone.
- `two_read_one_file`: a parent and its child read by the same number: every byte comes once, and each answer is one stretch of the file.
- Everything once with `AXIOM_READ_ALL=1`, and once with 96 MB of memory, where there is seldom room to keep a piece.
- `attack`: a mapped start-up file read by one thread while another unmaps it, cuts the file short, and forks; two programs that fault all the time at different addresses, one of them at a bad one: the sentence names its own address; `readv` with 1,024 parts across 40 pieces; `pread` with a buffer that is unmapped while its piece is on its way.

## Open questions

- 8 slots? Default: 8. Try 4 and 16 in stage 2 and write the numbers here.
- Should `mem::user` warm what it is about to look at? Default: no, until a program shows that it matters: it is called where things are held.
- With several processors (41)? Default: `COMING` and the slots are under the kernel's one lock, and `warm` lets go of it as every wait does.
- `preadv` (295) isn't there today. Add it? Default: not here.

## Documents to write from

- [27, files read when needed](27-disk-on-demand.md), "Reading".
- Virtual I/O Device (VIRTIO) 1.2, "Split Virtqueues" and "Block Device".
- QEMU's documentation: `block_set_io_throttle`, `blkdebug`.
