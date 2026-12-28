# 81. Computers many people use

**Status:** Not built.
**Needs first:** 47, 49, 50, 51, 52, 53, 60, 61, 63; 58 and 59 for stage 4; 69 and 74 for stage 5; 76 where the network wants a sign-in.
**Needed by:** none.

## Why

A classroom, a library, a front desk, a screen in a waiting room: these computers belong to nobody
who sits at them. 50 has a guest, 61 has rules, 70 has children at home and sends schools to 61.
**No spec says how such a computer starts by itself, forgets one person before the next, keeps to a
few programs, or is set up thirty times.** The word "classroom" appears in no document in `docs/`.

## In scope

- An account that is fresh each time and shows only what it is for.
- One app alone on the screen.
- Setting up a room of them from one file, and running a lesson.

## Out of scope

- Rules, reports and joining: 61. Children at home: 70. A server that people sign in to from many places
  with their own files there: 61's company accounts and 71 come nearest.
- Exams that must stop cheating. AXIOM makes no such claim.
- Watching screens without anyone noticing: never. See Contracts.
- Selling, tickets, printing for coins: apps.

## Design

**One more kind of account, `station`, and nothing else new under it.** It is 50's guest with a
fixed list of apps that may start by itself. A separate "kiosk mode" of the desktop was turned down:
it would need its own answers to every question 50 and 51 have answered.

**Fresh by throwing a layer away, not by cleaning up.** The station's home is a prepared folder
with an empty layer over it (47, 73), and so are `/etc` and `/var`, where services write. At the end
the layers go and the computer restarts. Cleaning would
have to know every place where a program leaves something, and memory has many: the kernel's own,
that of services, pages of files.

**The computer remembers that it was used, not by whom or for what.** The next person must find
nothing. The company must still be able to see that a computer was opened or attacked. So the record
(61) keeps starts, ends and failures of a station, and never names of files, pages or apps used by a
person.

**A teacher may show, hand out and stop. Looking is announced.** Teachers ask to see screens. A
child who is looked at without knowing it learns that computers do that.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/sign-in.rs` | From 50. The kind `station`; starting by itself; the end after a rest |
| `system/kernel/src/mem.rs` | With a station: at start, all memory that isn't in use is overwritten with zeros before the first program |
| `system/kernel/src/tpm.rs` | From 52. The chip's copy without a PIN, for a station |
| `system/kernel/src/desktop.rs` | The station's menu; one app alone; the keys that are off; `Start again` |
| `system/kernel/src/fs.rs` | From 47. The layers over `/etc` and `/var`, laid before the first program |
| `system/kernel/src/exec.rs`, `system/kernel/src/sys.rs` | What may be started on a station; `ACCOUNT` op 11 |
| `system/rules.rs` | From 61. The lines below |
| `system/userland/src/bin/room.rs` | **new**. `/axiom/room`: the teacher's page and the pupils' side |
| `system/services/room.service` | **new**. `on = "no"`; a rule turns it on |
| `src/rules.rs` | From 61. `--rules check` knows the new lines |
| `docs/MANAGING.md` | From 61. A chapter each for classroom, library, front desk, sign on a wall |
| `tests/fleet.rs` | From 61. A room of 30 |

## Contracts

### The account

- `/etc/accounts` (50) gets the kind `station`: no password, never an administrator, can't be
  reached from elsewhere (69), can't use `ask` or `sudo`, and has no keeper that lasts (49).
- Made in Settings, `People > Add > A computer for many people`, or by rule. `ACCOUNT` (`0xA014`) op
  0 names the kind, so that programs can know. **Op 11,** new, only for `/axiom/sign-in` on the
  checked system disk, before op 1 and once in each start (then 1): `{ rest u32 in seconds, flags
  u32, length u32, apps }`, the apps' names with a zero byte after each, at most 4 KB. Flag 1:
  alone, with the first of them. From then on the kernel keeps to it.
- **What it can write to** is its layer over the home, a `/tmp` of its own and a stick.
  `/home/shared` isn't there for it. Answers to questions about permissions (51) lie in the layer.
  Services write no names of files or pages into their logs (63, 74).
- **The system's own files too.** If `/etc/axiom/station` or the company's rules say that this is a
  station, the kernel lays a layer over `/etc` and `/var` before the first program starts. So what
  any service keeps, a network's password, a page waiting to be printed, a log, goes with it, and
  nobody needs a list of services. **One folder is left out, `/var/lib/axiom/keep/`:** the record
  (`AUDIT`), what `/axiom/update` has fetched, the company's newest rules, and the station's own
  key. `/axiom/apps`' list and its numbers (56) are there too; apps themselves lie in `/apps`, which
  has no layer and which a station can't write to. Only the kernel, `/axiom/update`, `/axiom/apps`,
  `/axiom/services` (when each job last ran, 63), `/axiom/manage` and `/axiom/room` write there, each in its own part, and nothing in it may name a
  file, page or app that a person used.
- **To change such a computer,** an administrator chooses `Change this computer` after their password.
  It
  restarts once without layers and without a station, and says so in a yellow frame. The kernel keeps
  that wish in `/var/lib/axiom/keep/change`, which it alone can write, on `ACCOUNT` op 12, only for
  `/axiom/sign-in` after an administrator's password. At the next start it deletes the file first and
  then acts on it, so a power cut can't leave the computer open.
- **Its home:** `/home/.station/<name>/`, prepared by an administrator with `Prepare it`, in a start
  of that kind: it signs in with the folder itself in place of the layer, and the frame says `What
  you do here stays for everyone.`
- **Its end:** `Finish` in the menu, a restart, or no key and no movement for the time in the rule
  (default 5 minutes; while a film or a call plays, 30, or the next person would find it still
  running). It counts from the first key or movement after the start: a station that nobody has
  touched has nothing to forget, and doesn't restart. One minute before, large: `Is someone still
  here? This computer will be made fresh in 60 seconds.` `Yes, I'm here`. Any key counts, and the
  reader (58) says it. This is one of the two questions that go away by themselves (58).
