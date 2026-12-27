# 67. Passkeys, security keys and passwords

**Status:** Not built.
**Needs first:** 38, 46 for stage 1; 49, 50 for stages 2 and 3; 52 for stage 3; 51 for stage 4.
**Needed by:** 77. 61 can ask for a key at sign-in through it.

## Why

A search of `docs/` for passkeys, FIDO and password managers finds nothing. Spec 49 has a keeper of
secrets that no person can look into, and 50 knows a password and a PIN. But:

- **Many people sign in to their bank or their work with a passkey or a USB key.** Without them
  they can't switch, however good the rest is. Companies ask for them because they can't be given
  away to a false page.
- **On Linux the system has nothing to offer a browser.** A talk at FOSDEM 2026 describes that gap.
  Brave would keep passkeys only where its own sync keeps them.
- Moving to AXIOM (55) ends at "your passwords stay in your old browser".

## In scope

- USB security keys, for web pages in Brave and for signing in to AXIOM.
- A `Passwords` window: see, add, copy, find, bring over, take away.
- Passkeys kept by AXIOM, offered to unchanged browsers.

## Out of scope

- An online store of passwords, and keeping them the same on two computers. 71 can carry a sealed
  file.
- Fingerprints and smart cards: 77. Faces. NFC.
- Judging or changing people's passwords for them.

## Design

**Three steps that each stand alone.** First let the browser reach a USB key; that is mostly a
device file. Then let AXIOM use one. Only then keep passkeys itself, where a mistake locks people
out of their accounts.

**AXIOM's own passkeys look like a USB key.** Chromium programs find keys as HID devices. If
`/axiom/keys` answers on a device of that kind that isn't really there, every browser and SSH can
use it with no change. A browser extension was turned down: it would be one for each browser, and
sees every page. A new D-Bus interface was turned down as the only way, because browsers don't use
one yet; when they do, it can be added.

**A passkey can always leave.** One that is locked into AXIOM would break promise 5.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/usb/hid.rs` | From 38. Also `/dev/hidrawN` for security keys, and made-up devices for `/axiom/keys` |
| `system/userland/src/fido/` | **new**. `cbor.rs`, `ctap.rs` (talking to a key), `keeper.rs` (being one). No system calls; tested on the host |
| `system/userland/src/bin/keys.rs` | From 49. Passwords and passkeys as kinds of secret; the questions |
| `system/userland/src/bin/passwords.rs` | **new**. The window, with 35's kit |
| `system/userland/src/bin/sign-in.rs` | From 50. A key as a second step or instead of the password |
| `system/crypto/` | From 49. ECDSA with P-256, which its list still marks "not chosen yet" |
| `tests/fido.rs` | **new** |

## Contracts

### USB keys for programs

- A HID device whose usage page is `0xF1D0` is a security key. It gets `/dev/hidrawN` and the
  entries under `/sys/class/hidraw/` that Chromium reads to find it; calls `HIDIOCGRDESC`,
  `HIDIOCGRDESCSIZE`, `HIDIOCGRAWINFO`; reads of 64 bytes and writes of 65, a 0 and then the 64
  (Linux's `hidraw` for devices without numbered reports). **No other HID device gets one,** apart from
  the controllers on 88's list, under 88's rule of who may read: a keyboard would hand over everything typed.
- An app needs `usb` (51) for that device: `Brave wants to use your security key.` Asked once. The
  touch on the key is then the person's yes each time.
- Two programs at once: the second waits, as CTAP's channels allow.

### Signing in with a key

- In Settings: `Use a security key to sign in`. Either **as well as** the password, or **instead
  of** it when the key has its own PIN and offers `hmac-secret`. The person's folder and keeper are
  locked by their password (52), so a key alone must be able to open them: its answer wraps the
  person's key once more. Two keys must be set up, or the recovery key (52) written down, before
  "as well as" can be chosen:
  `If you lose your only key, you can't sign in. Add a second one, or keep your recovery key.`
- CTAP 2.1 to 2.3; what the key offers comes from its answer to `authenticatorGetInfo` and not from
  its version. With `hmac-secret` a key can also open the encrypted disk, as slot kind 6 in 52.
- The lock screen says `Touch your security key.` Pulling the key out can lock the screen, off by
  default.

### The window

- Opens after the person's password again, for 5 minutes. Rows: name, page, user name. A password
  is shown only while its button is held; copying clears it from the clipboard after 30 seconds and
  keeps it out of any clipboard history.
