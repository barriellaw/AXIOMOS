# 78. Is this computer all right?

**Status:** Not built.
**Needs first:** 52, 53, 54, 57, 74; 39, 40, 44, 56 and 69 for their lines; 49 for names of passwords;
50 for `ACCOUNT`; 51 and 63 for what runs by itself. A line whose spec isn't built is `unknown`.
**Needed by:** none.

## Why

Six specs can each say that something is wrong: the disk (39), encryption (52), updates (53), backup
(54), apps (56), what changed (74). Each speaks for itself, when it notices. **Nobody answers the
question a person really has: is it all right?** Someone who isn't a techie either worries or doesn't
look.

It is worse for somebody who has just told a caller their password, or opened a file they shouldn't
have. They need to know what to do first, in the next five minutes, on a computer they no longer trust.
69 stops such a caller while they are at it. Nothing helps afterwards.

## In scope

- One page that answers the question, with one button for each thing that isn't right.
- A path for "I think something bad happened", from the first minute to the last.

## Out of scope

- A scanner that looks for known harmful programs. See Design.
- The checks themselves: the specs named above. This one reads their answers.
- A company's view of its computers: 61. Stopping a caller while they call: 69.
- Getting money or an online account back. The page says whom to ask.

## Design

**The page has no knowledge of its own.** Each line is asked of the part that knows, at the moment the
page is opened. A second set of checks would sooner or later say something else than the first.

**No score.** 82 out of 100 is made up, can't be acted on, and frightens. It says what is wrong,
what may happen, and has a button.

**`All right` is said only of what was looked at, with the words `AXIOM looked at:` above it.**
Whether a clever attacker is in the computer can't be seen from inside it, and the page says so
where it matters.

**It never comes by itself.** Things that can't wait have their own message (57 lets only battery,
disk and security interrupt). A page that calls for attention each week is soon ignored.

**No virus scanner.** It would need every permission there is, would know only yesterday's programs, and
its makers' mistakes have opened many computers. AXIOM's answer is that apps can reach little (51), come
from a checked place (56) and can be tried first (73). Someone who must have one by contract installs it
as an app, once it exists for Linux and runs here.

**After something bad, do first what stops the loss, then what can wait.** Passwords are changed from
another device: a program that reads keys would read the new ones.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/care/main.rs` | **new**. `/axiom/care`: the page, the path, the command. With spec 35's kit |
| `system/userland/src/bin/care/lines.rs` | **new**. From answers to lines: order, words, at most seven. No system calls, so `tests/care.rs` can include it |
| `system/kernel/src/desktop.rs` | `Is this computer all right?` in the menu and in search (57); `Go offline` in the network's button |
| `system/kernel/src/net/mod.rs` | The switch "offline", below |
| `system/kernel/src/sys.rs` | `ACCOUNT` ops 7 to 9 |
| `system/userland/src/bin/backup.rs` | From 54. Answers "newest copy before a time" |
| `system/help/` | From 57. A page for each line and for the path; it can be printed beforehand |
| `tests/care.rs` | **new**. |

## Contracts

### The lines

Asked in this order; the page shows what isn't right first, then the rest folded up.

| Asked | Of | Not right when | Button |
|---|---|---|---|
| The disk | 39, 74 | It says it is wearing out (39), or a file couldn't be read in the last 30 days (40 puts that in 74's list, kind `trouble`) | `Copy my files now` |
| Copies of your files | 54 | None ever; or none for 7 days, as in 54's own message | `Set up a backup`, `Back up now` |
| AXIOM itself | 53 | An update is ready for more than 7 days; no news for 30; support ends (62) | `Restart and update`, `Look now` |
| Your apps | 56 | One is known to be harmful; updates failed for 14 days | `Remove it`, `Try again` |
| The lock | 50, 52 | No password; the disk isn't encrypted; the check at start is off | `Set a password`, `Encrypt`, `Look at it` |
| Who can get in | 69, 44 | Someone may reach this computer from elsewhere (69); a rule of 44's lets connections in on a public network | `Look at it` |
| Runs by itself | 51, 63 | An app, or a service somebody added (`services add`), starts by itself or stays, and nobody has pressed `I know it` for that app yet. Not for those that came with AXIOM. No time takes it away: waiting would be a way to hide | `Look at it` |

- Each line is a sentence on what is, and one on why it matters:
  `Your files aren't copied anywhere. If this disk breaks, they are gone.`
