// Step 17 (D-v3-33): the automatic update check, loaded only when it runs so it stays out of the
// start-up bundle. With automatic checks on (off by default): at most one check a day. A found
// update is only announced; installing is always the user's choice.
import { tr } from "../i18n";
import "../i18n/ui/lib_autoUpdateCheck";
import { backend } from "../backend";
import { useSettings } from "../store/settings";
import { useUi } from "../store/ui";

export async function autoUpdateCheck(): Promise<void> {
  const s = useSettings.getState();
  if (!s.updateAutoCheck || Date.now() - s.updateLastCheck < 24 * 3600_000) return;
  // Without an update key the check fails before any request; the caller keeps that quiet.
  s.set("updateLastCheck", Date.now());
  const found = await backend.checkUpdate(s.updateChannel);
  if (found)
    useUi.getState().toast({ tone: "info", title: tr("ui.lib_autoUpdateCheck.updateAvailable", { version: found.version }), body: tr("ui.lib_autoUpdateCheck.updateAvailableBody") });
}