- **At the end:** every program is ended, the layers are thrown away, and **the computer restarts,**
  each time, and memory is overwritten before anything runs. That costs half a minute and is the
  only way that needs no list of who kept what. Going on without a restart may come when
  `the_next_person_finds_nothing` passes without it.
- The layers are on the disk, in the set of files `tries` (40), so that no snapshot has them, under a
  key that is only in memory, made new each time (52). So pulling the plug is as good as an end: what
  is left can't be read, and the next start deletes it before it lays new ones.
- The kept messages (37) outlive a restart. On a station they have no paths and no names of windows.
- **Keeping one's work:** while something was saved, `Finish` asks first: `Take your files with
  you?` To a USB stick, or by the browser. `Delete them`. The five-minute end can't ask, as nobody
  is there, so the welcome picture says it beforehand and `Start` is pressed under it. `by-itself`
  has no such press, so there it stands on a thin line on top: `Nothing you do here is kept.`

### Rules

`name = value`, as in 61, whole and signed; without a company from `/etc/axiom/station` by an
administrator's hand.

| Line | Values | Default |
|---|---|---|
| `station` | `off`, or a name shown on the welcome picture | `off` |
| `station-starts` | `by-itself`, `on-press` | `on-press` |
| `station-apps` | Names from the store, with commas | Brave |
| `station-alone` | One name: that app fills the screen, no taskbar, no menu; it is started again when it ends. A corner has `Finish` and `Aa` | none |
| `station-rest` | Minutes, 1 to 240; 0 is never, only with `station-alone` | 5 |
| `station-pages` | Names of sites Brave may open; done by Brave's own policy file | all |
| `station-hours` | `mon-fri 07:30-18:00`: outside them the screen is off and nobody can start. Someone is still there: the question of 60 seconds, then the end | always |
| `station-sticks` | `yes`, `read-only`, `no`. 61 has a line on sticks too: the stricter of the two holds | `yes` |
| `station-sound` | `yes`, `headphones`, `no` | `yes` |
| `room` | The room's name, for the teacher's page | none |
| `room-teacher` | `NAME:KEY`, the key being the public half (Ed25519), up to 20 with commas. The name is what pupils see | none |
| `room-look` | `yes`, `no`: may a teacher look at a screen | `no` |

- An app that isn't on the list can't be started from anywhere: menu, Files, a link, a download, a
  stick. `This computer is set up for <names>. <name> isn't one of them.` The menu and Files look at
  the list, and the kernel holds to it whoever asks: `exec`, and `mmap` or `mprotect` that make a
  file's pages runnable, answer error 13 unless the file lies on the checked system disk (52) or in
  the folder of a listed app. So neither a copy on a stick nor one handed to the program loader
  starts. `winrun` and `dosrun` read programs as ordinary files, so these two start only for a
  listed app, with a file from its folder. AXIOM's small programs, such as `/bin/sh`, may be started
  by a listed app, not from the menu. **What a listed app can do itself stays possible:** a macro in
  LibreOffice may do all that LibreOffice may. `docs/MANAGING.md` says so where it names apps. The
  terminal is on the list only if named.
