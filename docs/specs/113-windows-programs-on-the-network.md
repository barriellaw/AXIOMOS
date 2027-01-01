# 113. Windows programs on the network

**Status:** Not built.
**Needs first:** nothing.
**Needed by:** nothing yet.

## Why

Of Windows programs that use the network, curl has run, and no other was tried (`docs/STATUS.md`). Curl is the exception: it asks a socket, waits, and asks again. Most others let the system go on with the work and hear later that it is done.

- **Work that goes on after the call is refused** with error 10045: `listed` and `WSAIoctl` in `winrun/net.rs`. (The same number in `WSASocketW` and `WSAAccept` is about other things, and stays.)
- **`CreateIoCompletionPort` takes no socket:** in `winrun/extra.rs` every handle but "none" is error 87.
- **Nobody says whom to trust.** `CertOpenStore` and its like are there and refuse, so a program can't check a website's certificate.

What that stops was read from the programs themselves on 2027-01-01. rclone 1.76.1, written in Go as many tools are, names `ConnectEx`, `AcceptEx` and `GetQueuedCompletionStatusEx`. xh 0.26.4, written in Rust, imports `NtDeviceIoControlFile` and `NtCancelIoFileEx`, by which its library asks `\Device\Afd` about sockets, and eighteen functions of `crypt32`. **Neither has been started in AXIOM.**

## In scope

- Sockets with work that goes on, told by events and by completion ports. `ConnectEx`, `AcceptEx`, and what Rust's programs ask.
- Certificates: AXIOM's list, and its check, under the names that Windows has for them.
- `winhttp`, and of `wininet` what fetches a page, over AXIOM's own secure connections.

## Out of scope

- Secure connections by `secur32` (Schannel), which programs bring their own keys and messages to. `security()` goes on declining. xh has it behind an option.
- Files and named pipes whose work goes on: 32, which builds on `Obj::Port` too. A port takes a file here only as "Ports" says.
- Proxies and a company's sign-in: 76, which puts its functions in `net.rs`; once `http.rs` is there, those of `winhttp` belong into that. Sending whole files (`TransmitFile`), other protocols, raw sockets.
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
| `system/userland/src/bin/winrun/base.rs`, `system/userland/src/bin/winrun/kernel.rs`, `system/userland/src/bin/winrun/extra.rs` | **The stand-ins go** in the commit that brings the real function: `more()` in `kernel.rs` and the list of `Cert...` in `extra.rs` come after the real ones and would win |
| `system/userland/src/bin/winrun/kernel.rs` | `Done` with how it ended; `GetOverlappedResult`, `CancelIo`, `CancelIoEx`, `SetFileCompletionNotificationModes` for sockets; `NtCreateFile`; waiting on a socket's handle |
| `system/userland/src/bin/winrun/extra.rs` | `CreateIoCompletionPort` and its like |
| `system/userland/src/bin/winrun/main.rs` | The new files; `winhttp`, `wininet`, `mswsock` in `BUILT_IN` |
| `system/userland/src/bin/fetch/http.rs` | Included by `#[path]`: addresses and answers are read there and nowhere else. More is asked of it: see "`winhttp` and `wininet`" |
| `system/crypto/src/web.rs` | `chain`; `Trust` keeps the certificates themselves too |
| `system/userland/src/bin/knows.rs` | `chain` beside `web` |
| `system/samples/src/bin/later.rs`, `system/samples/src/bin/web-pages.rs` | **new**. Test programs |
| `system/samples/build.rs`, `build.rs`, `src/lib.rs` | Both, as for `sockets`. `PAGES` in `src/lib.rs` is something else already |
| `tests/network.rs`, `tests/crypto.rs`, `tests/fetch.rs`, `tests/axiom.rs` | Below |

## Contracts

### Work that goes on

`OVERLAPPED` is 32 bytes: how it ended (8), bytes (8), a place in a file (8), an event (8).

