# 93. Saves, mods and big game libraries

**Status:** Not built.
**Needs first:** 40; 19, 47 (stage 7) and 89 (stage 2) for stage 3; 54, 56, 91 for stages 4 and 5.
**Needed by:** 91.

## Why

A save of 80 hours lost to a crash, to a cloud that took the wrong side, or to a broken mod is what players remember about a system. No system
looks after saves itself. AXIOM is going to have cheap copies of the whole tree (40), so it can.

Mods are the other half: people copy hundreds of files over a game's own, one of them is wrong, and the way back is to download 100 GB again.

And games are large: they need another disk, room for the files the graphics driver makes (shaders), and care that backups (54) don't
swallow them.

## In scope

- A copy of a game's saves before and after each time it is played, and bringing one back.
- Mods in layers above the game, each of which can be switched off, with the game's own files untouched.
- Libraries on several disks, moving a game, and seeing what takes the room.

## Out of scope

- A cloud for saves. Steam's own goes on working; 71 can keep the folder the same on two computers.
- A place to find mods, and tools for making them. Mods that change a running game's memory. Anything that gives an edge over others in a
  game played together: such a game's anti-cheat would throw the person out, and 94 warns.
- Changing saves.

## Design

**Copies come from the file system,** by op 0, 3 and 5 of `SNAPSHOT` (`0xA016`), not from a list of files that has to be right. The list only says which folders to
show. When it is wrong, the save is still in the copy of everything the person has.

**Where saves are:** the maker's recipe, or found by watching. What a game writes outside its own folder, and outside caches, during its
first hour is offered as "its saves". Taking over the community's list of thousands of games was looked at; **not confirmed** whether its licence
allows it, so it isn't planned.

**Layers instead of copying over.** Mount rooms (89) get one more kind: several folders shown as one. The game sees its files with the mods on
top. What it writes goes to a layer of its own. Turning a mod off is leaving its folder out next time.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/rooms.rs` | From 89. The kind `overlay`, by 47's contract |
| `system/userland/src/bin/unpack/boxes.rs`, `system/userland/src/bin/unpack/squeeze.rs` | From 19, which has neither: readers for `.zip` and `.7z` |
| `system/kernel/src/fs.rs` | Looking up, listing and writing in layers. 47's `/linux` and 73's trials use the same: whoever comes first writes it once |
| `system/userland/src/bin/games/saves.rs` | **new**. Before and after playing; bringing back |
| `system/userland/src/bin/games/mods.rs` | **new**. The list of mods, their order, what overlaps |
| `system/userland/src/bin/games/room.rs` | **new**. Sizes, moving, throwing away what can be made again |
| `tests/layers.rs` | **new**. The rules for layers, without QEMU |

`games` is 91's program. Before 91 is built, `saves.rs` is a command of its own: `/axiom/games saves`.

## Contracts

### Saves

- Before a game starts, and when the last program of its own family has ended (`PLAY` op 5; for Steam's games by 89's helper): `SNAPSHOT` named `game-<id>-<time>`, `<id>` as in 91. The names are kept by 40's rules, and
  besides the 10 newest for each game, at most 100 games, as long as a tenth of the disk is free.
- **Nothing changed: no new copy.** Asked by op 5 of `SNAPSHOT` (40) of all the person has, never by times and never by the list: a wrong list must not mean no copy.
- **Games themselves aren't in the copies.** `steamapps/common`, `steamapps/shadercache` and other places a recipe names lie in a set of files of their own, `games`, as `tries` does (40). Otherwise deleting a 100 GB game would free nothing.
  Where a game saves in its own folder, the recipe or the watching names those files, and they are copied to `~/.local/state/axiom/games/<id>/` before each copy.
- **On another disk** with AXIOM's format the copy is made there too, since Proton keeps saves in `steamapps/compatdata`. On any other kind of disk, on the game's page: `Saves on <disk> aren't kept.`
- `Go back to an earlier save` lists: when, how long was played since, and size. Going back first makes a copy of what is there now. Then op 3 brings
  the old one beside it, the two are compared, and their names are exchanged in one step (`renameat2`, flag 2). So it can be undone, and a cut in between leaves one whole save. Not while the game runs.
- **With a cloud:** after going back, `Steam may ask which save to keep. Choose the one on this computer.` 
- Saves are part of a backup (54) by default; the game's own files aren't.

### Mods

- A mod is a folder in the person's own home, `/home/<person>/.local/share/axiom/mods/<id>/<number>/`, with `mod.toml` (`name`, `from`, `added`, `on`, `order`, `into`) and `files/<into>/...`. Only `files` is the layer, so
  the game never sees `mod.toml`. Folders have numbers and never the mod's own name, which could hold signs that `mount` reads.
