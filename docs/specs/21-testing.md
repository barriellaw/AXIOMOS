# 21. Testing and diagnosis

**Status:** Built. Stage 1 `d740000`, stage 2 `5981174`, stage 3 `a4caf34`, stage 4 `64cfcef`,
stage 5 `b65eb93`. `docs/BUILD_AND_TEST.md` describes how to use it.
**Needs first:** nothing. Build it early: every other spec leans on it.

## Why

Four gaps slow down every other item on the roadmap.

- **Outside programs are tried by hand and remembered in prose.** `docs/STATUS.md` lists what
  ran, but only bash, perl and BusyBox are run again by `cargo test`
  (`everyday_linux_programs_agree_with_this_computer`). ripgrep, jq, esbuild and the Wine
  programs could stop working and nothing would say so. Specs 09, 15, 16, 18 and 19 all need
  a way to test with programs that cannot be committed.
- **What programs asked for and did not get is scattered.** The kernel logs
  `[axiom] <program> asked for unknown system call <number>` and `winrun` prints
  `needs the Windows function <name>`, but only in the output of a failing test.
- **`cargo run` shows no kernel log.** `AGENTS.md`, "Debugging": "`cargo run` does not attach
  it; the quickest way to read kernel logs is a test that runs a script." `src/main.rs` takes
  one flag, `--disk`.
- **A kernel fault gives a bare address.** `arch::trap` panics with
  `trap {} err {:#x} at {:#x} addr {:#x} rsp {:#x}`. Finding the function means working it
  out by hand from `kernel.elf`.
- **Nothing runs the tests but a person.** There is no CI file in the repository. And
  `AGENTS.md` warns that a run which printed `SKIPPED` proves nothing, which a person can
  miss.

## In scope

- A standard way to test with outside programs.
- A report of everything AXIOM was asked for and lacks.
- Kernel log, script and extra-file flags for `cargo run`.
- Turning a kernel address into a function name.
- A CI job that fails on a skip.

## Out of scope

- Measuring speed. Add when a spec needs a number.
- Testing on real hardware.

## Design

**Outside programs live in an ignored folder with a small text file beside each** saying how
to run it and what to expect. A test walks the folder. The same shape serves every kind of
program, so specs 09, 15, 16, 18 and 19 add folders, not test code.

**The tests gather.** A helper collects the lines from every run and writes one summary. The
kernel changes in one place: the "politely declined" arm of `sys::call` (epoll, timerfd and
others) answers without printing anything, so those calls could never be reported. It now
records each (program, number) pair once, at most 256 of them, and `main.rs` prints them just
before `script finished with N`. They are not printed as they happen, because the log shares
the serial line with program output and would land in the middle of it.

**The host crate stays free of dependencies**, like the rest. The address lookup reads the
ELF symbol table itself.

## Where it goes

| File | Change |
|---|---|
| `tests/common/mod.rs` | **new**. Move `temp`, `ready`, `finish`, `inside`, `has` and `Remote` here from `tests/axiom.rs` so more than one test file can use them. Add `outside` and `missing` (below) |
| `tests/axiom.rs` | `mod common;` and use it |
| `tests/outside.rs` | **new**. One test per kind of program, walking `programs/outside/<kind>/` |
| `src/main.rs` | Flags `--log`, `--script FILE`, `--add PATH`, `--where ADDRESS` |
| `src/lib.rs` | `make_disk` takes folders as well as files, and leaves out `programs/outside` |
| `src/symbol.rs` | **new**. `pub fn symbol(addr: u64) -> Option<String>` |
| `system/kernel/src/main.rs` | The panic handler also logs who called whom (below); prints the declined calls when a script ends; `opt/axiom/crash` |
| `system/kernel/src/sys.rs` | The declined arm records what was asked for |
| `build.rs` | Kernel flags: `-Cforce-frame-pointers=yes -Zunstable-options -Csymbol-mangling-version=legacy`. `kernel.elf` already keeps its symbol table |
| `.github/workflows/test.yml` | **new**. The repository's remote is on GitHub |
| `.gitignore` | `/programs/outside/` |
| `docs/BUILD_AND_TEST.md` | The new flags, the outside folder, the report |

## Contracts

### Outside programs

```
programs/outside/<kind>/<name>            the program (any file name)
programs/outside/<kind>/<name>.expect     how to run it and what to expect
programs/outside/<kind>/<name>.files/     optional: copied beside it on the disk
```

Kinds, each a test function in `tests/outside.rs`: `linux`, `windows`, `dos`, `cxx`, `wasm`,
`packages`. A new spec may add one.

