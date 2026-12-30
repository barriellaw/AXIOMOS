# 66. Everyday apps

**Status:** Not built.
**Needs first:** 35 (stage 2, built) for stage 1; 19 for stage 2; 07, 46, 56 for stage 3 on; 45 for sound
and the camera.
**Needed by:** none.

## Why

`docs/MAIN_OS.md` promises everyone that "their printer, photos and messages work". Printers have
spec 60. For the rest there is a browser, LibreOffice and a viewer that shows one picture at a time
(35, which leaves video out). **No spec covers mail, a calendar, films, music, a photo collection,
archives or taking a picture of the screen.** Someone who opens a `.zip` from their school, or
presses Print Screen, gets nothing.

## In scope

- One good app for each everyday need, unchanged from its makers, with a recipe and tried in AXIOM.
- Two small things that must be AXIOM's own: pictures of the screen, and opening archives in Files.
- Which app opens what, on a fresh AXIOM.

## Out of scope

- Writing a mail program or a player. Editing films. Games: 83 and 91. Clips of games: 92.
- Messaging apps: WhatsApp, Signal, Slack and Teams through Brave first, by their web pages. An app
  of their own gets a recipe like any other when someone asks.
- Films that need Widevine: 46. Decoding by the graphics chip: "Deferred" in `docs/ROADMAP.md`. Reading aloud: 58.

## Design

**Other people's apps, by recipe (decision 11).** Each of these is years of work and is looked
after by people who know it. AXIOM's part is choosing, trying, and saying honestly what works.
Writing our own small ones was turned down, except for the two that need the desktop itself.

**They are offered, not forced.** The owner chose what comes with AXIOM: Brave and the ArtCraft
launcher. So these are one press away in the store under `Start here`, and the first time a person
opens a file that nothing can open, AXIOM offers the one that can.

**One choice for each need.** A beginner who is shown five players has been given homework. The
store has the others.

## Where it goes

| File | Change |
|---|---|
| `apps/<name>/recipe.toml` | **new**. One for each app in the table |
| `apps/first.toml` | **new**. The need, the app, and what kinds of file it opens |
| `system/kernel/src/desktop.rs` | Print Screen; the frame to choose a part; archives as folders in Files |
| `system/kernel/src/ps2.rs` | The key: extended `0x37`; with Alt held, plain `0x54`. Check both in QEMU |
| `system/userland/src/picture/` | From 35. `write.rs` (102, stage 1) writes the PNG; whoever is first makes it |
| `system/userland/src/bin/shot.rs` | **new**. `/axiom/shot`: turns the kernel's picture into a file, and draws on it |
| `system/userland/src/bin/unpack/` | From 19: zip and 7z for reading; zip for writing |
| `docs/STATUS.md` | What each app did in AXIOM, with its version |

## Contracts

### The first choices

**None of these has been tried in AXIOM.** Licences marked * were read on the makers' own pages on
2026-12-26; the others must be before a recipe goes in.

| Need | First choice | Why this one | Else |
|---|---|---|---|
| Mail, calendar, contacts | Thunderbird | One program for all three; its makers publish it for Linux; needs GTK 3.14 or newer * | Mail in Brave |
| Films and music | VLC (GPL 2 or later *) | Brings its own decoders, so nothing else is needed | mpv |
| A photo collection | gThumb | Small; folders stay folders, no database to be locked into | digiKam |
| PDF | Brave, already there (`opens` in 46) | Nothing to install | LibreOffice Draw to change one |
| Archives | Files itself, below | People don't think of an archive as an app | 7-Zip's `7zz` for other kinds |
| Sums | The menu's field (57) | Quicker than an app | A calculator in the store |
| Camera | Brave's or the chosen app's own page | An app of our own, 60 lines with the kit, comes when 45 has run | |

- **An app gets the place when** its licence lets it be passed on; it had a release in the last 12
  months; known flaws are fixed by its makers within 90 days; it works with the keyboard alone and
  with 58's reader; it starts without an account and sends nothing without asking. If one of these
  stops being true, the next one takes the place, and people who have the old one keep it.
