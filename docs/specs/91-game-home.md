# 91. The game page, and playing from the sofa

**Status:** Not built.
**Needs first:** 35, 88 (stage 1), 90 (stage 2); 56, 83 (stage 5), 89, 93, 94 for stage 2 on; 50 and 58 for stage 3; 43 for stage 4.
**Needed by:** 96.

## Why

Games come from Steam, from the store, from an old disc and from DOS. In AXIOM they would be lines in a menu between a calculator and a terminal. And with only
a controller in the hand nothing can be opened at all.

Consoles have shown what people like: one page with what they played last, one press to go on, and a game that stops when they walk away
and goes on where it was.

## In scope

- One page with every game on the computer, whatever it came from.
- Using that page, and the few questions a player meets, with a controller alone.
- Pausing a game and going on, also after sleep.
- Settings for each game that AXIOM itself carries out.

## Out of scope

- A shop, friends, points, news, advertising. Pictures fetched from somewhere without being asked for.
- Replacing Steam: its games start through it, and its own large view (`Big Picture`) stays there for those who like it.
- The whole of AXIOM by controller. Beyond the page there is a pointer moved by the stick.

## Design

**A list, not a shop.** The page shows what is there and never what could be bought.

**An ordinary program,** made with the kit (35), that can be left out. The kernel knows only `PLAY`.

**Pausing is stopping the family's threads,** which AXIOM can do for any program. The game's picture stays as it was. Saving a game's whole
memory to the disk was turned down for the reasons in the roadmap's row on hibernation, and a card's memory makes it harder.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/games/main.rs` | **new**. `/axiom/games`: the page and the command |
| `system/userland/src/bin/games/find.rs` | **new**. Reading the sources; tested on the host |
| `system/userland/src/bin/games/rows.rs` | **new**. Moving about with a controller; tested on the host |
| `system/userland/src/kit/` | From 35. A mark for the chosen thing that can be seen from 3 metres; letters on the screen |
| `system/kernel/src/task.rs` | A paused family |
| `system/kernel/src/desktop.rs` | The sign button, `Paused` on a window, a game's window fills the screen |
| `src/games.rs` | From 94. Its reader of Steam's files, taken by `#[path]` |
| `build.rs` | `put` for `axiom/games` |

## Contracts

### What is a game

| Source | How it is found | How it starts |
|---|---|---|
| Steam | 94's reader | `steam steam://rungameid/<number>` |
| The store | A recipe with `game = true` | Its `start` |
| DOS and old consoles | Folders the person adds; endings from 83 | The program that opens them |
| By hand | `Add a program` | As given |

Read again when the page opens and when a folder changes (02, stage 4). A name shown is cut to 100 letters and cleaned as in 38. Two sources of the same game stay two lines.

### The page

- `Go on` (the last five), `All`, a search. For each: name, when last played, how long, its mark (94), and `Play`.
- Its picture: from the game's own files, or Steam's folder `appcache/librarycache`. Else its name in large letters. Never fetched.
- How long somebody played is kept in `~/.local/state/axiom/games`, and leaves the computer only by 70's rules for a child, who is told.
- `Play` makes 93's copy, applies the settings below, then starts the game's first process, which calls `PLAY` op 5 (a family of its own) and op 3 (this is a game) before `exec`. Without op 5 the game would
  belong to the page's family, and pausing it would pause the page.
- **A Steam game belongs to Steam's family,** because an open Steam starts it itself. 89 finds how to tell the programs of one game (Steam gives each a number in its environment, **not confirmed**). Until
  then `Pause` isn't offered for them, and 93 takes the end of the game's window as its end.

### Settings for a game

`When pictures are shown` (87), `At most <n> pictures a second`, `Size` (enlarged by whole steps or smoothly), `Numbers on the screen` (92), `Mods` (93), `Speed` (43's plan while it
plays), `Which Proton` (opens Steam's own setting). Each has `As usual`. They are lines in 14's settings file: `game.<id>.limit = 60`. `<id>` is `steam-<number>`, `app-<recipe>`,
or `file-` and the first 16 digits of the path's SHA-256.

### With a controller

- Cross or stick moves; the lower button chooses, the right one goes back; the upper ones change the row. Everything can be reached in both directions, and the
  chosen thing is always in view.
- Letters: a keyboard on the screen, for searching. For a password too, at the sign-in and in set-up: the letters lie in a new order each time, the chosen one isn't shown or marked, and only a dot
  appears. For unlocking, 50's PIN works the same way where 50 allows one.
- **The sign button, held for a second:** `Go on`, `Pause and leave`, `End the game`, the sound, the battery, `Turn off`. It works in every game, and no program can
  take it away. Steam uses a short press; that stays Steam's.
- AXIOM's own questions (51, 57) can be answered with it. `Don't allow` is marked first when a controller is used, and the half second in 51 holds.
- **AXIOM's questions, the sign-in and the held sign button listen only to real controllers,** never to one made through `/dev/uinput` (88). Otherwise a program could press `Allow` for itself.
- `Start with the game page`: a setting, off. On, the page opens after signing in. The desktop is one line away in it.

### Pausing (`PLAY` op 4)

- Every thread of the family stops at its next return from the kernel. Nothing else changes: files, sockets and memory stay. Signals wait, except 9.
- `CLOCK_MONOTONIC` and Windows' tick counts **go on**, as for a program that got no turn. After a long pause some games jump; the page says what is known.
- Connections aren't kept alive: `<game> is played with others and will lose its connection.` before the pause, when the family has one open.
- Its sound fades out in 100 ms and in again. Its pictures on the card stay in memory. Its controller goes to the page.
- **Before sleep** (43) the family that is playing is paused, and goes on after waking when the person comes back to it, not before.
- Not enough memory for another game: `<game> is paused and takes <n> GB. End it?` Nothing is ended without that question.
- An assistant (79) or another program can't pause: only `/axiom/games`.

## Stages

1. **The page,** with DOS games and programs added by hand, by mouse, keyboard and a made-up controller.
2. **The store's and Steam's games,** marks, saves, settings.
3. **By controller alone,** from signing in to turning off, with letters on the screen. It reads itself aloud (58).
4. **Pausing,** then over sleep.

## Done when

- Five people who own a console and don't know AXIOM: from a computer that is off to playing the game they played last, with a controller only, within
  2 minutes; and turn it off again.
- Twenty named games paused for an hour and over a sleep; at least 18 go on.

## Tests

- `tests/games_list.rs` (94) for the sources. `rows.rs`: from every place, every other can be reached; nothing is reached that isn't seen.
- `a_paused_game_stands_still`: 88's `pads`, a program that counts; paused 5 seconds; the count stood still, its files are whole, signal 9 ends it.
- `the_sign_button_always_works`: with a program that grabs the controller, holds the pointer and fills the screen.
- `attack`: `PLAY` op 4 from another program, for a family that isn't there, for the page itself, for the one with the X11 server. Op 5 from a program that isn't a new
  child of the page. A made-up controller that answers a question of 51, holds the sign button, signs in: nothing happens.

## Open questions

- **Is the page there for people who don't play?** Default: it is on the disk and in the menu under its name; `Start with the game page` is off.
- **Letters on the screen in other alphabets?** Default: with 59.
- **Steam started for one game stays open. End it afterwards?** Default: no.

## Documents to write from

- Valve's pages "Steam browser protocol" and "Steam Deck compatibility review process": what they ask of games with a controller.
- "Xbox Accessibility Guidelines", learn.microsoft.com.
