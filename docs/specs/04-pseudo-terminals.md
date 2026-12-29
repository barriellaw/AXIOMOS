# 04. Pseudo-terminals

**Status:** Built 2026-12-28: opening, reading, writing and closing (`7834f2c`), size, signals and whose terminal it is (`03ba83e`),
and what a review found (`74a447a`).
**Needs first:** nothing.

## Why

A pseudo-terminal lets one program be the keyboard and screen of another. Terminal windows
drawn by a program (an X terminal, spec 07), `script`, `tmux`, `ssh`, `expect` and editors'
built-in terminals all need one.

AXIOM has consoles (`tty::Tty`) but only the kernel can be the other end: `tty::Screen` is
`Serial` or `Window`. `fs::init` creates no `/dev/ptmx` and no `/dev/pts`. In `sys::ioctl`,
`0x5414` (set size) and `0x5422` (give the terminal up) are accepted and ignored. Taking one
(`0x540E`) and losing it with `setsid` (112) are there since spec 63.

## In scope

- `/dev/ptmx` and `/dev/pts/N`.
- The control calls programs use to set one up.
- Setting the size from a program, with the size-changed signal.
- Taking, giving up and losing a controlling terminal.
- What a signal read as a file says about a program that ended: `script` waits for it.

## Out of scope

- The older BSD names (`/dev/ptyp0`). Nothing current uses them.
- Stopping and continuing programs from the keyboard (`sys::leave` skips signal 19 today), and the signals
  21 and 22 for a program behind that reads or writes. That is job control: spec 24.
- The terminals of windows and of the serial line stay as they are, but for the rules under "Whose terminal it is". The desktop
  can't wait, so what is typed there has no limit, and `0x5414` is still ignored there.
- What `statfs` says about `/dev/pts`.

## Design

**A pseudo-terminal is a `Tty` whose screen is a queue.** Add `Screen::Pty` holding the bytes
the far side has not read yet. Everything a console already does (line editing, echo, signals
from keys, the modes in `flags` and `cc`) then works unchanged, because it all sits above
`Tty::out` and `Tty::input`.

- The program that opened `/dev/ptmx` holds the **controlling end**. Reading it takes bytes
  from the queue. Writing it calls `Tty::input`, as the desktop does for key presses.
- Programs that open `/dev/pts/N` hold the **terminal end**, an ordinary `What::Tty`.

Turned down: a separate pseudo-terminal type beside `Tty`. It would copy the line editing.

