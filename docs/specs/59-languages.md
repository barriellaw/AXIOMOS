# 59. Languages

**Status:** Not built.
**Needs first:** 14, 30, 35.
**Needed by:** 81, for the welcome picture.

## Why

Every word in AXIOM is English and sits in the code. Spec 30 draws more letters but leaves out
writing that runs from right to left or joins its letters, and there is no way to type Chinese,
Japanese or Korean. Most people in the world read something else first.

## In scope

- AXIOM's own text in other languages, and a way for people to translate it.
- Dates, numbers, sorting, first day of the week.
- Right-to-left and joined writing; lines broken in the right place.
- Typing with accents, and with input methods.

## Out of scope

- Translating apps, translating for the person. Handwriting. Upright lines.
- Help pages in every language from the start: 57's pages come after the messages.
- Checking spelling. Apps bring their own (LibreOffice and Brave do). AXIOM gives the dictionaries one place,
  `/usr/share/hunspell`, filled with the store's packs for the languages a person has chosen, so that each
  app needn't fetch its own.

## Design

**The English sentence is the key.** `say!("The disk is full.")` looks up the sentence. Numbers
for sentences were turned down: code becomes unreadable, and tests check many messages word for
word today. A changed sentence shows as untranslated instead of wrong.

**Shape text in one place.** Font files hold rules for joining letters (OpenType `GSUB` and
`GPOS`). One library-free shaper in the kit and the same source in the kernel, by `#[path]`. The kernel gives it only rules that come with AXIOM: spec 30 lets no font file of a stranger into the kernel. If it
proves too much, the way out is an existing one in programs only; the kernel's own windows then
stay with simple scripts until they move to the kit.

**Input methods are programs.** They see keys before the window in front does, which is the most
trusted place there is (51), so only those that come with AXIOM or that a person allows.

## Where it goes

| File | Change |
|---|---|
| `system/words/` | **new**. `en.txt` made by a tool, and one file for each language. `put` lines in `build.rs` |
| `system/say.rs` | **new**. The macro and the lookup, shared by kernel and userland |
| `src/words.rs` | **new**. `cargo run -- --words`: collects sentences, says what is missing |
| `system/shape/` | **new**. Direction, joining, line breaks, sorting |
| `system/kernel/src/gfx.rs`, `system/userland/src/kit/canvas.rs` | Draw shaped text |
| `system/userland/src/bin/compose/` | **new**. Input methods |
| `system/kernel/src/sys.rs` | `0xA01A` `COMPOSE`; event kind 11 |
| `docs/TRANSLATING.md` | **new** |

## Contracts

- **A file of words:** `English<TAB>translation`, one a line, UTF-8, sorted. Places in a sentence
  have names: `{name} was closed.` They may move, never go missing. Numbers: `{n files}` picks
  from the forms the language has (CLDR's list: one, two, few, many, other).
- **Missing:** English is shown. `--words` prints how much is done; a language is offered at
  set-up from 95%, and before that under `More languages`, with the percentage.
- **Commands, file names, log lines and what programs print to other programs stay English.**
  Messages in the terminal follow `LANG`.
- **Formats** follow the region, chosen apart from the language: English words with German dates
  is common.
- **Direction:** windows mirror for right-to-left languages: menu, buttons, lists, arrows. Not:
  clock faces, play buttons, code, phone numbers. Mixed lines by the Unicode rules (UAX 9). The
  caret moves as seen; deleting takes one letter as people see it (UAX 29).
- **Joined writing** checked against fonts of the Noto family: Arabic, Hebrew, Devanagari,
  Bengali, Tamil, Thai.
- **`COMPOSE(op, buf, len)`** (`0xA01A`): 0 I am the input method (asks, 51's `input`), 1 next
  key, 2 show this while composing, with a mark on the part being chosen, 3 done: this text; the
  window gets event kind 11 with it. X11 programs get it by XIM, and by the D-Bus interface of
  IBus, which GTK, Qt and Chromium programs know.
- **Methods that come with AXIOM:** dead keys and compose; Pinyin; Japanese from Latin letters;
  Korean from two sets of keys; Vietnamese (Telex). Word lists only from sources with a free
  licence, named in `docs/TRANSLATING.md`. What a person types often is learned in their own home,
  and never in password fields.
- **Switching:** Windows key and space. The bar shows which one. The sign-in screen has it too, or
  a password can't be typed.

## Stages

1. **`say!`** and `en.txt`, everywhere, with nothing looking different. The tests stay as they
   are.
2. **Spanish and German,** formats, and a page for translators.
3. **Direction and joining:** Arabic and Hebrew, mirrored windows.
4. **Accents and dead keys.**
5. **Japanese and Chinese:** letters from a font file, line breaks, input methods.
6. **Hindi, Thai, Korean, Vietnamese.**
7. **Translations by others,** with a native reader for each before it is offered at set-up.

## Done when

- Gate 2's check: set-up and the ten tasks of spec 57 in Spanish, Arabic and Japanese, each by
  someone who grew up with it.
- A file named in any of these languages is typed, saved, found and sorted.

## Tests

- `pseudo`: a made-up language with every sentence half as long again and with accents: nothing is
  cut off, and no English is left.
- Unicode's own test files for UAX 9, 14 and 29.
- Shaping compared with HarfBuzz's `hb-shape`, when this computer has it, for 1000 words in each
  script.
- `attack`: a word file with places that don't exist, a font with rules that go in circles,
  `COMPOSE` from two programs at once.

## Open questions

- Translations by machine? Default: as a first draft, marked so, never counted towards 95% before
  a person has read them.
- Which languages after these? Default: by who offers to look after one.

## Documents to write from

- Unicode Standard Annexes 9, 14, 15, 29; Technical Standard 10 (sorting); CLDR's data,
  unicode.org.
- OpenType specification: `GSUB`, `GPOS`, `GDEF`, and Microsoft's pages on shaping Arabic and
  Devanagari.
- The X Input Method Protocol, x.org.
