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

**A long call gives way by the clock, not by bytes.** 1 MB from memory takes about 0.1 ms, from a disk far more. The call asks after each piece how long this turn has lasted.

**A program notices nothing.** Linux never cuts a read from an ordinary file short because of a signal, and programs rely on it. So a signal waits until the call is done, as today. Only a thread that is being ended leaves in the middle.

**What was one step for others stays one step where Linux promises it.** Two threads that read through the same open file never get the same bytes, and two that append never write over each other. Linux doesn't promise more: a reader may see half of somebody's long write.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/task.rs` | `Task::fresh`; `rest`; the end of `run_all`; `lasted()` and `pause()`; the longest turns (stage 1) |
| `system/kernel/src/sys.rs` | `syscall` sets `fresh`; `getrandom` (318), `readv` and `writev` (19, 20), 40 and 326 go through the same pieces |
| `system/kernel/src/fs.rs` | `Open::read` and `Open::write` in pieces; `Open::turn`, `Node::writer`; a pipe's writer is `fresh` after each piece |
| `system/kernel/src/sock.rs` | The same for whoever sends or receives a long piece |
| `system/userland/src/bin/waits.rs` | Three more tests of its kind: `spawns`, `pipes`, `holds` |
| `tests/common/mod.rs` | Gathers `target/axiom-held.txt`, as it does `axiom-missing.txt` |
| `tests/axiom.rs` | The tests below, and steps in `attack` |

## Contracts

### Measuring

`run_all` knows how long each turn took (`had`). A turn of more than 8 ms can't be a program that calculates, which is cut after 5 ticks, so it was a call. The kernel keeps the longest such turn for each call's number, and says it once for each number and doubling, with `log!`:

`[axiom] call 0 kept everybody waiting for 57 ms`

No name of a program or a file is in it. `cargo test` gathers these lines in `target/axiom-held.txt`: the number, the longest time, the test. Without KVM everything takes longer, so the file says in its first line whether there was KVM.

`waits spawns N` starts `/bin/true` or, without it, itself with nothing to do, `N` times one after the other, and prints microseconds for each. `waits pipes MB` passes so many through a pipe between two programs in pieces of 64 KB and prints MB a second. `waits holds THREADS MB` reads from `/dev/zero`, while one more thread sleeps for 1 ms again and again and prints the longest time it was kept.

### No sleep while there is work

- `Task::fresh: Cell<bool>`. `syscall` sets it before the call is looked at, and so does whoever makes a thread.
- `rest(idle)`: the turn counts as idle only when `idle` is true and `fresh` was already false. It sets `fresh` to false. The places that call `yield_now(true)` themselves (the parent in `clone` that waits for a `vfork`) go through the same rule: let them call one function.
- A call that moved something and waits again in the same call sets `fresh` again: a pipe's writer after `Pipe::put`, a socket's sender after each piece, a receiver that waits for all (`MSG_WAITALL`).
- `run_all` also says yes when a thread was added in this round: the list is longer at the end than its copy was, before those that are done are taken out.
- `doze` is unchanged: its thread is `asleep` and gets no turn. The round in which it falls asleep isn't idle. A program that sleeps 1,000 times a second costs 1,000 more rounds.
- 90 changes who comes next and how long a round lasts. The answer of `run_all` keeps its meaning: false says "the processor may rest". Whoever builds second reads the other spec first.

### Long reads and writes

```rust
/// How long the current turn has lasted, in nanoseconds.
pub fn lasted() -> u64
/// In the middle of long work: lets the others go on if this turn has lasted for `HELD`. Error 4 only when the thread is being ended.
pub fn pause() -> Result<(), i32>
```

- `HELD` is 500,000 ns. With 200 threads in long calls a round then takes about 100 ms and not 12 s. **Not confirmed** as the best number: stage 3 measures 250,000, 500,000 and 1,000,000 and writes down what each costs in speed and gives in time.
- `pause` isn't `give_way`: that one fails when a signal waits, and `/dev/random` needs it so. `pause` goes on until the work is done, unless `Task::killed` says that the thread ends. A stopped program stops at the end of its call, as today.
- A piece is 256 KB. After each: `pause()`, then `mem::still(rest, true)` for a read and `still(rest, false)` for a write, because another thread may have unmapped the rest. What fails after the first piece ends the call with what was done; what fails before it is the error.
- This is for `What::Node`, `Dev::Zero`, `Dev::Full` and `getrandom`. Nothing of a file is borrowed while others go on: `read_at` and `write_at` are asked anew for each piece, and a file that became shorter meanwhile ends the read.
- **A read by place** (`pread`) needs nothing more. **A read that goes on from the last place** takes `Open::turn` first, a flag; a second thread that wants it waits with `block`. `Open::off` moves after each piece. Whoever leaves gives the flag back, also when its thread is ended: a guard whose `Drop` does it, and nothing between taking and giving back may end the thread without coming back through it.
- **A write to a file** of more than one piece takes `Node::writer` in the same way. With `O_APPEND` the end is looked up once, with the flag held. A short write (one piece) waits while somebody holds the flag, or it would land in the middle of an append.
- A write that is longer than the program's limit, or meets a seal, is refused or cut before the first piece, not in the middle: `unsealed` and `TOO_LONG` are asked for the whole length first, and again with each piece.
- Between two pieces nothing is kept of what `lazy.rs` found. The rule that nothing may ask for memory between finding a piece and having copied from it holds inside `read_at`, as today.

### Other calls

Stage 4 takes `target/axiom-held.txt` from a whole `cargo test` with KVM and goes from the longest down, until none is over 10 ms. Those that are known now:

| Call | What holds | What to do |
|---|---|---|
| `write` that makes a file larger | `grow` in `fs.rs` copies all of it when its memory has to move | From 16 MB on the file becomes `Data::Shared`, whose pages never move. **Not confirmed** that nothing else gets slower: measure reading it, saving it, and its memory |
| The end of many programs at once (`finish`) | 100 to 146 ms for 300 without KVM (`STATUS.md`) | Measure with KVM first. One `finish` can't be cut: the rule in `AGENTS.md` wants all children moved before any signal goes out |
| `exit` or `munmap` of a program with much memory | Giving back each page | Measure. Pages in pieces of 2,048, with `pause` between them only where the space is no longer in use |
| `fork` of a large program | Going through its page table | Measure. Not cut: another thread could change what is being copied |

A call that can't be cut without giving up a promise stays as it is, with its reason and its time in `docs/STATUS.md`.

## Stages

1. **Measuring:** the longest turns, `waits`, the file. Then both suspected causes are tried by hand, and what comes out is written into `docs/STATUS.md`, also when it was something else.
2. **No sleep while there is work.**
3. **Long reads and writes give way.**
4. **Other calls,** one at a time, longest first.

## Done when

- `waits spawns 1000` takes less than half a millisecond for each, and `waits pipes 1000` passes at least 500 MB a second, on the computer that measured 1 ms and 64 MB. If stage 1 shows that these can't be reached, the numbers here are changed with the reason, before stage 2 is called built.
- While 200 threads read 64 MB each from `/dev/zero`, the pointer moves at least 5 times a second, and a sound that plays has no gap.
- A computer where nobody does anything sleeps as much as before: rounds a second with an empty desktop, before and after, differ by less than a tenth.
- `target/axiom-held.txt` has no line over 10 ms that `docs/STATUS.md` doesn't explain.

## Tests

- `starting_programs_is_quick`, `a_pipe_is_quick`: with a wide limit, a quarter of what "Done when" asks, because other tests run beside them. Without KVM only that they end.
- `a_long_read_lets_others_go_on`: `waits holds 4 64`; the sleeping thread is never kept for more than 50 ms with KVM.
- `two_threads_read_one_file`: a file of 64 MB with a number in every 8 bytes, read by 4 threads through one open file: every number comes once.
- `two_threads_append`: 4 threads append 8 pieces of 4 MB, each full of its own number: every piece is whole.
- `a_signal_doesnt_cut_a_read`: a timer rings every millisecond during a read of 64 MB from a file: it answers 64 MB.
- `nobody_waits_for_nothing`: an empty desktop for 2 seconds; the kernel's count of rounds stays under 2,500 (one for each tick is 2,000).
- `attack`: a second thread unmaps the buffer in the middle of a long read and of a long write; makes the file shorter; is ended with 9 while it holds `Open::turn` and `Node::writer`, after which a third program reads and writes the same file; 200 threads wait for one flag and all are ended.
- Each stage once more with `AXIOM_READ_ALL=1`.

## Open questions

- Should `pause` also look whether a key or a click waits, and give way sooner? Default: no. `HELD` is short enough, and a second rule is one more to keep.
- Does a call's time belong to the program's turn when 90 divides the processor by families? Default: yes, `cpu_ns` counts it already.
- `HELD` when AXIOM runs without KVM, where everything takes 10 to 50 times as long? Default: the same; the pieces are smaller in bytes then, by themselves.

## Documents to write from

- [90, speed while playing](90-speed-while-playing.md), [98, waiting for disks](98-waiting-for-disks.md) and [26, shared pages](26-shared-pages.md), for what holds between two pieces.
- `AGENTS.md`, "Kernel": `still`, `lazy.rs`, `snd::poll`, `finish`.
- Linux manual pages `read(2)`, `write(2)`, "BUGS" (reads through one open file), and `signal(7)`, "Interruption of system calls".
