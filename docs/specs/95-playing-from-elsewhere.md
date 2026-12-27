# 95. Playing from another computer

**Status:** Not built.
**Needs first:** 44, 46 (stage 4), 51, 56, 88 (stage 3); 45 for stage 2; 87 for stage 3; 85 for stage 4.
**Needed by:** none.

## Why

Some games can't work on AXIOM (94), and some computers are too weak for others. Both can still be played: the game runs on another computer, the
picture comes over the network. It is the honest answer to "but I need that one game", and it needs no graphics driver on this side, so it can come
long before 86.

## In scope

- Playing from a PC in the same house: Moonlight, and Steam's own streaming after 89.
- Playing from a service, in Brave.
- What makes it feel close: little delay, the mouse held, controllers, sound in time.

## Out of scope

- AXIOM as the computer the game runs on. After 86 and 92, with the program Sunshine; a spec then.
- Reaching the house from outside: 69 has the ways in; this uses them as they are.
- A service of our own. Recommending one: they are listed by name in the order of the alphabet, with what was tried.
- Getting round a service's or a game's own rules about streaming.

## Design

**Existing programs.** Moonlight is open source (GPL) and runs as an app. Steam Link for Linux was found only as a Flatpak, which 19 and 56 leave out; the client in 89 can
stream by itself. The services work in a browser.

**Measure the whole way.** The network is only one part: the picture is taken apart, travels, is put together and waits for the beat. 87's record covers the end on
this side; Moonlight tells the rest.

## Where it goes

| File | Change |
|---|---|
| `apps/moonlight/recipe.toml` | **new** |
| `docs/PLAYING_FROM_ELSEWHERE.md` | **new**. For people: what is needed on the other computer, step by step |
| `system/kernel/src/net/` | Large bursts of UDP without loss; groups (multicast), which 44 doesn't have; `/proc/net/udp` |
| `system/userland/src/bin/xserver/` | What the two ask for |
| `tests/apps.rs` | From 46. Moonlight against a made-up other side |

## Contracts

- **From Moonlight to the other PC:** the program there is Sunshine (open source). Pairing by the four numbers Moonlight shows. AXIOM asks once for `local-network` (51): `Moonlight wants to find devices on your network.`
- **UDP:** a socket's room for what waits is what the program asked for, up to 8 MB (`SO_RCVBUF`), told back truthfully. All sockets' waiting bytes together: at most a sixteenth of the memory, asked through `mem::tight`. 100 million bits a second for a minute with less than 1 packet in 10,000 lost inside AXIOM. The sender numbers its packets; what is lost before AXIOM, by the card's queue and by the socket (`drops` in `/proc/net/udp`) is reported apart.
- **Finding computers:** `IP_ADD_MEMBERSHIP` (option 35) needs `local-network`: else 13. Only `224.0.0.251`, port 5353: else 19. What comes to that address and port reaches the sockets that joined, past 44's rule on what comes in unasked, and
  nothing else does. At most 32 sockets. Typing the other computer's address always works too.
- **Putting the picture together:** by the processor at first (`ffmpeg` in Moonlight). 1920 by 1080, 60 a second, H.264, takes less than 8 ms a picture on the reference PC, or the app says which size does. By the chip: see stage 4.
- **Mouse and keys:** Moonlight holds the pointer (88). The Windows key stays AXIOM's: `Send the Windows key to the other computer` is a choice on the window's menu, and Control+Alt+Shift+Q, Moonlight's own, always leaves.
- **Controllers** go across with rumble. **Sound** at most 40 ms behind the picture.
- **A bad line:** the program's own message, and AXIOM's page for the network (44) one press away. AXIOM doesn't change the program's settings.
- **In Brave:** the browser's own holding of the pointer, controllers (`Gamepad`), and full screen work, checked with public test pages first. Services that insist on Widevine: 46 says what holds.
- **On a game's page (91)** with the mark `cannot`: `Play it from another computer` leads to `docs/PLAYING_FROM_ELSEWHERE.md`'s page in help. No service is named there.

## Stages

1. **Moonlight,** by cable, picture and mouse. It draws without a card at first.
2. **Controllers, sound.**
3. **Delay:** measured, and where it goes; `Fastest` (87); the UDP numbers.
4. **The picture by the chip.** 120 a second. No spec builds decoding by the chip yet ("Deferred" in the roadmap); this stage writes it as a part of its own beside 92's `film.rs`, or waits.
5. **Services in Brave:** three named ones, for an hour each.

## Done when

- By cable, 1920 by 1080 and 60 a second for an hour from a Windows PC in the same house, less than 1 picture in 1,000 missing; from button to screen at most
  5 ms more than Moonlight on Linux on the same PC.
- A game with the mark `cannot`, named, is played this way for an hour, if its maker allows streaming.
- Someone who has both computers and no help sets it up from the page within 20 minutes.

## Tests

- `a_burst_of_packets_arrives`: 100 million bits a second of UDP from this computer (`Net::Open`), counted.
- `attack`: a group other than the one allowed, 33 sockets, `SO_RCVBUF` of 4 GB, 1,024 sockets that never read while packets come; answers with names of 64 KB and names that point at themselves.
- `tests/apps.rs`: Moonlight opens, finds a made-up computer, shows its numbers.
- **By hand. Not run yet.** The checks above; Wi-Fi at 5 GHz; a second person watching films on the same network.

## Open questions

- **Moonlight needs Qt and OpenGL or Vulkan. Will it start with the processor drawing?** Default: try; if not, stage 1 waits for 84's stage 1, and this line says so then.
- **Will services refuse a browser on an unknown system?** Default: say which did, with the date. Don't make Brave claim to be on another system.

## Documents to write from

- Moonlight's and Sunshine's own documentation. The W3C's "Pointer Lock" and "Gamepad".
- RFC 6762 and RFC 6763 (finding things nearby by name).
