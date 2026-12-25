import { useState } from "react";
import {
  ArrowLeft,
  BatteryCharging,
  Coffee,
  Keyboard,
  Lock,
  MousePointer2,
  ShieldCheck,
  Sliders,
  Trash2,
} from "lucide-react";
import { ConfirmDialog } from "../components/ui/ConfirmDialog";
import { Switch } from "../components/ui/Switch";
import { useAppStore } from "../stores/useAppStore";
import type { MovementPattern, SettingsTab, ThemeMode } from "../types";

const TABS: Array<{ id: SettingsTab; label: string; icon: typeof Sliders }> = [
  { id: "general", label: "General", icon: Sliders },
  { id: "awake", label: "Awake", icon: Coffee },
  { id: "mouse", label: "Mouse", icon: MousePointer2 },
  { id: "shortcuts", label: "Keys", icon: Keyboard },
  { id: "battery", label: "Battery", icon: BatteryCharging },
  { id: "privacy", label: "Privacy", icon: Lock },
];

const PATTERNS: Array<{ id: MovementPattern; title: string; desc: string }> = [
  { id: "micro", title: "Micro Movement", desc: "Tiny nudge followed by instant restore" },
  { id: "horizontal", title: "Horizontal", desc: "Small bounded left-right motion" },
  { id: "vertical", title: "Vertical", desc: "Small bounded up-down motion" },
  { id: "randomized", title: "Randomized", desc: "Small bounded motion around origin" },
];

