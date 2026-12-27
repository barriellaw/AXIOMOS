# 03. Local sockets, named pipes and shared memory

**Status:** Built 2026-12-26: sockets (`3afda88`), named pipes (`d71caa2`), shared memory (`aa47136`),
passing open files (`1d3b390`). "Why" and the line numbers describe the code before that. What was tried and the
limits are in `docs/STATUS.md`.
**Needs first:** 02 (programs that use sockets wait with epoll).
**Needed by:** 06 (networking reuses the socket layer), 07 (Linux windows).

## Why

Two programs in AXIOM can talk only through a pipe they inherited. In `sys::call`:

- 41 and 53 (`socket`, `socketpair`) answer error 97; 42 to 52, 54, 55 answer error 88. 288
  (`accept4`) is unknown.
- 133 and 259 (`mknod`, `mknodat`) are unknown, so there are no named pipes.
- `sys::mmap` answers error 19 for a shared writable file mapping, with the comment "would
  silently lose changes, so say no". `Space::fork` copies every page.

Window systems, databases, language servers, `tmux`, `ssh-agent` and most programs made of
more than one process need local sockets. Fast picture passing needs shared memory.

## In scope

- Sockets of the local family (Linux family 1): stream, datagram and ordered-packet kinds,
  named by a path or by an "abstract" name.
- `socketpair`.
- Named pipes (FIFOs).
- Shared mappings of memory files (`memfd_create`, files under `/dev/shm` and `/tmp`), and shared
  memory without a file.
- Passing open files over a socket (stage 4).

## Out of scope

- Internet sockets. Spec 06 adds them to the same layer.
- System V shared memory (29, 30, 31, 67). Leave unknown; programs fall back. Spec 84, stage 1 adds it.
- Shared mappings of files that came from the start-up disk and must stay in step with a
  saved copy. A shared mapping here is memory that two programs see; spec 05 decides what is
  saved.

## Design

**One socket module, with the family as an enum.** `sock.rs` owns the system calls' logic and
dispatches on `Side::Local` now and `Side::Inet` in spec 06. The style of the kernel is enums
and `match`, not traits (`fs::What`, `fs::Kind`).

**All kinds keep one queue of messages**, each with its bytes, the files that came with it and who
sent it. A stream joins messages together when they are read, but never past one that carries files,
as on Linux. Two plain queues of bytes could not keep that apart.

**Shared file data lives in whole pages, found by number.** `Data::Shared` keeps a map from page
number to page. A page is made when it is first used. Programs' page tables point at the same pages,
and the kernel reads them through `mem::p2v`, one page at a time.

