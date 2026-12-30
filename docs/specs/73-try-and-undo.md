# 73. Try a program and take it all back

**Status:** Not built.
**Needs first:** 40, 47 (stage 7, layers), 50, 51 (stages 1 to 3); 44, 57, 63, 74 for stage 2; 31
for stage 4.
**Needed by:** 79. 56 offers it on an app's page.

## Why

"Is this program all right?" is the question people ask most and can answer least. Spec 51 lets a
person say no to each reach, but the choice comes before they know anything, and what an allowed
program did to their files stays done. Today's advice elsewhere is "don't run it", and people run
it.

AXIOM has the parts for a better answer: snapshots (40), a folder laid over another so that writes
go aside (47), and an app number that children can't shake off (51). Together they allow: **run it,
see what it did, keep that or throw it away.** Other systems have rooms for programs, but for
experts, or without showing what happened.

## In scope

- Starting any program AXIOM can run, for Linux, Windows or DOS, so that nothing it does reaches
  the real files.
- Showing in plain words what it changed and what it tried.
- Keeping all, some or none of it.

## Out of scope

- Saying that a program is safe. **AXIOM can say what it did, never what it would do next week.**
- Holes in the kernel itself: 20 and 64. Whole systems as rooms: 68. Undoing what a program did
  elsewhere, such as a message it sent.

## Design

**Writes go into a layer; reads come from the real files, but only those it may see.** The program
believes it changed the disk. Copying the home folder first was turned down: 200 GB of photos.

**A try is an app with fewer rights, not a new kind of thing.** It gets an app number (51) of its
own, the walls of 51, and answers prepared for a try: a made-up empty home instead of "no".

**What it asked for is told afterwards, in one page.** Asking during the try would teach people to
press yes, and a program that is refused behaves differently from one that isn't.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/trial.rs` | **new**. Trials: number, layer, what was tried, limits |
| `system/kernel/src/fs.rs` | From 47: the layer. Also: walking what a layer changed |
| `system/kernel/src/allow.rs` | From 51: an app that is a trial; its refusals are noted |
| `system/kernel/src/sock.rs`, `system/kernel/src/net/` | Where it wanted to connect; answers its name questions |
| `system/kernel/src/net/names.rs` | **new**. Reads and writes one name question. No kernel types; tested by `tests/packets.rs` |
| `system/kernel/src/sys.rs` | `0xA021` `TRY` |
| `system/kernel/src/desktop.rs` | The frame round a trial's windows; `Try it first` in Files |
| `system/userland/src/bin/try.rs` | **new**. `/axiom/try`: the command and the page |
| `system/services/tries.service` | **new**. Once a day: throws away what nobody answered |
| `system/userland/src/told.rs` | **new**. Turns the list into sentences; tested on the host |

## Contracts

### What the program finds

| Thing | In a try |
|---|---|
| System files, `/apps`, `/programs` | As they are; writes go to the layer |
| The person's home | A made-up one: the usual folders, `letter.odt` and `table.ods` in Documents, `picture.jpg` in Pictures. They are part of what it finds, so they aren't in the list of changes unless it changes them |
| The folder `try` was typed in | In the terminal only, and not when it is the home itself: readable at its own path. The page names it |
| The program's own file, and files or folders given with `--give`, dropped on it or picked for it | Readable at their own paths; writes go to the layer |
| Network | **None,** unless `Let it go online` was ticked. Without: connecting answers 101 (no network) and the address is noted. A name question, to whatever server, is answered by the kernel itself with "can't say now" (SERVFAIL), and the name is noted: otherwise most programs would stop there and the page could name nobody |
| Camera, microphone, screen, keys, clipboard, USB, printers | Not there. Noted |
| Other programs, D-Bus, `/axiom/*` sockets | Its own only. A session bus of its own with nobody on it |
| Memory, disk, programs | At most a quarter of memory, 5 GB in the layer, 256 programs |

- **Only what this list names is there.** At `/`: the system's folders, `/apps`, `/programs`, `/linux`, `/tmp` and
  `/dev` of its own, its own `/proc`, the home, and the paths given. All else answers 2, above all
  `/.snapshots` (40), where the whole real home could be read, `/.tries`, `/media` and other homes. Whoever adds
  a folder at `/` needn't think of tries: it isn't seen until it is added here.
