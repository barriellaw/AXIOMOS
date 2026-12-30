# 50. Accounts, sign-in and screen lock

**Status:** Not built.
**Needs first:** 40, 49.
**Needed by:** 51, 52, 55, 61, 67, 69, 70, 73, 77, 81.

## Why

Every program in AXIOM is user 0. Run inside AXIOM on 2026-12-26: a file with mode 000 opens;
`setuid(1000)` answers 0 and the user stays 0; `chown` answers 0 and the owner stays 0. So a
service that gives up its rights to be safe is told that it has, and hasn't. Anyone who sits down
at the computer has everything.

## In scope

- People with accounts, each with files of their own; an administrator and ordinary people; a
  guest.
- Rights enforced for files, programs and sockets, as Linux programs expect.
- Signing in and out, locking the screen, switching between people.

## Out of scope

- What an app may do inside one person's account: 51. Encrypting each person's files: 52. Company
  accounts: 61. A child's account, which adds the kind `child`: 70. Security keys: 67. Fingerprints
  and cards: 77. The kind `station`, for computers many people use: 81.
- Access lists beyond owner, group and others.

## Design

**The kernel knows numbers, a program knows people.** The kernel checks user and group numbers.
`/axiom/sign-in` knows names and passwords and tells the kernel, once, which number a session has.

**Nobody works as the administrator.** The first account may *become* it for one task, by typing
the password in a window only the system can draw. An account that is always the administrator was
turned down: it is how one bad download takes a whole computer.

**No setuid files.** A file that gives its rights to whoever starts it is a classic hole. `sudo`
in the terminal is AXIOM's own and asks `/axiom/sign-in`.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/task.rs` | `Proc` gets real, effective and saved user and group, and groups, which `getgroups` (115) then tells |
| `system/kernel/src/fs.rs` | One function, `may(node, who, what)`, asked by `resolve`, `create` and everything that changes a name |
| `system/kernel/src/sys.rs` | `prctl` (46, stage 1): a change of user takes back 1 and sets 4 to 0, 4 hides `/proc/N` from other users, 8, 23, 24, 28 and 47 get a meaning; 102, 104 to 108, 113 to 120 and 90 to 95 become real; `kill`, `ptrace` and `/proc/N` check; `0xA014` `ACCOUNT` |
| `system/kernel/src/sock.rs` | Rights on a socket's name; who is at the other end (`SO_PEERCRED`) tells the truth |
| `system/kernel/src/desktop.rs` | One desktop for each session; the lock; the system's own question window |
| `system/userland/src/bin/sign-in.rs` | **new**. Accounts, passwords, the welcome screen's work |
| `system/userland/src/bin/shell.rs` | `sudo`, `whoami`, `passwd` |

## Contracts

- Numbers: 0 the system, 1 to 999 services, 1000 and up people, 65534 nobody. Each person has a
  group of their own number. `/etc/passwd` and `/etc/group` are written for programs to read; they
  hold no secrets.
- `/etc/accounts` (mode 600, user 0): name, number, full name, kind (`person`, `administrator`,
  `guest`), and the password as Argon2id with at least 64 MB, 3 rounds and its own 16-byte salt.
- **Passwords:** at least 8 characters, no rules about signs, a warning for the 10,000 commonest.
  A PIN of 6 or more digits works only for unlocking, only with 52's security chip, and only 5
  times.
- **Wrong password:** `That isn't the right password.` After 5: a wait of 30 seconds, doubling up
  to 15 minutes. It never says whether the name exists.
- `ACCOUNT(op, buf, len)` (`0xA014`), only for user 0 except op 0: 0 who am I, which kind of account
  and which session, 1 start a session for a number, 2 lock, 3 unlock, 4 end, 5 ask for the
  administrator (draws the question), 6 ask for a card's PIN (77; only for `/axiom/cards`), 7 to 10
  offline, back, and holding programs (78; only for `/axiom/care`), 11 what a station may start (81;
  only for `/axiom/sign-in`), 12 start once to change a station (81, the same). 6 to 12 go by the
  program on the checked system disk (52), whoever its user is. 2 and 3 say how it was locked and
  unlocked (77).
- **Rights checked** as in `man 7 path_resolution`: search on each folder, the sticky bit, owner
  for `chmod`, 0 for `chown`. Error 13 or 1, as Linux. User 0 may do all, inside its room (46).
- **`setuid` and its kin** change what they say or answer 1. After giving up rights there is no
  way back.
- Home folders are mode 700. `/home/shared` is for all. `/home/fonts` (spec 30) then belongs to one person: `/home/shared/fonts` takes its place for all, in `typefaces.rs` and in `src/image.rs`.
- **The question window** dims everything, is drawn by the kernel, takes keys before any program,
  and shows the name of the program that asks and what for: `<program> wants to <change the
  clock>. This needs an administrator.` The person's picture, which programs never get to read,
  shows that it is real.
- **Lock:** after 5 minutes on battery or 10 on the charger, on sleep, or with the Windows key and
  L. The screen shows time, name and field, nothing of the windows or of notices' text. Sound goes
  on. **If the lock itself crashes, the screen stays locked.**
- Keys typed while locked reach nothing else. A USB keyboard plugged in while locked can type a
  password and nothing more.
- **Guest:** files in memory, gone on signing out, no administrator.

## Stages

1. **Honest `setuid` and `chown`** for programs started as 0. Owners are stored (40) and shown.
2. **Checks on files,** then on sockets, signals and `/proc`.
3. **Accounts, `sudo`,** sign-in in the terminal.
4. **The welcome screen, the lock and the question window.**
5. **Several people at once:** switch without closing anything.
6. **Files AXIOM already has:** everything in `/home` goes to the first account, by a question at
   the first start.

## Done when

- Two people on one computer: neither can read, list, change or see the programs of the other.
- `dbus-daemon`, `sshd` and `postgres` start, give up their rights and are what they say in `ps`.
- The lock holds through 1000 rounds of closing, waking, plugging and pressing everything.

## Tests

- `rights`: a program that makes every kind of file with every mode and tries every call from
  three users; compared with this computer's Linux, line by line.
- `locked_is_locked`: random keys and mouse for a minute at a locked screen; no window behind it
  hears one.
- `attack`, run as user 1000: read `/etc/accounts`, become 0, signal the other person's programs,
  open their sockets, look through `/proc`, follow links in `/tmp` made to trick user 0 (links in
  sticky folders are followed only by their owner).

## Open questions

- One account and no password for someone alone at home? Default: a password is asked for at
  set-up; leaving it empty is allowed after a warning, and then the disk isn't encrypted either.
- Forgotten password? Default: the recovery key of spec 52. Without it the files can't be read by
  anyone, and set-up says so.

## Documents to write from

- `man 7 credentials`, `man 7 path_resolution`, `man 7 capabilities`, `man 2 setresuid`.
- RFC 9106 (Argon2). NIST SP 800-63B, section on passwords.
