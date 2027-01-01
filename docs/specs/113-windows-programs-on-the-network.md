# 113. Windows programs on the network

**Status:** Not built.
**Needs first:** nothing.
**Needed by:** nothing yet.

## Why

Of Windows programs that use the network, curl has run, and no other was tried (`docs/STATUS.md`). Curl is the exception: it asks a socket, waits, and asks again. Most others let the system go on with the work and hear later that it is done.

- **Work that goes on after the call is refused** with error 10045: `listed`, `WSASocketW`, `WSAAccept` and `WSAIoctl` in `winrun/net.rs`.
- **`CreateIoCompletionPort` takes no socket:** in `winrun/extra.rs` every handle but "none" is error 87.
- **Nobody says whom to trust.** `CertOpenStore` and its like aren't there, so a program can't check a website's certificate.

What that stops was read from the programs themselves on 2027-01-01. rclone 1.76.1, written in Go as many tools are, names `ConnectEx`, `AcceptEx` and `GetQueuedCompletionStatusEx`. xh 0.26.4, written in Rust, imports `NtDeviceIoControlFile` and `NtCancelIoFileEx`, by which its library asks `\Device\Afd` about sockets, and eighteen functions of `crypt32`. **Neither has been started in AXIOM.**

## In scope

- Sockets with work that goes on, told by events and by completion ports. `ConnectEx`, `AcceptEx`, and what Rust's programs ask.
- Certificates: AXIOM's list, and its check, under the names that Windows has for them.
- `winhttp`, and of `wininet` what fetches a page, over AXIOM's own secure connections.

## Out of scope

- Secure connections by `secur32` (Schannel), which programs bring their own keys and messages to. `security()` goes on declining. xh has it behind an option.
- Files and named pipes whose work goes on: 32, which builds on `Obj::Port` too. A port takes a file here only as "Ports" says.
- Proxies and a company's sign-in: 76, which puts its functions in the same file. Sending whole files (`TransmitFile`), other protocols, raw sockets.
- .NET: it needs more than this.

## Design

**One thread of AXIOM's own does what goes on.** It waits with `epoll` for all sockets that have something to do. Turned down: a thread for each piece of work. A server has thousands, and each would count against the program's limit. Turned down too: io_uring, which the kernel doesn't have.

**What can be done at once is done at once.** The call first tries without waiting. Only what Linux answers with 11 goes to the thread. So a busy connection costs no change of thread.

**No way round the check.** As in `fetch`: a program may ask to ignore a wrong certificate, and gets the error all the same. The answer of the check is always AXIOM's own, from `system/crypto`. Programs that bring their own check, as Go's do when they bring their own list, aren't touched by this.

**No new call in the kernel.** All of it is in `winrun`.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/winrun/net.rs` | `WSA...` with `OVERLAPPED`; the extension functions; options |
| `system/userland/src/bin/winrun/later.rs` | **new**. Work that goes on: the lists, the thread, how it ends |
| `system/userland/src/bin/winrun/afd.rs` | **new**. `\Device\Afd` |
| `system/userland/src/bin/winrun/trust.rs` | **new**. `crypt32`'s certificates |
| `system/userland/src/bin/winrun/http.rs` | **new**. `winhttp` and `wininet` |
| `system/userland/src/bin/winrun/kernel.rs` | `Done` with how it ended; `GetOverlappedResult`, `CancelIo`, `CancelIoEx`, `SetFileCompletionNotificationModes` for sockets; `NtCreateFile`; waiting on a socket's handle |
| `system/userland/src/bin/winrun/extra.rs` | `CreateIoCompletionPort` and its like |
| `system/userland/src/bin/winrun/main.rs` | The new files; `winhttp`, `wininet`, `mswsock` in `BUILT_IN` |
| `system/userland/src/bin/fetch/http.rs` | Included by `#[path]`: addresses and answers are read there and nowhere else |
| `system/crypto/src/web.rs` | `chain` |
| `system/samples/src/bin/later.rs`, `system/samples/src/bin/pages.rs` | **new**. Test programs |
| `system/samples/build.rs`, `build.rs`, `src/lib.rs` | Both, as for `sockets` |
| `tests/network.rs`, `tests/crypto.rs`, `tests/axiom.rs` | Below |

## Contracts

### Work that goes on

`OVERLAPPED` is 32 bytes: how it ended (8), bytes (8), a place in a file (8), an event (8).