- **Films and patents:** some formats are covered by patents in some countries. VLC's makers handle
  that for VLC. AXIOM ships no decoder of its own.
- **A file nothing opens:**
  `AXIOM has nothing that opens films yet. VLC can. Get it? (about 120 MB)` `Get VLC`,
  `Look for others`. The size is the recipe's. This takes the place of the general sentence in 57
  when `first.toml` names an app for the kind.
- **Mail links** (`mailto:`) go to Thunderbird if it is there, else to a page in Brave that the
  person picks once.

### Pictures of the screen

| Press | Result |
|---|---|
| Print Screen | The whole screen |
| Alt and Print Screen | The window in front |
| Shift and Print Screen | The screen dims; drag a frame, or press a window. Escape leaves |

- Saved as `~/Pictures/Screenshots/2026-12-26 at 14.05.09.png` and put on the clipboard as `image/png` (102). A notice
  with the small picture: `Open`, `Draw on it`, `Delete`.
- `Draw on it`: pen, arrow, box, text, and **`Hide`, which fills with one colour**. Never a blur:
  blurred text can be read again.
- A program that wants the same asks for `screen` (51). Windows that hold passwords (67), the
  sign-in and the system's questions are grey in every picture, however it was taken.
- Films of the screen: the portal (51, stage 4) gives them to programs; AXIOM has none of its own
  at first.

### Archives in Files

- Double-clicking a `.zip`, `.7z`, `.tar`, `.tar.gz`, `.tar.xz` or `.tar.zst` shows what is in it
  as a folder with `Take everything out` on top. That makes one new folder beside it, named like
  the archive, **always**, so a careless archive can't scatter a thousand files.
- Marking files in Files: `Make a .zip`.
- Limits, checked while unpacking and not by what the archive claims: at most the free space less 1
  GB; more than 1000 times its packed size stops with
  `This archive unpacks to far more than it should. It may be meant to fill your disk.` Names with
  `..`, a leading `/`, or links that lead out are left out and listed.
- A password: asked for, for AES-encrypted zip and 7z. Old zip encryption opens but
  `This archive's password is easy to break` is shown once.
- Programs in an archive from the internet are marked like the archive was (57).

## Stages

1. **Pictures of the screen,** to a file and the clipboard. Needs no outside app.
2. **Archives in Files.** The unpackers are host-tested as 19's are.
3. **Thunderbird,** then **VLC**, then **gThumb**: a recipe each, tried, and what was missing
   written in `docs/STATUS.md`. Expect calls and extensions of X11 that AXIOM lacks; fixing those
   is most of the work.
4. **`first.toml`, the offers, `Start here`.**
5. **A week** of a person's own mail, music and photos in AXIOM.

## Done when

- A beginner opens a `.zip`, plays a film, answers a mail and sends a picture of their screen, with
  nobody helping, on a fresh AXIOM with a network.
- Each app in the table has a dated line in `docs/STATUS.md`, good or bad.

## Tests

- `a_picture_of_the_screen`: Print Screen by script; the file opens in the viewer; its dots are the
  screen's. A window marked as secret is grey in it.
- `tests/squeeze.rs` (19): zips made by three tools; each cut at 200 places; one that unpacks to 4
  GB from 40 KB; names in other alphabets; names with `..`.
- `tests/apps.rs`, with `AXIOM_APPS=1`: Thunderbird opens a stored message, VLC plays 5 seconds of
  a film made on this computer with `ffmpeg`, gThumb shows a folder. `SKIPPED: <name>` when absent.
- No new system calls, so no `attack` steps.

## Open questions

- Should Thunderbird and VLC come with AXIOM? Default: no, because the owner chose what comes with
  it. They are the first things to add if five beginners (55) go looking for them.
- Where do photos from a phone go? Default: `~/Pictures/<year>-<month>`, by spec 60; gThumb shows
  it.

## Documents to write from

- PKWARE's `APPNOTE.TXT` (zip); 7-Zip's own `7zFormat.txt`; PNG specification, third edition, W3C.
- thunderbird.net, "System Requirements". videolan.org, "Legal concerns". The other makers' own
  pages.
