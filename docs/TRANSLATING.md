# Translating OTX.GNG

OTX.GNG — Built and performed by Thinuda.

Version 0.3 ships in English (US). Every piece of app text lives in JSON files, so a translation needs no code changes.

## Where the text is

| File | What it holds |
|---|---|
| `apps/desktop/src/i18n/en.json` | Shared words: brand line, navigation, buttons used on many pages |
| `apps/desktop/src/i18n/ui/en-US/<file>.json` | The text of one source file, e.g. `pages_settings.json` for `src/pages/Settings.tsx` |

Each file's strings load with that file's code, so a page's text arrives only when the page is opened.

## Rules for translators

- Keep every `{{placeholder}}` exactly as it is (`{{count}}`, `{{name}}` …). You may move it within the sentence.
- Keep tags such as `<b>` and `</b>`.
- Plurals use i18next forms: `key_one` and `key_other` (add the forms your language needs, e.g. `_few`, `_many`).
- Placeholders named `{{v}}`, `{{v2}}` … (from the automatic extraction) are always numbers the app formats; the
  English text shows what each one is.
- Don't translate product and brand names (OTX.GNG, Windows, Steam, Cloudflare …) or key names (Shift, Ctrl, Alt).
- Keep the tone plain and honest: OTX.GNG never promises more FPS or lower ping. Don't add promises a translation
  could imply ("faster", "boosts your FPS").
- Text grows: German or Finnish can be 30–40 % longer. Check the pseudo-locale (below) if you change layout.

## Checking layout with the pseudo-locale

Settings → Language → **Pseudo-locale (test: accented, 30% longer)** shows every string accented, about 30 % longer and wrapped in
`[ ]`. Text that still looks like plain English there is hard-coded: please open an issue.

## For developers

- Write UI text with `tr("ui.<file>.<key>")` and add the key to that file's JSON, or run
  `node tools/i18n/extract.mjs` from `apps/desktop` to move new text automatically.
- `node ../../tools/i18n/extract.mjs --check` (run in CI) fails when hard-coded UI text appears.
- `npm test` fails when code uses a key that isn't in the English files.
- `npx playwright test e2e/pseudo.spec.ts` opens every page in the pseudo-locale and fails on untranslated text.

## Not translated in 0.3

Tweak Card catalog text, `data/*.json`, the community server list, messages written by the Core service and session
reports built in Rust are still English. They are data rather than UI and are planned for a later version.

## Adding a language (later)

Adding a language means copying `src/i18n/en.json` and `src/i18n/ui/en-US/` to a new locale folder and registering
it in `src/i18n/index.ts`. 0.3 ships no second language; contributions are welcome after 0.3.0.
