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
  it("holds messages while playing and shows them when the session ends", async () => {
    const { useUi } = await import("../store/ui");
    const ui = useUi.getState();
    ui.setGate({ queue: true, reason: "a game session is running" });
    ui.toast({ tone: "info", title: "Session saved" });
    ui.toast({ tone: "error", title: "Boost was reverted after an error", critical: true });
    expect(useUi.getState().toasts.map((t) => t.title)).toEqual(["Boost was reverted after an error"]);
    expect(useUi.getState().held.map((t) => t.title)).toEqual(["Session saved"]);
    useUi.getState().setGate(OPEN_GATE);
    expect(useUi.getState().held).toEqual([]);
    expect(useUi.getState().toasts.map((t) => t.title)).toContain("Session saved");
  });
});
