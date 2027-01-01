# 117. Test runs that leave evidence

**Status:** Not built.
**Needs first:** nothing.

## Why

Several agents build AXIOM at once, each with a whole `cargo test` beside the others'. Now and then one test fails, and nobody can say why, because nothing was kept (`docs/STATUS.md`, "Known gaps"):

- `a_hostile_program_cannot_reach_the_kernel` failed once on 2026-12-31, "and what it said wasn't kept". `timers_ring_as_they_do_on_linux` once on 2026-12-30: "What it said wasn't kept, so the reason isn't known". Of 20 whole runs with `AXIOM_READ_ALL=1` five had a failure on 2027-01-01, and a cause wasn't found. The first of these guards the kernel, so "it was luck" is no answer.
- Two tests that use the same word for a file share it. `temp` in `tests/common/mod.rs` makes a name of the process and a word. On 2027-01-01 `told`, `order`, `full` and `odd` in `tests/axiom.rs` were each used by two tests. When two of them run at the same moment, they share a socket or a disk, and both fail.
- The tests that throw nonsense at AXIOM's readers throw the same nonsense each time: their random numbers begin with a number in the source. After the first green run they find only what somebody changed.
- Some rules in `AGENTS.md` could be read off the source ("only `main.rs` makes system calls", "no `unsafe`"), and nothing reads them. They hold today. An agent that breaks one finds out from a reviewer, or never.

## In scope

- A name of its own for every file of a test. What a failed run said, in one folder, with the command that repeats it. Random numbers that can be new each night. A test that checks the rules which can be read off the source.

## Out of scope

- One test many times, and a computer kept busy beside it: `again.sh`, built (101). This spec makes a whole run leave what `again.sh` leaves for one test.
- Finding the causes of the failures named above. With this, the next one can be looked into.
- Measuring speed and days of use: 48. Comparing answers with Linux: 100. Random system calls inside AXIOM (`storm`): 20.
- Rules that need judgment, such as what may be logged and what may hold a borrow. Reviewers keep those.

## Design

**The run keeps itself.** Cargo can start every test through a program of our choice, its runner. Ours copies all that a test prints into a file while it is printed. So nothing depends on how somebody called `cargo test`: also `cargo test 2>&1 | tail -3` leaves everything. Turned down: a script `./test.sh` beside `cargo test`, because whoever forgets it has nothing, and that is the case this is for. Also turned down: a hook for panics in `tests/common/mod.rs`. It misses a test that is ended from outside, and the files that don't use `common`.

**What AXIOM itself said is kept as a file, not only as a part of a message.** Today `attempt_with` and `Drop for Desk` delete the serial line's file, also when the test fails right afterwards, and a check whose message doesn't hold that text loses it.

**A failed run is kept, a passed one is a line.** Only the line says how often a test passes, which is what "one of 20" needs.

**Random numbers stay as they are unless somebody asks.** A red run on GitHub must be red again when it is repeated. New numbers come at night, and the number they began with is in what the run kept.

**Rules are checked by reading the source as text,** with comments and strings taken out. Turned down: clippy or a plug-in for the compiler. AXIOM has no lint step, and these rules are about which file something is in.

## Where it goes

| File | Change |
|---|---|
| `.cargo/config.toml` | **new**. Names the runner |
| `tests/run.sh` | **new**. The runner |
| `tests/seeds.sh` | **new**. The files without QEMU again and again, each time with new numbers |
| `tests/common/mod.rs` | `temp` with a number for each test; `kept_at`; `attempt_with` uses it |
| `tests/common/dice.rs` | **new**. `start` |
| `tests/axiom.rs`, `tests/network.rs`, `tests/iso.rs` | Every file that is given to `-serial file:`, and the picture in `Desk::off`, by `kept_at`; `Drop for Desk`. `a_window_hears_at_once_that_a_sound_ended` leaves its `wtold.data` behind today |
| `tests/run.rs` | **new**. `a_failed_run_is_kept`, and the tests of `temp` and `start` |
| `tests/rules.rs` | **new**. The rules |
| `tests/filter.rs`, `tests/locks.rs`, `tests/notes.rs`, `tests/packets.rs`, `tests/pictures.rs`, `tests/saves.rs`, `tests/services.rs`, `tests/sound.rs`, `tests/squeeze.rs`, `tests/xserver.rs`, `tests/kit.rs`, `tests/files_list.rs`, `tests/apps.rs`, `tests/fetch.rs`, `tests/kept.rs`, `tests/settings.rs`, `tests/font.rs`, `tests/driven.rs`, `tests/crypto.rs`, `tests/names.rs`, `tests/open.rs`, `tests/file_box.rs`, `tests/processor.rs` | Where their numbers begin |
| `again.sh` | `AXIOM_KEEP` for each run |
| `build.rs` | The three `Cargo.lock` that it doesn't watch: `system/loader`, `system/samples`, `system/dos` |
| `.github/workflows/test.yml` | Keeps the folder of a failed run |
| `.github/workflows/nightly.yml` | **new**, unless 48 or 100 made it: a job in it |
| `docs/BUILD_AND_TEST.md`, `AGENTS.md` | Where to look after a failure; the new files |

