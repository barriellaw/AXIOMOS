# 06. Networking

**Status:** Built 2026-12-26: packets and TCP (`e18f5a4`), the card, the address and Linux sockets (`dbd04b7`), lies
from the network (`f09aa70`, `e956777`), Windows sockets (`81c0d66`), certificates (`92bcd4a`), what two
reviews found (`95a3310`, `0af7d49` and the commit after them). "Why" describes the code before that. What
was tried and the limits are in `docs/STATUS.md`.
**Needs first:** 01 (devices), 02 (epoll), 03 (the socket layer).

## Why

Second on the owner's list. Today:

- `axiom_host::computer` passes `-net none`.
- `sys::call` answers error 97 for `socket`.
- `winrun/extra.rs` (line 150 on) says "Networking isn't there yet": `WSAStartup` succeeds,
  `socket` returns failure, `getaddrinfo` answers 11001.

Nothing can be downloaded, no program can talk to a server, and a program cannot be brought
in from outside once AXIOM is running.

## In scope

- A driver for the virtio network card.
- AXIOM's own Ethernet, ARP, IPv4, ICMP, UDP and TCP.
- Internet sockets for Linux programs, through the layer spec 03 built.
- Names: the files a Linux resolver reads.
- Windows sockets in `winrun`.
- Loopback (`127.0.0.1`).

## Out of scope

- IPv6. `socket` with family 10 answers 97 and programs fall back to IPv4. Spec 44.
- Wi-Fi, other network cards. Spec 44.
- Acting as a router; raw Ethernet access for programs. A firewall: spec 44.
- Linux's interface-configuration interface (family 16, and the `0x89xx` control calls).
  `ip` and `ifconfig` will not work. The address is shown by AXIOM's Monitor instead.
- TLS. Programs bring their own (OpenSSL comes along as a shared library).

## Design

**The stack is in the kernel and is AXIOM's own** (`docs/ROADMAP.md`, decision 1). It is
driven from `dev::poll()`, which spec 01 leaves for this one to add: take frames the card has received, hand them up, run the
retransmit timers. No interrupts, no kernel threads.

**The packet code and TCP must compile outside the kernel.** Keep everything that reads or builds a
packet in one file with no kernel imports (`net/wire.rs`), and connections in another (`net/tcp.rs`), the way `dosrun/cpu.rs` is kept
free of its surroundings so that `tests/processor.rs` can include it. A host test then throws
damaged packets at it by the million, and joins two TCP ends through a line that loses, doubles and
delays. QEMU's network and loopback do none of that, so nothing else would test it.

**Start with the address QEMU always gives.** QEMU's built-in network hands out
`10.0.2.15`, gateway `10.0.2.2`, name server `10.0.2.3`. Use those when nobody answers DHCP.

**Ask for the address at start, before `save::init()`**, and wait a second at most in all. Later, the
log line could land inside a program's output, and a rewritten `/etc/resolv.conf` would be saved as if
its owner had changed it.

Turned down: an existing stack as a crate. The kernel has no dependencies, and the whole
point of the project is that the system is its own.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/net/mod.rs` | **new**. State, `init()`, `poll()`, the interface address |
| `system/kernel/src/net/card.rs` | **new**. virtio network driver |
| `system/kernel/src/net/wire.rs` | **new**. Packet layouts, checksums, parsing and building. No kernel imports |
| `system/kernel/src/net/tcp.rs` | **new**. Connections |
| `system/kernel/src/net/inet.rs` | **new**. What family 2 does in each socket call. Arriving bytes go into the queue `Sock` already has, so receiving hardly changes |
| `system/kernel/src/sock.rs` | An optional internet end in `Sock`; family 2 in every call |
| `system/kernel/src/sys.rs` | Call 307 (`sendmmsg`). The usual Linux name lookup sends its two questions with it |
| `system/kernel/src/dev.rs` | `net::init()`; `poll()` with `net::poll()` in it |
| `system/kernel/src/main.rs` | `dev::poll()` in the main loop, before `task::run_all()` |
| `system/kernel/src/fs.rs` | `fs::init` writes `/etc/hosts`, `/etc/nsswitch.conf`, `/etc/services`, `/etc/protocols` |
| `system/kernel/src/desktop.rs` | Monitor shows the address and bytes in and out |
| `src/lib.rs` | `-netdev user,id=n0` and `-device virtio-net-pci,netdev=n0`. With `restrict=on` for everything except `cargo run` and the one test that needs this computer, so that programs under test can't reach the internet. `-net none` when this QEMU has no network of its own: it would refuse to start |
| `src/main.rs` | `--no-net` |
| `system/userland/src/bin/winrun/net.rs` | **new**. Windows sockets. Remove the stand-ins from `extra.rs`; register the module's `table()` where the others are registered in `main.rs` |
| `tests/packets.rs` | **new**. Includes `net/wire.rs` and `net/tcp.rs` by `#[path]` |