- **Alone:** the Windows key, Alt+Tab, Alt+F4, Print Screen and the right button do nothing. The
  lines for accessibility (58) always work, and a corner has `Aa` for them. No rule can take them
  away (61).
- To get out: Control+Alt+Delete, then an administrator's password. That is the only way, and the
  only one `docs/MANAGING.md` names.
- **After each use and after a power cut** a station is back without a hand. For that the chip (52)
  opens the disk without a PIN, which `station` turns on, whatever `station-starts` says, and `rules
  check` says: `Whoever takes this computer away can start it, too.` It opens only a station, and
  nobody's files should be on it. A PC without such a chip asks `Password for this computer:` after
  each use, so somebody who looks after it must be near; Settings says so when a station is made.
  The PC's own setting for coming back on is the firmware's; the chapter says where to look.
- Updates (53): at night outside `station-hours`, or when nobody was there for 30 minutes. A station
  is the one computer that AXIOM may restart by itself (53 says so).

### Languages and people

The welcome picture has the languages the rule names (59) and `Aa`. Chosen for this time only. The
reader (58) starts with its usual key.

### The room

- `/axiom/room` on the teacher's computer lists the computers with the same `room`: free, in use,
  off, offline. How they come together is under "Between the computers". **A teacher is
  known by a key** that is in the teacher's keeper (49); the rule on the pupils' computers has only
  its public half, since everyone may read the rules. Nobody else is listened to.
- What a teacher can do: `Open this page` or file on all; `Hand out` a file; `Collect` what a pupil
  hands in by pressing `Hand in`; `Look at the front` (dims the screens, with the sentence `Your
  teacher would like you to look up.`); `Finish all`.
- **`Look at a screen`:** only with `room-look = yes`. 69 asks the one who is looked at; here that
  question is on the welcome picture, `In this room a teacher can look at your screen. You will see
  it when they do.` with `Start` under it. So a station that starts by itself can't be looked at.
  `REMOTE` (69) gives `/axiom/room` the picture of a station, and neither keys nor mouse. The
  pupil's screen gets 69's red frame and `<teacher> is looking at your screen.` for as long as it
  lasts and 3 seconds more. The pupil has 69's `Stop` and Escape: the look ends, and the teacher
  sees that it was ended. No control, no recording, no list of what was seen. No rule makes it
  silent.
- A pupil can ask for help with a hand in the taskbar; the teacher sees the order in which they did.
- The network fails: each computer goes on as it is. `Look at the front` ends by itself after 10 minutes
  without a word from the teacher.
- Sizes: 40 computers in a room; a file of 100 MB for all goes once over the air to each, at most 4 at a
  time.

### Between the computers

- **A pupil's computer calls the teacher's,** port 48130, never the other way round: 44 lets nobody
  in. The teacher's lets that port in, from its own network, while the page is open. It learns the
  address from the company's server (61), or by mDNS, `_axiom-room._tcp`, as 60 finds printers; the
  teacher's side answers with the room's name. A wrong address does no harm, since the key decides.
- **TLS 1.3 by `rustls`, both sides with a key.** Each shows a certificate it made itself, of which only
  the key counts. The pupil's side goes on only if the key is in `room-teacher`. So nobody can read
  along, and an old request can't be played again: each connection has fresh keys. No early data
  (0-RTT), which could be repeated.
- **Which computer is it?** Each station makes a key at its first start and keeps it in
  `/var/lib/axiom/keep/room/`. The teacher's side takes those that the company's server lists for this
  room (61). Without a server it shows a new one once: `A computer called <name> wants to join <room>.`
  and six words, which stand on that computer's welcome picture too. `Let it in`, `No`.
- **Messages:** `{ length u32, kind u8, contents }`, big end first, texts in UTF-8.

