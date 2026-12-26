# 22. Call tracing, and a log that is kept

**Status:** Not built.
**Needs first:** nothing.
**Needed by:** nothing strictly. It makes 23, 24, 32 and 34 much quicker to get right.

## Why

When a program misbehaves, the first question is what it asked for and what it was told.

- **Linux programs can't be traced.** `AXIOM_TRACE` is read only in `winrun` (`kernel.rs` and
  `seh.rs`). `strace` can't help: `ptrace` (101) is declined in `sys::call`.
- **Answers that aren't true leave no mark.** `decline` in `sys.rs` records calls that were
  refused. One arm, `73 | 221 | 203 | 160 | ... => 0`, says yes to 14 calls and does nothing.
  So do 260 (`fchownat`), 115 (`getgroups`) and `fcntl` commands 5 to 7 and 36 to 38. None
  reaches `target/axiom-missing.txt`. The faults in spec 23 stayed hidden this way.
- **The kernel's messages can't be read inside AXIOM.** Run on 2026-12-26: `dmesg` prints
  `klogctl: Function not implemented` (system call 103).
- **A crash leaves nothing behind.** `panic` in `main.rs` writes to the serial line and the
  screen. `cargo run` without `--log` connects the serial line to nothing, so the addresses
  that `--where` needs are lost when the window is closed.

## In scope

- `AXIOM_TRACE=calls`: one line per system call for a program and its children.
- A record of calls that were answered yes without being done.
- The kernel's log readable with `dmesg`.
- The log of the last windowed run kept on this computer.

## Out of scope

- `ptrace` and debuggers such as `gdb`.
- Tracing Windows functions one by one. `winrun` hands programs the real addresses
  (`function` in `winrun/main.rs`); wrapping each needs its own design.
- Writing the log to the save disk after a panic. See Design.

## Design

**The environment turns tracing on, not a new system call.** `exec::exec` already receives
the environment. When it holds `AXIOM_TRACE=calls`, set `Proc::trace`. Children inherit the
environment, so they are traced too, and it is the same switch people use for Windows
programs. A call to trace another running program was turned down: it needs rules about who
may trace whom, and restarting the program is good enough.

**Trace lines go to the kernel's log, not the program's error output.** A program whose
output is being compared must not change because it is traced.

**The host keeps the crash log.** Writing to the save disk from `panic` was turned down: the
kernel's state is unknown at that point, and a wrong write could damage the owner's files.
The serial line works even then, so `window` in `src/main.rs` always gives it a file.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/task.rs` | `Proc::trace: Cell<bool>`; copied in `new_proc` |
| `system/kernel/src/exec.rs` | `exec` sets it from the environment, after "no way back from here" |
| `system/kernel/src/sys.rs` | Trace around `call`; `pretend` beside `decline`; arm 103 |
| `system/kernel/src/tty.rs` | `Log::write_str` also appends to a ring of the last 256 KB |
| `src/main.rs` | `window` writes the serial line to `target/axiom-last.log` when there is no `--log`; `HELP` says so |
| `tests/common/mod.rs` | `asked_for` reads the new line; a third heading in the report |
| `tests/common/calls.txt` | Already has the names. The kernel prints numbers only |

## Contracts

### Trace lines

```
[trace] cat(5) 257(0xffffff9c, "/etc/passwd", 0x0, 0x0) = 3
[trace] cat(5) 280(0xffffff9c, "/tmp/x", 0x7ffe10, 0x0) = -38
```

- Program name and thread number, call number, the first four arguments in hexadecimal, the
  answer. An error is negative, as the program sees it.
- An argument that is a path for that call is shown as text, at most 80 characters, with
  control characters shown as `?`. Which argument that is comes from one `match` on the call
  number: first for 2, 4, 6, 21, 59, 80, 82 to 90 and 266; second for 257 to 265,
  267 to 269, 280, 316, 332, 439. Calls with two paths show the first; an address of 0 stays a number.
- The path is read before the call runs. It goes through `mem::cstr`; if that fails, print
  the number.
- A call that never returns (60, 231, a successful 59) prints its line with `= ?` first.
- While a script runs, at most 20,000 lines are written for one start of AXIOM, then
  `[trace] too many lines; the rest are left out`.

### Untrue answers

`fn pretend(name: &str, n: u64)` stores in the same way `decline` does (each program and
number once, at most 256, only while a script runs). `log_declined` prints after the refused
ones:

```
[axiom] flock was told yes to system call 73, which does nothing
```

Call it from every arm that answers 0 without acting. Leave out the ones where doing nothing
is right because AXIOM has one user: 105, 106, 113, 114, 116, 117, 119. The report's heading:
`Linux system calls AXIOM says yes to without doing them`.

### `syslog` (103)

| First argument | Does |
|---|---|
| 2, 3, 4 | Copies the end of the log, at most the third argument's bytes; answers how many |
| 9 | Bytes waiting: 0 |
| 10 | Size of the ring: 262144 |
| 0, 1, 5 to 8 | 0 |
| other | error 22 |

A length below 0 or an address of 0 for 2 to 4 is error 22.

### On this computer

When the window closes and the log contains `KERNEL PANIC`, `cargo run` prints:

```
AXIOM stopped because of a fault in its kernel. What it said is in target/axiom-last.log.
```

followed by `symbol::explain` of the log, as `script` prints it today.

## Stages

1. **`target/axiom-last.log`** and the message after a panic.
2. **`pretend`** and the report. Run the suite and commit nothing but the code: the list goes
   into `docs/STATUS.md` only for calls spec 23 or 24 doesn't already name.
3. **The ring and `syslog`.** `dmesg` works.
4. **`AXIOM_TRACE=calls`.**

## Done when

- `dmesg` prints the `kernel ready` line.
- `export AXIOM_TRACE=calls` and then `touch /tmp/x` shows which call failed.
- The same program without the variable prints nothing extra.
- `target/axiom-missing.txt` lists `flock` under the new heading, until spec 23 is built.

## Tests

- `what_a_program_misses_is_written_down`: extend with a program that calls 73; assert the
  new line. Move to another number once 73 is real.
- `everyday_linux_programs_agree_with_this_computer` can't compare `dmesg`. Put
  `dmesg | grep -c "kernel ready"` in `linux_windows_and_dos_programs_run` and assert `1`.
- `a_kernel_fault_names_its_function`: assert that the ring didn't stop the report.
- `attack`: `syslog` 3 with a kernel address, with a length of `1 << 40`, and with type 99;
  a traced program whose path argument is a kernel address and one with no end.

## Open questions

- **Should trace lines show times?** Default: no. Runs could then be compared line by line.
- **Does writing 20,000 lines to the serial line slow a test past its limit?** Not measured.
  Default: keep the cap; lower it if a run takes over 10 seconds.

## Documents to write from

- `syslog(2)` in the Linux manual pages.
- `docs/BUILD_AND_TEST.md` for how scripts report.
