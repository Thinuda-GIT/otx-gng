// Checks that every relative link in the repository's Markdown files points at a file or folder
// that exists (Step 18). External links aren't fetched (CI and this script stay offline).
//   node tools/ci/check-links.mjs
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("../..", import.meta.url));
const SKIP = new Set(["node_modules", "target", ".git", "dist", "test-results", "playwright-report"]);

function* markdown(dir) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    if (SKIP.has(e.name)) continue;
    const p = join(dir, e.name);
    if (e.isDirectory()) yield* markdown(p);
    else if (e.name.endsWith(".md")) yield p;
  }
}

const bad = [];
let checked = 0;
for (const file of markdown(ROOT)) {
  // Code blocks and inline code aren't links.
  const text = readFileSync(file, "utf8").replace(/```[\s\S]*?```/g, "").replace(/`[^`\n]*`/g, "");
  for (const m of text.matchAll(/\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g)) {
    const target = m[1];
    if (/^(?:[a-z][a-z0-9+.-]*:|#|\/\/)/i.test(target)) continue; // URL, mailto:, anchor
    const path = decodeURIComponent(target.split("#")[0]);
    if (!path) continue;
    checked++;
    const abs = join(dirname(file), path);
    if (!existsSync(abs) || (path.endsWith("/") && !statSync(abs).isDirectory())) {
      bad.push(`${relative(ROOT, file)}: ${target}`);
    }
  }
}
if (bad.length) {
  console.error(`Broken links (${bad.length}):\n  ${bad.join("\n  ")}`);
  process.exit(1);
}
console.log(`${checked} relative links OK`);
