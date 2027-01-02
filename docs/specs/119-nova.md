# 119. Nova, AXIOM's own language

**Status:** Not built. The language itself, v0.1, is being built in its own repository since 2027-01-01, when the owner said to start. Stage 1 here needs that first.
**Needs first:** 118; 41 for real work side by side; 28 for `delete` that can be taken back.

## Why

The owner wants AXIOM to have a programming language of its own in plain words, which its shell understands beside bash. What a person can't do today: write a script for AXIOM without learning bash, whose mistakes are silent. A name with a space in it becomes two, a variable that isn't set is nothing, and after a command that failed the next one runs.

**On 2027-01-01 the owner gave the language a repository and a website of its own,** because it is to run on Linux, macOS and Windows too. In this folder it lies in `nova/`, which git ignores here, as it does `site/`. Its papers are there, in `nova/docs/`: the language, its kinds, commands and the prompt, how it is built, v0.1 to v1.0, and why each thing was decided. **This spec has only what ties Nova into AXIOM.** What it said about the language itself before is in this file's history, at `1b9a9b4`; where it differs, Nova's papers are right.

## In scope

- Which Nova AXIOM has, how it gets here, and how it is built and put on the disk.
- `.nova` files that start by their name and by a double-click.
- Nova at the prompt, beside bash: how the shell, bash and Nova talk to each other.
- What only AXIOM has: settings, timed jobs, the bin, later windows.

## Out of scope

- The language, its compiler and its tools: Nova's own repository.
- Windows batch files: 17 runs them as files. Typing them at the prompt comes after that, in a spec of its own.
- **PowerShell.** Tried on 2027-01-01: PowerShell 7, as Microsoft makes it for Linux, starts in AXIOM and ends with `Failed to create CoreCLR, HRESULT: 0x8007FF02`. Just before, it asked for call 149 (`mlock`), which AXIOM doesn't have, and for 324 (`membarrier`), which it refuses. Whether these are the reason isn't known. It takes 178 MB, so it would be an app to install, not a part of AXIOM.

## Design

**AXIOM names one exact Nova.** A file in this repository has the address and the commit. `get-nova.sh` gets that one into `nova/`. So a commit of AXIOM always means the same disk, though the language goes on by itself. Turned down: a git submodule (everybody who clones AXIOM would meet it, and `nova/` is to be ignored here); a copy of Nova's code in this repository (two places to change); a finished program to download (nobody could check what is in it).

**Nothing is fetched while building.** `cargo build` never uses the network, and that stays so: without `nova/` it builds an AXIOM without Nova, and says so in one line.

**Nova stays a program of its own, `/axiom/nova`, also at the prompt.** The shell keeps one running behind it, as it keeps bash (118). It needs no inner terminal: it has the window's own, and a pipe each way. Whatever goes wrong in a Nova program then can't take the terminal with it.

**Nova decides which language a line is,** not the shell: it knows its own words and names, and the rules are the same on every system. The shell tells it what bash thinks. Without Nova on the disk every line is bash's.

**The machine code comes from Cranelift,** from Nova's v0.5 on. The owner decided this on 2027-01-01, in place of a generator of our own, which may come later. Cranelift's code was tried inside AXIOM that day: one loop took 0.52 s, in Rust 0.46 s. It is a library for a program, like those of `fetch`: nothing of it gets into the kernel, and `system/` doesn't name it.

## Where it goes