- On top, one of four:
  - `AXIOM looked at 7 things, and they are all right.`
  - `One thing needs you.` or `<n> things need you.`
  - `AXIOM looked at 7 things. 6 are all right, 1 is your choice.`
  - `AXIOM couldn't look at everything.` with which, if a part didn't answer within 3 seconds and
    nothing else is wrong. If something is, that comes first and this under it. **A
    silence is never counted as all right.**
- Beneath: `Looked at just now.`, `Look again`, `I think something bad happened`, and `More`, which
  has all answers word for word, for techies.
- **`That is how I want it`** on a line for things that are a choice (no encryption, reached from
  elsewhere). It is then folded under `Your choices`, with the date, never hidden, and counts as
  looked at. Not for the disk or a
  harmful app. **Neither this nor `I know it` can be pressed from afar** (69), or a helper could
  wave their own way in through.
- Each button leads to the place where the thing is done, and back to the page, which looks again. The
  page itself changes nothing.
- On a company's computer (61) what a rule decides is marked `Set by <company>.`, without a button.
- `care` in the terminal prints the same as text; `care --plain`:
  `name<TAB>ok|not|unknown|chosen<TAB>words`. Answer 0 when all is right or chosen, 1 when not, also
  if something else couldn't be asked, 2 when nothing is wrong but something couldn't be asked.
- **Nothing is sent.** Kept on this computer: the choices with their dates, and for 7 days how far
  the path was gone.
- It may ask what others may not: `ALLOW` op 2 (51) and, after the person's password, the names in
  the keeper (49) are open to `/axiom/care`, known by its place on the checked system disk as
  Settings is. It can change neither.

### "I think something bad happened"

First page, before any question: `Turn off the network now?` `Yes, go offline`, `No, stay online`.
Under it:
`This stops anyone who is in it from outside. Your files stay where they are.`

- **Offline** is a state of the kernel's own, not a setting: nothing goes out, nothing comes in,
  whichever card or cable; ways to this computer from elsewhere (69) end at once. Only the person
  turns it on again, from the taskbar or here, by a press in a window that the kernel draws.
  `ACCOUNT` (`0xA014`, 50), only for `/axiom/care`: op 7 goes offline at once; op 8 makes the kernel
  ask `Go online again?`, op 9, with `{ address[16], port u16, length u16, name }`, `Let only the
  backup to <name> through?`. Each answers 0 for yes, 1 for no. **No call answers the question or
  goes online without it.** After op 9 only `/axiom/backup` reaches that address, and AXIOM itself
  what is needed to find it: DHCP, ARP and the look-up of that one name. It ends when
  `/axiom/backup` ends, after 12 hours, or at a restart. **Offline survives a restart:** a byte in
  53's record on the start partition, written by the kernel alone and read before any card is
  started. Started from a CD there is no such record: then it lasts until the restart, and the
  window says so. It isn't a line in the settings, since a person's own settings go before the
  computer's (72) and a program could write one. Programs on this computer still reach each other
  through `127.0.0.1`. The taskbar shows `Offline` until then. The company's rules (61) can't refuse
  it: a lost connection must be possible for anyone.

Then: `What happened?` One press:

| Choice | What follows, in this order |
|---|---|
| `Someone called me, or was in my computer` | End all ways in (69). What changed since: 74's list from an hour before the time the person picks. Passwords. Bank |
| `I opened or installed something` | Which: the newest apps, downloads and tries on top. `Stop and remove it` (56). What 74 knows of it: names it reached, permissions, that it starts by itself; `Undo` where 74 has one. Its changes to files aren't known unless it ran in a try (73): the page says so, and offers the next choice. Passwords, if it ran outside a try (73) or had `input`, `screen` or `files` |
| `My files are changed or gone` | **First keep what is good:** no snapshot goes any more (40, op 4), and backups pause. **Then stop what does it:** everything stands still ("Holding", below), and what wrote most in the last hour is on top (74, op 6), each with `Stop and remove it` or `Let it go on`. Then bring back: this computer's own snapshots first (40), as they need no disk and no network; then an outside disk; then, if the copy is on the network, `Let only the backup through`: offline stays, but for 54's program and its one address. The newest copy **before** many files changed at once (54): before the first hour in which a third of them did; the person can pick another time. Bring back beside the present ones, never over them. That needs room: too little, and it says how much, and offers an outside disk. **It never makes room by letting a snapshot go** |
| `Someone knows my password` | This one: change it now. Others: the list for another device |
| `The computer was lost or stolen` | Shown from the printed page and on another AXIOM: what 52 protects and what it doesn't, the accounts to close first |
| `I don't know. It behaves oddly` | 74's question about the day; then 74's lines of kind `trouble`, crashes among them; then the page above |

