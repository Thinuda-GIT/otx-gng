/** A picture of the Mini HUD in the chosen style and corner (the real HUD is a native window). */
import { tr } from "../../i18n";
import "../../i18n/ui/pages_settings_hudPreview";
import type { HudCorner } from "../../backend/generated/HudCorner";
import type { HudStyle } from "../../backend/generated/HudStyle";
import { HUD_COLOURS, hudLines, SAMPLE } from "../../lib/hud";

const POS: Record<HudCorner, string> = {
  topLeft: "left-2 top-2",
  topRight: "right-2 top-2",
  bottomLeft: "bottom-2 left-2",
  bottomRight: "bottom-2 right-2",
};

export function HudPreview({ style, corner }: { style: HudStyle; corner: HudCorner }) {
  const c = HUD_COLOURS[style];
  return (
    <figure className="mt-4">
      <div className="relative h-36 overflow-hidden rounded-xl bg-gradient-to-br from-slate-700/60 via-slate-800/60 to-slate-900/70" aria-hidden="true">
        <div className={`absolute ${POS[corner]} rounded-lg px-2 py-1.5 text-[11px] leading-tight opacity-90`} style={{ background: c.bg, fontFamily: tr("ui.pages_settings_hudPreview.segoeUiSystemUiSans") }}>
          {hudLines(style, SAMPLE).map((line, i) => (
            <div key={i} className="whitespace-pre">
              {line.map((s, j) => (
                <span key={j} style={{ color: c[s.role], fontWeight: s.role === "label" ? 400 : 600 }}>
                  {s.text}
                </span>
              ))}
            </div>
          ))}
        </div>
      </div>
      <figcaption className="mt-1 text-[12px] text-t2">{tr("ui.pages_settings_hudPreview.previewWithSampleNumbers")}</figcaption>
    </figure>
  );
}
