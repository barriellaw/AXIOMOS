# 34. FreeBSD programs

**Status:** Not built.
**Needs first:** nothing. 22 (tracing) saves much time. 11 for programs that need more files.

## Why

The owner's goal is programs made for any system. AXIOM knows a FreeBSD program when it sees
one and refuses it: `exec::identify` checks byte 7 of the file for 9. Run on 2026-12-26 with a
program marked that way:

```
/programs/fbsd: AXIOM doesn't have a FreeBSD translator yet.
```

No spec and no deferral named it. Of the systems AXIOM refuses it is the nearest: the same
processor, the same file format, and calls that mostly mean what Linux's mean, with other
numbers and other layouts.

## In scope

- 64-bit FreeBSD terminal programs, first static, then with shared libraries that the person
  brings.

## Out of scope

- 32-bit FreeBSD programs, OpenBSD, NetBSD and DragonFly. Each has its own numbers.
- Jails, capabilities (`cap_enter` answers "not supported"), kernel modules, `kqueue` on
  anything but files, pipes, sockets, timers and signals.
- Programs with windows. They would come with spec 07 for nothing extra; try one then.
- Shipping FreeBSD's libraries. They come from the person's own copy.

## Design

**A translator in userland, `bsdrun`**, as `docs/ROADMAP.md`, decision 4, wants. Windows
programs call functions that `winrun` supplies. FreeBSD programs use the processor's `syscall`
instruction, which lands in the kernel. So the kernel must be able to hand such a call back.

**Linux already has a public way to do that**: `prctl(59)`, "syscall user dispatch". A program
names a stretch of its own code, and every system call made from outside it arrives as signal
31 instead. With that in AXIOM, `bsdrun` is an ordinary Linux program, and can be written and
tested on this computer without AXIOM.

Turned down: a second table of calls in the kernel. It would be faster, but it puts another
system's layouts into the part where a mistake costs the most.