- **Holding:** `ACCOUNT` op 10, `{ on u32, app u32 }`, only for `/axiom/care`. With 1 and app 0
  every program stands still (the function behind 99's op 5), and new ones too, but for a list in the kernel: what draws the
  desktop, `care`, `backup`, `happened`, `services`, `sign-in`, the reader (58). **What was started
  in Terminal is held as well,** though 51 counts it as Terminal. With 0 the kernel asks `Let <app>
  go on?`, for app 0 `Let all go on?`. It is kept beside the offline byte, so a restart frees
  nothing; the taskbar shows `Apps are held` with the same question. Programs aren't told, and
  nothing in them is lost.
- **Passwords:** `Change these from your phone or another computer, not from this one.` A list to write
  down or print, in this order: mail, bank, then others the keeper (49, 67) has names for: **names only,
  never the passwords.** `This one` for the account on this computer.
- **Starting afresh:** for anyone who ran something as administrator, or isn't sure: `AXIOM can't
  know everything a program did with an administrator's rights. The sure way is to reset this
  computer and bring your files back.` That leads to 54's `Start afresh, keep my files`, after a
  copy. Apps aren't brought back by themselves, **and neither is anything in 51's list "What runs
  later, or lets someone in"**: `.bashrc`, what starts at sign-in, `~/.ssh`. It is put into a folder
  `Set aside`, or the reset would bring back what it was meant to end.
- After each step a line in 74, kind `system`, not `trouble`, or the path would find its own steps as
  signs of something bad; so that a helper (69) or the help desk sees what was
  done. The path can be left and gone on with for 7 days.
- At the end, only what is true: `These things were done: … AXIOM can't tell you that nobody is in
  this computer. If you ran something as administrator, reset it.` **Never `Your computer is
  clean`.** Files changed slowly, a few each day, aren't noticed by 54's rule of a third in an hour;
  the help page says so, and that yearly copies are kept for that.
- It never asks for a password on its first page, and never offers a number to call but the company's
  (61): people who pretend to help are often the cause.
- Bank and police: one sentence each, with no names of offices, as these differ by country:
  `Call your bank on the number on your card, not one somebody gave you.`

## Stages

1. **`care` in the terminal.** A part that doesn't answer is `unknown`.
2. **The page.**
3. **Offline.** Useful alone.
4. **`My files are changed or gone`,** with a program that scrambles files.
5. **The other choices.**
6. **Five people** who aren't techies play each case, on paper first. Then change the words.

## Done when

- For each line: break that one thing; the page names it, its button leads to the cure, and the line is
  gone afterwards.
- With a program that scrambles a home folder: five beginners get all files back with the page alone. At
  least four within 30 minutes.
- None of them says afterwards that AXIOM promised the computer was clean.

## Tests

- `tests/care.rs`: every mixture of answers gives at most seven lines, in order; no answer is never
  `ok`.
- `offline_means_offline`: every card in QEMU's network is watched. After the switch no frame
  leaves, not even AXIOM's own, also after a restart.
- `scrambled_files_come_back`: a folder of 1000 files is written over; the path brings back all, and the
  scrambled ones are still there beside them. Again with one that was started in Terminal, with one that
  has ended before the path is opened, with one that fills the disk, and with a restart in the middle.
- `attack`: turning the network on again from a program, also as administrator, by the settings of
  the person and of the computer, and by the start partition, raw and as files, also while
  `/axiom/update` installs; ops 7 to 10 from another program; the page's window covered or pressed
  by a program (51).

## Open questions


- Say it once a month, `Everything is all right`? Default: no. See Design.
- May a helper (69) see the page? Default: yes, like any window, while they are let in. Ending their
  way in is the first step of the first choice.
- Whose advice is this? Default: Australia's cyber agency, which says disconnect first and then change
  passwords. Changing them from another device: only from a company's page so far; look for an official
  source before stage 5.

## Documents to write from

- cyber.gov.au, "So you think you have been hacked", and consumer.ftc.gov on hacked accounts. Seen as
  summaries on 2026-12-26; read them before writing the words.
- NIST SP 800-61, revision 3, for the order of steps.
- GOV.UK Service Manual on writing for people under stress: **not confirmed** that there is such a page.
