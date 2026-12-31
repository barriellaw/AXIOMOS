# 32. Windows objects shared between programs

**Status:** Not built.
**Needs first:** 03, all four stages (local sockets, shared memory, passing open files), 23, stage 3
(file locks that are real).
**Needed by:** nothing yet.

## Why

A Windows program can give an object a name so that another program can find it. AXIOM drops
the name. A small Windows program run on 2026-12-26:

| It did | Windows | AXIOM |
|---|---|---|
| Made a mutex named `Probe` twice | second time error 183, "already there" | error 0 |
| Opened memory named `ProbeMap` twice, wrote 7 through one, read the other | 7 | 0 |
| Locked the same 10 bytes of a file through two handles | second refused | both granted |
| `LockFileEx` | granted | error 120, "not supported" |
| `CreateNamedPipeW` | a pipe | error 120 |
| `SetFileTime`, then `GetFileTime` | the time set | says yes; the time isn't kept |

"Only one copy of me may run" is commonly done with a named mutex, so both copies run and
write the same files. Two programs that share memory each see their own. File locks that
aren't real let two programs damage one database.

In `winrun/kernel.rs`, `CreateMutexW`, `CreateEventW`, `CreateSemaphoreW` and
`CreateFileMappingW` take a name and don't use it. `MapViewOfFile` answers error 50 for a
writable view of a file. The rest are in the list that leads to `unsupported`.

## In scope

- Names for mutexes, events, semaphores, timers and shared memory.
- Named pipes. Writable views of files. File locks. File times and attributes.
- `OpenProcess` for waiting, asking the exit code and ending; `DuplicateHandle` to another
  program for the objects above.

## Out of scope

- Listing processes (`CreateToolhelp32Snapshot`): spec 15 has it for Task Manager.
- Reading another program's memory. Window messages between programs. Components in another
  program, which spec 33 leaves out too.
- Mail slots, job objects, security descriptors (accepted and ignored).

## Design

**A keeper: one more `winrun`, started when the first name is used.** It listens on the local
socket `\0axiom-windows` (abstract), and each Windows program keeps one connection to it. It
holds every named object. When a program ends, however it ends, its connection closes, and the
keeper lets go of all it held. That is exactly Windows' rule for handles, and a mutex whose
owner died can be reported as abandoned.

Objects in shared memory with futexes were turned down. A program killed while it holds the
table's lock would stop every other one, and nobody would count handles of the dead.
Putting Windows objects into the kernel was turned down by `docs/ROADMAP.md`, decision 4.

**Objects without a name stay where they are**, in `HANDLES`. They are the great majority, and
must not become slower.

**The keeper passes open files, not bytes.** Shared memory is a memory file, and a pipe is a
socket pair, both made by the keeper and handed over. After that the keeper isn't involved.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/winrun/keeper.rs` | **new**. The keeper's loop: names, owners, waits. `winrun --keeper` |
| `system/userland/src/bin/winrun/far.rs` | **new**. A program's side: the connection, `Obj::Far` |
| `system/userland/src/bin/winrun/pipe.rs` | **new**. Named pipes |
| `system/userland/src/bin/winrun/kernel.rs` | `Obj::Far(id)`; `wait`, `take`; the create and open functions; file locks, times, attributes; `MapViewOfFile` |
| `system/userland/src/bin/winrun/main.rs` | `--keeper`; hides the keeper's name from the program |
| `system/samples/src/bin/sharing.rs` | **new**. The test's program |

## Contracts

### Names

