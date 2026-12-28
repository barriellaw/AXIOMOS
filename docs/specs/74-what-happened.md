# 74. What this computer did

**Status:** Not built.
**Needs first:** nothing for stage 1; 44 for names in stage 2; 51 for which app it was, from stage
3; 14, 63 for stage 4; 40, 53, 56 for undoing.
**Needed by:** 78, 79. 69, 72 and 73 put lines in its list.

## Why

Two questions nobody can answer in AXIOM, and hardly anywhere else:

- **"Does it really send nothing?"** Promise 1 in `docs/MAIN_OS.md` is a promise. The Monitor shows
  one number for all bytes in and out (`net::state` in `system/kernel/src/net/mod.rs` has just two
  counters), so neither a doubting techie nor a company can check it. Trust that can be checked is
  worth more.
- **"It worked yesterday. What changed?"** Updates (53), apps (56), settings (14) and permissions
  (51) each keep their own note, or none. Spec 61's record is for administrators: it can't be
  changed, and it isn't written for the person who only wants their printer back.

The Monitor also lacks what everyone opens such a window for: how busy the processor and the disk
are, and with what. It shows a clipped list of programs with their memory.

## In scope

- For each app: bytes, and to where, now and over the last 30 days.
- One list of everything that changed on the computer, with `Undo` where that is possible.
- The Monitor: processor, memory, disk and network for each app, and stopping one.

## Out of scope

- Reading what is inside connections. Pages visited. What a person did, minute by minute.
- A record that proves something to others: 61's `AUDIT`. Crash reports: 62. Refusing connections:
  44, 51.

## Design

**The kernel counts where bytes pass, so no app can leave itself out.** A program that watches from
the side was turned down: whoever wants to hide would start before it.

**This list is itself private.** Where someone's computer connected says much about them. So it is
short-lived, belongs to one person, is never in a report, and **for browsers it holds amounts and
no names,** or it would be a second browsing history that nobody asked for.

**Undo is asked of the part that made the change.** The list holds how to ask. It never copies old
files back by itself; 40, 53, 56 and 14 know how.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/net/flows.rs` | **new**. The counting. No kernel types, so `tests/packets.rs` can include it |
| `system/kernel/src/net/mod.rs`, `system/kernel/src/sock.rs` | Hand each sent and taken byte count over, with the socket's owner |
| `system/kernel/src/task.rs`, `fs.rs`, `blk.rs` | Time on the processor and bytes read and written, for each `Proc` |
| `system/kernel/src/sys.rs` | `0xA022` `FLOWS`; `/proc/N/io` and the time fields of `/proc/N/stat` tell the truth |
| `system/kernel/src/desktop.rs` | `Body::Monitor` |
| `system/userland/src/bin/happened.rs` | **new**. `/axiom/happened`: the page and the command |
| `system/userland/src/changes.rs` | **new**. The list's form; used by everything that adds to it |

## Contracts

### Where an app connected

- One entry for each app, person, day, far address, port and tcp or udp: first time, last time,
  bytes out, bytes in, how many times, whether it was refused. At most 512 for one app and 4096 for
  a person in the kernel. Past 512 an app's further addresses join one entry,
  `and <N> other addresses`, with their bytes. Nothing is dropped, and one app can't push out
  another's. The oldest are handed to `/axiom/happened`, which writes them each minute to
  `~/.local/state/axiom/flows` (mode 600). Kept 30 days, or 0 to 365 as the person sets.
- **Names:** from answers that AXIOM's own name service (44) gave that app in the last hour. An app
  that asks elsewhere, or by an encrypted way, is shown with the address only. **Never guess** a
  name by asking around: that would send the address out.
- **Browsers** (`opens` has `http` in the recipe, 46): one entry for each day,
  `Web pages you opened`, bytes only. In a techie's `More` this can be turned on for oneself, with
  a sentence saying what it then keeps.
- **AXIOM itself** is an app in this list, `AXIOM`, with each thing 44 says it asks for by itself
  on a line of its own. **Anything else in that row is a mistake in AXIOM,** and the page says to
  report it.
- The kernel's own traffic (DHCP, ARP, AXIOM's own name questions) is counted as
  `Keeping the connection`. **An app's name question counts for that app,** with the name server as
  the address: data can be sent out inside names.
- A program outside the store is its own app (51). Before 51 is built: by the file it was started
  from.
- Only the person's own. An administrator sees the computer's sum. **A company can't ask for it**
  (61, "What can't be a rule").

### `FLOWS(op, buf, len)` (`0xA022`)

Numbers are little-endian, times nanoseconds since 1970, IPv4 as `::ffff:a.b.c.d`.

| Op | `buf` | Answers |
|---|---|---|
| 0 entries | in: `{ after u64 }`; out, over it, for each with a higher number: `{ number u64, first u64, last u64, out u64, in u64, app u32, day u32, times u32, port u16, kind u8, flags u8, far[16] }` (72 bytes) | Bytes written; 0 if there is none |
| 1 wait | in: `{ after u64, milliseconds u32 }` | 1 when there is an entry with a higher number, 0 when the time is over |
| 2 forget | nothing | 0; everything of this person's is gone, also from the kernel. Only `/axiom/happened`, for others 1 |
| 3 running programs | out, for each: `{ pid u32, app u32, processor u64, read u64, written u64, sent u64, taken u64 }`, processor time in nanoseconds, the rest in bytes, since its start | Bytes written |
| 4 name of an app | in: `{ app u32 }`; out: the name 51 has for it, before 51 the path it was started from | Its length; 3 if there is none |
| 5 name of an entry with flag 8 | in: `{ number u64 }`; out: the name (76) | Its length; 3 if there is none |
| 6 who wrote | out, for each app and minute of the last hour, programs that have ended too: `{ app u32, minutes ago u32, written u64 }`. Only for the Monitor and `/axiom/care` (78) | Bytes written |

- `day`: days since 1970 in local time. `kind`: 6 tcp, 17 udp. `flags`: 1 refused, 2 stands for
  several addresses (`times` is how many, `far` zeros), 4 `Keeping the connection`, 8 made by 76's
  proxy for this app: `far` is zeros and op 5 has the name.
- A changed entry gets a new number, so op 0 gives it again; a reader replaces the one with the same
  app, day, address, port and kind, and with flag 8 the same name. After a restart numbers go on
  from the highest in the file.
- Every app gets only its own, also one with `assist`; only `/axiom/happened` and the Monitor get
  the person's. `buf` too small for one entry: 22.
- If `/axiom/happened` isn't running, the kernel keeps its 4096, joins the oldest of each app as
  above, and hands them over when it is back.

### What changed

- `/var/log/changes` for the computer, `~/.local/state/axiom/changes` for a person: a line each,
  `time<TAB>who<TAB>kind<TAB>what, in words<TAB>undo`. Kinds: `system`, `app`, `setting`,
  `permission`, `service`, `account`, `device`, `try`, `trouble`. `undo` is empty or a command line
  of one of AXIOM's own programs from a fixed list, as `apps back brave 1.102` (56); anything else
  there is shown as text and never run. Mode 644 and 600; a year is kept. **Both, and `flows`, are
  written only by `/axiom/happened`:** the kernel refuses everyone else, Terminal too (51). AXIOM's
  own programs hand it lines over its socket, and it looks who is asking.
- For a line with `undo`, the page makes the words from that command and not from the line, so that
  they can't differ. Giving a permission back asks 51's question again. `Undo` for an app shows
  only while 56 still has the old version.
- Whoever changes something adds the line **after** it worked. `trouble`: a program that crashed, a
  service or a job given up (63), a printer or disk that failed. The words come from those specs' own
  messages.
- **No contents:** `Changed the wallpaper`, not which picture; never a file's name in the
  computer's list.

### The page, `What happened`

- Three parts: `Now` (the Monitor), `Connections`, `Changes`.
- `Changes` starts with one question: `Is something not working since a certain day?` The person
  picks the day; the list shows what changed in the two days before, the likeliest first: same app
  or device, then `system`, then the rest. Each with `Undo` and what that does:
  `Goes back to Brave 1.102. Your bookmarks stay.`
- Undone things are lines too, and can be undone.
- `happened`, `happened --since monday`, `happened --app brave`, `happened connections` in the
  terminal, with `--plain` for scripts.
- Rows in `Connections` have `Don't let it connect` (51's `network`) for apps where that can be
  refused.
