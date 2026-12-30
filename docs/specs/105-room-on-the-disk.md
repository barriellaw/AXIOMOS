# 105. Room on the disk

**Status:** Not built.
**Needs first:** 40, stage 3; then 56 for apps, 57 for the bin and notices, 73 for tries, 93 for games.

## Why

`The save disk is full. There is no room left to keep new changes. Delete files you don't need` is all AXIOM says today (`save/mod.rs`), at the moment when it is too late, and without a word about which files. It gets harder: 40 keeps an hourly picture of everything, 53 a second system, 73 tries, 54 what waits for a backup, 93 shaders. All of that takes room which no list
of files shows. Somebody deletes 20 GB, and nothing is free, because an earlier version still holds them. No spec says what fills the disk, or warns before it is full.

## In scope

- A page and a command that say what the room went to, in words a person knows, and adds up.
- Warning in time. What may be cleared, at one press, without harm.

## Out of scope

- The snapshots' own rule for going: 40. Moving files to another computer or a cloud: 71. Finding files: 57.
- Limits for each person: 50 and 61. Repairing a disk: 40 and 60; one that wears out: 39.
- Compressing, or finding the same file twice. Nobody has asked, and the second guesses about what somebody wants.

## Design

**Everything on the disk has a line, and the lines add up to the disk.** What isn't known is a line too, `Other`, with its size. A page that shows 60 of 100 GB and is silent about the rest is what people know from elsewhere and distrust.

**It says what deleting would really give.** A file that an earlier version holds as well gives nothing yet. The page says that before the press, not afterwards.

**Nothing of a person's is ever suggested for deletion as if it were rubbish.** AXIOM clears what it made itself and can make again. Of a person's own files it shows the largest, and that is all. No "you haven't opened this for a year": AXIOM doesn't know what a file is worth.

**Counting is done when somebody looks.** A list kept up to date all the time would cost writes and memory each day for a page that is opened twice a year.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/room.rs` | **new**. Which path belongs to which line; the sums; the sentences. No system calls; tested on the host |
| `system/userland/src/bin/room.rs` | **new**. `/axiom/room`: the page, made with the kit, and the command |
| `system/services/room.service` | **new**. Once a day and on 40's word: is there enough? |
| `system/files/` | Of 40, in `space.rs`: how much each set of files and each snapshot has, and what one alone holds |
| `system/kernel/src/sys.rs` | `SNAPSHOT` op 7 |
| `system/kernel/src/desktop.rs` | The message at full leads to the page |
| `tests/room.rs` | **new** |

## Contracts

### The page

```
This disk: 476 GB. 61 GB are free.

  Your files                   212 GB   [ Show ]
    Videos 120 GB, Pictures 58 GB, Documents 9 GB, others 25 GB
  Apps and games               104 GB   [ Show ]
  Earlier versions              54 GB   [ Show ]    kept for the last 4 weeks
  AXIOM                         17 GB               two systems of 8 GB and the way to repair them
  Can be cleared                 6 GB   [ Clear ]   the bin 4 GB, tries 1 GB, put aside for speed 1 GB
  Other                         22 GB   [ Show ]
```

- A size is in GB (1,000 million bytes, as on a disk's box) with no digit behind the point from 10 up and one below; under 1 GB in MB. **The lines are rounded so that they add up to the first,** the largest one taking the difference.
- **While it counts** the lines are there with `counting...`, and those that are known already have their numbers. `Your files` comes from the walk; the disk's size, free room, snapshots and sets come from 40 at once. The walk goes at low rank, at most 2,000 names between two breaks, and ends with the window.
- `Show` for files: the 100 largest files and folders with size and date, and `Open the folder`. **Deleting is done in Files,** so that the bin and undo are the same as always.
- `Show` for apps: by size, with what each has of its own (`app 300 MB, its files 2 GB`), and `Remove`, which is 56's.
- `Show` for earlier versions: each with its time and what it alone holds, and `Remove`. Under it: `Together they hold 54 GB. Removing one gives back only what no other needs.` That is `SNAPSHOT` ops 1 and 2.

### Which line a path belongs to

`room::line(path) -> Line`, by the longest prefix, from a table in `room.rs`: `/home/<name>/.bin` and `/var/tmp` clear, `/apps` and 93's `games` apps, `/.tries` clear once its page was answered or it is over 7 days old and else `Other` with the name `Tries`, `/home` files, `/var/lib/axiom` AXIOM. A path that no entry names is `Other`. **A file with two names counts once,** at the first one met;
a link counts nothing. Another person's home is one line with a size and no names in it (50).

### What `Clear` clears

A list with a tick for each and its size, all ticked, and `Clear 6 GB`:

| What | How | Never |
|---|---|---|
| The bin, things older than 7 days | As 57 empties it | What was put there today, unless ticked by hand |
| `/var/tmp/cache`, what programs put aside to be faster | Only files that no process has open and that are over a day old | Anything elsewhere, whatever it is called |
| Tries nobody answered for 7 days | 73, `Throw it all away` | An assistant's (79) |
| Shaders of games that are gone | 93 | Those of games that are there |
| Packages that were installed from a file fetched by AXIOM | The file, not the app | Files in `Downloads`: those are a person's |

- **What it says afterwards is measured, not added up:** `4.1 GB are free now that weren't before.` With earlier versions in the way: `1.9 GB more will be free when the earlier versions that hold them go, on 27 January at the latest.` and `Remove those versions now`, which names what else would go with them.
- One of these can't be cleared: the others are, and a line says which one wasn't and why.

