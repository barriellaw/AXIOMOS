# 70. Families

**Status:** Not built.
**Needs first:** 50, 51, 52, 56, 57; 43 for `Sleep` on the pause screen.
**Needed by:** none.

## Why

Spec 50 knows a person, an administrator and a guest. A home has children. A parent who sets up a
computer today asks two things: how long, and what can they open. Without an answer they use
another system, or give a child an ordinary account and hope. The usual answers, programs that
report what a child reads and types, break promise 1 in `docs/MAIN_OS.md`, which has no "except for
children".

## In scope

- An account kind `child`, looked after by one or more grown-ups on the same computer.
- Time, bedtime, which apps, and asking for more.
- Rules the child can read in full.

## Out of scope

- Reading a child's messages, pages, files or screen, alerts about words, places. **Not later
  either.**
- Judging pages. AXIOM has no list of good and bad ones, and Brave's encrypted traffic can't be
  seen from outside it.
- Looking after a computer from another house. A company's computers: 61. Schools: 61, with the
  school as the company.

## Design

**Like a kitchen rule, not a camera.** Rules are open, the same for both to read, and the grown-up
learns only how much time was used. A child who knows what is counted has nothing to find out and
less reason to get round it.

**Asking is the main path.** Most of what goes wrong is a wish at the wrong time. `Ask` is on every
refusal, and the answer takes one press.

**The kernel counts.** `allow.rs` (51) knows which app is in front. A program that watches from the
child's own account was turned down: it can be stopped by the child.

