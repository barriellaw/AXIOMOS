# 25. A shell that can run scripts

**Status:** Not built.
**Needs first:** nothing.

## Why

**Since 2027-01-01 this is for disks without bash only.** The owner decided that the prompt speaks bash by the real one (118).
What is left here is a shell language of AXIOM's own for a disk that has neither bash nor BusyBox, and for `--script`.
History went to 118. Whoever builds both begins with 118, which moves `shell.rs` into its folder.

`/axiom/shell` is what a person gets in a terminal, and it runs every `--script` and most
tests. It isn't a shell in the sense scripts expect. Run on 2026-12-26:

| Typed | Answer |
|---|---|
| `for i in 1 2; do echo $i; done` | `for: there's no program or command with that name.` |
| `if true; then echo yes; fi` | the same, three times |
| `Y=2` | `Y=2: there's no program or command with that name.` |
| `echo $(echo hi)` | `$(echo hi)` |

`build.rs` links `/bin/sh` to BusyBox when this computer has it, so a `#!/bin/sh` script does
work there. Without BusyBox `/bin/sh` is `/axiom/shell`, and then every such script fails, and
so does any program that uses the C library's `system`. Even with BusyBox, a person who types
a loop at AXIOM's own prompt gets the answers above, and test scripts can't loop (spec 20's
`storm` test was written with one).

Other gaps in `shell.rs`: scripts run line by line, so nothing can span two lines; `$1`,
`$$` and `$!` don't exist; no `<<`; no `[a-z]` in file patterns; background programs can't be
waited for by name; history is lost when the terminal closes.

## In scope

- The shell language as POSIX describes it, except what is listed below.
- The friendly messages, the program finder and the line editor that are there now.
- `jobs`, `fg` and `bg` came with 24 and must keep working.

## Out of scope

- bash's own additions: arrays, `[[ ]]`, `{1..9}`, `<( )`, `function name`. 118 brings them with bash itself. History that is kept: 118.
- `trap` for signals other than `EXIT`, `INT` and `TERM`; `getopts`; `fc`.
- Replacing BusyBox as `/bin/sh` where it exists. It is complete and well tested.

## Design

**Read, then run.** Today `split` reads variables while cutting the line into words, so
`$x` is fixed before the line runs, and a loop body couldn't change. The new shell parses the
whole input into a tree, and expands words each time a command runs.

**The parser says "more" when the input stops early.** The prompt then shows `...` and
reads another line. Scripts are parsed whole commands at a time.

**Forking subshells was turned down.** The shell is written with `std`; forking a process with
threads or locks is unsafe there. `( )` and `$( )` start `/axiom/shell` again with `-c` and
the text, with unexported variables and functions handed over in a file under `/tmp` whose
name is passed as `--state`. It is slower but can't corrupt the parent.

**Starting from an existing shell's source was turned down** by the rule against copying.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/shell/main.rs` | **new** place for `shell.rs`: `main`, `find`, `builtin`, `edit`, running commands |
| `system/userland/src/bin/shell/parse.rs` | **new**. Text to tree. No imports from the rest |
| `system/userland/src/bin/shell/words.rs` | **new**. Expansion, patterns, arithmetic. No system calls: it is given a trait for variables, folders and commands |
| `tests/shell.rs` | **new**. Includes the two by `#[path]` |
| `docs/ARCHITECTURE.md`, `docs/EXTENDING.md`, `AGENTS.md` | The new path, and `HELP` in the shell |

Check that `system/userland/Cargo.toml` finds the program in its new folder; `winrun` and
`dosrun` already live that way.

## Contracts

### Language

- Lists: `;`, `&`, `&&`, `||`, `|`, `!`, new lines, `#`.
- `if elif else fi`, `for in do done`, `while`, `until`, `case in esac` with `|` and `;;`,
  `{ }`, `( )`, `name() { }`, `break n`, `continue n`, `return n`.
- Redirections with an optional number: `<`, `>`, `>>`, `>|`, `<>`, `>&n`, `<&n`, `>&-`, `<<`
  and `<<-` (no expansion when the word is quoted).
- Words, in this order: `~` and `~root`; `$name`, `${name}`, `${name:-w}`, `:=`, `:?`, `:+`
  and each without the colon, `${#name}`, `${name#p}`, `##`, `%`, `%%`; `$(...)` and
  backquotes; `$((...))` on 64-bit numbers with C's operators; splitting by `IFS`; file
  patterns `*`, `?`, `[...]`, `[!...]`; quotes removed.
- `$0` to `$9`, `${10}`, `$@`, `$*`, `$#`, `$?`, `$$`, `$!`, `$-`.
- `name=value` alone sets a variable; before a command it applies to that command.

### Commands inside the shell

The ones there now, plus `:`, `.`, `eval`, `exec`, `export`, `readonly`, `unset`, `set`
(`-e`, `-u`, `-x`, `-f`, `-n`, `--`), `shift`, `read` (`-r`), `test` and `[`, `printf`, `true`,
`false`, `type`, `command`, `wait`, `umask`, `trap`, `alias`, `unalias`, `local`, `times`,
`jobs`, `fg`, `bg`. `export NAME` without a value works. `set` no longer sets variables;
today `set A=1` does, so grep the tests and `docs/` for it first.

Exit codes: 127 not found, 126 found but can't run, 128 plus the signal, 2 for a mistake in
the language.

### Messages

```
This needs a "done" to match "do" on line 3.
"fi" is here, but there was no "if" before it.
A quote was opened on line 2 but never closed.
NAME isn't set.
```

The last is for `set -u`. Messages from a script start with its name and line:
`build.sh, line 4: `. The existing texts stay word for word; tests assert on them.

### Prompt

The second prompt is `...  `, as in 118.

## Stages

1. **Parser and words, on the host.** Nothing in AXIOM changes.
2. **The shell runs trees.** All of today's tests pass unchanged.
3. **Subshells, `$( )`, `<<`, functions, `trap`.**

## Done when

- Each row of the table under "Why" gives the POSIX answer.
- A disk built without BusyBox runs a `#!/bin/sh` script of 100 lines with a function, a
  `case`, a `while read` and a `<<`.
- The host test's table agrees with BusyBox `ash` on this computer for every line.

## Tests

- `tests/shell.rs`: a table of about 150 lines, each run through the two modules with a
  pretend file system. Random bytes never panic and never loop.
- `everyday_linux_programs_agree_with_this_computer`: one script run by `sh` here and by
  `/axiom/shell` inside; compare the output.
- `trouble_is_explained_and_stays_contained`: the four messages.
- No new system calls, so no `attack` steps.

## Open questions

- **`test`, `[` and `printf` exist in BusyBox.** Default: the shell's own always win, as in
  every other shell.
- **Aliases and startup file.** Default: read `/home/.profile` for terminals only.

## Documents to write from

- POSIX.1-2024, "Shell Command Language" and "Utilities".
