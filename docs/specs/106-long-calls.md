# 106. Nobody waits for a long call

**Status:** Not built.
**Needs first:** nothing.

## Why

The kernel carries out a call without a break, with interrupts off. What a program calculates itself is cut after 5 ticks (`SLICE` in `task.rs`); a call isn't, however long it takes. `docs/STATUS.md` has what that costs, all measured:

- 200 threads that each read 64 MB from `/dev/zero` in one call kept the screen still for 12 seconds (2026-12-30).
- A program that starts another and waits for it takes 1 ms each time (2026-12-29). A script with 1,000 small programs in it spends a second on nothing.
- A pipe passes 64 MB a second: one full pipe, 64 KB, for each tick (2026-12-28).
- Sound breaks off when a program reads 100 MB or more at once, or a file grows past about 200 MB, which copies it in one go (57 ms).

The second and third have one likely cause, read in the code and **not measured**: the kernel sleeps although there is work. `run_all` says that nothing happened when every thread's turn ended with waiting, and `main.rs` then calls `arch::idle` until the next tick. But a thread can do much and then wait. The writer
fills the pipe and waits, the reader empties it and waits, both turns count as idle, and the 64 KB that moved count for nothing. With a new program it is the same: `run_all` walks a copy of the list, so a child that was made in this round isn't in it, and its parent waits.

## In scope

- Finding out which calls take long, by a measurement that anybody can repeat.
- No sleep while there is work. Long reads and writes that let others go on in the middle, and then other calls, longest first.

## Out of scope

- Whose turn is next, waking at the exact time, and a round that ends after 5 ms however many threads there are: 90. Several processors: 41. Waiting for a disk: 98; for saving: 40.
- Interrupts inside the kernel. The rule in `AGENTS.md` that they are off is what makes `arch::Global` sound.
- A thread's turn while it calculates. It stays 5 ticks.

## Design

**A thread's first wait in a call isn't idle.** Up to there it did something: it came back from the last wait, ran, and called. So another round is due before the kernel may sleep. Only when it looks again within the same call and still has to wait was the turn idle. That is one place, `rest` in `task.rs`. The other way would be to
raise a count wherever something changes that somebody may wait for. There are dozens of such places, and each one forgotten would be a millisecond that nobody finds.

**It can't go round for ever.** A thread that only waits costs one more round for each call it makes, and none after that.

**A long call gives way by the clock, not by bytes.** 1 MB from memory takes 0.3 to 1 ms by the figures above, from a disk far more. The call asks after each piece how long this turn has lasted.

**A program notices nothing.** Linux never cuts a read from an ordinary file short because of a signal, and programs rely on it. So a signal waits until the call is done, as today. Only a thread that is being ended leaves in the middle.

**A place in a file is claimed, not locked.** A call that will read or write in pieces first says which part of the file is its own, in one step: the file's place moves to behind it, and for a file that gets longer, its length too. Then it does the pieces, and nobody has to wait for it. A lock would be simpler to think of, and wrong here: a program that is stopped by another of its threads would keep it,
and everybody who writes to that file would hang, the watcher over services among them.