- `Make a password`: 20 letters, or five words.
- Its windows are secret: grey in pictures of the screen (66), to other programs and to a remote
  helper (69).
- **Bringing over:** the CSV files that Chrome, Edge, Firefox and Bitwarden write, and FIDO's
  Credential Exchange Format 1.0 where a program offers it. After a CSV:
  `This file has all your passwords in it, readable by anyone. Delete it?` `Delete it for good`
  skips the bin.
- **Taking away:** the same format, or CSV, after the password and that warning.
- **Warnings** only from what is on the computer: the same password on two pages, one of the 10,000
  commonest. No question to any service about leaked ones; that would tell someone what a person is
  looking up.
- Brave reads and writes passwords through the "Secret Service" (49). They appear here under
  `Brave`, by name; the store of one program is shown to its owner, not to other programs.

### AXIOM as the key

- `/axiom/keys` opens `/dev/axiom-hid` (only it may), gives a description with usage page `0xF1D0`,
  and gets and sends 64-byte packets. To others it is `/dev/hidrawN`, with writes of 65 as above.
  While `/axiom/keys` isn't running, reads and writes there answer 19, and 63 starts it again.
- Commands: `MakeCredential`, `GetAssertion`, `GetNextAssertion`, `GetInfo`, `Reset` (always
  refused), `Selection`. Algorithm ES256 (-7) only at first. Keys are found by the page, so no list
  from the page is needed. `uv` is true only when the PIN or password was typed for this very
  question, never for a finger (77); else it is false, and a page that asked for it gets the question with the PIN.
- **The question** is drawn like 50's, over everything:
  `Brave: sign in to <example.com> as <anna>?` The app's name is from 51, the page's as the app
  gave it. An app that isn't a browser from the store is named as `from outside the store`.
  `Sign in`, `Not now`. The lock's PIN or password, at most once in 5 minutes where the page
  doesn't ask for `uv`. **The browser vouches for the name of the page, not AXIOM,** as with any
  key.
- It says who made it only as "none" (`fmt: none`, a type number of zeros). A page that insists on
  a known maker refuses it, and then:
  `<example.com> only accepts certain security keys, and AXIOM's own isn't one of them.`
- Kept like every secret in 49, with the person's key, and in their backup (54), sealed.

## Stages

1. **`/dev/hidrawN`:** a USB key signs in to a page in Brave.
2. **The `Passwords` window** over `/axiom/keys`, bringing over and taking away.
3. **A key for signing in** to AXIOM and for `sudo`.
4. **AXIOM as the key.**
5. **Someone else reads it,** with 49's stage 6, before gate 2.

## Done when

- A YubiKey and one key by another maker sign in to three named pages in Brave, and to AXIOM.
- 300 passwords come over from Chrome, and leave again to Bitwarden with nothing lost.
- A passkey made in AXIOM works in Brave, and after a restore on another computer (54).

## Tests

- `tests/fido.rs`: answers of real keys, recorded with made-up pages; every byte damaged; CBOR
  nested 1000 deep and with lengths that lie; `keeper.rs` against `ctap.rs`.
- QEMU has a security key of its own (`-device u2f-emulated` or `canokey`, where this computer's
  QEMU was built with it; else `SKIPPED: security key`).
- `a_password_stays_secret`: a picture of the screen, the clipboard after 30 seconds, and another
  program's window list have nothing of it.
- `attack`: read `/dev/hidrawN` without the right; open `/dev/axiom-hid` from an app; packets of
  the wrong size; a program that asks for a passkey 100 times (one question, then silence for 30
  seconds).
- **On the reference PC, by hand. Not run yet.** Two real keys; pulled out in the middle.

## Open questions

- Passkeys on a phone, by a code on the screen? It needs Bluetooth (45) and a server run by Google
  or Apple between the two. Default: whatever Brave does by itself; nothing in AXIOM.
- Require a key for administrators in a company? Default: a rule in 61, `sign-in key = needed`,
  once stage 3 has run.

## Documents to write from

- FIDO Alliance: Client to Authenticator Protocol 2.3 (Proposed Standard, 26 February 2026);
  Credential Exchange Format 1.0 (Proposed Standard, 14 August 2025, errata 9 March 2026). W3C Web
  Authentication. The way of carrying it between two apps (Credential Exchange Protocol) was a
  draft when we last saw it. **Not confirmed since.**
- RFC 8949 (CBOR), RFC 9053 (algorithm numbers). USB HID 1.11. The Linux documentation's page on
  `hidraw`.
