import { BarChart3, Settings } from "lucide-react";
import { ModeSelector } from "../components/ModeSelector/ModeSelector";
import { BatteryIndicator } from "../components/SessionStatus/BatteryIndicator";
import { CompatibilityBanner } from "../components/SessionStatus/CompatibilityBanner";
import { SessionControls } from "../components/SessionStatus/SessionControls";
import { DurationSelector } from "../components/Timer/DurationSelector";
import { PowerToggle } from "../components/Toggle/PowerToggle";
import { TrayStatusPill } from "../components/TrayControls/TrayStatusPill";
import { useAppStore } from "../stores/useAppStore";

export function Dashboard() {
  const snapshot = useAppStore((s) => s.snapshot);
  const settings = useAppStore((s) => s.settings);
  const capabilities = useAppStore((s) => s.capabilities);
  const battery = useAppStore((s) => s.battery);
  const selectedMode = useAppStore((s) => s.selectedMode);
  const selectedDurationSeconds = useAppStore((s) => s.selectedDurationSeconds);
  const busy = useAppStore((s) => s.busy);

  const setView = useAppStore((s) => s.setView);
  const setSettingsTab = useAppStore((s) => s.setSettingsTab);
  const setSelectedMode = useAppStore((s) => s.setSelectedMode);
  const setSelectedDuration = useAppStore((s) => s.setSelectedDuration);
  const saveSettings = useAppStore((s) => s.saveSettings);
  const requestStart = useAppStore((s) => s.requestStart);
  const pause = useAppStore((s) => s.pause);
  const resume = useAppStore((s) => s.resume);
  const stop = useAppStore((s) => s.stop);
  const restart = useAppStore((s) => s.restart);
  const requestMousePermission = useAppStore((s) => s.requestMousePermission);

  const isRunning = snapshot.state === "active" || snapshot.state === "paused";
  const effectiveMode = isRunning ? snapshot.mode : selectedMode;

  const dotColor =
    snapshot.state === "active"
      ? "bg-accent"
      : snapshot.state === "paused"
        ? "bg-amber"
        : snapshot.state === "error" ||
            snapshot.state === "permission_required" ||
            snapshot.state === "unsupported"
          ? "bg-danger"
          : "bg-ink-muted/50";

  const statusText =
    snapshot.state === "active"
      ? "Ready"
      : snapshot.state === "paused"
        ? "Paused"
        : snapshot.state === "completed"
          ? "Done"
          : "Standby";

  return (
    <div className="flex h-full flex-col justify-between px-5 pb-3.5 pt-4">
      {/* Header */}
      <header className="flex items-center justify-between">
        <div className="flex items-center gap-2.5">
          <div className="flex h-8 w-8 items-center justify-center rounded-xl border border-line-strong bg-surface shadow-sm">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none">
              <path
                d="M12 3.5v7"
                stroke="var(--sa-accent)"
                strokeWidth="2.4"
                strokeLinecap="round"
              />
              <path
                d="M17.2 7.2a6.9 6.9 0 1 1-10.4 0"
                stroke="var(--sa-accent)"
                strokeWidth="2.2"
                strokeLinecap="round"
              />
              <circle cx="12" cy="14" r="1.4" fill="var(--sa-ink)" />
            </svg>
          </div>
          <div>
            <h1 className="text-[14.5px] font-semibold leading-tight tracking-tight text-ink">
              Stay Awake
            </h1>
            <div className="mt-0.5 flex items-center gap-1.5 text-[11px] text-ink-muted">
              <span className={`h-1.5 w-1.5 rounded-full ${dotColor}`} />
              <span>{statusText}</span>
            </div>
          </div>
        </div>

        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => setView("statistics")}
            aria-label="Session statistics"
            title="Statistics"
            className="flex h-8 w-8 cursor-pointer items-center justify-center rounded-xl border border-transparent text-ink-secondary transition hover:border-line hover:bg-surface hover:text-ink"
          >
            <BarChart3 className="h-[17px] w-[17px]" strokeWidth={1.85} />
          </button>
          <button
            type="button"
            onClick={() => setView("settings")}
            aria-label="Open settings"
            title="Settings"
            className="flex h-8 w-8 cursor-pointer items-center justify-center rounded-xl border border-transparent text-ink-secondary transition hover:border-line hover:bg-surface hover:text-ink"
          >
            <Settings className="h-[17px] w-[17px]" strokeWidth={1.85} />
          </button>
        </div>
      </header>

      {/* Main Content */}
      <main className="sa-scroll flex flex-1 flex-col justify-center gap-4 py-2">
        <PowerToggle
          snapshot={snapshot}
          selectedMode={effectiveMode}
          selectedDurationSeconds={selectedDurationSeconds}
          busy={busy}
          onToggle={() => {
            if (isRunning) {
              void stop();
            } else {
              void requestStart();
            }
          }}
        />

        <ModeSelector
          value={effectiveMode}
          disabled={isRunning || busy}
          capabilities={capabilities}
          onChange={(mode) => setSelectedMode(mode)}
        />

        <CompatibilityBanner
          capabilities={capabilities}
          selectedMode={effectiveMode}
          snapshot={snapshot}
          busy={busy}
          onGrantPermission={() => void requestMousePermission()}
          onSwitchToKeepAwake={() => setSelectedMode("keep_awake")}
        />

        <SessionControls
          snapshot={snapshot}
          selectedMode={effectiveMode}
          settings={settings}
          busy={busy}
          onPause={() => void pause()}
          onResume={() => void resume()}
          onStop={() => void stop()}
          onRestart={() => void restart()}
          onToggleSystemAwake={() => {
            const next = !settings.preventSystemSleep;
            // Keep at least one awake target active.
            if (!next && !settings.preventDisplaySleep) {
              void saveSettings({ preventSystemSleep: false, preventDisplaySleep: true });
            } else {
              void saveSettings({ preventSystemSleep: next });
            }
          }}
          onToggleDisplayAwake={() => {
            const next = !settings.preventDisplaySleep;
            if (!next && !settings.preventSystemSleep) {
              void saveSettings({ preventDisplaySleep: false, preventSystemSleep: true });
            } else {
              void saveSettings({ preventDisplaySleep: next });
            }
          }}
          onOpenMouseSettings={() => {
            setSettingsTab("mouse");
            setView("settings");
          }}
        />

        <DurationSelector
          value={isRunning ? snapshot.totalDurationSeconds : selectedDurationSeconds}
          disabled={isRunning || busy}
          onChange={setSelectedDuration}
        />
      </main>

      {/* Footer */}
      <footer className="flex items-center justify-between border-t border-line pt-2.5">
        <BatteryIndicator
          battery={battery}
          lowThreshold={settings.lowBatteryThreshold}
          lowWarningEnabled={settings.lowBatteryWarningEnabled}
        />

        <div className="flex items-center gap-2">
          <TrayStatusPill snapshot={snapshot} capabilities={capabilities} />
          <span className="text-[11px] text-ink-muted tabular-nums">v1.0.0</span>
        </div>
      </footer>
    </div>
  );
}
