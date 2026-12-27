# 76. Company and school networks

**Status:** Not built.
**Needs first:** 44, 49, 51, 63; 46 for the closed room and 74 for the list, both in stage 2;
52 for stage 3; 61 for stage 5.
**Needed by:** 79, 81.

## Why

In many companies and schools a computer that is plugged in gets nothing until it has proved who it is
(802.1X), and even then can reach the web only through another computer, a **proxy**. No document in
`docs/` mentions either. Yet 53, 56 and 61 fetch updates, apps and rules as if the way were open. **A
company's computer with AXIOM could not join the network it is meant to be managed from.**

## In scope

- One setting for proxies, which AXIOM's own, Linux and Windows programs all follow.
- Proxies that are chosen by a script, and those that want a name and password.
- Signing in to a wired or Wi-Fi network with a certificate or a name.
- Names that exist only inside a company.
- Companies that open encrypted traffic.

## Out of scope

- VPN: 61. Fetching a certificate by itself (SCEP, EST): not yet; one is put in as a file, by hand
  or by a rule. Pages where a guest presses "I agree": 44.
- Being a proxy for other computers. Blocking pages for children: 70 says why not.
- Joining Windows' Active Directory. Signing in to a proxy with Kerberos or NTLM: see open questions.
- Wi-Fi itself: 44, stage 7. Everything here works on a wire first.

## Design

**One small proxy of AXIOM's own on this computer, and every program is told only about that.**
`/axiom/proxy` listens on `127.0.0.1`. It knows the company's proxy, runs its script and holds the
password. Programs differ in what they understand: some take a script, some a name, some neither. Giving
each the real setting was turned down: it fails in a different way for each program, and puts the
company password in every program's reach.

**It runs only when there is something to do.** Without a proxy setting it isn't started, no variable is
set, and nothing stands between a program and the network.

**A proxy script is a program from a stranger.** It is JavaScript, fetched from the network. Security
researchers took over Windows computers through one in 2017. So it runs in a program of its own that can
reach nothing: no files, no network, no names but through one question to its parent.

**AXIOM never looks for a proxy by itself.** Windows can (WPAD): it asks the network where the
script is, and anyone on the same café network can answer. Turned down, also as an option that is
on.

**Opening encrypted traffic is said out loud.** Some companies must by law look into it. A company
can do that on its own computers, because it can put its certificate there (61). Forbidding it would
only mean that AXIOM isn't chosen. Hiding it would break promise 3. So a company may do it only on a
computer it owns; an administrator may by hand on their own; and it is always shown.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/proxy/main.rs` | **new**. `/axiom/proxy`: listens, connects, signs in to the company's proxy |
| `system/userland/src/bin/proxy/script.rs` | **new**. `/axiom/proxy-script`: runs one script in a closed room |
| `system/services/proxy.service` | **new**. As user `proxy`, `on = "no"` until a proxy is set |
| `system/userland/src/bin/network.rs` | From 44. The settings, for each network; 802.1X; names inside; writes `/run/axiom/proxy.env` |
| `system/userland/src/bin/sign-in.rs`, `system/userland/src/bin/services/main.rs` | From 50 and 63. Give the lines of that file to what they start, if it is there |
| `system/kernel/src/task.rs`, `system/kernel/src/desktop.rs` | The menu's programs are started by the kernel, by `spawn` with a fixed list of variables: it adds the lines of that file, at most 4 KB |
| `system/userland/Cargo.toml`, `build.rs` | `proxy/script.rs` as a program of its own (`[[bin]]`), and its place on the disk |
| `system/userland/src/eap/` | **new**. EAP and its kinds. No system calls, so `tests/eap.rs` can include it by `#[path]` |
| `system/kernel/src/net/wire.rs`, `system/kernel/src/net/card.rs`, `system/kernel/src/sock.rs` | Frames of kind `0x888E`: known, let in by the card, and given to the socket below and to nobody else |
| `system/kernel/src/net/mod.rs` | The socket options "who is it" and "on behalf of", below. `arrived`, which drops all that isn't for the card's own address or for everyone, lets `01:80:C2:00:00:03` through |
| `system/userland/src/bin/winrun/net.rs` | `WinHttpGetIEProxyConfigForCurrentUser`, `WinHttpGetProxyForUrl`, `InternetQueryOption` with 38 answer with AXIOM's proxy. `winhttp` and `wininet` as far as these need |
| `system/userland/src/bin/winrun/main.rs` | Both names in `BUILT_IN`; without that nothing in `net.rs` is found |
| `system/crypto/` | From 49. MD4, DES and SHA-1, for stage 4 only, by its table of libraries |
| `tests/eap.rs` | **new**. |
| `tests/company.rs` | **new**. A pretend company on this computer: proxy, script, sign-in, inside names |
| `docs/NETWORKS.md` | **new**. For the people who run such a network |

