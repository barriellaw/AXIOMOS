# 61. Managing many computers

**Status:** Not built.
**Needs first:** 50, 51, 52, 53, 56; 63 to run `/axiom/manage`; 69 for a help desk.
**Needed by:** 81; 76, 77 and 79 for their rules.

## Why

A company with 500 people can't sit down at each computer. It must know what is on them, set rules,
take one back that was stolen, and show an auditor who did what. AXIOM has nothing of this, and
`docs/STATUS.md` has no record that a second person ever used it.

## In scope

- Rules for many computers from one place, and what each computer reports back.
- Setting up a new computer without touching it much.
- Signing in with the company's accounts.
- A record of what happened that can't be quietly changed.
- VPN, company certificates, remote lock and erase.
- Proof, not only a report, of which AXIOM a computer started.

## Out of scope

- A server by us that companies must use. Joining Windows' Active Directory as Windows does.
  Watching what people type or see: AXIOM doesn't offer it. A teacher's look at a station,
  told before and shown while it lasts: 81.
- Phones. Help desks that see the screen: 69.

## Design

**Rules are a signed file, and the server is any place that can hand out a file.** The same rule
file works from a stick, a web server, or a full management service. A company that wants a service
can build or buy one that speaks the documented form.

**The person can always see it.** `Settings > This computer is managed by <company>` lists each
rule and what is reported, in plain words. A hidden rule isn't possible.

**Own computers and company computers are different.** On a person's own computer a company gets an
account with its own apps and files, and can erase that and nothing else.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/manage.rs` | **new**. `/axiom/manage`: joins, fetches rules, applies them, reports |
| `system/rules.rs` | **new**. The form of the rules; shared with `src/` |
| `src/rules.rs` | **new**. `cargo run -- --rules FILE`: checks and signs |
| `system/kernel/src/audit.rs` | **new**. The record |
| `system/kernel/src/sys.rs` | `0xA01E` `AUDIT` |
| `system/kernel/src/net/wireguard.rs` | **new**. VPN |
| `system/userland/src/bin/sign-in.rs` | Company accounts |
| `docs/MANAGING.md` | **new**. For administrators: every rule, every report, the server's side |
| `tests/fleet.rs` | **new**. Fifty small QEMUs, or fewer where memory is short |

## Contracts

- **Joining:** at set-up or in Settings with a code from the company: address, name and the key its
  rules are signed with, shown as six words to compare. Needs the administrator. Leaving takes away
  the company's account, rules and certificates. A computer that the company owns can be marked so
  by its serial number on the company's list; then it can't leave.
- **Rules** (signed, 49, purpose 4), a text file with one `name = value` a line, a number that only
  rises, and a date. At first: least password length; time to lock; encryption must be on; apps
  allowed, refused, installed; each permission (51) fixed or left; updates: at once, or held up to
  30 days (security fixes at most 7); USB sticks: yes, reading only, no; firewall rules; networks;
  certificates; VPN; Brave's own policies file; `ptrace`; whether another list of keys may be put in
  (82); proxy, networks and inside names (76); fingers allowed or not, never demanded, and cards
  (77); backup place; the message at sign-in.
- **Where they lie:** the newest rules in `/var/lib/axiom/keep/rules/`, the record below in
  `/var/lib/axiom/keep/audit/`. A station (81) throws away all else in `/var` after each use.
- **What can't be a rule:** hiding from the person, reading their files or keys, turning off
  updates for good, taking away accessibility, hiding that opened traffic can be read (76), refusing
  `Go offline` (78), looking at a screen without a frame (69, 81). Lines for a station and a room: 81.
- An unknown rule: the rest applies, and the report says which wasn't understood.
- **The computer asks** the server each hour and at start; the server can't reach in. A lock or
  erase therefore takes effect when the computer is next online; `docs/MANAGING.md` says that. A
  computer that hasn't been able to ask for a time the company sets (at least 7 days) locks itself,
  if that rule is on.
- **Report:** name, model, version of AXIOM and of apps, encryption, rules applied, last backup,
  free space, problems with the disk; in a room, the public half of the station's key and its
  address (81). Not: files, pages visited, times of
  use, place. Settings shows the last one word for word.
- **For a room (81)** the server gives a teacher's computer, known by its key in `room-teacher`, the
  stations' keys and addresses, and gives the stations the teacher's address.
- **Lock:** `This computer was locked by <company>. Call <number>.` **Erase:** deletes the fingers
  in the reader (77), wipes the key slots (52), then says it did, once.
- **Company accounts:** OpenID Connect in a window with only that page, with whatever second step
  the company uses. Afterwards a password for this computer, so that it works offline, for as long
  as the rule allows. Which groups are administrators is a rule. LDAP and Kerberos: only if a first
  customer needs them.
- **The record:** who signed in or failed to, became administrator, installed or removed, changed a
  rule, a permission or the clock, plugged in a disk, and each start and update. One line each:
  number, time, who, app, what, result, and the sum of the line before. `AUDIT(op, buf, len)`
  (`0xA01E`): 0 read (needs `admin`), 1 add (only AXIOM's services), 2 wait for more. Kept 90 days
  or 1 GB, sent on if a rule says where (syslog over TLS, RFC 5425). **Full disk:** the oldest go,
  and that is itself a line.
- **VPN:** WireGuard. All traffic or some; if it must be on, nothing leaves beside it. Older kinds
  as apps.
- **Proof of what is running.** A report is written by the computer it is about; a changed AXIOM
  would write a good one. The security chip (52) keeps sums of the firmware, loader and kernel that
  started, and signs them:
  - The server sends 32 random bytes; the answer is the chip's signed statement (`TPM2_Quote`) with
    those bytes in it, over the registers spec 52 fills, and the list of what was measured.
  - The key that signs was made in the chip at joining. The maker's certificate is for another key,
    the chip's endorsement key, which can't sign. So at joining the server checks that certificate
    and then uses `TPM2_MakeCredential` and `TPM2_ActivateCredential` to learn that the signing key
    is in the same chip. **Without that step a key made in software would pass.** For a chip
    without one the server shows `chip not vouched for`.
  - Right values for each release are in it, signed: `measures.json` (62). Firmware differs from PC
    to PC, so the server keeps what each PC said first and shows a change; it isn't an alarm by
    itself.
  - The server shows `started AXIOM 27.03.2, checked`, `couldn't be checked: <why>` or
    `started something else`. **It proves what was started, not that nothing went wrong since.**
  - Only for computers the company owns, unless the person agrees, and never to anyone else: the
    chip's key would tell computers apart. Settings shows it.
