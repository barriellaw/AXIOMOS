# 49. Cryptography, keys and certificates

**Status:** Stage 1 built 2026-12-28 (`d0023a3`, `06630e9`, `9c5daff`, `dbc2c0d`): sums, the generator, its sources, and who waits. Stage 2 built the same day
(`651fad5`, `0eb3ed9`): sealing, signatures, passwords. Nothing calls them yet. Stage 4 built the same day (`e5ec91b`, `ec945f1`, `ad7eb98`, `8d654fd`): the list of whom to trust, secure
connections, `fetch`. Stages 3, 5 and 6 aren't built.
**Needs first:** nothing; 63 to run `/axiom/keys`.
**Needed by:** 40, 44, 47, 50, 52, 53, 54, 56, 67, 69, 76, 81, 82.

## Why

`fs::random` mixes its own numbers in a way nobody has reviewed, never looks whether `RDRAND`
succeeded, and `/dev/urandom` hands them to programs that make keys. Eight later specs need sums, signatures, encryption or passwords.
Home-made cryptography fails without showing it. The owner decided on 2026-12-26 that reviewed
libraries may be used for this, and only this.

## In scope

- Which libraries, at which versions, for what.
- Random numbers.
- Signatures for AXIOM's own files.
- Certificates for secure web connections of AXIOM's own programs, and the list Linux programs
  read.
- A place where programs and AXIOM keep secrets.

## Out of scope

- Cryptography inside programs: Brave, OpenSSH and others bring their own.
- Encrypting the disk (52), signing in (50). Passkeys and security keys:
  67. Smart cards: 77. Certificates for companies: 61. Who holds the root key, and what to do when it is
  lost or stolen: 82.
- Quantum-safe signatures; see open questions.

## Design

**A short list, and one crate that holds it.** `system/crypto/` is the only place that names these
libraries. Everything else calls its few functions, whose names say what they are for: `seal`,
`open`, `sign`, `verify`, `sum`, `password`. No caller picks an algorithm.

| Use | Library | Outside review found |
|---|---|---|
| Random numbers | `chacha20` 0.10.2, and `sha2` for what was gathered | `chacha20` as part of the next line |
| Encrypting | `chacha20poly1305` 0.11.0, `aes-gcm` | NCC Group, February 2020: nothing serious |
| Encrypting disk blocks | `aes`, `xts-mode` | **None found for `xts-mode`** |
| Sums | `sha2` 0.11.3, `hmac`, `hkdf` | **None found** |
| Agreeing on keys | `x25519-dalek` | Its base, `curve25519-dalek`: Quarkslab 2019, small things |
| Signatures | `ed25519-dalek` 3.0.0 on `curve25519-dalek` 5.1.1 | Only looked at briefly in 2019. Later warnings: RUSTSEC-2022-0093 (fixed in 2.0) and, for its base, RUSTSEC-2024-0344 (fixed in 4.1.3) and RUSTSEC-2026-0620 (wrong results with AVX-512, fixed in 5.1.0) |
| Passwords | `argon2` 0.6.0 | **None found** |
| Only so that the two above wipe what they leave behind; nothing here calls them | `poly1305` 0.9.1, `blake2` 0.11.0 | `poly1305` with `chacha20poly1305`; `blake2`: **none found** |
| Wiping keys; comparing without giving away where two differ | `zeroize` 1.9.2; `subtle` 2.6.1 | `subtle`: with `curve25519-dalek`, 2019 |
| Secure web connections | `rustls` 0.23.49 with `ring` 0.17.14, `rustls-webpki` 0.103.17 | Cure53, June 2020, all three (`rustls` 0.16, and `webpki`, which `rustls-webpki` comes from): two small things. Userland only |

"None found" means that we looked on 2026-12-26 and found none. **The reviews are of 2019 and 2020 and of
older main versions:** nobody has reviewed the versions named here. On 2026-12-28 no flaw was known in
any of them (osv.dev). Before gate 2, either someone reviews those that have no review or an old one, or a
reviewed one takes their place (62 pays for it).

**A library comes in with its first caller.** The table says what is chosen; one without a version isn't in
`vendor/` yet. The spec that first uses it adds it, with its version and its known answers, in a commit of its own.
What nobody calls only adds what can go wrong.

**What later specs need besides.** Not chosen yet means: whoever builds that spec picks a library
first, looks for its reviews, and adds it to the table above in a commit of its own. Never write
one, and never take one that isn't in the table.

