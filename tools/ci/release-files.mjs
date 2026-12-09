// Release helpers (Step 17), run by .github/workflows/release.yml from the repository root.
//   node tools/ci/release-files.mjs notes <version> <out.md>
//       The CHANGELOG.md section for that version, plus the install and signing notes.
//   node tools/ci/release-files.mjs latest-json <version> <installer.exe> <installer.exe.sig> <download-url> <out.json>
//       The updater manifest tauri-plugin-updater reads (static JSON format, windows-x86_64).
//   node tools/ci/release-files.mjs sums <out> <file>...
//       SHA256SUMS in the `sha256sum -c` format.
//   node tools/ci/release-files.mjs check-version <version>
//       Fails unless package.json, tauri.conf.json, Cargo.toml and the UI's APP_VERSION all carry it.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { basename } from "node:path";

const [cmd, ...args] = process.argv.slice(2);
const die = (m) => {
  console.error(m);
  process.exit(1);
};

export function changelogSection(text, version) {
  const lines = text.split(/\r?\n/);
  const start = lines.findIndex((l) => new RegExp(`^## \\[?v?${version.replace(/\./g, "\\.")}\\]?(\\s|$)`).test(l));
  if (start < 0) return null;
  let end = lines.findIndex((l, i) => i > start && /^## /.test(l));
  if (end < 0) end = lines.length;
  return lines.slice(start + 1, end).join("\n").trim();
}

if (cmd === "notes") {
  const [version, out] = args;
  const section = changelogSection(readFileSync("CHANGELOG.md", "utf8"), version);
  if (!section) die(`CHANGELOG.md has no section for ${version}`);
  const signed = process.env.OTX_SIGNED === "1";
  writeFileSync(
    out,
    `OTX.GNG — Built and performed by Thinuda.\n\n${section}\n\n---\n\n` +
      (signed
        ? "Free code signing provided by SignPath.io, certificate by SignPath Foundation.\n"
        : "**This build is not code-signed**, so Windows SmartScreen will warn. Check the installer's SHA-256 against `SHA256SUMS` before running it.\n") +
      "\nEvery file has a SHA-256 in `SHA256SUMS`, SBOMs for Rust and npm are attached, and the build provenance is attested by GitHub Actions (`gh attestation verify <file> -R Thinuda-GIT/otx-gng`).\n",
  );
} else if (cmd === "latest-json") {
  const [version, , sigPath, url, out] = args;
  const signature = readFileSync(sigPath, "utf8").trim();
  const notes = changelogSection(readFileSync("CHANGELOG.md", "utf8"), version) ?? "";
  const manifest = {
    version,
    notes: notes.slice(0, 2000),
    pub_date: new Date().toISOString(),
    platforms: { "windows-x86_64": { signature, url } },
  };
  writeFileSync(out, JSON.stringify(manifest, null, 2) + "\n");
} else if (cmd === "sums") {
  const [out, ...files] = args;
  const lines = files.map((f) => `${createHash("sha256").update(readFileSync(f)).digest("hex")}  ${basename(f)}`);
  writeFileSync(out, lines.join("\n") + "\n");
  console.log(lines.join("\n"));
} else if (cmd === "check-version") {
  const [version] = args;
  const pkg = JSON.parse(readFileSync("apps/desktop/package.json", "utf8")).version;
  const conf = JSON.parse(readFileSync("apps/desktop/src-tauri/tauri.conf.json", "utf8")).version;
  const cargo = /\[workspace\.package\][^[]*?version\s*=\s*"([^"]+)"/s.exec(readFileSync("Cargo.toml", "utf8"))?.[1];
  // The version the app shows (sidebar, About, diagnostics) is a constant in the UI.
  const shown = /APP_VERSION = "([^"]+)"/.exec(readFileSync("apps/desktop/src/shell/Sidebar.tsx", "utf8"))?.[1];
  const bad = Object.entries({ "package.json": pkg, "tauri.conf.json": conf, "Cargo.toml": cargo, "Sidebar.tsx APP_VERSION": shown }).filter(([, v]) => v !== version);
  if (bad.length) die(`Version ${version} expected; found ${bad.map(([f, v]) => `${f}=${v}`).join(", ")}`);
  console.log(`All versions are ${version}.`);
} else if (cmd) {
  die(`unknown command ${cmd}`);
}