- **Many at once:** a stick with a rule file named `axiom-join.rules` answers set-up's questions,
  except the person's own password. The whole takes less than 15 minutes and two key presses.

## Stages

1. **The record,** useful to techies at home too.
2. **Rules from a file:** `manage apply FILE`, all of them, shown in Settings.
3. **Joining, asking each hour, reporting,** with a small example server of 300 lines in `src/`.
4. **Set-up from a stick.**
5. **Company accounts.**
6. **WireGuard, certificates, lock and erase.**
7. **A practice company:** 10 real people, 4 weeks. Their help desk uses 69, stage 5.
8. **Proof of what is running,** with `swtpm` first.

## Done when

- Gate 3's checks: 50 virtual computers take a new rule, an app and an update within two hours, and
  one of them is locked and erased.
- A line changed, removed or added in the record is found by `manage check-record`.
- A company's administrator who has never seen AXIOM does all this from `docs/MANAGING.md`.

## Tests

- `tests/fleet.rs`; `every_rule_does_something`: each rule on, off, and undone.
- A server that lies, repeats an old rule file, sends one for another company, or never ends its
  answer.
- `attack`: an app or an ordinary person that changes rules, leaves, writes to the record, or stops
  `/axiom/manage`.
- WireGuard against this computer's Linux.
- A proof with old random bytes, from another computer's chip, with one register changed, and one
  for a kernel with one byte changed: each is refused, with its reason.

## Open questions

- Existing management products? Default: none at first; the form is documented, and the first
  company that asks decides which comes first.
- Is 90 days of record right everywhere? Default: a rule changes it; some laws ask for more and
  some for less.

## Documents to write from

- OpenID Connect Core 1.0; RFC 8628 (signing in with a code), 5424, 5425.
- TCG "TPM 2.0 Library", on `TPM2_Quote`; RFC 9334 (the words and roles of such proofs).
- The WireGuard paper (Donenfeld, 2017) and protocol page, wireguard.com.
- CIS Controls v8 and NIST SP 800-92, for what companies are asked about records.
- Chromium's list of enterprise policies, for Brave's.
