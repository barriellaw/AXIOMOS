# 69. Reaching a computer from elsewhere, and getting help

**Status:** Not built.
**Needs first:** 44, 49, 50, 63 for stage 1; 51 and 57 for stages 2 to 4; 61 for stage 5.
**Needed by:** none; 61, stage 7 decides about help desks with it.

## Why

- **A beginner's help is usually a person somewhere else.** 57 offers pages and a report to send.
  When those fail, a relative or a company's help desk must see the screen. No spec has it; 61 puts
  it off to "stage 7".
- **Techies expect to reach their computer with `ssh`.** 50 only says that `sshd` starts and gives
  up its rights.
- It is also the commonest way of robbing people: a caller talks them into "remote help". A design
  has to be made for that call, not only for the good one.

## In scope

- `ssh` into AXIOM, off until turned on.
- Showing one's screen to a helper, and letting them use it, by invitation only.
- A company's help desk, by the same path and the same rules.

## Out of scope

- A server run by AXIOM's makers that joins people up. Reaching a computer with nobody at it, by
  its screen: use `ssh`.
- Connecting **from** AXIOM to Windows' remote desktop: an app from the store. Calls with voice:
  Brave.
- Lock and erase from afar: 61.

## Design

**The person who needs help starts it, every time.** There is no "always allow this helper" and no
listening for helpers. The caller who says "just give me your number" gets nothing that works
without several clear steps on the screen of the person being helped.

**The kernel draws the warning and holds the stop key.** A program can't hide the sign that someone
is watching, because it isn't a program that draws it.

**Our own small protocol inside TLS, not VNC's.** VNC's own sign-in uses DES with eight letters of
a password (RFC 6143, 7.2.2, and its erratum 4951). VNC inside TLS was turned down as well: its
messages leave no room for "this part is hidden" and "the person took over". Both ends are AXIOM at
first; a page for a helper's browser may come later.

**Honest about the internet.** Two homes behind routers often can't reach each other without a
third computer. AXIOM doesn't run one. So: the same network, IPv6 or an open port, a company's own
relay or VPN (61), or a relay that the helper runs. The relay sees only sealed bytes.

## Where it goes

| File | Change |
|---|---|
| `system/services/sshd.service` | **new**. OpenSSH's own server, by recipe; off |
| `system/kernel/src/remote.rs` | **new**. Pictures of what changed, keys and pointer from afar, the sign, the stop |
| `system/kernel/src/sys.rs` | `0xA01F` `REMOTE` |
| `system/kernel/src/desktop.rs` | The frame and the sign; which windows are secret |
| `system/userland/src/bin/help-me.rs` | **new**. `/axiom/help-me`: both ends, with 35's kit |
| `system/userland/src/remote/` | **new**. The messages; no system calls, so they can be tested here |
| `src/relay.rs` | **new**. `cargo run -- --relay ADDRESS`: under 300 lines |
| `tests/remote.rs` | **new** |

## Contracts

### `ssh`

- Settings, `Reach this computer with ssh`: off. Turning it on needs the administrator, opens port
  22 in the firewall (44) for trusted networks only, and shows the address and the key's
  fingerprint.
- Keys only; passwords refused; user 0 refused; `ssh-ed25519` first. `~/.ssh/authorized_keys` as
  everywhere. Each sign-in is a line in the record (61) and in 74's list, and while someone is in,
  the bar shows `1 person connected`.
- It starts a terminal of its own (04). It can't see the desktop, and `REMOTE` refuses it.
- With encryption (52) it works for a person only after they have signed in at the computer since
  it started: before that their folder, `~/.ssh` in it, is locked. The page in Settings says so.

### Asking for help

1. `Get help from someone` in the menu and in 57's help pages. First page, always:
   `Only do this with someone you know, or whom you called yourself. If somebody called you and asked for this, it is very likely a fraud. Banks, Microsoft and the police never ask for it.`
   `I called them, or I know them`, `Stop`. No button works for 5 seconds.
2. **An invitation,** good for 10 minutes and one use: address, the first 16 bytes of the SHA-256
   of a key made for this once, and 8 random bytes. Shown as a line to copy (`axiom-help:...`) and
   as words from a list of 2048 to read out: 22 for an IPv4 address. An IPv6 one would need 31, so
   there it is only the line. A helper with a relay of their own gives its address first:
   `My helper gave me an address to use`.
3. The helper opens `Help someone` and enters it. TLS 1.3 (49); the helper's end accepts only that
   key; the 8 bytes are sent inside. Three wrong tries end the invitation.
4. On the asking side: `<name they typed> wants to see your screen.` `Let them see`, `Stop`. The
   name is what they typed, so everywhere, the frame too, it stands as
   `Someone who calls themselves "<name>"` unless it was checked ("Companies", below).
5. **Seeing only.** Using it is a second question that the helper asks for:
   `<name> wants to use your mouse and keyboard.` `Allow for now`, `No`.

- **All the while:** a red frame round the whole screen, and at the top
  `<name> can see your screen` or `<name> is using your computer`, with `Stop` in it. **Holding
  Escape for one second ends everything,** whatever window is in front. So do locking, sleep and 60
  minutes, after which it asks again.
