/** Neon Glass 2.0 components (Step 3). Built once, used everywhere; every state is shown in the
 *  development gallery (src/shell/Gallery.tsx). */
import { tr } from "../i18n";
import "../i18n/ui/designsystem_kit";
import { AnimatePresence, motion } from "motion/react";
import { AlertTriangle, Check, CheckCircle2, CircleDashed, Copy, Loader2, Minus, RotateCcw, X } from "lucide-react";
import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import type { Evidence, Risk } from "../backend/types";
import { GlassBadge, type BadgeTone } from "./controls";
import { Glass } from "./Glass";
import { GlassButton } from "./GlassButton";
import { GlassModal, overlayRoot } from "./GlassModal";
import { createPortal } from "react-dom";
import { Sparkline } from "./LiveChart";
import { fastTransition, pageTransition } from "./tokens";

/* ---------- StatTile: value + unit + change + sparkline ---------- */
export interface StatTileProps {
  label: string;
  value: string | number | null;
  unit?: string;
  /** Change since the reference, already formatted with sign and unit ("+4.1%"). */
  change?: string;
  /** Whether a positive change is good, bad or neither (colours the change). */
  changeTone?: "good" | "bad" | "neutral";
  spark?: number[];
  color?: string;
  hint?: string;
}

export function StatTile({ label, value, unit, change, changeTone = "neutral", spark, color = "var(--accent)", hint }: StatTileProps) {
  const changeColor = changeTone === "good" ? "var(--success)" : changeTone === "bad" ? "var(--danger)" : "var(--text-2)";
  const shown = value === null || value === undefined ? "—" : value;
  return (
    <Glass className="flex min-w-0 flex-col gap-1 p-4" radius={18}>
      <div className="truncate text-[13px] text-t2">
        {label}
      </div>
      <div className="flex items-baseline gap-1.5">
        <span className="num text-2xl font-semibold" style={{ color }}>
          {shown}
        </span>
        {unit && shown !== "—" && <span className="text-[13px] text-t2">{unit}</span>}
        {change && (
          <span className="num ml-auto text-[13px]" style={{ color: changeColor }}>
            {change}
          </span>
        )}
      </div>
      {spark && spark.length > 1 && <Sparkline values={spark} color={color} height={28} label={tr("ui.designsystem_kit.trend", { label: label })} />}
      {hint && <div className="text-[12px] text-t2">{hint}</div>}
    </Glass>
  );
}

/* ---------- Badges ---------- */
export type Status = "ok" | "warn" | "error" | "off" | "busy";
const STATUS: Record<Status, { tone: BadgeTone; icon: ReactNode }> = {
  ok: { tone: "ok", icon: <CheckCircle2 size={12} aria-hidden /> },
  warn: { tone: "warn", icon: <AlertTriangle size={12} aria-hidden /> },
  error: { tone: "danger", icon: <X size={12} aria-hidden /> },
  off: { tone: "neutral", icon: <CircleDashed size={12} aria-hidden /> },
  busy: { tone: "info", icon: <Loader2 size={12} className="spin-slow" aria-hidden /> },
};

/** Colour is never the only signal: every status has an icon and a word. */
export function StatusBadge({ status, children, title }: { status: Status; children: ReactNode; title?: string }) {
  const s = STATUS[status];
  return (
    <GlassBadge tone={s.tone} title={title}>
      {s.icon}
      {children}
    </GlassBadge>
  );
}

const RISK: Record<Risk, { tone: BadgeTone; text: string; title: string }> = {
  safe: { tone: "ok", text: tr("ui.designsystem_kit.safe"), title: tr("ui.designsystem_kit.undoneAutomaticallyNoKnownSide") },
  moderate: { tone: "warn", text: tr("ui.designsystem_kit.moderate"), title: tr("ui.designsystem_kit.hasSideEffectsPowerHeat") },
  advanced: { tone: "danger", text: tr("ui.designsystem_kit.advanced"), title: tr("ui.designsystem_kit.onlyForSpecificSetupsRead") },
};
export function RiskBadge({ risk }: { risk: Risk }) {
  const r = RISK[risk];
  return (
    <GlassBadge tone={r.tone} title={r.title}>
      {tr("ui.designsystem_kit.risk")}{" "}{r.text}
    </GlassBadge>
  );
}

