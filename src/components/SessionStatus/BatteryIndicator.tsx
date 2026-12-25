import { Battery, BatteryCharging, BatteryLow, Plug } from "lucide-react";
import type { BatteryStatus } from "../../types";
import { formatMinutesAsHours } from "../../utils/format";

interface BatteryIndicatorProps {
  battery: BatteryStatus | null;
  lowThreshold: number;
  lowWarningEnabled: boolean;
}

export function BatteryIndicator({
  battery,
  lowThreshold,
  lowWarningEnabled,
}: BatteryIndicatorProps) {
  if (!battery) {
    return <span className="text-[11.5px] text-ink-muted">Power status…</span>;
  }

  if (!battery.hasBattery) {
    return (
      <span className="inline-flex items-center gap-1.5 text-[11.5px] text-ink-secondary">
        <Plug className="h-3.5 w-3.5 text-accent" />
        AC Power
      </span>
    );
  }

  const pct = battery.percentage ?? 0;
  const isLow =
    lowWarningEnabled && !battery.charging && !battery.acConnected && pct <= lowThreshold;

  const Icon = battery.charging
    ? BatteryCharging
    : isLow
      ? BatteryLow
      : Battery;

  return (
    <span
      className={`inline-flex items-center gap-1.5 text-[11.5px] tabular-nums ${
        isLow ? "font-medium text-danger" : "text-ink-secondary"
      }`}
      title={
        battery.timeRemainingMinutes
          ? `${battery.stateLabel} · approx. ${formatMinutesAsHours(battery.timeRemainingMinutes)} remaining`
          : battery.stateLabel
      }
    >
      <Icon
        className={`h-3.5 w-3.5 ${
          isLow ? "text-danger" : battery.charging ? "text-accent" : "text-ink-muted"
        }`}
      />
      <span>{pct}%</span>
      <span className="text-ink-muted">·</span>
      <span className={isLow ? "text-danger" : "text-ink-muted"}>
        {battery.charging ? "Charging" : battery.acConnected ? "AC" : "Battery"}
      </span>
    </span>
  );
}
