# 12. AVX and wider registers

**Status:** Not built.
**Needs first:** nothing.

## Why

`docs/STATUS.md`: "No AVX." `arch::init` says why, in a comment: "SSE on, FXSAVE on, XSAVE
deliberately off: programs then stick to registers we save." The line after it clears bit 18
of control register 4. Each thread keeps 512 bytes of register state (`Fx` in `task.rs`).

Well-behaved programs check whether the system saves the wider registers and avoid them, so
they run, slower. Programs built for newer processors only (many current builds) do not
check, and stop with AXIOM's message for trap 6: "used an instruction this computer doesn't
have".

## In scope

- Turning on saving of the 256-bit registers (AVX, and with it AVX2 and FMA, which use the
  same registers).
- Saving and restoring them on every switch, in `fork`, and around signal handlers.

## Out of scope

- AVX-512 and the newer state kinds. They need a larger area and more care; add them the
  same way later.
- Any change to what QEMU's processor offers. `-cpu host` and `-cpu max` already offer AVX.

## Design

**Use the processor's own "save everything enabled" pair, `xsave` and `xrstor`**, with only
three state kinds enabled: the old floating-point registers, SSE, and AVX. The saved area is
then 832 bytes: the same 512 as now, a 64-byte header, and 256 bytes of upper halves.

**Keep working on a processor without it.** If the processor lacks the feature, leave
everything as it is today.

**Treat a signal frame coming back from a program as hostile.** A handler can edit the saved
state before returning. `xrstor` faults on a malformed header, and that fault would be in
the kernel, which is a panic. `sigreturn` already clears reserved bits for the old format
("reserved control bits must stay clear"); the new header needs the same.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/arch.rs` | In `init`: detect, set bit 18 of control register 4, set the enabled-kinds register to 7. `pub fn wide() -> bool` and `pub fn fx_size() -> usize` |
| `system/kernel/src/task.rs` | `Fx` becomes 1024 bytes aligned to 64. `save_fx`, `load_fx`, `fresh_fx` use the wide pair when `arch::wide()` |
| `system/kernel/src/sys.rs` | `deliver` and `sigreturn`: frame size and layout below. `clone` already copies the whole area; check it copies the new size |
| `system/kernel/src/exec.rs` | Auxiliary value 51 (smallest signal stack) in the `aux` list |
| `system/userland/src/bin/wide.rs` | **new** sample; `put` to `programs/wide` |

## Contracts

### Turning it on

In `arch::init`, after the existing control-register lines:

1. `cpuid` leaf 1: bit 26 of `ecx` (the save feature) and bit 28 (AVX) must both be set.
   Otherwise `wide()` is false and nothing else changes.
2. Set bit 18 of control register 4. The existing `and eax, 0xFFFAFFFF` clears bits 16 and
   18; keep clearing 16, stop clearing 18.
3. `xsetbv` with `ecx = 0`, `edx:eax = 7`.
4. `cpuid` leaf `0xD`, sub-leaf 0: `ebx` is the area size for what is enabled. It must be at
   most 1024; if not, turn the feature back off and log why.

### Per thread

- `save_fx`: `xsave64` with `eax = 7`, `edx = 0`. `load_fx`: `xrstor64` the same.
- `fresh_fx`: zero the whole area, set the control words as now (`f[0] = 0x7F; f[1] = 3;
  f[24] = 0x80; f[25] = 0x1F`), and set the header's first 8 bytes (offset 512) to 3, so
  the old-format part is taken as given and the upper halves start as zero.
- The plain `fxsave64` / `fxrstor64` path stays for `wide() == false`.

### Signal frames

Linux's layout, which programs' unwinders read:

- The floating-point area on the program's stack is `fx_size()` bytes, 64-byte aligned,
  followed by 4 bytes holding `0x46505845`.
- Bytes 464 to 511 of the area (unused by the processor) hold
  `{ magic u32 = 0x46505853, total_size u32 = fx_size() + 4, kinds u64 = 7, size u32 = fx_size() }`
  and zeros.
- `deliver` today does `sp = (sp - 512) & !63` and copies 512 bytes. Use `fx_size() + 4`.

`sigreturn`, when `wide()`:

1. Read 512 bytes as now and clear bytes 26 to 28 as now.
2. If bytes 464 to 468 hold the first magic, `size` equals `fx_size()`, and the 4 bytes after
   the area hold the second magic: read the remaining `fx_size() - 512` bytes too. Otherwise
   treat the frame as old-format: keep the 512 bytes and set the header to "old part only"
   (first 8 bytes 3, the rest zero), which resets the upper halves.
3. In the header (64 bytes at offset 512): AND the first 8 bytes with 7; zero the other 56.
4. `load_fx`.

Every read of the program's stack goes through `mem::user`, as now.

### What programs are told

- Auxiliary value 51: `fx_size() + 4 + 512 + 128 + 304 + 8`, rounded up to 2048 at least.
  The numbers are the pieces `deliver` pushes.
- Nothing else: programs find AVX through `cpuid` and `xgetbv` themselves.

## Stages

1. **Detect, enable, save, restore.** The sample fills all sixteen 256-bit registers with a
   pattern, yields a thousand times while a second copy of itself does the same with a
   different pattern, and checks. Prints `wide registers kept`.
2. **Signals and `fork`.** The sample takes a signal mid-computation whose handler
   overwrites every register; after it returns the values are back. A child after `fork` has
   the parent's values. Prints `wide registers kept across a signal`.

## Done when

- `/programs/wide` prints both lines under KVM and under emulation.
- bash, perl and BusyBox still agree with this computer (their C library now takes its AVX
  paths for copying and searching, so this test covers a lot).
- The Windows and DOS samples still run.
- The `attack` steps are refused without a panic.
- On a QEMU started with `-cpu qemu64` (no AVX), everything still passes and `wide` prints
  `this processor has no wide registers` and exits 0.

## Tests

- `linux_windows_and_dos_programs_run`: run `/programs/wide`; assert the lines.
- A second run of that test's script under `-cpu qemu64`: add an optional processor argument
  to `inside` (it builds the QEMU command through `axiom_host::computer`).
- `attack`, inside a signal handler, edit the saved area and return. Each must end in the
  program continuing or getting signal 11, never `KERNEL PANIC`:
  - header's first 8 bytes all ones;
  - header's second 8 bytes (the compact-format field) nonzero;
  - header's reserved bytes nonzero;
  - the control word at bytes 24 to 28 all ones;
  - `total_size` of 0 and of `0xFFFF_FFFF`;
  - the floating-point pointer in the frame set to a kernel address, and to an address 100
    bytes below the end of mapped memory.

## Open questions

- **The time `xsave` adds to each switch.** Default: accept it. The processor skips kinds
  that are in their starting state.
- **Windows programs and the wide registers.** `winrun/seh.rs` keeps its own register
  context for exceptions. Default: leave it; the upper halves are not preserved across calls
  by convention, so exception unwinding does not need them.

## Documents to write from

- Intel 64 and IA-32 Architectures Software Developer's Manual, volume 1, chapter 13
  (managing state with the XSAVE feature set).
- The layout comments in Linux's public header `asm/sigcontext.h` for the two magic numbers
  and the software-reserved bytes. Use the layout; copy no code.