const EVIDENCE: Record<Evidence, { tone: BadgeTone; text: string; title: string }> = {
  documented: { tone: "info", text: tr("ui.designsystem_kit.documented"), title: tr("ui.designsystem_kit.microsoftOrTheVendorDocuments") },
  community: { tone: "violet", text: tr("ui.designsystem_kit.community"), title: tr("ui.designsystem_kit.reportedByTestersNotDocumented") },
  experimental: { tone: "beta", text: tr("ui.designsystem_kit.experimental"), title: tr("ui.designsystem_kit.littleEvidenceTestItOn") },
};
export function EvidenceBadge({ evidence }: { evidence: Evidence }) {
  const e = EVIDENCE[evidence];
  return (
    <GlassBadge tone={e.tone} title={e.title}>
      {tr("ui.designsystem_kit.evidence")}{" "}{e.text}
    </GlassBadge>
  );
}

/** Result of "Test this on my PC" (MASTER_PROMPT 5.3). */
export type PersonalResult = "helped" | "noDifference" | "worse" | "retest" | "untested";
const PERSONAL: Record<PersonalResult, { tone: BadgeTone; text: string }> = {
  helped: { tone: "ok", text: tr("ui.designsystem_kit.helpedOnThisPc") },
  noDifference: { tone: "neutral", text: tr("ui.designsystem_kit.noMeasurableDifference") },
  worse: { tone: "danger", text: tr("ui.designsystem_kit.worseOnThisPcReverted") },
  retest: { tone: "warn", text: tr("ui.designsystem_kit.reTestRecommended") },
  untested: { tone: "neutral", text: tr("ui.designsystem_kit.notTestedOnThisPc") },
};
export function PersonalEvidenceBadge({ result, detail }: { result: PersonalResult; detail?: string }) {
  const p = PERSONAL[result];
  return (
    <GlassBadge tone={p.tone} title={detail}>
      {p.text}
      {detail && <span className="font-normal opacity-80"> — {detail}</span>}
    </GlassBadge>
  );
}

/* ---------- Three-state toggle: off → pending → applied → verified ✓ ---------- */
export type TriState = "off" | "pending" | "applied" | "verified" | "failed";

export function TriToggle({ state, onChange, label, disabled }: { state: TriState; onChange: (on: boolean) => void; label: string; disabled?: boolean }) {
  const on = state !== "off" && state !== "failed";
  const busy = state === "pending";
  const words: Record<TriState, string> = { off: tr("ui.designsystem_kit.off"), pending: tr("ui.designsystem_kit.applying"), applied: tr("ui.designsystem_kit.applied"), verified: tr("ui.designsystem_kit.verified"), failed: tr("ui.designsystem_kit.failedNotApplied") };
  return (
    <div className="inline-flex items-center gap-2.5">
      <span className="text-[12px] text-t2" aria-hidden>
        {words[state]}
      </span>
      <button
        type="button"
        role="switch"
        aria-checked={on}
        aria-busy={busy}
        aria-label={`${label}: ${words[state]}`}
        disabled={disabled || busy}
        onClick={() => onChange(!on)}
        className="relative inline-flex h-7 w-12 shrink-0 items-center rounded-full transition-colors disabled:cursor-not-allowed disabled:opacity-60"
        style={{
          background: on ? "rgb(var(--rgb-accent) / 0.85)" : "rgb(255 255 255 / 0.14)",
          boxShadow: state === "failed" ? "inset 0 0 0 1.5px var(--danger)" : "inset 0 0 0 1px rgb(255 255 255 / 0.16)",
        }}
      >
        <motion.span
          className="absolute top-1 flex h-5 w-5 items-center justify-center rounded-full bg-white text-[#05060a]"
          animate={{ left: on ? 24 : 4 }}
          transition={fastTransition}
        >
          {busy && <Loader2 size={12} className="spin-slow" aria-hidden />}
          {state === "verified" && <Check size={12} strokeWidth={3} aria-hidden />}
        </motion.span>
      </button>
    </div>
  );
}

