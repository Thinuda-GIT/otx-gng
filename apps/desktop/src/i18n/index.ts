/** i18n (Step 16): every UI string lives in resource files. English (en-US) ships: shared strings in
 *  en.json, page and component text in ui/en-US/<file>.json, registered by ui/<file>.ts when that
 *  file's code loads (so a page's text travels in its own lazy chunk). Translations use the same
 *  keys (docs/TRANSLATING.md). "pseudo" is a test locale: accented and about 30% longer, so
 *  hard-coded text and clipped layouts stand out. */
import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import en from "./en.json";
import { pseudo, pseudoResources } from "./pseudo";

export type Language = "en-US" | "pseudo";

/** The language saved in Settings (read before React starts, so the first paint is right). */
function savedLanguage(): Language {
  try {
    const raw = typeof localStorage !== "undefined" ? localStorage.getItem("otx-gng.settings") : null;
    const lang = raw ? (JSON.parse(raw) as { state?: { language?: string } }).state?.language : undefined;
    return lang === "pseudo" ? "pseudo" : "en-US";
  } catch {
    return "en-US";
  }
}

void i18n.use(initReactI18next).init({
  resources: { "en-US": { translation: en }, pseudo: { translation: savedLanguage() === "pseudo" ? pseudoResources(en) : {} } },
  lng: savedLanguage(),
  fallbackLng: "en-US",
  interpolation: { escapeValue: false }, // React already escapes
  returnNull: false,
  initAsync: false, // resources are inline: ready before any module uses tr()
});

/** Translate outside React components too (constants, helpers, toasts). */
export const tr = i18n.t.bind(i18n) as typeof i18n.t;

/** Registers one file's UI strings under `ui.<ns>` (called by the generated ui/<ns>.ts modules). */
export function addUi(ns: string, strings: Record<string, string>): void {
  i18n.addResourceBundle("en-US", "translation", { ui: { [ns]: strings } }, true, true);
  if (i18n.language === "pseudo") {
    const p: Record<string, string> = {};
    for (const [k, v] of Object.entries(strings)) p[k] = pseudo(v);
    i18n.addResourceBundle("pseudo", "translation", { ui: { [ns]: p } }, true, true);
  }
}

export default i18n;
