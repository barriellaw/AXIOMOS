# 105. Room on the disk

**Status:** Not built.
**Needs first:** 39, 40, stage 6 (earlier versions); 35 and 28 for the page; 57 for notices and the bin; 63 for the daily look; 50 for several people; 56 for apps, 73 for tries, 93 for games.

## Why

`The save disk is full. There is no room left to keep new changes. Delete files you don't need` is the beginning of all AXIOM says today (`save/mod.rs`), at the moment when it is too late, and without a word about which files. It gets harder: 40 keeps an hourly picture of everything, 53 a second system, 73 tries, 54 what waits for a backup, 93 shaders. All of that takes room which no list
of files shows. Somebody deletes 20 GB, and nothing is free, because an earlier version still holds them. No spec says what fills the disk, or warns before it is full.

## In scope

- A page and a command that say what the room went to, in words a person knows, and adds up.
- What deleting a file would really give. Warning in time. What may be cleared without harm.

## Out of scope

- The snapshots' own rule for going: 40. Moving files to another computer or a cloud: 71. Finding files: 57.
- Limits for each person: 50 and 61. Repairing a disk: 40 and 60; one that wears out: 39.
- Compressing, or finding the same file twice. Nobody has asked, and the second guesses about what somebody wants.

## Design

**Everything on the disk has a line, and the lines add up to the disk.** What isn't known is a line too, `Other`, with its size. A page that shows 60 of 100 GB and is silent about the rest is what people know from elsewhere and distrust.

**It says what deleting would really give.** A file that an earlier version holds as well gives nothing yet. The person hears that before the press, not afterwards.

**Nothing of a person's is ever suggested for deletion as if it were rubbish,** the bin included: 57 promises 30 days for what lies in it. AXIOM clears what it made itself and can make again. Of a person's own files it shows the largest, and that is all. No "you haven't opened this for a year": AXIOM doesn't know what a file is worth.

**Counting files is done when somebody looks.** A list kept up to date all the time would cost writes and memory each day for a page that is opened twice a year. The daily look uses only numbers that 40 has anyway.

**The name is `space`.** `/axiom/room` is 81's page for teachers.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/space.rs` | **new**. Which path belongs to which line; the sums; the sentences. No system calls; tested on the host |
| `system/userland/src/bin/space.rs` | **new**. `/axiom/space`: the page, made with the kit, and the command |
| `system/services/space.service` | **new**. Once a day: is there enough? |
| `system/files/` | Of 40, in its `space.rs`: how much each set of files and each snapshot has, what one alone holds, and what a path would give |
| `system/kernel/src/sys.rs` | `SNAPSHOT` ops 7 and 8; a device number for what lies in the system's partition; `openat` and `unlinkat` that begin at the folder (stage 3) |
| `system/kernel/src/desktop.rs` | The message at full becomes a question with `Make room` |
| `tests/space.rs` | **new** |

## Contracts

### Where each number is from

**Every byte has one source.** Whatever two of them know of is left out by one.

- **`DISKS`:** the partitions, whole. The walk leaves out what lies in the system's partition (`/usr`, `/axiom`, `/programs` as they came): `stat` gives those files a device number of their own, where every file has 1 today (`put_stat` in `sys.rs`).
- **`SNAPSHOT` op 7:** the sets `tries` and `games`, and what only earlier versions hold. The walk leaves out the places of both sets.
- **The walk:** all the rest on the partition with the files, and so also what 40 has in its sets `system-state` and `home`. Those two numbers are only for checking the sum.
- **What is only in memory isn't on the disk:** `/tmp`, `/var/tmp` and `/run` today (`unsaved` in `save/mod.rs`). Look what 40 made of them. Where they are in memory, the walk leaves them out.

### The page

```
This disk: 476 GB. 61 GB are free.

  Your files                   212 GB   [ Show ]
    Videos 120 GB, Pictures 58 GB, Documents 9 GB, others 25 GB
  Apps and games               104 GB   [ Show ]
  Earlier versions              54 GB   [ Show ]    kept for the last 4 weeks
  AXIOM                         17 GB               two systems of 8 GB and the way to repair them
  The bin                        4 GB   [ Show ]
  Can be cleared                 2 GB   [ Clear ]   tries, and what was put aside for speed
  Other                         22 GB   [ Show ]
```

| Line | Its number is from |
|---|---|
| This disk | `DISKS` op 0 (39): the whole disk. Partitions that aren't AXIOM's are in `Other`, by name (`Windows 200 GB`) |
| AXIOM | `DISKS`: the system's two partitions, the start's and the repair's; and from the walk the paths below |
| Free, Earlier versions, tries | `SNAPSHOT` op 7 |
| Apps and games | The walk, and op 7's `games` |
| Your files, the bin, what can be cleared | The walk |
| Other people | From 50 on: one line, `Other people on this computer`, the difference between op 7's `homes` and what the walk found of one's own. No names, no sizes for each |

