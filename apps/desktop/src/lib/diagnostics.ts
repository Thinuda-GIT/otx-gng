/** Diagnostics export (Step 16): what goes into the ZIP, redaction, and a small ZIP writer.
 *  Pure functions: the Settings page gathers the inputs, shows every file, then saves. */

export interface RedactOptions {
  /** The Windows user name: replaced by <user>. */
  userName?: string | null;
  /** The PC's name: replaced by <pc>. */
  computerName?: string | null;
  /** Replace public IP addresses (on by default; private ones like 192.168.x.x stay). */
  hidePublicIps: boolean;
}

const SHARED_PROFILES = new Set(["public", "default", "default user", "all users"]);

/** True for an IPv4 address on the public internet (not private, loopback, link-local, CGNAT,
 *  documentation, multicast or reserved). */
export function isPublicV4(ip: string): boolean {
  const o = ip.split(".").map(Number);
  if (o.length !== 4 || o.some((x) => !Number.isInteger(x) || x < 0 || x > 255)) return false;
  const [a, b, c] = o as [number, number, number, number];
  return !(
    a === 0 ||
    a === 10 ||
    a === 127 ||
    a >= 224 ||
    (a === 100 && b >= 64 && b <= 127) ||
    (a === 169 && b === 254) ||
    (a === 172 && b >= 16 && b <= 31) ||
    (a === 192 && b === 168) ||
    (a === 192 && b === 0 && (c === 0 || c === 2)) ||
    (a === 198 && (b === 18 || b === 19)) ||
    (a === 198 && b === 51 && c === 100) ||
    (a === 203 && b === 0 && c === 113)
  );
}

function isPublicV6(ip: string): boolean {
  const s = ip.toLowerCase();
  if (s === "::" || s === "::1") return false;
  return !/^(fe[89ab]|f[cd]|ff)/.test(s) && !s.startsWith("2001:db8");
}

