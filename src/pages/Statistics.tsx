import { ArrowLeft, CheckCircle2, Clock, MousePointer2, Timer, Zap } from "lucide-react";
import { useAppStore } from "../stores/useAppStore";
import {
  formatDurationHuman,
  formatModeLabel,
  formatRelativeTime,
  shortDayLabel,
} from "../utils/format";

export function Statistics() {
  const stats = useAppStore((s) => s.stats);
  const snapshot = useAppStore((s) => s.snapshot);
  const setView = useAppStore((s) => s.setView);

  const isRunning = snapshot.state === "active" || snapshot.state === "paused";
  const daily = stats?.dailyUsage ?? [];
  const maxDaily = Math.max(1, ...daily.map((d) => d.totalSeconds));

  return (
    <div className="flex h-full flex-col px-5 pb-4 pt-4">
      <header className="flex items-center gap-3 pb-4">
        <button
          type="button"
          onClick={() => setView("dashboard")}
          aria-label="Back to dashboard"
          className="flex h-8 w-8 cursor-pointer items-center justify-center rounded-xl border border-line bg-surface text-ink-secondary transition hover:border-line-strong hover:text-ink"
        >
          <ArrowLeft className="h-4 w-4" />
        </button>
        <div>
          <h1 className="text-[15px] font-semibold tracking-tight text-ink">Statistics</h1>
          <p className="text-[11px] text-ink-muted">Local usage overview · never uploaded</p>
        </div>
      </header>

      <div className="sa-scroll flex-1 space-y-3 pr-1">
        {/* KPI grid */}
        <div className="grid grid-cols-2 gap-2.5">
          <StatCard
            icon={Zap}
            label="Total sessions"
            value={String(stats?.totalSessions ?? 0)}
          />
          <StatCard
            icon={Clock}
            label="Keep-awake time"
            value={formatDurationHuman(stats?.totalKeepAwakeSeconds ?? 0)}
          />
          <StatCard
            icon={MousePointer2}
            label="Mouse sessions"
            value={String(stats?.totalMouseSessions ?? 0)}
          />
          <StatCard
            icon={Timer}
            label="Avg. duration"
            value={formatDurationHuman(stats?.averageDurationSeconds ?? 0)}
          />
        </div>

        {/* Current & last session */}
        <div className="rounded-2xl border border-line bg-surface p-3.5 text-[12px]">
          <div className="flex items-center justify-between">
            <span className="text-ink-muted">Current session</span>
            <span className="font-semibold text-ink tabular-nums">
              {isRunning ? formatDurationHuman(snapshot.elapsedSeconds) : "None"}
            </span>
          </div>
          <div className="my-2.5 h-px bg-line" />
          <div className="flex items-center justify-between">
            <span className="text-ink-muted">Last session</span>
            <span className="font-medium text-ink tabular-nums">
              {stats?.lastSession
                ? `${formatDurationHuman(stats.lastSession.durationSeconds)} · ${formatRelativeTime(
                    stats.lastSession.startedAt
                  )}`
                : "No history yet"}
            </span>
          </div>
        </div>

        {/* 7-day local usage chart */}
        <div className="rounded-2xl border border-line bg-surface p-3.5">
          <div className="mb-3 flex items-center justify-between">
            <span className="text-[12.5px] font-medium text-ink">Last 7 days</span>
            <span className="text-[11px] text-ink-muted">Active time</span>
          </div>

          <div className="grid grid-cols-7 items-end gap-2" style={{ height: 84 }}>
            {daily.map((d) => {
              const pct = Math.max(d.totalSeconds > 0 ? 12 : 4, Math.round((d.totalSeconds / maxDaily) * 100));
              return (
                <div key={d.date} className="flex h-full flex-col items-center justify-end gap-1.5">
                  <div
                    className={`w-full rounded-t-md transition-all duration-300 ${
                      d.totalSeconds > 0 ? "bg-accent/80" : "bg-surface-elevated"
                    }`}
                    style={{ height: `${pct}%` }}
                    title={`${d.date}: ${formatDurationHuman(d.totalSeconds)} (${d.sessionCount} sessions)`}
                  />
                  <span className="text-[10px] text-ink-muted">{shortDayLabel(d.date)}</span>
                </div>
              );
            })}
          </div>
        </div>

        {/* Recent sessions */}
        <div className="rounded-2xl border border-line bg-surface p-3.5">
          <div className="mb-2.5 text-[12.5px] font-medium text-ink">Recent sessions</div>
          {stats && stats.recentSessions.length > 0 ? (
            <div className="space-y-2">
              {stats.recentSessions.map((rec) => (
                <div
                  key={rec.id}
                  className="flex items-center justify-between rounded-xl border border-line bg-surface-elevated/45 px-3 py-2 text-[11.5px]"
                >
                  <div className="flex items-center gap-2 min-w-0">
                    <CheckCircle2
                      className={`h-3.5 w-3.5 shrink-0 ${
                        rec.completed ? "text-accent" : "text-ink-muted"
                      }`}
                    />
                    <div className="min-w-0">
                      <div className="truncate font-medium text-ink">
                        {formatModeLabel(rec.mode)}
                      </div>
                      <div className="text-[10.5px] text-ink-muted">
                        {formatRelativeTime(rec.startedAt)}
                      </div>
                    </div>
                  </div>
                  <span className="shrink-0 font-semibold text-ink tabular-nums">
                    {formatDurationHuman(rec.durationSeconds)}
                  </span>
                </div>
              ))}
            </div>
          ) : (
            <p className="py-4 text-center text-[12px] text-ink-muted">
              Completed sessions will appear here.
            </p>
          )}
        </div>
      </div>
    </div>
  );
}

function StatCard({
  icon: Icon,
  label,
  value,
}: {
  icon: typeof Zap;
  label: string;
  value: string;
}) {
  return (
    <div className="rounded-2xl border border-line bg-surface p-3.5">
      <div className="flex items-center gap-1.5 text-[11px] text-ink-muted">
        <Icon className="h-3.5 w-3.5 text-accent" />
        <span>{label}</span>
      </div>
      <div className="mt-2 text-[22px] font-semibold tracking-tight text-ink tabular-nums">
        {value}
      </div>
    </div>
  );
}