## Contracts

### The setting

Kept for each network by `/axiom/network`, so that a laptop at home doesn't look for the office's proxy.
In Settings: `Network > <name> > More > Proxy`. In the network's file, `name value` as in 14:

| Line | Values | Default |
|---|---|---|
| `proxy` | `none`, `HOST:PORT`, `https://HOST:PORT` (AXIOM speaks TLS with the proxy itself), `script URL` | `none` |
| `proxy-not` | Names, `*.name`, networks as `10.0.0.0/8`, with commas | `localhost,127.0.0.0/8,::1`, which is always added |
| `proxy-name` | The name for signing in. The password isn't here, see below | none |
| `proxy-hosts` | Which proxies may be given that password, if a script chooses them | none |
| `proxy-plain` | `yes`: give it also over a connection that isn't encrypted | `no` |

- **The password** is one for the computer, not for a person, since updates need it before anyone
  has signed in. It lies in `/var/lib/axiom/proxy/`, mode 600, of the user `proxy`, on the encrypted
  disk (52). 49's keeper can't serve here: it opens at sign-in and shows each program only its own.
  An administrator can read it, and Settings says so. So a company gives the computer a name of its
  own, not a person's.
- `proxy-plain yes` asks first: `Anyone on this network can read this name and password.` Many old
  proxies need it.
- `/run/axiom/proxy.env` is there as soon as any saved network has a proxy, whichever is joined.
- Programs started from then on, AXIOM's own services too, get `http_proxy`, `https_proxy`,
  `all_proxy` and `no_proxy`, in small letters and, but for `http_proxy`, in capitals too.
  `http_proxy` in capitals is left out, because web servers take it for something a visitor sent.
  The value is `http://127.0.0.1:<port>`.
- `no_proxy` is `localhost,127.0.0.1,::1` and no more; `/axiom/proxy` itself applies `proxy-not`.
- The port is 48129. The watcher (63) holds it from the start on, also while `/axiom/proxy` is being
  started again, so that no other program can sit there and collect. Once started, `/axiom/proxy`
  runs until the computer restarts, also when the last proxy is taken out of the settings: programs
  that still have the variables would otherwise wait for ever.
- When a laptop changes networks, `/axiom/proxy` follows and programs needn't be started again: with
  `none` it connects directly. A program that was started before any proxy was set has to be started
  again, and Settings says: `Programs that are open now may need to be closed and opened again.`

### `/axiom/proxy`

- Understands `CONNECT` and plain `http://` requests, HTTP/1.1. A request's head: at most 64 KB, else
  431. At most 1000 connections, else 503. It never opens encrypted traffic itself.