/* ---------- Stepper (Boost steps) ---------- */
export type StepState = "todo" | "active" | "done" | "skipped" | "failed";
export function Stepper({ steps, label }: { steps: { label: string; state: StepState; detail?: string }[]; label: string }) {
  const color: Record<StepState, string> = {
    todo: "rgb(255 255 255 / 0.25)",
    active: "var(--info)",
    done: "var(--success)",
    skipped: "rgb(255 255 255 / 0.45)",
    failed: "var(--danger)",
  };
  const word: Record<StepState, string> = { todo: "to do", active: "in progress", done: "done", skipped: "skipped", failed: "failed" };
  return (
    <ol aria-label={label} className="flex flex-col gap-2">
      {steps.map((s, i) => (
        <li key={i} className="flex items-start gap-3" aria-current={s.state === "active" ? "step" : undefined}>
          <span
            className="num mt-0.5 inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-full text-[12px] font-semibold"
            style={{ boxShadow: `inset 0 0 0 1.5px ${color[s.state]}`, color: color[s.state] }}
            aria-hidden
          >
            {s.state === "done" ? <Check size={13} strokeWidth={3} /> : s.state === "failed" ? <X size={13} strokeWidth={3} /> : s.state === "skipped" ? <Minus size={13} strokeWidth={3} /> : s.state === "active" ? <Loader2 size={13} className="spin-slow" /> : i + 1}
          </span>
          <div className="min-w-0">
            <div className={s.state === "todo" ? "text-t2" : "text-t1"}>
              {s.label} <span className="sr-only">({word[s.state]})</span>
            </div>
            {s.detail && <div className="text-[12px] text-t2">{s.detail}</div>}
          </div>
        </li>
      ))}
    </ol>
  );
}

/* ---------- Empty / Error / Skeleton ---------- */
export function EmptyState({ icon, title, children, action }: { icon?: ReactNode; title: string; children?: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center gap-2 rounded-[16px] border border-dashed border-white/15 px-6 py-8 text-center">
      {icon && <div className="text-t2">{icon}</div>}
      <div className="font-medium text-t1">{title}</div>
      {children && <div className="max-w-md text-[13px] text-t2">{children}</div>}
      {action && <div className="mt-2">{action}</div>}
    </div>
  );
}

export function ErrorState({ title, message, diagnostics, onRetry }: { title: string; message: string; diagnostics?: string; onRetry?: () => void }) {
  const [copied, setCopied] = useState(false);
  const copy = () => {
    void navigator.clipboard?.writeText(diagnostics ?? message).then(() => setCopied(true));
  };
  return (
    <div role="alert" className="flex flex-col items-center gap-2 rounded-[16px] px-6 py-8 text-center" style={{ boxShadow: "inset 0 0 0 1px rgb(var(--rgb-danger) / 0.4)" }}>
      <AlertTriangle size={22} style={{ color: "var(--danger)" }} aria-hidden />
      <div className="font-medium text-t1">{title}</div>
      <div className="max-w-md text-[13px] text-t2">{message}</div>
      <div className="mt-2 flex gap-2">
        {onRetry && (
          <GlassButton size="sm" icon={<RotateCcw size={14} aria-hidden />} onClick={onRetry}>
            {tr("ui.designsystem_kit.retry")}
          </GlassButton>
        )}
        <GlassButton size="sm" kind="ghost" icon={<Copy size={14} aria-hidden />} onClick={copy}>
          {copied ? tr("ui.designsystem_kit.copied") : tr("ui.designsystem_kit.copyDiagnostics")}
        </GlassButton>
      </div>
    </div>
  );
}

/** Loading placeholder. Static shimmer-free block: no animation runs while waiting. */
export function Skeleton({ width = "100%", height = 16, radius = 8, label }: { width?: number | string; height?: number; radius?: number; label?: string }) {
  return <span role={label ? "status" : undefined} aria-label={label} className="block bg-white/[0.07]" style={{ width, height, borderRadius: radius }} />;
}

