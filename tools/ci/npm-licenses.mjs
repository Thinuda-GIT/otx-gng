// Licence report for the app's production npm dependencies (Step 17 CI). Run in apps/desktop
// after `npm ci`. Writes npm-licenses.md and fails on a licence that isn't GPL-3.0 compatible.
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { execSync } from "node:child_process";

const ALLOWED = /^(MIT|MIT-0|ISC|Apache-2\.0|BSD-2-Clause|BSD-3-Clause|0BSD|CC0-1\.0|Unlicense|OFL-1\.1|Zlib|BlueOak-1\.0\.0|MPL-2\.0|CC-BY-4\.0)$/;

const die = (m) => {
  console.error(m);
  process.exit(1);
};

function npmLs() {
  // `npm ls` exits non-zero on extraneous or invalid packages but still prints the tree.
  try {
    return execSync("npm ls --omit=dev --all --long --json", { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, stdio: ["ignore", "pipe", "ignore"] });
  } catch (e) {
    if (e.stdout) return e.stdout;
    throw e;
  }
}
const tree = JSON.parse(npmLs());
// Missing or invalid packages mean node_modules is broken and the report would be incomplete.
const problems = (tree.problems ?? []).filter((p) => !/^extraneous:/.test(p));
if (problems.length) die(`npm ls reports problems (run npm ci):\n  ${problems.join("\n  ")}`);
const seen = new Map();
(function walk(deps) {
  for (const [name, d] of Object.entries(deps ?? {})) {
    if (!d.version || d.missing) continue; // optional peer dependency that isn't installed
    const key = `${name}@${d.version}`;
    if (seen.has(key)) continue;
    const pj = join(d.path ?? join("node_modules", name), "package.json"); // the package's own copy
    const meta = existsSync(pj) ? JSON.parse(readFileSync(pj, "utf8")) : {};
    const lic = typeof meta.license === "string" ? meta.license : (meta.license?.type ?? "UNKNOWN");
    seen.set(key, lic);
    walk(d.dependencies);
  }
})(tree.dependencies);

const bad = [];
const rows = [...seen].sort().map(([pkg, lic]) => {
  const parts = lic.replace(/[()]/g, "").split(/\s+(?:OR|AND)\s+/);
  const ok = /\bOR\b/.test(lic) ? parts.some((p) => ALLOWED.test(p)) : parts.every((p) => ALLOWED.test(p));
  if (!ok) bad.push(`${pkg}: ${lic}`);
  return `| ${pkg} | ${lic} |`;
});
writeFileSync("npm-licenses.md", `# npm production dependencies\n\n| Package | Licence |\n|---|---|\n${rows.join("\n")}\n`);
console.log(`${seen.size} production packages; report in npm-licenses.md`);
if (bad.length) {
  console.error(`Licences to review:\n  ${bad.join("\n  ")}`);
  process.exit(1);
}