## Contracts

### The card

virtio kind 1. Ask for feature bit 5 (the card has an address) and bit 32. Queue 0 receives,
queue 1 sends. Every frame is preceded by a 12-byte header of zeros (the last two bytes are
a buffer count the card fills in on receive; ignore it). The card's address is bytes 0 to 5
of its own configuration block. Keep the receive queue stocked with whole pages; a frame is
at most 1514 bytes.

### The wire

```rust
pub fn sum(parts: &[&[u8]]) -> u16;                    // Internet checksum
pub enum Seen<'a> { Arp(Arp), Icmp(Ip, &'a [u8]), Udp(Ip, u16, u16, &'a [u8]), Tcp(Ip, Seg<'a>), Other }
pub fn read(frame: &[u8]) -> Seen<'_>;                 // never panics, whatever the bytes
pub fn arp(..) -> Vec<u8>; pub fn udp(..) -> Vec<u8>; pub fn tcp(..) -> Vec<u8>; pub fn icmp(..) -> Vec<u8>;
```

`read` drops (returns `Other`): frames shorter than their headers say, IPv4 with a bad header
checksum, a header length under 20, a total length beyond the frame, fragments (more-fragments
bit set or offset not 0), and UDP or TCP with a bad checksum. It cuts off what Ethernet adds to
short frames, and takes UDP without a checksum. Drop what comes from the card and says it is from `127.x`
or from AXIOM itself.

### TCP

- States: closed, listening, sent-open, got-open, open, the four closing states, waiting-out.
  Follow RFC 9293 section 3.3.2.
- Options: send and read the largest-segment option (1460). Ignore every other option.
  No window scaling at first: the window is at most 65535.
- Buffers: 212992 bytes each way per connection.
- Resend: one timer per connection, starting at 1 second, doubling to at most 60, measured
  per RFC 6298. After 5 resends without an answer, fail the connection with error 110. A full receiver
  that answers is only slow: ask it again and again, without counting.
- Announce room again when the program reads, or a large download stops. Room that was announced is
  always accepted, even if there is less of it by then.
- First sequence number: from `fs::random`.
- A segment for no known connection gets a reset, unless it is itself a reset.
- Ports for outgoing connections: 49152 to 65535, chosen with `fs::random`, skipping ones in
  use.
- Nothing in `tcp.rs` waits. System calls wait in `sock.rs` with `task::block()` and check
  buffers again with `mem::still`.

### Sockets

Family 2. Address, 16 bytes: `{ family u16 = 2, port u16 big-endian, address [u8; 4], zero
[u8; 8] }`. Kinds 1 (TCP) and 2 (UDP). Kind 2 with protocol 1 is an ICMP echo socket (stage
6), which is what newer `ping` programs use.

Beyond spec 03's contracts:

| Call | Internet behaviour |
|---|---|
| `bind` | Port 0 picks a free one. Address must be `0.0.0.0`, `127.0.0.1` or the interface's, else 99. Port in use answers 98, unless both sockets have option 2 (reuse) and none of them listens |
| `connect` | TCP: waits for the handshake; 111 on a reset, 110 on no answer, 115 when non-blocking, 101 when there is no route. UDP: remembers the far end |
| `listen`, `accept` | As local sockets |
| `getsockopt` level 1, option 4 | The pending error, then clears it. Non-blocking `connect` depends on this |
| `setsockopt` level 6, option 1 | Send small pieces at once. Accept; AXIOM always does |
| `setsockopt` level 1, options 20 and 21 | Receive and send time limits, `{ s u64, us u64 }` |
| Other options at levels 0, 1, 6 | A list of known ones is kept and given back; 92 for the rest, on set as well as get |
| `send` without a far end | 89 for UDP, 32 for TCP |
| UDP to a port where nobody is | The next call answers 111 |
| A broadcast without option 6 | 13 |

`127.0.0.0/8` and the interface's own address never reach the card: `net` hands such packets
straight back to itself.

### Names

`fs::init` writes:

- `/etc/hosts`: `127.0.0.1 localhost axiom`
- `/etc/nsswitch.conf`: `hosts: files dns`
- `/etc/services` and `/etc/protocols`: a dozen common lines each (http 80, https 443, ssh
  22, domain 53, ntp 123; tcp 6, udp 17, icmp 1)

`net::init` writes `/etc/resolv.conf` with the server DHCP named.

Linux programs do their own name lookups with UDP to that server. The kernel does none. No program
checked loads `libnss_files` or `libnss_dns`, so they aren't copied.

