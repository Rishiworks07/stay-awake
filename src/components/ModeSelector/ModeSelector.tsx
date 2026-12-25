import { Coffee, Layers, MousePointer2 } from "lucide-react";
import type { PlatformCapabilities, SessionMode } from "../../types";

interface ModeSelectorProps {
  value: SessionMode;
  disabled?: boolean;
  capabilities: PlatformCapabilities | null;
  onChange: (mode: SessionMode) => void;
}

const MODES: Array<{
  id: SessionMode;
  label: string;
  icon: typeof Coffee;
  usesMouse: boolean;
}> = [
  { id: "keep_awake", label: "Keep Awake", icon: Coffee, usesMouse: false },
  { id: "mouse_jiggler", label: "Mouse", icon: MousePointer2, usesMouse: true },
  { id: "combined", label: "Combined", icon: Layers, usesMouse: true },
];

export function ModeSelector({
  value,
  disabled,
  capabilities,
  onChange,
}: ModeSelectorProps) {
  const mouseStatus = capabilities?.mouseStatus;
  const showDot =
    mouseStatus === "permission_required" ||
    mouseStatus === "permission_denied" ||
    mouseStatus === "unsupported";

  const dotColor =
    mouseStatus === "unsupported" || mouseStatus === "permission_denied"
      ? "bg-danger"
      : "bg-amber";

  return (
    <div
      className="grid grid-cols-3 gap-1 rounded-2xl border border-line bg-surface p-1"
      role="tablist"
      aria-label="Operating mode"
    >
      {MODES.map(({ id, label, icon: Icon, usesMouse }) => {
        const selected = value === id;
        return (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={selected}
            disabled={disabled}
            onClick={() => onChange(id)}
            className={`relative flex cursor-pointer items-center justify-center gap-1.5 rounded-xl px-2.5 py-2 text-[12.5px] font-medium transition-all duration-200 disabled:cursor-not-allowed disabled:opacity-55 ${
              selected
                ? "bg-surface-elevated text-ink shadow-sm ring-1 ring-line-strong"
                : "text-ink-secondary hover:text-ink"
            }`}
          >
            <Icon
              className={`h-3.5 w-3.5 shrink-0 ${selected ? "text-accent" : "text-ink-muted"}`}
              strokeWidth={2}
            />
            <span className="truncate">{label}</span>
            {usesMouse && showDot && (
              <span
                className={`absolute right-2 top-2 h-1.5 w-1.5 rounded-full ${dotColor}`}
                title={capabilities?.mouseMessage}
              />
            )}
          </button>
        );
      })}
    </div>
  );
}