A `.expect` file:

```
# where it came from and its licence, for the next person
args: --version
stdin: hello
exit: 0
contains: ripgrep
contains: features
lacks: panicked
same-as-here: yes
```

| Line | Meaning | Default |
|---|---|---|
| `#` | comment; the first should say where the program came from | |
| `args:` | arguments, split on spaces, double quotes group | none |
| `stdin:` | one line fed to it | none |
| `exit:` | expected exit code | 0 |
| `contains:` | text the output must hold; may repeat | |
| `lacks:` | text the output must not hold; may repeat | |
| `same-as-here:` | `yes`: also run it on this computer with the same arguments and require identical output (Linux programs only) | `no` |
| `needs:` | a spec number; the program is skipped with a note until `docs/specs/NN-*.md` has a `Built` status line | |

`pub fn outside(kind: &str)`:

- For each program with a `.expect` file, in name order, build one disk holding all of them
  under `/programs/outside/<kind>/` and run one script through `inside`, with a marker line
  before and after each program so output can be split.
- `make_disk` leaves `programs/outside/` off every other disk. It copies the rest of
  `programs/`, so without that every test and every `cargo run` would carry these programs.
- Send each program's output to a file in `/tmp` and print the file afterwards. A script's
  output is a terminal, and jq and ripgrep add colours and headings on one; on this computer
  the comparison runs through a pipe.
- A program that never ends stops the whole run. The last marker says which one it was, so
  report that one by name. The time limit grows with the number of programs.
- Print one line per program: `ran: <name>`, `FAILED: <name>: <why>`, or
  `SKIPPED: <name> (<why>)`.
- When the folder is missing or empty, print `SKIPPED: no outside <kind> programs` and pass.
- The test fails if any program failed.

Programs that are on this computer anyway (the way `/usr/bin/bash` is used today) need no
copy: a `.expect` file may begin with `from: /usr/bin/rg` and no program file beside it. The
program is skipped when that path is missing. Commit a starter set of such `.expect` files
for the Linux programs `docs/STATUS.md` lists as run (bc, jq, ripgrep), under
`tests/outside/linux/`, which `outside` also reads. Those files are small and AXIOM's own;
the programs they name are not committed.

### The report

`pub fn missing(output: &str)` is called by `inside` on everything AXIOM printed. It collects:

- `asked for unknown system call <n>` with the program's name;
- `needs the Windows function <name> (from <dll>)`;
- `[asked for NAME, not there]` (printed only when `AXIOM_TRACE=1`, which `outside` sets for
  the Windows kinds; the line does not name the program, the markers do);
- `was refused system call <n>` with the program's name (the declined calls);
- lines the later translators add in the same style (`[int 21h service ..., not there]`,
  `[window class NAME, not there]`, `xserver: request ... isn't there yet`, `asked for
  unknown 32-bit system call`).

At the end of the test process, write `target/axiom-missing.txt` and print it with
`--nocapture`:

```
AXIOM was asked for these and doesn't have them:

  Linux system calls
    283 timerfd_create     asked by: curl, python3
    425 io_uring_setup     asked by: (one program) node
  Windows functions
    kernel32 GetNumaHighestNodeNumber    asked by: esbuild.exe
```

Linux numbers get their names from `tests/common/calls.txt` (number and name only). Each test
file is its own process and each test its own thread, so one shared file would be overwritten
or hold old findings. Every `inside` therefore writes what it found to
`target/axiom-missing/<test>`, replacing what that test found last time, and rebuilds the
summary from all of them.

### `cargo run` flags

| Flag | Does |
|---|---|
| `--log` | Adds `-serial stdio`, so the kernel's `log!` lines appear in the terminal `cargo run` was started from |
| `--log FILE` | The same, to a file (`-serial file:FILE`) |
| `--script FILE` | Runs AXIOM with no window and that script, as the tests do (`-fw_cfg name=opt/axiom/script,file=FILE`, `-display none`, `-serial stdio`), and exits with the script's code read from `script finished with N` |
| `--add PATH` | Copies a file or folder from this computer into `/programs` on the disk for this run; may repeat |
| `--where ADDRESS` | Prints the kernel function containing that address and exits; starts nothing |
| `--disk FILE` | As now |

Unknown flags print the list and exit 2. Today they are ignored.

### Addresses to names

`axiom_host::symbol(addr)`: read `<AXIOM_SYSTEM>/axiom/kernel.elf`, find the `.symtab` and
its string table through the section headers, pick the symbol in `.text` with the highest
start at or below the address, and return its name with the offset: `kernel::sys::call +
0x1a4`. An address outside `.text` has no name.

