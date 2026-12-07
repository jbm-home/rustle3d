# 50 — Spanish, Italian and Chinese

Provenance: maintainer's functional brief (2026-12-07: Spanish and
Chinese as UI languages, simplified Chinese and a neutral Spanish, a
bundled open font for Chinese, the user guide left in English and
French; Italian added the same day); general knowledge of the languages'
typography; Noto Sans SC under the SIL Open Font License 1.1.

## Status (2026-12-07, M63)

Done: five languages in the menu, the catalogues complete, the font
bundled, screens captured in each language. The translations were
drafted by us; a native speaker should reread them before a release.

## User story

A user who reads Spanish, Italian or Chinese better than English picks
their language once and uses the whole app in it.

## Behavior

- The language button of the top bar offers English, Français, Español,
  Italiano and 中文, each named in itself; the choice is remembered as
  before (docs/architecture.md §7.7).
- `app_es.arb`, `app_it.arb` and `app_zh.arb` translate every message of
  `app_en.arb`, the core errors included (`i18n.dart` maps their codes
  to the catalogue). Spanish is neutral, for Spain and Latin America
  (`tú`, no regional words); Chinese is simplified (mainland usage).
- Numbers follow the language: a decimal comma in Spanish and Italian, a
  point in Chinese. Fields read either.
- Chinese characters are drawn with Noto Sans SC, bundled with the app
  (`app/assets/fonts/NotoSansSC.ttf`, variable, every weight), as
  Manrope's fallback in every language: a Chinese piece name shows the
  same in English. The system's fonts are not used: Linux often has
  none, Windows outside China may pick a Japanese font for the same
  characters, and metrics would differ from machine to machine.
- Its size: 17.8 MB on disk, 11.3 MB in a zip package, 8.1 MB with LZMA
  (installers). It is not subset, so rare characters in names still
  show.
- The tech pack PDF is written with the PDF's built-in Helvetica, which
  has Latin letters only: in Chinese it is written in English. Its
  typographic signs (’ “ ” … – — € œ) are now written as such in every
  language instead of `?`. A piece or fabric named in Chinese still
  shows `?` in the PDF exports.
- The user guide (app.rustle3d.com) stays in English and French.
- Not in this spec: Chinese garment sizes (GB/T 1335, e.g. 160/84A) in
  the size systems of spec 38.

## Acceptance criteria

- A test checks that every catalogue has exactly the keys of
  `app_en.arb`, and that every catalogue is offered in the menu.
- The start screen, the editor (action bar, tool rail, inspector,
  menus) and the main dialogs, captured in each language, show no text
  cut off or overflowing.
