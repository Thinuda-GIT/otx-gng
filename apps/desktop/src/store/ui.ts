/** Non-persisted UI state: navigation, overlays, toasts and the activity feed. */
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
  gate: Gate;
  setGate: (g: Gate) => void;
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
  gate: OPEN_GATE,
  setGate: (gate) => {
    const was = get().gate.queue;
    set({ gate });
    if (!was || gate.queue) return;
    const { shown, more } = flushHeld(get().held);
    set({ held: [] });
    if (more > 0) get().toast({ tone: "info", title: `${more + shown.length} messages while you played`, body: "The latest are below; all of them are in Recent activity." });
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
    if (routeToast(get().gate, !!t.critical, windowFocused()) === "hold") {
      set((s) => ({ held: [...s.held, t].slice(-HELD_MAX) }));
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