- Take untyped symbols as well as functions. `_start`, `syscall_entry` and `trap_common` come
  from assembly and have no type.
- Rust now writes names in a newer form (`_R...`) that is long to decode. The kernel is built
  with the old form (`_ZN`, then length-prefixed parts, then a hash part starting `17h` to
  drop, then `E`), which takes a few lines. `RUSTC_BOOTSTRAP=1`, already set, allows it.
  Leave any other name as it is.

In the kernel's panic handler (`panic` in `main.rs`), after the message, walk at most 16
saved frame pointers starting from the current one and log:

```
[axiom] called from: 0xffffffff80012a40 0xffffffff8000f1c8 ...
```

Follow a frame pointer only when it is a multiple of 8, higher than the last one, and inside
the stack in use: the boot stack, or the current thread's (`KSTACK` and the `task::STACK`
bytes below it). Checking only that it is a kernel address is not enough. Thread stacks are on
the heap, and the chain ends in whatever the program had in `rbp`, which it chooses. A bad
read here would panic a second time, and a second panic stops AXIOM without turning it off.

Look up a return address at `addr - 1`: a call that never returns can be the last instruction
of its function, and the address after it then belongs to the next one. The `at` address in a
trap message is the instruction itself and is looked up as it is.

In the tests, when output holds `KERNEL PANIC`, `has` prints each address on that line and
the trap's `at` address through `symbol` before failing.

### CI

`.github/workflows/test.yml`, on pushes to `dev` and `testing` and on pull requests:

1. An Ubuntu runner. Install `qemu-system-x86`, `ovmf`, `busybox-static`, `bc`, `jq`, `ripgrep`.
2. Let the job use `/dev/kvm` when the runner has it (a udev rule giving the runner's user
   access); otherwise the tests run with emulation and their longer time limit.
3. `cargo test -- --nocapture`, with `AXIOM_NO_SKIP=1`.
4. Keep `target/axiom-missing.txt` as an artifact.

`AXIOM_NO_SKIP=1` makes `ready()` panic with `QEMU or OVMF is missing and AXIOM_NO_SKIP is
set` where it would print `SKIPPED` and pass, and does the same for a missing bash, perl or
BusyBox. Skips of *outside* programs are not affected.

The workflow never pushes, tags or publishes anything.

## Stages

1. **`tests/common/mod.rs`, the flags `--log`, `--script`, `--add`.**
2. **Outside programs and the starter `.expect` files.**
3. **The report.**
4. **Frame pointers, `symbol`, `--where`.**
5. **CI.**

## Done when

- `cargo run -- --log` shows `[axiom] kernel ready: ...` in the terminal.
- `cargo run -- --script f.sh` prints the script's output and exits with its code.
- `cargo test` runs bc, jq and ripgrep from this computer through `.expect` files and
  compares each with this computer's own output.
- `target/axiom-missing.txt` exists after `cargo test` and names at least the calls AXIOM
  declines today when a program asks for one.
- A deliberate kernel fault (add one behind a `fw_cfg` entry, `opt/axiom/crash`, for the
  test only) is reported in the test's output with function names.
- A CI run on `dev` is green with no `SKIPPED` among the core tests.

## Tests

- `tests/axiom.rs` keeps passing after the helpers move.
- A host unit test for the `.expect` reader: each line kind, quotes in `args:`, an unknown
  line (an error naming the file and line, so a typo is not silently ignored).
- A host unit test for `symbol` against the built `kernel.elf`: the address of the entry
  symbol `_start` comes back as `_start + 0x0`.
- A host unit test for the report: feed it captured output, check the grouping.
- `a_kernel_fault_names_its_function`: start with `opt/axiom/crash`, expect QEMU to stop,
  assert the helper's output names the function that crashed.
- No `attack` step: no kernel call takes anything new from a program. The `opt/axiom/crash` entry can only be set
  from outside the virtual computer.

## Open questions

- **Does the hosted runner have KVM?** It varies. Default: use it when present, emulation
  otherwise. `finish` allows 400 seconds without it; the desktop test had a fixed 40 and now
  scales the same way.
- **Should the report fail the build when it grows?** Default: no. It is a list of things to
  build, not a regression measure.
- **Frame pointers cost a register.** Default: accept in the kernel; measure only if a
  test's time changes visibly.

## Documents to write from

- QEMU's documentation for `-serial`, `-fw_cfg`, `-display`.
- The ELF specification (section headers, symbol tables).
- GitHub Actions' workflow syntax reference.
