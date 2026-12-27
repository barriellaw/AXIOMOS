# 57. Finding, help, notices and undo

**Status:** Not built.
**Needs first:** 14, 28, 35.
**Needed by:** 78, 79. 51, 53, 54 and 56 show their messages through it, and until then as a window.

## Why

A beginner in AXIOM has a menu, a list of files and nobody to ask. There is no search, no help, no
place where messages wait, no volume or network switch in reach, and a deleted file is gone. An
expert misses the same things, only quicker.

## In scope

- One field that finds apps, files, settings and answers.
- Help that is on the computer, in plain words, where it is needed.
- Notices, and quick settings.
- Undo: a bin for files, and "undo" in Files.
- Which program opens which kind of file.

## Out of scope

- Search on the web from that field, suggestions, news. An assistant that writes or talks: AXIOM has none; how
  other people's are kept within limits is in 79.
- Undo inside programs. Earlier versions of files: 40 and 54.

## Design

**One key, one field.** The Windows key opens the menu with the field ready. Typing finds. Someone
who doesn't know that sees a menu; someone who does never needs the mouse.

**The simple way first, the full way one step behind** (`docs/MAIN_OS.md`, promise 4). Each
settings page has `More`, and each names the command that does the same, for those who like it.

**Help is written with the feature.** A page about something that isn't there, or a feature
without a page, fails a test.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/find.rs` | **new**. The list of files and words, kept up to date by watching folders (02, stage 4) |
| `system/userland/src/bin/help.rs` | **new**. Shows pages |
| `system/help/` | **new**. The pages, one file each, plain text with headings. `put` lines in `build.rs` |
| `system/kernel/src/desktop.rs` | The field, notices, quick settings; `Do` for each |
| `system/kernel/src/sys.rs` | `0xA018` `NOTICE` |
| `system/userland/src/bin/shell.rs` | `help <word>`, `find-file`, `open <path>` |
| `tests/help.rs` | **new**. Every message with a button "Why?" has a page; every link leads somewhere |

## Contracts

- **Finding:** first answers within 50 ms of a key, from a list of 1 million files. Order: apps,
  settings, files by name, help, files by contents. Forgives one wrong letter in five. A sum such
  as `12*7` or `5 miles in km` is answered. The list is the person's own, in their home, never of
  others' files; folders can be left out. Nothing typed is kept or sent.
- **Contents:** text, PDF, and LibreOffice's and Microsoft's documents; at most 1 MB of text from
  each; read only on the charger or above 50%.
- **`NOTICE(op, buf, len)`** (`0xA018`): 0 show, 1 take back, 2 wait for what was pressed. `{ id,
  title (60 letters), text (200), up to 2 buttons, urgent }`. Linux programs come through D-Bus
  (`org.freedesktop.Notifications`), web pages through Brave.
- A notice shows for 6 seconds, longer with a screen reader, then waits in the list. **Urgent** is
  only for AXIOM's own: battery, disk, security. Do-not-disturb by hand, by time, and while a
  window fills the screen. On a locked screen: only that there is one.
- **Quick settings,** by pressing the clock's side of the bar: network, sound, brightness, camera
  and microphone off, do not disturb, night colours, battery plan. Each leads to its page.
- **Bin:** `Delete` in Files moves to `~/.bin` with where from and when; gone after 30 days or
  when the disk is nine tenths full, oldest first. `Undo` for the last 20 things done in Files:
  moving, naming, deleting, copying. `rm` in the terminal deletes at once, as everyone who uses it
  expects.
- **Opening:** the kind comes from the first bytes (`exec::identify`), then the name. `Open with`
  lists what can; `Always` remembers. Nothing for it: `AXIOM has nothing that opens <kind>. Look
  in the app store?` A program that arrived by download asks first: `<name> came from the
  internet. Do you want to run it?`
- **Help:** 30 pages at first: one for each of the ten tasks, one for each message that people met
  in tests. A page is one screen, says what to press, has a picture. F1 opens the one that fits
  the window in front. `Why?` on messages opens theirs.
- **Asking a person:** `Make a report` puts the hardware list (37), version and last messages in a
  file, shows all of it, and leaves sending to the person.

### The ten tasks for gate 2

1. Go online. 2. Open a web page and mark it. 3. Install an app. 4. Write a letter, save it, find
   it again tomorrow. 5. Get a deleted file back. 6. Copy photos from a phone. 7. Print. 8. Make
   everything larger. 9. Connect headphones. 10. Find out why something didn't work.

## Stages

1. **The bin and undo** in Files.
2. **Notices and quick settings.**
3. **The field:** apps, settings, file names, sums.
4. **Help,** and the test that keeps it whole.
5. **Kinds of file, `Open with`.**
6. **Contents of files.**
7. **The ten tasks** with five beginners; change; again with five others.

## Done when

- Gate 2's check: each of five beginners does at least eight of the ten alone.
- A techie does all ten without the mouse.

## Tests

- `undo_gives_it_back`: 20 things done in Files and undone; the tree is as before.
- The field with 1 million names: time for each key.
- Files that lie: a program named `photo.jpg`, a name that is written backwards by a special
  letter (U+202E): shown with its true ending.
- `attack`: `NOTICE` with lengths that wrap, 100,000 notices, one that looks like a question from
  the system: it can't take that form or place.

## Open questions

- Should the field search the web? Default: a last line `Search the web for "<words>"` that opens
  Brave; nothing leaves before it is pressed.
- Tips? Default: one page "What you can do here", never a window that comes by itself.

## Documents to write from

- Desktop Notifications Specification, Shared MIME Info, Trash Specification, freedesktop.org.
- GOV.UK's guidance on plain English and on error messages.