- Adding: a `.zip`, `.7z` or folder dropped on the game's page. Unpacked by 19's rules: no `..`, no links to outside, at most 200,000 files.
- **What it would change is shown first,** as `<n> files, <m> of them also in <other mod>`, and a program file (`.exe`, `.dll`, `.so`) is named by itself:
  `This mod brings programs. They can do anything the game can.`
- The room: `lowerdir=` the `files` of the mods that are on, the highest first, then the game; `upperdir` is `.written` beside the mods, `workdir` is `.work`. The helper makes it outside of Steam's rooms. For 51, layers of a room made by `/axiom/games`
  count as the game's own folder, the mods for reading only.
- `Play without mods`, once or always, leaves out the mods and keeps `.written`: the game's saves may be in it. When a game ends within 60 seconds of starting with a mod added since it last ran well, the page says:
  `<game> stopped right away. The last mod added was <mod>.` Buttons `Turn it off and try again`, `Leave it`.
- Mod managers that games bring along or people install go on working: they change `.written` and nothing else. `Throw away what was changed` makes a `SNAPSHOT`, shows what it will remove, **keeps every file that the recipe or the watching calls a save,** and
  removes the rest after a question.
- When the game's build number changes, `.written` may hide newer files: `<n> changed files are older than the game now.` Buttons `Show them`, `Use the new ones`, `Keep mine`.

### `overlay`

**The contract is in 47, "Layers".** Whoever comes first builds it as written there. This spec adds:

- At most 128 lower ones: 22. Without an upper one it is read-only. Option text longer than 32 KB: 22. `\:`, `\,` and `\\` stand for the signs themselves.
- `userxattr` is accepted; the mark for a folder that hides all below is then `user.overlay.opaque`, else 47's.
- `upperdir` and `workdir` are looked up through the caller's room, must be writable there and allowed by 51: else 30 or 13. So a layer is no way round a read-only mount. One inside a lower one, or the reverse: 22.
- Copying up goes under a name in `workdir` first, then renames. No room: 28, and the file below is what it was.
- Capital letters: Wine looks for a name in any spelling. A layer's `Data` and another's `data` are two folders on Linux too; the page shows such a pair
  as one line, `Two spellings`, with `Join them`.
- A lower layer that changes while it is mounted gives whatever was there; it never crashes or leaves the layers.

### Room

- `Where the room goes`: each game: its files, saves, mods, and what can be made again. The last (shader files, `steamapps/shadercache`, caches) has a button
  `Delete`, with `The next start takes longer.`
- Moving a game to another disk copies, compares, then deletes. A cut in between leaves the first copy. Steam's own files about where a game is
  (`libraryfolders.vdf`, `appmanifest_*.acf`) are changed only while Steam is closed.
- A library on a disk that was pulled out: its games stay on the page, grey: `On the disk <name>, which isn't connected.`
- A Windows disk with games on it is read, never written (39, 55): `Copy to AXIOM` for each game.

## Stages

1. **Saves** for a game that isn't in Steam (83), by command.
2. **Seeing and moving** (`room.rs`).
3. **`overlay`,** then mods for one named game that has many.
4. **Saves of Steam's games;** the pages in 91.
5. **Backups** know the difference (54).

## Done when

- A save deleted on purpose is back within a minute, by five of five people who play and don't know AXIOM.
- A named game with 50 mods, one of them broken on purpose: it starts again in one press, and the sum of the game's own files is what it was.
- A 100 GB game moves to another disk while the power is cut at five different moments; one whole copy is there each time.

## Tests

- `tests/layers.rs`: random orders of reading, writing, renaming, deleting in 1 to 5 layers, against Linux's `overlay` recorded once.
- `a_save_comes_back`: a small program that writes a save, starts and ends five times, deletes it. Again with the save in the game's own folder and mods on, then `Throw away what was changed`; with a list that names the wrong
  folder; and with a program that sets the file's time back.
- `attack`: `overlay` with 129 lower ones, an upper one inside a lower one, options of 64 KB (all 22), an upper one that is read-only in the room (30), a name with `:`; copying up while the disk is full.
- Archives with `..`, links, 200,001 files, and names that differ in spelling only.

## Open questions

- **A game that saves every minute for hours: is one copy at the end enough?** Default: also one every 30 minutes, of the last three.
- **Should mods be shared as a list?** Default: `mods write` and `mods do`, like 72's set-up file, without the files themselves.

## Documents to write from

- "Overlay Filesystem", docs.kernel.org. Valve's page "Steam Cloud" for makers of games.
- 40, 47 and 73 for what already exists here.