### Warning

| Free | What happens |
|---|---|
| Under a tenth, and under 20 GB | Once, a notice: `This disk has <n> GB left.` `See what takes the room`. Again only after it was over a tenth in between |
| Under 2 GB | A notice each day. Updates and games are no longer fetched; each says so: `There isn't enough room for this update. It needs 3 GB, and 1.4 GB are free.` |
| Nothing (40's reserve is reached) | 40 answers 28. The message at full gets `Make room`, which opens the page. **The page works then:** it writes nothing, and what it needs to delete is in 40's reserve |

- **What grew:** the service writes one line a day, `<date> <bytes for each line>`, into `/var/lib/axiom/room`, 60 lines. With it the notice can say `Videos grew by 40 GB since last week.`, when one line has more than half of what is gone. No names of files are in it.
- `SNAPSHOT` op 7 (`0xA016`): `buf` gets `{ size, free, reserve, system, snapshots, tries, games }`, bytes, `u64` each. Anyone may ask.

### The command

`room` prints the page's lines; `room PATH` one folder's, largest first; `room --bytes` whole numbers for scripts; `room clear` asks as the page does, and `--yes` only takes what is ticked there by itself. Exit code 0; 1 when something couldn't be read, with a line that says what.

## Stages

1. **Counting:** `room.rs`, op 7, the command.
2. **The page.**
3. **Clearing.**
4. **Warning,** and what grew.

## Done when

- On a disk with a system, 200,000 files, 10 earlier versions, a try and an app, the lines add up to the size of the disk, and `Other` is under 2% of what is used.
- 20 GB are deleted that an earlier version holds: before the press the page says that nothing becomes free at once, and when it will.
- A full disk is brought back to a tenth free with the page alone.

## Tests

- `tests/room.rs`: every path in a made-up tree has one line; sums and rounding over 100,000 random disks; names that aren't text; a path that is a line's prefix but for one letter (`/home2`, `/appstore`).
- `the_lines_add_up`: against `statfs`, and against 40's checker (`src/files.rs`) from outside.
- `clearing_takes_only_what_it_says`: a list of the whole disk before and after; an open file in the cache, a link from the cache into `Documents`, a folder with that name elsewhere.
- `a_full_disk_can_be_emptied`: full to the last block, then the page, `Clear`, and a file is written.
- The service writes nothing on a day on which nothing changed by 1%.
- `attack`: op 7 with addresses and lengths that lie; a home of somebody else's asked for by a person who may not.

## Open questions

- GB of 1,000 or 1,024 million? Default: 1,000, as on the box and in most systems today; `room --bytes` for who wants to be sure.
- Offer to clear by itself when the disk is nearly full? Default: no. 57 empties the bin by its own rule, 40 lets versions go by its own, and nothing else goes without a press.
- Other disks (60)? Default: size, free, and the largest files; the lines are only for AXIOM's own.

## Documents to write from

- [40, the file system](40-file-system.md), "`SNAPSHOT`" and "Behaviour"; [57, finding and help](57-finding-and-help.md), "Bin"; [73, try and undo](73-try-and-undo.md), "The layer".
- Linux manual pages: `du(1)`, for what counts a file with two names; `statfs(2)`.
