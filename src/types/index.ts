export type SessionMode = "keep_awake" | "mouse_jiggler" | "combined";

export type SessionState =
  | "idle"
  | "active"
  | "paused"
  | "completed"
  | "unsupported"
  | "permission_required"
  | "error";

export type MovementPattern = "micro" | "horizontal" | "vertical" | "randomized";

export type ThemeMode = "dark" | "light" | "system";

export type MouseSupportStatus =
  | "ready"
  | "permission_required"
  | "permission_denied"
  | "unsupported";

export interface AppSettings {
  launchAtStartup: boolean;
  minimizeToTray: boolean;
  startMinimized: boolean;
  notificationsEnabled: boolean;
  theme: ThemeMode;
  preventSystemSleep: boolean;
  preventDisplaySleep: boolean;
  defaultDurationSeconds: number | null;
  movementIntervalSeconds: number;
  movementDistancePx: number;
  movementPattern: MovementPattern;
  restoreCursor: boolean;
  globalShortcutEnabled: boolean;
  globalShortcut: string;
  pauseShortcut: string;
  stopShortcut: string;
  lowBatteryWarningEnabled: boolean;
  lowBatteryThreshold: number;
  warnLongBatterySession: boolean;
  waylandRestoreToken?: string | null;
}

export interface PlatformCapabilities {
  os: string;
  displayServer: string;
  desktopEnvironment: string;
  powerSupported: boolean;
  powerBackends: string[];
  displaySleepSupported: boolean;
  mouseBackend: string;
  mouseStatus: MouseSupportStatus;
  mouseMessage: string;
  shortcutBackend: string;
  shortcutSupported: boolean;
  shortcutActive: boolean;
  shortcutMessage: string;
  traySupported: boolean;
}

export interface BatteryStatus {
  hasBattery: boolean;
  percentage: number | null;
  charging: boolean;
  acConnected: boolean;
  stateLabel: string;
  timeRemainingMinutes: number | null;
}

export interface SessionSnapshot {
  state: SessionState;
  mode: SessionMode;
  systemAwakeActive: boolean;
  displayAwakeActive: boolean;
  mouseActive: boolean;
  mouseMovesCount: number;
  lastMouseMoveAt: string | null;
  startedAt: string | null;
  totalDurationSeconds: number | null;
  elapsedSeconds: number;
  remainingSeconds: number | null;
  activePowerBackends: string[];
  statusMessage: string | null;
  lastError: string | null;
}

export interface SessionRecord {
  id: number;
  startedAt: string;
  endedAt: string;
  durationSeconds: number;
  mode: SessionMode;
  completed: boolean;
}

export interface DailyUsage {
  date: string;
  totalSeconds: number;
  sessionCount: number;
}

export interface SessionStats {
  totalSessions: number;
  totalKeepAwakeSeconds: number;
  totalMouseSessions: number;
  totalCombinedSessions: number;
  averageDurationSeconds: number;
  lastSession: SessionRecord | null;
  recentSessions: SessionRecord[];
  dailyUsage: DailyUsage[];
}

export interface StartSessionRequest {
  mode: SessionMode;
  durationSeconds: number | null;
  preventSystemSleep: boolean;
  preventDisplaySleep: boolean;
}

export interface CommandError {
  code: string;
  message: string;
}

export type AppView = "dashboard" | "settings" | "statistics";
export type SettingsTab = "general" | "awake" | "mouse" | "shortcuts" | "battery" | "privacy";