```rust
struct Work { s: S, id: u64, what: What, state: usize, entry: usize, event: Option<Arc<Obj>>, port: Option<(Arc<Obj>, usize)>, quiet: bool, thread: u32, busy: bool }
enum What { Get { v: Vec<[usize; 2]>, had: usize, flags: usize, from: usize, len: usize }, Put { v: Vec<[usize; 2]>, done: usize, to: Vec<u8> }, Join { to: Vec<u8>, first: Vec<[usize; 2]>, done: usize }, Take { new: S, buf: usize, lens: [u32; 3] }, Look { .. } }
```

`state` is where "how it ended" and the bytes are written, `entry` the address in the port's entry: for `OVERLAPPED` the same, for `\Device\Afd` not. `thread` is for `CancelIo`.

- **Beginning.** How it ended is set to `0x103` ("not yet"), and the event is reset. The list of pieces is copied: a program may free it at once, not the buffers. So is the address in `Put` and `Join`. If it can be done now, it ends now and the call answers 0. If it has to wait, the call answers -1 with error 997.
- **If it fails at once,** the call answers -1 with the error, and that is all: no event, no entry at the port. Microsoft says so of every error but 997, and Go uses the memory again at once. The same for files.
- **Order.** Each socket has one list for receiving and accepting, one for sending and connecting. New work goes behind what is there, also when the socket is ready. Ordinary `recv` and `send` don't look at the list; on Windows mixing them has no order either.
- **While a piece is being done it stays at the head, marked `busy`,** so nobody overtakes it, and the lock isn't held meanwhile. Cancelling leaves a busy one alone: it ends by itself a moment later, with what it got. If it finds nothing to do, the mark goes, and only then is a cancel carried out that came meanwhile. So no byte is read and then reported as cancelled.
- **The number of a file is used only while it is sure to be the socket's.** `KNOWN` is held from the comparison of `Known::id` through the one call (`recvmsg`, `sendmsg`, `connect`, `accept4`, `dup3`), which never waits. Putting a piece into a list and `epoll_ctl` happen under it too, after the same comparison: otherwise a piece gets into the list of a socket that was just closed and never ends, or two threads overwrite what the other wanted to wait for.
- **Ending,** always in this order: bytes; how it ended; the event; the port; and then `changed`, also without an event and a port, or nobody who waits in `GetOverlappedResult` hears of it. Another thread may reuse the memory as soon as it sees how it ended, so nothing touches it after that but the port's entry, which holds its own copy.
- **Sending** ends when all was taken, not a part. Receiving ends with what there is, at least one byte; 0 is the end of the connection. Flag `0x8` of `WSARecv` (wait for all) is honoured.
- **No entry at the port** either when the event's lowest bit is 1, which then doesn't belong to its number, or when it ended at once and the program asked so by `SetFileCompletionNotificationModes` with 1. With 2 the handle's own state isn't set. Any other bit is error 87. The two are kept in `Known`, and in `Obj::Afd` and `Obj::File` for those.
- **With a function to call** (`lpCompletionRoutine`): error 10045, as today. See "Open questions".
- **`closesocket`,** in this order: it takes the socket out of `KNOWN`, so that nobody finds it any more; empties its lists and ends what was in them with `0xC000_0120`; waits for a busy piece, **holding no lock,** because that one needs `KNOWN`; and gives the number back. A question by `\Device\Afd` ends well instead, with bit `0x20`. An `AcceptEx` keeps the numbers of both sockets, also after it has moved to the new one's list: closing either ends it, and `CancelIoEx` finds it by either.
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

Anything else: `0xC000_0001`, 31, 10022. The table is one function, and `RtlNtStatusToDosError` asks it after its own rows, which stay as they are, 317 for what nobody knows included: Rust's library needs 6 for a closed socket. **Not confirmed** on a Windows: it is from Microsoft's lists.