```rust
struct Work { s: S, id: u64, what: What, o: usize, event: Option<Arc<Obj>>, port: Option<(Arc<Obj>, usize)>, quiet: bool }
enum What { Get { v: Vec<[usize; 2]>, flags: usize, from: usize, len: usize }, Put { v: Vec<[usize; 2]>, done: usize, to: Vec<u8> }, Join, Take { new: S, buf: usize, lens: [u32; 3] }, Look { .. } }
```

- **Beginning.** How it ended is set to `0x103` ("not yet"), and the event is reset. The list of pieces is copied: a program may free it at once, not the buffers. So is the address in `Put`. If it can be done now, it ends now and the call answers 0. Otherwise the call answers -1 with error 997.
- **Order.** Each socket has one list for receiving and accepting, one for sending and connecting. A piece of work goes behind those before it, also when the socket is ready. Ordinary `recv` and `send` don't look at the list; on Windows mixing them has no order either.
- **Ending,** always in this order: bytes; how it ended; the event; the port. Another thread may reuse the memory as soon as it sees how it ended, so nothing touches it after that but the port's entry, which holds its own copy.
- **Sending** ends when all was taken, not a part. Receiving ends with what there is, at least one byte; 0 is the end of the connection. Flag `0x8` of `WSARecv` (wait for all) is honoured.
- **No entry at the port** when the event's lowest bit is 1, which then doesn't belong to its number, or when it ended at once and the program asked so by `SetFileCompletionNotificationModes` with 1. With 2 the handle's own state isn't set. Any other bit is error 87.
- **With a function to call** (`lpCompletionRoutine`): error 10045, as today. See "Open questions".
- **`closesocket`** ends everything of that socket with `0xC000_0120` before the number is given back. `Known::id` says whether a number still means the same socket: the thread compares it under the lock before it touches a file number.
- **A program may have 65,536 pieces of work,** 4,096 for one socket. More is error 10055. Nothing is logged for each.

How it ended, and the two errors that programs see:

| Ended | `GetLastError` | `WSAGetLastError` | When |
|---|---|---|---|
| 0 | 0 | 0 | It worked |
| `0x8000_0005` | 234 | 10040 | The message was longer than the buffer |
| `0xC000_0005` | 998 | 10014 | The buffer is gone |
| `0xC000_0120` | 995 | 995 | Cancelled, or the socket was closed |
| `0xC000_020D` | 64 | 10054 | Cut off by the other side |
| `0xC000_0241` | 1236 | 10053 | Cut off here |
| `0xC000_0236` | 1225 | 10061 | Nobody answers at that port |
| `0xC000_00B5` | 121 | 10060 | No answer in time |
| `0xC000_023C`, `0xC000_023D` | 1231, 1232 | 10051, 10065 | No way there |

Anything else: `0xC000_0001`, 31, 10022. The table is one function, and `RtlNtStatusToDosError` uses it. **Not confirmed** on a Windows: it is from Microsoft's lists.

`GetOverlappedResult` and `WSAGetOverlappedResult` answer from the memory; while it says "not yet" they give error 996 or wait, on the event or, without one, on the socket. `HasOverlappedIoCompleted` is a macro that reads the memory. `CancelIoEx` with 0 cancels all of a socket, else the one with that address, and 1168 when there is none; `CancelIo` only what this thread began. Cancelling something that has just ended is no error.

### The thread

Started by the first work that can't end at once, with `own_thread`, or the program would wait for it when its first thread leaves. It holds `epoll` with `EPOLLONESHOT` for each socket, and an `eventfd` to be woken by.

- One lock, `LATER`, for lists and sockets. It is never held while the program's memory is written, while `KNOWN` or `WATCHES` is taken, or while `changed` is called. Whoever takes a piece of work out of its list, by ending or cancelling, is the only one who ends it.
- The program's memory is written by the kernel alone (`recvmsg`), which answers 14 when it is gone. `OVERLAPPED` itself has to stay until the end, as on Windows.
- While this thread has work, `look` leaves the socket's errors (`SO_ERROR`) to it: Linux tells each once.

### Ports

`Done` becomes `(key, address, bytes, how it ended)`, so that what `PostQueuedCompletionStatus` was given is never read as an address.

