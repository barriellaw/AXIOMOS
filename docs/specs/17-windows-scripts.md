# 17. Windows script files (`.bat` and `.cmd`)

**Status:** Not built.
**Needs first:** nothing.

## Why

`exec::identify` (`system/kernel/src/exec.rs`, line 73):

```
if ext == "bat" || ext == "cmd" || ext == "ps1" { return no(Family::Windows, "Windows script", "AXIOM doesn't understand Windows script files yet."); }
```

Many Windows programs are started by a small `.bat` file that sets a few variables and runs
the real `.exe`. AXIOM runs the `.exe` and refuses the file a person would actually
double-click.

## In scope

- A translator, `/axiom/batrun`, that reads `.bat` and `.cmd` files and does what they say.
- The commands and syntax such files commonly use.

## Out of scope

- PowerShell (`.ps1`). It is a full programming language on top of .NET. It stays refused,
  with its own message. What happened when PowerShell 7 was tried is in 119, "Out of scope".
- An interactive Windows prompt. AXIOM's shell is the prompt; `batrun` runs files. The owner wants that
  prompt to understand batch lines one day, as it will bash (118) and Nova (119): in a spec of its own, after this one.
- Windows Script Host (`.vbs`, `.js`).
- Every corner of `cmd.exe`'s quoting. Where real behaviour is odd, do what the common case
  needs and say so in a comment.

## Design

**A new translator, in userland**, routed from `exec::exec` the way Windows and DOS programs
are (`docs/EXTENDING.md`, "Another kind of program altogether").

**It runs programs through the kernel's ordinary `exec`**, so a `.bat` that starts an `.exe`
reaches `winrun`, one that starts a `.com` reaches `dosrun`, and one that calls another
`.bat` reaches `batrun` again, with no special cases.