Turned down: one run of kernel addresses per file, so that its bytes are one slice. Address ranges
of 1 GB run past the top-level entries that running programs have copied after about 512 files, and
the kernel would then fault in every program started before. Also turned down: mapping the pages
behind an existing `Vec`. It works until the file grows.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/sock.rs` | **new**. Socket state and every socket call |
| `system/kernel/src/fs.rs` | `What::Sock(Rc<Sock>)`; `Kind::Sock` (a name on the disk tree) and `Kind::Fifo(Rc<Pipe>)`; `Data::Shared(Pages)`; `Node::share()`; `/dev/shm` in `fs::init`; arms in `Open::readable`, `writable`, `hung_up`, `read`, `write`; `Node::full_mode` gives `0o140000` for a socket and `0o010000` for a FIFO |
| `system/kernel/src/mem.rs` | `Back::Shared { node, off }`; a shared mark in page entries (see Contracts) |
| `system/kernel/src/sys.rs` | Arms 41 to 55, 288, 133, 259 call into `sock`/`fs`; remove them from the declined arm; `mmap` accepts shared mappings of `Data::Own` and `Data::Shared` files; `open` handles `Kind::Fifo` and refuses `Kind::Sock` with error 6 |
| `system/kernel/src/main.rs` | `mod sock;` |
| `system/userland/src/bin/locals.rs` | **new** test program. `axiom_host::LOCALS` says where it is. It is not on AXIOM's disk, because the menu lists every program there |

## Contracts

### Socket calls

| Number | Call |
|---|---|
| 41 | `socket(family, kind, protocol)` |
| 42 | `connect(fd, addr, len)` |
| 43, 288 | `accept(fd, addr, lenp)`, `accept4(.., flags)` |
| 44 | `sendto(fd, buf, len, flags, addr, alen)` |
| 45 | `recvfrom(fd, buf, len, flags, addr, alenp)` |
| 46 | `sendmsg(fd, msg, flags)` |
| 47 | `recvmsg(fd, msg, flags)` |
| 48 | `shutdown(fd, how)` |
| 49 | `bind(fd, addr, len)` |
| 50 | `listen(fd, backlog)` |
| 51, 52 | `getsockname`, `getpeername` |
| 53 | `socketpair(family, kind, protocol, fds)` |
| 54, 55 | `setsockopt`, `getsockopt` |

- Family: 1 is local. Anything else answers error 97 until spec 06.
- Kind, low 4 bits: 1 stream, 2 datagram, 5 ordered packets. 3 means 2. Others answer error 94, and a
  protocol other than 0 or 1 answers 93. Kind may carry `0o4000` (non-blocking) and `0o2000000` (close on exec).
- Address: `{ family u16 = 1, path [u8; 108] }`. `len` is 2 plus the bytes of the name. A
  name starting with a zero byte is abstract: it lives in a kernel table, not in the file
  tree, and goes away when the socket closes. Otherwise `bind` creates a `Kind::Sock` node at
  the path; error 98 if the name exists. With `len` 2 the system chooses
  an abstract name of five hexadecimal digits.
- `read`, `write`, `readv`, `writev`, `poll`, `select` and epoll work on sockets through
  `fs::Open`, as for pipes.
- `connect` to a name nobody listens on answers 111. So does a name left
  behind and a file that isn't a socket; the wrong kind of socket answers 91. A stream `connect` puts
  itself in the listener's queue and returns at once, and can send before it is accepted. The queue
  holds backlog + 1. When it is full, `connect` waits, or answers 11 when non-blocking.
- Closing a socket with unread data, or a listener with connections in its queue, gives the other end
  error 104, once, after what was already sent to it.
- Writing to a stream whose other end is closed raises signal 13 and answers 32, unless flag
  `0x4000` (no signal) was given, as `Open::write` already does for `PipeW`.
- Flags understood by send and receive: `0x40` do not wait, `0x4000` no signal, `2` peek,
  `0x100` wait for all, `0x40000000` close-on-exec for received files. Others are ignored.
- Options (`getsockopt`, level 1): 3 kind, 4 pending error (reading it clears it), 7 and 8 buffer sizes
  (answer 212992; setting is accepted and ignored), 17 the other end's
  `{ pid i32, uid u32 = 0, gid u32 = 0 }`, 20 and 21 how long receiving and sending wait,
  16 whether the sender's `{ pid, uid, gid }` comes with each message, 30 whether it is listening.
  `setsockopt` ignores the known options that change nothing here. An unknown option answers 92, and
  another level 95.
- Queue limit: 212992 bytes per direction; a writer waits (`Open::wait`) when it is full.
- Message header for 46 and 47, 56 bytes:
  `{ name u64, namelen u32, iov u64, iovlen u64, control u64, controllen u64, flags i32 }`
  (`iov` is at offset 16). Read the header with `mem::get`, the vectors with `sys::iovec`
  (which caps the count at 1024), and each piece with `mem::user` / `mem::user_mut`.

- `readv` and `writev` on a socket are one message, not one for each piece.
- Every call waits first, then checks the program's addresses, then uses the message up.
- Each message costs 256 bytes besides its own, and sending answers 105 when memory is low.

Error numbers used: 22 not in the right state, 88 not a socket, 90 message too long, 91 wrong kind of
socket, 92 unknown option, 93 unknown protocol, 94 unknown kind, 95 not supported on this kind, 97 unknown family, 98 name in use,
104 closed by the other end, 105 no room, 106 already connected, 107 not connected, 109 files that
can't be passed, 111 refused.

### Named pipes

- 133 `mknod(path, mode, dev)` and 259 `mknodat(dir, path, mode, dev)`: mode kind `0o010000`
  makes a `Kind::Fifo`; kind `0o100000` or 0 makes an empty file; anything else answers 1.
- Opening for reading waits until someone opens for writing, and the other way round.
  Non-blocking open for reading succeeds at once; for writing with no reader it answers 6.
- `fs::Pipe` counts readers and writers and `Drop for Open` lowers them. A FIFO's pipe starts
  at 0 and 0, and `sys::open` raises the right count before it waits, so that giving up lowers it.
- `Pipe` also counts every open there ever was. Opening waits for that to change: the other side may
  open, write and close in one turn.
- `read` without a writer gives 0 at once, but `poll` shows nothing until a writer has come and gone.
- Opening for both waits for nobody and needs its own `What`. The bytes are gone when the last end
  closes.

### Shared memory

```rust
pub enum Data { Disk(&'static [u8]), Own(Vec<u8>), Shared(Pages) }
pub struct Pages { frames: BTreeMap<u64, u64>, len: u64 }   // page number to page; one that is missing reads as zeros
```

- `Node::share()` turns `Disk` or `Own` into `Shared`, copying once. It never
  turns back, and sharing alone doesn't count as a change.
- Shrinking lowers `len`, fills what was cut off with zeros, and keeps the pages until the node is
  dropped, so a program still holding a mapping never touches a
  freed page. The `mem::usage().0 / 3` limit in `Node::write_at` and `truncate` still applies.
- `sys::mmap` with flag bits `& 3 == 1`: call `share()` on the node and add a region with
  `Back::Shared { node, off, ro }`. The region keeps the node alive. `ro` says the file was opened for
  reading only, and then writing is refused with error 13, also by `mprotect`.
- Writing through a mapping doesn't raise the file's version, so `save` would miss it. Writable shared
  mappings are therefore only for files that aren't saved. Others still answer 19.
- A read-only shared mapping of a file from the start-up disk stays a `Back::File`. Copying it into
  shared pages would only cost memory.
- Shared memory without a file (flag `0x20`, or `/dev/zero`) is an unnamed shared node.
- A futex in a shared region is known by its physical address, so that it works between programs.
- Code that needs the whole file as one slice (`Node::with`, `save`) gets a copy.
- `Space::fault` for a shared region maps the node's frame with the shared mark instead of
  taking a new page. Past the end of the file, the program gets signal 7.
- **The shared mark is bit 10 of a page entry.** Bit 9 already means "page is still owned"
  (`bits` in `mem.rs`). Every place that frees or copies a program's pages must leave marked
  pages alone:

  | Function in `mem.rs` | Today | With the mark |
  |---|---|---|
  | `Space::remove` | frees each page | clears the entry only |
  | `Space::discard` | frees each page | clears the entry only |
  | `Drop for Space` (`free`) | frees every leaf | skips marked leaves |
  | `Space::fork` | copies the page | skips it; the child brings it in when it needs it |
  | `Space::protect` | rebuilds the bits | keeps bit 10 |

  `Space::split` has to move the offset of a shared region too.

- `fs::init` makes `/dev/shm`. `memfd_create` (319) already makes an unnamed file.

### Passing open files (stage 4)

Control data is a list of `{ len u64, level i32, kind i32 }` headers, each followed by its
data and padded to 8 bytes. Level 1, kind 1 carries `i32` file numbers. On send, look each up
with `sys::file` and keep the `OpenRef`s with the queued message. On receive, give each a new
number with `sys::add_fd` and write the numbers back; if the control buffer is too small,
drop the rest and set flag 8 in the header's `flags`. At most 253 files per message, and 1024 on
their way in all of AXIOM.

Two sockets waiting inside each other would never be freed, and a long chain of them would overflow
the kernel's stack when it is. So a socket that has sockets waiting in it can't be sent, and a socket
can't be sent to one that is itself on its way, or to itself: error 109. A listener counts the
connections in its queue as its own.

## Stages

1. **Stream sockets and `socketpair`**, by path and abstract name. Sample prints `stream ok`.
2. **Datagram and ordered-packet sockets; named pipes.** Sample prints `datagram ok`,
   `fifo ok`.
3. **Shared mappings.** Sample: parent makes a memory file, maps it shared, forks; the child
   writes; the parent reads the child's bytes; prints `shared ok`.
4. **Passing open files.** Sample passes a pipe end through a `socketpair`; prints
   `passed ok`.

## Done when

- `locals` prints the same inside AXIOM as on this computer.
- A perl one-liner that listens on a local socket, forks, connects and echoes a line prints
  the same inside AXIOM as on this computer. (`socket`, `bind`, `listen`, `accept` and
  `connect` are built into perl; no module files are needed.)
- Free memory in `/proc/meminfo` is the same before and after running the sample 100 times.
- Every `attack` step is refused.

## Tests

- `local_sockets_work_as_they_do_on_linux`: run `locals` on this computer and inside AXIOM and compare.
  It leaves out how much exactly a queue holds, and touching a page that is already mapped after the
  file shrinks: AXIOM differs there on purpose.
- `everyday_linux_programs_agree_with_this_computer`: the perl one-liner.
- `attack`, each expecting an error and no panic:
  - `bind`, `connect`, `sendto` with the address at a kernel address; with `len` of
    `0xFFFF_FFFF`.
  - `accept`, `getsockname`, `recvfrom` with the length pointer at a kernel address.
  - `sendmsg` and `recvmsg` with the header at a kernel address; with `iov` at a kernel
    address; with `iovlen` of `1 << 40`; with `control` at a kernel address; with
    `controllen` smaller than one header and larger than `1 << 40`.
  - `getsockopt` with the value and the length pointer at kernel addresses.
  - `socketpair` with `fds` at a kernel address.
  - Map a memory file shared, `munmap` it, close the file, then read the old address: signal
    11, not a kernel panic.
  - Map shared, fork, both exit; then check free memory returned.

## Open questions

- **Who may connect to whom.** Default: anyone; every program is user 0.
- **A `Kind::Sock` name left behind after its socket closes.** Default: it stays, as on Linux,
  and `connect` answers 111.
- **`Data::Shared` for files the person later saves (spec 05).** Default: spec 05 treats a
  shared file like any other changed file and writes its bytes at save time.

## Documents to write from

- Linux manual pages: `unix(7)`, `socket(2)`, `sendmsg(2)`, `cmsg(3)`, `fifo(7)`, `mmap(2)`,
  `memfd_create(2)`.
