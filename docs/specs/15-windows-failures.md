# 15. The Windows programs that failed

**Status:** Not built.
**Needs first:** nothing for three of the four; 09 for signtool.

## Why

`docs/STATUS.md` names four Windows programs that were tried and did not run:

| Program | What the record says |
|---|---|
| Wine's WordPad | "missing window parts" |
| Wine's Task Manager | "exits with an error" |
| Wine's `find` | "rejects its switch" |
| signtool | "needs MFC" |

Each is a known, repeatable failure with a program in hand. Fixing a named failure is the
cheapest way to widen what AXIOM runs, and each fix usually unblocks other programs with the
same need.

This spec is different from the others. The record above is one line per program and the
causes below marked **guess** have not been confirmed. The first step for each program is to
find out, and the spec says how.

## In scope

- A repeatable way to diagnose a failing Windows program.
- The four programs.

## Out of scope

- Anything the diagnosis shows to be a different roadmap item (for example networking). Note
  it in `docs/STATUS.md` and stop there for that program.
- Copying Wine's implementation of the missing parts. Wine's *programs* are used as test
  subjects only.

## Design

**Diagnose before building.** For each program:

1. Run it from AXIOM's terminal with `export AXIOM_TRACE=1` first
   (`docs/EXTENDING.md`, "A Windows function").
2. Write down, in the spec's table below, exactly what it printed: any
   `needs the Windows function <name>` line, each `[asked for NAME, not there]`, each
   `[raised 0x...]`, and its exit code.
3. If it shows a window, describe what is missing compared with the same program on Windows
   or under Wine.
4. Only then pick the files to change.

**Build the general thing the program needed, not a special case for the program.** A missing
control goes in as a control any program can use.

## Where it goes

All in `system/userland/src/bin/winrun/`, by the table in `docs/EXTENDING.md`:

| Need | File |
|---|---|
| Processes, snapshots, system information | `kernel.rs` |
| Command line and argument handling | `kernel.rs` (`GetCommandLineW`), `crt.rs` (`__getmainargs`, `__wgetmainargs`, `_get_wide_winmain_command_line`) |
| Window classes and controls | `gui.rs`, `res.rs` |
| A new group of controls large enough to stand alone | a **new** file with its own `api!` block, registered where the other tables are joined in `main.rs` |

## The four programs

### Wine's `find`

- **Record:** "rejects its switch". `find` takes switches such as `/V`, `/C`, `/N`, `/I`
  before a quoted text.
- **Guess:** something between the shell and the program changes the argument. Candidates,
  in the order to check: (1) how `winrun` builds the Windows command line from its Linux
  arguments (`LINE` behind `GetCommandLineW` in `kernel.rs`), in particular whether an
  argument starting with `/` is taken for a path and rewritten; (2) quoting of the text
  argument; (3) how `crt.rs` splits that line again for `main`.
- **Diagnose:** `find /V "x" somefile` and `find "x" somefile`; then a ten-line Windows
  sample added to `system/samples/src/bin/` that prints `GetCommandLineW()` and each
  argument it was started with, run with the same arguments.
- **Done when:** `echo abc | find /C "a"` prints a count of 1. Check the exact format
  against Windows first (a bare count for piped input; `---------- <NAME>: 1` for a file)
  and assert that.

### Wine's Task Manager

- **Record:** "exits with an error".
- **Guess:** it asks for the list of running programs or for system performance numbers
  through a function that answers failure. `CreateToolhelp32Snapshot` exists (`kernel.rs`
  line 951) and `NtQuerySystemInformation` is named in `res.rs` line 268; check what each
  returns and for which information classes.
- **Diagnose:** the trace. The error text it shows, if any.
- **What it will likely need:** the process list (from `/proc`, which the kernel fills in
  `fs::refresh_proc`: number, name, parent, memory, threads, processor time), memory totals
  (`/proc/meminfo`), tab and list-view controls, a status bar, and timers.
- **Done when:** it opens, lists AXIOM's running programs by name, and its "End process"
  ends one (through `TerminateProcess`, mapped to signal 9).

### Wine's WordPad

- **Record:** "missing window parts". `res.rs` line 196 says why in general: "Controls AXIOM
  doesn't have yet show up as plain boxes, so the rest still works."
- **Known:** `create` in `gui.rs` (line 222) builds in three window classes only: `button`,
  `static`, and `edit`, with `richedit20w` and `richedit20a` treated as a plain `edit`. So
  a rich text box already appears, as a plain one. `RICHEDIT50W` (from `msftedit.dll`) is
  not in that list.
