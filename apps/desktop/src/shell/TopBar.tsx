/** Floating glass top bar: collapse, search (opens the command palette), status chips (Core, Dry run,
 *  game, Boost timer), Revert everything (always reachable, with confirmation), help and the bell. */
import { tr } from "../i18n";
import "../i18n/ui/shell_topBar";
import { AnimatePresence, motion } from "motion/react";
import { Bell, CircleHelp, Cpu, Eye, FlaskConical, Gamepad2, PanelLeftClose, PanelLeftOpen, Rocket, RotateCcw, Search } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { backend, isPreviewData } from "../backend";
import { ConfirmDialog, fastTransition, Glass, GlassBadge } from "../design-system";
import { revertEverything } from "../lib/actions";
import { timeAgo } from "../lib/format";
import { useLive } from "../store/live";
import { useSettings } from "../store/settings";
import { useUi } from "../store/ui";
import { coreLabel } from "./CoreBadge";
import { WindowControls } from "./TitleBar";

/** "12:05" style elapsed time for the Boost chip. */
export function elapsed(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = String(s % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${sec}` : `${m}:${sec}`;
}

function BoostChip({ since }: { since: number }) {
  const { t } = useTranslation();
  const paused = useLive((s) => s.paused);
  const [now, setNow] = useState(() => Date.now());
  // Ticks once a second, and not at all while the window is hidden or a game has focus.
  useEffect(() => {
    if (paused) return;
    const h = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(h);
  }, [paused]);
  return (
    <span title={t("top.boostTitle")}>
      <GlassBadge tone="ok">
        <Rocket size={12} aria-hidden /> <span className="tabular">{t("top.boostActive", { time: elapsed(now - since) })}</span>
      </GlassBadge>
    </span>
  );
}

export function TopBar({ left }: { left: number }) {
  const { t } = useTranslation();
  const collapsed = useUi((s) => s.sidebarCollapsed);
  const toggle = useUi((s) => s.toggleSidebar);
  const setPalette = useUi((s) => s.setPalette);
  const unread = useUi((s) => s.unread);
  const activity = useUi((s) => s.activity);
  const markRead = useUi((s) => s.markRead);
  const go = useUi((s) => s.go);
  const dryRun = useSettings((s) => s.dryRun);
  const core = useLive((s) => s.core);
  const game = useLive((s) => s.runningGame);
  const boostSince = useLive((s) => s.boostSince);
  const [bellOpen, setBellOpen] = useState(false);
  const [revert, setRevert] = useState<string[] | null>(null);
  const coreState = coreLabel(core);

  const askRevert = () => {
    void backend
      .getChanges()
      .then((c) => setRevert(c.map((x) => `${x.title} — ${x.detail}`)))
      .catch(() => setRevert([]));
  };

  const iconBtn = "relative inline-flex h-10 w-10 items-center justify-center rounded-[12px] text-t2 transition-colors hover:bg-white/[0.08] hover:text-t1";

  return (
    <motion.header className="absolute right-4 top-4 z-50" animate={{ left }} transition={fastTransition}>
      <Glass variant="shell" className="flex h-[60px] items-center gap-2 px-3" radius={20} data-tauri-drag-region>
        <button type="button" className={iconBtn} onClick={toggle} aria-label={collapsed ? t("top.expand") : t("top.collapse")}>
          {collapsed ? <PanelLeftOpen size={19} aria-hidden /> : <PanelLeftClose size={19} aria-hidden />}
        </button>

        <button
          type="button"
          onClick={() => setPalette(true)}
          aria-keyshortcuts="Control+K"
          className="flex h-10 w-[320px] min-w-[120px] shrink items-center gap-2.5 rounded-[12px] bg-white/[0.05] px-3.5 text-left text-t2 shadow-[inset_0_0_0_1px_rgb(255_255_255/0.08)] transition-colors hover:bg-white/[0.08]"
        >
          <Search size={16} aria-hidden />
          <span className="flex-1 truncate">{t("top.search")}</span>
          <span className="kbd">{tr("ui.shell_topBar.ctrlK")}</span>
        </button>

        <div className="min-w-2 flex-1" data-tauri-drag-region />

        <button type="button" title={`${t("top.coreTitle")}${core?.message ? ` — ${core.message}` : ""}`} onClick={() => go("settings", "core")}>
          <GlassBadge tone={coreState.tone}>
            <Cpu size={12} aria-hidden /> {coreState.tone === "ok" ? t("top.coreConnected") : tr("ui.shell_topBar.core", { text: coreState.text })}
          </GlassBadge>
        </button>

        {game && (
          <span title={t("top.gameTitle")}>
            <GlassBadge tone="info">
              <Gamepad2 size={12} aria-hidden /> <span className="max-w-[140px] truncate">{t("top.game", { name: game.exe })}</span>
            </GlassBadge>
          </span>
        )}
        {boostSince !== null && <BoostChip since={boostSince} />}

        {isPreviewData && (
          <span title={t("top.previewTitle")}>
            <GlassBadge tone="warn">
              <Eye size={12} aria-hidden /> {t("top.preview")}
            </GlassBadge>
          </span>
        )}

        {dryRun && (
          <button type="button" title={t("top.dryRunTitle")} onClick={() => go("boost")}>
            <GlassBadge tone="warn">
              <FlaskConical size={12} aria-hidden /> {t("top.dryRun")}
            </GlassBadge>
          </button>
        )}

        <button
          type="button"
          onClick={askRevert}
          title={t("top.revertTitle")}
          className="inline-flex h-10 shrink-0 items-center gap-2 rounded-[12px] px-3 text-[13px] font-medium text-t1 shadow-[inset_0_0_0_1px_rgb(var(--rgb-danger)/0.45)] transition-colors hover:bg-[rgb(var(--rgb-danger)/0.14)]"
        >
          <RotateCcw size={16} aria-hidden />
          <span className="hidden xl:inline">{t("top.revertAll")}</span>
          <span className="sr-only xl:hidden">{t("top.revertAll")}</span>
        </button>

        <button type="button" className={iconBtn} aria-label={t("top.help")} title={t("top.help")} onClick={() => go("settings", "about")}>
          <CircleHelp size={19} aria-hidden />
        </button>
        <div className="relative">
          <button
            type="button"
            className={iconBtn}
            aria-label={`${t("top.notifications")}${unread ? `, ${unread} unread` : ""}`}
            aria-expanded={bellOpen}
            onClick={() => {
              setBellOpen((o) => !o);
              markRead();
            }}
          >
            <Bell size={19} aria-hidden />
            {unread > 0 && (
              <span aria-hidden className="num absolute right-1 top-1 inline-flex h-[18px] min-w-[18px] items-center justify-center rounded-full bg-[var(--accent-red)] px-1 text-[11px] font-bold text-white shadow-[0_0_10px_rgb(var(--rgb-red)/0.8)]">
                {unread > 9 ? "9+" : unread}
              </span>
            )}
          </button>
          <AnimatePresence>
            {bellOpen && (
              <motion.div
                initial={{ opacity: 0, y: -8, scale: 0.97 }}
                animate={{ opacity: 1, y: 0, scale: 1 }}
                exit={{ opacity: 0, y: -6 }}
                transition={fastTransition}
                className="glass glass--thick absolute right-0 top-12 w-80 p-2"
                style={{ ["--radius" as string]: "18px" }}
                onMouseLeave={() => setBellOpen(false)}
              >
                {activity.length === 0 ? (
                  <div className="p-4 text-t2">{t("top.noNotifications")}</div>
                ) : (
                  <ul className="max-h-80 overflow-y-auto">
                    {activity.slice(0, 12).map((a) => (
                      <li key={a.id} className="rounded-[12px] px-3 py-2 hover:bg-white/[0.06]">
                        <div className="text-t1">{a.text}</div>
                        <div className="text-[12px] text-t2">{timeAgo(a.at)}</div>
                      </li>
                    ))}
                  </ul>
                )}
              </motion.div>
            )}
          </AnimatePresence>
        </div>
        <WindowControls />
      </Glass>
      <ConfirmDialog
        open={revert !== null}
        title={t("top.revertConfirmTitle")}
        intro={revert && revert.length > 0 ? t("top.revertIntro") : t("top.revertNothing")}
        changes={revert ?? []}
        changesTitle={t("top.revertList")}
        confirmLabel={t("top.revertAll")}
        destructive
        onCancel={() => setRevert(null)}
        onConfirm={() => {
          setRevert(null);
          void revertEverything();
        }}
      />
    </motion.header>
  );
}
