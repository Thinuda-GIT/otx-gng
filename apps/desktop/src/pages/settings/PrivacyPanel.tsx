import { tr } from "../../i18n";
import "../../i18n/ui/pages_settings_privacyPanel";
import { useEffect } from "react";
import { backend } from "../../backend";
import { Panel } from "../../components/ui";
import { GlassBadge, GlassToggle } from "../../design-system";
import { NETWORK_REQUESTS } from "../../lib/privacy";
import { useSettings } from "../../store/settings";

/** Settings → Privacy (Step 16): every request, who gets it, when, and its switch if optional. */
export function PrivacyPanel() {
  const s = useSettings();
  const crash = s.crashReports;
  useEffect(() => void backend.setCrashReports(crash).catch(() => undefined), [crash]);
  return (
    <Panel title={tr("ui.pages_settings_privacyPanel.title")} help={tr("ui.pages_settings_privacyPanel.help")}>
      <p className="mb-3 text-[13px] text-t2">{tr("ui.pages_settings_privacyPanel.noTelemetry")}</p>
      <ul className="divide-y divide-white/[0.06]" aria-label={tr("ui.pages_settings_privacyPanel.title")}>
        {NETWORK_REQUESTS.map((r) => {
          const name = tr(`ui.pages_settings_privacyPanel.${r.id}`);
          const on = r.setting ? (s[r.setting] as boolean) : null;
          return (
            <li key={r.id} className="flex items-start gap-3 py-2.5">
              <div className="min-w-0 flex-1">
                <div className="flex flex-wrap items-center gap-2 text-t1">
                  {name}
                  <GlassBadge tone={r.when === "auto" ? "warn" : "neutral"}>{tr(`ui.pages_settings_privacyPanel.${r.when}`)}</GlassBadge>
                </div>
                <div className="text-[12px] text-t2">{tr(`ui.pages_settings_privacyPanel.${r.id}Detail`)}</div>
                {r.host !== "-" && <div className="num text-[12px] text-t2">{r.host}</div>}
              </div>
              {r.setting && on !== null && (
                <GlassToggle label={tr("ui.pages_settings_privacyPanel.allow", { name })} checked={on} onChange={(v) => s.set(r.setting!, v as never)} />
              )}
            </li>
          );
        })}
      </ul>
    </Panel>
  );
}