## Contracts

### Names

`temp(name)` gives `<temporary folder>/axiom-test-<process>-<n>-<name>`. `n` is the test's number: the first time a thread with a name asks, it gets the next one, from 1, and keeps it. The test harness gives each test a thread with the test's name, also with `--test-threads=1` (tried with the pinned 1.98.1).

- **The same word in the same test gives the same path,** as today. Tests rely on it.
- **A thread without a name gets 0.** Tests start such threads and some run scripts in them (`std::thread::scope` around `inside`). They share their words with each other, as today, and never with a test's own thread. So a test that makes a file in its own thread and looks for it from another must hand the path over. Whoever builds this looks through every `spawn` in `tests/` that leads to `temp`.
- The test's name isn't in the path. A socket's path may have 107 bytes on Linux, the longest test name has 58, and `again.sh` has a folder of its own in front.
- Names that are made without `temp`, such as `axiom-letters-` in `tests/font.rs`, have the process in them and are used by one test each. They stay. `axiom-shows.ppm` in `tests/axiom.rs` has neither: it goes through `kept_at`.

### What a run keeps

`.cargo/config.toml`:

```toml
# Keeps what a failed test run said (docs/specs/117-test-runs-that-leave-evidence.md).
[target.x86_64-unknown-linux-gnu]
runner = ["tests/run.sh"]
```

Cargo takes the path as seen from the folder that has `.cargo`, also when it is called in a folder below. It uses the runner for `cargo run` too. **Whatever doesn't lie in a folder `deps` is not a test: `tests/run.sh` then does `exec "$@"` before anything else,** so that `cargo run` has the same process, terminal and exit code as without it. The nested builds in `build.rs` only build, so they never use it.

For a test, `tests/run.sh`:

1. Makes `target/axiom-runs/<date>T<time>Z-<its process>-<test file>/`, such as `20270101T210312Z-4711-axiom`. `target` is the one beside the runner's own `tests/`, wherever it was called from. If it can't, or less than 1 GB is free there, it starts the test **without `AXIOM_KEEP`,** also without one that came from outside, and says so in one line. **A full disk or a missing folder never makes a test fail that would have passed.**
2. Starts the test with `AXIOM_KEEP=<that folder, whole path>`. Its two outputs go on to where they went, each to its own, and both into `output.txt`.
3. Waits for the test, then for the two copies, **for at most 5 seconds:** a virtual computer that a test left behind still has the output open, and would hold them for ever. Then it ends the two copies, or `| tail -3` would still wait for them.
4. Ends with the test's own exit code. When a signal ended the test, the runner ends itself by the same one, so that cargo names it as it does today and ends with 101.

**Control+C ends the test as it does today.** In bash both simple ways are wrong (tried): a test started with `&` doesn't hear it, and for one in front the runner ends too, before it has written anything. So the runner starts the test in front, with a `trap` of its own for 2, 15 and 1 that only notes them, and `about.txt` is there from the start with `when`, `commit`, `with` and `arguments`; the rest comes at the end. One without `ended with:` was killed together with its runner, and its folder stays. The two copies have to live through those signals too, or what the test still prints is lost and it ends by signal 13. These lines do all that:

```bash
got=; trap 'got=2' 2; trap 'got=15' 15; trap 'got=1' 1
exec 8>&1
exec {o}> >(trap '' 1 2 15; exec tee -p -a "$to/output.txt" >&8); a=$!
exec {e}> >(trap '' 1 2 15; exec tee -p -a "$to/output.txt" >&2); b=$!
"$@" >&$o 2>&$e {o}>&- {e}>&- 8>&-; r=$?
exec {o}>&- {e}>&- 8>&-
for _ in {1..50}; do kill -0 $a 2>/dev/null || kill -0 $b 2>/dev/null || break; sleep .1; done
kill -9 $a $b 2>/dev/null
```

Tried on 2027-01-01 with the pinned cargo, bash 5.2 and a small crate: passed, failed with 101, `abort`, 20 MB, `| tail -3` and `| head -1` (without `-p` a copy stops with its reader), a child left behind (5.1 seconds), signals 2 and 15 to the whole group, `cargo run`, and a place where no folder can be made. Before the runner ends itself by a signal it takes its traps off and sets `ulimit -c 0`. What the two outputs said at nearly the same moment can stand in `output.txt` in another order.

