# 04. Pseudo-terminals

**Status:** Not built.
**Needs first:** nothing.

## Why

A pseudo-terminal lets one program be the keyboard and screen of another. Terminal windows
drawn by a program (an X terminal, spec 07), `script`, `tmux`, `ssh`, `expect` and editors'
built-in terminals all need one.

AXIOM has consoles (`tty::Tty`) but only the kernel can be the other end: `tty::Screen` is
`Serial` or `Window`. `fs::init` creates no `/dev/ptmx` and no `/dev/pts`. In `sys::ioctl`,
`0x5414` (set size) and `0x540E` (take as controlling terminal) are accepted and ignored.

## In scope

- `/dev/ptmx` and `/dev/pts/N`.
- The control calls programs use to set one up.
- Setting the size from a program, with the size-changed signal.
- Taking and giving up a controlling terminal.

## Out of scope

- The older BSD names (`/dev/ptyp0`). Nothing current uses them.
- Stopping and continuing programs from the keyboard (signal 19 and 20 handling in
  `sys::leave` skips 19 today). That is job control; note it in `docs/STATUS.md` if a program
  needs it.

## Design

**A pseudo-terminal is a `Tty` whose screen is a queue.** Add `Screen::Pty` holding the bytes
the far side has not read yet. Everything a console already does (line editing, echo, signals
from keys, the modes in `flags` and `cc`) then works unchanged, because it all sits above
`Tty::out` and `Tty::input`.

- The program that opened `/dev/ptmx` holds the **controlling end**. Reading it takes bytes
  from the queue. Writing it calls `Tty::input`, as the desktop does for key presses.
- Programs that open `/dev/pts/N` hold the **terminal end**, an ordinary `What::Tty`.

Turned down: a separate pseudo-terminal type beside `Tty`. It would copy the line editing.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/tty.rs` | `Screen::Pty(RefCell<VecDeque<u8>>)`; arm in `Tty::out`; `pub fn room(&self) -> bool`; `number: Cell<u32>`, `locked: Cell<bool>`, `ends: Cell<u32>` (how many terminal ends are open) |
| `system/kernel/src/fs.rs` | `Dev::Ptmx`, `Dev::Pts(u32)`; `What::Master(Rc<Tty>)`; a `Global` table of live pseudo-terminals; `/dev/ptmx` and `/dev/pts` in `fs::init`; arms in `Open::readable`, `writable`, `hung_up`, `read`, `write`, and in `Drop for Open` |
| `system/kernel/src/sys.rs` | `open` handles the two new devices; `ioctl` handles the calls below for both ends; arm 112 (`setsid`) drops the controlling terminal |

## Contracts

### Opening

- Opening `/dev/ptmx` makes a new `Tty` with `Screen::Pty`, 80 by 24, locked, gives it the
  lowest free number N, adds a `Kind::Dev(Dev::Pts(N))` node at `/dev/pts/N`, and returns a
  `What::Master`.
- Opening `/dev/pts/N` answers 5 while it is locked, otherwise returns `What::Tty` for that
  `Tty` and raises `ends`.
- When the controlling end closes: remove `/dev/pts/N`, set `Tty::closed`, and send signal 1
  to the terminal's process group (`task::signal_group(pgrp, 1)`).
- When the last terminal end closes, reading the controlling end answers 5 once the queue is
  empty.

### Reading and writing

| End | Read | Write |
|---|---|---|
| Controlling | Bytes from the queue; waits when empty (11 when non-blocking) | `Tty::input(bytes)` |
| Terminal | As any console (`Tty::read`) | `Tty::write`, which reaches `Tty::out` and the queue |

The queue holds at most 65536 bytes. `What::Tty` writes do not wait today. With
`Screen::Pty` they must: in `Open::write`, wait with `self.wait(|| t.room())` first, then
`mem::still(data, false)`.

### Control calls (`sys::ioctl`)

| Request | Name | Does |
|---|---|---|
| `0x80045430` | get number | writes N as a `u32`. Controlling end only |
| `0x40045431` | lock | reads an `i32`; 0 unlocks. Controlling end only |
| `0x5441` | open the terminal end | returns a new file number for `/dev/pts/N`; the argument holds open flags. Controlling end only |
| `0x5413` | get size | already there; make it work on the controlling end too |
| `0x5414` | set size | reads `[u16; 4]` (rows, columns, two unused); stores `Tty::size`; sends signal 28 to the process group if it changed |
| `0x540E` | take as controlling terminal | if the caller leads its session (`sid == pid`), set `Proc::tty` to this `Tty` and `Tty::pgrp` to the caller's group; otherwise error 1 |
| `0x5422` | give up controlling terminal | clears `Proc::tty` |
| `0x5401` to `0x5404` | modes | already there; make them work on the controlling end too |

`sys::ioctl` begins with `let What::Tty(t) = &o.what else { return Err(25) }`. Match both
`What::Tty(t)` and `What::Master(t)` there.

### Controlling terminal

- `sys::open` of a terminal end by a session leader that has no terminal, without the "not my
  terminal" flag (`0o400`), sets `Proc::tty` as `0x540E` does.
- Arm 112 (`setsid`) sets `Proc::tty` to `None`. Today it leaves it. `task::spawn` sets the
  terminal after creating the process, so desktop terminals are unaffected, but check the
  bash and BusyBox comparison test still passes: shells call `setsid` rarely, and a shell
  that does expects to lose its terminal.

## Stages

1. **Open, read, write, number, lock.** A sample opens `/dev/ptmx`, unlocks, forks; the child
   opens the terminal end and prints; the parent reads `hello\r\n` (the carriage return shows
   output processing ran). Prints `pty ok`.
2. **Size, signals, controlling terminal.** The sample's child calls `setsid`, takes the
   terminal, and the parent writes byte 3; the child's group gets signal 2. Prints
   `pty signals ok`.

## Done when

- The sample prints both lines.
- `script -qc 'echo inside' /dev/null` (from util-linux on this computer) prints `inside`
  when run in AXIOM's terminal.
- The `attack` steps are refused.

## Tests

- `linux_windows_and_dos_programs_run`: run the sample (add `system/userland/src/bin/pty.rs`,
  `put` to `programs/pty`).
- `everyday_linux_programs_agree_with_this_computer`: when `/usr/bin/script` exists on this
  computer, add the `script` line and compare; otherwise print `SKIPPED: script`.
- `attack`: `ioctl` with each request above and the argument at a kernel address; `0x5414`
  on a file that is not a terminal (error 25).

## Open questions

- **Limit on how many.** Default: 256; opening one more answers 28.
- **Packet mode (`0x5420`).** Default: answer 25 until a program needs it.

## Documents to write from

- Linux manual pages: `pty(7)`, `pts(4)`, `ioctl_tty(2)`, `termios(3)`.