- Nothing here warns by itself. A list that calls attention to itself every day is soon ignored.

### The Monitor

- One row for each app, with its programs under it: processor (share of all, over the last 2
  seconds), memory, disk, network. Sorted by the column that is pressed. The last minute as a line
  at the top, for each of the four.
- `Close it` as the window's cross does, then after 5 seconds `Stop it now`. For parts of AXIOM:
  what would stop working.
- Reading the numbers costs under 1% of one processor while it is open and nothing while it is
  shut: counters are added to where the work is done anyway.

## Stages

1. **Processor time, disk and network for each program,** in `/proc` and the Monitor. Needs no
   other spec.
2. **`flows.rs`,** by the file a program was started from, and `happened connections`.
3. **The page; browsers; AXIOM's own row.**
4. **The list of changes,** first written by 14 and 63, then by each spec that changes something.
5. **`Undo` and the question about the day.**
6. **Someone who doubts** compares the page with what they see on their own router for a week, and
   publishes it.

## Done when

- In stage 6 every connection seen at the router that isn't a browser's is on the page, with the
  right app, or under `Keeping the connection`; for browsers the day's sum agrees.
- A fresh AXIOM left alone for a week has lines only for what 44 names and
  `Keeping the connection`.
- Of five beginners whose printer was broken by a change made for the test, four find it and undo
  it.

## Tests

- `tests/packets.rs`: `flows.rs` with a million random packets; the sums equal those of a plain
  counter; never more than 4096 entries.
- `every_byte_has_an_owner`: programs that send 1 to 100 MB by each kind of socket, one that passes
  its socket to another, one that ends at once; the sums fit within the headers' size, and the
  socket's bytes go to whoever sends them.
- `axiom_is_quiet`: 10 minutes on a network that notes everything; only what 44 names.
- `undo_goes_back`: a setting, an app and a permission changed and undone.
- `attack`: `FLOWS` for another person, with sizes that lie; a line with new lines, tabs and `undo`
  of `rm -rf`; a program that opens 100,000 connections to different addresses: they share one
  entry past 512, its bytes are right, the other apps' entries are all there, memory stays; `FLOWS`
  2 from an app.

## Open questions

- Keep names of far places at all by default? Default: yes, 30 days, because without them the list
  proves nothing; and one press forgets them.
- Should the two lists here and 61's record be one? Default: no. That one must not be changed or
  forgotten, and this one belongs to the person. `/axiom/happened` may read the administrator's
  lines to show them.

## Documents to write from

- `man 5 proc` for `/proc/N/io` and `/proc/N/stat`.
- Specs 40, 51, 53, 56 and 61, for how each undoes its own changes.