- `CreateIoCompletionPort(handle, port, key, n)`: with a handle and 0 it makes a port and joins the two. A socket, an `Obj::File` or an `afd` handle joins one port and never another: the second time is 87, a handle that isn't one 6.
- For a file, `read` and `write` in `kernel.rs` go on ending at once, and then put an entry if an `OVERLAPPED` was given.
- `GetQueuedCompletionStatus` answers 0 and the error from the table when what it took had failed, and then sets the address. Only a wait that ran out sets the address to 0. `GetQueuedCompletionStatusEx` puts how it ended into the third word of each entry, and answers 1 whatever that was; 258 when time ran out. Closing the port ends the waiting with 735.

### The extension functions

`WSAIoctl` with `0xC800_0006` and a name of 16 bytes gives an address:

| Name | Function |
|---|---|
| `25a207b9-ddf3-4660-8ee9-76e58c74063e` | `ConnectEx` |
| `b5367df1-cbac-11cf-95ca-00805f48a192` | `AcceptEx` |
| `b5367df2-cbac-11cf-95ca-00805f48a192` | `GetAcceptExSockaddrs` |
| `7fda2e11-8630-436f-a031-f536a6eec157` | `DisconnectEx` |
| `f689d7c8-6f1f-436b-8a53-e54fe351c322`, `a441e712-754f-43ca-84a7-0dee44cf606d` | `WSARecvMsg`, `WSASendMsg` |

Any other is 10022. `mswsock.dll` exports the first two and the third by name.

- `ConnectEx` wants a socket that has a place (`bind`), else 10022, and may bring first bytes to send. `AcceptEx` takes a socket the program made: the connection takes that socket's place with `dup3`, so its number stays, and `Known` is carried over. With room for first bytes it ends only when some came. Two addresses of at least 16 bytes more than an address follow in the buffer.
- Options `0x7010` and `0x700B` (the socket has become an ordinary one) say yes and mark it `joined`. Before that `getpeername` works too, which Windows refuses; nobody relies on a no.
- `0x4800_0022` and `0x4800_001D` (the socket below) give the socket itself. `0x9800_000C` says yes: AXIOM never reports a lost datagram as an error.

### `\Device\Afd`

`NtCreateFile` on a name that begins with `\Device\Afd` gives an `Obj::Afd`; on any other name it answers `0xC000_0034`, as long as nobody built more. On it `NtDeviceIoControlFile` takes `0x0001_2024` only, others are `0xC000_0010`. In and out are the same memory: a time limit (8 bytes, in 100 ns, less than 0 from now), a count, which must be 1, a flag (4 bytes each), then a socket (8), what is asked (4), how that went (4).

| Bit | Linux |
|---|---|
| `0x1` something to read, `0x80` somebody to accept | 1 |
| `0x4` can send | 4 |
| `0x8` the other side is done | `0x2000` |
| `0x10` cut off | 8, 16 |
| `0x20` closed here | `closesocket` |
| `0x100` couldn't connect | 8, before it was joined |

It ends once, with the bits that are true and were asked. The address in the port's entry is the call's `ApcContext`. `NtCancelIoFileEx` cancels by the address of its status block.

### Certificates

- `CertOpenSystemStoreW`, `CertOpenSystemStoreA` and `CertOpenStore` (providers 9, 10, 13 and 2): `ROOT` holds what is in `/axiom/roots.pem`; `CA`, `MY` and others are empty; provider 2 makes an empty one in memory. `CertEnumCertificatesInStore`, `CertCreateCertificateContext`, `CertAddCertificateContextToStore`, `CertAddEncodedCertificateToStore`, `CertDuplicate...`, `CertFree...`, `CertCloseStore`. What a program adds to `ROOT` is its own and gone afterwards, and counts for no check.
- `CertGetCertificateChain` asks `chain` with the certificates it was given, at the time it was given. `dwErrorStatus`: `0x20` nobody trusted vouches, `0x1` not valid now, `0x8` damaged, `0x10` for something else. An engine of its own with a store that the program says to trust alone (`hExclusiveRoot`) is refused with 87.
- `CertVerifyCertificateChainPolicy` for websites (4) checks the name that it is given, by `chain`, and answers in `dwError`: `0x800B_0109` stranger, `0x800B_010F` name, `0x800B_0101` time, `0x8009_6004` damaged. **Its flags to ignore something are left unread,** and `AXIOM_TRACE=1` says so. Other policies: 0 answer, error 2.

```rust
/// Whether somebody in `trust` vouches for the first of `certs` (DER) at that time, and, if given, that it is for this name. Gives the chain, the root last.
pub fn chain(certs: &[&[u8]], name: Option<&str>, trust: &Trust, now: u64) -> Result<Vec<Vec<u8>>, Why>
```

