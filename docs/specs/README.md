# Specs

One file per part of AXIOM, built or not; each one's status line says which. `docs/ROADMAP.md` lists them, says which
depend on which, and holds the decisions several of them share.

## Before you build from a spec

0. Pick a stage from "What can be started now" in `docs/ROADMAP.md`. If others are building too, look
   there for the files you would share.
1. Read `AGENTS.md`. Its kernel rules apply to every spec that touches `system/kernel/`.
2. Read the spec's "Needs first" line. If that part is not built, build it first or stop.
3. A spec names real files, functions and line numbers as they were on 2026-12-26 (commit
   `7710354`; specs 22 to 36 at `9b17f8e`; 37 to 62 at `cbe00a4`; 63 to 74 at `09e55e1`). The code moves. If a name is
   gone, find where it went before going on; do not
   recreate it.
4. Build one stage at a time. Each stage ends in something that runs and has a test. Commit
   when a stage's tests pass.
5. An open question has a default. Take the default, say so in the commit message, and carry
   on. Do not stop to ask.
6. When a stage is done, update `docs/STATUS.md` with the program that ran, and
   `docs/ARCHITECTURE.md` and `docs/EXTENDING.md` where the spec says so.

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
  documentation and standards. Each spec names the documents to use.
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