export function Settings() {
  const settings = useAppStore((s) => s.settings);
  const capabilities = useAppStore((s) => s.capabilities);
  const settingsTab = useAppStore((s) => s.settingsTab);
  const busy = useAppStore((s) => s.busy);
  const setView = useAppStore((s) => s.setView);
  const setSettingsTab = useAppStore((s) => s.setSettingsTab);
  const saveSettings = useAppStore((s) => s.saveSettings);
  const requestMousePermission = useAppStore((s) => s.requestMousePermission);
  const revokeMousePermission = useAppStore((s) => s.revokeMousePermission);
  const clearStats = useAppStore((s) => s.clearStats);

  const [clearConfirmOpen, setClearConfirmOpen] = useState(false);

  return (
    <div className="flex h-full flex-col px-5 pb-4 pt-4">
      {/* Header */}
      <header className="flex items-center gap-3 pb-3">
        <button
          type="button"
          onClick={() => setView("dashboard")}
          aria-label="Back to dashboard"
          className="flex h-8 w-8 cursor-pointer items-center justify-center rounded-xl border border-line bg-surface text-ink-secondary transition hover:border-line-strong hover:text-ink"
        >
          <ArrowLeft className="h-4 w-4" />
        </button>
        <div>
          <h1 className="text-[15px] font-semibold tracking-tight text-ink">Settings</h1>
          <p className="text-[11px] text-ink-muted">Stored locally on this device</p>
        </div>
      </header>

      {/* Tabs */}
      <nav className="grid grid-cols-6 gap-1 rounded-xl border border-line bg-surface p-1">
        {TABS.map(({ id, label, icon: Icon }) => {
          const active = settingsTab === id;
          return (
            <button
              key={id}
              type="button"
              onClick={() => setSettingsTab(id)}
              className={`flex cursor-pointer flex-col items-center gap-1 rounded-lg py-1.5 text-[10px] font-medium transition ${
                active
                  ? "bg-surface-elevated text-accent ring-1 ring-line-strong"
                  : "text-ink-muted hover:text-ink-secondary"
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              <span>{label}</span>
            </button>
          );
        })}
      </nav>

      {/* Content */}
      <div className="sa-scroll mt-4 flex-1 space-y-3 pr-1">
        {settingsTab === "general" && (
          <>
            <SettingCard>
              <SettingRow
                title="Launch at startup"
                description="Start Stay Awake automatically when you sign in"
              >
                <Switch
                  checked={settings.launchAtStartup}
                  onChange={(v) => void saveSettings({ launchAtStartup: v })}
                  label="Launch at startup"
                />
              </SettingRow>
              <Divider />
              <SettingRow
                title="Minimize to tray"
                description="Closing the window keeps Stay Awake in the system tray"
              >
                <Switch
                  checked={settings.minimizeToTray}
                  onChange={(v) => void saveSettings({ minimizeToTray: v })}
                  label="Minimize to tray"
                />
              </SettingRow>
              <Divider />
              <SettingRow
                title="Start minimized"
                description="Launch quietly to the tray without opening the window"
              >
                <Switch
                  checked={settings.startMinimized}
                  disabled={!settings.minimizeToTray}
                  onChange={(v) => void saveSettings({ startMinimized: v })}
                  label="Start minimized"
                />
              </SettingRow>
              <Divider />
              <SettingRow
                title="Notifications"
                description="Show desktop notifications when sessions start or complete"
              >
                <Switch
                  checked={settings.notificationsEnabled}
                  onChange={(v) => void saveSettings({ notificationsEnabled: v })}
                  label="Notifications"
                />
              </SettingRow>
            </SettingCard>

            <SettingCard>
              <div className="mb-2.5 text-[12.5px] font-medium text-ink">Appearance</div>
              <div className="grid grid-cols-3 gap-1.5">
                {(["dark", "light", "system"] as ThemeMode[]).map((mode) => (
                  <button
                    key={mode}
                    type="button"
                    onClick={() => void saveSettings({ theme: mode })}
                    className={`cursor-pointer rounded-xl border py-2 text-[12px] font-medium capitalize transition ${
                      settings.theme === mode
                        ? "border-accent/45 bg-accent-soft text-accent"
                        : "border-line bg-surface-elevated text-ink-secondary hover:text-ink"
                    }`}
                  >
                    {mode}
                  </button>
                ))}
              </div>
            </SettingCard>
          </>
        )}

        {settingsTab === "awake" && (
          <>
            <SettingCard>
              <SettingRow
                title="Prevent system sleep"
                description={
                  capabilities?.os === "windows"
                    ? "Inhibit idle sleep via Windows SetThreadExecutionState"
                    : "Inhibit idle suspend via logind / session manager"
                }
              >
                <Switch
                  checked={settings.preventSystemSleep}
                  onChange={(v) => {
                    if (!v && !settings.preventDisplaySleep) {
                      void saveSettings({
                        preventSystemSleep: false,
                        preventDisplaySleep: true,
                      });
                    } else {
                      void saveSettings({ preventSystemSleep: v });
                    }
                  }}
                  label="Prevent system sleep"
                />
              </SettingRow>
              <Divider />
              <SettingRow
                title="Keep display awake"
                description="Also stop the screen from dimming or turning off"
              >
                <Switch
                  checked={settings.preventDisplaySleep}
                  onChange={(v) => {
                    if (!v && !settings.preventSystemSleep) {
                      void saveSettings({
                        preventDisplaySleep: false,
                        preventSystemSleep: true,
                      });
                    } else {
                      void saveSettings({ preventDisplaySleep: v });
                    }
                  }}
                  label="Keep display awake"
                />
              </SettingRow>
            </SettingCard>

            <SettingCard>
              <div className="mb-2 text-[12.5px] font-medium text-ink">
                Default session duration
              </div>
              <div className="grid grid-cols-4 gap-1.5">
                {[
                  { label: "15m", v: 900 },
                  { label: "30m", v: 1800 },
                  { label: "45m", v: 2700 },
                  { label: "1h", v: 3600 },
                  { label: "2h", v: 7200 },
                  { label: "4h", v: 14400 },
                  { label: "Unlimited", v: null },
                ].map((opt) => (
                  <button
                    key={opt.label}
                    type="button"
                    onClick={() => void saveSettings({ defaultDurationSeconds: opt.v })}
                    className={`cursor-pointer rounded-lg border py-1.5 text-[11.5px] font-medium transition ${
                      settings.defaultDurationSeconds === opt.v
                        ? "border-accent/45 bg-accent-soft text-accent"
                        : "border-line bg-surface-elevated text-ink-secondary hover:text-ink"
                    }`}
                  >
                    {opt.label}
                  </button>
                ))}
              </div>
              <p className="mt-3 text-[11px] leading-relaxed text-ink-muted">
                Critical battery, thermal, lid-close, and administrator policies may still be enforced by your operating system.
              </p>
            </SettingCard>
          </>
        )}

        {settingsTab === "mouse" && (
          <>
            {/* Platform capability & consent card */}
            <SettingCard>
              <div className="flex items-start justify-between gap-3">
                <div className="min-w-0">
                  <div className="flex items-center gap-1.5 text-[12.5px] font-medium text-ink">
                    <ShieldCheck className="h-3.5 w-3.5 text-accent" />
                    <span>{capabilities?.mouseBackend ?? "Checking…"}</span>
                  </div>
                  <p className="mt-1 text-[11.5px] leading-snug text-ink-secondary">
                    {capabilities?.mouseMessage ?? "Detecting display server capabilities."}
                  </p>
                </div>
                {capabilities?.mouseStatus === "ready" &&
                  capabilities.displayServer === "wayland" && (
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => void revokeMousePermission()}
                      className="shrink-0 cursor-pointer rounded-lg border border-danger/35 bg-danger-soft px-2.5 py-1 text-[11px] font-medium text-danger transition hover:opacity-90"
                    >
                      Revoke
                    </button>
                  )}
                {(capabilities?.mouseStatus === "permission_required" ||
                  capabilities?.mouseStatus === "permission_denied") && (
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => void requestMousePermission()}
                    className="shrink-0 cursor-pointer rounded-lg bg-accent px-2.5 py-1 text-[11px] font-semibold text-accent-ink transition hover:opacity-90"
                  >
                    Grant Access
                  </button>
                )}
              </div>
            </SettingCard>

            {/* Pattern selector with animated preview */}
            <SettingCard>
              <div className="mb-2.5 flex items-center justify-between">
                <span className="text-[12.5px] font-medium text-ink">Movement Pattern</span>
                <div className="relative flex h-8 w-14 items-center justify-center rounded-lg border border-line bg-surface-elevated">
                  <div className="h-px w-8 bg-line-strong" />
                  <div className="absolute h-5 w-px bg-line-strong" />
                  <div
                    className={`absolute h-2 w-2 rounded-full bg-accent shadow-[0_0_8px_var(--sa-accent)] sa-preview-${settings.movementPattern}`}
                  />
                </div>
              </div>

              <div className="grid grid-cols-2 gap-1.5">
                {PATTERNS.map((p) => {
                  const active = settings.movementPattern === p.id;
                  return (
                    <button
                      key={p.id}
                      type="button"
                      onClick={() => void saveSettings({ movementPattern: p.id })}
                      className={`cursor-pointer rounded-xl border p-2.5 text-left transition ${
                        active
                          ? "border-accent/45 bg-accent-soft/75"
                          : "border-line bg-surface-elevated/60 hover:border-line-strong"
                      }`}
                    >
                      <div className={`text-[12px] font-medium ${active ? "text-accent" : "text-ink"}`}>
                        {p.title}
                      </div>
                      <div className="mt-0.5 text-[10.5px] leading-snug text-ink-muted">
                        {p.desc}
                      </div>
                    </button>
                  );
                })}
              </div>
            </SettingCard>

            <SettingCard>
              <SliderRow
                title="Movement interval"
                value={settings.movementIntervalSeconds}
                min={5}
                max={300}
                step={5}
                display={`${settings.movementIntervalSeconds}s`}
                onChange={(v) => void saveSettings({ movementIntervalSeconds: v })}
              />
              <Divider />
              <SliderRow
                title="Movement distance"
                value={settings.movementDistancePx}
                min={1}
                max={40}
                step={1}
                display={`${settings.movementDistancePx}px`}
                onChange={(v) => void saveSettings({ movementDistancePx: v })}
              />
              <Divider />
              <SettingRow
                title="Restore cursor position"
                description="Return the pointer to its original position after each move"
              >
                <Switch
                  checked={settings.restoreCursor}
                  onChange={(v) => void saveSettings({ restoreCursor: v })}
                  label="Restore cursor position"
                />
              </SettingRow>
            </SettingCard>
          </>
        )}

        {settingsTab === "shortcuts" && (
          <SettingCard>
            <SettingRow
              title="Enable global shortcuts"
              description={capabilities?.shortcutMessage ?? "Toggle sessions from any app"}
            >
              <Switch
                checked={settings.globalShortcutEnabled}
                disabled={!capabilities?.shortcutSupported}
                onChange={(v) => void saveSettings({ globalShortcutEnabled: v })}
                label="Enable global shortcuts"
              />
            </SettingRow>
            <Divider />
            <div className="space-y-2.5 pt-1">
              <ShortcutInput
                label="Activate / Stop"
                value={settings.globalShortcut}
                disabled={!capabilities?.shortcutSupported}
                onCommit={(v) => void saveSettings({ globalShortcut: v })}
              />
              <ShortcutInput
                label="Pause / Resume"
                value={settings.pauseShortcut}
                disabled={!capabilities?.shortcutSupported}
                onCommit={(v) => void saveSettings({ pauseShortcut: v })}
              />
              <ShortcutInput
                label="Stop session"
                value={settings.stopShortcut}
                disabled={!capabilities?.shortcutSupported}
                onCommit={(v) => void saveSettings({ stopShortcut: v })}
              />
            </div>
            <p className="mt-3 text-[11px] leading-relaxed text-ink-muted">
              Backend: {capabilities?.shortcutBackend ?? "—"}.{" "}
              {capabilities?.displayServer === "wayland"
                ? "On Wayland, your desktop environment displays a confirmation dialog to bind global shortcuts."
                : "If a shortcut conflicts with another application, pick a different key combination."}
            </p>
          </SettingCard>
        )}

        {settingsTab === "battery" && (
          <SettingCard>
            <SettingRow
              title="Warn on long battery sessions"
              description="Prompt before starting sessions ≥ 1h or unlimited while unplugged"
            >
              <Switch
                checked={settings.warnLongBatterySession}
                onChange={(v) => void saveSettings({ warnLongBatterySession: v })}
                label="Warn on long battery sessions"
              />
            </SettingRow>
            <Divider />
            <SettingRow
              title="Low-battery warning"
              description="Highlight the footer battery status below your threshold"
            >
              <Switch
                checked={settings.lowBatteryWarningEnabled}
                onChange={(v) => void saveSettings({ lowBatteryWarningEnabled: v })}
                label="Low-battery warning"
              />
            </SettingRow>
            <Divider />
            <SliderRow
              title="Low-battery threshold"
              value={settings.lowBatteryThreshold}
              min={5}
              max={50}
              step={5}
              display={`${settings.lowBatteryThreshold}%`}
              onChange={(v) => void saveSettings({ lowBatteryThreshold: v })}
            />
            <p className="mt-2.5 text-[11px] text-ink-muted">
              Stay Awake never cancels your active session automatically on battery power.
            </p>
          </SettingCard>
        )}

        {settingsTab === "privacy" && (
          <>
            <SettingCard>
              <div className="text-[12.5px] font-medium text-ink">Local-only guarantee</div>
              <p className="mt-1.5 text-[12px] leading-relaxed text-ink-secondary">
                No account, no cloud, no analytics, no telemetry, no keystroke recording, no mouse tracking, and no screenshots. All preferences and session durations stay exclusively in a local SQLite database on your machine.
              </p>
            </SettingCard>

            <SettingCard>
              <div className="mb-2 text-[12.5px] font-medium text-ink">
                System Permissions & Capabilities
              </div>
              <div className="space-y-1.5 text-[11.5px]">
                <InfoRow
                  label="Environment"
                  value={
                    capabilities
                      ? `${capabilities.displayServer} · ${capabilities.desktopEnvironment}`
                      : "—"
                  }
                />
                <InfoRow
                  label="Power backends"
                  value={capabilities?.powerBackends.join(", ") || "Unavailable"}
                />
                <InfoRow
                  label="Pointer backend"
                  value={capabilities?.mouseBackend ?? "—"}
                />
                <InfoRow
                  label="Shortcuts"
                  value={capabilities?.shortcutBackend ?? "—"}
                />
              </div>
            </SettingCard>

            <SettingCard>
              <SettingRow
                title="Clear session statistics"
                description="Permanently remove local session history from SQLite"
              >
                <button
                  type="button"
                  onClick={() => setClearConfirmOpen(true)}
                  className="inline-flex cursor-pointer items-center gap-1.5 rounded-xl border border-danger/35 bg-danger-soft px-3 py-1.5 text-[11.5px] font-medium text-danger transition hover:opacity-90"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  Clear
                </button>
              </SettingRow>
            </SettingCard>
          </>
        )}
      </div>

      <ConfirmDialog
        open={clearConfirmOpen}
        title="Clear session history?"
        description="This removes all locally recorded session statistics from SQLite. Your preferences will not be changed."
        confirmLabel="Clear History"
        danger
        onCancel={() => setClearConfirmOpen(false)}
        onConfirm={() => {
          setClearConfirmOpen(false);
          void clearStats();
        }}
      />
    </div>
  );
}

function SettingCard({ children }: { children: React.ReactNode }) {
  return (
    <div className="rounded-2xl border border-line bg-surface p-3.5">{children}</div>
  );
}

function SettingRow({
  title,
  description,
  children,
}: {
  title: string;
  description: string;
  children: React.ReactNode;
}) {
  return (
    <div className="flex items-center justify-between gap-3 py-1">
      <div className="min-w-0">
        <div className="text-[12.5px] font-medium text-ink">{title}</div>
        <div className="mt-0.5 text-[11px] leading-snug text-ink-muted">{description}</div>
      </div>
      {children}
    </div>
  );
}

function Divider() {
  return <div className="my-2.5 h-px bg-line" />;
}

function SliderRow({
  title,
  value,
  min,
  max,
  step,
  display,
  onChange,
}: {
  title: string;
  value: number;
  min: number;
  max: number;
  step: number;
  display: string;
  onChange: (value: number) => void;
}) {
  return (
    <div className="py-1">
      <div className="mb-2 flex items-center justify-between">
        <span className="text-[12.5px] font-medium text-ink">{title}</span>
        <span className="text-[12px] font-semibold text-accent tabular-nums">{display}</span>
      </div>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        className="h-1.5 w-full cursor-pointer appearance-none rounded-full bg-surface-elevated accent-[var(--sa-accent)]"
      />
    </div>
  );
}

function ShortcutInput({
  label,
  value,
  disabled,
  onCommit,
}: {
  label: string;
  value: string;
  disabled?: boolean;
  onCommit: (next: string) => void;
}) {
  const [draft, setDraft] = useState(value);
  return (
    <div className="flex items-center justify-between gap-3">
      <span className="text-[12px] text-ink-secondary">{label}</span>
      <input
        type="text"
        value={draft}
        disabled={disabled}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={() => {
          if (draft.trim() && draft.trim() !== value) {
            onCommit(draft.trim());
          }
        }}
        className="w-[140px] rounded-lg border border-line bg-surface-elevated px-2.5 py-1.5 text-center text-[11.5px] font-medium text-ink focus:border-accent/60 focus:outline-none disabled:opacity-45"
      />
    </div>
  );
}

function InfoRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-start justify-between gap-3">
      <span className="shrink-0 text-ink-muted">{label}</span>
      <span className="text-right font-medium text-ink">{value}</span>
    </div>
  );
}
