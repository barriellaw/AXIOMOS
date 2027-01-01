# 33. Windows components (COM) and calls to the shell

**Status:** Not built.
**Needs first:** 31 (components are looked up in the registry). 13 for the file box.
**Needed by:** none; DirectSound and WASAPI, which spec 10 leaves out.

## Why

- **`CoInitialize` says yes and nothing follows.** A Windows program run on 2026-12-26 found
  `CoInitialize` in `ole32.dll` but not `CoCreateInstance`. A program is told that components
  work, and stops at the first one it wants with
  `<exe> needs the Windows function CoCreateInstance, which AXIOM doesn't have yet.`
- **`shell32.dll` has no `ShellExecuteW`.** That is how a program opens a document, a folder, a
  link or its own help.
- **The open and save box of most programs since 2007 is a component** (`IFileOpenDialog`).
  Spec 13 builds only the older functions.
- Memory functions that go with them (`CoTaskMemAlloc`, `SysAllocString`) don't exist either.

`CoInitialize`, `CoInitializeEx`, `CoUninitialize` and `OleInitialize` are in `more()` in
`winrun/kernel.rs`, among the functions that answer 0.

## In scope

- Creating components: AXIOM's own, and those in a DLL a program brings.
- Strings, variants, memory.
- File boxes, shortcuts, streams, starting documents and programs.

## Out of scope

- Components in another program (`CLSCTX_LOCAL_SERVER`), and calls between threads that need
  passing on ("marshalling"). See Design.
- Embedding one program's document in another. ActiveX in windows. DCOM.
- Scripting engines, WMI, `MSXML`, the web browser component.
- Writing a component library for AXIOM's own use.

## Design

**AXIOM's own components are Rust structures with tables of functions**, laid out as Windows
documents them. One macro, `com!`, makes the table, the count and `QueryInterface`, the way
`api!` makes the function table.

**Every object can be used from any thread.** AXIOM's own lock themselves. A program's DLL is
simply called from the thread that asks. Windows would, for some, pass the call to the thread
that made the object. Doing that needs descriptions of every interface; most programs use an
object only where they made it. When a component marked "one thread only" is asked for by a
thread that started COM the other way, trace it and go on.

**The registry decides**, as on Windows: a program's DLL is found by
`HKCR\CLSID\{...}\InprocServer32`. AXIOM's own are in a fixed list looked at first.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/winrun/com.rs` | **new**. `com!`; starting; `CoCreateInstance`; memory; identifiers |
| `system/userland/src/bin/winrun/var.rs` | **new**. `BSTR`, `VARIANT`, `SAFEARRAY` |
| `system/userland/src/bin/winrun/shell.rs` | **new**. `ShellExecute*`, `SHFileOperationW`, folders, items, shortcuts, the file boxes |
| `system/userland/src/bin/winrun/stream.rs` | **new**. `IStream` on memory and on files |
| `system/userland/src/bin/winrun/kernel.rs` | The four names leave `more()` |
| `system/userland/src/bin/winrun/main.rs` | `API` takes the new tables |
| `system/samples/src/bin/components.rs` | **new**. The test's program, with a component of its own |

## Contracts

### Starting and creating

- `CoInitializeEx(0, how)`, for each thread: 0 the first time, 1 again the same way,
  `0x80010106` the other way. `CoUninitialize` counts down. `OleInitialize` is the "one
  thread" way.
- `CoCreateInstance(class, outer, where, interface, out)`. Before `CoInitialize`:
  `0x800401F0`. Outer not 0 for AXIOM's own: `0x80040110`. Not found: `0x80040154`. Only
  "another program" allowed in `where`: `0x80040154`, traced.
- A DLL: load it through `module`, call its `DllGetClassObject`, then `CreateInstance`. Keep it
  loaded. `CoFreeUnusedLibraries` does nothing.
- `CoGetClassObject`, `CoRegisterClassObject` (inside the program only), `CLSIDFromProgID`,
  `ProgIDFromCLSID`, `CLSIDFromString`, `StringFromCLSID`, `StringFromGUID2`, `IIDFromString`,
  `CoCreateGuid` (random, with version bits 4), `CoTaskMemAlloc`, `Realloc`, `Free`,
  `CoGetMalloc`, `CoInitializeSecurity` (0), `CoSetProxyBlanket` (0),
  `CoCreateFreeThreadedMarshaler` (`0x80004001`), `PropVariantClear`.
- With `AXIOM_TRACE`, each component not found: `[asked for component {class}]`. That list
  decides which comes next.

### Every object

- The first word leads to the table; the first three functions are `QueryInterface`, `AddRef`,
  `Release`. An unknown interface sets the answer to 0 and gives `0x80004002`.