- **The person goes first:** when their mouse or keys move, the helper's are ignored for 2 seconds.
- **Never shown, drawn grey:** sign-in, the lock, the system's questions (50, 51), `Passwords`
  (67), fields a program marks as passwords. **Never possible from afar:** `That is how I want it` and `I know it` (78); pressing a button in one
  of those, becoming administrator, turning off the warning, starting a second session, changing
  backups or keys, typing in Terminal, starting a program from outside the store, installing,
  services (63), shortcuts (72), permissions. **And from the yes of step 5 until `Stop` the kernel
  lets no program write to the places in 51's list "What runs later":** Files or Notes could put
  something there as well as Terminal. The helper reads: `<their name> has to do this step.`
- **A bank page:** AXIOM can't know what is one. Brave's windows are shown like others. The first
  page says: `They will see everything you open. Close your bank first.`
- Files go one way or the other only through a question with the file's name. Nothing sent may be
  started (57's mark).
- Afterwards, on both sides: who, from when to when, whether they used the mouse, which files. In
  74's list; kept on the computer.

### `REMOTE(op, buf, len)` (`0xA01F`)

Only for the program at `/axiom/help-me` on the checked system disk (52), and the picture alone, of a station, for
`/axiom/room` (81); for all others 1. Numbers
are little-endian.

| Op | `buf` | Answers |
|---|---|---|
| 0 state | out: `{ state u32, width u32, height u32, seconds left u32 }`; state 0 none, 1 seeing, 2 using | 16 |
| 1 start | in: `{ name[64], key[32], signature[64] }`; `key` is the helper's Ed25519 key, `signature` the company's over it and the name, or zeros | 0 after yes; 11 for no; 16 if a session runs |
| 2 changes | in: `{ milliseconds u32 }`; out, over it: `{ count u32, count times { x u16, y u16, w u16, h u16 } }`, then for each its rows of `0x00RRGGBB` | Bytes written; 0 when the time is over |
| 3 ask to use | nothing | 0 after yes, 11 for no |
| 4 events | in: up to 32 records as `WIN_EVENT` gives them, places on the whole screen | How many were used; 1 before op 3's yes |
| 5 stop | nothing | 0 |

- **The name counts as checked** only if the signature fits the company's key, which the kernel has
  from the rules (61). Zeros or no rules: a name somebody typed. A wrong signature: 22, and no
  question.
- **Op 2:** at most 64 rectangles; more are joined. What doesn't fit `buf` stays changed and comes
  with the next call. A `buf` too small for one row of the screen: 22. The first call gives the
  whole screen, in as many calls as it takes. Older pictures are skipped, never the newest.
- After `Stop`, by anyone, every op but 0 answers 108. When the program ends, everything stops, and
  the frame goes last.

### Between the two

Messages `{ length u32, kind u8, bytes }`, at most 4 MB. 1 hello and version, 2 size, 3 changed
part (packed with the PNG packer), 4 this part is hidden, 5 events, 6 ask for use, 7 the person
took over, 8 clipboard text (only by pressing `Send`), 9 file question, 10 file piece, 11 end with
a reason. An unknown kind ends the session. 10 pictures a second at most; fewer when the line is
slow.

### Companies

By rule (61): the relay's address, a list of helpers whose keys the company signed, so that step 4
shows `Help desk of <company>, checked` in place of a typed name, and
`help from others = yes | no`. **No rule turns off the questions, the frame or the stop.** On a station the question
comes before the start (81).

## Stages

1. **`ssh`** as a service, with its page in Settings.
2. **`remote.rs`,** the frame, the stop, grey windows; both ends in one QEMU.
3. **Seeing, then using,** between two QEMUs on one network.
4. **The relay; files; the list afterwards.**
5. **Companies' helpers.**
6. **People who play the thief:** five try, by telephone and with a script, to get into the
   computers of five beginners who agreed. Change what let them in.

## Done when

- A beginner is helped to change a setting by someone in another house, through a relay.
- In stage 6 nobody becomes administrator, sees a password, or stays after the person pressed Stop.
- `ssh` from Linux, `scp` of 1 GB, and `rsync` work.

## Tests

- `tests/remote.rs`: every message cut and damaged; an invitation used twice, late, with one bit
  changed; a relay that keeps, repeats and changes bytes.
- `help_is_seen_and_can_be_stopped`: two QEMUs; the frame's dots; Escape held; the grey over a
  password window; an event sent to the system's question does nothing.
- `attack`: `REMOTE` from any other program, from `ssh`, with sizes that lie; 1000 invitations.

## Open questions

- Who runs a relay for families? Default: nobody. The helper's own computer with an open port, and
  `docs/INSTALL.md` explains it. If five helpers can't manage that, it is the owner's choice
  whether AXIOM should run one; it would be the first server that sees who talks to whom.
- A helper on Windows or a phone? Default: a page for browsers, after stage 5, served by the relay.

## Documents to write from

- RFC 8446 (TLS 1.3). RFC 6143, for what a protocol of this kind needs. OpenSSH's manual pages.
- The FTC's pages on tech support scams, for the words on the first page.
