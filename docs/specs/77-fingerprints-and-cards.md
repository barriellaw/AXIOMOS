# 77. Fingerprints and smart cards

**Status:** Not built.
**Needs first:** 38, 49, 50, 51, 52, 63, 67; 43, stage 1 for stage 3 and its stage 3 for stage 4;
46, stage 4 for the closed room; 61 for stage 5.
**Needed by:** none.

## Why

50 locks the screen after five minutes. Someone who types a long password thirty times a day chooses a
short one, or turns the lock off. Most laptops sold for work have a fingerprint reader for that reason.
And many offices of state, hospitals and banks let nobody in without a card. 45, 49, 50 and 67 each
leave out fingerprints, cards or both, and **none says where they went.**

## In scope

- Unlocking with a finger, where the reader keeps the fingerprints to itself.
- Saying yes with a finger where 67 asks for one.
- Cards that hold a certificate: signing in, web pages, signing documents.

## Out of scope

- Faces: a camera that can't tell depth can be shown a photo, and which PCs have one that can isn't
  known here. Voices.
- Readers that send a picture of the finger to the computer. See Design.
- Security keys and passkeys: 67. A PIN with the computer's own chip: 50 and 52. Paying with a card,
  door cards, NFC.
- Handing out cards: the company's own office.

## Design

**A finger is a quick way, never the only way, and never the first.** It isn't secret, it can't be
changed, and somebody can press yours on the reader while you sleep. So it opens only what the password
has already opened once: an unlocked session whose key is in memory (52). After a start there is no such
key, and a finger could not make one. This is a fact of the design in 52, not a rule someone might
relax.

**Only readers that compare on their own chip.** Then no fingerprint is ever in AXIOM's memory or on its
disk. Readers that hand over the picture are turned down: a stolen password is replaced in a minute, a
stolen fingerprint never.

**The reader's program is somebody else's, in a closed room.** Makers don't publish how their
readers talk. The `libfprint` project has worked many out; it is under the LGPL. The library runs
unchanged in a small program of its own, `finger-reader`, and none of its code goes into the rest of
AXIOM. The project's own service, `fprintd`, was looked at and turned down: its answers carry no
number that ties them to a question, and it has no way to list what the reader holds.
`finger-reader` can reach one USB device and one pipe.

**Only a reader that is built in.** A USB stick can say it is a
reader and that every finger is right. So AXIOM takes only one on a port that the PC's firmware
(ACPI `_UPC`, `_PLD`) calls internal, and remembers port, maker and number when the first finger is
learned; another one there later: password, and `The fingerprint reader isn't the one you set up.`
Whoever opens the computer and puts in a false one isn't stopped by this.

**What this leaves:** if that program is taken over, it can say "the right finger"
when there was none. So a finger unlocks a screen and says yes to 67, and nothing more.

**Cards are real secrets,** because the key never leaves the card and it wants a PIN. So a card may do
all a password does.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/usb/raw.rs` | **new**. `/dev/bus/usb`: one device for one program, for those that hold it by `usb` (51). Fingerprint readers only for `finger-reader`, card readers only for `/axiom/cards` |
| `system/kernel/src/sock.rs` | Family 16, protocol 15: a socket that tells when something is plugged in or out, in Linux's words. `libusb` doesn't start without one |
| `apps/finger-reader/` | **new**. `recipe.toml`, `libfprint` and what it needs (GLib, `gusb`, `libusb`) unchanged, and one file in C that takes questions from a pipe: learn, compare, list, delete |
| `system/userland/src/bin/finger.rs` | **new**. `/axiom/finger`: speaks with that program, keeps the rules, answers `sign-in` |
| `system/services/finger.service` | **new**. Its own user, `on = "no"` until a finger is learned |
| `system/userland/src/ccid.rs` | **new**. USB card readers. No system calls |
| `system/userland/src/piv.rs` | **new**. The card's own language. No system calls |
| `system/userland/src/bin/cards.rs` | **new**. `/axiom/cards`: readers, PIN, signing; the socket for browsers |
| `system/services/cards.service` | **new**. As user 0, since it calls `ACCOUNT` op 6; `on = "no"` until a card is set up |
| `system/userland/src/bin/sign-in.rs` | From 50. Asks both |
| `tests/cards.rs` | **new**. Both files above against made-up cards |
| `docs/COMPUTERS.md` | From 65. Which reader is in which computer, and whether it works |

## Contracts

### What a finger may do

| Asked for | Finger |
|---|---|
| Unlock the screen, or a session switched away from (50, stage 5) | Yes |
| 67's question before a passkey is used | Yes, in place of the PIN that 67 asks for at most every 5 minutes. `uv` stays false; a page that insists on it gets the PIN |
| First sign-in after a start, or after `Sign out` | No |
| Administrator (50's window), changing a password, showing one, the recovery key | No |
| Starting a computer locked by 52 | No |

- **Back to the password** after: a start; 5 fingers that weren't right, in a row; 48 hours without
  the password; waking from hibernation, should it ever exist; 78's "I think something bad happened"
  was begun; a sleep that wiped the key (52); or when the person wants it: **pressing the power key
  twice within a second, or `Lock without finger`** in the menu, locks and turns fingers off until
  the next password. (Holding it isn't used: the PC reports a press, not its length, and after 4
  seconds cuts the power, 43.) In all these cases the screen is the same: no picture of a finger,
  and `Use your password this time.` So it can't be seen that it was done on purpose.
- **The kernel keeps "no finger",** one mark for each session, not `/axiom/finger`, which could
  crash and forget it. Set at the start, by the two presses, the menu, and `ACCOUNT` op 2 with `{
  no-finger u32 }`, which `sign-in` uses after 5 misses and 48 hours. Op 3, unlock, says how: `{ how
  u32 }`, 1 password, 2 PIN, 3 finger, 4 card. While the mark is set, 3 answers 1. Only 1 and 4 take
  it away; a PIN (50) unlocks, but doesn't start the 48 hours anew.
- A finger that isn't right: `That didn't match. Try again, or type your password.` The field is always
  there; nobody has to press anything to get to it.
