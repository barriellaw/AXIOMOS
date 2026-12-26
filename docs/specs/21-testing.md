# 21. Testing and diagnosis

**Status:** Not built.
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

**The tests gather, the kernel does not change.** The lines are already printed; a helper
collects them from every run and writes one summary.

**The host crate stays free of dependencies**, like the rest. The address lookup reads the
ELF symbol table itself.

## Where it goes

| File | Change |
|---|---|
| `tests/common/mod.rs` | **new**. Move `temp`, `ready`, `finish`, `inside`, `has` and `Remote` here from `tests/axiom.rs` so more than one test file can use them. Add `outside` and `missing` (below) |
| `tests/axiom.rs` | `mod common;` and use it |
| `tests/outside.rs` | **new**. One test per kind of program, walking `programs/outside/<kind>/` |
| `src/main.rs` | Flags `--log`, `--script FILE`, `--add PATH`, `--where ADDRESS` |
| `src/lib.rs` | `computer` gains a way to pass the serial choice; `pub fn symbol(addr: u64) -> Option<String>` |
| `system/kernel/src/main.rs` | The panic handler also logs the saved frame pointers (below) |
| `system/kernel/Cargo.toml` | Check `debug = 1` keeps the symbol table in `kernel.elf` (it should; the userland profile has `strip = true`, the kernel's does not). Add `-Cforce-frame-pointers=yes` to the kernel's flags in `build.rs` |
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
- `[asked for NAME, not there]`;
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

Give Linux numbers their names from a table in `tests/common/mod.rs` (number and name only,
for the 460 or so calls). Because each test function is its own thread and there is no
"after all tests" hook, append to the file under a lock as each `inside` returns and sort
when printing.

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
its string table through the section headers, pick the function symbol with the highest
start at or below the address, and return its name with the offset: `kernel::sys::call +
0x1a4`. Turn Rust's mangled names into readable ones for the common old-style form (`_ZN`,
then length-prefixed parts, then a hash part starting `17h` to drop, then `E`). Leave any
other name as it is.

In the kernel's panic handler (`panic` in `main.rs`), after the message, walk at most 16
saved frame pointers starting from the current one, checking each is inside the kernel's
address range before reading it, and log:

```
[axiom] called from: 0xffffffff80012a40 0xffffffff8000f1c8 ...
```

In the tests, when output holds `KERNEL PANIC`, `has` prints each address on that line and
the trap's `at` address through `symbol` before failing.

### CI

`.github/workflows/test.yml`, on pushes to `dev` and `testing` and on pull requests:

1. An Ubuntu runner. Install `qemu-system-x86`, `ovmf`, `busybox-static`.
2. Let the job use `/dev/kvm` when the runner has it (a udev rule giving the runner's user
   access); otherwise the tests run with emulation and their longer time limit.
3. `cargo test -- --nocapture`, with `AXIOM_NO_SKIP=1`.
4. Keep `target/axiom-missing.txt` as an artifact.

`AXIOM_NO_SKIP=1` makes `ready()` panic with `QEMU or OVMF is missing and AXIOM_NO_SKIP is
set` where it would print `SKIPPED` and pass. Skips of *outside* programs are not affected.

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
- No `attack` step: no kernel call changes. The `opt/axiom/crash` entry can only be set
  from outside the virtual computer.

## Open questions

- **Does the hosted runner have KVM?** It varies. Default: use it when present, emulation
  otherwise; the tests already allow 400 seconds without it.
- **Should the report fail the build when it grows?** Default: no. It is a list of things to
  build, not a regression measure.
- **Frame pointers cost a register.** Default: accept in the kernel; measure only if a
  test's time changes visibly.

## Documents to write from

- QEMU's documentation for `-serial`, `-fw_cfg`, `-display`.
- The ELF specification (section headers, symbol tables).
- GitHub Actions' workflow syntax reference.