| Kind | From | Contents |
|---|---|---|
| 1 I am here | pupil | State u8 (0 free, 1 in use), then the computer's name. Every 10 seconds; 30 without: `offline` |
| 2 open a page | teacher | The address, `http` or `https` only |
| 3 a file | both: hand out, hand in | Number u32, piece u32, pieces u32, name length u16, name, bytes. Pieces of 1 MB. A name with `/` or a zero byte is refused |
| 4 look at the front | teacher | u8: 1 on, 0 off |
| 5 finish | teacher | Nothing. The pupil gets the question of 60 seconds first |
| 6 look at a screen | teacher | u8: 1 on, 0 off. Refused unless `room-look = yes` |
| 7 a picture | pupil | 69's format |
| 8 the look was ended | pupil | Nothing |
| 9 a hand | pupil | u8: 1 up, 0 down |

- Kind 3 and 7: at most 2 MB in one message; all others 4 KB. Longer, or of an unknown kind: the
  connection ends. Collected files lie in a folder for the lesson, one inside for each computer.

### What is recorded

`AUDIT` (61): station started, ended (by hand, by rest, by restart), a program that didn't end and
was cut off, a wrong administrator password, a stick plugged in, a refused app. **Not** which app,
page or file. 74's list for a station holds the current time only and goes with it. The picture
says: `<company> can see that this computer was used, not what you did.` With a proxy (76), which
sees names of sites: `<company> can see that this computer was used and which sites it reached.` If
it opens traffic, 76's sentence.

## Stages

1. **`station` by hand:** fresh each time, a list of apps, on one computer.
2. **By itself, alone, hours, after a power cut.**
3. **As rules,** a stick with `axiom-join.rules` (61) for a room.
4. **Languages and accessibility** on the welcome picture.
5. **The room:** hand out, collect, look at the front, finish. Then looking, with its frame.
6. **A real school and a real library** for a term. What the teacher, the pupils and the person who
   looks after them each say.

## Done when

- After any use, the disk and memory of a station hold no byte of a marked text that a person typed,
  saved, printed or opened. Also after pulling the plug.
- Thirty virtual computers are a room within one hour, from one file and one stick, by someone who has
  read only `docs/MANAGING.md`.
- A class of 12-year-olds has an hour to get out of a station with one app alone. Nobody does; or it is
  mended and tried again.

## Tests

- `the_next_person_finds_nothing`: a marked text in a file, the clipboard, a Brave form, a print
  job, the name of a Wi-Fi network; then an end of each kind; then the memory is searched, and the
  disk **as it is after unlocking with the disk's own key**, every block, free ones too, with
  `/var`, names of files and snapshots. Searching the locked disk would find nothing even if all had
  stayed. The same search during the use, with the layers' key as well, must find the text, or it
  proves nothing.
- `an_unused_station_stays_still`: `by-itself`, an hour without a key: no restart. With an update
  waiting: exactly one.
- `a_station_always_ends`: a program that holds a file and ignores being ended; a film that plays
  for ever.
- `only_what_is_on_the_list_starts`: from each place named above, a renamed copy on a stick, the
  same through the program loader, a Windows program from a stick, and a library from a stick loaded
  by a listed app.
- `alone_means_alone`: every key with every modifier, through QEMU; the app's own file box and "open
  with".
- `tests/fleet.rs`: 30 stations, a file to all, the teacher's computer pulled out in the middle.
- `attack`: asking for the administrator from a station; `/axiom/room` with a wrong key, with the
  public one, everything one connection said played into another, a computer that isn't let in, a
  file named `../x`, `ACCOUNT` op 11 and 12 from a program, op 11 twice, writing `keep/change` by
  hand, a name of 4 GB and 30,000 computers in one room.

## Open questions

- Several people at one PC with several screens? Default: no. It halves the cost of a room, and doubles
  what can break.
- Pupils with accounts of their own on any computer of the room? Default: 61's company accounts; their
  files are where the school keeps them, through the browser. Look again after stage 6.
- May a school see which pages were open? Default: not from AXIOM. Its proxy can (76), and that is
  shown.

## Documents to write from

- Brave's and Chromium's list of policies, for `station-pages`.
- The UK's Information Commissioner, "Age appropriate design code", and UNICEF's papers on watching
  children in schools: **not read yet**; read before stage 5.
- EN 301 549, the chapters on closed functions, for a screen where one app is alone.
