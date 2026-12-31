# 100. The same answers as Linux

**Status:** Not built.
**Needs first:** nothing. 20 for what must never happen, whatever the answer.

## Why

AXIOM runs Linux programs by giving the same answers as Linux. Where it doesn't, a program goes wrong in a way nobody can trace. Such answers were found one at a time: 23 lists seven calls that said yes and did nothing, 75 thirty more, and `docs/STATUS.md` has others that somebody happened to
notice (a parent's number that is 0 instead of 1, error 8 for a script where Linux gives 2). The programs `waits`, `files`, `locals`, `terms`, `jobs` and `asks` compare with this computer, but only the steps somebody thought of. 20's `storm` makes calls at random and looks for crashes: a wrong answer passes there.

This one looks for wrong answers by itself. **What it finds is a list of work, each with the few lines that show it.** An agent can take one, mend it and see it gone, without knowing the rest.

## In scope

- A program that makes up sequences of calls from a number, and prints what came of each.
- Running it here and inside AXIOM, comparing, and making a difference small.
- A list of differences that are known and meant.

## Out of scope

- Crashes and hostile numbers: `storm` in 20. Speed. Windows and DOS programs: 8086 has `tests/processor.rs`; Windows has no original here to compare with.
- Calls whose answer nobody can repeat: random numbers, the network outside, exact times.
- Mending what is found. Each is a small change of its own, or belongs to the spec that has that call. Those known already are in 108.

## Design

**Sense, not noise.** Calls with random numbers nearly all end in error 9, 14 or 22, and then nothing has been compared. So the program keeps a picture of what there is: files with names, open numbers, pipes, children. A step picks from that, and in one of ten steps something that is just wrong: a number that was closed, a length of 0.

**Linux is the answer, not the documentation.** The manual says what is promised; programs rely on what happens. This computer's Linux and GitHub's are two versions, and where they differ from each other AXIOM may do either.

**It runs on a person's own computer, so it can't do harm there.** This comes before everything else in this spec; see "Safe here".

**No library for it.** `proptest` and its kind would be more code than this needs, and `system/userland` has none.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/twin/` | **new**. `mod.rs` (the picture, choosing a step), `steps.rs` (what each does and prints), `text.rs` (steps as lines, there and back) |
| `system/userland/src/bin/twin.rs` | **new**. The program; only the tests put it on a disk |
| `build.rs`, `src/lib.rs` | `TWIN`, its place, as `WAITS` has one |
| `tests/twin.rs` | **new**. Runs both, compares, makes small |
| `tests/answers/known.txt` | **new**. Differences that are known |
| `tests/answers/` | **new**. Also one `.steps` file for each find, which every run repeats |
| `.github/workflows/nightly.yml` | **new**, unless 48 made it. An hour each night with new numbers. GitHub starts such a file only from the branch `main`, so the owner decides when it gets there; it checks out `dev` by name |
| `docs/BUILD_AND_TEST.md` | How to work through what it found |

## Contracts

### The program

```
twin run FAMILY SEED COUNT FOLDER      makes up COUNT steps and does them
twin steps FILE FOLDER                 does the steps in a file
twin show FAMILY SEED COUNT            only prints the steps
```

- `FOLDER` must be empty and is where everything happens. The first line names what the rest rests on: `twin 1 files 4711 200`.
- A line for each step: its number, the step, ` = `, the answer: `17 pwrite f2 100 4096 = 100`. The step alone, without number and answer, is a line for `twin steps`.
- **A step says what it makes:** `open a CREATE|RDWR as f1`. The name stays when other steps are taken out. A step that uses a name nobody made isn't done and prints ` = left out`.
- **All steps are made before the first is done,** from the number and from what the picture expects, never from what a call answered. So the same number makes the same steps everywhere, and `twin show` prints them without a call.
- **Everything begins alike:** `twin` first sets the file mask to 022, closes all numbers above 2, sets all signals to what they were at first and lets them through, makes a session of its own, and has an environment of three fixed lines. Modes never leave the owner a right less, because a person isn't user 0 and AXIOM's programs are; user and group are printed as `me`.
- **One process acts at a time.** In families with children the parent tells a child its step through a pipe and waits until it says "done". A child of `vfork` gets no steps that way, because its parent stands still: the step itself says whether it ends with a number or calls `execve` of `twin`, which then takes steps like any other. Before a wait for any child at most one may have ended. Otherwise the order would depend on how many processors there are.

### What is printed

| Never as it is | Instead |
|---|---|
| Addresses | The name of the piece of memory and how far into it |
| Numbers of processes, threads, files (inode) and disks | `p1`, `t2`, `i3`, in the order they first came up |
| Times | Whether it changed since the last look, and earlier or later |
| Contents | Length, and the first difference from what the picture expects |
| Order in a folder | Sorted |
| Sizes of folders, blocks, free space | Left out |

An error is `-22`. Everything else is a number as it came. After each tenth step, and at the end, a look at the whole picture: every name with kind, length, mode, links and contents; every open number with its place and flags.

### Families

| Family | Steps |
|---|---|
| `files` | open with `CREAT`, `EXCL`, `TRUNC`, `APPEND`, `DIRECTORY`, `NOFOLLOW`, `CLOEXEC`, `NONBLOCK`, `PATH` and the three ways to read and write (`O_DIRECT` and `O_TMPFILE` depend on the file system), `fallocate` with its modes, `utimensat`, `access` (for running: of a file that nobody may run, which Linux refuses to root too), read, write, `pread`, `pwrite`, `lseek` with all five ways, `ftruncate`, `rename` and its flags, links, folders, listing, deleting while listing (one step: 3,000 names of its own, a small buffer, what is left), `dup` and its kin, `fcntl` with 0 to 4, 1030, and the locks 5 to 7 and 36 to 38, locks between two open files, modes that leave the owner every right |
| `pipes` | pipes, named ones, `eventfd`, all with `O_NONBLOCK`, full and empty, one end closed, `poll`, `select`, `epoll` with every flag, `splice` once there is one |
| `sockets` | local ones of three kinds, pairs, names in the folder and names without a file ("Safe here"), passing files, half closed, `MSG_` flags, sizes |
| `memory` | `mmap` of files and nothing, private and shared, over what is there, `mprotect`, `munmap` in the middle, `mremap`, `madvise`; then touching, with a handler that prints signal, code and place |
| `signals` | handlers with every flag, blocking, waiting, those that interrupt a call, stopping and going on; to itself and its own children only |
| `children` | `fork`, `vfork`, `execve` of itself (never by a child's child), ending, `wait4` and `waitid` with every flag, groups and sessions, locks 5 and 6 on a file that parent and child share, what is kept over `execve` |

### Safe here

- **A fixed list of calls and of what they are asked,** those in the table. No step makes a call by a number that came out of the seed. `fcntl` never with `F_SETOWN`, `F_SETOWN_EX`, `F_SETSIG` or `F_NOTIFY`, and no file with `O_ASYNC`: they make the kernel send signals to whoever has that number.
- **`twin steps` holds a file to the same rules** as the steps it makes itself, before the first is done. A file is somebody else's text.
- **No step waits unless the picture has what ends it.** Reading and writing only where there is something, or room, or `O_NONBLOCK`; the locks 7 and 38 only when nobody holds the place; `wait4` without `WNOHANG` only when a child has ended. Only a child stops itself.
- **A socket's name without a file belongs to the whole computer,** and no rights protect it. It is a zero byte, `twin-`, 16 random hex digits made once for each run, and the word; it is printed as the word. Otherwise `twin` could reach a person's own program.
- **Names come from ten words** (the one step that deletes while listing makes `n0` to `n2999` in a folder of its own and removes them again), never with `/` or `..`. Links lead only to those words. All are opened relative to `FOLDER`, whose number `twin` opens first; it changes into it and never out. `twin` refuses to run when `FOLDER` isn't empty, isn't its user's, or is `/`, the home or a folder with a `.git`.
- **Signals go only to itself and to children it has a number for and hasn't asked about,** never to 0 or -1, and to a group only while it has a child in it that it hasn't collected: afterwards Linux may give the number to a stranger.
- **A keeper that does no steps** starts the process that does them, is the one to whom orphans fall (`PR_SET_CHILD_SUBREAPER`), and after 10 seconds, or when that process ends, ends everything. **How, since a mistake here ends a person's programs:** it sends 9 to the process that does the steps, which it hasn't collected yet; that one's children then fall to the keeper. It reads their numbers from `/proc/self/task/*/children`, sends 9 to each, collects, and repeats until `wait4` says 10. A number is used only while it hasn't been collected. Never -1, never a group. An alarm inside wouldn't do: children don't inherit it, and one that is stopped or blocks the signal would stay. Each child asks for 9 when its parent ends (`PR_SET_PDEATHSIG`), itself, first thing after `fork`, and ends if its parent is already another. The keeper asks for a signal when the test ends, by Control+C for instance, then ends all and empties `FOLDER`: `/dev/shm` is memory.
- **Limits before the first step,** for each process: memory 64 MB, open files 64, one file 4 MB, processor time 10 seconds, **core files of at most 1 byte, not 0:** with 0 Linux still starts the computer's crash collector, as root, for each child that ends by 11 (`core(5)`; tried on this computer with 1: it doesn't). The bit 128 of a status isn't printed. At most 8 children, and children make none. `twin` adds up the sizes of all its files and makes no step that would bring them over 64 MB; `/dev/shm` is memory. `RLIMIT_NPROC` isn't used: it counts the whole user and would break other programs.
- **The folder is removed after each run,** also after one that failed. The test removes only what it made itself, by its own number.
- No devices, no `mount`, no change of user, no `sysctl`, no network, nothing in `/proc` but its own.
- Run as root on Linux it stops: `twin doesn't run as root, except in AXIOM.` It knows AXIOM by call `0xA008`, which Linux answers with 38.

### The test

`tests/twin.rs`, for each family: numbers 1 to 20 with 200 steps each (200 numbers with `AXIOM_TWIN=all`, for the night), all in **one** start of AXIOM: the script runs them and prints. Here each runs in a new folder in `/dev/shm`, because AXIOM's files are in memory too and `/tmp` may be on a disk that answers otherwise. If AXIOM stops or hangs in one, that number is a find, and the rest go on in a new start.

1. The first line that differs, and isn't known, is the find. All after it is thrown away.
2. **Made small,** for all finds together, so that each round is one start. First everything goes that shares no name with the last step, directly or by others. Then blocks: a half, a quarter, down to single steps, each block left out by itself. Of those that still end with the same call and the same two answers, those that can go together go. Until none gets shorter, or 8 starts for all finds together.
3. **What is said** (the numbers are made up):

```
AXIOM and this computer differ, family files, number 4711:
  open a CREATE|RDWR as f1 = f1
  write f1 10 = 10
  lseek f1 4 DATA        Linux 4        AXIOM -22
Again: AXIOM_TWIN="files 4711" cargo test --test twin
```

It goes into `target/twin/<family>-<number>.steps`, which `twin steps` takes. Then the next number: one difference doesn't hide the others. At most 20 are made small in one run, and the test fails with all of them, one for each call and pair of answers.

### `tests/answers/known.txt`

One a line, five parts between tabs: the call and what makes it special, Linux's answer, AXIOM's, why, and where it is written (a spec's number, or `STATUS`). `*` stands for anything within one word. A difference that a line covers is no failure: that step is taken out, and the rest is run again, or little behind it would ever be compared. All steps that the same line could cover go at once, in all numbers together, and there are at most 3 such rounds; what is left then counts as not compared. The test prints how many steps were compared, and fails below 80%. **A line that covered nothing in the night's full run fails it,** so the list gets shorter when something is mended; one whose reason is `linux:either` is left out of that. Nobody adds a line
to make the test pass: it needs a reason that is written down elsewhere.

## Stages

1. **`files`,** the program, comparing, the known list. What it finds is written down first, mended or listed second.
2. **Making small.**
3. **`pipes` and `sockets`.**
4. **`memory`, `signals`, `children`.**
5. **Each night** with new numbers. A find is kept as its small list of steps, `tests/answers/<name>.steps`, which every run repeats from then on. The number alone would forget: it makes other steps as soon as `steps.rs` has a new one.

## Done when

- 200 numbers of each family give no difference that isn't in `known.txt`.
- The nine faults in 23's table "What it did", put back one at a time, are each found within 200 numbers, and made to 5 steps or fewer.
- One of the finds has been mended by somebody who read only what the test said and `AGENTS.md`.

## Tests

- `twin_is_repeatable`: the same number twice here, letter for letter; and the steps through `twin steps`.
- `twin_leaves_nothing_behind`: after each family here, also with children that are stopped and block every signal: no process and no folder is left, also after signal 9 to the test, and no child that ended by 11 has bit 128 in its status.
- `twin_stays_in_its_folder`: the whole run here under `strace -f` when there is one: no path outside `FOLDER` but the program's own start, no signal to a stranger.
- `text.rs` with every step there and back, and with nonsense.
- `attack` isn't touched: it is about harm.

## Open questions

- GitHub's Linux and this computer's differ? Default: the line in `known.txt` gets `linux:either` as its reason, with both versions, and AXIOM may answer as one of them.
- Compare what real programs do as well, with two logs of their calls (22)? Default: later, as a sixth family; a program that behaves differently on its own is the harder half.
- How long may it take in `cargo test`? Default: 60 seconds when nothing is found; the rest at night.

## Documents to write from

- [23, file calls](23-file-truth.md) and [75, calls that say yes](75-calls-that-say-yes.md): what was found by hand, for "Done when".
- Zeller and Hildebrandt, "Simplifying and Isolating Failure-Inducing Input", for making small.
- Linux manual pages of each call in the table.
