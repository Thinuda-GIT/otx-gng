import Ajv2020 from "ajv/dist/2020";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

// Step 1.9: every file in data/ validates against its JSON Schema and agrees with the others.
const DATA = join(__dirname, "../../../../data");
const load = (f: string) => JSON.parse(readFileSync(join(DATA, f), "utf8"));
const files = readdirSync(DATA).filter((f) => f.endsWith(".json"));

describe("data files", () => {
  const ajv = new Ajv2020({ allErrors: true, strict: true });

  it.each(files)("%s matches its schema", (f) => {
    const schema = load(join("schemas", f.replace(/\.json$/, ".schema.json")));
    const ok = ajv.validate(schema, load(f));
    expect(ajv.errors ?? [], f).toEqual([]);
    expect(ok).toBe(true);
  });

  it("the bundled community list matches its schema (Step 15)", () => {
    const schema = load(join("schemas", "community_list.schema.json"));
    const list = JSON.parse(readFileSync(join(DATA, "../community/servers.v1.json"), "utf8"));
    const ok = ajv.validate(schema, list);
    expect(ajv.errors ?? []).toEqual([]);
    expect(ok).toBe(true);
  });

  it("covers every data file with a schema", () => {
    expect(files.sort()).toEqual(["anticheat.json", "bench_fixtures.json", "bottleneck_fixtures.json", "games.json", "processes.json", "protected.json", "services_pausable.json", "updaters.json"]);
  });

  it("cross-references agree", () => {
    const ac = load("anticheat.json").products as { id: string; processes: string[] }[];
    const procs = load("processes.json").processes as Record<string, { category: string; safe: string }>;
    const ids = new Set(ac.map((a) => a.id));
    expect(ids.size).toBe(ac.length);
    for (const g of load("games.json").games as { exe: string; antiCheat: string | null }[]) {
      if (g.antiCheat) expect(ids.has(g.antiCheat), `${g.exe} → ${g.antiCheat}`).toBe(true);
    }
    for (const a of ac) for (const p of a.processes) expect(procs[p]?.category, p).toBe("anticheat");
    expect(Object.keys(procs).length).toBeGreaterThanOrEqual(200);
  });

  it("never pauses Windows Update or security services (rule 3.1.7)", () => {
    const banned = ["wuauserv", "usosvc", "bits", "dosvc", "windefend", "mpssvc", "securityhealthservice", "wscsvc", "sense"];
    for (const s of load("services_pausable.json").services as { name: string }[]) expect(banned).not.toContain(s.name.toLowerCase());
  });
});
