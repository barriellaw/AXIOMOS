# 09. The Visual C++ runtime DLLs

**Status:** Not built.
**Needs first:** nothing.
**Needed by:** 15 (signtool and other programs built the common way), 111 (stage 4).

## Why

Fifth on the owner's list. Most Windows programs written in C++ are built to use Microsoft's
runtime as separate DLLs: `vcruntime140.dll`, `vcruntime140_1.dll` and `msvcp140.dll`. In
AXIOM:

- `winrun/main.rs` lists `vcruntime140` and `vcruntime140_1` in `BUILT_IN`, so AXIOM answers
  for them itself.
- `winrun/crt.rs`, lines 420 and 421: `__CxxFrameHandler3` and `__CxxFrameHandler4` return 1,
  which means "not mine, keep looking". Every `catch` block in such a program is skipped, so
  the first exception thrown ends the program.
- `msvcp140` (the C++ standard library: strings, streams, locales, threads) is not in
  `BUILT_IN` and AXIOM has none of it. It loads only if a copy sits beside the program.
- `winrun::module` already prefers a `vcruntime*.dll` beside the program over AXIOM's own
  (the `own` test at the top of `module`). That path exists but nothing in the tests uses it.

Programs that carry the runtime inside themselves already work, because they bring their own
frame handler and need only what `seh.rs` provides (`RtlUnwindEx`, `RtlVirtualUnwind`,
`_CxxThrowException`, `__C_specific_handler`).

## In scope

- Making a program work when Microsoft's own runtime DLLs sit beside it.
- AXIOM's own `__CxxFrameHandler3` and `__CxxFrameHandler4`.
- The rest of what programs import from `vcruntime140`.
- A first, measured slice of `msvcp140`.

## Out of scope

- Shipping Microsoft's DLLs. AXIOM never includes them; a person may put their own copy
  beside a program.
- MFC and ATL (`mfc140u.dll`). They load from beside the program like any other DLL; what
  they in turn need is spec 15's business.
- 32-bit exception handling. Spec 08.
- Older runtimes (`msvcr100.dll`, `msvcp120.dll`). The C part, `msvcr100` to `msvcr120`: 111, stage 4. The C++ part: same approach, later.

## Design

**Two routes, cheapest first.**

1. *Microsoft's DLLs beside the program.* Many programs are shipped that way. The real
   `vcruntime140.dll` imports only C runtime and `kernel32` functions, most of which AXIOM
   has. Making this route work is a matter of finding and adding what those DLLs import. It
   gives correct exceptions and the whole standard library at once.
2. *AXIOM's own.* For programs that expect the runtime to be installed system-wide. The
   frame handlers are well-defined and worth owning. `msvcp140` is very large (well over a
   thousand exports); own it only as far as measured need goes.

Turned down: owning all of `msvcp140` up front. Most of its exports are never called by any
one program, and each has a fixed object layout that must match exactly.

**The frame handler sits on top of `seh.rs`.** `seh.rs` already finds a function's unwind
data, walks frames (`undo`), and unwinds to a target (`unwind_ex`). The frame handler adds
the C++ part: which `try` block the instruction is in, whether a `catch` matches the thrown
type, running destructors on the way out, and calling the `catch` block.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/winrun/cxx.rs` | **new**. Both frame handlers, type matching, the helpers below. Its own `api!` block and `table()` |
| `system/userland/src/bin/winrun/crt.rs` | Remove the two stubs at lines 420 and 421 |
| `system/userland/src/bin/winrun/seh.rs` | Expose what `cxx.rs` needs (`unwind_ex`, the record and context types, the thrown-object record of `throw`). No behaviour change |
| `system/userland/src/bin/winrun/main.rs` | Register `cxx::table()` where the other modules' tables are joined. Extend the `own` test in `module` from names starting `vcruntime` to also cover `msvcp` and `concrt` (harmless today since those are not built in; needed once stage 4 adds one) |
| `system/userland/src/bin/winrun/stl.rs` | **new**, stage 4 only. AXIOM's slice of `msvcp140`; add `msvcp140` to `BUILT_IN` then |
| `system/samples/src/bin/` | No C++ compiler is part of the build, so there is no C++ sample. Tests use outside programs (see Tests) |

## Contracts

### What a thrown C++ exception looks like

`_CxxThrowException(object, info)` (in `seh.rs`, `throw`) raises exception code
`0xE06D7363` with four values: a magic number (`0x19930520`), the object's address, the
throw-information address, and the base address of the module that threw. Everything in the
tables below is an offset from a module base, not a pointer.

Throw information: `{ attributes u32, destructor u32, forward u32, catchable_types u32 }`.
The catchable-type list is a count followed by offsets to entries
`{ properties u32, type u32, this_offset [i32; 3], size u32, copy_function u32 }`. Bit 0 of
`properties` means a simple type copied by bytes.

A type descriptor is `{ vtable usize, spare usize, name [u8] }`, the name being the
decorated one (`.?AVexception@std@@`). Two types match when their descriptors are the same
address, or their names are equal.

### `__CxxFrameHandler3(record, frame, context, dispatch) -> i32`

The dispatch structure's handler-data field points at an offset to the function's
information:

```
function information: { magic u32, max_state i32, unwind_map u32, try_count u32, try_map u32,
                        ip_count u32, ip_map u32, unwind_help i32, es_types u32, flags i32 }
