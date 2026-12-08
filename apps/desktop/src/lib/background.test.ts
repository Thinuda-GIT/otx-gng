import { describe, expect, it } from "vitest";
import { choose, closeStep, treatmentOf } from "./background";

describe("background apps (Step 8.5)", () => {
  const lists = { keep: ["OBS64.exe"], close: [{ exe: "Spotify.exe", force: true, relaunch: true }], calm: ["OneDrive.exe", "spotify.exe"] };

  it("protected wins, then keep, close, calm", () => {
    expect(treatmentOf("Discord.exe", { ...lists, protected: true })).toBe("protected");
    expect(treatmentOf("obs64.exe", { ...lists, protected: false })).toBe("keep");
    expect(treatmentOf("SPOTIFY.EXE", { ...lists, protected: false })).toBe("close");
    expect(treatmentOf("onedrive.exe", { ...lists, protected: false })).toBe("calm");
    expect(treatmentOf("x.exe", { ...lists, protected: false })).toBe("leave");
  });

  it("an app is in one list at most, and a close rule keeps its options", () => {
    const a = choose("spotify.exe", "keep", lists);
    expect(a.keep).toEqual(["OBS64.exe", "spotify.exe"]);
    expect(a.close).toEqual([]);
    expect(a.calm).toEqual(["OneDrive.exe"]);
    const b = choose("Spotify.exe", "close", lists);
    expect(b.close).toEqual([{ exe: "Spotify.exe", force: true, relaunch: true }]);
    const c = choose("OneDrive.exe", "close", lists);
    expect(c.close.at(-1)).toEqual({ exe: "OneDrive.exe", force: false, relaunch: false });
    expect(choose("OneDrive.exe", "leave", lists).calm).toEqual(["spotify.exe"]);
  });

  it("reports what closed and what was left running", () => {
    const s = closeStep(
      [
        { exe: "Spotify.exe", closed: true, forced: false, note: "Closed" },
        { exe: "Teams.exe", closed: true, forced: true, note: "Ended" },
        { exe: "Word.exe", closed: false, forced: false, note: "Left running: it didn't close within 10 s" },
        { exe: "Zoom.exe", closed: false, forced: false, note: "Not running" },
      ],
      false,
    );
    expect(s.status).toBe("done");
    expect(s.detail).toBe("Closed Spotify.exe, Teams.exe (ended); Word.exe: Left running: it didn't close within 10 s");
    expect(closeStep([{ exe: "Zoom.exe", closed: false, forced: false, note: "Not running" }], true).status).toBe("skipped");
  });
});
