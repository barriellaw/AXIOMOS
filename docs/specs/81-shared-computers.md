# 81. Computers many people use

**Status:** Not built.
**Needs first:** 50, 51, 53, 61; 59 and 58 for stage 4; 76 where the network wants a sign-in.
**Needed by:** none.

## Why

A classroom, a library, a front desk, a screen in a waiting room: these computers belong to nobody who
sits at them. 50 has a guest, 61 has rules, 70 has children at home and sends schools to 61. **No spec says
how such a computer starts by itself, forgets one person before the next, keeps to a few programs, or is
set up thirty times.** The word "classroom" appears in no document in `docs/`.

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

**One more kind of account, `station`, and nothing else new under it.** It is 50's guest with a fixed list
of apps that may start by itself. A separate "kiosk mode" of the desktop was turned down: it would need its
own answers to every question 50 and 51 have answered.

**Fresh by throwing a layer away, not by cleaning up.** The station's home is a prepared folder with an
empty layer over it (47, 73). At the end the layer goes. Cleaning would have to know every place where a
program leaves something.

**The computer remembers that it was used, not by whom or for what.** The next person must find nothing. The
company must still be able to see that a computer was opened or attacked. So the record (61) keeps
starts, ends and failures of a station, and never names of files, pages or apps used by a person.

**A teacher may show, hand out and stop. Looking is announced.** Teachers ask to see screens. A child who
is looked at without knowing it learns that computers do that.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/sign-in.rs` | From 50. The kind `station`; starting by itself; the end after a rest |
| `system/kernel/src/mem.rs` | `alloc_frame`'s other half overwrites pages given back by a station's programs |
| `system/kernel/src/desktop.rs` | The station's menu; one app alone; the keys that are off; `Start again` |
| `system/rules.rs` | From 61. The lines below |
| `system/userland/src/bin/room.rs` | **new**. `/axiom/room`: the teacher's page and the pupils' side |
| `system/services/room.service` | **new**. `on = "no"`; a rule turns it on |
| `src/rules.rs` | From 61. `--rules check` knows the new lines |
| `docs/MANAGING.md` | From 61. A chapter each for classroom, library, front desk, sign on a wall |
| `tests/fleet.rs` | From 61. A room of 30 |

## Contracts

### The account

- `/etc/accounts` (50) gets the kind `station`: no password, never an administrator, can't be reached from
  elsewhere (69), can't use `ask` or `sudo`, and has no keeper that lasts (49).
- Made in Settings, `People > Add > A computer for many people`, or by rule. `ACCOUNT` (`0xA014`) op 0
  names the kind, so that programs can know; no operation is new.
- **Its home:** `/home/.station/<name>/`, prepared by an administrator with `Prepare it`: that signs in with
  the layer turned into the folder itself, in a yellow frame that says `What you do here stays for everyone.`
- **Its end:** `Finish` in the menu, a restart, or no key and no movement for the time in the rule (default
  5 minutes; with a film or a call playing, not). One minute before, large:
  `Is someone still here? This computer will be made fresh in 60 seconds.` `Yes, I'm here`.
- **At the end, in this order:** every program is ended; layer, memory files, clipboard, notices, printed
  pages still waiting, and Wi-Fi networks joined meanwhile are gone; then the welcome picture. Memory the station's
  programs had is overwritten with zeros before anyone else gets it, and at the latest now. If any of
  that fails, the computer restarts instead of going on: **nobody may sit down at a half-cleaned one.**
- The layer is on the disk under a key that is only in memory, made new each time (52). Power off is as
  good as an end.
- **Keeping one's work:** while something was saved, `Finish` asks first: `Take your files with you?` To a
  USB stick, or by the browser. `Delete them`. The five-minute end doesn't ask, and the welcome picture
  says so beforehand: `Nothing you do here is kept.`

### Rules

`name = value`, as in 61, whole and signed; without a company from `/etc/axiom/station` by an
administrator's hand.

| Line | Values | Default |
|---|---|---|
| `station` | `off`, or a name shown on the welcome picture | `off` |
| `station-starts` | `by-itself`, `on-press` | `on-press` |
| `station-apps` | Names from the store, with commas | Brave |
| `station-alone` | One name: that app fills the screen, no taskbar, no menu; it is started again when it ends | none |
| `station-rest` | Minutes, 1 to 240; 0 is never, only with `station-alone` | 5 |
| `station-pages` | Names of sites Brave may open; done by Brave's own policy file | all |
| `station-hours` | `mon-fri 07:30-18:00`: outside them the screen is off and nobody can start | always |
| `station-sticks` | `yes`, `read-only`, `no` | `yes` |
| `station-sound` | `yes`, `headphones`, `no` | `yes` |
| `room` | The room's name, for the teacher's page | none |

