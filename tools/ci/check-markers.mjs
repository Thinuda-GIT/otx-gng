// Rule 2.7 (Step 17 CI): no half-built code reaches a release. Fails on `todo!()` and
// `unimplemented!()` in Rust code, `TODO(release)` anywhere in source, and `console.log` in the
// app's release code (tests, e2e and tools may log). Run from the repository root.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const ROOT = process.cwd();
const SKIP = new Set(["node_modules", "target", "dist", ".git", "generated", "test-results", "playwright-report"]);
const problems = [];

function walk(dir, out = []) {
  for (const f of readdirSync(dir)) {
    if (SKIP.has(f)) continue;
    const p = join(dir, f);
    if (statSync(p).isDirectory()) walk(p, out);
    else out.push(p);
  }
  return out;
}

const RUST_TEST = /#\[cfg\(test\)\]/;
for (const file of walk(ROOT)) {
  const rel = relative(ROOT, file).replace(/\\/g, "/");
  if (!/\.(rs|ts|tsx|mjs|js)$/.test(rel) || rel.startsWith("tools/ci/")) continue;
  const text = readFileSync(file, "utf8");
  // Rust: only the code before a file's test module counts; integration tests are skipped.
  const code = rel.endsWith(".rs") ? (/\/tests\//.test(rel) ? "" : text.split(RUST_TEST)[0]) : text;
  code.split("\n").forEach((line, i) => {
    const at = `${rel}:${i + 1}`;
    if (/TODO\(release\)/.test(line)) problems.push(`${at}: TODO(release)`);
    if (rel.endsWith(".rs") && /\b(todo|unimplemented)!\s*\(/.test(line) && !/^\s*\/\//.test(line)) problems.push(`${at}: ${line.trim()}`);
    const appCode = rel.startsWith("apps/desktop/src/") && !/\.test\.tsx?$/.test(rel);
    if (appCode && /\bconsole\.log\s*\(/.test(line) && !/^\s*(\/\/|\*)/.test(line)) problems.push(`${at}: console.log`);
  });
}

if (problems.length) {
  console.error(`Half-built code markers (rule 2.7):\n  ${problems.join("\n  ")}`);
  process.exit(1);
}
console.log("No todo!(), unimplemented!(), TODO(release) or console.log in release code.");
