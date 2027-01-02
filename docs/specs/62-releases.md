# 62. Releases a company can rely on

**Status:** Not built.
**Needs first:** nothing for stages 1 and 3; 115 for stage 2; 53, 56 for stage 4 and later; 20, 64 for stage 6.
**Needed by:** 80, 82.

## Why

Before a company, or a careful person, depends on an operating system, they ask: how long do you
look after it? Whom do I tell about a hole, and what happens then? What is in it? Who has checked?
AXIOM has saved builds (`builds/`), and no answer to any of these.

This spec is mostly promises and paper. That makes it easy to write and hard to keep: **nothing
here is published before someone is able to keep it.**

## In scope

- Kinds of release, how long each is supported.
- Taking in, fixing and publishing security flaws.
- Releases that others can build to the same bytes, with a list of parts.
- An outside security review. Crash reports, only by consent.
- What laws ask of whoever offers AXIOM.
- A promise that programs which work go on working.

## Out of scope

- Selling support. Legal advice: a lawyer has to say what applies to the owner.
- How updates reach a computer: 53.

## Design

**Few versions, looked after well.** Every supported version is work each week for years. Two at a
time at most.

**Proof instead of assurance.** Same source, same bytes, built by two parties who don't share a
computer. Then a signature means more than "the owner's laptop made this".

## Where it goes

| File | Change |
|---|---|
| `SECURITY.md` | **new**. Whom to tell, what happens, by when |
| `docs/SUPPORT.md` | **new**. Versions, dates, what "supported" means |
| `docs/RELEASES.md` | From 53: steps, who signs, how keys are kept |
| `docs/THREATS.md` | **new**. What AXIOM protects from, what not; made from 20, 50, 51, 52 |
| `src/release.rs` | From 53: list of parts, sums, compare two builds |
| `build.rs`, `src/image.rs`, `src/iso.rs` | Nothing that differs from one computer to another: paths, times, order |
| `.github/workflows/release.yml` | **new**. The second builder |
| `system/userland/src/bin/report.rs` | **new**. Shows a crash report and sends it if asked to |

## Contracts

### Versions

| Kind | How often | Looked after |
|---|---|---|
| Regular | Every 3 months | Until one month after the next |
| Long | Every 2 years | 5 years: security and lost files; nothing new |

Numbers: year and month, `27.03`; fixes `27.03.2`. A fix version holds fixes only. The end of
support is said on the computer 6 months, 1 month and 1 week before. The first Long version comes
only after gate 2 has passed and at least two people can make a release.

### Flaws

- `SECURITY.md`: an address, a key, and a promise that nobody who looks in good faith is pursued.
- Answered in 3 days; a first judgement in 10; fixed within 7 days if it is being used by
  attackers, 30 if serious, 90 for the rest; published with the fix, with a CVE number and thanks.
  If a date is missed, that is published too.
- Every fix brings a test, in `attack` where it fits.
- Flaws in parts by others (Brave, LibreOffice, the crates of 49): watched daily through RustSec
  and OSV; the same times, counted from the maker's fix.
- **When a flaw in AXIOM is being used against people,** the EU's Cyber Resilience Act asks makers
  for a first warning within 24 hours and more within 72, since 11 September 2026. Whether that
  binds the owner depends on how AXIOM is offered. **Ask a lawyer before offering it
  commercially.**

### What is in a release

- The image, its signature, sums, words for people, words for techies.
- `measures.json`: the sums the security chip will have after starting this release (52, 61).
- `parts.json` in the CycloneDX form: each crate, each app, each font and list of certificates:
  name, version, licence, sum, where from.
- `cargo run -- --release-check FOLDER` builds the same commit and compares each file. Differences
  are named down to the byte.
- Source for whatever asks for it: Brave (MPL-2.0) and `espeak-ng` (GPL-3.0) with the exact source
  and recipe, kept as long as the release is.

### What worked goes on working

A company buys programs for ten years, and a person learns theirs once.

- **A program that ran in one version runs in the next.** If it doesn't, that is a flaw of AXIOM's,
  of the same rank as a lost file, even when the program did something it shouldn't.
- AXIOM's own calls: a number never gets another meaning and is never given out again. A call can
  grow only by new operations. One that must go answers as before for two Long versions, and the log
  names the programs that still use it.
