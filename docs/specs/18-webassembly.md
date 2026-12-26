# 18. WebAssembly programs

**Status:** Not built.
**Needs first:** nothing.

## Why

`exec::identify` (`system/kernel/src/exec.rs`, line 53) recognises a WebAssembly file by its
first four bytes and refuses it: "AXIOM doesn't have a WebAssembly translator yet."

WebAssembly with the WASI interface is a kind of program that is the same file on every
system. It is fully specified in public documents, it needs nothing from the kernel that
AXIOM lacks, and one self-contained translator adds a whole kind of program. The owner's
goal is "every kind of program"; this is among the cheapest to add.

## In scope

- A translator, `/axiom/wasmrun`: reads a WebAssembly file, checks it, and runs it.
- The WASI "preview 1" interface, which is what command-line WebAssembly programs use.

## Out of scope

- Compiling to machine code. `wasmrun` interprets. Speed can come later.
- Web-page modules, which expect a browser around them. They get a plain message.
- The newer "component" format and WASI "preview 2". They get a plain message.
- Threads, exceptions, garbage-collected types, 64-bit memories, vector (SIMD) instructions.
  Each is a later addition; a file that needs one is refused by name.
- Windows for WebAssembly programs.

## Design

**Check first, then run.** The WebAssembly standard defines a checking pass that proves, for
each function, that every instruction finds the right kinds of value on the stack. After it,
the interpreter needs no kind checks at all while running. The check is also what makes a
hostile file safe to run.

**Translate each function once into a simpler internal form** before running: branch targets
worked out, stack heights known, one array of fixed-size operations. A plain loop over that
array is several times faster than walking the original bytes and is simpler to get right.

**Memory is one `Vec<u8>` and every access is checked against its length.** A WebAssembly
program can therefore never touch `wasmrun`'s own memory.

**WASI calls map straight onto Rust's standard library**, which `wasmrun` may use as an
ordinary static Linux program.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/wasmrun/main.rs` | **new**. Arguments, loading, starting, messages |
| `system/userland/src/bin/wasmrun/read.rs` | **new**. The file format |
| `system/userland/src/bin/wasmrun/check.rs` | **new**. The checking pass and translation to the internal form |
| `system/userland/src/bin/wasmrun/run.rs` | **new**. The interpreter. No imports from the rest, so a host test can include it |
| `system/userland/src/bin/wasmrun/wasi.rs` | **new**. The system interface |
| `system/kernel/src/exec.rs` | `Family::Wasm`; `identify` returns it; `exec` routes it to `/axiom/wasmrun` |
| `system/kernel/src/desktop.rs` | `badge` gets an arm |
| `build.rs` | `put` for `axiom/wasmrun`; link `/bin/wasmrun` |
| `tests/wasm.rs` | **new**. Includes `read.rs`, `check.rs`, `run.rs` by `#[path]` |

## Contracts

### The file

Eight bytes: `00 61 73 6D` then version `01 00 00 00`. Then sections, each an id byte, a
length, and contents. Numbers are in the variable-length "LEB128" form.

| Id | Section |
|---|---|
| 0 | custom (names and such; skipped) |
| 1 | function types |
| 2 | imports |
| 3 | functions (their type numbers) |
| 4 | tables |
| 5 | memories |
| 6 | globals |
| 7 | exports |
| 8 | start function |
| 9 | table contents |
| 10 | code |
| 11 | memory contents |
| 12 | count of memory-content pieces |

Version bytes `0D 00 01 00` mark the component format; refuse with the message below.

### What must be supported

The original instruction set (version 1.0), plus the additions that today's compilers use
without being asked:

- sign-extension instructions (`0xC0` to `0xC4`);
- non-trapping number conversions (`0xFC 0` to `0xFC 7`);
- bulk memory (`0xFC 8` to `0xFC 17`: `memory.copy`, `memory.fill`, `memory.init`,
  `data.drop`, `table.copy`, `table.init`, `elem.drop`, and the table size instructions);
- more than one result from a function or block;
- reference types as far as: tables of function references, `ref.null`, `ref.is_null`,
  `ref.func`, `table.get`, `table.set`, and a table number in `call_indirect`.

Number rules to get exactly right, because programs depend on them: whole-number division
by zero and the one overflowing division trap; shifts use the count modulo the width;
floating-point `min`, `max`, `nearest`, `trunc` and the conversions follow the standard's
tables, not Rust's operators where they differ (`f32::min` treats a not-a-number differently:
write these by hand); out-of-range plain conversions trap, the non-trapping ones saturate.

### Limits

| Thing | Limit | When passed |
|---|---|---|
| File size | 256 MB | refuse |
| Memory | what the file asks, at most 1 GB; grows on request | `memory.grow` answers -1 |
| Call depth | 10000 frames | trap |
| Value stack | 64 MB | trap |
| Functions, types, globals, table entries | 1,000,000 each | refuse |
| Local variables in one function | 50,000 | refuse |

No number read from the file is trusted: every count is compared with the bytes that remain
before anything is allocated.

### WASI preview 1

The module name is `wasi_snapshot_preview1`. The program exports `_start` and a memory named
`memory`. Functions to provide:

`args_get`, `args_sizes_get`, `environ_get`, `environ_sizes_get`, `clock_time_get`,
`clock_res_get`, `fd_close`, `fd_datasync`, `fd_fdstat_get`, `fd_fdstat_set_flags`,
`fd_filestat_get`, `fd_filestat_set_size`, `fd_pread`, `fd_prestat_get`,
`fd_prestat_dir_name`, `fd_pwrite`, `fd_read`, `fd_readdir`, `fd_renumber`, `fd_seek`,
`fd_sync`, `fd_tell`, `fd_write`, `path_create_directory`, `path_filestat_get`,
`path_link`, `path_open`, `path_readlink`, `path_remove_directory`, `path_rename`,
`path_symlink`, `path_unlink_file`, `poll_oneoff` (clock waits and "is input ready"),
`proc_exit`, `random_get`, `sched_yield`.

- File numbers 0, 1, 2 are the usual three. Number 3 is the folder `/` and number 4 the
  current folder, both offered as "pre-opened" so the program's library can find files by
  path. This gives a WebAssembly program the same reach as any other program in AXIOM, which
  is the rule everywhere else in AXIOM ("trusted programs only").
- A path may not leave its folder: reject `..` that would climb above the pre-opened folder
  and absolute paths, as the interface requires, even though the folder is `/`.
- Every pointer and length from the program is checked against the memory's length before
  use; a bad one answers error 21 (`fault`).
- Errors are WASI's own numbers, not Linux's. Map `std::io::ErrorKind`: not found 44,
  permission 2, exists 20, not a folder 54, is a folder 31, invalid 28, bad file number 8,
  no space 51, would block 6, interrupted 27, pipe closed 64; anything else 29.
- An import that is not in this list, or from another module name, does not stop loading. It
  becomes a stand-in that ends the program only if called, as `winrun` does:
  `<file> needs the function <module>.<name>, which AXIOM's WebAssembly translator doesn't
  have yet.` (exit code 120).

### What a person sees

| Case | Message | Exit code |
|---|---|---|
| Not valid | `<file> isn't a valid WebAssembly program: <what the check found>.` | 126 |
| Component format | `<file> is a newer kind of WebAssembly file (a component), which AXIOM can't run yet.` | 126 |
| No `_start` export | `<file> is a WebAssembly part meant for a web page or another program, not a program on its own.` | 126 |
| Needs a feature left out | `<file> uses WebAssembly <feature>, which AXIOM can't run yet.` (`threads`, `vector instructions`, `exceptions`...) | 126 |
| A trap | `<file> stopped: it <reason>.` with reasons `divided by zero`, `read outside its memory`, `called a function of the wrong kind`, `ran out of stack`, `reached code it declared unreachable`, `made a number conversion that doesn't fit` | 134 |

Update `identify`'s label to `WebAssembly program` with no problem. Keep the detailed
refusals in `wasmrun`, which can read the whole file; `identify` only sees the first bytes
cheaply.

## Stages

1. **Read, check, run; `fd_write` and `proc_exit`.** A hand-assembled file prints a line.
2. **The whole instruction list above**, proven by the standard's own test files (see
   Tests).
3. **The rest of WASI.** A program built by an ordinary compiler reads a file, lists a
   folder, and takes arguments.
4. **Speed pass**, only after measuring: merge common instruction pairs in the internal
   form.

## Done when

- The hand-assembled sample runs in the tests.
- The host test runs the standard's test files for the supported features with none failing.
- A WebAssembly program that was not written for the purpose runs. Candidates: a Rust
  program built on this computer with the `wasm32-wasip1` target, or a published WASI build
  of a common tool. Record which in `docs/STATUS.md`.
- Ten million random and bit-flipped files produce a message or a trap, never a panic of
  `wasmrun` and never a hang longer than the time limit.

## Tests

- `linux_windows_and_dos_programs_run`: write a small `.wasm` file to the disk through
  `extra` from a byte array kept in the test (about 100 bytes: one import of `fd_write`, one
  memory, one data piece holding the text, `_start` that calls it). AXIOM's build has no
  WebAssembly compiler, so the bytes are written by hand with a comment line per section, the
  way `system/dos/src/bin/*.rs` hold hand-written machine code.
- `trouble_is_explained_and_stays_contained`: a file with the right first bytes and nonsense
  after (assert `isn't a valid WebAssembly program`); a module with no `_start`; a program
  that divides by zero (assert `divided by zero`).
- `tests/wasm.rs`:
  - random and bit-flipped input to `read` and `check`, with a fixed seed;
  - when the folder `checks/wasm-spec/` holds the standard's tests already converted to
    `.wasm` files with a `.json` list (the conversion tool is outside AXIOM), run every
    assertion; otherwise print `SKIPPED: WebAssembly standard tests`.
- Outside programs under `programs/outside/wasm/` with `.expect` files, as in spec 21.
- No `attack` step: `wasmrun` is an ordinary program.

## Open questions

- **Should a WebAssembly program be confined to its own folder by default?** WASI is built
  for that. Default: no, for now, to match every other kind of program in AXIOM; revisit with
  spec 20.
- **Exact floating-point results for not-a-number values.** The standard allows several.
  Default: produce the "canonical" one everywhere.
- **Where `checks/` belongs.** As in spec 09: if that folder belongs to another tool, use
  `tests/data/wasm-spec/` and add it to `.gitignore`.

## Documents to write from

- "WebAssembly Core Specification", W3C, version 2.0 (binary format, validation, execution,
  and the appendix with the validation algorithm).
- The WASI preview 1 interface description (`wasi_snapshot_preview1` witx document).
- The standard's test suite, as data only.
