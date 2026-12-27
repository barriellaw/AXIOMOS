# 82. AXIOM without its makers

**Status:** Not built.
**Needs first:** nothing for stage 1; 49 for stages 2 and 3; 52 and 53 for stage 4; 62 for stage 5.
**Needed by:** none.

## Why

Whoever makes AXIOM their main system depends on people they don't know. Today that is one owner,
helped by agents. 62 asks "Who is the second person?", answers "nobody yet", and calls it "the
largest risk to a company". 49 says the root key is "kept off any computer on two paper copies or
tokens". **No document says what happens if both are lost, if one is stolen, or if the owner
stops.** Then no computer could be given a fix again, and each would go on showing that all is well
until 53's message after 30 days.

A company asks this before it asks about features. So does a careful techie.

## In scope

- Who may decide, sign and publish, and how others can join them.
- The root key held by several people, and what to do when a part is lost or stolen.
- What computers do and say when updates stop.
- How someone else can carry on.

## Out of scope

- How a release is made and how flaws are handled: 62. How signatures work: 49. Installing updates: 53.
- Founding a company or a foundation, and raising money: the owner's decisions.
- Naming the people. That too is the owner's. The spec works with one person and says what that means.

## Design

**Say how it is now, in public, before making it better.** A page that names one person as the only
one is worth more than none. Hiding it would break promise 3 toward the people who have most to
lose.

**Three keys, two of which must sign, instead of one key in pieces.** Splitting one key so that two
of three people can sign with it exists (FROST, RFC 9591), and gives a single signature. Turned down
for now: it is young, its best-known library was checked by outsiders only in part, and at the
signing all must talk to each other. Three ordinary keys need a longer file and nothing new. The
Update Framework, which many projects use for updates, does the same. A single key put back together
from pieces was turned down as well: at that moment it is whole on one computer.

**The list of keys is itself signed, by the old holders and the new.** So a holder can be replaced
without touching the computers that are out there, and a thief with one **root** key can do nothing
alone. A working key is another matter: with `need-work 1`, whoever has it can put out a version
alone until its date or until it is `gone`. That is so today, and `docs/GOVERNANCE.md` says it. With
three holders `need-work` is 2.

**If everything fails, the person at the computer decides, not a back door.** There is no secret way
for the makers to put in a new root key. An administrator can, by hand, with a warning. This also is
what lets somebody else carry on.

**Nothing on a computer needs the makers to go on working.** No licence to renew, no server to ask.
It gets older, and says so.

## Where it goes

| File | Change |
|---|---|
| `docs/GOVERNANCE.md` | **new**. Who decides what, today and with more people |
| `CONTRIBUTING.md` | **new**. How to join in, for people and for agents. Points at `AGENTS.md` and `docs/specs/README.md`, repeats nothing |
| `docs/KEYS.md` | **new**. The steps for making, using, replacing, losing. Written to be followed by someone who is nervous |
| `docs/CARRYING_ON.md` | **new**. For whoever takes over, or makes their own |
| `docs/SUPPORT.md` | From 62. How many holders there are, and since when |
| `README.md` | Links to the first two |
| `system/crypto/` | From 49. Reading the list of keys; two of three |
| `system/userland/src/bin/axkeys.rs` | **new**. `axkeys`: make, sign, replace, practise. A static Linux program, so the same file runs on an AXIOM stick without a network and on Linux |
| `system/loader/src/main.rs` | From 52 and 53. Keeps the list put in by hand; asks before the first start with it |
| `system/userland/src/bin/update.rs` | From 53. A new list of keys; the messages below; `update keys` |
| `system/keys/root.axkeys` | **new**. The list AXIOM carries. Public halves only |
| `tests/keys.rs` | **new**. |

## Contracts

### `docs/GOVERNANCE.md`

- **Who can do what:** a table with the rows push to `dev`, to `testing`, to `main`; make a build;
  sign a release; answer a report of a flaw; spend money; change this page. Its columns: who today,
  what happens if they can't for a month.
