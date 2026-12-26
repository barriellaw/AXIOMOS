# 16. DOS: outside programs, mouse, more screen modes, sound, and 32-bit DOS

**Status:** Not built.
**Needs first:** nothing for stages 1 to 3; 10 (sound) for stage 4.

## Why

`docs/STATUS.md`: "Ran: AXIOM's own `hello-dos.com` and `colours.com`... No third-party DOS
program has been tried." The translator has only ever met programs written to suit it.

Reading `system/userland/src/bin/dosrun/main.rs` shows what a real program would hit first:

- **No mouse.** `int 33h` in `service`: `if self.c.r[AX] == 0 { self.c.r[AX] = 0; }` with the
  comment "no mouse".
- **Few screen modes.** `service` accepts modes 0 to 3, 7 and `0x13`; any other ends the
  program with "This DOS program needs a picture mode...".
- **Almost no hardware ports.** `port_out` handles the palette (`0x3C8`, `0x3C9`) and
  nothing else. `port_in` answers `0xFF` for unknown ports.
- **No sound.** Covered by spec 10 for the speaker; nothing for sound cards.
- **8086 only.** `cpu.rs` models "an 8086 with the 80186 additions". `exec::identify`
  refuses files with `LE` or `LX` headers: "It needs a DOS extender (protected mode), which
  AXIOM's DOS side doesn't have yet." Most DOS games from 1993 on are of that kind.

## In scope

1. A corpus of outside DOS programs and the fixes they show to be needed.
2. The mouse.
3. The common 16-colour and 4-colour screen modes.
4. Sound Blaster digital sound (after spec 10).
5. A 386 processor model and a protected-mode host, so that 32-bit DOS programs run.

## Out of scope

- AdLib and Sound Blaster music synthesis (FM). It is a synthesiser in its own right; give it
  its own spec if wanted.
- CD-ROM, joystick (`port_in(0x201)` answers `0xFF`, meaning none), networks, printers.
- Windows 3 and other programs that are their own operating system on top of DOS.
- Exact timing. Programs that measure the processor's speed with loops may run fast.

## Design

**Let outside programs set the order.** Stage 1 is a list of programs and a loop: run one,
read what `dosrun` printed, add the service or instruction it stopped on, repeat. `dosrun`
already reports an unknown instruction (`Stop::Unknown`) and ends the program; make it
report unknown services the same way under a trace switch.

**Every new processor instruction is checked against the real processor**, as now
(`tests/processor.rs`). The 386 work keeps that rule: the host is a 64-bit x86 processor and
can run 32-bit-operand forms of nearly every instruction directly.

**The 386 model is a second layer on the same `Cpu`, not a second file.** Register and flag
handling, the decoder's shape and `Stop` stay. Operand and address size become state.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/dosrun/main.rs` | Mouse in `service` (`0x33`) fed from `WIN_EVENT`; modes in `set_mode` and `video`; ports in `port_in` and `port_out`; trace lines |
| `system/userland/src/bin/dosrun/vga.rs` | **new**. Planar memory, the sequencer and graphics-controller registers, drawing each mode into the window's picture |
| `system/userland/src/bin/dosrun/sb.rs` | **new**, stage 4. Sound Blaster |
| `system/userland/src/bin/dosrun/dpmi.rs` | **new**, stage 5. The protected-mode host |
| `system/userland/src/bin/dosrun/cpu.rs` | Instructions as found; in stage 5, 32-bit registers, operand and address size, descriptor tables, protected mode |
| `tests/processor.rs` | A `same!` line for every instruction added |
| `system/kernel/src/exec.rs` | Stage 5: `identify` stops refusing `LE` and `LX` files that start with a DOS stub |
| `system/dos/src/bin/` | Small samples for the mouse and each new mode, like `colours.rs` |

## Contracts

### Tracing

`export AXIOM_TRACE=1` before running a DOS program adds, on the program's error output:

- `[int 21h service 4Bh, not there]` for an unknown DOS or BIOS service (interrupt number
  and the value of AH, both in hexadecimal);
- `[port 0388h written, not there]` and `[port 0388h read, not there]`, each port once.

