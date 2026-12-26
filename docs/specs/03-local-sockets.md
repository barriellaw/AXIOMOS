# 03. Local sockets, named pipes and shared memory

**Status:** Not built.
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
- Shared mappings of memory files (`memfd_create`, files under `/dev/shm`).
- Passing open files over a socket (stage 4).

## Out of scope

- Internet sockets. Spec 06 adds them to the same layer.
- System V shared memory (29, 30, 31, 67). Leave unknown; programs fall back.
- Shared mappings of files that came from the start-up disk and must stay in step with a
  saved copy. A shared mapping here is memory that two programs see; spec 05 decides what is
  saved.

## Design

**One socket module, with the family as an enum.** `sock.rs` owns the system calls' logic and
dispatches on `Side::Local` now and `Side::Inet` in spec 06. The style of the kernel is enums
and `match`, not traits (`fs::What`, `fs::Kind`).

**A local stream socket is two byte queues**, one per direction, like `fs::Pipe`. Datagram and
ordered-packet sockets keep a queue of whole messages.

**Shared file data lives in whole pages with one address in the kernel.** Today a file's
bytes are a `Vec<u8>` (`fs::Data::Own`). A `Vec` moves when it grows, so pages lent to a
program would be freed under it. The new `Data::Shared` keeps a list of page frames and maps
them one after another at an address reserved in the kernel's heap range, so
`Data::bytes()` still returns one slice and nothing that reads files changes. Programs' page
tables point at the same frames.

