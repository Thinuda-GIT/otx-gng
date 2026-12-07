import { describe, expect, it } from "vitest";
import { buildDiagnostics, crc32, isPublicV4, redact, scrubSecrets, zip } from "./diagnostics";

const opts = { userName: "Thinuda", computerName: "GAMING-RIG", hidePublicIps: true };

describe("diagnostics redaction (Step 16)", () => {
  it("replaces profile folders in every slash style, but not shared profiles", () => {
    expect(redact(String.raw`C:\Users\alice\AppData\Local\x.log`, opts)).toBe(String.raw`C:\Users\<user>\AppData\Local\x.log`);
    expect(redact(String.raw`"C:\\Users\\alice\\Downloads"`, opts)).toBe(String.raw`"C:\\Users\\<user>\\Downloads"`);
    expect(redact("d:/users/Bob Smith/x", opts)).toBe("d:/users/<user>/x");
    expect(redact(String.raw`C:\Users\Public\Desktop`, opts)).toBe(String.raw`C:\Users\Public\Desktop`);
    // Review fixes: a spaced name at the end, UNC paths, SIDs.
    expect(redact(String.raw`path C:\Users\Joe Bloggs`, { ...opts, userName: "joe" })).toBe(String.raw`path C:\Users\<user>`);
    expect(redact(String.raw`\\pc\c$\Users\alice\x`, opts)).toBe(String.raw`\\pc\c$\Users\<user>\x`);
    expect(redact("user = S-1-5-21-1004336348-1177238915-682003330-1001 ok", opts)).toBe("user = <sid> ok");
  });

  it("removes an address at the end of a sentence", () => {
    expect(redact("Connected to 8.8.4.4.", opts)).toBe("Connected to <public-ip>.");
  });

  it("replaces the user and PC names as whole words, any case", () => {
    expect(redact("signed in as thinuda on gaming-rig", opts)).toBe("signed in as <user> on <pc>");
    expect(redact("Thinudas", opts)).toBe("Thinudas"); // not a whole word
    expect(redact("x", { ...opts, userName: "a" })).toBe("x"); // too short to replace safely
  });

  it("removes public IPv4 and IPv6 addresses by default, keeps private ones and times", () => {
    const t = "game 162.249.72.1:7000 router 192.168.1.1 dns 8.8.8.8 v6 2a00:1450:4001:82a::200e ll fe80::1 at 21:05:36 ver 10.0.26300.1";
    expect(redact(t, opts)).toBe("game <public-ip>:7000 router 192.168.1.1 dns <public-ip> v6 <public-ip> ll fe80::1 at 21:05:36 ver 10.0.26300.1");
    expect(redact(t, { ...opts, hidePublicIps: false })).toBe(t);
  });

  it("knows the special IPv4 ranges", () => {
    for (const ip of ["10.0.0.1", "100.64.0.1", "127.0.0.1", "169.254.1.1", "172.20.0.1", "192.0.2.1", "198.18.0.1", "224.0.0.1", "255.255.255.255", "300.1.1.1"])
      expect(isPublicV4(ip), ip).toBe(false);
    for (const ip of ["1.1.1.1", "100.128.0.1", "172.32.0.1"]) expect(isPublicV4(ip), ip).toBe(true);
  });

  it("removes tokens, passwords and keys from settings", () => {
    expect(scrubSecrets({ relays: [{ address: "r.example.org:1", token: "s3cret", clientId: "1a" }], apiKey: "k", theme: "dark" })).toEqual({
      relays: [{ address: "r.example.org:1", token: "<removed>", clientId: "1a" }],
      apiKey: "<removed>",
      theme: "dark",
    });
  });

  it("builds redacted files with no secret left anywhere", () => {
    const files = buildDiagnostics(
      {
        appVersion: "0.3.0",
        coreVersion: "0.3.0",
        windowsBuild: "26300",
        hardware: { cpu: "x", host: "GAMING-RIG" },
        coreLog: [String.raw`opened C:\Users\Thinuda\game.exe from 162.249.72.1`],
        coreLogNote: null,
        journal: [],
        settings: { relays: [{ token: "tok-123456789012345" }] },
        checkup: null,
        activity: ["Boost applied for Valorant"],
        createdAt: new Date(0),
      },
      opts,
    );
    const all = files.map((f) => f.text).join("\n");
    for (const secret of ["Thinuda", "GAMING-RIG", "162.249.72.1", "tok-123456789012345"]) expect(all).not.toContain(secret);
    expect(files.map((f) => f.name)).toEqual(["README.txt", "versions.json", "hardware.json", "core-log.txt", "journal.json", "settings.json", "pc-checkup.json", "recent-activity.txt"]);
  });
});

describe("zip writer", () => {
  it("computes the standard CRC-32", () => {
    expect(crc32(new TextEncoder().encode("123456789"))).toBe(0xcbf43926);
  });

  it("writes a valid stored ZIP with a central directory", () => {
    const z = zip([{ name: "a.txt", text: "hello" }, { name: "b.json", text: "{}" }], new Date(2026, 11, 7, 12, 0, 0));
    const v = new DataView(z.buffer);
    expect(v.getUint32(0, true)).toBe(0x04034b50);
    const end = z.length - 22;
    expect(v.getUint32(end, true)).toBe(0x06054b50);
    expect(v.getUint16(end + 10, true)).toBe(2);
    const cdOffset = v.getUint32(end + 16, true);
    expect(v.getUint32(cdOffset, true)).toBe(0x02014b50);
    expect(new TextDecoder().decode(z.slice(30 + 5, 30 + 10))).toBe("hello");
  });
});