- **Who asks:** `getsockopt(fd, 0xA0, 2)` on an accepted connection from this computer gives `{ app
  u32, person u32, may u32, length u32, name }`; the kernel knows, since it carries both ends.
  `may`: 1 `network`, 2 `local-network`, as 51 has them now for that app, and 4 and 8 for the same
  two if the person would have to be asked. **This only reports and never asks.** When the real
  target is known and needs a permission that isn't decided yet, option 3, `setsockopt(fd, 0xA0, 3,
  { which u32 })` on the same connection, puts 51's question for that app and waits: 0 yes, 13 no.
  So an app that opens a public page is never asked about the local network. The name is the one set
  by "on behalf of" on that connection, or empty. For others than `/axiom/proxy`: 1.
- Only apps that may use the `network` (51) are served; others get 403 with the sentence below.
  Without this a refused app would have a way out. **The proxy is no way round anything else
  either:** this computer itself (`localhost`, 127.0.0.0/8, its own addresses) is refused for all;
  where it connects directly, the kernel applies the asking app's `local-network` and 44's rules, by
  "on behalf of"; an address of the home or company network, sent to the company's proxy, needs
  `local-network`. A name that only the company's proxy can look up can't be judged here.
- `Proxy-Authorization` from a program is dropped, and AXIOM's own is added only on the way to the
  company's proxy, `Basic` only to a proxy
  given as `https://` (or `HTTPS` by a script), or with `proxy-plain yes`; and to a proxy that a script
  chose only if `proxy-hosts` names it. Otherwise whoever can change the script would be sent the
  password.
- **"On behalf of":** `setsockopt(fd, 0xA0, 1, { app u32, person u32, flags u32, length u32, name
  })` before `connect`, the name at most 255 bytes. Flag 1, only for `/axiom/proxy`, else 1: this
  goes to the company's proxy. Then the kernel asks only for that app's `network`, since the proxy
  itself mostly has an address of the company's network; `/axiom/proxy` has looked at
  `local-network` for the real target before. Other flags: 22. The kernel asks that app's
  permissions and counts the connection for it, under that name (74, flag 8). Only for
  `/axiom/proxy`, and for `/axiom/assist` about the assistant it looks after (79); else 1. If the
  proxy passes on such a connection, it keeps the first name. So the list of connections stays true
  with a proxy in the way.
- Its answers are pages a person can read. 502: `The company's proxy, <host>, didn't answer.` 502
  too, never 407, when the company's proxy refuses the password: `<host> didn't accept the name or
  password.` (A 407 makes a browser ask for a password, which would be dropped.) Browsers don't show
  the page of a refused `CONNECT`, so for `https` the first such failure in 10 minutes is also a
  notice, and stands in Settings. 403:
  `<app> isn't allowed to use the network.`

### Scripts

- Fetched over HTTPS, or over HTTP after `Anyone on this network can change this script, and so
  decide where your traffic goes.`; at most 1 MB, again each hour and at each joining. Can't be
  fetched: the last good one for this network, or 502 if there never was one, and after 24 hours
  without one a notice: `The proxy script of <network> can't be reached. Web pages may not open.`
  **Never "connect directly instead" without saying so.**
- `/axiom/proxy-script` gets the text through a pipe, gives up everything by 46's filter except
  reading and writing two pipes, memory of its own, the clock and ending; the time zone comes with
  each question. It has 32 MB and one second for each question. Longer: stopped, and the answer is
  an error, not "direct".
- `FindProxyForURL(url, host)`. Only `https://<host>/` or `http://<host>/` is passed: a script must
  not learn which page is read. **It does learn every host, and can tell it to others** by asking
  for a name such as `<host>.its-maker.example`. That can't be closed while it may look up names;
  `docs/NETWORKS.md` says it.
- Functions: `isPlainHostName`, `dnsDomainIs`, `localHostOrDomainIs`, `isResolvable`, `isInNet`,
  `dnsResolve`, `myIpAddress`, `dnsDomainLevels`, `shExpMatch`, `weekdayRange`, `dateRange`,
  `timeRange`, `alert` (to the log). Names are looked up by the parent: at most 20 for one question.
- Answers: `DIRECT`, `PROXY h:p`, `HTTPS h:p`, `SOCKS5 h:p`, several with `;`, tried in order. One that
  failed is left out for 5 minutes.
- The engine is somebody else's library, in this program only. Decision 1 holds for the kernel, which
  gets none.

