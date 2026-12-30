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
- Mending what is found. Each is a small change of its own, or belongs to the spec that has that call.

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
| `.github/workflows/nightly.yml` | **new**, unless 48 made it. An hour each night with new numbers |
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
- **The same number makes the same steps everywhere.** What to do next is chosen by the picture that `twin` expects, never by what a call answered: otherwise one difference would change all that follows. After a call that failed where the picture expected otherwise, the picture is what it was before.
- **One process for each run,** ended by its own alarm after 10 seconds: ` = still waiting after 10 seconds`. A signal that ends it is printed by the parent.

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
| `files` | open with every flag 23 knows, read, write, `pread`, `pwrite`, `lseek` with all five ways, `ftruncate`, `rename` and its flags, links, folders, listing, `dup` and its kin, `fcntl`, locks between two open files, modes that leave the owner every right |
| `pipes` | pipes, named ones, `eventfd`, full and empty, one end closed, `poll`, `select`, `epoll` with every flag, `splice` once there is one |
| `sockets` | local ones of three kinds, pairs, names in the folder and without one, passing files, half closed, `MSG_` flags, sizes |
| `memory` | `mmap` of files and nothing, private and shared, over what is there, `mprotect`, `munmap` in the middle, `mremap`, `madvise`; then touching, with a handler that prints signal, code and place |
| `signals` | handlers with every flag, blocking, waiting, those that interrupt a call, stopping and going on; to itself and its own children only |
| `children` | `fork`, `vfork`, `execve` of itself, ending, `wait4` and `waitid` with every flag, groups and sessions, what is kept over `execve` |

### Safe here

- **A fixed list of calls,** those in the table. No step makes a call by a number that came out of the seed.
- **Names come from ten words,** never with `/` or `..`. Links lead only to those words. All are opened relative to `FOLDER`, whose number `twin` opens first; it changes into it and never out. `twin` refuses to run when `FOLDER` isn't empty, isn't its user's, or is `/`, the home or a folder with a `.git`.
- **Signals go only to itself and to children it has a number for and hasn't asked about,** never to 0, -1 or a group it didn't make.
- **Limits before the first step:** files 16 MB, open files 64, memory 1 GB, processor time 10 seconds, no core file. 32 children at most, counted by itself; `RLIMIT_NPROC` counts the whole user and would break other programs.
- No devices, no `mount`, no change of user, no `sysctl`, no network, nothing in `/proc` but its own.
- Run as root on Linux it stops: `twin doesn't run as root, except in AXIOM.` It knows AXIOM by call `0xA008`, which Linux answers with 38.

### The test

`tests/twin.rs`, for each family: numbers 1 to 200 with 200 steps each, in **one** start of AXIOM: the script runs them all and prints. Here each runs in a new folder in `/dev/shm`, because AXIOM's files are in memory too and `/tmp` may be on a disk that answers otherwise.

1. The first line that differs is the find. All after it is thrown away.
2. **Made small:** from the steps up to there, one is left out at a time, for all of them; here that takes a second, in AXIOM one start for the whole lot. Of those that still end with the same call and the same two answers, the shortest goes on. Until none gets shorter, or 6 starts.
3. **What is said:**

```
AXIOM and this computer differ, family files, number 4711:
  open a CREATE|RDWR = f1
  ftruncate f1 10 = 0
  lseek f1 4 DATA        Linux 4        AXIOM -6
Again: cargo test --test twin again -- files 4711
```

It goes into `target/twin/<family>-<number>.steps`, which `twin steps` takes. Then the next number: one difference doesn't hide the others. At most 20 are made small in one run, and the test fails with all of them, one for each call and pair of answers.

### `tests/answers/known.txt`

One a line, five parts between tabs: the call and what makes it special, Linux's answer, AXIOM's, why, and where it is written (a spec's number, or `STATUS`). `*` stands for anything within one word. A difference that a line covers is no failure, and that seed is cut there. **A line that covered nothing in a full run fails the test,** so the list gets shorter when something is mended. Nobody adds a line
to make the test pass: it needs a reason that is written down elsewhere.

## Stages

1. **`files`,** the program, comparing, the known list. What it finds is written down first, mended or listed second.
2. **Making small.**
3. **`pipes` and `sockets`.**
4. **`memory`, `signals`, `children`.**
5. **Each night** with new numbers. A find becomes a line in `tests/answers/seeds.txt`, which every run repeats from then on.

## Done when

- 200 numbers of each family give no difference that isn't in `known.txt`.
- The seven faults of 23, put back one at a time, are each found within 200 numbers, and made to 5 steps or fewer.
- One of the finds has been mended by somebody who read only what the test said and `AGENTS.md`.

## Tests

- `twin_is_repeatable`: the same number twice here, letter for letter; and the steps through `twin steps`.
- `twin_stays_in_its_folder`: the whole run here under `strace -f` when there is one: no path outside `FOLDER` but the program's own start, no signal to a stranger.
- `text.rs` with every step there and back, and with nonsense.
- `attack` isn't touched: it is about harm.

## Open questions

- GitHub's Linux and this computer's differ? Default: the line in `known.txt` gets `linux:either` as its reason, with both versions, and AXIOM may answer as one of them.
- Compare what real programs do as well, with two logs of their calls (22)? Default: later, as a sixth family; a program that behaves differently on its own is the harder half.
- How long may it take in `cargo test`? Default: 60 seconds in all; the rest at night.

## Documents to write from

- [23, file calls](23-file-truth.md) and [75, calls that say yes](75-calls-that-say-yes.md): what was found by hand, for "Done when".
- Zeller and Hildebrandt, "Simplifying and Isolating Failure-Inducing Input", for making small.
- Linux manual pages of each call in the table.