| File | Change |
|---|---|
| `system/nova.txt` | **new**. The address and the commit of the Nova that AXIOM has |
| `get-nova.sh` | **new**. Gets it into `nova/`, or says what is different there |
| `build.rs` | Builds `nova/` as it builds `system/userland`, a static Linux program, if it is there; `put` for `axiom/nova`, link `/bin/nova`; its licences beside the others |
| `save-build.sh` | Builds from the commit in `system/nova.txt` only, and adds that source to what is published with a build |
| `.github/workflows/test.yml` | `./get-nova.sh` before the tests |
| `system/kernel/src/exec.rs` | `Family::Nova` for files that end in `.nova`, routed to `/axiom/nova` |
| `system/kernel/src/desktop.rs` | `badge` gets an arm |
| `system/userland/src/bin/shell/main.rs`, `system/userland/src/bin/shell/nova.rs` | **new** (the first from 118). Keeps Nova, asks it, hands it lines |
| `tests/axiom/nova.rs` | **new**. What is under "Tests" |
| `AGENTS.md`, `docs/ARCHITECTURE.md`, `docs/EXTENDING.md`, `docs/BUILD_AND_TEST.md` | The new parts, and the rules below |

## Contracts

### Which Nova

`system/nova.txt` has two lines: `https://...` and 40 hexadecimal digits. `get-nova.sh`:

| `nova/` | |
|---|---|
| isn't there | Clones the address, goes to that commit, and checks that this is the one it has |
| is at that commit, without changes | Says so. Ends with 0 |
| is anything else | **Changes nothing:** somebody works there. Says which commit it has and which AXIOM wants. Ends with 1 |

`cargo build` takes `nova/` as it is, so that both can be worked on at once, and says when it isn't the one in `system/nova.txt`. `save-build.sh` refuses to go on if that commit can't be got. Raising the commit is a commit of its own here, after all of AXIOM's tests have run with it.

Without Nova: `This AXIOM was built without Nova.` Its tests print `SKIPPED`, also with `AXIOM_NO_SKIP=1`, as those of large programs by others do. `save-build.sh` sets `AXIOM_NEEDS_NOVA=1`, and then they fail.

### A `.nova` file

Started by its name, by a double-click (a Terminal that stays open, as for other programs) or from a service. A first line `#!` counts before the ending. The kernel reads nothing in it.

### Between the shell and Nova

`/axiom/nova --keep 1` is started when the shell shows its first prompt, beside it, so that nobody waits; a line typed before it is ready waits for it at most 2 seconds and is bash's after that. It stays. `1` is the version of what follows; a Nova that doesn't know it ends with 2, and the shell goes on without it. Requests come on file 9, answers go out on 8. Both are closed in every program that Nova starts. Each is a word, a space, the number of bytes that follow, a line end, and the bytes.

| Request | Bytes | Answer |
|---|---|---|
| `how` | What `bash -n` made of the text (`whole`, `open`, `no`), then what would start for its first and second word, each with a zero byte: what bash says (`type -t`), or `found` when only AXIOM's finder knows a program of that name, for Windows or DOS too, or `none`; then the text | `nova`, `bash`, `open`, or `ask` with the two sentences for the person |
| `run` | The text | `done`, with the code and the folder |
| `folder` | A path, any bytes | `done` |
| `set` | `NAME=value`, any bytes | `done` |
| `names` | What was typed before Tab | `names`, each with a zero byte |

- Longer than 16 MB is refused. An answer that the shell can't read counts as the end of Nova.
- **It is in front of the terminal while a line runs,** and the shell takes the terminal back afterwards. If it ends: `Nova ended while it ran that line. Its names are gone.`, and the next line starts a new one.
- **Control+C** ends the line; names stay. Nova looks for it at the end of each turn of a loop and at each call. `stop` ends the line too, not the terminal.
- **Control+Z does nothing while a Nova line runs.** Nova doesn't hear it, and wakes a program of its own that was stopped. Jobs are bash's.
- **Folder and environment.** The shell tells each of them where the other went, before its next line. Before a Nova line that follows a bash line it asks bash for what it exports (`ask` of 118), and hands over what is new.
- **`share X`** in Nova gives bash a variable, by `set` of 118: texts, numbers, truths, sizes and files. Where bash keeps the name `readonly`, that is a problem of the kind `Refused`. None of this changes `$?`.
- **Nobody is asked** in a script, after `-c`, in a service or from a pipe. There a file's `#!` or its ending says it, and without either it is for `/axiom/shell`, as today.