`GetOverlappedResult` and `WSAGetOverlappedResult` answer from the memory; while it says "not yet" they give error 996 or wait, on the event or, without one, until the memory says something else, looked at after each `changed`. (A socket isn't in `HANDLES`, so `wait` can't take it. Its own state is `Known::told`: set when a piece without an event ends, unless mode 2 was chosen, and cleared when one begins.) `HasOverlappedIoCompleted` is a macro that reads the memory. `CancelIoEx` with 0 cancels all of a socket, else the one with that address, and 1168 when there is none; `CancelIo` only what this thread began. Cancelling something that has just ended is no error.

**Linux's own way of not waiting.** `recvmsg` and `sendmsg` have a flag for it (`0x40`). `connect` and `accept4` go by `O_NONBLOCK` alone, and one that waited would stop the thread for all. So the first `ConnectEx` or `AcceptEx` of a socket turns that on for good, and what the *program* chose (`FIONBIO`) moves into `Known::waits`. The function `waits` in `net.rs` asks that from then on, and ordinary calls on such a socket wait with `poll` between two tries: at most 50 ms at a time, asking `same()` before each (the number may be another's by then), and until the time limit of option 20 or 21 has run out, which is 10060. `poll` itself knows nothing of those. `get` and `put` can't be used as they are: they make 110 of 11 (`slow`).

### The thread

Started by the first work that can't end at once, with `own_thread`, or the program would wait for it when its first thread leaves. It holds `epoll` with `EPOLLONESHOT` for each socket, and an `eventfd` to be woken by.

- **The locks are always taken in this order:** `CHANGED`, `WATCHES`, `KNOWN`, `LATER`. The first three stand so today (`wait` in `kernel.rs`, `look` in `net.rs`). So `changed` is never called, nor `WATCHES` taken, while `KNOWN` is held.
- `LATER` is for lists and sockets. It is never held while the program's memory is written, while `KNOWN` or `WATCHES` is taken, or while `changed` is called. Whoever takes a piece of work out of its list, by ending or cancelling, is the only one who ends it.
- The program's memory is written by the kernel alone (`recvmsg`), which answers 14 when it is gone. `OVERLAPPED` itself has to stay until the end, as on Windows.
- Linux tells each error (`SO_ERROR`) once. So the thread reads it through `trouble` only, which writes it into `Known`, as `select`, `WSAPoll` and `getsockopt` do; whoever comes second finds it there. `recvmsg` and `sendmsg` use it up as well, so what they say goes through `note`, and **0 is the end of a connection only if `Known::lost` is 0.** Otherwise the first of two waiting pieces hears that the other side cut it off, and the second that all is well. `get` has the same guard.

### Ports

`Done` becomes `(key, address, bytes, how it ended)`, so that what `PostQueuedCompletionStatus` was given is never read as an address.

- `CreateIoCompletionPort(handle, port, key, n)`: with a handle and 0 it makes a port and joins the two. A socket, an `Obj::File` or an `afd` handle joins one port and never another: the second time is 87, a handle that isn't one 6. Port and key are kept in `Known`, `Obj::File` and `Obj::Afd`.
- For a file, `read` and `write` in `kernel.rs` go on ending at once, and then put an entry if an `OVERLAPPED` was given.
- `GetQueuedCompletionStatus` answers 0 and the error from the table when what it took had failed, and then sets the address. Whenever nothing was taken, because time ran out or the port is gone, the address is 0: otherwise a program takes what stood there for a piece that failed. `GetQueuedCompletionStatusEx` puts how it ended into the third word of each entry, and answers 1 whatever that was; 258 when time ran out. **Closing the port** ends the waiting with 735: `CloseHandle` sets a mark in `Obj::Port` and calls `changed`, because those who wait hold the port too and would never hear of it. The mark is set when the *last* handle of the port goes (`DuplicateHandle` makes more). `port_take` today makes 258 of every no of `wait`: with the mark, or when the handle is gone before it looks again, it is 735.

### The extension functions

`WSAIoctl` with `0xC800_0006` and a name of 16 bytes gives an address:

| Name | Function |
|---|---|
| `25a207b9-ddf3-4660-8ee9-76e58c74063e` | `ConnectEx` |
| `b5367df1-cbac-11cf-95ca-00805f48a192` | `AcceptEx` |
| `b5367df2-cbac-11cf-95ca-00805f48a192` | `GetAcceptExSockaddrs` |
| `7fda2e11-8630-436f-a031-f536a6eec157` | `DisconnectEx` |
| `f689d7c8-6f1f-436b-8a53-e54fe351c322`, `a441e712-754f-43ca-84a7-0dee44cf606d` | `WSARecvMsg`, `WSASendMsg` |

Any other is 10022. `mswsock.dll` has `AcceptEx` and `GetAcceptExSockaddrs` by name too; `ConnectEx` comes only from here.

- `ConnectEx` wants a socket that has a place (`bind`), else 10022, and may bring first bytes to send. `AcceptEx` takes a socket the program made: the connection takes that socket's place with `dup3`, so its number stays, and `Known` is carried over. What the program had set on that socket is set on the new one again: how it waits, the time limits, `SO_KEEPALIVE`, `TCP_NODELAY` and the sizes of its buffers. With room for first bytes it ends only when some came: **once somebody was let in, the piece moves to the new socket's list** as a `Get`, and the listener takes the next. Otherwise one visitor who says nothing would shut out all others. Two addresses of at least 16 bytes more than an address follow in the buffer.
- `DisconnectEx` stands in the list for sending and ends the connection in both directions (`shutdown`). With flag 2 the socket can then be used for `AcceptEx` or `ConnectEx` once more: a new one of the same kind takes its number, by `dup3`. Any other flag is 10022.
- Options `0x7010` and `0x700B` (the socket has become an ordinary one) say yes and mark it `joined`. Before that `getpeername` works too, which Windows refuses; nobody relies on a no.
- `0x4800_0022` and `0x4800_001D` (the socket below) give the socket itself. `0x9800_000C` and `0x9800_000F` say yes: AXIOM never reports a lost datagram as an error. Go opens no UDP socket without the second.

### `\Device\Afd`

`NtCreateFile` on a name that begins with `\Device\Afd` gives an `Obj::Afd`; on any other name it answers `0xC000_0034`, as long as nobody built more. On it `NtDeviceIoControlFile` takes `0x0001_2024` only, others are `0xC000_0010`. In and out are the same memory: a time limit (8 bytes, in 100 ns, less than 0 from now), a count, which must be 1, a flag (4 bytes each), then a socket (8), what is asked (4), how that went (4).

| Bit | Linux |
|---|---|
| `0x1` something to read, `0x80` somebody to accept | 1 |
| `0x4` can send | 4 |
| `0x8` the other side is done | `0x2000` |
| `0x10` cut off | 8, 16 |
| `0x20` closed here | `closesocket`; how it ended is 0 |
| `0x100` couldn't connect | 8, before it was joined |

It ends once, with the bits that are true and were asked. **These questions (`Look`) stand in a third list of the socket, without an order:** they don't wait for other work, nor does that for them. Closing the `afd` handle cancels those asked by it. The call answers `0x103` when it has to wait. The address in the port's entry is the call's `ApcContext`. `NtCancelIoFileEx` cancels by the address of its status block, and answers `0xC000_0225` when there is nothing of that address: Rust's library takes no other no.

### Certificates