`Global\` and `Local\` in front are dropped; there is one session. `\` elsewhere is error 3.
Compared with capitals. At most 260 characters. One space of names for all kinds: asking for a
name that another kind has is error 6. `Create...` on a name that exists gives the existing
object and sets error 183. `Open...` on a missing one is error 2.

`OpenMutexW`, `OpenEventW`, `OpenSemaphoreW`, `OpenWaitableTimerW`, `OpenFileMappingW` and
their `A` forms are new.

### Talking to the keeper

Ordered-packet sockets (spec 03, stage 2). Each message is at most 4 KB: `u32` request number,
`u32` what, `u64` object, then data. Answers carry the request number. What:

| | |
|---|---|
| 1 make or open | kind, start values, name. Answer: object, "was there" |
| 2 let go | |
| 3 signal | set, reset, pulse, release (with a count) |
| 4 wait | list of objects, all or any. The answer comes when it is granted |
| 5 stop waiting | Answer: whether it had been granted already |
| 6 pass | object to another process by number |

A thread's waits carry its number, since mutexes belong to threads. A thread that ends sends
"thread gone". The keeper trusts nothing it reads: a malformed message closes that connection.
At most 1024 connections, and 65,536 objects for each.

The keeper starts by binding the socket: the one that fails to bind connects instead, trying
for 2 seconds. It ends when it has had no connection for 10 seconds.

### Waiting for near and far together

`wait` sends one request 4 for the far objects and goes on waiting on `CHANGED`. A receiving
thread, started with the first far object, marks the answer and wakes it.

- Any: if a near object can be taken first, send 5. If the answer is "had been granted", give
  it back with 3, and take the near one.
- All: near and far mixed can't be taken in one step. Take the far ones first, then try the
  near; if that fails, give the far back and wait for a change. Windows promises that nothing is
  taken before all can be; AXIOM differs for a moment. Write that in the code.
- An abandoned mutex answers 128 plus its place.

### Memory

`CreateFileMappingW` with no file and a name: the keeper makes a memory file and passes it.
Without a name, as now. For a file: `MapViewOfFile` with writing uses a shared mapping. Spec
03 allows that only for files that aren't saved. For others, copy the view into memory, and
write changed pages back in `FlushViewOfFile`, `UnmapViewOfFile` and at the end of the program.
Two programs with writable views of one saved file then don't see each other's changes until
then. Say so in `docs/STATUS.md`.

### Named pipes

`\\.\pipe\name`. `CreateNamedPipeW` tells the keeper; `CreateFileW` on that name asks it to join
the two, and each gets one end. Message pipes use ordered packets, byte pipes streams.
`ConnectNamedPipe`, `DisconnectNamedPipe`, `WaitNamedPipeW`, `PeekNamedPipe`,
`SetNamedPipeHandleState`, `TransactNamedPipe`, `CallNamedPipeW`, `GetNamedPipeInfo`,
`GetNamedPipeClientProcessId`. Errors: 231 all busy, 2 no such pipe, 535 already connected, 109
other end gone, 234 message longer than the buffer (the rest comes with the next read, so keep
it). With an `OVERLAPPED`, use the way `Obj::Port` and overlapped files work now, and make
`GetOverlappedResult`, `CancelIo` and `CancelIoEx` real for these.

### Files

- `LockFile`, `LockFileEx`, `UnlockFile`, `UnlockFileEx`: range locks 37 and 38 of spec 23.
  Refused is error 33. Windows also stops others from reading and writing a locked range; AXIOM
  doesn't. Overlapping locks through one handle are refused on Windows and joined here:
  keep the handle's own list and refuse with 33.
- `CreateFileW`'s sharing flags are ignored today. Take a whole-file lock (`flock`) when the
  flags allow neither reading nor writing by others: exclusive, "don't wait"; error 32.
- `SetFileTime` uses `utimensat` with nanoseconds; `GetFileTime` reads them.
- `SetFileAttributesW`: "read only" takes away the write bits of the mode. Others answer yes and
  are forgotten. `GetFileAttributesW` agrees with the mode.
- `CreateHardLinkW` and `CreateSymbolicLinkW` call `link` and `symlink`.

### Processes

`OpenProcess(rights, inherit, id)`: AXIOM's process number. `WaitForSingleObject`,
`GetExitCodeProcess` (259 while it runs), `TerminateProcess` (signal 9, exit code as asked for
Windows programs that are connected to the keeper). Not found is error 87.

## Stages

1. **Files**: locks, times, attributes, links, sharing flags. Needs only 23.
2. **The keeper, and mutexes, events and semaphores.**
3. **Shared memory and writable views.**
4. **Named pipes. Processes.**

## Done when

- Each row of the table under "Why" gives Windows' answer.
- Starting a program that allows one copy of itself twice starts one. Name the program in
  `docs/STATUS.md`.
- Killing a program that holds a named mutex lets the next one in with 128, "abandoned".

## Tests

- `sharing.exe` starts itself as a second program and goes through every row above; prints
  `mutex ok`, `event ok`, `memory ok`, `pipe ok`, `locks ok`. New test
  `windows_programs_share_what_they_name`.
- The same with the first program killed at each step; the second must finish.
- Random bytes to the keeper's socket from a Linux program: it must go on serving others.
- No new system calls, so no `attack` steps. The calls under it have theirs in 03 and 23.

## Open questions

- **How slow is a named wait?** Two messages and two task switches; not measured. Default: write
  the number down in the commit; if it is over 100 microseconds, look at the scheduler first: 106, stage 2.
- **Window messages between two programs** (`FindWindow`, then `SendMessage` or `WM_COPYDATA`), by
  which a second start hands its file to the first? Default: not here; again when a program that
  somebody wants asks for it. What one program may send another is a question for 51 too.

## Documents to write from

- Microsoft's pages: "Synchronization Objects", "Object Namespaces" (kernel objects), "Named
  Pipes", "File Mapping", `LockFileEx`, `WaitForMultipleObjects`, "System Error Codes".