- An app that isn't on the list can't be started from anywhere: menu, Files, a link, a download, a stick.
  `This computer is set up for <names>. <name> isn't one of them.` The terminal is on the list only if
  named.
- **Alone:** the Windows key, Alt+Tab, Alt+F4, Print Screen and the right button do nothing. The lines for
  accessibility (58) always work, and a corner has `Aa` for them. No rule can take them away (61).
- To get out: Control+Alt+Delete, then an administrator's password. That is the only way, and the only one
  `docs/MANAGING.md` names.
- **After a power cut** a station that starts by itself is back without a hand. The PC's own setting for
  coming back on is the firmware's; the chapter says where to look.
- Updates (53): at night outside `station-hours`, or when nobody was there for 30 minutes. This is the one
  computer that AXIOM may restart by itself, because nobody is signed in to lose anything.

### Languages and people

The welcome picture has the languages the rule names (59) and `Aa`. Chosen for this time only. The reader
(58) starts with its usual key.

### The room

- `/axiom/room` on the teacher's computer lists the computers with the same `room`: free, in use, off,
  offline. Found through the company's server (61), or on the local network by a key in the rule. Nobody
  without that key is listened to.
- What a teacher can do: `Open this page` or file on all; `Hand out` a file; `Collect` what a pupil hands
  in by pressing `Hand in`; `Look at the front` (dims the screens, with the sentence
  `Your teacher would like you to look up.`); `Finish all`.
- **`Look at a screen`:** only if the rule allows it. The pupil's screen gets 69's red frame and
  `<teacher> is looking at your screen.` for as long as it lasts and 3 seconds more. No control, no
  recording, no list of what was seen. No rule makes it silent.
- A pupil can ask for help with a hand in the taskbar; the teacher sees the order in which they did.
- The network fails: each computer goes on as it is. `Look at the front` ends by itself after 10 minutes
  without a word from the teacher.
- Sizes: 40 computers in a room; a file of 100 MB for all goes once over the air to each, at most 4 at a
  time.

### What is recorded

`AUDIT` (61): station started, ended (by hand, by rest, by restart), a cleaning that failed, a wrong
administrator password, a stick plugged in, a refused app. **Not** which app, page or file. 74's list for a
station holds the current time only and goes with it. The picture says:
`<company> can see that this computer was used, not what you did.` If its proxy opens traffic, 76's
sentence stands instead, since the first would be untrue.

## Stages

1. **`station` by hand:** fresh each time, a list of apps, on one computer.
2. **By itself, alone, hours, after a power cut.**
3. **As rules,** a stick with `axiom-join.rules` (61) for a room.
4. **Languages and accessibility** on the welcome picture.
5. **The room:** hand out, collect, look at the front, finish. Then looking, with its frame.
6. **A real school and a real library** for a term. What the teacher, the pupils and the person who looks
   after them each say.

## Done when

- After any use, the disk and memory of a station hold no byte of a marked text that a person typed, saved,
  printed or opened. Also after pulling the plug.
- Thirty virtual computers are a room within one hour, from one file and one stick, by someone who has
  read only `docs/MANAGING.md`.
- A class of 12-year-olds has an hour to get out of a station with one app alone. Nobody does; or it is
  mended and tried again.

## Tests

- `the_next_person_finds_nothing`: a marked text in a file, the clipboard, a Brave form, a print job, the
  name of a Wi-Fi network; then an end of each kind; then the whole disk picture and the memory are
  searched for it.
- `a_station_that_cannot_be_cleaned_restarts`: a program that holds a file and ignores being ended.
- `only_what_is_on_the_list_starts`: from each place named above, and a renamed copy on a stick.
- `alone_means_alone`: every key with every modifier, through QEMU; the app's own file box and "open with".
- `tests/fleet.rs`: 30 stations, a file to all, the teacher's computer pulled out in the middle.
- `attack`: asking for the administrator from a station; `/axiom/room` with a wrong key, a name of 4 GB and
  30,000 computers in one room.

## Open questions

- Several people at one PC with several screens? Default: no. It halves the cost of a room, and doubles
  what can break.
- Pupils with accounts of their own on any computer of the room? Default: 61's company accounts; their
  files are where the school keeps them, through the browser. Look again after stage 6.
- May a school see which pages were open? Default: not from AXIOM. Its proxy can (76), and that is shown.

## Documents to write from

- Brave's and Chromium's list of policies, for `station-pages`.
- The UK's Information Commissioner, "Age appropriate design code", and UNICEF's papers on watching
  children in schools: **not read yet**; read before stage 5.
- EN 301 549, the chapters on closed functions, for a screen where one app is alone.