- **Counted is what is taken** (`st_blocks`), not the length: files can have holes. Today the kernel works that number out from the length; from 40, stage 4 on it is asked of the file system. The file system's own tables are a part of `Other` with that name. Files change while the walk goes on; `Other` never goes below 0, the largest line gives way. **By more than 1% of the disk that is a mistake here and not a change meanwhile:** the command then says `These numbers don't add up. <n> GB are counted twice.` and ends with 1.
- A size is in GB (1,000 million bytes, as on a disk's box) with no digit behind the point from 10 up and one below; under 1 GB in MB. The lines are rounded so that they add up to the first, the largest one taking the difference.
- **While it counts** the lines are there with `counting...`. The walk goes at low rank, at most 2,000 names between two breaks, and ends with the window. It leaves out `/.snapshots`, `/.tries`, `/proc`, `/dev`, `/sys`, `/run`, `/media` and every other disk, and follows no link.
- `Show` for files: the 100 largest files and folders with size and date, and `Open the folder`. **Deleting is done in Files,** so that the bin and undo are the same as always.
- `Show` for apps: by size, with what each has of its own (`app 300 MB, its files 2 GB`), and `Remove`, which is 56's. It asks op 8 first: earlier versions hold apps too.
- `Show` for the bin says `The oldest things in the bin go by themselves after 30 days, or when the disk is nearly full.` (57).
- `Show` for earlier versions: each with its time and what it alone holds. **Only the ordinary ones, which 40 makes by the hour and names `auto-`, have `Remove`.** Those with a name of their own (93's saves, the points 71, 73 and 79 go back to) are shown with what they are for and without a button. From 50 on, one that holds other people's files asks for an administrator. While 78 keeps all: `Earlier versions
  are being kept while you look into what happened. None can be removed now.` Under the list: `Together they hold 54 GB. Removing one gives back only what no other needs.`

### Which line a path belongs to

`space::line(path) -> Line`, by the longest prefix that ends at a `/`, from a table in `space.rs`:

| Line | Paths |
|---|---|
| The bin | `/home/.bin`, and from 50 on `/home/<name>/.bin` |
| Your files | the rest of `/home` |
| Apps and games | `/apps`, `/programs`, `/usr`, `/opt`, `/linux`, and what 93 names for games |
| Can be cleared | `/var/tmp/cache`, where it is on the disk; else there is no such line but for tries |
| AXIOM | `/axiom`, `/etc`, `/var/lib`, `/var/log`, but what 56 and 93 name there |
| Other | everything else, `/var/tmp` and `/tmp` included |

Check it against what 19, 47, 56 and 93 built. A file with two names counts once, at the first one met; a link counts nothing.

### What `Clear` clears

A list with a tick for each and its size. The button's number is that of what is ticked.

| What | Ticked | How | Never |
|---|---|---|---|
| `/var/tmp/cache`, what programs put aside to be faster | yes | Only files that no process has open and that are over a day old | Anything elsewhere, whatever it is called |
| Tries that wait for an answer | no | Opens `/axiom/try` with its list. Only that program may look into `/.tries`, and 73 throws them away itself after 7 days | Without that page |
| The bin | no | As 57 empties it, with 57's question | By `--yes` |

- **The cache is every program's to write, so clearing it is dangerous:** between looking and deleting, a program can put a link to `Documents` in the place of a folder. `openat` and `unlinkat` don't help yet: `path_at` in `sys.rs` puts the open folder's *path* and the name together. **Before anything is cleared there, those calls have to begin at the folder itself** and refuse a link when they are told to (`O_NOFOLLOW`). That is a part of stage 3 here, unless 20 or 51 has done it. Until then the row isn't shown.
- **What it says afterwards is measured, not added up,** after an `fsync` of the folder: before that 40 doesn't give blocks out again, and `free` has hardly moved. `1.6 GB are free now that weren't before.` With earlier versions in the way: `0.4 GB more will be free when the earlier versions that hold them go, on 27 January at the latest.`
- One of these can't be cleared: the others are, and a line says which one wasn't and why.

### What deleting would give

`SNAPSHOT` op 8 (`0xA016`): `name` holds a path, `name_len` long; `buf` gets `{ now u64, later u64, until u64 }`, and `len` under 24 is 22: how many bytes become free at once, how many when the snapshots that hold them have gone, and when that is at the latest, in seconds since 1970; 0 when no time can be told, because one with a name holds them or 78 keeps all. For a folder, all in it. A file with several names counts only when all of them are in what is asked about. 40 can tell by the number of the change in which each block was written. Only paths the caller may read.

