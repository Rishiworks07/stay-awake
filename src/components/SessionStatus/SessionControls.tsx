import { Cpu, Monitor, MousePointer2, Pause, Play, RotateCcw, Square } from "lucide-react";
import type { AppSettings, SessionMode, SessionSnapshot } from "../../types";
import { formatPatternLabel } from "../../utils/format";

interface SessionControlsProps {
  snapshot: SessionSnapshot;
  selectedMode: SessionMode;
  settings: AppSettings;
  busy: boolean;
  onPause: () => void;
  onResume: () => void;
  onStop: () => void;
  onRestart: () => void;
  onToggleSystemAwake: () => void;
  onToggleDisplayAwake: () => void;
  onOpenMouseSettings: () => void;
}

export function SessionControls({
  snapshot,
  selectedMode,
  settings,
  busy,
  onPause,
  onResume,
  onStop,
  onRestart,
  onToggleSystemAwake,
  onToggleDisplayAwake,
  onOpenMouseSettings,
}: SessionControlsProps) {
  const isRunning = snapshot.state === "active" || snapshot.state === "paused";

  if (isRunning) {
    return (
      <div className="space-y-2.5">
        {/* Live active resource indicators */}
        <div className="flex flex-wrap items-center justify-center gap-1.5">
          {snapshot.mode !== "mouse_jiggler" && (
            <>
              <StatusChip
                active={snapshot.systemAwakeActive}
                icon={Cpu}
                label="System"
              />
              <StatusChip
                active={snapshot.displayAwakeActive}
                icon={Monitor}
                label="Display"
              />
            </>
          )}
          {snapshot.mode !== "keep_awake" && (
            <StatusChip
              active={snapshot.mouseActive}
              icon={MousePointer2}
              label={`Pointer · ${snapshot.mouseMovesCount}`}
            />
          )}
        </div>

        {/* Session lifecycle controls */}
        <div className="grid grid-cols-3 gap-1.5">
          <button
            type="button"
            disabled={busy}
            onClick={snapshot.state === "paused" ? onResume : onPause}
            className="flex cursor-pointer items-center justify-center gap-1.5 rounded-xl border border-line bg-surface py-2.5 text-[12.5px] font-medium text-ink transition hover:border-line-strong hover:bg-surface-elevated disabled:opacity-50"
          >
            {snapshot.state === "paused" ? (
              <>
                <Play className="h-3.5 w-3.5 text-accent" />
                Resume
              </>
            ) : (
              <>
                <Pause className="h-3.5 w-3.5 text-amber" />
                Pause
              </>
            )}
          </button>

          <button
            type="button"
            disabled={busy}
            onClick={onStop}
            className="flex cursor-pointer items-center justify-center gap-1.5 rounded-xl border border-danger/30 bg-danger-soft py-2.5 text-[12.5px] font-medium text-danger transition hover:border-danger/50 disabled:opacity-50"
          >
            <Square className="h-3.5 w-3.5 fill-current" />
            Stop
          </button>

          <button
            type="button"
            disabled={busy}
            onClick={onRestart}
            className="flex cursor-pointer items-center justify-center gap-1.5 rounded-xl border border-line bg-surface py-2.5 text-[12.5px] font-medium text-ink-secondary transition hover:border-line-strong hover:bg-surface-elevated hover:text-ink disabled:opacity-50"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            Restart
          </button>
        </div>
      </div>
    );
  }

  // Idle / Completed / Error: quick independent toggles for selected mode
  const showPower = selectedMode === "keep_awake" || selectedMode === "combined";
  const showMouse = selectedMode === "mouse_jiggler" || selectedMode === "combined";

  return (
    <div className="space-y-2">
      {showPower && (
        <div className="grid grid-cols-2 gap-2">
          <button
            type="button"
            onClick={onToggleSystemAwake}
            className={`flex cursor-pointer items-center justify-between rounded-xl border px-3 py-2.5 text-left transition ${
              settings.preventSystemSleep
                ? "border-accent/35 bg-accent-soft/70 text-ink"
                : "border-line bg-surface text-ink-secondary hover:border-line-strong"
            }`}
          >
            <div className="flex items-center gap-2 min-w-0">
              <Cpu
                className={`h-3.5 w-3.5 shrink-0 ${
                  settings.preventSystemSleep ? "text-accent" : "text-ink-muted"
                }`}
              />
              <span className="truncate text-[12px] font-medium">System Awake</span>
            </div>
            <span
              className={`h-2 w-2 shrink-0 rounded-full ${
                settings.preventSystemSleep ? "bg-accent" : "bg-ink-muted/40"
              }`}
            />
          </button>

          <button
            type="button"
            onClick={onToggleDisplayAwake}
            className={`flex cursor-pointer items-center justify-between rounded-xl border px-3 py-2.5 text-left transition ${
              settings.preventDisplaySleep
                ? "border-accent/35 bg-accent-soft/70 text-ink"
                : "border-line bg-surface text-ink-secondary hover:border-line-strong"
            }`}
          >
            <div className="flex items-center gap-2 min-w-0">
              <Monitor
                className={`h-3.5 w-3.5 shrink-0 ${
                  settings.preventDisplaySleep ? "text-accent" : "text-ink-muted"
                }`}
              />
              <span className="truncate text-[12px] font-medium">Display Awake</span>
            </div>
            <span
              className={`h-2 w-2 shrink-0 rounded-full ${
                settings.preventDisplaySleep ? "bg-accent" : "bg-ink-muted/40"
              }`}
            />
          </button>
        </div>
      )}

      {showMouse && (
        <button
          type="button"
          onClick={onOpenMouseSettings}
          className="flex w-full cursor-pointer items-center justify-between rounded-xl border border-line bg-surface px-3 py-2 text-[12px] text-ink-secondary transition hover:border-line-strong hover:text-ink"
        >
          <span className="flex items-center gap-2">
            <MousePointer2 className="h-3.5 w-3.5 text-accent" />
            <span className="font-medium text-ink">
              {formatPatternLabel(settings.movementPattern)}
            </span>
          </span>
          <span className="tabular-nums text-ink-muted">
            {settings.movementDistancePx}px · every {settings.movementIntervalSeconds}s
          </span>
        </button>
      )}
    </div>
  );
}

function StatusChip({
  active,
  icon: Icon,
  label,
}: {
  active: boolean;
  icon: typeof Cpu;
  label: string;
}) {
  return (
    <span
      className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-[11px] font-medium tabular-nums ${
        active
          ? "border-accent/35 bg-accent-soft text-accent"
          : "border-line bg-surface text-ink-muted"
      }`}
    >
      <Icon className="h-3 w-3" />
      {label}
    </span>
  );
}
