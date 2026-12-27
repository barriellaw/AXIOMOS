# 83. Games that need no graphics card

**Status:** Not built.
**Needs first:** nothing for stages 1 and 2; 10 for stage 3; 16 (stages 1 to 3) and 88 (stage 1) for stage 4; 07 (stage 4) for the puzzles; 11 (part A), 46 and 56 for stage 5.
**Needed by:** 91, 93.

## Why

This is the first thing anyone who likes games can try in AXIOM, years before 3D on a real PC. Old games, small games and emulators
draw with the processor. `ffplay`, which uses SDL, has run in AXIOM once, by hand (`docs/STATUS.md`). No game has. And 16 leaves out what DOS
games were known for: their music (FM), and the joystick (`port_in(0x201)` answers `0xFF`).

## In scope

- A named list of free games, emulators and ScummVM, unchanged, tried and made to work.
- What they need from the X11 server and the kernel to draw fast enough.
- For DOS: FM music (AdLib and OPL3) and the joystick.
- Opening a game file by double-clicking it.

## Out of scope

- Games themselves, except free ones that their makers allow to be passed on. **AXIOM never offers, links to or looks for copies of games or of
  a console's own software (BIOS).** The person brings their own.
- Emulators of consoles that need a graphics card: after 84. Copy-protected discs.
- DOS programs' digital sound and 32-bit DOS: 16.

## Design

**Real programs, by recipe** (46, 56), instead of emulators of our own. The one exception is DOS, where `dosrun` exists already and FM
belongs beside its other parts.

**Few and good.** One for each need. A long list nobody has tried is worth less than ten that work.

**The path from picture to screen is what is slow,** not the games: 31 ms for 1024 by 768. MIT-SHM (84, stage 1) takes one of three copies away and 87's
stage 2 the slowest. Stage 1 here measures which is needed first.

## Where it goes

| File | Change |
|---|---|
| `apps/<name>/recipe.toml` | **new**. One for each program below |
| `system/userland/src/bin/dosrun/fm.rs` | **new**. The two FM chips, written from their manual; tested on the host |
| `system/userland/src/bin/dosrun/main.rs` | Ports `0x388` to `0x38B` and `0x201`; the joystick from 88 |
| `system/userland/src/bin/xserver/` | What a game asks for and doesn't get. Each case goes into `tests/xserver.rs` |
| `tests/outside/` | One `.expect` file for each program that can start without a window |
| `tests/games.rs` | **new**. Plays each for a minute from written keys; ignored unless asked for |
| `tests/fm.rs` | **new**. Tones compared with recordings, without QEMU |
| `docs/GAMES.md` | From 94. The rows |

## Contracts

### The first list

| For | Program | Licence, to be checked in stage 1 |
|---|---|---|
| Point-and-click adventures | ScummVM | GPL |
| DOS, with everything | DOSBox Staging, beside `dosrun` | GPL |
| Consoles up to the 1990s | RetroArch with three cores that need no card | GPL; each core has its own |
| A shooter with free data | Chocolate Doom with Freedoom | GPL; BSD |
| Strategy | OpenTTD, The Battle for Wesnoth | GPL |
| Puzzles in one window | Simon Tatham's Puzzle Collection (GTK 3, which 07's stage 4 made possible; `yad` is the only GTK 3 program that has run) | MIT |

They run as programs of their own; none of their code goes into AXIOM (decision 11).

### How a game is judged

`docs/GAMES.md`'s marks (94). `Works` needs: an hour's play by a person; the right speed (its own counter within 1 in 100); sound; no key stuck
after changing windows ten times; its save is there after a restart of AXIOM. So before stage 3 the best mark is
`works-except`, `no sound`. A program without a counter: its clock or an animation against a stopwatch, over 5 minutes.

### FM

- It is an OPL3. Ports `0x388`, `0x389` (first set), `0x38A`, `0x38B` (second). The same chip answers at `0x220` to `0x223`, `0x228` and `0x229`, because 16 announces a
  Sound Blaster there. Reading `0x388`: the timers' bits; bits 1 and 2 are 0, which tells an OPL3 from an OPL2 (**not confirmed** here, check in the manual).