| Spec | Needs | State |
|---|---|---|
| 44, Wi-Fi | WPA2: HMAC-SHA1, PBKDF2, AES key wrap. WPA3: the curve P-256 | Not chosen yet |
| 45, Bluetooth | P-256, AES-CMAC | Not chosen yet |
| 47, Debian | Nothing here: the first image is checked by a SHA-256 sum in our recipe, then `apt` checks its own | Covered |
| 52, chip | HMAC and SHA-256; P-256 for a protected talk with the chip | The last not chosen yet |
| 54, SFTP | X25519, Ed25519, AES-GCM, SHA-2 are here; RSA for older servers | RSA not chosen: such servers are refused at first |
| 76, stage 4 (sign-in to a company's Wi-Fi by name and password) | MD4, DES and SHA-1: old and weak, wanted by MS-CHAPv2. Only inside the TLS tunnel, and by nothing else | Not chosen yet |
| 54, S3 | HMAC-SHA256, `rustls` | Covered |
| 60, Windows shares | AES-CMAC, AES-GCM, SHA-512; signing in also needs MD4 and MD5 | Not chosen yet. The last two are broken and used for nothing else |
| 61, WireGuard | X25519, ChaCha20-Poly1305 are here; BLAKE2s | `BLAKE2s` not chosen yet |
| 52, the loader | X.509 with RSA-2048, the only kind PC firmware is sure to take. Made on Linux with `sbsign` by whoever puts out a release; the firmware checks it | Nothing here: AXIOM neither makes nor checks it |
| 77, cards | Checking signatures by RSA and P-256; wrapping a key for the card: RSA-OAEP, or agreeing by P-256 (ECDH). The card signs and unwraps | RSA not chosen yet; userland only |
| 67, passkeys | Signing with P-256 (ES256), SHA-256 | P-256 not chosen yet. One choice should serve 44, 45, 52 and this |

**Pinned means pinned.** `=x.y.z`, `Cargo.lock` committed, sources kept in
`system/crypto/vendor/`, no build from the network. Changing a version is its own commit, with the
changes read. `build.rs` puts links to `vendor/` and to the toolchain's own `library/vendor` in one folder and
names that to cargo: the kernel builds `core` too, and cargo looks for all parts in one place. All together,
stages 1, 2 and 4 keep 48 crates, 29 MB. `ring` names `windows-sys` for Windows on ARM, which nobody builds here; with its nine companions it would be
over 50 MB more. So an empty crate of ours takes its place, `system/crypto/nothing/windows-sys`, named under `[patch.crates-io]` in `system/crypto` and `system/userland`. **There is no `.cargo/config.toml` in the main folder:** every nested build
would follow it. So the workshop crate doesn't use `system/crypto`; its tests run the program `knows`.

**In the kernel, careful with registers.** `task::Task` saves a program's SSE registers when tasks
switch, not when the kernel is entered. If the kernel uses AES or SHA instructions, it uses those
registers and would damage the program's. So the kernel is built without them: `chacha20_backend="soft"` and
`sha2_backend="soft"` in its flags. Whoever first needs the speed (40 or 52) adds `crypto::with_registers`, which
saves them, works, and puts them back. **Not confirmed:** whether that can be done with these libraries. Their
`cpufeatures` answers "no" wherever there is no operating system, and the kernel's target has no SSE at all, so
naming the instructions in the flags may not even compile. It may take a build of the crate of its own.
Sealing, signatures and passwords are parts of the crate that the kernel leaves off until 52 needs them. It then needs
`poly1305_backend="soft"` and `curve25519_dalek_backend="serial"` too. **Not confirmed:** that they build for the kernel.

**On another system** (82's program for whoever holds a key runs on Linux) `curve25519-dalek` may choose AVX-512, which has never run here: AXIOM doesn't
offer it, and nor does the owner's computer. RUSTSEC-2026-0620 was about just that. Build such a program with `curve25519_dalek_backend="serial"`.

**Secure connections are a part of the crate by themselves,** the feature `web`, which only programs turn on. Not `full`: 52 will switch that on in the
kernel, and `ring` can't be there. `web` alone uses `std`, and alone lets a library ask the system for something: `ring` calls `getrandom` itself. The time, the
trusted roots and the connection come from the caller. `rustls` calls its use of `ring` outdated since 0.23.48 (2026-12-03), because `ring` has no way of agreeing on keys that holds against
quantum computers. No flaw is known in it; see open questions.

## Where it goes

| File | Change |
|---|---|
| `system/crypto/` | **new**. `no_std`; `lib.rs`, `random.rs` (the generator, without clock or devices), `known.rs` (known answers), `vendor/`. Its `cargo:rerun-if-changed` line in `build.rs` |
| `system/crypto/src/secrets.rs`, `known_secrets.rs` | **new**. Sealing, signatures and passwords, and their known answers. Behind the feature `full`, which the kernel leaves off |
| `system/kernel/Cargo.toml` | Its first dependency, by path |
| `system/kernel/src/random.rs` | **new**. Where the numbers come from, and when there are enough |
| `system/kernel/src/fs.rs`, `sys.rs`, `wait.rs`, `task.rs` | Reading the files, `getrandom`, who hears that there are enough, turns for others in between |
| `system/kernel/src/arch.rs`, `blk.rs`, `ps2.rs` | Hand over the moment of each tick, disk request and key. Later: `with_registers` |
| `system/kernel/src/main.rs` | When each source is asked; the settings for tests |
| `system/userland/src/bin/winrun/kernel.rs`, `crt.rs` | A Windows program hears it when there are no numbers |
| `build.rs`, `.github/workflows/test.yml`, `.gitattributes` | The folder of links, the licences; `cargo deny`; no line end in `vendor/` changes |
| `src/lib.rs` | The virtual computer gets `virtio-rng-pci`, and can be made with less for the tests |
| `system/userland/src/bin/knows.rs` | **new**. Runs the known answers, here and inside AXIOM. Only tests use it |
| `system/userland/src/bin/keys.rs` | **new**. `/axiom/keys`, the keeper of secrets |
| `system/certs/` | **new**. The trusted roots, one file each, which of them AXIOM's own programs leave out, where they came from, and `renew.py`, which gets them anew |
| `system/crypto/src/web.rs`, `system/crypto/nothing/` | **new**. A secure connection, behind the feature `web`; the empty crate |
| `system/userland/src/bin/fetch/` | **new**. `/axiom/fetch`: `main.rs` alone makes system calls; `http.rs` reads what a server says, and may not panic, loop for ever or take memory because of it |
| `build.rs`, `tests/network.rs`, `docs/ARCHITECTURE.md` | The roots come from `system/certs/`, not from the computer that builds |
| `tests/fetch.rs` | **new**. Addresses, answers, texts, without QEMU |
| `tests/crypto.rs` | **new**. Known answers, the generator, and whether the lock files agree, without QEMU |
| `deny.toml` | **new**. For `cargo deny`: only the crates on the list, known warnings fail |

## Contracts

### Random numbers

- ChaCha20 as generator. The first 32 bytes it makes for a request are the next key and never leave, so old numbers can't
  be worked out from new state. The time goes into each request's key. What is gathered goes through SHA-256, each piece with its source,
  and makes a new key together with the old one: as soon as it counts 256 bits, and later whenever
  60 seconds have passed and it counts 256 bits again.
- **Everything is mixed in; this is what it counts for:**

  | Source | Counts |
  |---|---|
  | The virtio random device (kind 4), the first there is | Each byte it says it wrote, 64 at most, asked for once at the start and waited for one second; a device that doesn't even reset can cost two more. All bytes alike count nothing. Not in a safe start |
  | `RDSEED`, else `RDRAND` | Half, and 128 bits at most, so never enough alone. Each says whether it succeeded: 10 tries. All zeros, all ones and the same number as before count nothing: some processors say yes to those |
  | The moment (time counter) of each tick, each finished disk request, each key and mouse movement, but never which key | 1 bit for 16 of them. **A guess;** stage 6 is asked about it. Moments less than 0.1 ms apart are one, and one exactly as far from the last as that was from its own counts nothing |
  | The clock, and a secret of 32 bytes kept with the files | Nothing: a copied disk has the same |

  So AXIOM is ready at once with the device, after about 2 seconds with the processor alone, about 4 with neither. A computer
  whose ticks were all exactly as far apart would never be; after 30 seconds the log says so once. That catches a clock that stands still or counts
  in even steps, not one whose steps merely follow a pattern.
- **Before it is ready** answers are made from another heap: the clock, the time counter at each request, the kept
  secret, and numbers from the processor that aren't used for anything else. Nothing that counts is in them. Otherwise a
  program that asks all the time could guess each new moment from the answers before and after it, and know everything
  once there is enough. What was on this heap goes into the first real key too.
- **Two ways to ask inside the kernel:** `fill` never waits, and is for the network's numbers, `machine-id` and a program's start
  value. `for_keys` answers 11 until there are enough. Keys, salts and nonces use only that one (52).
- **Who waits:** `getrandom`, and reading `/dev/random` or `/dev/urandom`, which are the same. A signal ends the waiting
  with 4, or the call goes on if the program asked for that; flag 1, or a file that is non-blocking, answers 11. Flag 2 changes nothing, flag 4 never waits, 2 with 4 and
  unknown flags answer 22. Flags are looked at first, the buffer only after the waiting, so asking for 0 bytes waits too.
  `poll` hears when either file is ready, `epoll` for `/dev/random`.
- One read of the files, in however many parts (`readv`), gives 32 MB at most, as on Linux, made in pieces of 1 MB between which other programs have their turns;
  `getrandom` gives 1 MB. After `fork` nothing is shared, because all of it is in the kernel.
- **The kept secret** is `/var/lib/axiom/random`, mode 600. It is read once the save disk is back, if it is a file of exactly
  32 bytes, mixed in (into the key itself if there is one already: it is there for a device that gives the same at every start), and replaced by new numbers, which reach the disk with the next save. If there weren't enough numbers
  then, it is replaced again when there are. It isn't written without a save disk, when saving has stopped, or when 2 KB
  (it may bring two folders along) are more than an eighth of the free space. Until 50 every program can read it, which is another reason why it counts for nothing.
- A virtual computer started twice from one picture must not repeat: that is what the clock and the device are for. One
  that is **continued** twice from one saved state is unlikely to, because the time is in every request. Being certain
  takes another device (`vmgenid`), which no spec has yet.
- The log names the sources and what they count, never a number.

### Signatures

- A signed file is `<file>` and `<file>.axsig`: one record, or up to 32 one after the other (82 wants several signatures),
  each of 79 bytes: `{ "AXSIG1", key number (8 bytes), purpose u8,
  signature (64 bytes) }`. A key's number is the first 8 bytes of the SHA-256 of its public half. Signed are 39 bytes: `AXSIG1`, the purpose, and
  the file's SHA-256 (what isn't a file is put through SHA-256 all the same: 52's top, size and version).
  Purposes: 1 system, 2 app list, 3 app, 4 rules for a company, 5 backup, 6 list of keys (82), 7 `latest` (53), 8 proof
  that a key works (82). A signature for one purpose is wrong for every other. Whoever checks says which purpose it must
  be; the record's own is never believed. A `.axsig` that is empty, too long, or no whole number of records is refused as a whole.
  52, 53 and 82 still say 1 or nothing for the last two: whoever builds them follows this list.
- **Keys:** a root key that is kept off any computer on two paper copies or tokens (three keys, two of
  which must sign, once 82 is built and there are holders), and working
  keys it signs, each for one purpose and one year. AXIOM carries only the root's public half, and
  a list of keys that no longer count.
- **No secret key is ever in this repository, in GitHub's settings or in a test.** Tests make
  their own. The published examples of RFC 8032 are the exception: they contain secret keys that the whole world knows.
- 52 wants `cargo run -- --sign KEY`, but the workshop doesn't use `system/crypto`: it runs a program that does, as the tests run `knows`.
- `verify` is the strict kind, which refuses weak keys. It answers for one record and one key; who trusts which key, and how
  many must have signed, is 82's.

### Sealing and passwords

- `seal` and `open`: XChaCha20-Poly1305 (52 asks for it): nonce (24 bytes), the text, tag (16 bytes). `seal` makes the
  nonce itself: it is handed a function that fills bytes with random numbers, and if that fails, or leaves only zeros, nothing is sealed. So no caller uses one twice by mistake. Both take a second
  text, `about`, that isn't kept but must be the same when opening: what the sealed thing is for.
- `password`: Argon2id with one lane, 32 bytes. The caller says how much memory (64 KB to 4 GB) and how many rounds (1 to 64),
  because 50 and 52 want different ones, and keeps both beside the salt. Memory times rounds is 4 GB at most, because 52 reads these
  figures from a disk that may be damaged or hostile, and asks where nothing else can run meanwhile. Anything else is refused. **Whether there
  is so much memory is for the caller to look at first:** a program reads `/proc/meminfo`, because AXIOM, like Linux, hands memory out when it is used and closes
  a program that uses more than there is; the kernel asks `mem::tight`, because it stops when memory runs out. The
  memory it worked in is wiped: its last piece gives the key away. What is stored to check a password against (50) is never also a key (52): two salts.
- `same` compares two sums or keys and takes equally long whether they are alike or not.

### Licences

The libraries' licences (MIT, Apache 2.0, BSD, Unicode) ask for their text beside the program:
`/axiom/licences/crypto.txt`, made by `build.rs` from `vendor/`.

### Certificates

- **The list** is what Mozilla trusts for websites, from its published report, in `system/certs/`. Its `README.md` says the date and sum. It is data of the
  Common CA Database (ccadb.org) under CDLA-Permissive 2.0; who made it and that text go to `/axiom/licences/`. Nothing is taken from the computer that builds, and an empty list stops the build.
- **For Linux programs:** all of it, as `/etc/ssl/certs/ca-certificates.crt`, and beside it one file for each root, named `<hash of its name>.0`, because
  OpenSSL looks in the folder that way. `/usr/lib/ssl/certs` leads there. Any program can change these, and the change is kept.
- **For AXIOM's own programs:** `/axiom/roots.pem`, never `/etc/ssl`. What is in `/axiom` is new at every start. Four roots are left out, because Mozilla limits them in a way
  that a plain list can't say: nothing issued after a date in 2026 (Firmaprofesional, emSign Root CA - G1, Izenpe.com), only names ending in `.tr` (TUBITAK). Any root with such a limit is left out,
  also when its date hasn't come: the list may be old by then. Linux programs trust the four without the limit, as on Debian.
- **The check:** `rustls-webpki`, TLS 1.2 and 1.3 only, a name and a root of the list. No option, environment variable or button to go on without it, or with other roots.
  69 and 81 want a connection to one known key, and TLS 1.3 only; 76 a certain maker and a name. Each of them adds a function of its own in `system/crypto` and keeps the check of the
  handshake's signature: without it, whoever copied the public certificate would be believed. What makes certificates (81) isn't chosen yet.
- **Not noticed:** a certificate that was taken back. 76 has a rule of its own.
- Message: `AXIOM can't be sure that this is really <name>. The connection was not made.` After it one of these:
  `Nobody AXIOM trusts vouches for it.` / `What it showed belongs to another name.` / `What it showed isn't valid on <date>, today by this computer's clock. If that date is wrong, this may be
  too.` / `What it showed is damaged or meant for something else.`

### `/axiom/fetch`

`fetch ADDRESS [FILE]` gets one file; `-` as the file prints it. Without a name it takes the one in the address. 47, 53 and 56 build on it.

- Only `https`, HTTP/1.1. Several addresses for a name share the 15 seconds. An answer that can be read in two ways (two sizes, a size and pieces) is refused. At most 5 redirects, each to `https`. 15 seconds to connect; 60 seconds without a byte end it.
- What arrives goes to `<FILE>.part`, which gets its name when everything is there and otherwise goes away. Nothing that exists is overwritten, neither file nor `.part`,
  and only the very file that this run wrote gets the name or goes away. An
  answer without a size counts as whole only if the server ended the connection properly. One without an end stops when there is no more room.
- It ends with 0, with 1 when it didn't work, with 2 when it was typed wrong. No message holds anything a server sent, except the name it
  sends us on to, which can only have letters, digits, `-`, `_` and `.`.
- Texts: `There is no address for <name>, or no network.` / `<name> doesn't answer.` / `<name> doesn't speak a secure connection that AXIOM accepts.` /
  `<name> answered <status> instead of the file. Nothing was kept.` / `The connection to <name> ended before everything was there. Nothing was kept.` / `<file> is already there. Nothing was fetched.` /
  `<file>.part is already there, from an earlier try or from a fetch that is still running. If none is, delete it first.` /
  `<file>.part was moved, deleted or replaced before everything was there. Nothing was kept.` /
  `What <name> answered makes no sense. Nothing was kept.` / `There is no more room. Nothing was kept.` / `fetch only takes addresses that begin with https://. At others nobody can say who answers.` /
  `That address can't be right. It has to look like https://example.com/file.` / `That address doesn't end in a name for the file. Type one after it, or - to only look at it.` /
  `<file> is already there. Nothing was kept.` (it came meanwhile) / `<file> can't be written: <why>.` / `AXIOM's list of whom to trust is missing or damaged. Nothing was fetched.` / `Saved as <file> (<n> bytes).`
- With `-`, once something was shown, `What was shown isn't all of it.` stands in the place of `Nothing was kept.`

### `/axiom/keys`

A local socket, `$XDG_RUNTIME_DIR/keys`. `put name bytes`, `get name`, `list`, `drop name`. Kept
encrypted with a key that comes from signing in (50). Each program sees only what it put (51 says
which program is asking; until then: which file it was started from). `/axiom/care` (78) may `list` all names, after the
person's password, and get none. Also answers the "Secret
Service" D-Bus interface, so that Brave keeps its passwords there.

## Stages

1. **Random numbers,** and with them `system/crypto/` with `chacha20` and `sha2`: sums, known answers, `vendor/`, `deny.toml`.
   A program checks its own registers while the kernel works.
2. **The rest of `system/crypto/`:** sealing, signatures, passwords.
3. **Registers in the kernel:** `with_registers`. Not before 40 or 52 needs the speed; see "careful with registers".
4. **Certificates,** and `rustls` in one small program of AXIOM's, `fetch`.
5. **`/axiom/keys`.** With a fixed key until 50 is built, and saying so: `Passwords kept here
   aren't protected yet.`
6. **Someone else looks:** before gate 2.

## Done when

- The known answers of NIST and the RFCs pass on this computer and inside AXIOM.
- 1 GB from `/dev/urandom` passes `dieharder` or `PractRand`. That shows only that nothing is
  grossly wrong.
- `cargo deny check` runs on GitHub and is green.
- `fetch` gets a page from the real Internet, and refuses `expired`, `wrong.host`, `self-signed` and `untrusted-root` of badssl.com.

## Tests

- `tests/crypto.rs`: vectors from RFC 8439, 8032, 9106, FIPS 180-4 and draft-irtf-cfrg-xchacha (A.3); each with one bit changed must fail. That of RFC 9106
  has four lanes and goes to the library itself; `password`, `sign` and `seal` get examples made with another implementation. Those of RFC 7748,
  SP 800-38D and 38E come with their libraries. Three ways of working are checked, because the libraries choose by
  processor: `knows` on this computer, `knows` inside AXIOM, and the kernel itself (setting `opt/axiom/knowntest`).
- The generator, without QEMU: the same gives the same, one changed bit of any source changes everything, old
  numbers can't be had from new state, early ones tell nothing about what counts, sources that say yes and give nothing don't count, and it isn't ready before 256 bits.
- `two_starts_differ`: two starts from one picture and one clock, without the device and the processor's numbers, give different ones.
- `waits_for_numbers`: without the device and the processor's numbers. The setting `opt/axiom/moments` makes more moments
  count one bit, never fewer, so that the test is there before it is ready.
- `registers_survive`: a program fills its registers, calls `getrandom` a million times, checks.
- Stage 4, `tests/crypto.rs`: the list is the one its README names. `knows web` against servers of `openssl s_server`, with keys made in that run: TLS 1.2 and 1.3 with three kinds of key;
  an unknown maker, another name, too late, too early, one changed byte, nonsense and silence are refused. Only `knows`, which isn't on the disk, can be told other roots or another time.
  `fetch_knows_who_answers` does it inside AXIOM, `fetch_goes_by_the_clock` with a clock in 2040, and `fetch_while_other_things_happen` with servers that are late or silent
  and with somebody who touches the files meanwhile. No new system call, so nothing for `attack`.
- `attack`: `getrandom` with kernel addresses, lengths that wrap and unknown flags, and memory that is taken away while it waits.

## Open questions

- One vendor for TLS and the kernel (`ring` everywhere)? Default: no; `ring` contains assembly and
  C, which `build.rs` can't build for the kernel today.
- `aws-lc-rs` instead of `ring` for connections, because it can agree on keys in a way that holds against quantum computers? Default: not now. It is 69 MB of source instead of 9 and
  wants CMake, and what `fetch` gets is public. Look again before 69, or when `rustls` gives `ring` up. Only `system/crypto` would change.
- Signatures that hold against quantum computers? Default: leave room (the mark `AXSIG1` can
  become 2) and decide when a reviewed `ml-dsa` library exists.

## Documents to write from

- RFC 8439, 8032, 7748, 5869, 9106, 8446; draft-irtf-cfrg-xchacha. FIPS 180-4, 197. NIST SP 800-38D, 38E, 90A to C.
- The RustSec advisory database, rustsec.org. The two audit reports named above.
- Mozilla's CA Certificate Program page. The freedesktop.org Secret Service description.
