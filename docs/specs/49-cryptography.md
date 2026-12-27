# 49. Cryptography, keys and certificates

**Status:** Not built.
**Needs first:** nothing; 63 to run `/axiom/keys`.
**Needed by:** 40, 44, 47, 50, 52, 53, 54, 56, 67, 69, 76, 82.

## Why

`fs::random` mixes its own numbers in a way nobody has reviewed, and `/dev/urandom` hands them to
programs that make keys. Eight later specs need sums, signatures, encryption or passwords.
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
| Encrypting | `chacha20poly1305`, `aes-gcm` | NCC Group, February 2020: nothing serious |
| Encrypting disk blocks | `aes`, `xts-mode` | **None found for `xts-mode`** |
| Sums | `sha2`, `hmac`, `hkdf` | **None found** |
| Agreeing on keys | `x25519-dalek` | Its base, `curve25519-dalek`: Quarkslab 2019, small things |
| Signatures | `ed25519-dalek` | Only looked at briefly in 2019. Later warnings: RUSTSEC-2022-0093 (fixed in 2.0) and, for its base, RUSTSEC-2024-0344 (fixed in 4.1.3) |
| Passwords | `argon2` | **None found** |
| Secure web connections | `rustls` with `ring`, `rustls-webpki` | `rustls`: Cure53, 2020. Userland only |

"None found" means that we looked on 2026-12-26 and found none. Before gate 2, either someone
reviews those or a reviewed one takes their place (62 pays for it).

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
changes read.

**In the kernel, careful with registers.** `task::Task` saves a program's SSE registers when tasks
switch, not when the kernel is entered. If the kernel uses AES or SHA instructions, it uses those
registers and would damage the program's. So the kernel is built without them, and one function,
`crypto::with_registers`, saves them, works, and puts them back.

## Where it goes

| File | Change |
|---|---|
| `system/crypto/` | **new**. `no_std`; `lib.rs`, `random.rs`, `vendor/`. Its `cargo:rerun-if-changed` line in `build.rs` |
| `system/kernel/Cargo.toml` | Its first dependency, by path |
| `system/kernel/src/fs.rs` | `random` calls the new one |
| `system/kernel/src/arch.rs` | `with_registers` |
| `system/userland/src/bin/keys.rs` | **new**. `/axiom/keys`, the keeper of secrets |
| `system/certs/` | **new**. The list of trusted roots, and where it came from |
| `tests/crypto.rs` | **new**. Known answers, without QEMU |
| `deny.toml` | **new**. For `cargo deny`: only the crates on the list, known warnings fail |

## Contracts

### Random numbers

- ChaCha20 as generator, a new key after every request, so old numbers can't be worked out from
  new state.
- Fed from `RDSEED` and `RDRAND`, the time counter at interrupts, device timings, and a secret of
  32 bytes kept with the files and replaced at every start. The processor's own numbers are mixed
  in, never used alone.
- `getrandom` without flags waits until 256 bits have been gathered; with flag 1 it answers 11.
  `/dev/random` is the same as `/dev/urandom`. After `fork` nothing is shared, because all of it
  is in the kernel.
- A virtual computer started twice from one picture must not repeat: feed in the clock and the
  virtio random device (kind 4) when present.

### Signatures

- A signed file is `<file>` and `<file>.axsig`: `{ "AXSIG1", key number (8 bytes), purpose u8,
  signature (64 bytes) }`. Signed is the text `AXIOM`, the purpose, and the file's SHA-256.
  Purposes: 1 system, 2 app list, 3 app, 4 rules for a company, 5 backup, 6 list of keys (82). A signature for one
  purpose is wrong for every other.
- **Keys:** a root key that is kept off any computer on two paper copies or tokens (three keys, two of
  which must sign, once 82 is built and there are holders), and working
  keys it signs, each for one purpose and one year. AXIOM carries only the root's public half, and
  a list of keys that no longer count.
- **No secret key is ever in this repository, in GitHub's settings or in a test.** Tests make
  their own.

### Certificates

`/etc/ssl/certs/ca-certificates.crt` and the folder beside it, made from Mozilla's published list.
`system/certs/README.md` says the date and sum. AXIOM's own programs check with `rustls-webpki`:
TLS 1.2 and 1.3 only. Message: `AXIOM can't be sure that this is really <name>. The connection was
not made.` No button to go on.

### `/axiom/keys`

A local socket, `$XDG_RUNTIME_DIR/keys`. `put name bytes`, `get name`, `list`, `drop name`. Kept
encrypted with a key that comes from signing in (50). Each program sees only what it put (51 says
which program is asking; until then: which file it was started from). `/axiom/care` (78) may `list` all names, after the
person's password, and get none. Also answers the "Secret
Service" D-Bus interface, so that Brave keeps its passwords there.

## Stages

1. **Random numbers.** Alone and at once.
2. **`system/crypto/`** with sums, encryption, signatures, and known answers.
3. **Registers in the kernel**, with a program that checks its own while the kernel works.
4. **Certificates,** and `rustls` in one small program of AXIOM's.
5. **`/axiom/keys`.** With a fixed key until 50 is built, and saying so: `Passwords kept here
   aren't protected yet.`
6. **Someone else looks:** before gate 2.

## Done when

- The known answers of NIST and the RFCs pass on this computer and inside AXIOM.
- 1 GB from `/dev/urandom` passes `dieharder` or `PractRand`. That shows only that nothing is
  grossly wrong.
- `cargo deny check` runs on GitHub and is green.

## Tests

- `tests/crypto.rs`: vectors from RFC 8439, 8032, 7748, 9106, FIPS 180-4, SP 800-38D and 38E; each
  with one bit changed must fail.
- `two_starts_differ`: two starts from one picture give different numbers.
- `registers_survive`: a program fills its registers, calls `getrandom` a million times, checks.
- `attack`: `getrandom` with kernel addresses and lengths that wrap.

## Open questions

- One vendor for TLS and the kernel (`ring` everywhere)? Default: no; `ring` contains assembly and
  C, which `build.rs` can't build for the kernel today.
- Signatures that hold against quantum computers? Default: leave room (the mark `AXSIG1` can
  become 2) and decide when a reviewed `ml-dsa` library exists.

## Documents to write from

- RFC 8439, 8032, 7748, 5869, 9106, 8446. FIPS 180-4, 197. NIST SP 800-38D, 38E, 90A to C.
- The RustSec advisory database, rustsec.org. The two audit reports named above.
- Mozilla's CA Certificate Program page. The freedesktop.org Secret Service description.