- Its own forms (`/etc/axiom/settings`, recipes, services, rules, backups, save disks, set-up files):
  a new version reads everything older. An older one refuses a newer form by name and changes
  nothing.
- Words in the terminal's output may change; what `--plain` prints doesn't.
- **The exception** is a hole that can't be closed otherwise. Then the notes of the version say which
  programs, why, and what to do.
- Kept honest by `tests/kept/`: at each Regular version, AXIOM's own small samples as built then,
  with what they printed. Each later version runs all of them. Other people's programs can't be
  committed (decision 7), so `docs/SUPPORT.md` names those that are tried by hand for each version.

### The outside review

- By people who do this for a living and don't work on AXIOM. First part: the kernel's calls, 49
  and 52; then 51 and 53; then updates and store from the network's side. Each at least 20 working
  days.
- The report is published whole, 90 days after at the latest, with what was done about each
  finding. **Until then no page, message or description says "audited".** After it, say which
  version and which parts.

### Crash reports

`AXIOM ran into a problem and restarted. Would you like to send a report? It helps to fix it.`
`Look at it first`, `Send`, `Don't send`. What is in it: version, model, the kernel's message and
the names of its functions. What never is: memory, file names, typed text, the computer's or
person's name. No is remembered for that problem. There is no "always" at first.

### Laws and standards worth knowing

| Name | Says, in short | State on 2026-12-26 |
|---|---|---|
| EU Cyber Resilience Act (2024/2847) | Support time, updates, parts list, reporting. Names operating systems among important products | Reporting applies; the rest from 11 December 2027 |
| EU Accessibility Act (2019/882) | Computers for consumers and their systems must be usable by disabled people | Applies since 28 June 2025 |
| EN 301 549 | How accessibility is checked | V3.2.1 is the recognised one; V4.1.1 came out in September 2026 |
| California, Digital Age Assurance Act (AB 1043) | Makers of operating systems ask for a person's age at set-up and tell apps an age range | From 1 January 2027. Whether a later change (AB 1856) leaves out open-source systems: **not confirmed**. Spec 70. Ask a lawyer |
| Common Criteria, FIPS 140-3 | Asked for by some governments | Costly. Not before a customer needs it |

Support for at least 5 years matches the first of these. That isn't the same as meeting it.

## Stages

1. **`docs/THREATS.md` and `SECURITY.md`,** for today's AXIOM: young, for trusted programs only,
   reports welcome.
2. **Same bytes** from two folders on one computer, then two computers, then GitHub. The Linux libraries on a disc are the
   same by then (115); this stage is about AXIOM's own programs, times and order.
3. **`parts.json`,** and the daily look at known flaws.
4. **Regular versions** for a year, with every promise above measured.
5. **A practice flaw,** planted by someone and reported by someone else.
6. **The outside review.** Costs money; the owner decides when.
7. **The first Long version.**

## Done when

- Gate 3's checks: same bytes from two people; the practice flaw through in time; the review
  published with every serious finding fixed.
- An independent person can answer, from the published pages alone, each question in "Why".

## Tests

- `the_same_twice`: build in two folders with different names, times and users; compare. In the
  nightly run.
- `old_programs_still_run`: everything in `tests/kept/`, compared with what it printed then.
- `parts_are_complete`: every file on the disk belongs to a part in the list.
- A crash report made from a crash with known words in memory: none of them is in it.

## Open questions

- Who is the second person? Default: nobody yet; then no Long version. This is the largest risk to
  a company, and `docs/SUPPORT.md` says so. 82 has how others join, who holds the keys, and what happens if
  nobody is left.
- Is AXIOM offered by a person or a company? Default: leave as it is until someone wants to pay;
  then ask a lawyer first.
- `builds/` or releases? Default: `builds/` stays for small saved builds as `AGENTS.md` says;
  releases go beside the repository, not in it.

## Documents to write from

- Regulation (EU) 2024/2847, articles 13 and 14, annexes I and III. Directive (EU) 2019/882.
- ISO/IEC 29147 and 30111 (handling flaws). RFC 9116 (`security.txt`).
- reproducible-builds.org. The CycloneDX specification 1.6. SLSA 1.0.
