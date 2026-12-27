# 96. Handheld PCs for games

**Status:** Not built.
**Needs first:** 38, 43, 65 (stage 4), 88 (stage 4), 91; 44, 45 for stage 2; 86 (stage 5), 87, 92, 94 for stage 3; 53, 55 for stage 5.
**Needed by:** none.

## Why

A handheld is where people already play on a system that isn't Windows, and where Windows is liked least: small screen, no mouse, a battery. Whoever does this well
is taken seriously by players. It also has a mercy: thousands of people have exactly the same machine, so one that works, works for all of them.

It comes last because it needs nearly everything else first.

## In scope

- One named handheld, completely. By default Valve's Steam Deck with the LCD screen.
- Its own controls, screen, sound, battery, fan, sleep, and its card for games.
- Choosing between a long battery and more speed.

## Out of scope

- Other handhelds, until the first has passed. Then each is a row in 65 with its own list.
- Phones and tablets ("Deferred"). Docks beyond a screen, network and USB. Writing the handheld's own firmware.
- Replacing Valve's system for people. AXIOM is put beside it, and the way back is tested first.

## Design

**One machine, not a kind.** Everything about it is in one file; nothing in the rest of the kernel asks "is this a handheld?".

**Touch, stick and pad are ways to move the same pointer** for whatever isn't made for a controller. 91 is the normal way.

**The chip's limits are the maker's.** AXIOM lets a person choose less power than that, and never more.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/machine/deck.rs` | **new**. What is where on this machine: panel turned by 90 degrees, buttons, sensors, limits |
| `system/kernel/src/input/pad.rs` | From 88. The built-in controller's own reports |
| `system/kernel/src/quirks.rs` | From 65. One line that names `deck.rs` for this machine |
| `system/kernel/src/gfx.rs` | Draws turned by 90 degrees, on the firmware's screen too, so that stage 1 is upright |
| `system/kernel/src/power.rs` | From 43. A limit in watts; the fan's curve |
| `system/kernel/src/screen/amd.rs` | From 86. The built-in panel: turned, brightness, 40 to 60 a second |
| `system/kernel/src/desktop.rs` | One finger as a pointer; larger points on a small screen |
| `system/userland/src/bin/games/quick.rs` | **new**. The side page |
| `docs/COMPUTERS.md` | From 65. Its row, and how to go back to what was on it |

## Contracts

### Controls

- Sticks, triggers, cross and buttons are one controller (88). The buttons at the back have names (`BTN_TRIGGER_HAPPY1` to `4`). In the desktop, right pad and stick move the pointer and the right trigger presses.
- The two buttons that belong to the system: the left one, held for a second, opens 91's page as the sign button does, and pressed shortly goes to the family in front; the right one
  opens the side page. Held for 5 seconds: `Turn off`, by the machine itself after 10.
- Turning the machine (gyroscope) is a second device beside the controller, as Linux shows it, and only to the family in front. Which way somebody holds a computer is theirs: not to programs in the back.

### The side page

Over the game, which goes on or is paused as the person chose. Brightness, sound, `At most <n> pictures a second` (30, 40, 60) with the screen's beat following, `Power` (3 to 15 watts, in steps of 1), the numbers of 92, Wi-Fi, `Sleep`.
Settings are kept for each game. Below the numbers, `About <n> hours <m> minutes at this rate`, from the last 5 minutes.

### Power

- The side page sets it with `POWER` op 5 (43), which is only for `/axiom/games`.
- The limit goes to the chip's own control (its SMU, 86). The firmware's greatest and the maker's are both kept; the smaller holds. If the answer doesn't come within 100 ms: the default, and the log says so.
- Heat: 43's rules. The fan follows a curve from this machine's firmware; if it can't be read for 2 seconds, the fan runs at full speed.
- **The power button, short,** in place of 43's question: pause (91) and sleep. Two presses still lock (77). Awake again: the lock (50), if the person has one, else the same picture, within 4 seconds;
  playing when a button is pressed.
- 5% left: 43's words, over the game, and the game is paused.

### Installing

- From a USB stick through a dock, or a card in the slot; 55's page, by controller, turned the right way from the first picture.
- **First of all it says how to go back:** the maker's own image and its address, and `You need a second computer for that.` Where there is free space, beside what is there is the default.
  Where there is none, and the maker's system probably fills the disk (**not confirmed**, look on the machine), the card in the slot is. Erasing is never chosen beforehand.
- The firmware's own menu isn't changed.

## Stages

1. **Starts from a stick,** the picture the right way round, keyboard by USB.
2. **Controls, touch, sound, Wi-Fi.** The game page.
3. **The card:** this is 86's stage 6, built here. A named game for an hour.
4. **Battery:** the limit, the fan, sleep with a game paused.
5. **Installing and going back.** Two weeks of daily use by someone who plays.

## Done when

- Ten named games with the mark `Works` on it.
- 100 times asleep and awake during a game; 99 go on.
- Three hours of a named light game at 40 pictures a second, or at least nine tenths of what the maker's own system reaches with the same limit.
- Someone goes back to the maker's system with the page alone.

## Tests

- `pad.rs` with recorded reports of the built-in controls (`tests/pads.rs`).
- The turned panel: a screenshot test in QEMU with a screen of 800 by 1280 turned by a setting.
- `attack`: a limit of 0, of 1,000 watts, 1,000 changes a second.
- **By hand, on the machine. Not run yet.** Everything above.

## Open questions

- **Which machine?** Only the owner can buy one. Default: a used Steam Deck LCD: its parts are known, its maker publishes the image to go back, and 86's built-in chip is in it.
- **Is its Wi-Fi's driver within reach?** 44 left Wi-Fi's question open. Default: a USB adapter until then, and `docs/COMPUTERS.md` says so.
- **The touch screen for more than a pointer?** Default: no gestures beyond 38's.

## Documents to write from

- AMD's published manuals (86). Valve's "Steam Deck Recovery Instructions", help.steampowered.com.
- Linux's `hid-steam` driver is under the GPL: it may not be read. The controls' reports are recorded from the machine itself.
- "Linux Gamepad Specification", docs.kernel.org.
