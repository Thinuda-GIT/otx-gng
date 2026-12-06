/** Development-only component gallery (Step 3): every component in every state. Opened with
 *  `?gallery` in `npm run dev` and by the Playwright snapshot tests; never in release builds. */
import { Inbox, Zap } from "lucide-react";
import { useState } from "react";
import {
  ConfirmDialog,
  Drawer,
  EmptyState,
  ErrorState,
  EvidenceBadge,
  Glass,
  GlassBadge,
  GlassButton,
  GlassGauge,
  GlassSegmented,
  GlassTable,
  GlassToggle,
  LiveChart,
  PersonalEvidenceBadge,
  RiskBadge,
  Skeleton,
  StatTile,
  StatusBadge,
  Stepper,
  Tabs,
  TriToggle,
  TweakCard,
  type Column,
  type TriState,
} from "../design-system";
import { PageHeader, Panel } from "../components/ui";

const WAVE = Array.from({ length: 40 }, (_, i) => 40 + 25 * Math.sin(i / 4) + (i % 5));
const ROWS = Array.from({ length: 200 }, (_, i) => ({ id: `r${i}`, app: `app-${String(i).padStart(3, "0")}.exe`, mb: (i * 37) % 900 }));
const COLS: Column<(typeof ROWS)[number]>[] = [
  { key: "app", header: "App", width: "minmax(160px,2fr)", render: (r) => r.app, sortValue: (r) => r.app },
  { key: "mb", header: "Memory", width: "110px", align: "right", render: (r) => `${r.mb} MB`, sortValue: (r) => r.mb },
];

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <Panel title={title} className="mb-5">
      <div className="flex flex-wrap items-start gap-4">{children}</div>
    </Panel>
  );
}

