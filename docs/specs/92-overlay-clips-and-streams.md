# 92. Numbers, clips, streams and talking while playing

**Status:** Not built.
**Needs first:** 66 (stage 1), 87 (stage 1); 43 for heat and battery; 45, 46, 51, 84 (stage 2) and 87 (stage 3) for stage 2 on; 85 for stage 5.
**Needed by:** 96.

## Why

People show each other what they play. A system without a way to keep the last half minute, to stream, or to talk with friends while playing isn't one a
player stays with. AXIOM has a plan for a picture of the screen (66) and for sharing it in a call (51), and nothing for this.

## In scope

- Numbers over a game: pictures a second, how even they are, heat, battery.
- Keeping the last moments on a key press.
- OBS and a voice chat (Discord), by recipe, working over a game.
- Making films with the graphics chip.

## Out of scope

- A service for streams or clips, or uploading. AXIOM makes a file; what somebody does with it is theirs.
- Cutting films. Effects for the camera. Changing the game's picture (`ReShade` and its like are mods: 93).
- Films that are protected against copying stay black in clips, as the programs ask.

## Design

**The desktop draws the numbers,** above the game, from 87's record. Tools on other systems put code into the game for this, which protection against cheating dislikes.
Nothing here touches the game.

**Looking is one door:** `FRAMES` op 4 (`0xA023`), with the permission `screen`. Clips, OBS and calls all come through it, so there is one place that shows a sign and
one that can say no.

**What is private stays out.** A picture of the game's window has nothing else in it: no notices, no passwords from another window. A whole screen has, so it is a second choice.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/desktop.rs` | The numbers; the sign that someone is looking; the key |
| `system/kernel/src/frames.rs` | From 87. Op 4 and who may |
| `system/kernel/src/drm/intel/film.rs` | **new**, stage 5. The chip's part that makes films |
| `system/userland/src/bin/clips.rs` | **new**. `/axiom/clips`: the last moments, and the page with them |
| `system/userland/src/bin/xserver/` | The Composite extension, for the windows that were allowed |
| `system/userland/src/bin/portal/main.rs` | **new**, unless 116 has made it. "Screen cast" and one key, on D-Bus, for OBS and browsers |
| `apps/obs/recipe.toml`, `apps/discord/recipe.toml` | **new** |

## Contracts

### Numbers

- Off by default. The Windows key with G, or 91's setting: off, `Small` (pictures a second), `All` (and the slowest hundredth, time of the program and of the card, heat, watts, memory, battery).
- Four times a second, in a corner that can be chosen. While it is there the game's picture goes through the desktop unless the card can lay one picture over another (87);
  `All` shows which it is, because it changes what is measured.
- Never in a clip or stream, unless switched on for them.

### Clips

- **Off until somebody switches it on,** for each game or for all. Then the last 30 seconds (up to 5 minutes) are kept in memory only, at most 512 MB, and thrown away
  when the game ends.
- The Windows key with Alt and G, or the sign button's page: `Kept the last 30 seconds.` The file: `~/Videos/<game> <date> <time>.mkv`, H.264 or AV1 and Opus.
- A second key press begins and ends a longer one, with a red dot and the time in the bar. `/axiom/clips` learns of the keys as notices are told their buttons (57); the keys themselves never reach a program.
- Sound: the game's. The microphone only when chosen, on a track of its own.
- Made by the processor, a program does it (`ffmpeg`, by recipe) as an app beside the game; it gets turns as the others do (90). `This computer is too slow to keep clips of this game.`
  when it falls behind for 10 seconds, and then it stops, not the game.

### Looking

- The question of 51: `<app> wants to record your screen.`, with 51's buttons. **The kernel draws the choice** of a window or a whole screen, and remembers which app got which until that
  app ends. Op 4 answers 1 for anything else. A program can't name a window it wasn't given.
- The portal asks in the name of the program that called it, whose number the bus gives (`GetConnectionUnixProcessID`; the socket's `SO_PEERCRED` is the bus itself, 116). The permission and the dot are that program's, never the portal's. That number is of whoever *connected*, who may have become another program since (116): a permission needs more than it, and 51 says what.
- **As long as somebody looks,** a dot is in the bar, and over a full-screen game in the corner: it can be made small and not taken away. Clips and OBS alike.
- Through the portal: the version of `org.freedesktop.portal.ScreenCast` whose pictures travel by PipeWire. **Not confirmed** how small a part of PipeWire is enough; stage 4 traces OBS and Brave. By X11's Composite
  (what OBS calls window capture): only windows the person picked exist for that program.
- A window can say "not me" (Windows' `SetWindowDisplayAffinity`); it is black then. The system's questions, the sign-in, Passwords (67) and the keeper's (49) are always grey, as in 66.

### Talking

Discord's Linux version by recipe, fetched from its maker, else in Brave. Its own overlay puts code into games and isn't supported; its notices come through 57 and wait while a game plays,
calls too: any program could name its notice a call.

`Push to talk` is a key heard while the game is in front. `input` in 51 is far too much for that. **The person** sets one key for one app in Settings; no app can ask for it. Allowed: F1 to F24, the
extra mouse buttons, and Control, Alt or Shift by itself. Never a letter, digit, Enter or Backspace. The app hears only that key going down and up, and nothing while a question of the system,
the sign-in or a grey window is in front. It is offered as `org.freedesktop.portal.GlobalShortcuts`. **Not confirmed** that Discord uses that; if not, people use its voice detection, and its page says so.

## Stages

1. **Numbers,** for any window, in QEMU.
2. **Clips,** made by the processor.
3. **OBS:** a window, sound, a file, then a stream to a server on this computer.
4. **The portal:** a call in Brave that shows a game. Discord, with one key.
5. **Films by the chip** (85), and what it saves.

## Done when

- With clips on, a named game's slowest hundredth takes at most a twentieth longer than without, on the reference PC, once stage 5 is built.
- An hour's stream from OBS while playing, with no picture lost that OBS counts.
- Someone who is shown a clip and a stream finds nothing in them that wasn't the game.

## Tests

- `numbers_say_what_happened`: a program with a known rhythm; the number is within 1.
- `nobody_looks_unasked`: a program without the permission tries op 4, Composite, `GetImage` on the root, and the portal. All black or refused; the question comes once.
- `the_dot_stays`: a full-screen program and one that looks; the dot's pixels are there in every fifth picture.
- `attack`: op 4 for a closed window, 1,000 times a second, by a program that ends while it looks.

## Open questions

- **H.264 has patents.** Default: AV1 by the chip where it can, else H.264 by the program the person installed; the owner asks before AXIOM ships one itself.
- **Is the dot in the way for people who stream for a living?** Default: it stays, 6 pixels wide at the smallest.

## Documents to write from

- "XDG Desktop Portal: ScreenCast", flatpak.github.io. The Composite protocol, x.org. PipeWire's documentation on its protocol.
- Intel's manuals, "Media" volumes (85). The Matroska and Opus specifications (RFC 9559, RFC 6716).
