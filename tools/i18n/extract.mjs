// Moves hard-coded UI text into src/i18n/ui/en-US/<file>.json (Step 16). Run from apps/desktop:
//   node ../../tools/i18n/extract.mjs [--check]
// Rewrites, in the files below:
//  * JSX text (`<p>Some text</p>` → `<p>{t("ui.page.someText")}</p>`);
//  * string and template literals given to text attributes (title, label, hint, …), directly or
//    through `cond ? "a" : "b"`, `x || "a"`, `x ?? "a"`;
//  * the same inside JSX expressions (`{busy ? "Working…" : "Start"}`);
//  * object properties that hold text (title, body, label, hint, detail, …).
// Template literals become interpolations: `Saved ${n} files` → t("…", { n }) with "Saved {{n}} files".
// Keys are stable: ui.<file>.<words of the text>; the same text in one file reuses its key.
// Each file gets `import "<…>/i18n/ui/<file>"`, a generated module that registers its strings, so a
// page's text loads with the page's own code chunk (keeps the startup bundle small).
// --check: change nothing, exit 1 if anything is left to extract (CI).
import { createRequire } from "node:module";
import { existsSync, mkdirSync, readFileSync, writeFileSync, readdirSync, statSync } from "node:fs";
import { join, relative, dirname, basename } from "node:path";

const require = createRequire(join(process.cwd(), "package.json"));
const ts = require("typescript");
const ROOT = join(process.cwd(), "src");
const UI = join(ROOT, "i18n", "ui");
const CHECK = process.argv.includes("--check");

const DIRS = ["pages", "shell", "components", "design-system", "lib", "store", "backend"];
// Not UI text: design tokens, the dev gallery, the diagnostics file contents (English for bug
// reports), URL/DOM/Tauri plumbing, search ranking, the boot splash.
const SKIP_FILES = new Set([
  "design-system/tokens.ts",
  "shell/Gallery.tsx",
  "lib/diagnostics.ts",
  "lib/dom.ts",
  "lib/tauri.ts",
  "lib/search.ts",
  "lib/bootSplash.ts",
  "lib/privacy.ts",
  "lib/truncationTitles.ts",
  // Sample data for the browser preview and tests (English stand-ins for Core data), type-only
  // modules and the backend switch.
  "backend/index.ts",
  "backend/types.ts",
]);
/** Folders never scanned (ts-rs output). */
const SKIP_DIRS = new Set(["generated"]);
/** In lib/ and store/ (logic, not markup) also: returned text, thrown errors, notes.push("…"). */
const LOGIC = (rel) => /^(lib|store|backend)\//.test(rel);
/** Calls whose arguments are shown to the user (the activity log). */
const CALL_TARGETS = /(^|\.)logActivity$/;
const PUSH_TARGETS = /(^|\.)(notes|reasons|warnings|why|how|missing|lines|steps|hints|tips|messages|evidence|parts)\.push$/;
/** Prose in a map or list (`manual: "Added manually"`, `["Kept until you undo them", …]`): starts
 *  with a capital, has a space, and holds no markup or code characters. */
