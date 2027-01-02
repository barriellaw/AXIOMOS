# Specs

One file per part of AXIOM, built or not; each one's status line says which. `docs/ROADMAP.md` lists them, says which
depend on which, and holds the decisions several of them share.

## Before you build from a spec

0. Pick a stage from "What can be started now" in `docs/ROADMAP.md`. If others are building too, look
   there for the files you would share.
1. Read `AGENTS.md`. Its kernel rules apply to every spec that touches `system/kernel/`.
2. Read the spec's "Needs first" line. If that part is not built, build it first or stop.
3. A spec names real files, functions and line numbers as they were on 2026-12-26 (commit
   `7710354`; specs 22 to 36 at `9b17f8e`; 37 to 62 at `cbe00a4`; 63 to 74 at `09e55e1`; 75 to 82 at `02dfb36`; 83 to 96 at `694f24f`; 97 to 105 at `93fc600`; 106 to 111 at `9bfff6f`; 112 to 117 at `4197172`; 118 and 119 at `314c224`). The code moves. If a name is
   gone, find where it went before going on; do not
   recreate it.
4. Build one stage at a time. Each stage ends in something that runs and has a test. Commit
   when a stage's tests pass.
5. An open question has a default. Take the default, say so in the commit message, and carry
   on. Do not stop to ask.
6. When a stage is done, update `docs/STATUS.md` with the program that ran, and
   `docs/ARCHITECTURE.md` and `docs/EXTENDING.md` where the spec says so.

## From a stage to a commit

So that several agents, who can't see each other, build without undoing each other's work.

1. **Choose.** `cargo test --test docs what_to_build_next -- --ignored --nocapture` prints what can be
   started and how many specs wait for each. "What can be started now" in the roadmap says which files
   two of them share.
2. **Claim it.** Look first: `git branch --list 'spec-*'` and `git worktree list`. Then
   `git worktree add ../AXIOM_OS-spec-NN -b spec-NN-stage-N dev`. The branch is the claim: a stage with a
   branch is taken. One that has had no commit for 7 days may be taken over; say so in the first commit.
3. **Read** the spec whole, then the specs it names under "Needs first", then the functions it names.
   Say in the commit message what had moved.
   **Then have a fresh agent read it,** who gets only the repository and the spec: what would it change for this
   stage, what must it guess, what contradicts another spec, what can't work or is open to attack? Mend the spec
   first, in a commit of its own. `cargo test --test docs` finds none of that: it only checks that the papers
   agree. All of 75 to 82 passed it, and such readers still found serious faults in each, among them
   a teacher's secret key that every pupil could read. All eight were read a second time after
   mending; in 76, 77, 78, 80, 81 and 82 the new readers again found things that would have stopped
   a builder or done harm. **What was mended after that hasn't been read by anyone new,** and of 01
   to 74 no such reading is written down. 97 to 105 and stage 7 of 48 were read twice in the same way on 2026-12-30.
   The second readers found serious faults in eight of the nine: only 97 and 48's stage had none. All were
   mended. **Nobody new has read them since either:** begin with a reader of your own.
   The same goes for 106 to 111, read twice on 2026-12-31: the second readers found serious faults in all six.
   112 to 117 were read twice on 2027-01-01, and there too the second readers found serious faults in all six: a check of
   signatures that took forged sums, a package that could start programs by itself, a certificate that passed because the
   program said what time it was. Nobody new has read them since.
4. **Work in this order:** a test that fails for the reason the spec gives; the code; the step in
   `attack`, seen failing without the check; `cargo test` whole; the papers last. Two agents' `cargo test`
   at once can make each other's time limits run out: before you call a test broken, run it alone.
5. **Keep to the stage.** Something else that is wrong goes into "Known gaps" in `docs/STATUS.md`, not into
   your change.
6. **Stop and say so** when: a contract in the spec can't be kept as written; the same test has failed
   after three different attempts; it needs a person, a real PC, money, a name or a secret key; or it would
   break a promise in `docs/MAIN_OS.md`. An open question is no reason to stop: take its default.
7. **Finish:** bring in `dev`, run `cargo test` again, set the spec's status line, the roadmap's row and
   `docs/STATUS.md`, then merge into `dev`. Remove the worktree and the branch: that frees the stage.

The last commit's message ends with these four lines, or the hand-over is not complete:

```
Ran: <what ran inside AXIOM, with its version>
Not run: <what the spec asks for and nobody has done, such as the reference PC>
Guessed: <each default taken, and each thing the spec left open>
Next: <the stage that can follow, or none>
```

## What every spec contains

| Section | Holds |
|---|---|
| Status line | `Not built`, or `Stage N built` with the commit |
| Needs first | Spec numbers. **Before the first semicolon or full stop:** needed before stage 1. After it: needed by a later stage, which is named |
| Needed by | Specs that stand on this one, or `none`. May be left out |
| Why | What a person cannot do today, and the evidence in the code |
| In scope, out of scope | The edges. Out of scope items say where they go instead |
| Design | The approach, and the alternative that was turned down with the reason |
| Where it goes | Files to change and files to create. New files are marked **new** |
| Contracts | System-call numbers, layouts, error numbers, and any text a person sees, word for word |
| Stages | Ordered steps, each ending in something that runs |
| Done when | Checks someone else can repeat |
| Tests | The test function, the script, the strings to assert, and the `attack` steps |
| Open questions | Each with a default |

## Rules for the code a spec leads to

These repeat `AGENTS.md` where specs most often meet them.

- Every address a program supplies goes through `mem::user`, `mem::user_mut`, `mem::get`,
  `mem::put` or `mem::cstr`. After anything that waits, check the buffer again with
  `mem::still`.
- Never hold a `Global::get()` reference across `task::block()`, `task::yield_now()` or a call
  that uses the same global.
- A system call that takes an address or a size gets a step in `attack` in `tests/axiom.rs`
  that passes a kernel address and a size that wraps round. Check the step fails without your
  change.
- A new source folder under `system/` needs a `cargo:rerun-if-changed` line in `build.rs`. A
  new file on the disk needs a `put` line there.
- Error numbers are Linux's, positive, in `Err`.
- Text a person sees says what happened and why in plain words. Follow `exec::identify`.
- Do not copy code from Wine, ReactOS, Linux or any other project. Write from public
  documentation and standards. The two exceptions are decisions 1 (cryptography) and 14 (graphics cards) in
  `docs/ROADMAP.md`, for code under MIT, BSD or Apache 2.0, each piece recorded. Each spec names the documents to use.
- Do not describe anything as working until a program that was not written for the purpose has run
  inside AXIOM.
- A part for real hardware has two sets of checks: a test in QEMU, and a list to go through by hand
  on the reference PC (spec 37). Say which was done. An agent can't do the second; it asks the
  owner.
- Keep the promises in `docs/MAIN_OS.md`. No spec may break one.

## Writing or changing a spec

- Keep the sections above, in that order.
- Name the exact function and file. Check each name against the code before writing it.
- If a gap has no evidence in the code, in `docs/STATUS.md` or in a check of `docs/MAIN_OS.md`, it
  does not get a spec.
- Give out AXIOM's own system-call numbers, window events and permission names only through the lists
  in `docs/ROADMAP.md`.
- A new spec needs a gate and a check that someone else can repeat in `docs/MAIN_OS.md`, and a row
  in `docs/ROADMAP.md`.
- If you couldn't confirm a fact from outside, write **Not confirmed** beside it, and where to look.
- Run `cargo test --test docs`. It checks sections, links, numbers, and that this folder and the
  roadmap say the same.