It uses the same library and the same settings as `web`, and `tests/crypto.rs` asks both the same.

### `winhttp` and `wininet`

| | |
|---|---|
| `WinHttpOpen`, `Connect`, `OpenRequest`, `SendRequest`, `WriteData`, `ReceiveResponse`, `QueryHeaders`, `QueryDataAvailable`, `ReadData`, `CloseHandle`, `CrackUrl`, `SetOption`, `QueryOption`, `SetTimeouts`, `AddRequestHeaders`, `SetStatusCallback` | `http.rs`, blocking; and with `WINHTTP_FLAG_ASYNC` on a thread of AXIOM's own for each request, at most 32, told by the callback |
| `InternetOpenW`, `InternetOpenUrlW`, `InternetConnectW`, `HttpOpenRequestW`, `HttpSendRequestW`, `HttpQueryInfoW`, `InternetReadFile`, `InternetCloseHandle`, and the same with `A` | The same underneath |

- Secure by `web`, trust from `/axiom/roots.pem`. Setting `SECURITY_FLAG_IGNORE_...` answers 1 and changes nothing; the request then fails with 12175 (`winhttp`), or 12045 stranger, 12038 name, 12037 time (`wininet`).
- Follows at most 10 redirections, never from `https` to `http`. Programs' own headers can't hold a line end: 87. Headers from a server at most 64 KB. What `fetch` refuses as ambiguous is 12152.
- Cookies live as long as the session and go only where they came from. Nothing is kept on the disk.
- Anything else of the two libraries isn't there, and a program that calls it is told so by name, as today.

## Stages

1. **Work that goes on,** with events and ports, for `WSASend`, `WSARecv`, `WSASendTo`, `WSARecvFrom`; results and cancelling.
2. **The extension functions and `\Device\Afd`.** rclone and xh fetch a page by `http`.
3. **Certificates.** The same by `https`.
4. **`winhttp` and `wininet`.**

## Done when

- `rclone.exe` and `xh.exe`, as their makers publish them, fetch a page by `https` from a real website and from a test server, and refuse that server when its certificate is for another name, over, or from nobody known.
- `later.exe` serves 1,000 connections at once from one port and one thread.

## Tests

- `later.exe`, on every run, prints one line for each: at once and not at once; three receives in order; a send of 8 MB to somebody who reads slowly; cancelled before and after; the socket closed with work left; a port with and without the quiet flag; an address that was posted and is no address; 1,000 connections.
- The same for `ConnectEx`, `AcceptEx` with and without first bytes, and each `afd` bit.
- `tests/network.rs`: `pages.exe` against the servers that `knows web` uses already, with right, wrong, old and unknown certificates, and another list in the place of `/axiom/roots.pem`. Every way of asking to ignore it is tried.
- `chain` and `web` give the same answer for every certificate there is in the tests.
- rclone and xh by `.expect` files of `tests/outside`, when they are there; by hand with the real Internet. Their versions go into `docs/STATUS.md`.
- No `attack` step: the kernel doesn't change.

## Open questions

- Functions that are called when work is done (`lpCompletionRoutine`, `QueueUserAPC`)? Default: refused, as today. Neither program uses them. They need waits that can be interrupted (`SleepEx`), for the whole of `winrun`.
- Schannel? Default: later and on its own. rustls can be driven from memory, but a program sees sizes and steps that only a Windows could confirm.
- Does xh ask `crypt32` in its ordinary way too, or only behind its option? **Not confirmed.** Default: build stage 3 as written, because Go asks the same three functions.

## Documents to write from

- Microsoft's pages on `WSARecv`, `WSASend`, `OVERLAPPED`, `GetQueuedCompletionStatusEx`, `AcceptEx`, `ConnectEx`, `SIO_GET_EXTENSION_FUNCTION_POINTER`, `CertGetCertificateChain`, `CertVerifyCertificateChainPolicy`, `WinHttpSendRequest`; "[MS-ERREF]" for the numbers.
- `\Device\Afd` isn't documented by Microsoft. What it takes is described in the README of wepoll and in the source of Rust's `mio`, whose licences (BSD, MIT) allow reading. Write from what they say, not from their lines.
- `epoll(7)`, `recvmsg(2)`. [06](06-networking.md), and "Windows" in [49](49-cryptography.md) if it says anything of certificates by then.