- The lock shows a small picture of a finger only when one would work now.
- Learning a finger needs the password first. At most 5 for each person, with names they choose. The
  reader's memory is shared by all who use the computer: it holds a number for each, never a name.
  `libfprint` writes a user's name into what it stores if it is given one; it is given the number.
  Read its header for the exact calls before stage 3.
- `Delete` clears it in the reader and asks the reader for its list to see that it is gone. Removing an
  account (50), resetting (54) and erasing (61) do the same, before the restart, while
  `finger-reader` can still run. Reset or erased from recovery, where it can't, and with a reader that
  doesn't answer, the rest goes on: an erase never waits for a reader. If the reader doesn't answer:
  `The reader still holds <n> fingers. AXIOM couldn't delete them.`
- **Two people:** a finger of another person of this computer unlocks nothing. It doesn't say whose
  it is.
- A match counts only if AXIOM asked for one within the last 30 seconds, by a number made at random for
  each question. An answer nobody asked for is noted in 74 as `trouble`.
- Children (70): a parent may turn it off. In many countries a company may not ask for fingerprints;
  61's rule can forbid them or allow them, **never demand them.**
- Settings shows: `Your fingerprints stay in the reader. AXIOM never sees them.` Only where the reader's
  kind is known to work that way. No such reader: the page says
  `The fingerprint reader in this computer can't be used yet: <why>.`

### `/dev/bus/usb/BUS/DEVICE`

For programs that drive a device themselves. Only what `libusb` needs: read the descriptors, say
what is possible (`GET_CAPABILITIES`), claim and release an interface, set a configuration and an
interface's setting, clear a halt, reset, control, bulk and interrupt transfers (at most 1 MB each,
16 at a time, 16 MB in all), and take one back. A reset is refused (16) while a driver of the kernel
has a part of the device. There is no `/sys`; `libusb` then looks in `/dev/bus/usb`. An interface
that one of the kernel's drivers has: 16. Keyboards and disks can never be claimed: 13. Readers for
fingers and cards: 13 for all but the two programs named above, whatever `usb` says. Pages for the
device are the driver's own (`AGENTS.md`), so data is copied. The device is pulled out: every wait
ends with 19. Error numbers and layouts as Linux's `usbdevfs`.

### Cards

- Readers of USB class `0x0B` (CCID 1.1): power on, exchange, power off, card in and out. Cards that
  speak T=1 and T=0. An answer of the card is at most 64 KB, put together from pieces.
- Kind of card at first: **PIV** (NIST SP 800-73-5), which the US government's cards follow and
  which many security keys can play. The slots, the PIN's rules and the answers are read from its
  part 1 and 2 when building. Other countries' cards differ; one at a time, when someone brings one.
- **The PIN** is asked for by AXIOM's own window, never by a program, and goes to the reader and nowhere
  else. Before each try the card is asked how many are left. `2 tries left. After that the card locks
  itself, and only the people who gave it to you can help.` AXIOM never uses the last try by itself.