- **Guess:** the missing parts are the toolbar, rebar, status bar and ruler from the common
  controls. `ToolbarWindow32`, `msctls_statusbar32`, `SysListView32` and `SysTabControl32`
  appear nowhere in `winrun`.
- **Diagnose:** the trace will show the DLL it tries to load and the class names it
  registers or asks for. Log unknown class names in `CreateWindowExW` under `AXIOM_TRACE`:
  `[window class NAME, not there]`. That one line of tracing is worth adding first, for
  every program.
- **Size:** a rich text control is large (formatted runs, fonts, paragraphs, its own file
  format). Build it in steps, each useful on its own:
  1. Status bar, toolbar with text buttons, rebar as a plain container.
  2. The plain box that stands in for rich text today also answers the rich messages
     (`EM_SETCHARFORMAT`, `EM_STREAMIN`, `EM_STREAMOUT` and the rest) by ignoring formatting,
     and `RICHEDIT50W` joins the list. WordPad becomes usable as a plain editor.
  3. Character formatting (bold, italic, size, colour) in memory and on screen.
  4. Reading and writing RTF.
- **Done when (step 2):** WordPad opens, text can be typed, and a `.txt` file opens and
  saves (the open and save boxes are spec 13).

### signtool

- **Record:** "needs MFC". MFC is a Microsoft library that comes as DLLs (`mfc140u.dll`
  and others) which programs expect to find installed.
- **Not a guess:** `winrun::module` loads any DLL that is not in `BUILT_IN` from a file
  beside the program. So the first step is to put the real MFC DLL beside signtool, as its
  licence allows for running the program, and see what the DLL itself then needs. AXIOM
  does not ship it.
- **Expect:** the C++ runtime (spec 09), then a long list from `ole32`, `oleaut32`,
  `comctl32` and `user32` that MFC imports and calls at start-up, most of which a
  command-line run never reaches. Add what is actually called.
- **Done when:** `signtool /?` prints its help, and `signtool verify /pa <file>` on an
  unsigned file prints its "no signature" error. Signing itself needs Windows' certificate
  store and is out of scope.

## Contracts

- New tracing under `AXIOM_TRACE=1`, one line each, on the program's error output:
  `[window class NAME, not there]` and `[library NAME, not there]`.
- New controls register their class names the way the existing ones in `gui.rs` do, and are
  created through the same path as `Edit`, `Button` and the rest.
- Every new function follows `docs/EXTENDING.md`, "A Windows function", including: written
  from Microsoft's documentation, not from Wine.
- When a program cannot work for a reason outside this spec, it must say so in AXIOM's usual
  way and stop, not hang or draw an empty window.

## Stages

One program per stage, in this order (smallest first): `find`, Task Manager, signtool,
WordPad steps 1 and 2, WordPad steps 3 and 4. After each, fill in the "Found" table.

## Found

Fill this in as each program is diagnosed. It is the record the next person needs.

| Program | Date | Printed with `AXIOM_TRACE=1` | Cause | Fixed in |
|---|---|---|---|---|
| `find` | | | | |
| Task Manager | | | | |
| WordPad | | | | |
| signtool | | | | |

## Done when

- Each program's own "Done when" above holds, or its row in "Found" names the other roadmap
  item it is waiting for.
- `docs/STATUS.md` moves each fixed program from "Did not run" to "ran".
- The Windows programs already listed as running still run.

## Tests

- Outside programs are not committed. Use spec 21's outside-program test, kind `windows`:
  each `.exe` under `programs/outside/windows/` with a `<name>.expect` file beside it. If
  spec 21 is not built yet, build its stage 2 first. Print `SKIPPED: <name>` for the four
  names above when they are absent, so a green run shows what was not checked.
- Wine's programs come from a Wine installation on this computer
  (`.../wine/x86_64-windows/*.exe`). This computer had none on 2026-12-26.
- The argument-printing sample is committed and runs in
  `linux_windows_and_dos_programs_run` with arguments `/V "a b" c`, asserting each comes
  through unchanged.
- No `attack` step: nothing here is a kernel call.

## Open questions

- **How far to take the rich text control.** Default: step 2, then stop and ask what the
  owner wants next; steps 3 and 4 are weeks of work for one control.
- **Which version of MFC signtool wants.** Default: read it from the program's import list
  (`winrun` could print imported DLL names under `AXIOM_TRACE`; add
  `[needs library NAME]` at load time).

## Documents to write from

- Microsoft's documentation for each function and control: "Tool Help Library", "Rich Edit
  Controls", "Toolbar Controls", "Status Bars", "Rebar Controls", "List-View Controls".
- The RTF specification (version 1.9.1).