**What it does is what Linux does.** `system/userland/src/bin/terms.rs` knows nothing about AXIOM, prints only facts, and has to print the
same in AXIOM as on this computer. Where this text and that program differ, the program is right: Linux 7.0 gave the same answers in 12 of 12 runs, 12 at a time (2026-12-28).

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/tty.rs` | `Screen::Pty(Pty)`: the queue, the number, `locked`, `ends` (how many terminal ends are open), `hung`, and a count of room for each end; the limits |
| `system/kernel/src/fs.rs` | `Dev::Ptmx`, `Dev::Pts(u32)`; `What::Master(Rc<Tty>)`; a `Global` table of the numbers in use; `/dev/ptmx` and `/dev/pts` in `fs::init`; `Open::new`, and `Drop for Open`; arms in `Open::readable`, `writable`, `hung_up`, `read`, `write` |
| `system/kernel/src/wait.rs` | `ready` and `arrivals` for both ends |
| `system/kernel/src/sys.rs` | `open` handles the two new devices; `ioctl` handles the calls below for both ends; names in `/dev/pts` |
| `system/kernel/src/task.rs` | what the end of a session's leader does; what signal 17 says |

## Contracts

### Opening and closing

- Opening `/dev/ptmx` makes a new `Tty` with `Screen::Pty`, 0 by 0, locked, gives it the lowest free number N, adds a
  `Kind::Dev(Dev::Pts(N))` node at `/dev/pts/N` (mode 620), and returns a `What::Master`. It never makes the terminal anybody's own.
- **A number is free when nothing is left of its terminal**, not when the controlling end closes: terminal ends may still be open. The table holds
  `Weak<Tty>`. A program that has ended lets go of its terminal at once, or one that nobody waits for would hold a number.
- 256 at most; one more answers 28. Without enough memory: 12. Without a free number for the file: 24, and nothing has happened to the terminal.
- Opening `/dev/pts/N`, or `0x5441` at the controlling end, answers 5 while it is locked, otherwise returns `What::Tty`.
- `ends` goes up in `Open::new` and down in `Drop for Open`, for every `What::Tty`: `/dev/tty` makes one too. `dup`, `fork` and sockets share an `Open` and
  don't count.
- **When the last terminal end closes** it has hung up, until one is opened again. Before the first is opened it has not. Hung up, the controlling end
  gives what is left in the queue, then error 5. Writing still works.
- **When the controlling end closes:** the node goes; everything typed and printed is forgotten; the session's leader gets signals 1 and 18; every program of that session
  loses the terminal. Whoever waits at a terminal end gets 5, or how much it had written; after that reading gives 0, and writing and every control call 5.
- `Drop for Open` may run while a program ends: nothing in it may use `task::cur()`, look up a path, or look at a table of files.
- **Names in `/dev/pts` are the kernel's own.** Making, deleting, moving and linking there answers 1, and so do deleting and moving the folder. Otherwise a name could lead to
  whoever gets that number next.
- `fstat` of a terminal end and `stat` of its name say the same: that node's number, `0x8800 + N`. The controlling end is `0x502`.

### Reading and writing

| End | Read | Write |
|---|---|---|
| Controlling | Bytes from the queue; waits when empty (11 when non-blocking) | `Tty::input(bytes)` |
| Terminal | As any console (`Tty::read`) | `Tty::write`, which reaches `Tty::out` and the queue |

- **Limits, for pseudo-terminals only.** 65536 bytes printed and not read, 16384 typed and not read, and a line of 4096 with its end. The memory for all of it is
  asked for when the terminal is made (12 without it), never later: a program can fill 256 of them when there is no more to be had. Only `write` by a program waits
  for room, in pieces, with `mem::still` after each wait, and gives back how much it wrote when it can't go on. A new line may count as two bytes.
  Echo and the message about a crash don't wait: what has no room is dropped. A line that is full drops letters but takes its end, rubbing out and Control keys, or
  the controlling end would wait for a reader that waits for the line. What is typed is worked through 4096 bytes at a time, and others get their turn.
- For every terminal: leaving line mode gives what was typed of a line to the reader. Control+D keeps its place among the lines. Control+C and Control+\ forget what was typed ahead. A read
  without line mode that waits for no letter (`VMIN` 0) waits as long as `VTIME` says.
- Each end counts what came and what room appeared, for `Open::arrivals`. The last close and an opening count too.
- Ready: the controlling end `IN` with bytes, `OUT` with room, `HUNG_UP` as above; the terminal end `OUT` with room, and all four bits once the controlling end is gone.

### Control calls (`sys::ioctl`)

| Request | Name | Does |
|---|---|---|
| `0x80045430` | get number | writes N as a `u32`. Controlling end only |
| `0x40045431` | lock | reads an `i32`; 0 unlocks. Controlling end only |
| `0x5441` | open the terminal end | returns a new file number for `/dev/pts/N`; the argument holds open flags. Controlling end only |
| `0x5401` to `0x5404` | modes | already there; make them work on the controlling end too |
| `0x541B` | how much is waiting | each end what it could read itself |
| `0x540B` | forget | 0 what the caller could read, 1 what it wrote, 2 both; anything else 22 |
| `0x5411` | how much isn't printed yet | 0 |
| `0x5413` | get size | already there; make it work on the controlling end too. All four numbers as they were set |
| `0x5414` | set size | reads `[u16; 4]`; sends signal 28 to the group in front if any of them changed |
| `0x540F`, `0x5429` | the group in front, the session | 25 at a terminal that isn't the caller's own. The controlling end always says the group (0: none), and the session if there is one |
| `0x5410` | put a group in front | 25 unless it is the caller's own; 22 below 0; 3 when there is no such group; 1 when it is in another session |
| `0x540E` | take | below |
| `0x5422` | give up | 25 unless it is the caller's own. The leader's giving up sends 1 and 18 to the group in front of a pseudo-terminal, and takes it from the whole session |

`sys::ioctl` begins with `let What::Tty(t) = &o.what else { return Err(25) }`. Match both
`What::Tty(t)` and `What::Master(t)` there.

### Whose terminal it is

- A terminal belongs to the session whose leader is alive and has it (`Proc::tty`). Nothing else keeps that, so nothing can disagree.
- `0x540E` answers 1 unless the caller leads its session, has no other terminal, and no other session has this one. **Until now a new session could take
  the terminal of one that still used it.** The step in `attack` that did so changes. On Linux an administrator can take one by force; not here.
- `open` of `/dev/pts/N` takes it in the same case, without the flag `0o400` and unless it is only for writing. Otherwise it opens it all the same.
- **When a session's leader ends,** the group in front of its pseudo-terminal gets signal 1, nobody is in front any more, and the others of that session lose it. The terminal itself
  stays: programs that have it open go on. If the controlling end was closed before, the group that was in front then gets 1 and 18 now.

### Signal 17 as a file

- What is read has the program's number, how it ended (1: by itself, 2: by a signal) and its status or signal, all set when it ended: by then it may be gone.
  Two that end before the first is read are one signal and tell of the first, as on Linux.
- Handlers that ask for it (`SA_SIGINFO`) are told the same since stage 4 of 24, from the same record.

## Stages

1. **Open, read, write, number, lock, close.** The parts `opening`, `talking`, `closing`, `waiting`, `filling` and `typing` of `terms` print the same as here.
2. **Size, signals, controlling terminal.** The parts `sizes`, `owning`, `leaving`, `numbers` and `ended` do too, and `script` runs.

## Done when

- `terms` prints the same in AXIOM as on this computer, all parts.
- `script -qc 'echo inside' /dev/null` (from util-linux on this computer) prints `inside`
  when run in AXIOM's terminal, and ends.
- The `attack` steps are refused.

## Tests

- `one_program_is_the_terminal_of_another` in `tests/axiom.rs`: `terms`, on this computer and in AXIOM. It goes in with `inside`'s extra files: a program in
  `programs/` would be a line in the desktop's menu.
- `everyday_linux_programs_agree_with_this_computer`: when `/usr/bin/script` exists on this
  computer, add the `script` line; otherwise print `SKIPPED: script`. AXIOM's output loses its `\r` on the way to the test.
- `attack`: each request that takes an address with one in the kernel, at both ends; memory that goes while either end waits for room; the controlling end closed while a
  writer waits; 100 MB written and typed that nobody reads; the 257th; a terminal taken from a living session, by `0x540E` and by `open`; a
  controlling end whose last copy lies in a socket; names in `/dev/pts`; `0x5414` on a file that is not a terminal (25).

## Open questions

- **Packet mode (`0x5420`).** Default: answer 25 until a program needs it. `script`, `tmux`, bash and Python's `pty` don't ask (seen with `strace`, 2026-12-28).

## Documents to write from

- Linux manual pages: `pty(7)`, `pts(4)`, `ioctl_tty(2)`, `termios(3)`.