An unknown service returns with the carry flag set and AX = 1, as DOS does for an unknown
function, and the program carries on.

### Mouse (`int 33h`)

| AX | Does | Answers |
|---|---|---|
| 0 | reset | AX = `0xFFFF`, BX = 2 |
| 1, 2 | show, hide the pointer | |
| 3 | position and buttons | BX buttons (bit 0 left, bit 1 right), CX x, DX y |
| 4 | move the pointer | |
| 5, 6 | presses and releases of button BX since last asked | AX buttons, BX count, CX, DX where |
| 7, 8 | limits for x (CX to DX) and y | |
| `0xB` | movement since last asked | CX, DX in mouse units |
| `0xC` | call a routine on events: CX mask, ES:DX address | |
| `0x15` to `0x17` | state size, save, restore | size 0 |
| `0x21` | software reset | as 0 |

- Coordinates are in a 640 by 200 space in text modes and mode `0x13` (so mode `0x13`
  programs halve x), and in pixels in the other graphics modes.
- `dosrun` owns the pointer's picture in graphics modes; in text modes it inverts the cell.
  AXIOM's own pointer is drawn by the desktop over the window as usual; hide nothing.
- The event routine is entered like an interrupt (`Cpu::enter`-style) with AX = what
  happened, BX buttons, CX, DX position, and must return with a far return. Enter it between
  instructions, never inside a service.

### Screen modes

| Mode | Kind | Memory |
|---|---|---|
| `4`, `5` | 320 by 200, 4 colours | two bits per pixel at `0xB8000`, odd lines 8192 bytes later |
| `6` | 640 by 200, 2 colours | one bit per pixel, same layout |
| `0x0D` | 320 by 200, 16 colours | four planes at `0xA0000` |
| `0x0E` | 640 by 200, 16 colours | planes |
| `0x10` | 640 by 350, 16 colours | planes |
| `0x12` | 640 by 480, 16 colours | planes |

Planar modes need the registers programs use to reach the planes: sequencer index and data
at ports `0x3C4` and `0x3C5` (register 2, the plane write mask; register 4 bit 3, which
unchains mode `0x13` into the layout games call "Mode X"), graphics controller at `0x3CE`
and `0x3CF` (registers 0, 1, 3, 4, 5, 8: set/reset, enable, function, read plane, mode, bit
mask), and the four latches loaded by any read. Because every byte written to `0xA0000`
passes through this logic, `Cpu` needs a hook for memory writes and reads in
`0xA0000..0xC0000` when a planar mode is on; keep the fast path for everything else.

`int 10h`: service `0x0F` (current mode), `0x10` sub-services 0, 2, `0x12` (palette),
`0x1A` (display type: answer VGA), `0x11` sub-service `0x30` (font information), `0x12` with
BL = `0x10` (EGA information).

### Sound Blaster (stage 4)

Programs find the card from the `BLASTER` environment variable: set
`BLASTER=A220 I7 D1 T4`. Base port `0x220`: reset at `0x226`, read data `0x22A`, write
`0x22C`, status `0x22E`. Commands: `0xE1` version (answer 3.2), `0xD1` and `0xD3` speaker on
and off, `0x40` time constant, `0x14` play a block of 8-bit samples by DMA, `0x1C` play
repeating, `0xD0` and `0xD4` pause and continue, `0xDA` stop. The DMA controller's channel 1
registers (ports `0x02`, `0x03`, `0x0A`, `0x0B`, `0x0C`, page `0x83`) give the address and
length in the program's memory. When a block finishes, raise interrupt `0x0F` (IRQ 7) and
answer the acknowledgment read at `0x22E`. Samples go to `/dev/dsp` (spec 10) at
`1000000 / (256 - time_constant)` Hz.

### 32-bit DOS (stage 5)

- `cpu.rs`: 32-bit registers; the operand-size and address-size prefixes (`0x66`, `0x67`);
  the 386's added instructions (`movzx`, `movsx`, `bt` family, `shld`/`shrd`, `setcc`, long
  conditional jumps, `imul` forms, `bsf`/`bsr`); the control registers; descriptor tables
  and selector loading with their checks; protected-mode interrupts and privilege changes
  far enough for a DPMI host at privilege 0 with the program at privilege 3. No paging.
