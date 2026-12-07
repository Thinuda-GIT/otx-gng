/** The pseudo-locale (Step 16): every English string accented and about 30% longer, wrapped in
 *  [ ] so a run shows at a glance which text was never translated (it stays plain English) and
 *  which layouts clip longer languages. Placeholders such as {{count}} are kept as they are. */

const ACCENTS: Record<string, string> = {
  a: "á", e: "é", i: "í", o: "ö", u: "ü", c: "ç", n: "ñ", y: "ý", s: "š", z: "ž",
  A: "Å", E: "É", I: "Î", O: "Ø", U: "Ü", C: "Ç", N: "Ñ", Y: "Ý", S: "Š", Z: "Ž",
};

export function pseudo(s: string): string {
  const parts = s.split(/(\{\{[^}]+\}\}|<[^>]+>)/);
  const body = parts.map((p, i) => (i % 2 ? p : [...p].map((c) => ACCENTS[c] ?? c).join(""))).join("");
  const letters = s.replace(/\{\{[^}]+\}\}/g, "").length;
  return `[${body}${"~".repeat(Math.ceil(letters * 0.3))}]`;
}

type Tree = { [k: string]: string | Tree };

export function pseudoResources(en: Tree): Tree {
  const out: Tree = {};
  for (const [k, v] of Object.entries(en)) out[k] = typeof v === "string" ? pseudo(v) : pseudoResources(v);
  return out;
}
