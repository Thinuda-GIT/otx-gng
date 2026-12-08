/** Temperatures, clocks and fans (MASTER_PROMPT Step 9): GPU values the driver reports, CPU clocks
 *  and throttling from Windows' performance counters. No drivers; a missing value says so. */
import { tr } from "../i18n";
import "../i18n/ui/components_sensorsPanel";
import { useEffect, useState } from "react";
import { backend } from "../backend";
import type { Sensors } from "../backend/generated/Sensors";
import type { GpuSensors } from "../backend/generated/GpuSensors";
import { Panel } from "./ui";
import { GlassToggle } from "../design-system";
import { useSettings } from "../store/settings";

const NR = tr("ui.components_sensorsPanel.notReportedByYourGpu");
const n0 = (v: number) => Math.round(v).toLocaleString();

function Row({ label, value, hint }: { label: string; value: string | null; hint?: string }) {
  return (
    <div className="flex items-baseline justify-between gap-4 py-1.5">
      <dt className="text-t2">{label}</dt>
      <dd className={value ? "num text-right text-t1" : "text-right text-[12px] text-t2"} title={hint}>
        {value ?? NR}
      </dd>
    </div>
  );
}

function Gpu({ g }: { g: GpuSensors }) {
  const temp = g.temperatureC == null ? null : `${g.temperatureC.toFixed(0)} °C${g.temperatureMaxC ? ` (max ${g.temperatureMaxC.toFixed(0)} °C)` : ""}`;
  const fan = g.fanRpm == null ? null : g.fanRpm === 0 ? "0 RPM (fan stopped)" : `${n0(g.fanRpm)} RPM${g.fanMaxRpm ? ` of ${n0(g.fanMaxRpm)}` : ""}`;
  const clock = (v: number | null, max: number | null) => (v == null ? null : `${n0(v)} MHz${max ? ` of ${n0(max)}` : ""}`);
  return (
    <div>
      <h3 className="mb-1 font-medium text-t1">{g.name || tr("ui.components_sensorsPanel.graphicsCard")}</h3>
      <dl className="divide-y divide-white/[0.06] text-[13px]">
        <Row label={tr("ui.components_sensorsPanel.temperature")} value={temp} />
        <Row label={tr("ui.components_sensorsPanel.fan")} value={fan} />
        <Row label={tr("ui.components_sensorsPanel.power")} value={g.powerPct == null ? null : `${g.powerPct.toFixed(0)} % of its limit`} />
        <Row label={tr("ui.components_sensorsPanel.engineClock")} value={clock(g.engineClockMhz, g.engineMaxMhz)} hint={tr("ui.components_sensorsPanel.anIdleGpuOftenReports")} />
        <Row label={tr("ui.components_sensorsPanel.memoryClock")} value={clock(g.memoryClockMhz, g.memoryMaxMhz)} />
      </dl>
    </div>
  );
}