Emptying the bin (57) and `Delete for good` (28) ask it when more than 1 GB is meant, and say: `This frees 2 GB now. 18 GB more follow by 27 January: earlier versions still hold them.` Without a time: `.. 18 GB more are held by earlier versions that have a name.`

### Warning

| Free, of the partition with the files | What happens |
|---|---|
| Under a tenth, and under 20 GB | Once, a notice: `This disk has <n> GB left.` `See what takes the room`. Again only after it was over a tenth in between |
| Under 2 GB, and under a tenth | A notice each day |
| Nothing (40's reserve is reached) | 40 answers 28. The message at full becomes a question: `Make room`, `Not now`. **The page works then:** it writes nothing, and what it needs to delete is in 40's reserve |

- Updates (53), the store (56) and games (89) each look at op 7 before they fetch, and say what they need: `There isn't enough room for this update. It needs 3 GB, and 1.4 GB are free.`
- **What grew:** the service adds a line with op 7's numbers to `/var/lib/axiom/space`, 60 lines at most, **only when one of them has changed by 1% of the disk, or when a notice was given or may be given again**, which it has to remember. With it the notice can say `Files grew by 40 GB since last week.` or `Earlier versions ..`, when one has more than half of what is gone. Which files: the page tells whoever they belong to.
- `SNAPSHOT` op 7: `buf` gets `{ size, free, reserve, tables, homes, system, snapshots, tries, games }`, bytes, `u64` each, of the partition with the files. `free` is what a program can still write; `snapshots` what only they hold; `tables` the file system's own; the rest are 40's sets without their snapshots. Anyone may ask.

### The command

`space` prints the page's lines; `space PATH` one folder's, largest first; `space --bytes` whole numbers for scripts; `space clear` asks as the page does, and `--yes` takes what is ticked there by itself. Exit code 0; 1 when something couldn't be read, with a line that says what.

## Stages

1. **Counting:** `space.rs`, op 7, the command.
2. **The page,** op 8, and what Files and the bin say.
3. **Clearing,** after the calls that begin at a folder.
4. **Warning,** and what grew.

## Done when

- On a disk with a system, 200,000 files, 10 earlier versions, a try and an app, the lines add up to the size of the disk, and `Other`, without the file system's tables, is under 2% of what is used.
- 20 GB in the bin that an earlier version holds: before the press the person reads that nothing becomes free at once, and when it will.
- A disk filled by earlier versions and apps is brought back to a tenth free with the page alone. On one filled by a person's own files the page leads to the largest ones.

## Tests

- `tests/space.rs`: every path in a made-up tree has one line; sums and rounding over 100,000 random disks; names that aren't text; a path that is a line's prefix but for one letter (`/home2`, `/appstore`).
- `the_lines_add_up`: against `statfs`, and against 40's checker (`src/files.rs`) from outside. A file with a hole of 1 TB.
- `op_8_tells_the_truth`: for 1,000 random trees with snapshots and files with several names: what it says, then delete, `fsync`, then what `free` did; then the snapshots removed.
- `clearing_takes_only_what_it_says`: a list of the whole disk before and after; an open file in the cache, a link from the cache into `Documents`, and **a program that swaps a folder for such a link 100,000 times while it clears**.
- `a_full_disk_can_be_emptied`: full to the last block, then the page, `Remove` on the oldest version, and a file is written.
- The service writes nothing on a day on which nothing changed by 1% and no notice came or ended. A disk that goes from 20.5 to 19.5 GB free: one notice, not one each day.
- `attack`: ops 7 and 8 with addresses and lengths that lie; op 8 for a path the caller may not read, and for a folder 2,000 deep.

## Open questions

- GB of 1,000 or 1,024 million? Default: 1,000, as on the box and in most systems today; `space --bytes` for who wants to be sure.
- Offer to clear by itself when the disk is nearly full? Default: no. 57 empties the bin by its own rule, 40 lets versions go by its own, and nothing else goes without a press.
- Other disks (60)? Default: size, free, and the largest files; the lines are only for AXIOM's own.

## Documents to write from

- [40, the file system](40-file-system.md), "`SNAPSHOT`" and "Behaviour"; [57, finding and help](57-finding-and-help.md), "Bin"; [73, try and undo](73-try-and-undo.md), "The layer"; [39, real disks](39-real-disks.md), `DISKS`.
- Linux manual pages: `du(1)`, for what counts a file with two names; `statfs(2)`, `openat(2)`.