export function Gallery() {
  const [tri, setTri] = useState<TriState>("off");
  const [toggle, setToggle] = useState(true);
  const [tab, setTab] = useState<"a" | "b" | "c">("a");
  const [seg, setSeg] = useState<"x" | "y">("x");
  const [confirm, setConfirm] = useState(false);
  const [drawer, setDrawer] = useState(false);
  const [filter, setFilter] = useState("");

  const cycle = (on: boolean) => {
    if (!on) return setTri("off");
    setTri("pending");
    setTimeout(() => setTri("applied"), 400);
    setTimeout(() => setTri("verified"), 900);
  };

  return (
    <div data-gallery>
      <PageHeader title="Component gallery" subtitle="Development only. Every Neon Glass 2.0 component in every state." />

      <Section title="Stat tiles">
        <div className="grid w-full grid-cols-2 gap-3 lg:grid-cols-4">
          <StatTile label="CPU" value={37} unit="%" change="-4%" changeTone="good" spark={WAVE} />
          <StatTile label="GPU" value={91} unit="%" change="+12%" changeTone="bad" color="var(--accent-violet)" />
          <StatTile label="Ping" value={null} unit="ms" hint="No connection yet" color="var(--info)" />
          <StatTile label="A very long label that has to be truncated with a tooltip" value="1,024" unit="MB" />
        </div>
      </Section>

      <Section title="Badges">
        <StatusBadge status="ok">Connected</StatusBadge>
        <StatusBadge status="warn">Dry run</StatusBadge>
        <StatusBadge status="error">Failed</StatusBadge>
        <StatusBadge status="off">Off</StatusBadge>
        <StatusBadge status="busy">Applying</StatusBadge>
        <RiskBadge risk="safe" />
        <RiskBadge risk="moderate" />
        <RiskBadge risk="advanced" />
        <EvidenceBadge evidence="documented" />
        <EvidenceBadge evidence="community" />
        <EvidenceBadge evidence="experimental" />
        <PersonalEvidenceBadge result="helped" detail="1% low +4.1% (5 vs 5 runs, p = 0.008)" />
        <PersonalEvidenceBadge result="noDifference" />
        <PersonalEvidenceBadge result="worse" />
        <PersonalEvidenceBadge result="retest" />
        <GlassBadge tone="new">New</GlassBadge>
      </Section>

      <Section title="Toggles and buttons">
        <TriToggle state={tri} onChange={cycle} label="Example tweak" />
        <TriToggle state="pending" onChange={() => undefined} label="Pending example" />
        <TriToggle state="verified" onChange={() => undefined} label="Verified example" />
        <TriToggle state="failed" onChange={() => undefined} label="Failed example" />
        <GlassToggle label="Plain toggle" checked={toggle} onChange={setToggle} />
        <GlassButton kind="primary" icon={<Zap size={16} aria-hidden />}>
          Primary
        </GlassButton>
        <GlassButton>Secondary</GlassButton>
        <GlassButton kind="ghost">Ghost</GlassButton>
        <GlassButton kind="destructive">Destructive</GlassButton>
        <GlassButton loading>Loading</GlassButton>
        <GlassButton disabled>Disabled</GlassButton>
      </Section>

      <Section title="Tabs and segmented">
        <div className="w-full">
          <Tabs
            label="Example tabs"
            value={tab}
            onChange={setTab}
            tabs={[
              { id: "a", label: "Overview" },
              { id: "b", label: "Details", badge: <GlassBadge tone="new">New</GlassBadge> },
              { id: "c", label: "History" },
            ]}
          />
          <div role="tabpanel" className="py-3 text-t2">
            Panel for tab {tab}
          </div>
        </div>
        <GlassSegmented
          label="Example segmented"
          value={seg}
          onChange={setSeg}
          options={[
            { value: "x", label: "Full" },
            { value: "y", label: "Lite" },
          ]}
        />
      </Section>

      <Section title="Stepper and gauge">
        <Stepper
          label="Boost steps"
          steps={[
            { label: "Snapshot current state", state: "done" },
            { label: "Raise game priority", state: "done", detail: "High (never Realtime)" },
            { label: "Free memory", state: "active" },
            { label: "Pause background updates", state: "skipped", detail: "No updates running" },
            { label: "Verify", state: "todo" },
          ]}
        />
        <Stepper label="Failed run" steps={[{ label: "Set power plan", state: "failed", detail: "Access denied — nothing was changed" }]} />
        <GlassGauge value={62} label="GPU" sublabel="62%" />
      </Section>

      <Section title="Chart">
        <div className="w-full">
          <LiveChart
            ariaLabel="Example chart"
            series={[
              { values: WAVE, color: "var(--rgb-green)", fill: true, label: "CPU %" },
              { values: WAVE.map((v) => v / 2), color: "var(--rgb-cyan)", label: "GPU %" },
            ]}
            max={100}
          />
        </div>
      </Section>

      <Section title="Data table (virtualized, sortable, filterable)">
        <div className="w-full">
          <input className="otx-input mb-3 max-w-xs" aria-label="Filter rows" placeholder="Filter…" value={filter} onChange={(e) => setFilter(e.target.value)} />
          <GlassTable label="Example table" rows={ROWS} columns={COLS} rowKey={(r) => r.id} height={220} filter={filter} filterText={(r) => r.app} onSelect={() => undefined} />
        </div>
      </Section>

      <Section title="Empty, error, loading">
        <div className="grid w-full gap-4 lg:grid-cols-3">
          <EmptyState icon={<Inbox size={22} aria-hidden />} title="No sessions yet" action={<GlassButton size="sm">Start a game</GlassButton>}>
            Sessions appear here after you play with OTX running.
          </EmptyState>
          <ErrorState title="Could not read sensors" message="The Core service did not answer within 2 s." diagnostics="core: timeout 2000 ms" onRetry={() => undefined} />
          <Glass className="flex flex-col gap-2 p-4" radius={16}>
            <Skeleton width="40%" label="Loading" />
            <Skeleton height={28} />
            <Skeleton width="70%" />
          </Glass>
        </div>
      </Section>

      <Section title="Tweak cards">
        <div className="grid w-full gap-3">
          <TweakCard
            name="Game Mode"
            description="Lets Windows give the game priority for CPU and GPU scheduling."
            risk="safe"
            evidence="documented"
            helpsWhen={["Background apps compete for the CPU"]}
            doesNotHelpWhen={["The GPU is the bottleneck"]}
            sideEffects={[]}
            restart="none"
            state={tri}
            personal={{ result: "helped", detail: "1% low +4.1%" }}
            onToggle={cycle}
            onTest={() => undefined}
          />
          <TweakCard
            name="Disable HPET"
            description="Changes the system timer source."
            risk="advanced"
            evidence="experimental"
            helpsWhen={[]}
            doesNotHelpWhen={["Modern Windows already picks the best timer"]}
            sideEffects={["Can break timing in some apps"]}
            restart="reboot"
            heldBack="no measurable benefit in tests"
            state="off"
            onToggle={() => undefined}
          />
        </div>
      </Section>

      <Section title="Dialogs">
        <GlassButton onClick={() => setConfirm(true)}>Open confirm dialog</GlassButton>
        <GlassButton onClick={() => setDrawer(true)}>Open drawer</GlassButton>
        <ConfirmDialog
          open={confirm}
          title="Apply 2 changes?"
          changes={["Power plan: Balanced → High performance", "Game DVR: on → off"]}
          confirmLabel="Apply"
          onConfirm={() => setConfirm(false)}
          onCancel={() => setConfirm(false)}
        />
        <Drawer open={drawer} onClose={() => setDrawer(false)} title="Details">
          A drawer for details and history.
        </Drawer>
      </Section>
    </div>
  );
}
