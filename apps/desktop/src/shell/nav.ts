import {
  Activity,
  BarChart3,
  Gauge,
  Globe2,
  History,
  Home,
  Library,
  Network,
  Rocket,
  Settings,
  Split,
  Stethoscope,
  Timer,
  Waypoints,
  type LucideIcon,
} from "lucide-react";
import type { PageId } from "../store/ui";

export interface NavItem {
  id: PageId;
  icon: LucideIcon;
  isNew?: boolean;
}

export type NavGroupId = "play" | "optimize" | "monitor" | "networkTools" | "system";

export interface NavGroup {
  id: NavGroupId;
  items: NavItem[];
}

/** Sidebar groups (MASTER_PROMPT Step 3). PC Checkup joined OPTIMIZE in Step 7. */
export const NAV_GROUPS: NavGroup[] = [
  { id: "play", items: [{ id: "home", icon: Home }, { id: "library", icon: Library }, { id: "sessions", icon: History, isNew: true }] },
  { id: "optimize", items: [{ id: "checkup", icon: Stethoscope, isNew: true }, { id: "boost", icon: Rocket }, { id: "benchmark", icon: Timer }] },
  { id: "monitor", items: [{ id: "usage", icon: Activity }, { id: "network", icon: Network }] },
  {
    id: "networkTools",
    items: [
      { id: "shaper", icon: Gauge },
      { id: "connections", icon: Waypoints },
      { id: "multi", icon: Split },
      { id: "community", icon: Globe2 },
    ],
  },
  { id: "system", items: [{ id: "settings", icon: Settings }] },
];

export const NAV: NavItem[] = NAV_GROUPS.flatMap((g) => g.items);

export const PAGE_ICON: Record<PageId, LucideIcon> = {
  ...(Object.fromEntries(NAV.map((n) => [n.id, n.icon])) as Record<PageId, LucideIcon>),
  benchmark: BarChart3,
};