const escapeRe = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** Removes what identifies the person or their connection from one text. */
export function redact(text: string, opts: RedactOptions): string {
  let out = text;
  // Profile folders: …\Users\<name>\… with or without a drive letter (UNC too), any slash style,
  // JSON-escaped backslashes too. A name may hold spaces; at the end of a text it runs to the end
  // of the line or a quote, comma or semicolon (hiding more is safer than hiding less).
  out = out.replace(/((?:\\\\|\\|\/)Users(?:\\\\|\\|\/)+)([^\\/"'\r\n:*?<>|]+?(?=[\\/])|[^\\/"'\r\n:*?<>|,;]+)/gi, (m, pre: string, name: string) =>
    SHARED_PROFILES.has(name.toLowerCase().trim()) ? m : `${pre}<user>`,
  );
  // Account SIDs identify the user and the PC.
  out = out.replace(/S-1-5-21-\d+(?:-\d+)*/g, "<sid>");
  const names: [string | null | undefined, string][] = [
    [opts.userName, "<user>"],
    [opts.computerName, "<pc>"],
  ];
  for (const [name, tag] of names) {
    if (!name || name.trim().length < 2) continue;
    out = out.replace(new RegExp(`(?<![A-Za-z0-9])${escapeRe(name.trim())}(?![A-Za-z0-9])`, "gi"), tag);
  }
  if (opts.hidePublicIps) {
    out = out.replace(/(?<!\d|\d\.)(\d{1,3}(?:\.\d{1,3}){3})(?!\d|\.\d)/g, (m) => (isPublicV4(m) ? "<public-ip>" : m));
    // IPv6: at least three groups of hex separated by colons (times like 12:30:45 have no "::"
    // and only two colons), or a "::" form.
    out = out.replace(/(?<![0-9a-f:])((?:[0-9a-f]{1,4}:){2,7}[0-9a-f]{1,4}|(?:[0-9a-f]{1,4}:){1,7}:(?:[0-9a-f]{1,4}(?::[0-9a-f]{1,4})*)?|::[0-9a-f]{1,4}(?::[0-9a-f]{1,4})*)(?![0-9a-f:])/gi, (m) => {
      const colons = (m.match(/:/g) ?? []).length;
      if (colons < 3 && !m.includes("::")) return m;
      return isPublicV6(m) ? "<public-ip>" : m;
    });
  }
  return out;
}

/** Settings without secrets: any key named like a token, password, secret or key is removed. */
export function scrubSecrets(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(scrubSecrets);
  if (value && typeof value === "object") {
    const out: Record<string, unknown> = {};
    for (const [k, v] of Object.entries(value)) {
      out[k] = /token|secret|password|passphrase|apikey|privatekey/i.test(k) ? "<removed>" : scrubSecrets(v);
    }
    return out;
  }
  return value;
}

export interface DiagnosticsInputs {
  appVersion: string;
  coreVersion: string | null;
  windowsBuild: string | null;
  hardware: unknown;
  coreLog: string[] | null;
  coreLogNote: string | null;
  journal: unknown;
  settings: unknown;
  checkup: unknown;
  activity: string[];
  createdAt: Date;
}

export interface DiagFile {
  name: string;
  text: string;
}

const json = (v: unknown) => JSON.stringify(v ?? null, null, 2) + "\n";

/** The files of the export, already redacted: exactly what the preview shows and the ZIP holds. */
export function buildDiagnostics(i: DiagnosticsInputs, opts: RedactOptions): DiagFile[] {
  const files: DiagFile[] = [
    {
      name: "README.txt",
      text: [
        "OTX.GNG diagnostics",
        `Created ${i.createdAt.toISOString()}`,
        "",
        "Made on request from Settings. Nothing was sent anywhere; share this file only if you want to.",
        `User and PC names are replaced by <user> and <pc>. ${opts.hidePublicIps ? "Public IP addresses are replaced by <public-ip>." : "Public IP addresses were KEPT (you turned that option off)."}`,
        "Tokens, passwords and keys are removed from the settings.",
        "",
      ].join("\n"),
    },
    { name: "versions.json", text: json({ app: i.appVersion, core: i.coreVersion, windowsBuild: i.windowsBuild }) },
    { name: "hardware.json", text: json(i.hardware) },
    { name: "core-log.txt", text: i.coreLog ? i.coreLog.join("\n") + "\n" : `${i.coreLogNote ?? "No Core log."}\n` },
    { name: "journal.json", text: json(i.journal) },
    { name: "settings.json", text: json(scrubSecrets(i.settings)) },
    { name: "pc-checkup.json", text: json(i.checkup) },
    { name: "recent-activity.txt", text: i.activity.join("\n") + "\n" },
  ];
  return files.map((f) => (f.name === "README.txt" ? f : { ...f, text: redact(f.text, opts) }));
}

/* ---------- ZIP (stored, no compression: small text files, no dependency) ---------- */

let CRC_TABLE: Uint32Array | null = null;
export function crc32(data: Uint8Array): number {
  if (!CRC_TABLE) {
    CRC_TABLE = new Uint32Array(256);
    for (let n = 0; n < 256; n++) {
      let c = n;
      for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
      CRC_TABLE[n] = c >>> 0;
    }
  }
  let crc = 0xffffffff;
  for (const b of data) crc = CRC_TABLE[(crc ^ b) & 0xff]! ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
}

/** A ZIP of the files (method 0 "stored", UTF-8 names). */
export function zip(files: DiagFile[], when = new Date()): Uint8Array {
  const enc = new TextEncoder();
  const dosTime = (when.getHours() << 11) | (when.getMinutes() << 5) | Math.floor(when.getSeconds() / 2);
  const dosDate = ((Math.max(1980, when.getFullYear()) - 1980) << 9) | ((when.getMonth() + 1) << 5) | when.getDate();
  const locals: Uint8Array[] = [];
  const centrals: Uint8Array[] = [];
  let offset = 0;
  for (const f of files) {
    const name = enc.encode(f.name);
    const data = enc.encode(f.text);
    const crc = crc32(data);
    const local = new DataView(new ArrayBuffer(30));
    local.setUint32(0, 0x04034b50, true);
    local.setUint16(4, 20, true);
    local.setUint16(6, 0x0800, true); // UTF-8 names
    local.setUint16(8, 0, true);
    local.setUint16(10, dosTime, true);
    local.setUint16(12, dosDate, true);
    local.setUint32(14, crc, true);
    local.setUint32(18, data.length, true);
    local.setUint32(22, data.length, true);
    local.setUint16(26, name.length, true);
    local.setUint16(28, 0, true);
    const central = new DataView(new ArrayBuffer(46));
    central.setUint32(0, 0x02014b50, true);
    central.setUint16(4, 20, true);
    central.setUint16(6, 20, true);
    central.setUint16(8, 0x0800, true);
    central.setUint16(10, 0, true);
    central.setUint16(12, dosTime, true);
    central.setUint16(14, dosDate, true);
    central.setUint32(16, crc, true);
    central.setUint32(20, data.length, true);
    central.setUint32(24, data.length, true);
    central.setUint16(28, name.length, true);
    central.setUint32(42, offset, true);
    const l = new Uint8Array([...new Uint8Array(local.buffer), ...name, ...data]);
    locals.push(l);
    centrals.push(new Uint8Array([...new Uint8Array(central.buffer), ...name]));
    offset += l.length;
  }
  const cdSize = centrals.reduce((a, c) => a + c.length, 0);
  const end = new DataView(new ArrayBuffer(22));
  end.setUint32(0, 0x06054b50, true);
  end.setUint16(8, files.length, true);
  end.setUint16(10, files.length, true);
  end.setUint32(12, cdSize, true);
  end.setUint32(16, offset, true);
  const parts = [...locals, ...centrals, new Uint8Array(end.buffer)];
  const out = new Uint8Array(parts.reduce((a, p) => a + p.length, 0));
  let p = 0;
  for (const part of parts) {
    out.set(part, p);
    p += part.length;
  }
  return out;
}