export function SensorsPanel({ active }: { active: boolean }) {
  const [s, setS] = useState<Sensors | null>(null);
  const [error, setError] = useState<string | null>(null);
  const bridgeOn = useSettings((x) => x.sensorBridge);
  const port = useSettings((x) => x.sensorBridgePort);
  const set = useSettings((x) => x.set);

  useEffect(() => {
    if (!active) return;
    let alive = true;
    const read = () =>
      void backend
        .getSensors(bridgeOn ? port : null)
        .then((v) => alive && (setS(v), setError(null)))
        .catch((e: unknown) => alive && setError(String(e)));
    read();
    const t = setInterval(read, 2000);
    return () => {
      alive = false;
      clearInterval(t);
    };
  }, [active, bridgeOn, port]);

  if (!active) return null;
  const cpu = s?.cpu;
  const cores = cpu?.perCoreMhz ?? [];
  const limit = cpu?.performanceLimitPct;
  return (
    <Panel title={tr("ui.components_sensorsPanel.temperaturesClocksAndFans")}>
      {error && <p className="text-[13px] text-warn">{tr("ui.components_sensorsPanel.couldnTReadSensors")}{" "}{error}</p>}
      {!s && !error && <p className="text-t2">{tr("ui.components_sensorsPanel.readingSensors")}</p>}
      {s && (
        <div className="grid grid-cols-1 gap-6 lg:grid-cols-2" aria-label={tr("ui.components_sensorsPanel.sensors")}>
          <div>
            <h3 className="mb-1 font-medium text-t1">{tr("ui.components_sensorsPanel.processor")}</h3>
            <dl className="divide-y divide-white/[0.06] text-[13px]">
              <Row
                label={tr("ui.components_sensorsPanel.clockEffective")}
                value={cpu?.effectiveMhz == null ? tr("ui.components_sensorsPanel.notAvailableOnThisPc") : (cpu.baseMhz ? tr("ui.components_sensorsPanel.mhzWithBase", { mhz: n0(cpu.effectiveMhz), base: n0(cpu.baseMhz) }) : tr("ui.components_sensorsPanel.mhz", { mhz: n0(cpu.effectiveMhz) }))}
              />
              <Row label={tr("ui.components_sensorsPanel.cores")} value={cores.length ? tr("ui.components_sensorsPanel.coreRange", { low: n0(Math.min(...cores)), high: n0(Math.max(...cores)), count: cores.length }) : tr("ui.components_sensorsPanel.notAvailableOnThisPc")} />
              <Row
                label={tr("ui.components_sensorsPanel.throttling")}
                value={limit == null ? tr("ui.components_sensorsPanel.notAvailableOnThisPc") : limit < 99.5 ? tr("ui.components_sensorsPanel.heldToPowerHeatOr", { pct: limit.toFixed(0) }) : tr("ui.components_sensorsPanel.noneRightNow")}
              />
              {s.bridge ? (
                <>
                  <Row label={tr("ui.components_sensorsPanel.temperature")} value={s.bridge.cpuTemperatureC == null ? tr("ui.components_sensorsPanel.notReported") : tr("ui.components_sensorsPanel.tempFrom", { celsius: s.bridge.cpuTemperatureC.toFixed(0), source: s.bridge.source })} />
                  {s.bridge.cpuPackagePowerW != null && <Row label={tr("ui.components_sensorsPanel.packagePower")} value={tr("ui.components_sensorsPanel.wattsFrom", { watts: s.bridge.cpuPackagePowerW.toFixed(0), source: s.bridge.source })} />}
                </>
              ) : (
                <Row
                  label={tr("ui.components_sensorsPanel.temperature")}
                  value={tr("ui.components_sensorsPanel.needsASensorTool")}
                  hint={tr("ui.components_sensorsPanel.readingCpuTemperatureNeedsA")}
                />
              )}
            </dl>
          </div>
          {s.gpus.map((g, i) => (
            <Gpu key={`${g.name}-${i}`} g={g} />
          ))}
          {s.gpus.length === 0 && <p className="text-[13px] text-t2">{NR}.</p>}
        </div>
      )}
      {s?.notes.filter((n) => n !== `${NR}.`).map((n) => (
        <p key={n} className="mt-2 text-[12px] text-t2">
          {n}
        </p>
      ))}
      <div className="mt-4 border-t border-white/[0.06] pt-3">
        <div className="flex items-center justify-between gap-4">
          <div>
            <div className="font-medium text-t1">{tr("ui.components_sensorsPanel.sensorBridgeExperimental")}</div>
            <p className="text-[12px] text-t2">
              {tr("ui.components_sensorsPanel.showsCpuTemperatureFromLibrehardwaremonitor")}{" "}{port}{tr("ui.components_sensorsPanel.readOnlyOtxGngOnly")}
            </p>
          </div>
          <GlassToggle label={tr("ui.components_sensorsPanel.sensorBridge")} checked={bridgeOn} onChange={(v) => set("sensorBridge", v)} />
        </div>
        {bridgeOn && (
          <p className="mt-2 text-[12px] text-warn" role="note">
            {tr("ui.components_sensorsPanel.sensorToolsLoadTheirOwn")}
          </p>
        )}
      </div>
    </Panel>
  );
}