### Joining with 802.1X

- **The socket:** `socket(17, 2, 0x888E in network order)`, then `bind` with Linux's `sockaddr_ll`,
  whose card number is 44's. What is read and written is the frame without its 14 bytes of head; the
  address comes with `recvfrom`. Only for `/axiom/network` on the checked system disk; others 1, any
  other kind of frame 93. At most 64 frames wait, and more are dropped.

- Frames to `01:80:C2:00:00:03`, kind `0x888E`. The network asks (`Request/Identity`), AXIOM answers. No
  question within 3 seconds: say `Start` three times, then carry on without; most wires have no 802.1X.
- **Kinds, in this order:** EAP-TLS (13) with a certificate; EAP-TTLS (21) with PAP inside; PEAP
  (25) with MSCHAPv2 inside. TLS by `rustls`, 1.2 and 1.3. For Wi-Fi the keys come from TLS: RFC
  5216 and 5281 with 1.2, RFC 9190 and 9427 with 1.3.
- **The network must prove itself first,** with a certificate from a maker named in the setting
  **and** a server name that is in it. A name alone or a maker alone isn't enough: with a public
  maker anybody can get a certificate (RFC 9190, 2.2 says so too). Nothing is sent inside before
  both hold. **Taken-back certificates:** AXIOM doesn't ask for the answer to be sent along (OCSP
  stapling): RFC 9190, 5.4 only recommends it, but who asks and gets none must break off, and many
  company servers have none. So it does what the same part demands instead: after joining, before
  any other traffic, it asks the certificate's maker over HTTPS, through this network's proxy if it
  has one. Taken back: it leaves the network, says `This network's certificate was taken back.
  Change the password you used for it.` and doesn't join again. No HTTPS address in the certificate,
  or no answer in 10 seconds: it goes on, and the network's page says `AXIOM couldn't check whether
  this network's certificate was taken back.` That is less than the RFC wants, and
  `docs/NETWORKS.md` says so.
- Set by hand, without either: AXIOM shows what the network presents and doesn't go on by itself.
  `This network says it is <name>, confirmed by <maker>. Ask the people who run it whether that is right.`
  `It is right`, `Don't join`. After `It is right`, that name and maker are kept, and another one
  later is refused: `This network isn't the one you joined before. AXIOM didn't send your password.`
- The name sent in the open is `anonymous@<realm>` where the kind allows it.
- **Before anyone has signed in** the computer joins with its own certificate, or with a
  name and password of its own. The certificate's key and the password lie in `/var/lib/axiom/network/`,
  mode 600, of the user `network`, on the encrypted disk (52). A
  network that takes only people's names is joined after sign-in, and 50's sign-in then uses the
  password kept on this computer.
- **Which wire is this?** With 802.1X the server's name tells. Without, the router's address and
  hardware address do, which anyone can imitate: so a wire recognised only like that gets its
  settings, but never `proxy-plain`. Settings says so where it is switched on: `On a wired network
  this only works if the network asks computers to sign in.`
- Refused by the network: `The network didn't let this computer in. It says: <text>.` or, without a
  text, `It didn't say why.` Three times with the same password, then ask again: more would lock the
  account in many companies.

### Names inside

`inside corp.example 10.1.0.53`: this name and all under it are asked only there, and never of anyone
else, also when that server is silent. All other names go where 44 sends them. So neither side learns
the other's names. A reserved public name can't be claimed by a network, only by the person or a rule.

### Opened traffic

- A certificate that can sign for any name is put in only by a rule (61) on a computer the company
  owns, or by an administrator's own hand, with
  `Whoever has this certificate's key can read what you send to any page.`
- While one is in force, the network's button on the taskbar has a mark (where there is no taskbar,
  81, a thin line on top of the screen has the words), and says: `<company> can read your traffic on
  this computer, also on encrypted pages.` No rule removes it; 61's list "What can't be a rule" gets
  this line.