unwind map entry:     { to_state i32, action u32 }
try block entry:      { try_low i32, try_high i32, catch_high i32, catch_count i32, handlers u32 }
handler entry:        { adjectives u32, type u32, catch_object i32, handler u32, frame_offset u32 }
ip map entry:         { ip u32, state i32 }
```

Magic is `0x19930520`, `0x19930521` or `0x19930522`.

- **Current state:** the last ip-map entry whose `ip` is at or below the instruction's
  offset. While a catch block of this function is running, the state is the one it stored in
  the frame at `unwind_help`.
- **Search pass** (record flags without the unwinding bits): for each try block with
  `try_low <= state <= try_high`, for each handler, match the thrown object's catchable types
  against the handler's `type` (offset 0 means `catch (...)`). Honour the adjective bits for
  `const`, `volatile` and reference (1, 2, 8). On a match: copy or point the catch variable
  at `frame + catch_object`, unwind to this frame with `unwind_ex`, run the unwind map from
  the current state down to `try_low`, call the handler (it returns the address to continue
  at), destroy the exception object, and resume there. Return 1 when nothing matches.
- **Unwind pass:** run the unwind map from the current state to -1 (or to the target state
  when this frame is the target), calling each `action` with the frame pointer.
- A non-C++ exception (any other code) matches only `catch (...)`, and only when
  `flags & 1` is clear.
- A rethrow (`throw;`) arrives with a null object and information; use the exception that
  the innermost running catch block is handling. Keep that per thread.

### `__CxxFrameHandler4`

The same behaviour, read from a compressed layout: a header byte of flags, then fields that
are present only when their flag is set, with numbers stored in a variable-length encoding.
Write a decoder that produces the same in-memory shapes as above and share everything else.
The format is described in Microsoft's article "Making C++ Exception Handling Smaller on
x64" and the `ehdata4_export.h` header that ships with Visual Studio.

### Other `vcruntime140` exports to provide

`__std_exception_copy`, `__std_exception_destroy`, `__std_type_info_compare`,
`__std_type_info_name`, `__std_type_info_hash`, `__std_type_info_destroy_list`,
`__RTDynamicCast`, `__RTtypeid`, `__RTCastToVoid`, `__current_exception`,
`__current_exception_context`, `__processing_throw`, `__uncaught_exception`,
`__uncaught_exceptions`, `__std_terminate`, `_set_se_translator`, `__unDName` (may answer
the decorated name unchanged), `_local_unwind`, `__vcrt_GetModuleFileNameW`,
`__vcrt_LoadLibraryExW`, and `terminate`, `set_terminate`, `unexpected` if `crt.rs` lacks
them. Check each against what `crt.rs` and `seh.rs` already export before adding.

`__RTDynamicCast` reads the runtime type data the compiler places before each virtual table:
a "complete object locator" holding offsets to the type descriptor and the class hierarchy.
Its layout is in the same Microsoft headers.

### What a person sees

When a C++ exception reaches the top with no handler:
`<exe> stopped because of an error it did not handle (<type name>).` with the decorated name
made readable where simple (`std::runtime_error`), exit code 3.

## Stages

1. **Microsoft's DLLs beside the program.** Put real copies of `vcruntime140.dll`,
   `vcruntime140_1.dll` and `msvcp140.dll` beside a C++ program built the common way. Run it
   with `AXIOM_TRACE=1`. Add each missing function it stops on (per `docs/EXTENDING.md`, "A
   Windows function"). Repeat until it runs.
2. **`__CxxFrameHandler3`** and the helper exports. The same program with only `msvcp140.dll`
   beside it.
3. **`__CxxFrameHandler4`.** A program built with a recent compiler (it imports
   `vcruntime140_1.dll`).
4. **A slice of `msvcp140`.** Run three C++ programs with no DLLs beside them; collect the
   `needs the Windows function` messages; implement the functions that all three ask for.
   Stop and write down the rest in `docs/STATUS.md`.

## Done when

- A C++ console program built to use the runtime DLLs throws, catches and prints, with
  Microsoft's DLLs beside it (stage 1) and without `vcruntime140*.dll` beside it (stages 2
  and 3).
- The programs already in `docs/STATUS.md` (sleigh and decompile, which catch an exception
  through `seh.rs`) still run.
- The program used is named in `docs/STATUS.md`.

## Tests

- Outside programs are not committed (`docs/ROADMAP.md`, decision 7). Add a test
  `cxx_programs_catch_what_they_throw` in `tests/axiom.rs` that looks in
  `programs/outside/cxx/` for `.exe` files with a `<name>.expect` file beside each (the
  format is in spec 21), runs each through `inside`, and prints `SKIPPED: no C++ programs in
  programs/outside/cxx` when the folder is empty. Add `/programs/outside` to `.gitignore`.
- For a program that is always available, write a tiny C++ source, `checks/cxx/throw.cpp`,
  with the command to build it using Microsoft's compiler or `clang-cl` in its header
  comment. It throws `std::runtime_error`, catches by base-class reference, rethrows from a
  nested function, runs a destructor that prints, and uses `dynamic_cast`. Expected output is
  in the same comment. The built `.exe` is not committed.
- No `attack` step: nothing here is a kernel call. A hostile `.exe` with nonsense in its
  exception tables may crash itself; it must not hang `winrun` in an endless loop (bound
  every table walk by the counts in the function information, and by the module's size).

## Open questions

- **May the test fetch Microsoft's redistributable?** Default: no. A person supplies it.
- **How much of `msvcp140` to own.** Default: only what stage 4 measures. Most programs that
  need it also ship it.
- **`checks/` is an untracked folder today.** Default: put the source in
  `system/samples/cxx/throw.cpp` instead if `checks/` turns out to belong to another tool.

## Documents to write from

- Microsoft's C++ Team Blog, "Making C++ Exception Handling Smaller on x64".
- The headers `ehdata.h`, `ehdata4_export.h` and `rttidata.h` that ship with Visual Studio's
  C++ tools: use them for layouts; do not copy runtime source.
- Microsoft's documentation, "x64 exception handling".
- Do not read or copy Wine's or ReactOS's implementation.
