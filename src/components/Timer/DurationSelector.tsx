import { useState } from "react";
import { Infinity as InfinityIcon, SlidersHorizontal } from "lucide-react";

interface DurationSelectorProps {
  value: number | null;
  disabled?: boolean;
  onChange: (seconds: number | null) => void;
}

const PRESETS: Array<{ label: string; seconds: number | null }> = [
  { label: "15m", seconds: 900 },
  { label: "30m", seconds: 1800 },
  { label: "45m", seconds: 2700 },
  { label: "1h", seconds: 3600 },
  { label: "2h", seconds: 7200 },
  { label: "4h", seconds: 14400 },
  { label: "Unlimited", seconds: null },
];

export function DurationSelector({ value, disabled, onChange }: DurationSelectorProps) {
  const [customOpen, setCustomOpen] = useState(false);
  const [customMinutes, setCustomMinutes] = useState("90");

  const isPreset = PRESETS.some((p) => p.seconds === value);

  const applyCustom = () => {
    const parsed = Number.parseInt(customMinutes, 10);
    if (Number.isFinite(parsed) && parsed >= 1 && parsed <= 10080) {
      onChange(parsed * 60);
      setCustomOpen(false);
    }
  };

  return (
    <div className="space-y-2.5">
      <div className="flex items-center justify-between px-0.5">
        <span className="text-[11px] font-semibold uppercase tracking-[0.1em] text-ink-muted">
          Session Duration
        </span>
        {!isPreset && value !== null && (
          <span className="text-[11px] font-medium text-accent tabular-nums">
            Custom · {Math.round(value / 60)}m
          </span>
        )}
      </div>

      <div className="grid grid-cols-4 gap-1.5">
        {PRESETS.map((preset) => {
          const selected = value === preset.seconds && !customOpen;
          return (
            <button
              key={preset.label}
              type="button"
              disabled={disabled}
              onClick={() => {
                setCustomOpen(false);
                onChange(preset.seconds);
              }}
              className={`flex cursor-pointer items-center justify-center gap-1 rounded-xl border py-2 text-[12px] font-medium transition-all duration-150 tabular-nums disabled:cursor-not-allowed disabled:opacity-45 ${
                selected
                  ? "border-accent/45 bg-accent-soft text-accent"
                  : "border-line bg-surface text-ink-secondary hover:border-line-strong hover:text-ink"
              }`}
            >
              {preset.seconds === null && <InfinityIcon className="h-3.5 w-3.5" />}
              <span>{preset.seconds === null ? "∞" : preset.label}</span>
            </button>
          );
        })}

        <button
          type="button"
          disabled={disabled}
          onClick={() => {
            if (!customOpen && value !== null) {
              setCustomMinutes(String(Math.max(1, Math.round(value / 60))));
            }
            setCustomOpen((v) => !v);
          }}
          className={`flex cursor-pointer items-center justify-center gap-1 rounded-xl border py-2 text-[12px] font-medium transition-all duration-150 disabled:cursor-not-allowed disabled:opacity-45 ${
            customOpen || !isPreset
              ? "border-accent/45 bg-accent-soft text-accent"
              : "border-line bg-surface text-ink-secondary hover:border-line-strong hover:text-ink"
          }`}
        >
          <SlidersHorizontal className="h-3 w-3" />
          <span>Custom</span>
        </button>
      </div>

      {customOpen && !disabled && (
        <div className="flex items-center gap-2 rounded-xl border border-line-strong bg-surface p-2.5">
          <label className="text-[12px] text-ink-secondary" htmlFor="custom-minutes-input">
            Minutes
          </label>
          <input
            id="custom-minutes-input"
            type="number"
            min={1}
            max={10080}
            value={customMinutes}
            onChange={(e) => setCustomMinutes(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") applyCustom();
            }}
            className="w-full rounded-lg border border-line bg-surface-elevated px-2.5 py-1.5 text-[12.5px] text-ink tabular-nums focus:border-accent/60 focus:outline-none"
          />
          <button
            type="button"
            onClick={applyCustom}
            className="cursor-pointer rounded-lg bg-accent px-3 py-1.5 text-[12px] font-semibold text-accent-ink transition hover:opacity-90"
          >
            Set
          </button>
        </div>
      )}
    </div>
  );
}
