// Generates THIRD_PARTY_NOTICES.md (Step 18): every Rust crate compiled into the shipped Windows
// binaries (otx-gng.exe, otx-core.exe and otx-relay.exe) and every production npm package bundled
// into the UI, with their licence texts, plus fonts and data that need attribution. The file is
// installed next to the app (tauri.conf.json → bundle.resources).
//
//   node tools/ci/third-party-notices.mjs          write the file
//   node tools/ci/third-party-notices.mjs --check  fail if the file is out of date (CI)
//
// Works offline: cargo metadata --offline (crate sources must be fetched: `cargo fetch`), npm ls
// (needs `npm ci` in apps/desktop first).
import { execFileSync, execSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("../..", import.meta.url));
const OUT = join(ROOT, "THIRD_PARTY_NOTICES.md");
const SHIPPED = ["otx-gng", "otx-core", "otx-relay"];
const LICENCE_FILE = /^(licen[sc]e|copying|notice|copyright|unlicense)([-._][^/]*)?$/i;

/** Licence, notice and copyright files at the top of a package folder. */
function licenceFiles(dir) {
  if (!dir || !existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((f) => LICENCE_FILE.test(f) && !/\.(rs|js|ts|json|html)$/i.test(f))
    .map((f) => join(dir, f))
    .filter((p) => statSync(p).isFile())
    .sort()
    .map((p) => readFileSync(p, "utf8").replace(/\r\n?/g, "\n").replace(/[ \t]+$/gm, "").trim());
}

function rustCrates() {
  const meta = JSON.parse(
    execFileSync(
      "cargo",
      ["metadata", "--offline", "--locked", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"],
      { cwd: ROOT, encoding: "utf8", maxBuffer: 256 * 1024 * 1024 },
    ),
  );
  const pkgs = new Map(meta.packages.map((p) => [p.id, p]));
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const members = new Set(meta.workspace_members);
  const roots = meta.packages.filter((p) => members.has(p.id) && SHIPPED.includes(p.name)).map((p) => p.id);
  if (roots.length !== SHIPPED.length) throw new Error(`expected ${SHIPPED.join(", ")} in the workspace`);
  // Proc-macro crates run in the compiler; neither they nor their dependencies are shipped.
  const procMacro = (p) => p.targets.every((t) => t.kind.includes("proc-macro"));
  const seen = new Set();
  const stack = [...roots];
  while (stack.length) {
    const id = stack.pop();
    if (seen.has(id) || procMacro(pkgs.get(id))) continue;
    seen.add(id);
    for (const dep of nodes.get(id)?.deps ?? []) {
      // Normal dependencies only: build scripts and dev-dependencies aren't shipped.
      if (dep.dep_kinds.some((k) => k.kind === null)) stack.push(dep.pkg);
    }
  }
  return [...seen]
    .filter((id) => !members.has(id))
    .map((id) => pkgs.get(id))
    .map((p) => ({
      name: p.name,
      version: p.version,
      license: p.license ?? (p.license_file ? "see licence file" : "UNKNOWN"),
      url: p.repository ?? p.homepage ?? `https://crates.io/crates/${p.name}`,
      texts: licenceFiles(dirname(p.manifest_path)),
    }));
}

/** `npm ls --long` exits non-zero on extraneous packages but still prints the tree; any other
 *  problem (missing or invalid packages) means node_modules is broken, and the report would be wrong. */
export function npmLs(dir) {
  let out;
  try {
    out = execSync("npm ls --omit=dev --all --long --json", { cwd: dir, encoding: "utf8", maxBuffer: 64 * 1024 * 1024, stdio: ["ignore", "pipe", "ignore"] });
  } catch (e) {
    if (!e.stdout) throw e;
    out = e.stdout;
  }
  const tree = JSON.parse(out);
  const problems = (tree.problems ?? []).filter((p) => !/^extraneous:/.test(p));
  if (problems.length) throw new Error(`npm ls reports problems (run npm ci):\n  ${problems.join("\n  ")}`);
  return tree;
}

function npmPackages() {
  const dir = join(ROOT, "apps", "desktop");
  const tree = npmLs(dir);
  const seen = new Map();
  (function walk(deps) {
    for (const [name, d] of Object.entries(deps ?? {})) {
      if (!d.version || d.missing) continue; // optional peer that isn't installed
      const key = `${name}@${d.version}`;
      if (seen.has(key)) continue;
      // Each package's own folder (`path`), so nested copies with another version aren't misreported.
      const folder = d.path ?? join(dir, "node_modules", name);
      const pj = join(folder, "package.json");
      const m = existsSync(pj) ? JSON.parse(readFileSync(pj, "utf8")) : {};
      const repo = typeof m.repository === "string" ? m.repository : m.repository?.url;
      seen.set(key, {
        name,
        version: d.version,
        license: typeof m.license === "string" ? m.license : (m.license?.type ?? "UNKNOWN"),
        url: (repo ?? m.homepage ?? `https://www.npmjs.com/package/${name}`)
          .replace(/^git\+/, "")
          .replace(/^git:\/\//, "https://")
          .replace(/\.git$/, "")
          .replace(/^github:/, "https://github.com/"),
        texts: licenceFiles(folder),
      });
      walk(d.dependencies);
    }
  })(tree.dependencies);
  return [...seen.values()];
}

const byName = (a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version);
const cell = (s) => String(s).replace(/\|/g, "\\|");
const table = (rows) =>
  ["| Package | Version | Licence | Source |", "|---|---|---|---|"]
    .concat(rows.sort(byName).map((r) => `| ${cell(r.name)} | ${cell(r.version)} | ${cell(r.license)} | ${cell(r.url)} |`))
    .join("\n");

/** Identical licence texts are printed once with every package that carries them. */
function licenceTexts(all) {
  const groups = new Map();
  const none = [];
  for (const p of [...all].sort(byName)) {
    if (!p.texts.length) {
      none.push(p);
      continue;
    }
    for (const t of p.texts) {
      if (!groups.has(t)) groups.set(t, []);
      groups.get(t).push(`${p.name} ${p.version}`);
    }
  }
  const parts = [...groups].map(([t, users]) => `### Used by: ${users.join(", ")}\n\n\`\`\`\`text\n${t}\n\`\`\`\`\n`);
  if (none.length) {
    parts.push(
      "### Packages without a licence file\n\nThese packages declare their licence by SPDX identifier only; the standard text at " +
        "https://spdx.org/licenses/ applies.\n\n" +
        none.map((p) => `- ${p.name} ${p.version}: ${p.license}`).join("\n") +
        "\n",
    );
  }
  return parts.join("\n");
}

const rust = rustCrates();
const npm = npmPackages();
const text = `# Third-party notices

<!-- Generated by tools/ci/third-party-notices.mjs — do not edit by hand. -->

OTX.GNG — Built and performed by Thinuda — is licensed under **GPL-3.0-or-later** (see
LICENSE). It includes the open-source components below. Every licence is compatible
with GPL-3.0-or-later; CI checks this with cargo-deny (deny.toml) and
\`tools/ci/npm-licenses.mjs\`. Their licence texts and notices follow the tables.

## Data and fonts

| Component | Licence | Notes |
|---|---|---|
| DB-IP Lite (country and ASN) | CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) | **IP Geolocation by DB-IP** (https://db-ip.com). Not bundled: downloaded only when you ask, in Settings → Network names |
| Inter (via @fontsource/inter) | SIL OFL 1.1 | Body text |
| Orbitron (via @fontsource/orbitron) | SIL OFL 1.1 | Headings and HUD numbers |
| JetBrains Mono (via @fontsource/jetbrains-mono) | SIL OFL 1.1 | Numbers in tables |
| Lucide icons | ISC | Icons |
| Microsoft Edge WebView2 Runtime | Microsoft software licence | Part of Windows, or installed by the installer's bootstrapper; not part of OTX.GNG |
| LibreHardwareMonitor (optional, not bundled) | MPL-2.0 | Only if you run it yourself as a sensor bridge |

## Rust crates in the shipped programs (${rust.length})

Crates compiled into \`otx-gng.exe\`, \`otx-core.exe\` and \`otx-relay\` for Windows (build-only,
test-only and proc-macro crates are not shipped and not listed). The relay's Linux Docker image is
built from the same sources; its base image carries its own notices.

${table(rust)}

## npm packages in the user interface (${npm.length})

${table(npm)}

## Licence texts

${licenceTexts([...rust, ...npm])}`;

if (process.argv.includes("--check")) {
  const old = existsSync(OUT) ? readFileSync(OUT, "utf8").replace(/\r\n/g, "\n") : "";
  if (old !== text) {
    console.error("THIRD_PARTY_NOTICES.md is out of date: run node tools/ci/third-party-notices.mjs");
    process.exit(1);
  }
  console.log(`THIRD_PARTY_NOTICES.md is up to date (${rust.length} crates, ${npm.length} npm packages)`);
} else {
  writeFileSync(OUT, text);
  console.log(`wrote THIRD_PARTY_NOTICES.md (${rust.length} crates, ${npm.length} npm packages)`);
}
