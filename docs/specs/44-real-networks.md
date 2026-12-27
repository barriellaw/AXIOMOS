# 44. Networks on real PCs

**Status:** Not built.
**Needs first:** 06, 38; 49 for stage 7; 63 to run `/axiom/network`.
**Needed by:** 53, 54, 56, 60, 65, 69, 71, 76.

## Why

Spec 06 gives AXIOM a network inside QEMU: one virtual card, IPv4, one address asked for at start.
A real PC moves between networks, has other cards, and sits beside strangers in a café.

## In scope

- Wired: USB adapters, Intel's 82574 (QEMU has it), then the reference PC's own port.
- Sharing a phone's connection by USB cable.
- IPv6. Several networks at once, and coming and going.
- A firewall that says no by default to what comes in.
- Wi-Fi, last, with the question below settled first.

## Out of scope

- Mobile modems: `docs/ROADMAP.md`, "Deferred". Being a router or an access point. Bluetooth networks.
- VPN: 61. Reaching this computer with `ssh`: 69. A list of what connected where: 74. Programs' own
  encryption (TLS): programs bring it; what AXIOM's own programs use is in 49.

## Design

**USB adapters first, not the built-in port.** They follow public standards that one driver covers,
they work on every PC, and the same driver shares a phone's connection. The reference PC's I219
comes later: Intel's public chipset manual describes only a few of its registers and none of those
that send and receive, so that driver rests on what it shares with the older, documented
82574. **That is a guess until it has been tried.**

**Wi-Fi has a problem that isn't technical.** The reference PC's card does nothing until it is
given a program made by Intel (firmware), which Intel allows to be passed on but not read. The
owner's rule is that all code except cryptography is AXIOM's own. There is also no public manual
for the card that we found. Copying from Linux's driver is against the rules of this repository. So
stages 1 to 6 don't wait for Wi-Fi, and a phone by cable is the answer until then.

**The firewall is part of the stack, not an extra.** Every packet that comes in without being asked
for passes one function.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/net/` | Spec 06's folder: several cards, IPv6, a table of routes |
| `system/kernel/src/net/usb.rs` | **new**. CDC NCM, CDC ECM and RNDIS |
| `system/kernel/src/net/e1000e.rs` | **new**. 82574, then I219 |
| `system/kernel/src/net/v6.rs` | **new**. IPv6, neighbours, addresses |
| `system/kernel/src/net/wall.rs` | **new**. The firewall |
| `system/kernel/src/sys.rs` | Family 10 and 16 sockets; `0xA01D` `FIREWALL` |
| `system/userland/src/bin/network.rs` | **new**. `/axiom/network`: names of networks, addresses, DHCP, DNS for all cards |
| `tests/packets.rs` | From spec 06: IPv6, USB frames and netlink messages, damaged in every field |

## Contracts

- **USB:** CDC NCM first, then ECM, then RNDIS for older Android phones. A frame longer than the
  adapter announced is dropped. Address from the adapter; if it is all zeros or a group address,
  make one up and keep it.
- **Address used on a network** is made up for each network's name or router, so that people can't
  be followed from place to place. Company networks can ask for the real one (61).
- **IPv6:** neighbour discovery, router announcements, addresses made from a secret and the network
  (RFC 7217) and short-lived ones for going out (RFC 8981), DHCPv6 for DNS only, `Happy Eyeballs`
  in AXIOM's own programs. Headers in a chain: at most 8, else dropped.
- **Two networks at once:** wired before Wi-Fi before phone. Open connections stay where they are.
  A phone's connection is marked "costs money": updates and backups wait.
- **DNS** goes only to the network that gave it. Answers are matched by number, port and question.
- **Family 16 (netlink):** enough for listing addresses, links and routes, and for hearing of
  changes. Brave and Firefox both open such sockets when they start. Changes need `admin`.
- **Firewall.** Comes in without being asked for: no, except answers to ping and what the network
  needs. A program that listens on an outside address: the first time,
  `<name> wants to accept connections from other computers on this network. Allow it?` Buttons
  `Allow on this network`, `Not now`. On a network marked public, no question and no.
- `FIREWALL(op, buf, len)` (`0xA01D`): 0 list the rules, 1 add, 2 remove, 3 the last 200 refusals.
  A rule: `in|out<TAB>program or *<TAB>tcp|udp<TAB>port or *<TAB>network or *<TAB>allow|refuse`. 1
  and 2 need `admin`.
- **A new network:** `Is this a network you trust, such as home or work?` `Yes`,
  `No, it is public`. No answer means public.
- **Login pages:** AXIOM asks one small address after joining, over plain HTTP, on a server the
  owner names. Another answer than expected opens a window with only that page. Until the owner
  names one, this is off. It carries nothing about the person, and a setting turns it off.
- **What AXIOM asks for by itself,** the whole list: this login page; news of updates (53) and the
  list of apps (56), plain files that are the same for everyone; new versions of apps that are
  installed, from their makers (56), who see that someone fetches that app; and the time (14, 55).
  Each can be switched off, and Settings lists them. On a company's computer also the company's
  server (61), on a network with a proxy script that script (76), whether a card (77) or that
  network's own certificate (76) was taken back, and in a room the teacher's computer (81). **A spec
  that needs one more adds it here first.**

## Stages

1. **Several cards, the 82574, IPv4** in QEMU (`e1000e`).
2. **USB adapters** in QEMU (`usb-net`), then a real one on the reference PC.
3. **A phone by cable.** An iPhone needs its own way of being asked; left out until someone tries
   it.
4. **IPv6.**
5. **Firewall, trusted and public networks.**
6. **I219.**
7. **Wi-Fi.** Only after the open question is answered: joining with WPA2 and WPA3, the list of
   networks, remembering them, moving between access points.

## Done when

- The reference PC goes online by a USB adapter and by a phone, and stays so for a day while the
  cable is moved between them.
- From another computer, a scan of all ports finds none open on a fresh AXIOM.
- Brave loads a page that exists only on IPv6.

## Tests

- Spec 06's tests with each QEMU card.
- `the_wall_says_no`: a listener inside; a connection from outside is refused until allowed.
- `tests/packets.rs`: each header field wrong in turn; pieces that overlap; IPv6 chains.
- `attack`: `FIREWALL` and netlink messages with lengths that lie.
- **On the reference PC, by hand. Not run yet.** Two makes of USB adapter, one with a Realtek
  RTL8156; two Android phones; hotel-style login page; sleep and wake on another network; an
  hour-long download with its sum compared.

## Open questions

- **May AXIOM carry Intel's closed Wi-Fi firmware?** It runs on the card, not on the processor, and
  spec 52, stage 5 can keep the card away from memory. Only the owner can decide. Default until
  then: no Wi-Fi, and `docs/STATUS.md` says so. The other way is a USB Wi-Fi stick whose firmware
  is open source, such as those with Atheros AR9271; its firmware is published, but we did not find
  a manual for the chip.
- Which server answers the login-page check? Default: none, off.

## Documents to write from

- USB CDC 1.2 with its NCM 1.0 and ECM 1.2 parts, usb.org; Microsoft's published `[MS-RNDIS]`.
- Intel 82574 Gigabit Ethernet Controller Family Datasheet. **We could not download it on
  2026-12-26; get it before stage 1.** Intel 500 Series Chipset datasheet, volume 2 (631120),
  chapter on the network controller.
- RFC 8200, 4861, 4862, 7217, 8981, 8305, 3549. IEEE 802.11-2020 and the WPA3 specification, for
  stage 7.