- Its windows have a dashed frame and `Trying:` before the title. It can't fill the whole screen.
- Everything it starts is in the try, through `fork`, `winrun` or timers. `services` refuses it.
- **When it is over.** With a window: when its last program has ended. An installer may close one
  window before it opens the next, so no window isn't the end; after 60 seconds without one, a
  notice: `<name> is still running without a window.` `Stop trying`. In the terminal: when every
  program in it has ended; if the one that was named ends first, `try` says
  `2 programs it started are still running. Control+C stops them.` `Stop trying` and Control+C send
  9 to every member, found by number and not by family. With 99 a try is a group, and this is its op 4.
- **The layer** is `/.tries/<number>/`: `up/` (47's upper folder), `work/`, and `page`, a text file
  that `/axiom/try` writes every 10 seconds and at the end from ops 2 and 3. Only that person's
  `/axiom/try`, and `/axiom/assist` for tries with flag 4, can open the folder. It lies in the set of files `tries` (40), which snapshots leave
  out, so that throwing away gives the space back, and is encrypted with the person's key (52).
  After power-off a try isn't running, but its page is still there. Unanswered for 7 days: the
  daily service throws it away, with a notice the day before. Not for an assistant's (79): that is someone's
  work, so its layer lies with the person's own files, where snapshots have it, and waits for an answer. The page of
  such a try says that snapshots keep what was thrown away until they go themselves (40).
- `ptrace` and `/proc` of anything outside: as if it weren't there (3).

### The page

```
You tried  setup-photo.exe  for 4 minutes.

It wanted to
  - go online: updates.photo-example.com, 185.0.2.17        (it couldn't)
  - start by itself when you sign in                        (it couldn't)
  - read your Documents                                     (it found two made-up files)
It made or changed
  - a program folder "PhotoTool", 214 files, 83 MB
  - 3 settings of Windows programs
It didn't try to use the camera, the microphone or the screen.

This is what it did in 4 minutes. It may do other things later.

[ Throw it all away ]   [ Keep it as an app ]   [ Choose... ]
```

- **`Throw it all away`** has the keys at first. Nothing is left of it but one line in 74's list.
- **`Keep it as an app`** makes it an app under 51 with a home of its own and **no permissions**;
  it asks when it wants something. The try's number becomes the app's: every program started from a
  file in its layer belongs to that app, so what an installer put there is found again under
  whatever name. The layer stays laid over for that app alone and moves out of `tries`, so that
  snapshots have it. Its menu entries are read from the layer (`.desktop` files, the Start menu's
  folder).
- **`Choose...`** lists the files, those the person gave it first: `Look`, `Keep`. Before the first
  file is kept, `/axiom/try` makes a snapshot (40) named `before keeping from <name>`; that is
  where the old one can be had back. If the real one was changed since the try began, both are
  kept, the new one as `<name> (from trying)`.
- **Found by comparing, not by watching:** `start by itself` and settings of Windows programs.
  `/axiom/try` looks in the layer for new or changed files in every place of 51's list "What runs
  later", and with `hive.rs` (31) compares the registry in the layer with the real one: `Run` keys
  count as starting by itself, the rest as settings.
- The sentences come from a fixed list with one for each kind of thing. What there is no sentence
  for is shown under `Also:` with the call's own name. **It is never left out.** More than 20 of a
  kind: the first 20 and `and <n> more`.
- **No mark, colour or number for how dangerous it is.** We would be wrong, and people would trust
  it.

### `TRY(op, buf, len)` (`0xA021`)

`/axiom/try` forks; the child calls op 0 and then `execve`. So the terminal, the environment,
waiting and the program's own answer are those of any child. Numbers are little-endian; texts end
in 0.

| Op | `buf` | Answers |
|---|---|---|
| 0 enter | in: `{ flags u32, memory_mb u32, layer_mb u32, programs u32, door i32, count u32 }`, then for each path `{ kind u32, path }`; flag 1: network, 2: show the present folder, 4: for an assistant (79) | The try's number. The caller and all it starts are in it for good. In a try already: 1 |
| 1 list | out, for each: `{ try u32, running u32, since u64, bytes u64, programs u32, length u32, name }` | Bytes written |
| 2 changes | in and out: `{ try u32, from u32 }`, then out, for each: `{ number u32, kind u8, 0 u8, length u16, size u64, path }` | Bytes written after the first 8; 0 at the end. `from`: entries with a higher number |
| 3 wishes | as op 2, each: `{ number u32, kind u16, length u16, times u32, text }` | The same |
| 4 keep a path | in: `{ try u32, path }` | 0; 17 if the real one changed meanwhile and was kept beside it |
| 5 make it an app | in: `{ try u32 }` | The app's number |
| 6 throw away | in: `{ try u32 }` | 0; 16 while it runs |
| 7 stop | in: `{ try u32 }` | 0 when all have ended |
| 8 go on | in: as op 0, with the old try's number before it | The caller enters that try, with its layer. 16 while it runs |
| 9 pause | in: `{ try u32, on u32 }` | 0. All its programs stand still, and new ones too; its door is shut |

- Op 0: a limit of 0 is this spec's own; more than half of memory, 20 GB or 512 programs: 22. `door`: -1, or the
  number of a listening socket on `127.0.0.1` that the caller has open. Then connecting to `127.0.0.1`, port 8118,
  inside the try reaches that socket, **and nothing else outside is ever reached.** The number itself is
  closed on entering. From then on the kernel lets **only programs in that try** connect to that socket: anyone
  else on this computer gets 111, or they could use the addresses allowed there. Connections that came before op 0 are dropped.
- Kinds of path: 1 given (readable, writes go to the layer), 2 a folder to work in (the same, and at most four;
  only with flag 4), 3 hidden (as if it weren't there), 4 the folder shown as `$HOME` instead of the made-up one
  (readable, writes go to the layer; one, only with flag 4). For 3 a pattern of names may stand, `**/.env*`: it is
  asked at each opening, so it holds for files made later in the real folder and under a folder's new name.
- Kinds of change: 1 new file, 2 new folder, 3 changed, 4 deleted, 5 renamed (the new name; the old
  one as 4), 6 owner or rights, 7 link.
- Kinds of wish: 1 address, 2 name, 3 file, 4 folder of the person, 5 camera, 6 microphone, 7
  screen, 8 keys, 9 clipboard, 10 USB, 11 printer, 12 administrator, 13 look into another program,
  14 a listener, 15 a call AXIOM doesn't have, 16 a place where keys are kept, 17 a file that runs later (both from
  51's list).
- Only the person's own tries: 3 for others, as if they weren't there. Ops 1 to 9 only from
  `/axiom/try`, `/axiom/assist` and the desktop, else 1; `/axiom/assist` only for tries with flag 4; from inside a try always 1. A `buf` too small for one
  entry: 22.

At most 10,000 kinds of wish are noted, then only counted: a program must not fill memory by
wishing. **Wishes for a place in 51's list "What runs later, or lets someone in" have 256 places of their own and
come first on the page,** so that a flood of others can't hide one.

### Where people meet it

- Files, right button on a program: `Try it first`. For a program from the internet the first
  question (57) becomes `<name> came from the internet.` `Try it first`, `Run it`, `Don't`, with
  the first one chosen.
- `try [--online] [--give FILE] PROGRAM...` in the terminal; at its end the same page as text.
  `try --keep N`, `--drop N`, `--list`. Its answer is the program's own, so it can be used in
  scripts. `try make install`, typed in the folder of the sources, shows a techie what the
  `Makefile` would have done.
- The store: `Try it` beside `Install`.

## Stages

1. **`try` in the terminal** for Linux programs: layer, empty home, no network, list of changes,
   throw away.
2. **What it wanted.** The page.
3. **Keep: files, then as an app.**
4. **Windows and DOS programs,** installers above all. Files and the question for downloads.
5. **`Let it go online`,** with every address noted.
6. **People who write such programs for a living** try to get out or to be left off the page. With
   51's stage 6.

## Done when

- Five beginners try a program made to steal, and all five can say from the page what it wanted.
- An installer of a real Windows program is tried and kept; the program works; another is thrown
  away, and the disk is the same as before, by comparing sums.
- Starting a program with `try` takes at most 0.2 s longer than without.

## Tests

- `a_try_leaves_nothing`: a program that writes, renames, links, deletes and changes rights in 1000
  places; throw away; the tree's sums and the free space are as before.
- A name looked up without a network is on the page; so is a `Run` key and an autostart file.
- `the_page_tells_all`: one sample for each kind in the list; each has its sentence.
- `tests/told.rs`: sentences for none, one, 20 and 10,000; names with new lines and backwards
  letters.
- `attack`, from inside: every op of `TRY`; a file number got before the try through a socket;
  writing through a mapped file; a link in the layer to a real file; a child that outlives its
  parent; 5 GB and one byte; waiting for the page and changing files while it is read (the try is
  stopped first).

## Open questions

- Fetch something online during the first try, because many installers do? Default: off; the page
  then says `It couldn't go online, so it may not have finished.` `Try again online`.
- Will programs notice that they are being tried, and behave? Some will. Default: don't play hide
  and seek; the page's last sentence says what it can't know, and 51 stays on afterwards.

## Documents to write from

- Linux's documentation of `overlayfs`, for the hard cases (deleting, renaming folders). The
  interface, not the code.
- Specs 40, 47 and 51.