- `dpmi.rs`: answers `int 2Fh` AX = `0x1687` (is DPMI there: yes, version 0.9, 32-bit
  programs supported), provides the mode-switch entry, and `int 31h` services: descriptors
  (`0x0000` to `0x000C`), DOS memory (`0x0100` to `0x0102`), interrupt vectors (`0x0200` to
  `0x0205`), calling real-mode code (`0x0300` to `0x0302`), real-mode callbacks (`0x0303`,
  `0x0304`), version (`0x0400`), memory (`0x0500` to `0x0503`), address mapping (`0x0800`),
  virtual interrupt state (`0x0900` to `0x0902`). `int 21h` and other services called from
  protected mode are passed to the existing real-mode code with buffers copied through the
  first megabyte.
- The common extenders (DOS/4GW, CWSDPMI-based programs, PMODE/W) are themselves DOS
  programs stuck to the front of the file. They look for a DPMI host and use it when found.
  So the host above is what AXIOM provides; the extender stub still runs.
- Extended memory for the program: 64 MB by default.

## Stages

1. **Outside programs.** Tracing; a folder `programs/outside/dos/` with a `<name>.expect`
   file per program (format in spec 21); run each; fix what each shows. Aim for five programs of
   different kinds: a text-mode utility, a text editor, a compiler or interpreter, a
   mode-`0x13` game, a 16-colour game.
2. **Mouse.** Sample `system/dos/src/bin/mouse.rs` prints the position on a click.
3. **Screen modes.** Sample draws known colours in each mode.
4. **Sound Blaster.**
5. **32-bit DOS.** First a hand-made protected-mode sample; then a program built with a
   common extender.

## Done when

- Stage 1: five outside programs are named in `docs/STATUS.md` as run, each with what it was
  seen to do.
- Stage 2 and 3: the samples pass in the tests, and one outside program that needs a mouse
  and one that needs mode `0x12` are named as run.
- Stage 5: one outside 32-bit DOS program is named as run, and `identify` no longer refuses
  its kind.
- `tests/processor.rs` passes with every added instruction listed.

## Tests

- `tests/processor.rs`: one `same!` line per instruction. For 32-bit-operand forms the
  model runs with its operand-size state set and the host runs the same bytes without the
  prefix in 64-bit mode where the encodings agree; where they do not (for example `inc`
  with a one-byte opcode, which is a prefix in 64-bit mode), say so in a comment and test
  the two-byte form.
- `linux_windows_and_dos_programs_run`: the new samples.
- The desktop test style (`the_desktop_can_be_used_with_a_mouse`) for the mouse sample:
  click at a known point in its window, read back a pixel it lights.
- Spec 21's outside-program test, kind `dos`, over `programs/outside/dos/`. Outside
  programs are not committed; use only programs whose licence allows free use, and say in
  the `.expect` file's first comment line where each came from.
- No `attack` step in the kernel sense: `dosrun` is an ordinary program and can only hurt
  itself. But a DOS program must not be able to make `dosrun` read or write outside its
  model's memory: every address the 386 model forms is checked against the memory it owns.
  Add a sample that loads a descriptor with a huge limit and reads beyond the model's
  memory; `dosrun` must end it with a plain message, not crash.

## Open questions

- **How fast should it run?** Default: as fast as it goes, with the timer interrupt in real
  time (as `clock` does now). Add a `DOSRUN_SPEED` setting only when a named program needs
  it.
- **Is stage 5 worth it against running such programs some other way?** Default: yes, but
  last. It is the largest stage here by far; do stages 1 to 3 first and ask the owner before
  starting it.
- **Expanded and extended memory for 16-bit programs** (`int 67h`, `int 2Fh` AX = `0x4300`).
  Default: add when a stage 1 program asks; the trace line will show it.

## Documents to write from

- Ralf Brown's Interrupt List, for services and their registers.
- IBM's VGA and EGA technical references (or any public register-level description) for the
  planar registers.
- Creative Labs' "Sound Blaster Series Hardware Programming Guide".
- The DPMI specification, version 0.9.
- Intel's 80386 Programmer's Reference Manual.