- `CertOpenSystemStoreW`, `CertOpenSystemStoreA` and `CertOpenStore` (providers 9, 10, 13 and 2): `ROOT` holds what is in `/axiom/roots.pem`; `CA`, `MY` and others are empty; provider 2 makes an empty one in memory. `CertEnumCertificatesInStore`, `CertCreateCertificateContext`, `CertAddCertificateContextToStore`, `CertAddEncodedCertificateToStore`, `CertDuplicate...`, `CertFree...`, `CertCloseStore`. What a program adds to `ROOT` is its own and gone afterwards, and counts for no check. A certificate keeps its store alive: Go goes on using a store after `CertCloseStore`. `CertSetCertificateContextProperty` answers 1 and keeps nothing: the library in xh calls it when a server sends news about its certificate.
- `CertGetCertificateChain` asks `chain` with the certificates it was given, at the time it was given. **It answers 1 with a context also when the check fails;** then that holds the first certificate alone. `dwErrorStatus`: `0x20` nobody trusted vouches, `0x1` not valid now, `0x8` damaged or for something else (`Why::Broken` is both). The context keeps the certificates and the time for the next call. `RequestedUsage`: the check is the one for websites, so a list of purposes without `1.3.6.1.5.5.7.3.1` gets `0x10`, never a yes; and so does one that wants it *and* another. **If the program asks whether a certificate was taken back** (`0x1000_0000` and its like), `0x40` is added, "not known": AXIOM doesn't look, and says so. An engine of its own with a store that the program says to trust alone (`hExclusiveRoot`) is refused with 87.
- `CertVerifyCertificateChainPolicy` for websites (4) checks the name that it is given, by `chain` **and by this computer's clock,** whatever time the program gave before: with an old one an expired certificate would pass. Without a name the answer is `0x800B_010F`, as `web` has none without one. `0x40` is no reason for a no here. It answers in `dwError`: `0x800B_0109` stranger, `0x800B_010F` name, `0x800B_0101` time, `0x8009_6004` damaged. **Its flags to ignore something are left unread,** and `AXIOM_TRACE=1` says so. Other policies: 0 answer, error 2.

```rust
/// Whether somebody in `trust` vouches for the first of `certs` (DER) at that time, and, if given, that it is for this name. Gives the chain, the root last.
pub fn chain(certs: &[&[u8]], name: Option<&str>, trust: &Trust, now: u64) -> Result<Vec<Vec<u8>>, Why>
```

It uses the same library and the same settings as `web`, and `tests/crypto.rs` asks both the same. `Trust` holds only names and keys of the roots today. It keeps their DER as well from now on, for the last link of the chain, which programs read, and for the store `ROOT`.

### `winhttp` and `wininet`

| | |
|---|---|
| `WinHttpOpen`, `Connect`, `OpenRequest`, `SendRequest`, `WriteData`, `ReceiveResponse`, `QueryHeaders`, `QueryDataAvailable`, `ReadData`, `CloseHandle`, `CrackUrl`, `SetOption`, `QueryOption`, `SetTimeouts`, `AddRequestHeaders`, `SetStatusCallback` | `http.rs`, blocking; and with `WINHTTP_FLAG_ASYNC` on a thread of AXIOM's own for each request, at most 32, told by the callback; the next waits its turn |
| `InternetOpenW`, `InternetOpenUrlW`, `InternetConnectW`, `HttpOpenRequestW`, `HttpSendRequestW`, `HttpQueryInfoW`, `InternetReadFile`, `InternetCloseHandle`, and the same with `A` | The same underneath |

- **`fetch/http.rs` gets more, and `fetch` stays as it is:** `Address` says whether it is secure, and `follow`, `ask` (which leaves out port 80 or 443) and whoever connects go by that; `address` takes a flag whether `http` is allowed, which `fetch` never sets; `ask` takes the method, more lines and a body's length; `Head` keeps the lines it read, for `QueryHeaders`; and after a `HEAD`, and after 204 and 304, no body is waited for. For each there is a lie in `tests/fetch.rs`.
- Secure by `web`, trust from `/axiom/roots.pem`. Setting `SECURITY_FLAG_IGNORE_...` answers 1 and changes nothing; the request then fails with 12175 (`winhttp`), or 12045 stranger, 12038 name, 12037 time (`wininet`).
- Follows at most 10 redirections, never from `https` to `http`. 301, 302 and 303 make a `GET` without a body of a `POST`; 307 and 308 keep it. To another name or port go neither `Authorization` nor `Cookie` nor `Proxy-Authorization` of the program's own headers. Programs' own headers can't hold a line end: 87. Headers from a server at most 64 KB. What `fetch` refuses as ambiguous is 12152.
- Cookies live as long as the session and go only where they came from. Nothing is kept on the disk.
- Anything else of the two libraries isn't there, and a program that calls it is told so by name, as today.