### Windows sockets

`winrun` is a Linux program, so each function calls the Linux one: `socket`, `connect`,
`bind`, `listen`, `accept`, `send`, `recv`, `sendto`, `recvfrom`, `closesocket`, `shutdown`,
`select`, `ioctlsocket` (non-blocking, bytes waiting), `getsockopt`, `setsockopt`,
`getsockname`, `getpeername`, `gethostname`, `getaddrinfo`, `freeaddrinfo`, `GetAddrInfoW`,
`gethostbyname`, `htons` and family, `inet_addr`, `inet_ntoa`, `inet_pton`, `inet_ntop`,
`WSAStartup`, `WSACleanup`, `WSAGetLastError`, `WSASetLastError`, `WSASocketW`, `WSAIoctl`
(answer failure), `WSAPoll`.

- A Windows socket handle is the Linux file number.
- `WSAGetLastError` maps Linux errors: 11 to 10035, 115 to 10036, 98 to 10048, 99 to 10049,
  101 to 10051, 104 to 10054, 107 to 10057, 110 to 10060, 111 to 10061, 113 to 10065, 9 to
  10038, 22 to 10022, 24 to 10024; anything else to 10022.
- Many programs import these functions by number, so there is a table of numbers for each library.
- `WSASend`, `WSARecv` and socket events (`WSACreateEvent`, `WSAEventSelect` and the rest) too: curl uses them.
- Windows' address-information structure has the name pointer before the address pointer;
  Linux has them the other way round. Build it, do not cast it.
- Write from Microsoft's Winsock reference. Do not copy Wine.

## Stages

1. **Card, ARP, ICMP.** At start ask where `10.0.2.2` is and log
   `[axiom] network: 10.0.2.15, gateway answers`. Host test for `wire.rs`.
2. **UDP sockets.** A name lookup works from BusyBox `nslookup`.
3. **TCP out.** BusyBox `wget` fetches a page from a listener on this computer.
4. **TCP in, loopback.** A program inside AXIOM listens and another connects to
   `127.0.0.1`.
5. **DHCP**, replacing the fixed address.
6. **Windows sockets; ICMP echo sockets.** `/usr/bin/ping` tries the echo kind first. BusyBox's `ping` only
   knows raw sockets, which answer 1.

## Done when

- The stage 1 log line appears in the output of the test that opens the network. With `restrict=on` QEMU
  names no gateway, so every other one says `no gateway`.
- `wget -qO- http://10.0.2.2:<port>/` inside AXIOM prints what the test's listener served.
- A file of 20 MB fetched that way has the right `sha256sum`.
- `tests/packets.rs` feeds `wire::read` ten million random and near-valid frames with no
  panic, and round-trips every builder through `read`.
- A Windows program that was not written for the purpose talks to a server. Candidates: a
  Windows build of `curl`, or ripgrep's sibling tools that fetch. Record which in
  `docs/STATUS.md`.
- The `attack` steps are refused.

## Tests

- New test `the_network_reaches_this_computer` in `tests/network.rs`: bind a
  `std::net::TcpListener` on `127.0.0.1:0`, serve one fixed HTTP answer per connection in a
  thread, pass the port in the script. QEMU's built-in network maps `10.0.2.2` to this
  computer. Also a UDP echo on a second port, tested with a program of
  AXIOM's own (BusyBox `nc` often has no `-u`).
- `nets`, a program that uses loopback in every way, has to print the same inside AXIOM and on this
  computer's Linux.
- Names that need the real internet are not tested automatically. Try `wget
  http://example.com/` by hand and record it in `docs/STATUS.md`.
- `attack`: every step listed in spec 03 again with family 2; `bind` to port 0 sixty
  thousand times (the answer must become 98 or 24, not a panic); `connect` to
  `255.255.255.255`.
- `tests/packets.rs` as above.

## Open questions

- **Window scaling and selective acknowledgement.** Left out: 20 MB from this computer took under
  two seconds.
- **Does `-netdev user` need a package this computer lacks?** Some QEMU builds leave the
  built-in network out. `axiom_host::has_network` asks `qemu-system-x86_64
  -netdev help` for `user`. Without it AXIOM starts with no network, and the tests that need one print `SKIPPED`.
- **Many connections.** A limit of 1024 sockets system-wide, error 23 beyond.

## Documents to write from

- RFC 826 (ARP), 791 (IPv4), 792 (ICMP), 768 (UDP), 9293 (TCP), 6298 (resend timing), 1122
  (host requirements), 2131 and 2132 (DHCP).
- virtio 1.2, section 5.1 (network device).
- Linux manual pages `ip(7)`, `tcp(7)`, `udp(7)`. Microsoft's Winsock reference.