- **It is true or it is changed.** Each release checks it (62's list of steps gets the line). At
  first the first column says "the owner" in every row, and the second says "nothing happens",
  because that is so.
- **How decisions are made:** `docs/ROADMAP.md`, "Decisions that shape several specs", is the
  record. A decision changes there, in a commit that says why. Who may: the owner; with three or
  more people who have each done stages for six months, two of three.
- **How someone becomes one of them:** ten stages or fixes taken in, over at least three months;
  asked by one, agreed by all. Leaving is a line, not a drama. After six months of silence a
  person's rights end, and come back when they ask.
- **Agents** write code and papers. They hold no key, can't be a holder, and don't count as a second
  reader **of a release**. A person stands behind each. For an app's recipe 56's rule holds until
  there is a second person: the owner, and a checking run by an agent.
- **Promises that no majority can change** without a new name for the system: the six in
  `docs/MAIN_OS.md`, and that a computer never needs our permission to go on.

### `CONTRIBUTING.md`

One page: what to begin with (`docs/ROADMAP.md`, "What can be started now"); how to say that you
have begun; what must pass; that contributions are under Apache-2.0, as `LICENSE` says, and each
commit says `Signed-off-by` (the Developer Certificate of Origin 1.1); how long an answer takes,
with a true number; where to ask; how to report a flaw (`SECURITY.md`, 62). No contract to sign that
hands rights to the owner: it would let one person close what all have written.

### The list of keys

A text file, so that a person can read what they are trusting. In `name value` lines, sorted:

```
AXKEYS1
number 3
made 2027-05-01
need 2
need-work 2
from https://example.org/axiom/
root 4f1c... first holder, since 2027-02-01
root 90ab... second holder, since 2027-02-01
root c77e... third holder, since 2027-05-01
work 1 11d0... until 2028-05-01
work 1 58e2... until 2028-05-01
work 2 a90c... until 2028-05-01
work 2 3b7f... until 2028-05-01
gone 73aa... 2027-04-20 lost
```

- Signatures in `<file>.axsig`: 49's record repeated, each with purpose 6, "list of keys", which
  this spec adds to 49's list. At most 9 roots; `need` is at least 2 as soon as there are 3 roots.
  With one holder: `need 1`, and `docs/SUPPORT.md` says so.
- **A new list is taken** only if its number is exactly one higher, it is signed by `need` different
  roots of the **old** list, and by `need` different roots of the new one. Two signatures by one key
  count once. A computer that missed some takes them one after the other; the website keeps all of
  them for ever.
- `from`: where `latest` is (53). `boot`: the public half of the key that the PC's firmware must
  know (52), if it isn't the one before. A key's number is the first 8 bytes of its public half's
  SHA-256.
- `work`: the purpose (49), the key, its last day. `need-work`: how many different working keys must
  sign `latest` and an image. At least 2 as soon as there are 3 roots.
- A working key signs for its purpose until its date. **A signature holds no date that could be
  believed:** whoever has an old key can write any. So over the network only keys whose date hasn't
  passed count. From a stick in the person's hand an older one is taken after `This was signed with
  a key that is no longer in use.`
- `gone` counts at once for everything that is fetched or put in, **not for a system copy that is on
  the disk already:** otherwise a stolen key would stop every computer. So the loader checks the
  signature and leaves `gone` to `/axiom/update`, which won't write such a copy. If the running one
  was signed only by keys that are gone, Settings and one notice say `Update soon: the key this
  version was signed with is no longer trusted.`
- What was signed by a stolen key before the theft and after can't be told apart, so **all releases
  that count are signed anew.** The page has that as a step.
- **`latest` names the number of the newest list.** A higher one than the computer has: fetch the
  list first. The holders make a list at least every 12 months, changed or not.
- **"Oldest allowed" (53) can be poisoned** by a stolen key: a number so high that nothing true may
  start. So it is taken over only from a `latest` whose image has been installed and found good, is
  never higher than that image's own version, and is forgotten when a new list marks the key that
  signed it as `gone`.
- **What stays open, and `docs/KEYS.md` says it:** whoever has a stolen working key *and* controls a
  computer's network can keep the new list from it, for 13 months at most; then it says `AXIOM's
  list of keys is old.` And former holders, `need` of them together, can make a different next list
  for computers that haven't seen the true one yet.
- Names of holders are what they choose to be called. Where a key is kept is never written down in the
  repository.

### `docs/KEYS.md`

Each part is numbered steps with what one sees after each, and a time.

| Part | In short |
|---|---|
| Making | Each holder alone, on a computer that is never online, started from a checked AXIOM stick. `axkeys make` shows the secret half as 24 words, to be written on two sheets; signing asks for them, and nothing is kept on the disk. Hardware tokens: later, when one has been tried; the public half and a signature over a given sentence go to the others, who compare it by voice |
| Signing once a year | Two holders, each at home. The file goes there and back; the keys don't travel |
| **The only one is lost** (today's case, `need 1`) | The working key goes on until its date. Within that time a new list, put in by hand on each computer, below. No list that they take by themselves is possible |
| **The only one is stolen** (today's case) | The thief can do all that the owner can. As "two are stolen" |
| One is lost | The two others sign a list without it and with a new one. Within 30 days. No hurry: nobody has it |
| One is stolen | The same, today. Then sign releases anew if a working key was with it. Tell people: `SECURITY.md` has the address, 62 the times |
| Two are stolen | Whoever has them can send anything. Say it everywhere at once: website, notices of others, press. `latest` can't be trusted. People put in the new list by hand, below |
| Two are lost | Nobody can change the list. The working keys go on until their date; within that time: a new list by hand, below |
| The owner has died or can't be reached | A sealed letter with a person the owner names holds: where paper copies are, the accounts for GitHub, the website and its name, and the bills. **The letter is never in the repository**; the page says only that there is one, and the date it was last looked at |
| Practice | All of the above with keys made for practice, once a year. The date is on the page |

- **No secret half is ever in this repository, in GitHub's settings, in a test, or shown to an agent.**
  `axkeys practise` makes its own and marks them, and AXIOM never takes a list made with
  marked ones, except with the flag of the tests.

### On a computer

| Since the last good news | It says |
|---|---|
| 30 days | 53's sentence |
| 90 days | `AXIOM hasn't been able to get fixes since <date>. If your network is all right, AXIOM's makers may have stopped.` Once a week. `What can I do?` |
| 365 days | `This version of AXIOM is over a year old and gets no fixes. Everything goes on working, but be careful online.` Once a week |

- **It never stops working, locks or nags more than that,** and never sends anyone to another product.
- `What can I do?` opens a help page (57) that is on the disk already: keep using it; how to take
  all files elsewhere (55, "Leaving again"); how to follow someone who carries on.
- **Putting in a list by hand:** `update keys FILE`, or Settings, `Updates > More > Who makes
  AXIOM`. Needs the administrator's password. Shows for each root its name and six words to compare
  (as 61 does at joining), then: `From now on these people decide what runs on this computer.
  Compare the words with them in another way than the one this file came by.` `Trust them`, `Don't`,
  half a minute before the first one can be pressed. **Then once more before AXIOM starts:** the
  loader shows the same words and waits for a key. No program runs then, so none can press it.
- **Where it is kept:** the list by hand and those that follow it lie on the start partition, twice,
  as 53's record does. That can be written from outside, so the loader keeps the list's SHA-256 in a
  firmware variable that can only be reached before the system starts (without the attribute
  `RUNTIME_ACCESS`), and takes no other list by hand. Lists that follow from the built-in one need
  no such thing: the loader checks the chain of signatures.
- **The firmware's key:** if the list has another `boot` key, and Secure Boot is on, the new key
  must be put into the PC as at set-up (52), before the new system is started. `docs/CARRYING_ON.md`
  leads through it; the old key stays until a start with the new one was good.
- `update keys back` returns to the list before, in the same way, with the same password and the
  same key press.
- On a company's computer a rule (61) may forbid this. It can't do it: that is always someone at the
  computer.
- After that, Settings and the start screen (52) name who stands behind the system. It isn't called
  AXIOM's if it isn't.

### `docs/CARRYING_ON.md`

- What is needed: this repository, one Linux computer, a place for files (53's folder is plain
  files), three people with keys. What it costs each month, with true numbers from the owner.
- The steps, each tried: build and compare with the last release (62); make a list of keys, with
  their own `from` and `boot`; sign; put up `latest`; tell people the six words.
- What can't be taken over: the name and the website, unless the owner hands them on. So a page on
  what to rename, and the one place in the source where the name is kept.
- Which parts are other people's, and where each comes from (`parts.json`, 62).
- What a person who opens this for the first time should read, in which order, and how long it takes.

## Stages

1. **Papers for today:** `docs/GOVERNANCE.md`, `CONTRIBUTING.md`, and links to them. One person,
   said plainly. No code. `docs/SUPPORT.md` is 62's; until it exists, the sentence stands in
   `docs/GOVERNANCE.md`.
2. **The list of keys,** `axkeys`, two of three, in `tests/keys.rs` with practice keys.
3. **`docs/KEYS.md`,** and the first practice, with three people or one playing three, and saying which.
4. **On the computer:** new lists, the messages, `update keys`, the loader's question. With 52's
   Secure Boot in QEMU, whose firmware takes keys too.
5. **`docs/CARRYING_ON.md`,** then someone who never worked on AXIOM follows it on their own
   computer and puts out a version of their own.
6. **Real holders,** when the owner has found them. Until then `need 1`.

## Done when

- A stranger has made and signed a version from the published source alone, and a computer took it after
  `update keys`, with nothing asked of the owner.
- A practice in which one key is "lost" and one in which one is "stolen" have been done by the page, and
  the page was changed where someone hesitated.
- With the update server gone, an AXIOM whose clock is moved on by two years still starts, opens
  files, and has said the three things above.

## Tests

- `tests/keys.rs`: a list with a number too high, too low, the same; signed by one root twice; by
  old ones only; by new ones only; by a `gone` one; `need 0`; a hundred roots; a wrong purpose; cut
  at each byte; marked practice keys. Three lists in a row, the middle one missing.
- `updates_have_stopped`: the clock at 31, 91 and 366 days; what is said, how often, and that all
  else works.
- `someone_else_carries_on`: a second set of keys, put in by hand; then `latest` by the old holders is
  refused, and after `update keys back` it isn't.
- `a_stolen_key_ends`: signed with a key that is `gone`, or past its date, over the network and from
  a stick; an "oldest allowed" of 9999; the running copy signed by a key that is gone still starts.
- `attack`: `update keys` without 50's window; a program that presses `Trust them`; writing the list
  on the start partition directly (the loader's sum notices); writing the firmware variable from the
  running system.

## Open questions

- Who are the holders? Default: nobody but the owner yet, and `docs/GOVERNANCE.md` and
  `docs/SUPPORT.md` say so. **Only the owner can decide this.** Good holders live in different
  places, and one isn't a friend of the other two.
- Who gets the letter? Default: the page says "none yet" until the owner has given one to someone.
- Is `AXIOM` a name that is protected? Default: no, as nothing in the repository says so. **Not
  confirmed**; ask the lawyer of 62 with the rest, since the name is also used by others.
- Two holders only? Default: `need 2`. One lost is then as bad as two lost of three, so look for the
  third at once.
- FROST later? Default: look again when its library has been checked whole by outsiders and AXIOM
  has had three holders for a year.

## Documents to write from

- The Update Framework specification, 5.3 ("Update the root role"), and 6.1 on replacing keys. Read
  in part on 2026-12-26: a new root file must be signed by enough of the old **and** of the new
  keys, and be exactly one number higher.
- RFC 9591 (FROST), for the way turned down.
- developercertificate.org, version 1.1. Apache License 2.0, section 6, on names.
- Debian's constitution and Alpine's, as examples of how others wrote it down.