/* ---------- ConfirmDialog: lists exactly what will change ---------- */
export function ConfirmDialog({
  open,
  title,
  intro,
  changes,
  changesTitle = "What will change:",
  confirmLabel,
  destructive,
  onConfirm,
  onCancel,
}: {
  open: boolean;
  title: string;
  intro?: string;
  changes: string[];
  /** Heading above the list; defaults to "What will change:". */
  changesTitle?: string;
  confirmLabel: string;
  destructive?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  return (
    <GlassModal
      open={open}
      onClose={onCancel}
      title={title}
      footer={
        <>
          <GlassButton kind="ghost" onClick={onCancel}>
            {tr("ui.designsystem_kit.cancel")}
          </GlassButton>
          <GlassButton kind={destructive ? "destructive" : "primary"} onClick={onConfirm}>
            {confirmLabel}
          </GlassButton>
        </>
      }
    >
      {intro && <p className="mb-3">{intro}</p>}
      {changes.length === 0 ? (
        <p>{tr("ui.designsystem_kit.nothingWillChange")}</p>
      ) : (
        <>
          <p className="mb-2 text-t1">{changesTitle}</p>
          <ul className="list-disc space-y-1 pl-5">
            {changes.map((c) => (
              <li key={c}>{c}</li>
            ))}
          </ul>
        </>
      )}
    </GlassModal>
  );
}

/* ---------- Drawer (side sheet) ---------- */
export function Drawer({ open, onClose, title, children, width = 420 }: { open: boolean; onClose: () => void; title: string; children: ReactNode; width?: number }) {
  const titleId = useId();
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const prev = document.activeElement as HTMLElement | null;
    ref.current?.focus();
    const onKey = (e: globalThis.KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      prev?.focus?.();
    };
  }, [open, onClose]);
  return createPortal(
    <AnimatePresence>
      {open && (
        <div className="absolute inset-0" style={{ zIndex: "var(--z-drawer)" }}>
          <motion.div className="otx-scrim absolute inset-0" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} onClick={onClose} aria-hidden />
          <motion.div
            ref={ref}
            tabIndex={-1}
            role="dialog"
            aria-modal="true"
            aria-labelledby={titleId}
            className="glass glass--thick absolute bottom-3 right-3 top-3 flex flex-col"
            style={{ width, ["--radius" as string]: "22px" }}
            initial={{ x: width + 24 }}
            animate={{ x: 0 }}
            exit={{ x: width + 24 }}
            transition={pageTransition}
          >
            <div className="flex items-center justify-between px-5 pb-3 pt-5">
              <h2 id={titleId} className="text-lg">
                {title}
              </h2>
              <button type="button" onClick={onClose} aria-label={tr("ui.designsystem_kit.close")} className="inline-flex h-8 w-8 items-center justify-center rounded-full text-t2 hover:bg-white/10 hover:text-t1">
                <X size={18} aria-hidden />
              </button>
            </div>
            <div className="min-h-0 flex-1 overflow-y-auto px-5 pb-5 text-t2">{children}</div>
          </motion.div>
        </div>
      )}
    </AnimatePresence>,
    overlayRoot(),
  );
}

/* ---------- Tabs (WAI-ARIA tabs pattern: arrows, Home, End) ---------- */
export function Tabs<T extends string>({
  tabs,
  value,
  onChange,
  label,
}: {
  tabs: { id: T; label: string; badge?: ReactNode }[];
  value: T;
  onChange: (id: T) => void;
  label: string;
}) {
  const base = useId();
  const list = useRef<HTMLDivElement>(null);
  const onKey = (e: KeyboardEvent, i: number) => {
    const n = tabs.length;
    const next = { ArrowRight: (i + 1) % n, ArrowLeft: (i - 1 + n) % n, Home: 0, End: n - 1 }[e.key];
    if (next === undefined) return;
    e.preventDefault();
    onChange(tabs[next]!.id);
    list.current?.querySelectorAll<HTMLElement>('[role="tab"]')[next]?.focus();
  };
  return (
    <div ref={list} role="tablist" aria-label={label} className="flex gap-1 border-b border-white/[0.08]">
      {tabs.map((t, i) => {
        const active = t.id === value;
        return (
          <button
            key={t.id}
            type="button"
            role="tab"
            id={`${base}-${t.id}`}
            aria-selected={active}
            tabIndex={active ? 0 : -1}
            onClick={() => onChange(t.id)}
            onKeyDown={(e) => onKey(e, i)}
            className={`relative -mb-px inline-flex h-10 items-center gap-2 px-3.5 text-sm font-medium ${active ? "text-t1" : "text-t2 hover:text-t1"}`}
          >
            {t.label}
            {t.badge}
            {active && <span className="absolute inset-x-2 bottom-0 h-[2px] rounded-full" style={{ background: "var(--accent)", boxShadow: "var(--glow-sm)" }} aria-hidden />}
          </button>
        );
      })}
    </div>
  );
}

