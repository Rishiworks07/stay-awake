import { AlertTriangle, Check, Infinity as InfinityIcon, Pause, Power, ShieldAlert } from "lucide-react";
import type { SessionMode, SessionSnapshot } from "../../types";
import { formatCountdown, formatModeLabel } from "../../utils/format";

interface PowerToggleProps {
  snapshot: SessionSnapshot;
  selectedMode: SessionMode;
  selectedDurationSeconds: number | null;
  busy: boolean;
  onToggle: () => void;
}

export function PowerToggle({
  snapshot,
  selectedMode,
  selectedDurationSeconds,
  busy,
  onToggle,
}: PowerToggleProps) {
  const { state, totalDurationSeconds, remainingSeconds, elapsedSeconds } = snapshot;

  const isActive = state === "active";
  const isPaused = state === "paused";
  const isCompleted = state === "completed";
  const isProblem =
    state === "error" || state === "permission_required" || state === "unsupported";

  // SVG progress arc geometry
  const size = 188;
  const stroke = 5;
  const radius = (size - stroke * 2) / 2;
  const circumference = 2 * Math.PI * radius;

  let progress = 0;
  if ((isActive || isPaused) && totalDurationSeconds && remainingSeconds !== null) {
    progress = Math.max(0, Math.min(1, remainingSeconds / totalDurationSeconds));
  } else if (isActive || isPaused) {
    progress = 1;
  } else if (isCompleted) {
    progress = 1;
  }

  const dashOffset = circumference * (1 - progress);

  const ringColor = isActive
    ? "var(--sa-accent)"
    : isPaused
      ? "var(--sa-amber)"
      : isProblem
        ? "var(--sa-danger)"
        : isCompleted
          ? "var(--sa-accent)"
          : "var(--sa-ring-track)";

  const glowColor = isActive
    ? "var(--sa-glow-active)"
    : isPaused
      ? "var(--sa-glow-paused)"
      : isProblem
        ? "var(--sa-glow-error)"
        : "transparent";

  const activeModeLabel = formatModeLabel(isActive || isPaused ? snapshot.mode : selectedMode);

  const stateLabel = isActive
    ? "Active"
    : isPaused
      ? "Paused"
      : isCompleted
        ? "Completed"
        : state === "permission_required"
          ? "Permission Required"
          : state === "unsupported"
            ? "Unsupported"
            : state === "error"
              ? "Error"
              : "Idle";

  const stateTone = isActive
    ? "text-accent"
    : isPaused
      ? "text-amber"
      : isProblem
        ? "text-danger"
        : isCompleted
          ? "text-accent"
          : "text-ink-muted";

  return (
    <div className="relative flex flex-col items-center justify-center py-3">
      {/* Ambient radial glow strictly reflecting true live state */}
      <div
        className="pointer-events-none absolute h-[240px] w-[240px] rounded-full blur-[54px] transition-all duration-700"
        style={{ background: glowColor }}
      />

      <div className="relative flex items-center justify-center" style={{ width: size, height: size }}>
        {/* Breathing outer halo when actively inhibiting */}
        {isActive && (
          <div
            className="sa-pulse-ring pointer-events-none absolute inset-[-10px] rounded-full border border-accent/35"
          />
        )}

        {/* Progress ring */}
        <svg
          width={size}
          height={size}
          viewBox={`0 0 ${size} ${size}`}
          className="pointer-events-none absolute inset-0 -rotate-90"
        >
          <circle
            cx={size / 2}
            cy={size / 2}
            r={radius}
            fill="none"
            stroke="var(--sa-ring-track)"
            strokeWidth={stroke}
          />
          <circle
            cx={size / 2}
            cy={size / 2}
            r={radius}
            fill="none"
            stroke={ringColor}
            strokeWidth={stroke}
            strokeLinecap="round"
            strokeDasharray={circumference}
            strokeDashoffset={dashOffset}
            className="transition-[stroke-dashoffset,stroke] duration-700 ease-out"
          />
        </svg>

        {/* Central tactile button */}
        <button
          type="button"
          disabled={busy}
          onClick={onToggle}
          aria-label={isActive || isPaused ? "Stop session" : "Start session"}
          className={`group relative flex h-[152px] w-[152px] cursor-pointer flex-col items-center justify-center rounded-full border transition-all duration-300 focus:outline-none focus-visible:ring-2 focus-visible:ring-accent/70 active:scale-[0.97] disabled:cursor-wait disabled:opacity-75 ${
            isActive
              ? "border-accent/45 bg-surface shadow-[0_12px_40px_-10px_var(--sa-glow-active)]"
              : isPaused
                ? "border-amber/40 bg-surface shadow-[0_12px_36px_-12px_var(--sa-glow-paused)]"
                : isProblem
                  ? "border-danger/40 bg-surface shadow-[0_12px_36px_-12px_var(--sa-glow-error)]"
                  : "border-line-strong bg-surface shadow-[0_12px_32px_-16px_rgba(0,0,0,0.45)] hover:border-accent/40 hover:bg-surface-elevated"
          }`}
        >
          <div
            className={`mb-2 flex h-12 w-12 items-center justify-center rounded-full transition-colors duration-300 ${
              isActive
                ? "bg-accent-soft text-accent"
                : isPaused
                  ? "bg-amber-soft text-amber"
                  : isProblem
                    ? "bg-danger-soft text-danger"
                    : isCompleted
                      ? "bg-accent-soft text-accent"
                      : "bg-surface-elevated text-ink-secondary group-hover:text-accent"
            }`}
          >
            {isPaused ? (
              <Pause className="h-6 w-6" strokeWidth={2} />
            ) : isCompleted ? (
              <Check className="h-6 w-6" strokeWidth={2.2} />
            ) : state === "permission_required" ? (
              <ShieldAlert className="h-6 w-6" strokeWidth={2} />
            ) : isProblem ? (
              <AlertTriangle className="h-6 w-6" strokeWidth={2} />
            ) : (
              <Power className="h-6 w-6" strokeWidth={2} />
            )}
          </div>

          <span className={`text-[12px] font-semibold uppercase tracking-[0.14em] ${stateTone}`}>
            {isActive ? "ON" : isPaused ? "Paused" : isCompleted ? "Done" : "OFF"}
          </span>

          <span className="mt-0.5 text-[11px] font-medium text-ink-muted">
            {isActive || isPaused ? "Tap to stop" : "Tap to start"}
          </span>
        </button>
      </div>

      {/* Countdown & mode readout */}
      <div className="mt-4 flex flex-col items-center text-center">
        <div className="flex items-center gap-2 text-[32px] font-semibold leading-none tracking-tight text-ink tabular-nums">
          {isActive || isPaused ? (
            remainingSeconds !== null ? (
              formatCountdown(remainingSeconds)
            ) : (
              <span className="flex items-center gap-2 text-[26px]">
                <InfinityIcon className="h-6 w-6 text-accent" strokeWidth={2} />
                {formatCountdown(elapsedSeconds)}
              </span>
            )
          ) : selectedDurationSeconds !== null ? (
            <span className="text-ink-secondary">{formatCountdown(selectedDurationSeconds)}</span>
          ) : (
            <span className="flex items-center gap-2 text-[24px] text-ink-secondary">
              <InfinityIcon className="h-5 w-5" />
              Unlimited
            </span>
          )}
        </div>

        <div className="mt-2 flex items-center gap-2 text-[12px]">
          <span className={`font-medium ${stateTone}`}>{stateLabel}</span>
          <span className="text-ink-muted">·</span>
          <span className="text-ink-secondary">{activeModeLabel}</span>
        </div>
      </div>
    </div>
  );
}
