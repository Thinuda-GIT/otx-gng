/** Floating glass sidebar, collapsible to icons, with collapsible groups (PLAY, OPTIMIZE, MONITOR,
 *  NETWORK TOOLS, SYSTEM). Neon OTX.GNG wordmark, active item = red-tinted capsule with a neon edge
 *  bar, and the creator player card (Thinuda) at the bottom. */
import { tr } from "../i18n";
import "../i18n/ui/shell_sidebar";
import { motion } from "motion/react";
import { ChevronDown } from "lucide-react";
import { useTranslation } from "react-i18next";
import { fastTransition, Glass, GlassBadge } from "../design-system";
import { useUi } from "../store/ui";
import { NAV_GROUPS } from "./nav";

export const SIDEBAR_W = { open: 256, collapsed: 76 };
export const APP_VERSION = "0.3.1";

export function Sidebar() {
  const { t } = useTranslation();
  const page = useUi((s) => s.page);
  const go = useUi((s) => s.go);
  const collapsed = useUi((s) => s.sidebarCollapsed);
  const closedGroups = useUi((s) => s.closedGroups);
  const toggleGroup = useUi((s) => s.toggleGroup);

  return (
    <motion.nav
      aria-label={tr("ui.shell_sidebar.main")}
      className="absolute bottom-4 left-4 top-4 z-50"
      animate={{ width: collapsed ? SIDEBAR_W.collapsed : SIDEBAR_W.open }}
      transition={fastTransition}
    >
      <Glass variant="shell" className="flex h-full flex-col overflow-hidden px-3 pb-4 pt-5" radius={24}>
        {/* Logo + wordmark (drag region so the window can be moved from here too) */}
        <div className="mb-4 flex h-10 shrink-0 items-center gap-3 px-1.5" data-tauri-drag-region>
          <img src="/logo.svg" alt="" className="brand-logo h-9 w-9 shrink-0" draggable={false} />
          {!collapsed && (
            <div className="min-w-0 leading-tight" data-tauri-drag-region>
              <div className="font-display neon-text text-[19px]">OTX.GNG</div>
              <div className="brand-by mt-1 truncate">
                {t("brand.builtBy")} <b>{t("brand.author")}</b>
              </div>
            </div>
          )}
        </div>

        <div className="-mx-1 flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto px-1">
          {NAV_GROUPS.map((group) => {
            const shut = !collapsed && closedGroups.includes(group.id);
            const groupLabel = t(`nav.groups.${group.id}`);
            return (
              <div key={group.id} role="group" aria-label={groupLabel}>
                {collapsed ? (
                  <div className="mx-3 my-1 h-px bg-white/[0.08]" aria-hidden />
                ) : (
                  <button
                    type="button"
                    onClick={() => toggleGroup(group.id)}
                    aria-expanded={!shut}
                    className="flex h-7 w-full items-center gap-1.5 rounded-[8px] px-3.5 text-[11px] font-semibold uppercase tracking-[0.16em] text-t2 hover:text-t1"
                  >
                    <span className="flex-1 text-left">{groupLabel}</span>
                    <ChevronDown size={13} className={`transition-transform ${shut ? "-rotate-90" : ""}`} aria-hidden />
                  </button>
                )}
                {!shut && (
                  <ul className="flex flex-col gap-0.5">
                    {group.items.map((item) => {
                      const active = item.id === page;
                      const Icon = item.icon;
                      const name = t(`nav.${item.id}`);
                      return (
                        <li key={item.id}>
                          <button
                            type="button"
                            onClick={() => go(item.id)}
                            aria-current={active ? "page" : undefined}
                            aria-label={collapsed ? name : undefined}
                            title={collapsed ? name : undefined}
                            className={[
                              "relative flex h-9 w-full items-center gap-3 rounded-[12px] px-3.5 text-left text-[14px] font-medium transition-colors",
                              active ? "text-white" : "text-t2 hover:bg-white/[0.06] hover:text-t1",
                            ].join(" ")}
                          >
                            {active && <motion.span layoutId="nav-bar" transition={fastTransition} className="nav-bar z-[2]" aria-hidden />}
                            {active && (
                              <motion.span
                                layoutId="nav-active"
                                transition={fastTransition}
                                className="glass glass--tinted absolute inset-0"
                                style={{ ["--tint" as string]: "var(--rgb-red)", ["--radius" as string]: "12px", boxShadow: "0 0 24px -6px rgb(var(--rgb-red) / .7), inset 0 1px 0 rgb(255 255 255 / .25)" }}
                                aria-hidden
                              />
                            )}
                            <Icon size={18} className="relative z-[1] shrink-0" aria-hidden />
                            {!collapsed && (
                              <span className="relative z-[1] flex-1 truncate" title={name}>
                                {name}
                              </span>
                            )}
                            {!collapsed && item.isNew && (
                              <span className="relative z-[1]">
                                <GlassBadge tone="new">{t("nav.new")}</GlassBadge>
                              </span>
                            )}
                          </button>
                        </li>
                      );
                    })}
                  </ul>
                )}
              </div>
            );
          })}
        </div>

        {/* Creator player card */}
        <div className={`player-card mt-3 flex shrink-0 items-center gap-3 ${collapsed ? "justify-center" : ""}`} title={collapsed ? `${t("brand.author")} · v${APP_VERSION}` : undefined}>
          <div className="player-avatar" aria-hidden>
            {t("brand.author").charAt(0)}
          </div>
          {!collapsed && (
            <div className="relative min-w-0 flex-1 leading-tight">
              <div className="flex items-center gap-2">
                <span className="font-display truncate text-[13px] text-t1">{t("brand.author")}</span>
                <span className="player-online" aria-hidden />
              </div>
              <div className="num mt-0.5 text-[11px] text-t2">
                {t("brand.creator")} · v{APP_VERSION}
              </div>
            </div>
          )}
        </div>
      </Glass>
    </motion.nav>
  );
}
