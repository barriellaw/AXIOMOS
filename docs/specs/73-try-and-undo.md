# 73. Try a program and take it all back

**Status:** Not built.
**Needs first:** 40, 47, stage 7 (layers), 50, 51, stages 1 to 3.
**Needed by:** none; 56 offers it on an app's page.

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
| `system/kernel/src/sock.rs`, `system/kernel/src/net/` | Where it wanted to connect |
| `system/kernel/src/sys.rs` | `0xA021` `TRY` |
| `system/kernel/src/desktop.rs` | The frame round a trial's windows; `Try it first` in Files |
| `system/userland/src/bin/try.rs` | **new**. `/axiom/try`: the command and the page |
| `system/userland/src/told.rs` | **new**. Turns the list into sentences; tested on the host |

## Contracts

### What the program finds

| Thing | In a try |
|---|---|
| System files, `/apps`, `/programs` | As they are; writes go to the layer |
| The person's home | An empty one, with the usual folders and three made-up files (a letter, a picture, a table) |
| Files the person drops on it or picks for it | Those, readable; writes go to the layer |
| Network | **None,** unless `Let it go online` was ticked. Without: connecting answers 101 (no network), and the name or address is noted |
| Camera, microphone, screen, keys, clipboard, USB, printers | Not there. Noted |
| Other programs, D-Bus, `/axiom/*` sockets | Its own only. A session bus of its own with nobody on it |
| Memory, disk, programs | At most a quarter of memory, 5 GB in the layer, 256 programs |

- Its windows have a dashed frame and `Trying:` before the title. It can't fill the whole screen.
- Everything it starts is in the try, through `fork`, `winrun`, `services` (refused) or timers.
  When its last window or program ends, or the person presses `Stop trying`, all of it is stopped:
  9 to every member, found by number and not by family.
- **The layer** is kept in the person's own space with their other files and is encrypted like them
  (52). After power-off a try isn't running, but its page is still there. Unanswered for 7 days:
  thrown away, with a notice the day before.
- `may_look_into`, `ptrace` and `/proc` of anything outside: as if it weren't there (3).

### The page

```
You tried  setup-photo.exe  for 4 minutes.

It wanted to
  - go online: updates.photo-example.com, 185.0.2.17        (it couldn't)
  - start by itself when you sign in                        (it couldn't)
  - read your Documents                                     (it found an empty folder)
It made or changed
  - a program folder "PhotoTool", 214 files, 83 MB
  - 3 settings of Windows programs
It didn't try to use the camera, the microphone or the screen.

This is what it did in 4 minutes. It may do other things later.

[ Throw it all away ]   [ Keep it as an app ]   [ Choose... ]
```

- **`Throw it all away`** has the keys at first. Nothing is left of it but one line in 74's list.
- **`Keep it as an app`** makes it an app under 51 with a home of its own and **no permissions**:
  its files go to its own folder; it asks for the rest when it wants it. What it changed in system
  places never leaves the layer; it stays laid over for that app alone.
- **`Choose...`** lists the files, those the person gave it first: `Look`, `Keep`. A kept file goes
  over the old one, which stays as an earlier version (40). If the real one was changed since the
  try began, both are kept, the new one as `<name> (from trying)`.
- The sentences come from a fixed list with one for each kind of thing. What there is no sentence
  for is shown under `Also:` with the call's own name. **It is never left out.** More than 20 of a
  kind: the first 20 and `and <n> more`.
- **No mark, colour or number for how dangerous it is.** We would be wrong, and people would trust
  it.

### `TRY(op, buf, len)` (`0xA021`)

0 start:
`{ flags u32 (1 network), count u32, then count paths given, the program, its arguments, each ending in 0 }`;
answers the try's number. 1 list this person's tries: number, program, running or not, since when,
bytes. 2 changes: `{ kind u8, size u64, path }` from a place on, as `getdents` does. 3 what it
wanted: `{ kind u16, times u32, text }`. 4 keep one path. 5 make it an app. 6 throw away. 7 stop.
Only the person's own tries (3 for others, as if they weren't there); only `/axiom/try` and Files
for 4 to 6; from inside a try every op answers 1. Kinds of 3: 1 address, 2 file, 3 folder of the
person, 4 camera, 5 microphone, 6 screen, 7 keys, 8 clipboard, 9 USB, 10 printer, 11 start by
itself, 12 administrator, 13 look into another program, 14 a listener, 15 a call AXIOM doesn't
have.

At most 10,000 kinds of wish are noted, then only counted: a program must not fill memory by
wishing.

### Where people meet it

- Files, right button on a program: `Try it first`. For a program from the internet the first
  question (57) becomes `<name> came from the internet.` `Try it first`, `Run it`, `Don't`, with
  the first one chosen.
- `try [--online] [--give FILE] PROGRAM...` in the terminal; at its end the same page as text.
  `try --keep N`, `--drop N`, `--list`. Its answer is the program's own, so it can be used in
  scripts. `try make install` shows a techie what a `Makefile` would have done.
- The store: `Try it` beside `Install`.

## Stages

1. **`try` in the terminal** for Linux programs: layer, empty home, no network, list of changes,
   throw away. As user of today if 50 isn't finished; it says so.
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