## Stages

1. **Work that goes on,** with events and ports, for `WSASend`, `WSARecv`, `WSASendTo`, `WSARecvFrom`; results and cancelling.
2. **The extension functions and `\Device\Afd`.** rclone and xh fetch a page by `http`.
3. **Certificates.** The same by `https`.
4. **`winhttp` and `wininet`.**

## Done when

- `rclone.exe` and `xh.exe`, as their makers publish them, fetch a page by `https` from a real website and from a test server, and refuse that server when its certificate is for another name, over, or from nobody known.
- `later.exe` serves 400 connections at once from one port and one thread. (The kernel has 1,024 sockets for all, and both ends are inside AXIOM.)

## Tests

- `later.exe`, on every run, prints one line for each: at once and not at once; three receives in order; a send of 8 MB to somebody who reads slowly; cancelled before, while and after; the socket closed with work left, and its number given to another at once; failure at once, with no entry; a port with and without the quiet flag; an address that was posted and is no address; a port closed while somebody waits, by one of two handles and then by both; cut off by the other side with two receives waiting; a receive without event and port, waited for; two threads that begin and close at random for a second; 400 connections.
- The same for `ConnectEx`, `AcceptEx` with and without first bytes, beside a visitor who says nothing, and each `afd` bit.
- `tests/network.rs`: `web-pages.exe` against the servers that `knows web` uses already, with right, wrong, old and unknown certificates, and another list in the place of `/axiom/roots.pem`. Every way of asking to ignore it is tried. Also: redirections, one from `https` to `http` among them; cookies; `POST`, with each of 301 to 308, and with `Authorization` to another name; the callbacks in their order; 33 requests at once.
- `chain` and `web` give the same answer for every certificate there is in the tests. Through the Windows functions: no name; an expired one with a time at which it was good; two purposes; asked whether it was taken back.
- `windows_sockets_work_as_microsoft_describes_them` and curl go on as they are.
- rclone and xh by `.expect` files of `tests/outside`, when they are there; by hand with the real Internet. Their versions go into `docs/STATUS.md`.
- No `attack` step: the kernel doesn't change.

## Open questions

- Functions that are called when work is done (`lpCompletionRoutine`, `QueueUserAPC`)? Default: refused, as today. Neither program uses them. They need waits that can be interrupted (`SleepEx`), for the whole of `winrun`.
- Schannel? Default: later and on its own. rustls can be driven from memory, but a program sees sizes and steps that only a Windows could confirm.
- Which certificate functions do the two really call? By the source of their libraries (read on 2027-01-01, not the very versions in them): Go and `rustls-platform-verifier` both ask for a store, a chain and the policy for websites. Default: build those first, and let `target/axiom-missing.txt` say what else.

## Documents to write from

- Microsoft's pages on `WSARecv`, `WSASend`, `OVERLAPPED`, `GetQueuedCompletionStatusEx`, `AcceptEx`, `ConnectEx`, `SIO_GET_EXTENSION_FUNCTION_POINTER`, `CertGetCertificateChain`, `CertVerifyCertificateChainPolicy`, `WinHttpSendRequest`; "[MS-ERREF]" for the numbers.
- `\Device\Afd` isn't documented by Microsoft. What it takes is described in the README of wepoll and in the source of Rust's `mio`, whose licences (BSD, MIT) allow reading. Write from what they say, not from their lines.
- `epoll(7)`, `recvmsg(2)`. [06](06-networking.md), and [49](49-cryptography.md) for `web` and the list of roots.
