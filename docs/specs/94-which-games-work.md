# 94. Which games work, and anti-cheat

**Status:** Not built.
**Needs first:** nothing for stages 1 and 2; 89 for stage 3; 55, 56, 91 for stage 4.
**Needed by:** 91.

## Why

"Will my games work?" is the first question of everyone who plays, and the usual answer comes after switching. For some of the most played games
the answer is no, and will stay no: their protection against cheating is a driver for Windows' own kernel, and no other system can load it. Someone
who finds that out after wiping Windows was let down.

AXIOM can answer before. That needs a list that is honest and a program that reads what somebody owns, on their present system.

## In scope

- `docs/GAMES.md` and a list a program can read: each game, its mark, version, date, and who tried it.
- A checker that reads a Steam library, on AXIOM, Linux and Windows, without sending anything.
- What AXIOM does and says about anti-cheat.

## Out of scope

- Making protected games run by pretending to be Windows or Linux in a way their protection would believe. **Never** (decision 16): it is what cheats do,
  it gets people banned, and it breaks promise 6.
- Loading a kernel part from a game's maker. Never, for anyone.
- Judging games. Reading lists of other projects without their consent.

## Design

**A mark is something a person did,** as in 56: never without a date, a version of the game, and the computer. Reports from people come later and are kept
apart from marks.

**Two different noes.** `Doesn't work yet` is ours to mend. `Can't work here` is the maker's choice. People can wait for the first only.

**The checker works without a network.** It carries the list it was made with and says how old it is. What somebody owns is nobody's business.

**Where protection does allow it:** Easy Anti-Cheat and BattlEye have versions for Linux that a game's maker can switch on for Proton; Valve writes so on its page for
makers. Those are ordinary Linux programs, and may work here. They may also look at the system and refuse AXIOM. Then the game gets `Can't work here`, with that
reason, and the owner can write to the maker.

## Where it goes

| File | Change |
|---|---|
| `games/list.toml` | **new**. The list. One block for each game |
| `docs/GAMES.md` | **new**. Made from it, for reading; and how to try a game |
| `src/games.rs` | **new**. Reads Steam's files; compares; prints. Also makes `docs/GAMES.md` |
| `src/lib.rs`, `src/main.rs` | `cargo run -- --games [FOLDER]` |
| `tools/game-check/` | **new**, stage 2. The same as one small program for Windows and Linux, with a window |
| `tests/games_list.rs` | **new**. The list's rules, and damaged Steam files |

`src/games.rs` has no use of AXIOM's other parts, so that `tools/game-check` can take it as it is.

## Contracts

### The list

```
[[game]]
steam = 220                   name = "Half-Life 2"
mark = "untried"              # works, works-except, not-yet, cannot, untried
version = ""                  # the game's own, or its build number
tried = ""                    # 2027-03-01, and then `by`, `on` (a row of docs/COMPUTERS.md), `axiom` (a commit), `proton`
except = ""                   # one sentence, for works-except, not-yet and cannot
protection = ""               # its name, and `protection-said`: an address and a date where the maker says what it allows
```

- `works`, `works-except`, `not-yet`: with `tried`, `version`, `by`, `on` and `axiom`, or `tests/games_list.rs` fails. `cannot`: with `protection-said`, or `tried`.
- `works` means 83's rule: an hour, the right speed, sound, saves that are there after a restart.
- A mark older than 12 months, or than two big versions of AXIOM, is shown with `Tried long ago`.
- A game that isn't in the list is `untried`. Never guess from a game that is like it.
- The list starts with what is known without trying: **the most played games with protection that needs Windows' kernel,** each with the maker's own page as
  proof. None is entered from memory.

### Words

| Mark | What a person sees |
|---|---|
| works | `Works. Tried on <date> with version <version>.` |
| works-except | `Works, except: <except>` |
| not-yet | `Doesn't work yet: <except>` |
| cannot | `Can't work on AXIOM. <maker> protects it with <protection>, which only runs inside Windows. AXIOM can't change that. You can play it from another computer (Playing from elsewhere).` |
| untried | `Nobody has tried this yet.` |

The end: `<a> of your <n> games work, <b> can't, and <c> haven't been tried. This list is from <date>.` **Never a percentage and never "ready to
switch".**

### Reading a library

- Looked for: Windows' registry `HKCU\Software\Valve\Steam`, `SteamPath`; on Linux `~/.steam/root`, `~/.local/share/Steam`, `~/.steam/debian-installation`, and Flatpak's place. Or
  the folder that is given.
- `steamapps/libraryfolders.vdf` for all places, and `steamapps/appmanifest_*.acf` in each: `appid`, `name`, `buildid`. That is what is **installed**. What is only owned lies in files whose
  form Valve doesn't publish: it isn't read, and the result says `installed games`.
- The form: `"key" "value"` and `"key" { }`, with `\\`, `\"`, `\n`, `\t`. At most 16 MB, 64 deep, 100,000 entries. Damaged: `<file> can't be read, so its games are missing here.`
- Other accounts' names, `LastOwner` and paths are neither printed nor kept. Files are opened for reading only.
- Tools and runtimes (Proton, "Steamworks Common Redistributables") aren't games: a list by number.

### The program for Windows

One `.exe` under 5 MB, no installer, no administrator, no connection, nothing written. It says that at the top. Its source is in this repository, and 62 makes it so that
others can build the same bytes.

## Stages

1. **The list's form, its test, and `cargo run -- --games`** on this PC's library. `docs/GAMES.md` with what has been tried: nothing yet.
2. **The program** for Windows and Linux. It runs on Windows and, as a check of `winrun`, in AXIOM.
3. **Marks** from 89's stage 7, and the protected ones with proof.
4. **In AXIOM:** before installing (55) for a Windows found on the disk; on each game's page (91); the list comes with the store's (56).
5. **Reports from people:** a form shown whole before it is sent (promise 1); counted beside the mark, never made into one without a second look.

## Done when

- For 50 games that a person who had nothing to do with the list picks from what is played most, the checker is right for 45 a month later. `Untried`
  counts as wrong.
- Five people who play run it on their own Windows and say afterwards what won't work for them, without help.

## Tests

- `tests/games_list.rs`: each rule of the list; `docs/GAMES.md` is what the list makes; Steam files cut at every byte, 65 deep, with 100,001 entries, in other alphabets, with paths
  that lead back to themselves.
- The Windows program under `strace` in Wine or in AXIOM: it opens no connection and writes no file.

## Open questions

- **May game names and Steam's numbers be listed?** They are facts. Default: yes, names and numbers only; no pictures, no text from the shop.
- **What if a maker switches protection on later?** Default: `cannot` from the day it is seen, the old mark in `git`.
- **Who tries fifty games?** Default: the owner's own library first. The checker's target waits until there are more people.

## Documents to write from

- Valve's pages "Proton" and "Anti-cheat" for makers of games, partner.steamgames.com.
- Epic's and BattlEye's own pages on Linux and Proton. Each game's maker for what it allows.
