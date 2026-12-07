import { describe, expect, it } from "vitest";
import { flushHeld, OPEN_GATE, routeToast } from "./etiquette";

describe("game-time etiquette", () => {
  const busy = { queue: true, reason: "a game is in front" };
  it("holds non-critical messages while the gate is closed", () => {
    expect(routeToast(busy, false, false)).toBe("hold");
    expect(routeToast(OPEN_GATE, false, false)).toBe("show");
  });
  it("critical messages and feedback in the focused window are shown at once", () => {
    expect(routeToast(busy, true, false)).toBe("show");
    expect(routeToast(busy, false, true)).toBe("show");
  });
  it("shows the last few held messages and sums up the rest", () => {
    const held = ["a", "b", "c", "d", "e"].map((title) => ({ title }));
    expect(flushHeld(held)).toEqual({ shown: [{ title: "c" }, { title: "d" }, { title: "e" }], more: 2 });
    expect(flushHeld([])).toEqual({ shown: [], more: 0 });
  });
});

describe("toast queue in the UI store", () => {
  it("holds messages while playing and shows them once the gate is open and the window is seen", async () => {
    const { useUi } = await import("../store/ui");
    let seen = false;
    useUi.setState({ isSeen: () => seen, toasts: [], held: [], heldCount: 0, activity: [] });
    const ui = useUi.getState();
    ui.setGate({ queue: true, reason: "a game session is running" });
    ui.toast({ tone: "info", title: "Session saved" });
    ui.toast({ tone: "error", title: "Boost was reverted after an error", critical: true });
    expect(useUi.getState().toasts.map((t) => t.title)).toEqual(["Boost was reverted after an error"]);
    expect(useUi.getState().held.map((t) => t.title)).toEqual(["Session saved"]);
    expect(useUi.getState().activity.map((a) => a.text)).toContain("Session saved");
    // The game closed but the window is behind: still held.
    useUi.getState().setGate(OPEN_GATE);
    expect(useUi.getState().held.length).toBe(1);
    // The user comes back to the window.
    seen = true;
    useUi.getState().flushHeld();
    expect(useUi.getState().held).toEqual([]);
    expect(useUi.getState().toasts.map((t) => t.title)).toContain("Session saved");
  });
  it("counts every held message, beyond the ones it keeps", async () => {
    const { useUi } = await import("../store/ui");
    useUi.setState({ isSeen: () => false, toasts: [], held: [], heldCount: 0 });
    useUi.getState().setGate({ queue: true, reason: "x" });
    for (let i = 0; i < 25; i++) useUi.getState().toast({ tone: "info", title: `m${i}` });
    expect(useUi.getState().held.length).toBe(20);
    useUi.setState({ isSeen: () => true });
    useUi.getState().setGate(OPEN_GATE);
    expect(useUi.getState().toasts.map((t) => t.title)).toContain("25 messages while you played");
  });
});

describe("settings v3 migration", () => {
  it("moves the old restart default, keeps custom combos and leaves hotkeys off", async () => {
    const { migrateSettings, sanitizeImport } = await import("../store/settings");
    const old = migrateSettings({ restartShortcut: "Shift+Ctrl+Q", restoreShortcut: "Ctrl+Alt+F9" }, 2);
    expect(old.restartShortcut).toBe("Shift+Ctrl+Alt+Q");
    expect(old.restoreShortcut).toBe("Ctrl+Alt+F9");
    expect([old.restartShortcutOn, old.restoreShortcutOn, old.hudShortcutOn]).toEqual([false, false, false]);
    expect(migrateSettings({ restartShortcut: "Shift+Ctrl+Q" }, 3).restartShortcut).toBe("Shift+Ctrl+Q");
    expect(sanitizeImport({ restartShortcut: "Shift+Ctrl+Q" }).restartShortcut).toBe("Shift+Ctrl+Alt+Q");
  });
});
