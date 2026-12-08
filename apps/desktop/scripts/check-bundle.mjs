// Bundle-size budget (MASTER_PROMPT Step 2). Runs after `vite build`; fails the build when a budget is exceeded.
// Budgets are raw bytes of the emitted files. Raise a budget only with a note in docs/v0.3/DECISIONS.md.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { gzipSync } from "node:zlib";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const dir = fileURLToPath(new URL("../dist/assets/", import.meta.url));
const BUDGET = {
  entryJs: 632_000, // the startup chunk (React, motion, shell, Home); +12 KB lib/store strings (D-v3-28)
  entryJsGzip: 208_000, // +8 KB for i18n keys in the startup code (D-v3-28)
  lazyJs: 64_000, // each code-split page or shared chunk
  css: 80_000,
  totalJs: 1_150_000, // i18n: every string plus its key (lazy chunks; D-v3-28)
};

const files = readdirSync(dir).map((name) => ({ name, size: statSync(join(dir, name)).size }));
const js = files.filter((f) => f.name.endsWith(".js"));
const entry = js.reduce((a, b) => (b.size > a.size ? b : a));
const problems = [];
const check = (what, size, max) => {
  if (size > max) problems.push(`${what}: ${size} bytes > budget ${max}`);
};

check(`entry ${entry.name}`, entry.size, BUDGET.entryJs);
check(`entry ${entry.name} (gzip)`, gzipSync(readFileSync(join(dir, entry.name))).length, BUDGET.entryJsGzip);
for (const f of js) if (f !== entry) check(`chunk ${f.name}`, f.size, BUDGET.lazyJs);
for (const f of files.filter((f) => f.name.endsWith(".css"))) check(`css ${f.name}`, f.size, BUDGET.css);
check("all JS", js.reduce((a, f) => a + f.size, 0), BUDGET.totalJs);

if (problems.length) {
  console.error(`Bundle budget exceeded:\n  ${problems.join("\n  ")}`);
  process.exit(1);
}
console.info(`Bundle budget OK: entry ${entry.size} B, ${js.length} JS chunks, ${js.reduce((a, f) => a + f.size, 0)} B JS total.`);