const prose = (n) => {
  const s = ts.isStringLiteral(n) || ts.isNoSubstitutionTemplateLiteral(n) ? n.text : ts.isTemplateExpression(n) ? n.head.text : null;
  return s !== null && /^[A-Z][A-Za-z'’-]+[ ,:.(]/.test(s) && /\s/.test(s) && !/[{}<>=]|;\S|^[A-Z][a-z]+\.[a-z]/.test(s);
};
const TEXT_ATTRS = new Set(["title", "subtitle", "label", "hint", "help", "placeholder", "aria-label", "alt", "text", "description", "caption", "body", "ariaLabel", "emptyText", "confirmLabel", "cancelLabel", "tooltip", "unit", "heading", "detail", "note", "action", "aria-description", "aria-roledescription", "sub", "k", "v", "header", "heldBack"]);
const TEXT_PROPS = new Set(["title", "body", "label", "hint", "help", "detail", "description", "subtitle", "text", "summary", "note", "caption", "why", "placeholder", "heading", "action", "tooltip", "ariaLabel", "sub", "label2", "header", "heldBack"]);

function files(dir) {
  const out = [];
  for (const f of readdirSync(dir)) {
    const p = join(dir, f);
    if (statSync(p).isDirectory()) {
      if (!SKIP_DIRS.has(f)) out.push(...files(p));
    }
    else if (/\.tsx?$/.test(f) && !/\.test\.tsx?$/.test(f) && !/^mock/.test(f)) out.push(p);
  }
  return out;
}

const hasWords = (s) => /[A-Za-z]{2,}/.test(s);
// Not user-facing: identifiers, CSS, URLs, keys, file names, numbers with units only.
const notText = (s) =>
  !hasWords(s) ||
  /^[a-z][a-zA-Z0-9]*$/.test(s) || // camelCase id
  /^[a-z0-9-]+(\.[a-z0-9-]+)+$/i.test(s) && !/\s/.test(s) || // dotted key / host
  /^(https?:|mailto:|\/|#|\.\/)/.test(s) ||
  /^[A-Z0-9_]+$/.test(s) || // CONSTANT
  /^(var\(|rgb|#[0-9a-f]{3})/i.test(s);

function slug(s, used, text) {
  const words = s.replace(/\{\{\w+\}\}/g, " ").replace(/[^A-Za-z0-9 ]+/g, " ").trim().split(/\s+/).filter(Boolean).slice(0, 5);
  let k = words.map((w, i) => (i === 0 ? w.toLowerCase() : w[0].toUpperCase() + w.slice(1).toLowerCase())).join("") || "text";
  if (/^[0-9]/.test(k)) k = "n" + k;
  let key = k;
  for (let i = 2; used.has(key) && used.get(key) !== text; i++) key = `${k}${i}`;
  return key;
}

function nsOf(file) {
  const rel = relative(ROOT, file).replace(/\\/g, "/").replace(/\.tsx?$/, "");
  return rel.split("/").map((p) => p.charAt(0).toLowerCase() + p.slice(1).replace(/[^A-Za-z0-9]/g, "")).join("_");
}

function placeholderName(expr, sf, taken) {
  let n = expr.getText(sf);
  n = n.replace(/\?\./g, ".").split(/[.([]/).filter(Boolean).pop() ?? "v";
  n = n.replace(/[^A-Za-z0-9_]/g, "");
  if (!/^[A-Za-z_]/.test(n) || n.length > 24) n = "v";
  let name = n;
  for (let i = 2; taken.has(name); i++) name = `${n}${i}`;
  taken.add(name);
  return name;
}

let total = 0;
const report = [];

for (const file of DIRS.flatMap((d) => files(join(ROOT, d)))) {
  const rel = relative(ROOT, file).replace(/\\/g, "/");
  if (SKIP_FILES.has(rel)) continue;
  const src = readFileSync(file, "utf8");
  const sf = ts.createSourceFile(file, src, ts.ScriptTarget.Latest, true, file.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  const ns = nsOf(file);
  const strings = join(UI, "en-US", `${ns}.json`);
  const bucket = existsSync(strings) ? JSON.parse(readFileSync(strings, "utf8")) : {};
  const used = new Map(Object.entries(bucket));
  const byText = new Map(Object.entries(bucket).map(([k, v]) => [v, k]));
  const edits = [];

  const keyFor = (msg) => {
    if (byText.has(msg)) return byText.get(msg);
    const k = slug(msg, used, msg);
    used.set(k, msg);
    byText.set(msg, k);
    bucket[k] = msg;
    return k;
  };

  /** `t("…")` for a string/template literal node; null if it isn't UI text. */
  const call = (node) => {
    if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) {
      const s = node.text;
      if (notText(s.trim())) return null;
      return `tr("ui.${ns}.${keyFor(s)}")`;
    }
    if (ts.isTemplateExpression(node)) {
      const taken = new Set();
      let msg = node.head.text;
      const args = [];
      for (const span of node.templateSpans) {
        const name = placeholderName(span.expression, sf, taken);
        args.push(`${name}: ${span.expression.getText(sf)}`);
        msg += `{{${name}}}` + span.literal.text;
      }
      if (!hasWords(msg.replace(/\{\{\w+\}\}/g, ""))) return null;
      return `tr("ui.${ns}.${keyFor(msg)}", { ${args.join(", ")} })`;
    }
    return null;
  };

  /** Literal leaves of `a ? "x" : "y"`, `a || "x"`, `a ?? "x"`, `(…)`. */
  const leaves = (e, out = []) => {
    if (ts.isParenthesizedExpression(e)) return leaves(e.expression, out);
    if (ts.isConditionalExpression(e)) {
      leaves(e.whenTrue, out);
      leaves(e.whenFalse, out);
      return out;
    }
    if (ts.isBinaryExpression(e) && [ts.SyntaxKind.BarBarToken, ts.SyntaxKind.QuestionQuestionToken].includes(e.operatorToken.kind)) {
      leaves(e.right, out);
      return out;
    }
    if (ts.isBinaryExpression(e) && e.operatorToken.kind === ts.SyntaxKind.AmpersandAmpersandToken) {
      leaves(e.right, out);
      return out;
    }
    if (ts.isStringLiteral(e) || ts.isNoSubstitutionTemplateLiteral(e) || ts.isTemplateExpression(e)) out.push(e);
    return out;
  };

  const replaceLiteral = (lit, inJsxAttr) => {
    const c = call(lit);
    if (!c) return;
    edits.push([lit.getStart(sf), lit.getEnd(), inJsxAttr ? `{${c}}` : c]);
  };

  const visit = (node) => {
    // Skip anything already inside t(...) / i18n calls.
    if (ts.isCallExpression(node) && /^(t|tr|i18n\.t)$/.test(node.expression.getText(sf))) return;
    if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) return;

    if (ts.isJsxText(node)) {
      const raw = src.slice(node.pos, node.end);
      const text = raw.replace(/\s+/g, " ").trim();
      if (hasWords(text) && !notText(text)) {
        const lead = raw.match(/^\s*/)[0];
        const trail = raw.match(/\s*$/)[0];
        // Keep a single space where JSX would render one between text and a neighbour.
        const sp = (w) => (w.length && !w.includes("\n") ? " " : "");
        const k = keyFor(text.replace(/&nbsp;/g, " ").replace(/&amp;/g, "&").replace(/&apos;/g, "'").replace(/&quot;/g, '"'));
        const l = sp(lead) ? `{" "}` : lead.includes("\n") ? lead : "";
        const r = sp(trail) ? `{" "}` : trail.includes("\n") ? trail : "";
        edits.push([node.pos, node.end, `${l}{tr("ui.${ns}.${k}")}${r}`]);
      }
      return;
    }
    if (ts.isJsxAttribute(node)) {
      const name = node.name.getText(sf);
      const init = node.initializer;
      if (!init) return;
      if (name === "value" && init && (ts.isStringLiteral(init) || (ts.isJsxExpression(init) && init.expression))) {
        // value= is usually data; only sentences ("Not available on this PC") are text.
        const ls = ts.isStringLiteral(init) ? [init] : leaves(init.expression);
        for (const l of ls) if (prose(l) || (ts.isStringLiteral(l) && /^[A-Z][a-z]+ [a-z]/.test(l.text))) replaceLiteral(l, ts.isStringLiteral(init));
        if (!ts.isStringLiteral(init)) ts.forEachChild(init.expression, visit);
        return;
      }
      if (!TEXT_ATTRS.has(name)) {
        ts.forEachChild(node, visit); // e.g. options={[{ value, label: "…" }]}
        return;
      }
      if (ts.isStringLiteral(init)) replaceLiteral(init, true);
      else if (ts.isJsxExpression(init) && init.expression) {
        leaves(init.expression).forEach((l) => replaceLiteral(l, false));
        ts.forEachChild(init.expression, visit); // JSX given as a title, e.g. title={<span>…</span>}
      }
      return;
    }
    if (ts.isJsxExpression(node) && node.expression && (ts.isJsxElement(node.parent) || ts.isJsxFragment(node.parent))) {
      leaves(node.expression).forEach((l) => replaceLiteral(l, false));
      // still visit nested JSX inside the expression
      ts.forEachChild(node.expression, visit);
      return;
    }
    if (!LOGIC(rel) && ts.isNewExpression(node) && node.expression.getText(sf) === "Error" && node.arguments?.length) {
      leaves(node.arguments[0]).forEach((l) => replaceLiteral(l, false));
      return;
    }
    if (LOGIC(rel)) {
      // (HTML export templates are not UI text: anything starting with "<" is left alone.)
      if (ts.isReturnStatement(node) && node.expression && !/^[`"']\s*</.test(node.expression.getText(sf))) {
        leaves(node.expression).forEach((l) => replaceLiteral(l, false));
        if (ts.isArrayLiteralExpression(node.expression)) visit(node.expression);
        else ts.forEachChild(node.expression, visit);
        return;
      }
      if (ts.isNewExpression(node) && node.expression.getText(sf) === "Error" && node.arguments?.length) {
        leaves(node.arguments[0]).forEach((l) => replaceLiteral(l, false));
        return;
      }
      if (ts.isCallExpression(node) && PUSH_TARGETS.test(node.expression.getText(sf))) {
        node.arguments.forEach((a) => leaves(a).forEach((l) => replaceLiteral(l, false)));
        node.arguments.forEach((a) => (ts.isArrayLiteralExpression(a) ? visit(a) : ts.forEachChild(a, visit)));
        return;
      }
      // Arrow functions returning text directly: (x) => "…" / `…`
      if (ts.isArrowFunction(node) && !ts.isBlock(node.body)) {
        leaves(node.body).forEach((l) => replaceLiteral(l, false));
        ts.forEachChild(node.body, visit);
        return;
      }
    }
    if (ts.isCallExpression(node) && CALL_TARGETS.test(node.expression.getText(sf))) {
      node.arguments.forEach((a) => leaves(a).forEach((l) => replaceLiteral(l, false)));
      return;
    }
    // A constant that holds a sentence: const NR = "Not reported by your GPU driver".
    if (ts.isVariableDeclaration(node) && node.initializer && prose(node.initializer) && ts.isIdentifier(node.name) && /^[A-Z_]+$|^[a-z]/.test(node.name.text) && !/name|file|path|url|key/i.test(node.name.text)) {
      replaceLiteral(node.initializer, false);
      return;
    }
    // A label map: every value a string (or null), keys are identifiers → capitalised values are
    // words shown to the user ({ off: "Off", applied: "Applied" }).
    if (ts.isObjectLiteralExpression(node) && node.properties.length >= 2 && node.properties.every((p) => ts.isPropertyAssignment(p) && (ts.isStringLiteral(p.initializer) || p.initializer.kind === ts.SyntaxKind.NullKeyword || ts.isCallExpression(p.initializer)))) {
      const caps = node.properties.filter((p) => ts.isStringLiteral(p.initializer) && /^[A-Z][a-z]/.test(p.initializer.text));
      if (caps.length >= 2) {
        for (const p of caps) replaceLiteral(p.initializer, false);
        return;
      }
    }
    if (ts.isPropertyAssignment(node) && prose(node.initializer)) {
      replaceLiteral(node.initializer, false);
      return;
    }
    if (ts.isArrayLiteralExpression(node)) {
      for (const el of node.elements) {
        if (prose(el)) replaceLiteral(el, false);
        else visit(el);
      }
      return;
    }
    if (ts.isPropertyAssignment(node) && TEXT_PROPS.has(node.name.getText(sf).replace(/["']/g, ""))) {
      leaves(node.initializer).forEach((l) => replaceLiteral(l, false));
      ts.forEachChild(node.initializer, visit);
      return;
    }
    ts.forEachChild(node, visit);
  };
  visit(sf);
  if (!edits.length) continue;
  total += edits.length;
  report.push(`${rel}: ${edits.length}`);
  if (CHECK) continue;

  edits.sort((a, b) => b[0] - a[0]);
  let out = src;
  let last = Infinity;
  for (const [s, e, r] of edits) {
    if (e > last) continue; // nested overlap: keep the outer edit applied first
    out = out.slice(0, s) + r + out.slice(e);
    last = s;
  }
  // The module-level t() (works in components, helpers and constants alike).
  if (!/import \{[^}]*\btr\b[^}]*\} from "[./]*i18n"/.test(out)) {
    const rp = relative(dirname(file), join(ROOT, "i18n")).replace(/\\/g, "/");
    const spec = rp.startsWith(".") ? rp : `./${rp}`;
    const firstImport = out.search(/^import /m);
    const line = `import { tr } from "${spec}";\n`;
    out = firstImport >= 0 ? out.slice(0, firstImport) + line + out.slice(firstImport) : line + out;
  }
  // This file's strings, and the module that registers them when the file loads.
  mkdirSync(join(UI, "en-US"), { recursive: true });
  writeFileSync(strings, JSON.stringify(bucket, null, 2) + "\n");
  const mod = join(UI, `${ns}.ts`);
  if (!existsSync(mod)) {
    writeFileSync(mod, `// Generated by tools/i18n/extract.mjs: this file's UI strings load with its own code chunk.\nimport { addUi } from "..";\nimport en from "./en-US/${ns}.json";\n\naddUi("${ns}", en);\n`);
  }
  const nsSpec = (() => {
    const r = relative(dirname(file), join(UI, ns)).replace(/[\\]/g, "/");
    return r.startsWith(".") ? r : `./${r}`;
  })();
  if (!out.includes(`import "${nsSpec}";`)) {
    out = out.replace(/^import \{ tr \} from "[./]*i18n";\r?\n/m, (m) => `${m}import "${nsSpec}";\n`);
  }
  writeFileSync(file, out);
}

if (CHECK) {
  if (total) {
    console.error(`Hard-coded UI text left to extract (${total}):\n  ${report.join("\n  ")}\nRun: node ../../tools/i18n/extract.mjs`);
    process.exit(1);
  }
  console.log("No hard-coded UI text found.");
} else {
  console.log(`Extracted ${total} strings:\n  ${report.join("\n  ")}`);
  void basename;
}