**What that costs** is that others can see a long write half done, and at the end of a file zeros where the rest will be. Two long writes to the *same* place can end up mixed, in pieces of 256 KB, where Linux would leave one of them whole. Programs that share a file so take a lock on it. The save disk can get such a half too, and keeps it if AXIOM is turned off at that moment; today one `write` is there whole or not at all. All three are written down in `docs/STATUS.md`. `save` doesn't wait for a writer: one that is stopped would hold it up for ever. What programs do rely on holds: two threads that read through the same open file never get the same bytes,
and two that append never write over each other.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/task.rs` | `Task::fresh`, `Task::useful` in `yield_now`; the end of `run_all`; `lasted()` and `pause()`; the longest stretches (stage 1) |
| `system/kernel/src/sys.rs` | `syscall` sets `fresh` and measures; `read`, `write`, `readv`, `writev` and `getrandom` (318) in pieces |
| `system/kernel/src/fs.rs` | `Open::claim`; `Node::extend`; large files as `Data::Shared`; a writer to a pipe or to either end of a pseudo-terminal is `fresh` after each piece, and has only the next piece checked |
| `system/kernel/src/sock.rs`, `system/kernel/src/net/inet.rs` | Whoever sends or receives a long piece is `fresh` after each |
| `system/kernel/src/driven.rs`, `system/kernel/src/driven/words.rs`, `src/line.rs`, `tests/driven.rs` | A question `rounds`: how many there have been (stage 1) |
| `system/userland/src/bin/waits.rs` | Three more tests of its kind: `spawns`, `pipes`, `holds`. Its first line says that it prints no times; that changes |
| `tests/common/mod.rs` | Gathers `target/axiom-held.txt`, as it does `axiom-missing.txt` |
| `tests/axiom.rs` | The tests below, and steps in `attack` |

## Contracts

### Measuring

A turn isn't a call: many short ones fit into one turn. So `syscall` measures each call by itself, and not its whole length but the longest stretch in which nobody else had a turn: a stretch begins when the call does or when it gets its next turn, and ends when it gives way or is done. Page faults that read a file are measured in the same way, all together.
The kernel keeps the longest stretch in a table of fixed size: one place for each number up to 511, one for all others, one for page faults. A number is whatever a program says, so nothing may grow with it. From 2 ms on it says a new longest one with `log!`, once for each doubling:

`[axiom] call 0 kept everybody waiting for 57 ms`

No name of a program or a file is in it. `cargo test` gathers these lines in `target/axiom-held.txt`: the number, the longest time, the test. Without KVM everything takes longer, so the file says in its first line whether there was KVM.

`waits spawns N` starts `/bin/true` or, without it, itself with nothing to do, `N` times one after the other, and prints microseconds for each. `waits pipes MB` passes so many through a pipe between two programs in pieces of 64 KB and prints MB a second. `waits holds THREADS MB` reads from `/dev/zero` in so many threads, all into one buffer (200 of their own wouldn't fit into 1 GB), while one more thread sleeps for 1 ms again and again and prints the longest time it was kept. `waits holds THREADS MB alone` leaves that thread out: it goes back to its program in each round, where a tick can come in, and so hides what happens without it.

### No sleep while there is work

- `Task::fresh: Cell<bool>`. `syscall` sets it before the call is looked at, and so does whoever makes a thread.
- `Task::useful: Cell<bool>` is new, and `run_all` goes by it in the place of `idle`. `yield_now(idle)` sets it: true when `idle` is false or `fresh` was still true; then `fresh` becomes false. All ways to wait end there: `rest`, `Task::stop`, and the parent in `clone` that waits for a `vfork`.
- **`Task::idle` keeps its meaning,** that the thread waits: `/proc` shows `S` or `R` by it. A program in `sleep 100` gives way once and then has no turn for 100 seconds; if `idle` said that this turn did something, it would show as running all that time.
- A call that moved something and waits again in the same call sets `fresh` again: a pipe's writer after `Pipe::put`, a writer to either end of a pseudo-terminal, a socket's sender after each piece, a receiver that waits for all (`MSG_WAITALL`).
- `run_all` also says yes when a thread was added in this round: the list is longer at the end than its copy was, before those that are done are taken out.
- `doze` is unchanged: its thread is `asleep` and gets no turn. The round in which it falls asleep was useful. A program that sleeps 1,000 times a second costs 1,000 more rounds.
- 90 changes who comes next and how long a round lasts. There `run_all` answers until when the processor may rest. With both built, a round in which some turn was useful answers "not at all". Whoever builds second reads the other spec first.

### Long reads and writes

```rust
/// How long the current turn has lasted, in nanoseconds.
pub fn lasted() -> u64
/// In the middle of long work: lets the others go on if this turn has lasted for `HELD`. Asks for keys and the mouse first. Error 4 only when `Task::dying` says so.
pub fn pause() -> Result<(), i32>
```

In `fs.rs`:

```rust
/// Takes the next `len` bytes for this call alone, at the place of this open file, or at the file's end (`O_APPEND`). Where they begin, and how many they are.
pub fn claim(&self, len: u64, writes: bool) -> Result<(u64, u64), i32>
/// Makes the file at least so long, with zeros, or says no and changes nothing.
pub fn extend(&self, len: u64) -> Result<(), i32>
```

- `HELD` is 500,000 ns. With 200 threads in long calls a round then takes 100 to 150 ms and not 12 s. **Not confirmed** as the best number: stage 3 measures 250,000, 500,000 and 1,000,000 and writes down what each costs in speed and gives in time.
- **`pause` calls `ps2::listen` before it gives way.** Ticks come in only while a program calculates and in `arch::idle`. With all threads in long calls neither happens: `run_all` is always busy, nobody goes back to a program, and the pointer would stand still however short the turns are. Sound needs nothing: `run_all` calls `snd::poll` after each turn.
- `pause` isn't `give_way`: that one fails when a signal waits, and `/dev/random` needs it so. `pause` goes on until the work is done, or until `Task::dying`: that is true as soon as 9 has come. `Task::killed` would be too late, because it is set only when some thread of the program ends its call. Where a program is ending already (stage 4) `dying` is always true: there `pause` still gives way, and its answer isn't looked at.
- A program that is stopped in the middle, by another of its threads, rests there and goes on later. It holds nothing that others need.
- This is for ordinary files, `/dev/zero`, `/dev/full` and `getrandom`, in `sys.rs`: 0, 1, 17, 18, 19, 20, 318. A piece is 256 KB. A call with no more than that goes the way it goes today, in one step. **One call does 1 GB at most,** also 18, which has no limit today, and all parts of `readv` and `writev` together, added up as `total` in `sock.rs` does: a part can claim to have any 64-bit length, and checking all of the buffer first is what catches that now.
- **The buffer is checked piece by piece,** each right before it is used, the first one too: `user_mut` or `user` for the next 256 KB only. Today `read` checks all of it first, which brings every page of it into memory: at about 0.9 µs for each new page (26) that is 15 ms for 64 MB, and 240 for the 1 GB that a call may ask for. So `Open::read` gets one piece at a time, with a place. **A claimed piece is written with `Node::write_at`,** never through `Open::write`: that looks up the end anew with `O_APPEND`, and it would be behind the part that was claimed.
  What fails at the first piece is the error, at a later one the end: the answer is what was done before it. For a pipe or a pseudo-terminal at most 64 KB of a reader's buffer are checked, and of a writer's only what goes in next, before the first piece and after each wait: today all of it is checked again after every wait, up to 1 GB for each 64 KB.
- `pause` comes between two pieces, never after the last: a program that calculates and reads a little in between keeps its 5 ticks.
- **A read or write by place** claims nothing, but for 18 on an `O_APPEND` file: that writes at the end, as today and on Linux, so it claims the end, and leaves `off` alone. **A read that goes on from the file's own place** claims: `off` moves at once to behind what it will read, which is no more than the file has now. A write that isn't `O_APPEND` does the same for all of its length.
- **When a call ends early,** because the file became shorter, memory went, or 9 came, `off` goes back to where it really ended, but only if it still is where this call had put it. Otherwise somebody has moved it since, and it stays: what this call hadn't read then is read by neither.
- **A write that makes the file longer** calls `extend` for its whole length before the first piece. That needs memory once and not with each piece: `grow` would otherwise double again and again, or, where twice the size doesn't fit, copy the whole file for every 256 KB. With `O_APPEND` the claimed part begins at the end as it was, so another writer's lies behind it. When such a call ends early, the file is made shorter again only if **nobody else changed it since the call began:** before each piece it compares `ver` with what its own last piece left. The same length proves nothing, since somebody may have written into the claimed part and been told yes. It goes through `Node::truncate`, which asks for the seal `SHRINK`. Otherwise zeros stay. `extend` and that cut raise `ver` and call `changed()`, or `save` misses them.
- **From 16 MB on a file is `Data::Shared`,** made so by `extend`, `write_at` and `truncate`, whatever the size of the call: its missing pages read as zeros and are made when they are written, so making it longer takes no time, and its pages never move. Otherwise a file that grows by small writes, or by 40, would still be copied each time it doubles. Smaller ones stay as they are; `extend` fills at most 16 MB with zeros there.
  - **Longer isn't free.** `extend` and `truncate` refuse with 28 whatever `grow` refuses today, by the whole new length. Otherwise anybody could make a file of 16 MB one of 1 TB; `save` would count its full length, say that the disk is full, and keep nothing for anybody from then on. Only memory without a name (where `seals` is something) may be longer than there is room, as today.
    There is such a way already: map a kept file shared for reading, which makes it `Data::Shared`, then `ftruncate`. It is closed with this.
  - **Memory has to come back.** Today `Pages::cut` keeps every page until the file is gone, since a program may have it mapped. A log of 500 MB that is emptied would keep 500 MB. `Pages` remembers whether **`Node::page`** ever gave out one of its pages: that is where page faults and `futex` get them. (`Node::frame` is for files of the start-up disk, and `Pages::page`, which `write` uses, gives them to nobody.) As long as it hasn't, `cut` gives pages back; afterwards never again.
  - **Not confirmed** that nothing gets slower: `Data::bytes` copies such a file where it borrowed before. Notes and `Node::read` use it; starting a program and `save` don't. Measure opening one in Notes, and `cp`.
- **Limits and seals cut first, as today,** then the claim is made: to the program's own limit, and under `GROW` to the whole pages before the end. Only when nothing is left it is `TOO_LONG`, or 1 for the seal. A seal can still come in between: then that is the end.
- Whoever makes the file shorter in the middle of a long write finds it longer again afterwards, with zeros where nothing was written since. `ftruncate`, `O_TRUNC` and `replace` wait for nobody.
- **`readv` and `writev`** claim once, for all their parts, and count pieces over all of them. Today `writev` to a file is one step; up to 256 KB it stays one.
- **40 and 326** copy at most 1 MB at once and stay uncut. To an ordinary file nothing gives way between reading its place and setting it. But 40 to a socket, a pipe or a pseudo-terminal can wait in between, and then sets the place to what it was plus what it sent, whoever has moved it: a fault of today, by which two get the same bytes. From now on it sets it only if it still is what it read.
- **98 plans a turn for each open file** (`Open`), for the same reason as here. With `claim` it needs none for reading and writing. Whoever builds second uses what the first one built.
- Between two pieces nothing is kept of what `lazy.rs` found. The rule that nothing may ask for memory between finding a piece and having copied from it holds inside `read_at`, as today.

### Other calls

Stage 4 takes `target/axiom-held.txt` from a whole `cargo test` with KVM and goes from the longest down, until none is over 10 ms. Those that are known now:

| Call | What holds | What to do |
|---|---|---|
| The end of many programs at once (`finish`) | 100 to 146 ms for 300 without KVM (`STATUS.md`) | Measure with KVM first. One `finish` can't be cut: the rule in `AGENTS.md` wants all children moved before any signal goes out |
| `exit` or `munmap` of a program with much memory | Giving back each page | Measure. Pages in pieces of 2,048, with `pause` between them only where the space is no longer in use |
| The first change to a large file from the start-up disk (`change`), and turning a large `Own` or `Later` one into `Data::Shared` (`share`) | Copies all of it at once, with both in memory | Measure. From 16 MB on make `Data::Shared` of it at once, in pieces, with its old contents valid until the last |
| `fork` of a large program | Going through its page table | Measure. Not cut: another thread could change what is being copied |

A call that can't be cut without giving up a promise stays as it is, with its reason and its time in `docs/STATUS.md`.

## Stages

1. **Measuring:** the longest turns, `waits`, the file. Then both suspected causes are tried by hand, and what comes out is written into `docs/STATUS.md`, also when it was something else.
2. **No sleep while there is work.**
3. **Long reads and writes give way.** Large files as `Data::Shared` first, then the pieces: the other way round writing would get slower.
4. **Other calls,** one at a time, longest first.

## Done when

- `waits spawns 1000` takes less than half a millisecond for each, and `waits pipes 1000` passes at least 500 MB a second, on the computer that measured 1 ms and 64 MB. If stage 1 shows that these can't be reached, the numbers here are changed with the reason, before stage 2 is called built.
- While 200 threads read 64 MB each from `/dev/zero`, the pointer moves at least 5 times a second, also with `alone`, and a sound that plays has no gap.
- A computer where nobody does anything sleeps as much as before: rounds a second with an empty desktop, before and after, differ by less than a tenth.
- `target/axiom-held.txt` has no line over 10 ms that `docs/STATUS.md` doesn't explain.

## Tests

- `starting_programs_is_quick`, `a_pipe_is_quick`: with a wide limit, a quarter of what "Done when" asks, because other tests run beside them. Without KVM only that they end.
- `a_long_read_lets_others_go_on`: `waits holds 4 64`; the sleeping thread is never kept for more than 50 ms with KVM. Then `waits holds 200 64 alone`, during which keys are typed: they arrive before it ends.
- `two_threads_read_one_file`: a file of 64 MB with a number in every 8 bytes, read by 4 threads through one open file: every number comes once.
- `two_threads_append`: 4 threads append 8 pieces of 4 MB, each full of its own number: every piece is whole.
- `a_signal_doesnt_cut_a_read`: a timer rings every millisecond, without `SA_RESTART`, while two threads each read 64 MB through one open file: both answer 64 MB.
- `nobody_waits_for_nothing`: an empty desktop for 2 seconds; the answers to `rounds` before and after differ by less than 2,500 (one for each tick is 2,000).
- `sleeping_is_not_running`: a program in `sleep` is `S` in `/proc`, also one that waits for a futex.
- `a_file_gives_its_memory_back`: 200 MB written in one call, emptied, and `memory` on the line of 101 says so.
- `attack`: a second thread unmaps the buffer in the middle of a long read and of a long write; one makes the file shorter in the middle of a long write, which then has the length that the write gave it; one moves the place with `lseek`, and it stays there; a program stops itself with 19 from a second thread in the middle of a long append, while another program appends to the same file and isn't kept waiting; 9 in the middle of a read of 1 GB by 200 threads, after which all are gone within a second;
  a file of 20 MB mapped shared, touched, cut to 0, while another program takes memory: the old mapping gives signal 7 or zeros, never somebody else's bytes; `ftruncate` of a file of 20 MB to 1 TB, which is 28, after which another file is still saved; a write by place into the part that another one claimed and then left early, whose bytes stay; `readv` with 1,024 parts of 1 MB in the same memory, and with parts whose lengths add up to more than 64 bits; a write of 1 GB to a file when only 100 MB are free, which answers 28 and changes nothing; calls with numbers from 512 to 4 billion, after which the kernel has as much memory as before.
- Each stage once more with `AXIOM_READ_ALL=1`.

## Open questions

- Should `pause` also look whether a key or a click waits, and give way sooner? Default: no. `HELD` is short enough, and a second rule is one more to keep.
- Does a call's time belong to the program's turn when 90 divides the processor by families? Default: yes, `cpu_ns` counts it already.
- `HELD` when AXIOM runs without KVM, where everything takes 10 to 50 times as long? Default: the same; the pieces are smaller in bytes then, by themselves.

## Documents to write from

- [90, speed while playing](90-speed-while-playing.md), [98, waiting for disks](98-waiting-for-disks.md) and [26, shared pages](26-shared-pages.md), for what holds between two pieces.
- `AGENTS.md`, "Kernel": `still`, `lazy.rs`, `snd::poll`, `finish`.
- Linux manual pages `read(2)`, `write(2)`, "BUGS" (reads through one open file), and `signal(7)`, "Interruption of system calls".