Turned down: running Wine's `cmd.exe` under `winrun`. `docs/STATUS.md` records that it ran,
but AXIOM would then depend on a file it cannot ship and did not write.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/batrun.rs` | **new** (or a folder with `main.rs` if it passes about 600 lines) |
| `system/userland/src/lib.rs` | Move `unix_path`, `windows_path`, `real_case` and `path_in` from `winrun/base.rs` here, so both translators share one mapping between `C:\...` and AXIOM's paths. `winrun` re-exports them |
| `system/kernel/src/exec.rs` | `Family::Batch`; `identify` returns it for `bat` and `cmd`; `ps1` gets its own refusal; `exec` routes `Family::Batch` to `/axiom/batrun` |
| `system/kernel/src/desktop.rs` | `badge` (line 124) gets an arm for the new family; check the other matches on `Family` |
| `build.rs` | `put` for `axiom/batrun`; a line in `links` (`/bin/batrun /axiom/batrun`); `put` for the sample |
| `system/samples/src/hello-batch.bat` | **new** sample (inside `system/samples/src`, which `build.rs` already watches), put at `programs/hello-batch.bat` |

## Contracts

### Routing

- `identify`: `bat` and `cmd` give `About { family: Family::Batch, label: "Windows script",
  problem: None }`.
- `ps1` gives: `no(Family::Windows, "PowerShell script", "It needs Microsoft's PowerShell,
  which AXIOM doesn't have. Scripts ending in .bat or .cmd do work.")`
- `exec::exec` rewrites the command line to `/axiom/batrun <file> <arguments...>`.

### Reading a file

- Bytes are taken as UTF-8; invalid bytes as Latin-1. A UTF-8 byte-order mark is skipped.
- Lines end with `\r\n` or `\n`. A `^` at the end of a line joins the next line.
- A line starting `@` is not echoed. `echo` is on at the start, so lines are printed before
  they run until `@echo off`.
- `:name` is a label. `::` and `rem` are comments.

### Variables

- `%NAME%` is replaced before a line runs. Names are case-insensitive. `%%` is a literal `%`.
- `%0` to `%9`, `%*`. With modifiers: `%~1` (quotes removed), `%~f1` (full path), `%~d1`,
  `%~p1`, `%~n1`, `%~x1`, and combinations such as `%~dp0` (the script's folder, the most
  used of all).
- `!NAME!` is replaced when a command runs, after `setlocal enabledelayedexpansion`.
- Built in: `%CD%`, `%ERRORLEVEL%`, `%DATE%`, `%TIME%`, `%RANDOM%`, `%COMSPEC%`
  (`C:\axiom\batrun`), `%PATHEXT%` (`.COM;.EXE;.BAT;.CMD`).
- The environment starts as `batrun`'s own, with `PATH` converted to Windows form
  (`C:\bin;C:\usr\bin;C:\programs`). When starting a program, convert `PATH` back.
- Substitution forms `%NAME:old=new%` and `%NAME:~start,length%`.

### Commands

| Command | Notes |
|---|---|
| `echo` | `echo on`, `echo off`, `echo text`, `echo.` for an empty line |
| `set` | `set N=V`, `set N=` (remove), `set /a` (whole-number sums with `+ - * / % ( )` and variables), `set /p N=prompt`, `set` alone lists |
| `setlocal`, `endlocal` | Save and restore variables; `enabledelayedexpansion` |
| `if` | `[not] exist path`, `[not] defined N`, `[not] errorlevel n`, `[/i] a==b`, and `equ neq lss leq gtr geq`; optional `else` |
| `for` | `for %%v in (list) do`, `for /l %%v in (start,step,end) do`, `for /f ["tokens=.. delims=.."] %%v in (file | "text" | 'command') do`, `for /d`, `for /r` |
| `goto` | A label, or `:eof` |
| `call` | `call :label args` (returns at the end of the file or `exit /b`), or `call other.bat` |
| `exit` | `exit [/b] [code]` |
| `shift`, `pause`, `cls`, `title`, `ver`, `color` | `color` is accepted and ignored; `ver` prints `AXIOM OS [Windows script translator]` |
| `cd`, `chdir`, `pushd`, `popd` | `cd /d` accepted |
| `md`, `mkdir`, `rd`, `rmdir`, `del`, `erase`, `copy`, `move`, `ren`, `rename`, `type`, `dir` | The common switches: `/s`, `/q`, `/y`, `/b`. An unknown switch is an error, said plainly |
| `start` | Runs without waiting. `start "title" program args`; `/wait` waits; `/b` accepted |
| anything else | A program: see below |

Joining and redirecting: `a & b`, `a && b`, `a || b`, `a | b`, `( ... )` blocks over several
lines, `> file`, `>> file`, `< file`, `2> file`, `2>&1`. The names `nul`, `con` and `prn`
mean `/dev/null`, `/dev/tty` and `/dev/null`.

### Running a program

Look for the name as given, then with each ending in `PATHEXT`, first in the current folder,
then in each folder of `PATH`; names are matched without regard to case (a helper like
`real_case` in `winrun` does this already; share it). Arguments are passed on unchanged,
even ones that look like paths: `winrun` converts paths where Windows functions take them.

When nothing is found, print what `cmd.exe` prints, since scripts' users know it:
`'<name>' is not recognized as an internal or external command, operable program or batch
file.` and set `ERRORLEVEL` to 9009.

After a program ends, `ERRORLEVEL` is its exit code.

### When something is not understood

`batrun: line <n>: AXIOM's script translator doesn't know '<word>' yet.` on error output,
`ERRORLEVEL` 1, and carry on with the next line, as `cmd.exe` would after an error.

## Stages

1. **Lines, variables, `echo`, `set`, `if`, `goto`, `call`, `exit`, running programs,
   routing.** The sample runs.
2. **`for` in all four forms, blocks, joining, redirection, delayed expansion.**
3. **The file commands and `start`.**

## Done when

- `programs/hello-batch.bat` runs from the shell and by double-click, starts
  `hello-windows.exe` through `%~dp0`, and reports its exit code.
- A `.bat` launcher that came with a real Windows program runs that program. Record which in
  `docs/STATUS.md`.
- A `.ps1` file gets the new message.

## Tests

- `linux_windows_and_dos_programs_run`: run the sample. It should contain: a `for /l` loop
  that sums 1 to 5 with `set /a` under delayed expansion and prints `15`; an `if exist` on
  its own path; `call :label` with an argument; a pipe into `find` only if spec 15 fixed
  `find`, otherwise into `sort`; `"%~dp0hello-windows.exe"` followed by
  `echo code %ERRORLEVEL%`.
- `trouble_is_explained_and_stays_contained`: a `.ps1` file, asserting on `PowerShell`; a
  `.bat` containing one unknown command, asserting the "doesn't know" line and that the next
  line still ran. Check whether that test asserts today's "Windows script files" text
  anywhere before changing it (on 2026-12-26 it did not).
- A script that calls itself without end must stop: limit `call` depth to 512 with
  `batrun: this script calls itself too deeply.`
- No `attack` step: `batrun` is an ordinary program.

## Open questions

- **`cmd.exe` itself started by a script** (`cmd /c something`). Default: `batrun` treats
  `cmd /c rest` and `%COMSPEC% /c rest` as running `rest` as a line.
- **Code pages** (`chcp 65001`). Default: accept and ignore; AXIOM is UTF-8.
- **`%~dp0` ends with a backslash** in Windows. Default: the same, since scripts write
  `%~dp0file` with nothing between.

## Documents to write from

- Microsoft's "Windows Commands" reference, and the output of each command's `/?` help as
  documented there.