- **AXIOM's updates, list of apps and rules don't rest on it.** They are signed (49), so a proxy that
  opens traffic can see and block them, and can't change them. AXIOM's own programs may use such a
  certificate only to reach through that proxy.
- Private addresses, passkeys (67) and pages of banks aren't special to AXIOM: a company sets
  exceptions in its proxy. The sentence above is therefore about everything.

## Stages

1. **A proxy with an address:** the setting, `/axiom/proxy`, the variables. `wget`, `git` and Brave go
   through it in QEMU.
2. **Names and passwords; scripts.**
3. **Wired 802.1X** with a certificate, then with a name in EAP-TTLS.
4. **PEAP with MSCHAPv2.** Old and weak, and what many companies have. Then Wi-Fi, with 44's stage 7.
5. **Rules:** proxy, networks, inside names and certificates in 61's file; the mark for opened traffic.
6. **A real company or school** joins one computer, with the people who run its network.

## Done when

- On a pretend network where nothing but the proxy can be reached, AXIOM updates itself, installs an
  app, and Brave opens a page, with one setting made once.
- A network that pretends to be the company's gets no password: `tests/company.rs` plays it.
- Stage 6: done once, by people who didn't build it, and written down in `docs/STATUS.md` with what
  their network uses.

## Tests

- `tests/eap.rs`: whole conversations against `hostapd`'s sign-in server on this computer (its
  RADIUS part, with `driver=none`; **not confirmed** that it needs no card), `SKIPPED` if it is
  missing; frames cut at each byte, lengths that lie, pieces out of order, a server that never ends.
- `everything_goes_through_the_proxy`: QEMU's network with only the proxy reachable. The proxy writes
  down who asked; nobody may be missing, nobody may have tried to go round it.
  The proxy has an address of the home network, and an app without `local-network` still gets through
  it. One program from the menu, one from the terminal and one service.
- `a_proxy_script_reaches_nothing`: a script that loops, one that eats memory, one that looks up a
  thousand names, one with 100,000 brackets.
- `a_false_company_gets_nothing`: right name with a wrong maker, right maker with a wrong name, right
  both but out of date.
- `attack`: the socket option from another program, with a length that wraps and with a kernel
  address; a socket for `0x888E` (a packet socket, which only `/axiom/network` gets) from another
  program; an app without `local-network` that asks the proxy for `localhost`, for the router and
  for a name that leads there; a program that takes port 48129 while the proxy is stopped.
- On the reference PC, by hand: a managed switch with 802.1X. Not run yet.

## Open questions

- Which JavaScript engine? Default: `boa_engine`, because it is written in Rust. Its licence and how
  well it follows the standard: **not confirmed**; look before stage 2. If it isn't fit, QuickJS in
  the same closed program.
- Proxies that insist on Kerberos or NTLM? Default: not yet; the message names what the proxy asked for.
  Look again when the first company needs it. NTLM is being given up by Microsoft.
- How does Brave learn of a company's certificate? Default: by its policy file (61). **Not confirmed.**
- Does Brave follow the variables in AXIOM? Default: assume so, as Chromium on Linux does without GNOME
  or KDE. **Not confirmed**; stage 1 finds out, and else its policy file (61) says it.
- Trust the first certificate a network shows? Default: no, ask as above. RFC 9190 allows it and warns
  that it makes interception easier.

## Documents to write from

- IEEE 802.1X-2020. RFC 3748 (EAP), RFC 5216 and RFC 9190 (EAP-TLS; read in part on 2026-12-26), RFC
  5281 (EAP-TTLS), RFC 2759 (MSCHAPv2). PEAP: Microsoft's open specification MS-PEAP.
- RFC 9110, sections on `CONNECT` and proxies. RFC 7617 (Basic).
- MDN, "Proxy Auto-Configuration (PAC) file", for the functions.
- CISA alert TA16-144A on names that leak through WPAD, and Google Project Zero, "aPAColypse now"
  (2017). Neither was read in full: **not confirmed** beyond their summaries.
