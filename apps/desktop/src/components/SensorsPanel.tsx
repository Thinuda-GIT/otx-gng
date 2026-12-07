/** Temperatures, clocks and fans (MASTER_PROMPT Step 9): GPU values the driver reports, CPU clocks
 *  and throttling from Windows' performance counters. No drivers; a missing value says so. */
import { useEffect, useState } from "react";
import { backend } from "../backend";
import type { Sensors } from "../backend/generated/Sensors";
import type { GpuSensors } from "../backend/generated/GpuSensors";
import { Panel } from "./ui";
import { GlassToggle } from "../design-system";
import { useSettings } from "../store/settings";

const NR = "Not reported by your GPU driver";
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
      <h3 className="mb-1 font-medium text-t1">{g.name || "Graphics card"}</h3>
      <dl className="divide-y divide-white/[0.06] text-[13px]">
        <Row label="Temperature" value={temp} />
        <Row label="Fan" value={fan} />
        <Row label="Power" value={g.powerPct == null ? null : `${g.powerPct.toFixed(0)} % of its limit`} />
        <Row label="Engine clock" value={clock(g.engineClockMhz, g.engineMaxMhz)} hint="An idle GPU often reports no clock while it sleeps." />
        <Row label="Memory clock" value={clock(g.memoryClockMhz, g.memoryMaxMhz)} />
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
    <Panel title="Temperatures, clocks and fans">
      {error && <p className="text-[13px] text-warn">Couldn't read sensors: {error}</p>}
      {!s && !error && <p className="text-t2">Reading sensors…</p>}
      {s && (
        <div className="grid grid-cols-1 gap-6 lg:grid-cols-2" aria-label="Sensors">
          <div>
            <h3 className="mb-1 font-medium text-t1">Processor</h3>
            <dl className="divide-y divide-white/[0.06] text-[13px]">
              <Row
                label="Clock (effective)"
                value={cpu?.effectiveMhz == null ? "Not available on this PC" : `${n0(cpu.effectiveMhz)} MHz${cpu.baseMhz ? ` (base ${n0(cpu.baseMhz)})` : ""}`}
              />
              <Row label="Cores" value={cores.length ? `${n0(Math.min(...cores))}–${n0(Math.max(...cores))} MHz across ${cores.length}` : "Not available on this PC"} />
              <Row
                label="Throttling"
                value={limit == null ? "Not available on this PC" : limit < 99.5 ? `Held to ${limit.toFixed(0)} % (power, heat or platform limit)` : "None right now"}
              />
              {s.bridge ? (
                <>
                  <Row label="Temperature" value={s.bridge.cpuTemperatureC == null ? "Not reported" : `${s.bridge.cpuTemperatureC.toFixed(0)} °C (from ${s.bridge.source})`} />
                  {s.bridge.cpuPackagePowerW != null && <Row label="Package power" value={`${s.bridge.cpuPackagePowerW.toFixed(0)} W (from ${s.bridge.source})`} />}
                </>
              ) : (
                <Row
                  label="Temperature"
                  value="Needs a sensor tool"
                  hint="Reading CPU temperature needs a kernel driver, and OTX.GNG ships none. Turn on the Sensor bridge below if you already run LibreHardwareMonitor."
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
            <div className="font-medium text-t1">Sensor bridge (Experimental)</div>
            <p className="text-[12px] text-t2">
              Shows CPU temperature from LibreHardwareMonitor if you already run it with Options → Remote web server → Run (port {port}). Read-only; OTX.GNG only
              connects to this PC and never installs or starts the tool.
            </p>
          </div>
          <GlassToggle label="Sensor bridge" checked={bridgeOn} onChange={(v) => set("sensorBridge", v)} />
        </div>
        {bridgeOn && (
          <p className="mt-2 text-[12px] text-warn" role="note">
            Sensor tools load their own driver, and some anti-cheats block those drivers (for example, FACEIT blocks PawnIO, which LibreHardwareMonitor uses).
            Close the tool before playing such games. Its web server is reachable from your network unless your firewall blocks it.
          </p>
        )}
      </div>
    </Panel>
  );
}