**What can't be kept:** the harness holds back what a test prints until that test has ended. When the whole program ends first, by `abort`, a signal or a time limit, `output.txt` has the lines of the harness so far and nothing of the tests that were running (tried: 16 bytes; with `--nocapture` the words are there). The files of `kept_at` are there all the same, and they hold what AXIOM said. A test with a folder and without a line of its own in `output.txt` was probably still running: `about.txt` names these after `was running:`. No option is turned on to change this: with `--nocapture` always on, whole runs would be unreadable.

A test that passed leaves only a line in `target/axiom-runs/all.tsv`, and its folder is deleted. Otherwise the folder stays, `about.txt` is written into it, and the last line on the error output is, with the whole path, because `save-build.sh` runs the tests in a folder of its own:

```
What this run said is in /home/someone/AXIOM_OS/target/axiom-runs/20270101T210312Z-4711-axiom
```

`all.tsv` has one line for each run of a test file, appended in one write, with tabs: date and time in UTC, test file, `passed`, `failed`, or `stopped` when the runner itself noted signal 1, 2 or 15 (such a run says nothing about the test, and doesn't count in "one of 20"), how many tests passed and how many failed (from the **last** `test result:`, because tests run test programs inside AXIOM), seconds, commit, `+` when there were changes that aren't committed, the variables of step "about", the arguments. Tabs and line ends in an argument become spaces. A run in which no test ran leaves no line: `cargo test NAME` starts every test file, and `-- --list` runs none. The commit is read at the beginning, with `git --no-optional-locks`, or an agent that commits meanwhile finds the index locked.

`about.txt`:

```
when: 2027-01-01T21:03:12Z, 812 seconds
commit: 4197172, and 3 files changed
with: AXIOM_READ_ALL=1
arguments: --nocapture
ended with: 101
was running: (only when it ended by itself or by a signal before the end)
failed: a_hostile_program_cannot_reach_the_kernel
busy: 23.10 of 16 processors when it began, 31.52 when it ended; 1204 MB of memory free, 7011 MB swapped out
again: AXIOM_READ_ALL=1 ./again.sh axiom:a_hostile_program_cannot_reach_the_kernel 20 8
```

- **Of the variables only those that begin with `AXIOM_`** are written down, without `AXIOM_KEEP` and without those that `build.rs` sets by `cargo:rustc-env` (26 of them, such as `AXIOM_SYSTEM`): cargo hands them to the runner too. Their names are read from `build.rs`. The others can hold secrets, and GitHub's copy is public.
- `ended with:` is the exit code, or `signal 6`. In `with:` and `again:` each value is written by `printf %q`: somebody will paste that line.
- `failed:` and `again:` have a line for each test in the last list that `output.txt` has under `failures:`, at most 20. The lines `test <name> ... FAILED` look otherwise with `-q`, and with `--nocapture` and one thread. `again.sh` refuses tests that are marked `ignored`: for those `cargo test --test <file> <name> -- --ignored --exact`. Where a run ended without saying so (a signal, `abort`), `failed: none named` and `again:` with `cargo test --test <file>`. For the tests in `src/`, whose file is called `axiom_host`, it is `cargo test --lib`.
- `busy` is from `/proc/loadavg`, `nproc` and `/proc/meminfo`. What can't be read is left out.
- Afterwards at most 20 folders stay: the oldest go, by their names. **Only folders directly in `target/axiom-runs` whose name has exactly that shape are ever deleted,** never through a link, and not one that is younger than a day while its process is still there.

**What AXIOM said.** `kept_at(word, end)` in `tests/common/mod.rs` gives `$AXIOM_KEEP/<test>/<word>.<end>` and makes the folder, or `temp("<word>.<end>")` without `AXIOM_KEEP` and when that folder can't be made: `attempt_with` ends a test whose serial line it can't read. In the thread's name everything but letters, digits and `_` becomes `-`; a thread without a name is `other`.

- `attempt_with`, `desk_of` and the dozen places that start QEMU by themselves (`hard_times`, `tone` and others: look for `-serial`) put the serial line there, and `Drop for Desk`, when the test is failing, a last picture of the screen (`stuck.ppm`, as `again.sh` has it today). With `AXIOM_KEEP` those files aren't deleted by the test. `AXIOM_PICTURES` goes on working.
- A word that is used a second time in one test gets `-2`, `-3`: the start before a restart is often the one that matters.
- **Disks aren't kept.** They are 100 MB and more, hold this computer's libraries, and the command makes them again.
- What was said when nothing failed is deleted with the folder. Before that one whole run may need some 100 MB there (**not confirmed**: measure it, and write the number into `docs/BUILD_AND_TEST.md`).

**`again.sh`** gives each run `AXIOM_KEEP=$to`, the folder it has already. It starts the test file itself, so the runner isn't in the way.

**On GitHub** a step `if: failure() || cancelled()` uploads `target/axiom-runs` as `axiom-runs`. A job that ran out of time or was replaced by a newer one counts as cancelled. The log there is public already, and the folder holds nothing else: output, AXIOM's serial lines, pictures of AXIOM's own screen.

### Random numbers

```rust
/// Where a test's random numbers begin: `n`, unless AXIOM_SEED says to take others. Never 0, which xorshift never leaves.
pub fn start(n: u64) -> u64
/// The same with the seed given, for its test.
pub fn from(n: u64, seed: u64) -> u64
```

- Without `AXIOM_SEED`, or when it is 0, the answer is `n`: every test does exactly what it does today. Otherwise it is `n ^ seed`, stirred once (the finishing steps of `splitmix64`), and 1 in place of 0. What isn't a number from 0 to 2^64 - 1 is an error with a sentence, not 0.
- With a seed, the first call of each test says `random numbers from AXIOM_SEED=<seed>` on the error output, so that it stands in the output of a failed test.
- Files without `mod common` take it with `#[path = "common/dice.rs"] mod dice;`. The ten `struct Dice` stay as they are: they differ in what they offer, and one for all would change what every test throws.
- **It is used where nonsense is made, and only there.** A test that compares with a fixed result, or asserts how many of its trials went well, keeps its number. Before a place is changed its test runs with 200 seeds. One that fails then has found a fault in AXIOM, or has an assertion that held by luck: the first is mended or written down in `docs/STATUS.md`, in a commit of its own, the second gets a reason in a comment and keeps its number.

**Every night** `nightly.yml` checks out `dev` by name, as 100 does, because a job by the clock gets `main` otherwise. It runs the files that use `start` ten times with `AXIOM_NO_SKIP=1` and the packages of `test.yml`, each time with another `AXIOM_SEED` from the clock and the round, `--no-fail-fast`, for at most 60 minutes, and keeps `target/axiom-runs` when something failed. GitHub starts such a file only from the branch `main`, so the owner decides when it gets there; until then `workflow_dispatch` doesn't work either, and the same loop is run by hand: `tests/seeds.sh 10`, which the workflow calls too (**new**, a few lines). It finds the files by looking for `dice::start`, and begins no round that wouldn't end within the time: the longest so far is its guess. **It goes on after a red round, and ends with 1 if any round failed or didn't build:** a plain loop ends as its last round did, and a fault found in the second of ten would go unseen.

**A seed that found something becomes a test with its number in the source,** in the commit that mends the fault.

### Rules read off the source

`tests/rules.rs`, without QEMU. It takes comments, strings and letters in quotes out of each file, so that a word in a comment counts for nothing, and looks at whole words. `use std::{fs, io}` counts as `std::fs` and `std::io`.

| Rule | Files | What may not be there |
|---|---|---|
| Only `main.rs` makes system calls | Every `.rs` but `main.rs` in `xserver`, `unpack`, `fetch`, `open`, `get-brave`, `file-box` and `services` under `system/userland/src/bin/`; all of `system/userland/src/picture/`; `system/userland/src/squeeze.rs`; `canvas.rs`, `look.rs`, `ui.rs` in `system/userland/src/kit/` | `unsafe`, `extern`, `libc`, `syscall`, `asm!`, `Instant`, `SystemTime`, `print!`, `println!`, `eprint!`, `eprintln!`, and of `std` the parts `fs`, `net`, `process`, `env`, `thread`, `time`, and `os` but for `os::unix::ffi` |
| It imports nothing from the kernel | `acpi.rs`, `filter.rs`, `rooms.rs`, `name.rs`, `lock.rs`, `net/wire.rs`, `net/tcp.rs`, `settings/text.rs`, `save/format.rs`, `snd/mix.rs`, `driven/words.rs`, `notes.rs` in `system/kernel/src/`; `system/zone.rs`, `system/keys.rs`, `system/apps.rs`, `system/list.rs`, `system/kept.rs`; `system/font/truetype.rs` | The same, and `crate::` and `super::`. Two exceptions: `super::wire` in `tcp.rs`, `crate::draw` in `notes.rs` |
| No `unsafe` in cryptography | `system/crypto/src/` | `#![forbid(unsafe_code)]` has to be there |
| `build.rs` watches every source | Every file that git knows under `system/` | One that no `cargo:rerun-if-changed` covers |
| The guides know every test file | `tests/*.rs` | One without a row in the map of `AGENTS.md` |

- **A new file in one of the folders is under the rule by itself.** Folders are read, not lists of files. A list has only the single files, and one that is gone fails the test.
- All of this holds on 2027-01-01 but for one thing, by a trial in Python on 46 files: `build.rs` doesn't watch `Cargo.lock` of the loader, the samples and the DOS programs. So a changed library there doesn't build anew.
- A message names the file, the line, the rule and where it is written: `system/userland/src/bin/unpack/boxes.rs:41: std::fs. Only main.rs makes system calls in unpack (AGENTS.md).`
- An exception is a row in the test with its reason. There is no sign in the source that turns the check off.

## Stages

1. **Names.** `temp` with its number. The four shared words need no other change.
2. **What a run keeps.** The runner, `kept_at`, `again.sh`, GitHub.
3. **Rules.** `tests/rules.rs`, and the three files in `build.rs`.
4. **New numbers.** `start`, file by file, then the nightly job.

Each is of use alone. An agent looks into `target/axiom-runs` of its worktree before it removes that (step 7 of "From a stage to a commit" in `docs/specs/README.md`): it goes with it. 2 before 4, or a seed that finds something is lost again.

## Done when

- **Break it on purpose:** a failing assertion is put into one test of `tests/axiom.rs`, and `cargo test >/dev/null 2>&1` is run whole. One folder under `target/axiom-runs` has the whole output and AXIOM's own log of that test, and its `again:` line, pasted, fails in the same way.
- `cargo run`, `cargo run -- --script FILE` and its exit code are as before, with the keyboard, and stopped with Control+C.
- Ten whole runs in a row with nothing broken leave ten times as many lines in `all.tsv` as cargo says `Running` for files in which a test ran, no folder, and nothing of theirs in the temporary folder.
- 200 seeds have gone through every file that uses `start`.

## Tests

- In `tests/rules.rs`, tests of the tools themselves, on texts in the test: words in comments (also nested ones), in strings with `\"`, in `r#"…"#`, beside `'"'` and beside a lifetime; `use std::{collections::HashMap, fs}`; `unsafely`. Each rule finds a made-up file that breaks it.
- `temp`: two threads with different names get different paths, one gets the same twice, and a path with the longest word in use and the folder of `again.sh` has at most 107 bytes.
- `a_failed_run_is_kept`: copies `tests/run.sh` and `build.rs` into a folder of its own and starts that copy (with the real one, its tidying would delete real evidence), with a small script in a folder named `deps`. It passes, fails with 101, ends by signal 6, prints 20 MB, prints on both outputs, leaves a child behind that holds the output for 30 seconds, gets Control+C (2 to its whole group) in the middle, started by `env --default-signal=INT` (whoever runs `cargo test &` from a script has that signal turned off, and all below it), and has a place where no folder can be made. Each time: the exit code, what came through, what was kept, and how long it took. With 25 old folders, one of them a link to a folder outside and one named otherwise: 20 stay, and those two aren't touched. Then the same with a real harness: a test in `tests/run.rs` marked `ignored` prints a word, makes a file by `kept_at` and calls `abort`. The file is kept, the word isn't, and `about.txt` names the test after `was running:`. An `AXIOM_` variable is written down, one with the value `a b;echo HARM` so that pasting does no harm, one named `SECRET` isn't, nor is `AXIOM_SYSTEM`.
- `from`: with 0 it is `n`; never 0 over a million seeds, `n` itself among them.
- No `attack` step: nothing in the kernel changes.

## Open questions

- Should a passed run's output be kept too? Default: no. The line in `all.tsv` is enough, and the next question is always about a failure.
- Does the progress of tests lose its colours, because the output isn't a terminal any more? It does. Default: accept it. `cargo test -- --color always` brings them back.
- Should `cargo test` go on after a test file that failed? Default: no change. Cargo stops there; whoever wants all of them adds `--no-fail-fast`, as the nightly job does.
- Another computer than x86-64 Linux as the builder? Default: there the runner isn't used, and everything is as today.

## Documents to write from

- The Cargo book, "Configuration", `target.<triple>.runner`, and "Config-relative paths".
- The rustc book, "Tests", for the harness: its threads' names and `--test-threads`.
- `unix(7)` for the length of a socket's path; `proc(5)` for `loadavg` and `meminfo`.
- [101, driving AXIOM](101-driving-axiom.md), "Contracts", for `again.sh`.