- 18 voices of two parts, of which six pairs can be joined to four parts; 8 shapes; the rhythm voices.
- **Time for the FM timers and the joystick is a count,** because games wait by reading a port a few dozen times, which takes `dosrun` almost no real time: each
  instruction adds 0.2 microseconds, each port read 1, and the count never falls behind real time. Timer 1 counts in steps of 80 microseconds, timer 2 of 320.
- **Channel 0 of the PC's timer,** which music drivers speed up and `dosrun` ignores today (`port_out`, always 18.2 a second): ports `0x43` and `0x40` set how often
  interrupt 8 comes, up to 2,000 a second, and `0x40` reads the count. The clock at `0x46C` moves only when the program's own handler passes the interrupt on.
- Made at the chip's own 49,716 samples a second, then turned into the mixer's rate. In whole numbers only, as the chip did.
- At most a tenth of one processor of this PC for all 18.

### The joystick

Port `0x201`: a write sets the lower four bits; each falls to 0 after 24 + 1,100 × axis microseconds (axis from 0 to 1), by the count above. The upper four bits are
the buttons, and **pressed reads 0**. No controller: `0xFF`, as today. Service `0x15`, function `0x84`: DX 0 gives the buttons in AL, bits 4 to 7; DX 1 the axes in AX, BX, CX, DX; no
controller: carry set. Times and bits are to be checked against IBM's reference.

### Opening game files

By 46's `opens`: a table in each recipe of ending to program (and core), the path given as one argument after `--`, so that a name can't become an option. Endings that
belong to one console only; for `.iso` and `.bin` the person picks. A folder: `scummvm --auto-detect --path=<folder>`. Before RetroArch starts, AXIOM looks for the files
that core's recipe lists; if one is missing: `This game needs the software that came inside the <console>. AXIOM can't provide it.`

## Stages

1. **Look:** each program copied from a Linux PC, folders by `--add`, one program for each start of AXIOM (the whole disk is read into memory, and Wesnoth's data alone
   is 193 MB here). The puzzles may need more than 07's stage 4 gave. Each is started, its missing calls and requests written down (`target/axiom-missing.txt`). Speeds.
2. **Without sound:** the list plays, by keyboard and mouse.
3. **With sound,** on 10. If a program knows only newer ways, 45's.
4. **FM and the joystick** in `dosrun`; three old shareware games that may be passed on.
5. **Controllers** (88), recipes in the store (56), files open by double-click.

## Done when

- Six of the seven named programs have the mark `Works`, each played by a person for an hour, 1024 by 768 or their own size, in QEMU with KVM.
- Someone who has copied their own old game from its disc to a folder on another computer plays it within 15 minutes, with only what is on the screen to help.

## Tests

- `tests/games.rs`: starts each, sends the keys in `tests/games/<name>.keys`, waits up to 60 seconds for one fixed scene (a menu, or a recorded demo with a set seed)
  and compares one named rectangle, at most 2 in 100 dots different. Only a grey picture of 32 by 32 is kept, never the game's own. Needs the programs;
  `SKIPPED: <name>`.
- `tests/fm.rs`: 40 tones against recordings from Nuked-OPL3, run once on Linux at a version written beside them: pitch within 0.2%, loudness of each part within 1 dB; every port with every
  value a million times at random.
- Which chip a game finds: a small program in `system/dos/` that looks for it as games did.

## Open questions

- **RetroArch or a program for each console?** Default: RetroArch. Its look is its own and works from a sofa.
- **Is Freedoom's data small enough for the disk image?** Default: it isn't in the image; the store has it.

## Documents to write from

- Yamaha's "YM3812" and "YMF262" application manuals. The "AdLib Music Synthesizer Card" manual. IBM's "Game Control Adapter" reference.
- Gambrell and Niemitalo, "OPLx decapsulated": the chip's two inner tables, which the manuals probably lack.
- Each program's own user manual. No code is read.