**Cost**: a signal for every call. Not measured. If it is over 5 microseconds, consider a
shorter path in the kernel, with the same interface.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/sys.rs` | `157` leaves the arm that says yes to everything; option 59; the check at the start of a call; `deliver` fills in signal 31 |
| `system/kernel/src/task.rs` | `Task::dispatch: Cell<(u64, u64, u64)>`; cleared by `clone` and `exec` |
| `system/kernel/src/exec.rs` | `Family::Bsd`; `identify`; `exec` routes to `/axiom/bsdrun` |
| `system/kernel/src/desktop.rs` | `badge` for the family |
| `system/userland/src/bin/bsdrun/main.rs` | **new**. Loads the program, its loader, the start-up stack; the signal door |
| `system/userland/src/bin/bsdrun/calls.rs` | **new**. The table of calls |
| `system/userland/src/bin/bsdrun/shapes.rs` | **new**. `stat`, `dirent`, `sigaction`, `termios`, `sockaddr`, errors: both ways |
| `system/userland/src/bin/bsdrun/kq.rs` | **new**. `kqueue` on top of epoll |
| `build.rs` | `put` the program at `/axiom/bsdrun` |
| `tests/bsd.rs` | **new**. Runs `bsdrun` on this computer |

## Contracts

### `prctl` (157)

| Option | Does |
|---|---|
| 59 | `(59, 1, start, length, flag address)` turns it on for this thread; `(59, 0, 0, 0, 0)` off. Other shapes: 22. The stretch must not wrap |
| 15, 16 | Set and get the thread's name, 16 bytes |
| 1, 2, 3, 4, 38, 39 | As answered now, until someone needs more |
| other | Error 22. Today every option answers 0 |

At a call, if it is on, and the instruction isn't in the stretch, read the flag byte through
`mem::get` (address 0 counts as 1): 0 lets the call through; 1 sends signal 31; anything else
ends the program with 31. An address that can't be read ends it with 11. The signal's information holds
code 2 at 8, the address after `syscall` at 16, the call's number at 24 and `0xC000003E` at 28.
The registers are as they were at the call. The signal can't be blocked: if it is, the program
ends.

### The door

- `bsdrun` is static and lies high, so that its code is one stretch and FreeBSD's usual address,
  `0x200000`, is free. It asks for signal 31 on a stack of its own, with all signals held.
- **Both sides want the `fs` register** for their thread's data. The first instructions of the
  handler, in assembly, put `bsdrun`'s own value back before any Rust runs, and the last ones
  put the program's back. Keep the program's value in the thread's own record.
- The handler reads the number from `rax` and arguments from `rdi`, `rsi`, `rdx`, `r10`, `r8`,
  `r9`. It writes the answer to `rax` in the saved registers. **An error sets the carry flag and
  puts a positive number in `rax`**; success clears it. Calls with two answers use `rdx`.
- Numbers 0 and 198 take the real number as the first argument and move the others up.
- After `fork`, turn the dispatch on again in the child: it starts off.

### Start-up

`rdi` holds the address of the argument count on the stack, and `rsp` is 8 below a multiple of
16. The extra values after the environment use FreeBSD's numbers, which differ from Linux's
from 15 up. Dynamic programs name `/libexec/ld-elf.so.1`; look for it under `/freebsd`.

### Files

`/freebsd` is looked in first for reading `/lib`, `/libexec`, `/usr`, `/etc`, then the ordinary
place; new files go to the ordinary place. When the loader isn't there:

```
<name> needs FreeBSD's own library files. Copy the lib, libexec and usr/lib folders of a FreeBSD
system into a folder called freebsd on AXIOM's disk.
```

### Calls

Take numbers and argument orders from `syscalls.master` of FreeBSD 14; don't trust memory or
this file. First group, enough for a static program: exit, read, write, open, openat, close,
fstat, fstatat, lseek, mmap, munmap, mprotect, ioctl for the terminal, fcntl, getpid, issetugid,
sigaction, sigprocmask, sigreturn, `sysarch` (the `fs` register), `thr_self`, clock_gettime,
nanosleep, getrandom, `__sysctl` and `__sysctlbyname` for page size, processor count, memory,
system name and release, readlink, getdirentries, wait4, fork, execve, pipe2, dup2, kill.
Second group: `thr_new`, `thr_exit`, `_umtx_op`, sockets, kqueue, poll, select.

- `mmap` flags, `open` flags, signal numbers, error numbers, `ioctl` numbers and `stat`
  all differ. Each has a table in `shapes.rs` with the names from both sides in comments.
- Error 11 and everything above 34 differ. "Try again" is 11 on Linux and 35 on FreeBSD, and
  "deadlock" is the reverse: mix those two up and every read that doesn't wait goes wrong.
- `sockaddr` starts with a length byte.
- `_umtx_op`: wait, wake, mutex and condition kinds, on top of futex.
- An unknown call answers 78, and with `AXIOM_TRACE` prints
  `[asked for FreeBSD call <number>]`.

## Stages

1. **`prctl(59)`**, with a sample that uses it, run here and inside AXIOM and compared.
2. **A static program** that prints, reads a file and ends, on this computer, then in AXIOM.
3. **FreeBSD's own static programs**, the `/rescue` folder.
4. **Dynamic programs, threads, sockets, `kqueue`.**

## Done when

- `/rescue/sh -c 'ls -l /; echo $((6*7))'` works inside AXIOM.
- A dynamic program from a FreeBSD package runs. Name it in `docs/STATUS.md`.
- `exec::identify` no longer refuses byte 7 = 9 for 64-bit x86; it still does for others.

## Tests

- `tests/bsd.rs`: a tiny FreeBSD program built by the test itself (`rust-lld`, `no_std`, byte 7
  set to 9), run under `bsdrun` here. Then `/rescue` programs when a folder is named by
  `AXIOM_FREEBSD`; `SKIPPED` otherwise. Never commit them.
- `tests/outside`: `.expect` files with `from:` pointing there.
- `attack`: `prctl(59)` with a stretch that wraps, a flag at a kernel address, a flag page
  unmapped by another thread, a handler that itself makes a call from outside the stretch
  (must end the program, not loop), and every other option number up to 100.

## Open questions

- **Which release?** Default: 14, and the numbers from 12 on for `stat` and folders, which
  changed then. Programs older than 12 get 78 for the old ones.

## Documents to write from

- FreeBSD's manual pages, sections 2 and 3, and `sys/kern/syscalls.master` for numbers only.
  Read no other source; copy none.
- Linux's `Documentation/admin-guide/syscall-user-dispatch.rst`, and `prctl(2)`.
- System V ABI, AMD64 supplement.