- **Signing in:** the card's certificate must lead to a maker the company named (61), be in date,
  and not be taken back (OCSP or a list; a server that can't be reached: the rule says whether that
  is a no; default no after 7 days). Then 32 random bytes are signed by the card and checked.
  **Whose card it is:** the account's line in `/etc/accounts` holds the SHA-256 of the card's public
  key, put there after the password when it is first used, or by a rule that names the person as the
  certificate does. A valid card of a colleague opens nothing.
- **The person's key** (52) is wrapped once more, for the card's own key for that purpose (PIV's slot
  9D; signing in uses 9A; a card without 9D signs in, and the password is asked for the files), beside
  the copies that 52 keeps for the password and for security keys. **Not the disk's key:** the
  kernel asks for that before Files is open, when no program for cards runs. So a computer is
  started with the chip or a password, and then the card signs in. The password and the recovery key
  stay beside it unless the company's rule says otherwise; the recovery key always stays.
- **Card taken out:** lock, by default. A rule can say nothing or sign out.
- **For programs:** a PKCS #11 library, `/usr/lib/axiom-pkcs11.so`, that asks `/axiom/cards` for the
  list of certificates and for signatures. Brave and LibreOffice can load one. An app is asked about
  once (51, the permission `card`): `<app> wants to use your card to prove who you are.` Each
  signature on a document asks for the PIN again if the card wants that. After one PIN a card signs
  with 9A as often as it is asked: so each use by an app is a line in 74, and a notice the first
  time each day.
- The window for the PIN is the kernel's: `ACCOUNT` (`0xA014`, 50) op 6, only for
  `/axiom/cards`: in `{ tries u32, length u32, the card's name }`, out over it the PIN; 0, or 125 when
  the person says no. To
  programs the library says that the reader asks for the PIN itself (PKCS #11's "protected
  authentication path"), so none asks for it.
- `cards` in the terminal lists readers, cards and certificates with their dates.
  `Your card stops working on <date>.` comes 30 days before.

## Stages

1. **`/dev/bus/usb`,** with `lsusb` as the first program.
2. **Which reader is in the reference PC,** and does it compare on its chip? One hour with
   `/dev/bus/usb` and the project's own test program. **If not, stages 3 and 4 wait for another PC.**
3. **Unlock with a finger.**
4. **67's question; the quick way to turn it off;** deleting.
5. **Cards:** CCID and PIV, then sign-in, then PKCS #11 in Brave.
6. **A company or office that uses cards** tries it for two weeks.

## Done when

- On a named PC the owner unlocks 100 times with a finger, at least 95 at the first try; 20 fingers of
  others open nothing.
- After the power key was pressed twice, the right finger opens nothing until the password.
- A PIV card signs in, opens a page that asks for a certificate, and signs a PDF that another system
  calls valid.

## Tests

- `a_finger_only_unlocks`: a pretend `finger-reader` that always says yes gets nothing after a
  start, for an administrator, after the two presses and after `/axiom/finger` was ended and started
  again. A second one says no five times and then yes: the yes opens nothing.
- `tests/cards.rs`: a card made of code: right PIN, wrong PIN, one try left, answers in pieces, a card
  pulled out in the middle, lengths that lie. Then `vsmartcard` or a real key through QEMU, `SKIPPED` if
  missing.
- `attack`: `/dev/bus/usb` with kernel addresses, sizes that wrap, a transfer taken back twice,
  claiming the keyboard; the finger service's socket from another program; a USB device that plays a
  reader; a valid card of somebody else.
- On the reference PC, by hand: 20 locks and unlocks, sleep between them, a wet finger. Not run yet.

## Open questions

- Which reader has the T14 Gen 2, and does it compare on its chip? Default: treat it as not usable until
  stage 2 has looked. The project's list of supported readers names over thirty by Synaptics (`06cb:`),
  read on 2026-12-26; which of them is in this PC, and how it compares: **not confirmed**.
- May AXIOM ship the LGPL library? Default: yes, as an app with its source beside it (62). Let the
  lawyer of 62 look at it with the rest.
- A USB reader for desktop PCs? Default: no. AXIOM can't tell a real one from one that always says yes.
- Is 48 hours right? Default: yes; it is short enough that nobody forgets their password.

## Documents to write from

- USB, "Device Class: Smart Card CCID", revision 1.1. ISO/IEC 7816-3 and 7816-4.
- NIST SP 800-73-5, parts 1 and 2 (July 2024); SP 800-78-5 for the kinds of key; SP 800-63B on what a
  fingerprint is worth.
- fprint.freedesktop.org: the list of readers, and the functions of `libfprint` for comparing,
  listing and deleting on the reader.
- OASIS, PKCS #11 version 3.1. RFC 6960 (OCSP).
