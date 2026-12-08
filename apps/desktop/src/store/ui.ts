/** Non-persisted UI state: navigation, overlays, toasts and the activity feed. */
import { tr } from "../i18n";
import "../i18n/ui/store_ui";
import { useSettings } from "./settings";
import { create } from "zustand";
import { flushHeld, HELD_MAX, OPEN_GATE, routeToast, type Gate } from "../lib/etiquette";

export type PageId =
  | "home"
  | "connections"
  | "library"
  | "community"
  | "network"
  | "usage"
  | "boost"
  | "multi"
  | "shaper"
  | "settings"
  | "benchmark"
  | "sessions"
  | "checkup";

export interface Toast {
  id: number;
  tone: "ok" | "warn" | "error" | "info";
  title: string;
  body?: string;
  /** Shown even while the user plays (Step 14), e.g. "Boost was reverted after an error". */
  critical?: boolean;
}

export interface Activity {
  id: number;
  at: number;
  text: string;
}

interface UiStore {
  page: PageId;
  subTab: Record<string, string>;
  sidebarCollapsed: boolean;
  /** Sidebar groups the user folded. */
  closedGroups: string[];
  toggleGroup: (id: string) => void;
  paletteOpen: boolean;
  toasts: Toast[];
  /** Step 14: messages held while the user plays, shown when the session ends. */
  held: Omit<Toast, "id">[];
  /** How many were held since the last flush (the list keeps only the newest). */
  heldCount: number;
  gate: Gate;
  setGate: (g: Gate) => void;
  /** Shows held messages once the gate is open and the user is looking at the window. */
  flushHeld: () => void;
  /** Whether the user is looking at OTX.GNG's window (replaceable in tests). */
  isSeen: () => boolean;
  /** Hotkeys Windows refused (already used by another app), by accelerator. */
  shortcutFailures: string[];
  setShortcutFailures: (f: string[]) => void;
  activity: Activity[];
  unread: number;
  go: (page: PageId, tab?: string) => void;
  setSubTab: (page: PageId, tab: string) => void;
  toggleSidebar: () => void;
  setPalette: (open: boolean) => void;
  toast: (t: Omit<Toast, "id">) => void;
  dismissToast: (id: number) => void;
  logActivity: (text: string) => void;
  markRead: () => void;
}

let seq = 0;

const windowFocused = () => typeof document !== "undefined" && document.hasFocus();

export const useUi = create<UiStore>()((set, get) => ({
  page: "home",
  subTab: {},
  sidebarCollapsed: false,
  closedGroups: [],
  toggleGroup: (id) => set((s) => ({ closedGroups: s.closedGroups.includes(id) ? s.closedGroups.filter((g) => g !== id) : [...s.closedGroups, id] })),
  paletteOpen: false,
  toasts: [],
  held: [],
  heldCount: 0,
  gate: OPEN_GATE,
  isSeen: windowFocused,
  setGate: (gate) => {
    set({ gate });
    get().flushHeld();
  },
  flushHeld: () => {
    const s = get();
    if (s.gate.queue || s.held.length === 0 || !s.isSeen()) return;
    const { shown } = flushHeld(s.held);
    const more = s.heldCount - shown.length;
    set({ held: [], heldCount: 0 });
    if (more > 0) get().toast({ tone: "info", title: tr("ui.store_ui.heldTitle", { count: s.heldCount }), body: tr("ui.store_ui.heldBody") });
    shown.forEach((t) => get().toast(t));
  },
  shortcutFailures: [],
  setShortcutFailures: (shortcutFailures) => set({ shortcutFailures }),
  activity: [],
  unread: 0,
  go: (page, tab) => set((s) => ({ page, subTab: tab ? { ...s.subTab, [page]: tab } : s.subTab })),
  setSubTab: (page, tab) => set((s) => ({ subTab: { ...s.subTab, [page]: tab } })),
  toggleSidebar: () => set((s) => ({ sidebarCollapsed: !s.sidebarCollapsed })),
  setPalette: (paletteOpen) => set({ paletteOpen }),
  toast: (t) => {
    const gate = useSettings.getState().holdToastsInGame ? get().gate : OPEN_GATE;
    if (routeToast(gate, !!t.critical, get().isSeen()) === "hold") {
      set((s) => ({ held: [...s.held, t].slice(-HELD_MAX), heldCount: s.heldCount + 1 }));
      get().logActivity(t.title); // every held message stays in Recent activity
      return;
    }
    const id = ++seq;
    set((s) => ({ toasts: [...s.toasts.slice(-3), { ...t, id }] }));
    setTimeout(() => set((s) => ({ toasts: s.toasts.filter((x) => x.id !== id) })), 5200);
  },
  dismissToast: (id) => set((s) => ({ toasts: s.toasts.filter((x) => x.id !== id) })),
  logActivity: (text) =>
    set((s) => ({ activity: [{ id: ++seq, at: Date.now(), text }, ...s.activity].slice(0, 50), unread: s.unread + 1 })),
  markRead: () => set({ unread: 0 }),
}));