- Asking for `IUnknown` twice gives the same address both times.
- The count is atomic. At 0 the structure is freed.
- The calling way is `extern "win64"`, as everywhere in `winrun`. A structure returned by value
  that isn't 1, 2, 4 or 8 bytes goes through a hidden address in the second argument.

### Strings and variants

- `SysAllocString`, `SysAllocStringLen`, `SysAllocStringByteLen`, `SysReAllocString`,
  `SysFreeString`, `SysStringLen`, `SysStringByteLen`: the address leads to the text; its
  length in bytes is the `u32` before it; a zero ends it. 0 is an empty string.
- `VARIANT` is 24 bytes on 64-bit: type `u16` at 0, value at 8. `VariantInit`, `Clear`, `Copy`,
  `ChangeType` between numbers, text, true and false (-1 and 0) and empty.
- `SafeArrayCreate`, `CreateVector`, `AccessData`, `UnaccessData`, `GetElement`, `PutElement`,
  `GetLBound`, `GetUBound`, `GetDim`, `Destroy`.

### File boxes

`FileOpenDialog` `{DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7}` and `FileSaveDialog`
`{C0B4E2F3-BA21-4773-8DBA-335EC946EB8B}`. `Show` calls `PICK_FILE` (spec 13) and answers 0, or
`0x800704C7` when the person cancels. `SetOptions`, `SetTitle`, `SetFileName`, `SetFolder`,
`SetDefaultExtension`, `SetFileTypes`, `GetResult` and `GetFileTypeIndex` matter; the other
functions of the table must be there, and answer 0 or `0x80004001`. Picking folders and
several files needs more modes in `PICK_FILE`: add them to spec 13's call when built.
`GetResult` gives an `IShellItem`, whose `GetDisplayName` answers the path in `CoTaskMemAlloc`
memory. Check both identifiers and the order of each table against Microsoft's header.

### Shortcuts

`ShellLink` `{00021401-0000-0000-C000-000000000046}`: `IShellLinkW` and `IPersistFile`, reading
and writing `.lnk` files with a target, arguments, folder and description. `exec::identify`
then gets a line for `.lnk`, and `winrun` starts the target.

### The shell

- `ShellExecuteW/A`, `ShellExecuteExW`: "open" (or nothing) on a program starts it as
  `CreateProcessW` does. On a folder or a document it asks the desktop to do what a
  double-click does, through a new call, **`OPEN_PATH` (`0xA011`)**: `(path address)`; 0, or
  error 2 when there is nothing there. The kernel puts `Do::Files` or `Do::Run` in
  `Desk::queue`. Web addresses go to `/axiom/open` (46);
  31, "no program for this", when that ends with 3. `runas` is "open".
- `OPEN_PATH` starts programs from a system call, so at most 8 wait in the queue; more is
  error 11.
- `SHFileOperationW` (copy, move, delete, rename, without questions), `SHCreateDirectoryExW`,
  `SHGetKnownFolderPath`, `SHGetSpecialFolderPathW`, `SHGetFolderLocation` (`0x80004001`),
  `SHGetFileInfoW` (names and types; no pictures), `CommandLineToArgvW` if missing,
  `ExtractIconExW` (0 icons).

## Stages

1. **Memory, strings, variants, identifiers, `CoInitialize` as described.**
2. **`com!`, `CoCreateInstance`, components in DLLs, streams.**
3. **`ShellExecute` and `OPEN_PATH`; the other shell functions.**
4. **File boxes** (needs 13) **and shortcuts.**

## Done when

- `components.exe` uses its own component from a DLL, and AXIOM's own stream and shortcut.
- A program not written for AXIOM opens a file through `IFileOpenDialog`. Name it in
  `docs/STATUS.md`.

## Tests

- `components.exe` prints one line for each part of stage 1 to 3; new test
  `windows_components_work`. Wrong uses too: an unknown class, an unknown interface, a release
  too many inside its own component.
- On this computer, without AXIOM: read `.lnk` files cut at every length (`#[path]`).
- `the_desktop_can_be_used_with_a_mouse`: from a script, `components.exe open /home`; look for
  the Files window.
- `attack`: `OPEN_PATH` with a kernel address, a path with no end, and 100 times at once.

## Open questions

- **Which component is worth adding after these?** Default: the first in the trace of a named
  program that fails. Don't guess.

## Documents to write from

- Microsoft's "Component Object Model" pages; `[MS-OAUT]` for variants and arrays;
  `[MS-SHLLINK]` for `.lnk`; the pages on `IFileDialog`, `ShellExecuteExW` and x64 calling.