**We say what this can't do.** A child with a screwdriver, a second system on a stick or a phone
isn't held by it. 52's start check helps with the stick.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/allow.rs` | From 51. Counts seconds for each app of a child; refuses to start when the time is over |
| `system/kernel/src/desktop.rs` | The clock's side of the bar shows what is left; the pause screen |
| `system/userland/src/bin/sign-in.rs` | From 50. Kind `child`, and `cared-for-by` |
| `system/userland/src/bin/family.rs` | **new**. `/axiom/family`: the page, the questions, the answers |
| `system/userland/src/family.rs` | **new**. The rules file and the sums of time; no system calls |
| `apps/*/recipe.toml` | A line `for-ages`, taken from the maker's own rating, with where it came from |
| `tests/family.rs` | **new** |

## Contracts

- A grown-up can turn off unlocking with a finger (77) for a child: `finger = no` in the rules.
- **Accounts:** in `/etc/accounts` the kind `child`, then the numbers of the grown-ups. A child is
  never an administrator. At least one grown-up who is; the last one can't be removed while a child
  is there. No birth date is asked for or kept.
- **The rules,** `/etc/axiom/family/<number>`, readable by the child and the grown-ups, written
  only by `/axiom/family`:

  ```
  time = "2h"
  time-weekend = "3h"
  bed = "20:30-07:00"
  apps = "ask"
  always = ["libreoffice", "help"]
  brave-policy = "youth"
  ```

  `apps`: `ask` (each new one asks), `list` (only those listed), `any`. `always`: open even when
  the time is over, except at bedtime. Nothing set means no limit.
- **What counts:** seconds with a window of that app in front, the screen on and not locked, by the
  kernel's own clock that never goes back. Changing the date changes nothing: it needs the
  administrator (50), and the count isn't kept by date but by "since the last 04:00 that was
  passed".
- **Where it is kept:** `/var/lib/axiom/family/<number of the child>`, one line for each day and
  app, 8 days long. The kernel counts and writes it every minute and when the child signs out; the
  child and the grown-ups can read it, nobody else can write it. If `/axiom/family` ends, counting
  and the pause screen go on, because both are the kernel's; only asking waits until 63 has started
  it again.
- **When it ends:** at 10 minutes and at 1 minute a notice. Then the pause screen:
  `Your time for today is used up. What you have open stays open while the computer is on or asleep.`
  **AXIOM closes nothing,** and the programs go on in memory. `Ask for more time`,
  `Switch to someone else`, `Sleep`. Turning off from here first says
  `Programs will close, and what isn't saved is lost.` and gives a minute to save.
- **Asking:** `Ask <Mum> for 30 minutes`, with a line of their own if they like. If a grown-up is
  signed in too, a notice there with `Yes`, `Not today`, `Yes, and an hour`; else the grown-up
  types their password at the child's screen, in a window like 50's. Three times a day for one
  thing, then `You asked for this three times today.`
- **Installing:** from the store, with `apps = "ask"`: the page has `Ask <Mum>`. The grown-up sees
  name, maker, what it asks for, its rating and whether it sells things. **Programs from
  elsewhere** never start in a child's account without the grown-up's password.
- **Permissions:** for a child `camera`, `microphone`, `screen`, `location` and `input` go to the
  grown-up, not to the child.
- **The web:** Brave reads the rules that Chromium browsers take from files in
  `/etc/brave/policies/managed`. That folder is one for the whole computer, so AXIOM shows each
  account its own contents there (an arm in `fs.rs`); otherwise the parents would get the child's
  rules. `youth` turns on the search engines' own strict search and switches off private windows
  and extensions. Which settings Brave honours is **not confirmed**; find out in stage 4 and list
  them on the page. The page says:
  `This helps. It doesn't stop everything. Talking about it works better.`
- **What a grown-up sees:** minutes for each day of the last 7, and for each app the total of the
  week. The same page the child sees, word for word, with `Your child sees this page too.` Not:
  times of day, pages, names of files, what was typed.
- **A child's files** aren't open to the grown-up. Resetting a child's password needs the recovery
  key (52), and whoever has that can open every file on the computer, the child's too. The page
  says so. The child is told at the next sign-in: `<Mum> changed your password on Tuesday.`
- **Growing up:** `Make this an ordinary account` keeps everything and deletes the rules and the
  counts.
- **Not by a child's own account:** changing the rules, the zone, services of AXIOM, starting from
  a stick (52, where a password on the firmware is suggested, once).

### Laws about age

California's Digital Age Assurance Act (AB 1043) has asked "operating system providers" since 1
January 2027 to take a person's age at set-up and to tell apps an age range (under 13, 13 to 15, 16
to 17, 18 and over). A change, AB 1856, is reported to leave out systems whose licence lets anyone
copy, pass on and change them. **Not confirmed on 2026-12-26:** sources disagree on whether it was
signed and with what text, and the legislature's own site couldn't be read by us. Nothing here
builds an age signal: it would break promise 1. **Before AXIOM is offered to people in California,
a lawyer has to say whether it applies to the owner.** Spec 62 has the same line in its table.

## Stages

1. **`family.rs` and the sums of time,** on the host.
2. **The account, counting, the pause screen.**
3. **Asking and answering;** the store.
4. **Brave's rules,** tried one by one.
5. **Three families for four weeks.** Children and grown-ups are asked separately what was unfair,
   and the page is changed.

## Done when

- A parent who isn't a techie sets up an account with a bedtime in under 5 minutes.
- A child of ten can say, from the page, what the rules are and what their parent sees.
- A thirteen-year-old who likes computers has had a week to get round it, and what they found is
  closed or written on the page.

## Tests

- `tests/family.rs`: days with clock changes; bedtime over midnight; a computer that slept for
  three days; rules with mistakes in them.
- `time_is_up`: a script uses a minute's time; the notice; the pause; the program is still there
  after the answer.
- `attack`, as the child: write the rules, the counts and `/etc/accounts`; stop `/axiom/family`;
  start a program by another name, through `/linux` (47), `winrun`, a link, a shell; set the clock;
  10,000 questions.
- A search of everything `/axiom/family` writes for the name of a page and of a file opened in the
  test: neither is there.

## Open questions

- One time for several computers? Default: no; it would need a computer that both ask. Look again
  with 71.
- Block pages by name through DNS? Default: no list from us; a grown-up may set a DNS server they
  trust for the child's account (44), and Brave may go round it.

## Documents to write from

- UNICEF and the UN's General comment No. 25 (2021) on children's rights in the digital world, on
  privacy.
- Chromium's list of enterprise policies, and Brave's page on which it supports.
- California Civil Code from section 1798.500, read by a lawyer.