/* ---------- TweakCard: renders one Tweak Card (MASTER_PROMPT 5.1) ---------- */
export interface TweakCardViewProps {
  name: string;
  description: string;
  risk: Risk;
  evidence: Evidence;
  helpsWhen: string[];
  doesNotHelpWhen: string[];
  sideEffects: string[];
  restart: "none" | "game" | "app" | "reboot";
  /** "Held back — reason" when the tweak is not switchable (5.2). */
  heldBack?: string;
  state: TriState;
  personal?: { result: PersonalResult; detail?: string };
  onToggle: (on: boolean) => void;
  onTest?: () => void;
  /** Leading icon. */
  icon?: ReactNode;
  /** Extra badges after the standard ones (Recommended, Experimental, warnings). */
  badges?: ReactNode;
  /** More Part 5 fields shown under the three lists when details are open. */
  details?: ReactNode;
  /** Toggle disabled (busy elsewhere, for example while a preset applies). */
  disabled?: boolean;
}

export function TweakCard(p: TweakCardViewProps) {
  const [open, setOpen] = useState(false);
  const restartText = { none: null, game: tr("ui.designsystem_kit.restartTheGameToTake"), app: tr("ui.designsystem_kit.restartOtxToTakeEffect"), reboot: tr("ui.designsystem_kit.needsAReboot") }[p.restart];
  return (
    <Glass className={`p-4 ${p.heldBack ? "opacity-60" : ""}`} radius={18}>
      <div className="flex items-start justify-between gap-4">
        {p.icon && <div className="mt-0.5 shrink-0 text-t2">{p.icon}</div>}
        <div className="min-w-0 flex-1">
          <h3 className="text-[15px] text-t1">{p.name}</h3>
          <p className="mt-0.5 text-[13px] text-t2">{p.description}</p>
          <div className="mt-2 flex flex-wrap gap-1.5">
            <RiskBadge risk={p.risk} />
            <EvidenceBadge evidence={p.evidence} />
            {p.personal && <PersonalEvidenceBadge result={p.personal.result} detail={p.personal.detail} />}
            {restartText && <GlassBadge tone="neutral">{restartText}</GlassBadge>}
            {p.badges}
          </div>
          {p.heldBack && <p className="mt-2 text-[12px] text-t2">{p.heldBack}</p>}
        </div>
        {p.heldBack ? (
          <GlassBadge tone="neutral">{tr("ui.designsystem_kit.heldBack")}</GlassBadge>
        ) : (
          <TriToggle state={p.state} onChange={p.onToggle} label={p.name} disabled={p.disabled} />
        )}
      </div>
      <div className="mt-3 flex gap-2">
        <button type="button" className="text-[13px] font-medium text-[var(--accent)] hover:underline" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
          {open ? tr("ui.designsystem_kit.hideDetails") : tr("ui.designsystem_kit.whenItHelpsSideEffects")}
        </button>
        {p.onTest && !p.heldBack && (
          <button type="button" className="text-[13px] font-medium text-[var(--info)] hover:underline" onClick={p.onTest}>
            {tr("ui.designsystem_kit.testThisOnMyPc")}
          </button>
        )}
      </div>
      {open && (
        <div className="mt-3 grid gap-3 text-[13px] text-t2 md:grid-cols-3">
          <CardList title={tr("ui.designsystem_kit.helpsWhen")} items={p.helpsWhen} />
          <CardList title={tr("ui.designsystem_kit.doesNotHelpWhen")} items={p.doesNotHelpWhen} />
          <CardList title={tr("ui.designsystem_kit.sideEffects")} items={p.sideEffects} empty="None known" />
          {p.details && <div className="md:col-span-3">{p.details}</div>}
        </div>
      )}
    </Glass>
  );
}

function CardList({ title, items, empty = "—" }: { title: string; items: string[]; empty?: string }) {
  return (
    <div>
      <div className="mb-1 font-medium text-t1">{title}</div>
      {items.length === 0 ? (
        <div>{empty}</div>
      ) : (
        <ul className="list-disc space-y-0.5 pl-4">
          {items.map((i) => (
            <li key={i}>{i}</li>
          ))}
        </ul>
      )}
    </div>
  );
}