Turned down: mapping the frames behind an existing `Vec`. It works until the file grows.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/sock.rs` | **new**. Socket state and every socket call |
| `system/kernel/src/fs.rs` | `What::Sock(Rc<Sock>)`; `Kind::Sock` (a name on the disk tree) and `Kind::Fifo(Rc<Pipe>)`; `Data::Shared`; `Node::share()`; `/dev/shm` in `fs::init`; arms in `Open::readable`, `writable`, `hung_up`, `read`, `write`; `Node::full_mode` gives `0o140000` for a socket and `0o010000` for a FIFO |
| `system/kernel/src/mem.rs` | `Back::Shared { node, off }`; a shared mark in page entries (see Contracts); `reserve(len) -> u64` for a run of kernel addresses |
| `system/kernel/src/sys.rs` | Arms 41 to 55, 288, 133, 259 call into `sock`/`fs`; remove them from the declined arm; `mmap` accepts shared mappings of `Data::Own` and `Data::Shared` files; `open` handles `Kind::Fifo` and refuses `Kind::Sock` with error 6 |
| `system/kernel/src/main.rs` | `mod sock;` |
| `system/userland/src/bin/locals.rs` | **new** sample; `put` line in `build.rs` to `programs/locals` |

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
- Kind, low 4 bits: 1 stream, 2 datagram, 5 ordered packets. Others answer error 93. Kind may
  carry `0o4000` (non-blocking) and `0o2000000` (close on exec).
- Address: `{ family u16 = 1, path [u8; 108] }`. `len` is 2 plus the bytes of the name. A
  name starting with a zero byte is abstract: it lives in a kernel table, not in the file
  tree, and goes away when the socket closes. Otherwise `bind` creates a `Kind::Sock` node at
  the path; error 98 if the name exists.
- `read`, `write`, `readv`, `writev`, `poll`, `select` and epoll work on sockets through
  `fs::Open`, as for pipes.
- `connect` to a name nobody listens on answers 111. A stream `connect` waits until `accept`
  takes it, or answers 115 when non-blocking. Backlog is at most 128; a full backlog answers
  11.
- Writing to a stream whose other end is closed raises signal 13 and answers 32, unless flag
  `0x4000` (no signal) was given, as `Open::write` already does for `PipeW`.
- Flags understood by send and receive: `0x40` do not wait, `0x4000` no signal, `2` peek,
  `0x100` wait for all, `0x40000000` close-on-exec for received files. Others are ignored.
- Options (`getsockopt`, level 1): 3 kind, 4 pending error (always 0), 7 and 8 buffer sizes
  (answer 212992; setting is accepted and ignored), 17 the other end's
  `{ pid i32, uid u32 = 0, gid u32 = 0 }`, 30 whether it is listening. An unknown option
  answers 92. `setsockopt` accepts every level 1 option and ignores it.
- Queue limit: 212992 bytes per direction; a writer waits (`Open::wait`) when it is full.
- Message header for 46 and 47, 56 bytes:
  `{ name u64, namelen u32, iov u64, iovlen u64, control u64, controllen u64, flags i32 }`
  (`iov` is at offset 16). Read the header with `mem::get`, the vectors with `sys::iovec`
  (which caps the count at 1024), and each piece with `mem::user` / `mem::user_mut`.

Error numbers used: 88 not a socket, 89 no address given, 90 message too long, 92 unknown
option, 93 unknown protocol, 95 not supported on this kind, 97 unknown family, 98 name in use,
106 already connected, 107 not connected, 111 refused, 115 in progress.

### Named pipes

- 133 `mknod(path, mode, dev)` and 259 `mknodat(dir, path, mode, dev)`: mode kind `0o010000`
  makes a `Kind::Fifo`; kind `0o100000` or 0 makes an empty file; anything else answers 1.
- Opening for reading waits until someone opens for writing, and the other way round.
  Non-blocking open for reading succeeds at once; for writing with no reader it answers 6.
- `fs::Pipe` counts readers and writers and `Drop for Open` lowers them. A FIFO's pipe starts
  at 0 and 0, and `sys::open` raises the right count.

### Shared memory

```rust
pub enum Data { Disk(&'static [u8]), Own(Vec<u8>), Shared(Pages) }
pub struct Pages { base: u64, frames: Vec<u64>, len: u64 }   // base: reserved kernel address
```

- `Node::share()` turns `Disk` or `Own` into `Shared`, copying once. `mem::reserve` gives it
  1 GB of kernel addresses from the heap range (`HEAPS.next`); a file is limited to that.
- Growing appends frames and maps them at `base + n * 4096`. Shrinking lowers `len` and keeps
  the frames until the node is dropped, so a program still holding a mapping never touches a
  freed page. The `mem::usage().0 / 3` limit in `Node::write_at` and `truncate` still applies.
- `sys::mmap` with flag bits `& 3 == 1`: call `share()` on the node and add a region with
  `Back::Shared { node, off }`. The region keeps the node alive.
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
  | `Space::fork` | copies the page | points the child at the same frame, marked |
  | `Space::protect` | rebuilds the bits | keeps bit 10 |

- `fs::init` makes `/dev/shm`. `memfd_create` (319) already makes an unnamed file.

### Passing open files (stage 4)

Control data is a list of `{ len u64, level i32, kind i32 }` headers, each followed by its
data and padded to 8 bytes. Level 1, kind 1 carries `i32` file numbers. On send, look each up
with `sys::file` and keep the `OpenRef`s with the queued message. On receive, give each a new
number with `sys::add_fd` and write the numbers back; if the control buffer is too small,
drop the rest and set flag 8 in the header's `flags`. At most 253 files per message.

## Stages

1. **Stream sockets and `socketpair`**, by path and abstract name. Sample prints `stream ok`.
2. **Datagram and ordered-packet sockets; named pipes.** Sample prints `datagram ok`,
   `fifo ok`.
3. **Shared mappings.** Sample: parent makes a memory file, maps it shared, forks; the child
   writes; the parent reads the child's bytes; prints `shared ok`.
4. **Passing open files.** Sample passes a pipe end through a `socketpair`; prints
   `passed ok`.

## Done when

- `/programs/locals` prints all five lines.
- A perl one-liner that listens on a local socket, forks, connects and echoes a line prints
  the same inside AXIOM as on this computer. (`socket`, `bind`, `listen`, `accept` and
  `connect` are built into perl; no module files are needed.)
- Free memory in `/proc/meminfo` is the same before and after running the sample 100 times.
- Every `attack` step is refused.

## Tests

- `linux_windows_and_dos_programs_run`: run `/programs/locals`, assert the lines.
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