### What only AXIOM has

Functions of Nova's module `axiom`. Elsewhere each is a problem: `This needs AXIOM OS.`

| Function | |
|---|---|
| `axiom.setting("clock")`, `axiom.change_setting("clock", "24")` | One line of `/etc/axiom/settings`, as the Settings window does (14). A name or value that 14 doesn't know is a problem |
| `axiom.schedule(file, "03:30")`, `axiom.unschedule(file)` | A job (63), by `services add`, whose words for a time it takes: `"sun 03:30"`, `"sign-in"`, `"every 6 hours"` |
| `delete` | To the bin of 28 once that is built. Until then for good, and `nova check` says so |
| `axiom.window` | With the kit of 35. Written down here before its stage |

### Safety

- A Nova program may do what its user may. It is no cage: 51 and 73 are for that.
- The kernel learns one ending and nothing else. Nothing of Nova runs in it.
- Once 50 is built, `/axiom/nova` can't be replaced by a person's program; until then neither it nor the shell is safe from one.

## Stages

1. **On the disk:** `system/nova.txt`, `get-nova.sh`, the build, `.nova` files. Needs Nova's v0.1. It uses nothing of 118; that 118 comes first is the owner's choice of order.
2. **At the prompt:** `--keep`, both languages, the question. Needs 118 and Nova's v0.2. **From here on it is what the owner asked for first.**
3. **What only AXIOM has:** settings and timed jobs.
4. **Machine code:** Nova's v0.5 inside AXIOM, with all its tests in both engines there.
5. **Windows,** with the kit of 35. How that looks in Nova is written down in this spec before.

## Done when

- A fresh clone of AXIOM builds and passes its tests without `nova/`, and after `./get-nova.sh` with it.
- The program on the first page of Nova's language paper does what it says inside AXIOM, with photos whose names have spaces, quotes and line ends.
- Three scripts that the owner picks when stage 2 begins, bash before, are in Nova and in use in AXIOM, one of them as a timed job (63).
- Of 200 lines at the prompt, collected from people and half of them bash, none goes to the wrong language, and at most 10 lead to a question.
- From Enter to what a one-line program prints: at most 30 ms, with Nova already kept. The first prompt comes no later than without Nova.

## Tests

- In `tests/axiom/nova.rs`: `nova_runs` (by name, by a double-click, as a service, with arguments that aren't text), `novas_own_tests_pass_here` (its `tests/programs`, inside AXIOM), `nova_and_bash_share_a_prompt`, with Control+C in a loop without end, the question answered by 1, 2 and Enter, `share`, `cd` seen by both, and Nova ended by force in the middle of a line.
- `the_shell_works_without_nova`: no `/axiom/nova`, one that ends at once, one that answers nonsense, one that never answers.
- `get_nova_keeps_to_its_own`: a `nova/` with changes, one at another commit, and one that is somebody else's folder stay as they are.
- `attack`: a file `x.nova` full of nonsense, and one of 17 MB, are refused in words.

## Open questions

- Is Nova's repository public? Default: no, until the owner says so. Then GitHub's tests of AXIOM run without Nova, and say so. Before a disc with Nova goes out, its source has to be there for everybody who gets the disc.
- May the shell remember an answer to "two ways"? Default: no. The same word can mean the other thing in the next line.
- Does a double-click on a `.nova` file run it or show it? Default: run. 51 asks before a program from the Internet starts.
- Who has looked whether the name is free? Default: nobody, **Not confirmed**; to be done before Nova is published.

## Documents to write from

- Nova's own papers, in `nova/docs/`: `SHELL_SPECIFICATION.md` for the prompt, `LANGUAGE_SPECIFICATION.md`, `ARCHITECTURE.md`, `DECISIONS.md`.
- 118, "Contracts", for the requests to bash.
