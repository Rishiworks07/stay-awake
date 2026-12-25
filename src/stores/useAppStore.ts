import { create } from "zustand";
import { api, extractErrorMessage } from "../services/api";
import type {
  AppSettings,
  AppView,
  BatteryStatus,
  PlatformCapabilities,
  SessionMode,
  SessionSnapshot,
  SessionStats,
  SettingsTab,
} from "../types";

const DEFAULT_SETTINGS: AppSettings = {
  launchAtStartup: false,
  minimizeToTray: true,
  startMinimized: false,
  notificationsEnabled: true,
  theme: "dark",
  preventSystemSleep: true,
  preventDisplaySleep: true,
  defaultDurationSeconds: 3600,
  movementIntervalSeconds: 30,
  movementDistancePx: 4,
  movementPattern: "micro",
  restoreCursor: true,
  globalShortcutEnabled: false,
  globalShortcut: "Ctrl+Shift+A",
  pauseShortcut: "Ctrl+Shift+P",
  stopShortcut: "Ctrl+Shift+S",
  lowBatteryWarningEnabled: true,
  lowBatteryThreshold: 20,
  warnLongBatterySession: true,
};

const DEFAULT_SNAPSHOT: SessionSnapshot = {
  state: "idle",
  mode: "keep_awake",
  systemAwakeActive: false,
  displayAwakeActive: false,
  mouseActive: false,
  mouseMovesCount: 0,
  lastMouseMoveAt: null,
  startedAt: null,
  totalDurationSeconds: 3600,
  elapsedSeconds: 0,
  remainingSeconds: 3600,
  activePowerBackends: [],
  statusMessage: null,
  lastError: null,
};

interface AppStore {
  initialized: boolean;
  view: AppView;
  settingsTab: SettingsTab;
  snapshot: SessionSnapshot;
  settings: AppSettings;
  capabilities: PlatformCapabilities | null;
  battery: BatteryStatus | null;
  stats: SessionStats | null;
  selectedMode: SessionMode;
  selectedDurationSeconds: number | null;
  busy: boolean;
  toast: { kind: "error" | "info"; message: string } | null;
  batteryConfirmOpen: boolean;

  setView: (view: AppView) => void;
  setSettingsTab: (tab: SettingsTab) => void;
  setSelectedMode: (mode: SessionMode) => void;
  setSelectedDuration: (seconds: number | null) => void;
  clearToast: () => void;
  showToast: (kind: "error" | "info", message: string) => void;
  closeBatteryConfirm: () => void;

  hydrate: () => Promise<void>;
  refreshStats: () => Promise<void>;
  clearStats: () => Promise<void>;
  applySnapshot: (snap: SessionSnapshot) => void;
  applyCapabilities: (caps: PlatformCapabilities) => void;
  applyBattery: (bat: BatteryStatus) => void;
  saveSettings: (patch: Partial<AppSettings>) => Promise<void>;

  requestStart: (skipBatteryPrompt?: boolean) => Promise<void>;
  pause: () => Promise<void>;
  resume: () => Promise<void>;
  stop: () => Promise<void>;
  restart: () => Promise<void>;
  requestMousePermission: () => Promise<void>;
  revokeMousePermission: () => Promise<void>;
}

export const useAppStore = create<AppStore>((set, get) => ({
  initialized: false,
  view: "dashboard",
  settingsTab: "general",
  snapshot: DEFAULT_SNAPSHOT,
  settings: DEFAULT_SETTINGS,
  capabilities: null,
  battery: null,
  stats: null,
  selectedMode: "keep_awake",
  selectedDurationSeconds: 3600,
  busy: false,
  toast: null,
  batteryConfirmOpen: false,

  setView: (view) => {
    set({ view });
    if (view === "statistics") {
      void get().refreshStats();
    }
  },
  setSettingsTab: (settingsTab) => set({ settingsTab }),
  setSelectedMode: (selectedMode) => set({ selectedMode }),
  setSelectedDuration: (selectedDurationSeconds) => {
    set({ selectedDurationSeconds });
    void get().saveSettings({ defaultDurationSeconds: selectedDurationSeconds });
  },
  clearToast: () => set({ toast: null }),
  showToast: (kind, message) => set({ toast: { kind, message } }),
  closeBatteryConfirm: () => set({ batteryConfirmOpen: false }),

  hydrate: async () => {
    try {
      const [snapshot, settings, capabilities, battery, stats] = await Promise.all([
        api.getSnapshot(),
        api.getSettings(),
        api.getCapabilities(),
        api.getBattery(),
        api.getStats(),
      ]);
      const isRunning = snapshot.state === "active" || snapshot.state === "paused";
      set({
        initialized: true,
        snapshot,
        settings,
        capabilities,
        battery,
        stats,
        selectedMode: isRunning ? snapshot.mode : "keep_awake",
        selectedDurationSeconds: isRunning
          ? snapshot.totalDurationSeconds
          : settings.defaultDurationSeconds,
      });
    } catch (err) {
      set({
        initialized: true,
        toast: { kind: "error", message: extractErrorMessage(err) },
      });
    }
  },

  refreshStats: async () => {
    try {
      const stats = await api.getStats();
      set({ stats });
    } catch (err) {
      set({ toast: { kind: "error", message: extractErrorMessage(err) } });
    }
  },

  clearStats: async () => {
    try {
      const stats = await api.clearStats();
      set({ stats, toast: { kind: "info", message: "Local session history cleared." } });
    } catch (err) {
      set({ toast: { kind: "error", message: extractErrorMessage(err) } });
    }
  },

  applySnapshot: (snapshot) => {
    const prev = get().snapshot;
    set({ snapshot });
    if (
      prev.state !== snapshot.state &&
      (snapshot.state === "completed" || snapshot.state === "idle")
    ) {
      void get().refreshStats();
    }
  },

  applyCapabilities: (capabilities) => set({ capabilities }),
  applyBattery: (battery) => set({ battery }),

  saveSettings: async (patch) => {
    const next = { ...get().settings, ...patch };
    set({ settings: next });
    try {
      const saved = await api.updateSettings(next);
      set({ settings: saved });
    } catch (err) {
      set({ toast: { kind: "error", message: extractErrorMessage(err) } });
      try {
        const reloaded = await api.getSettings();
        set({ settings: reloaded });
      } catch {
        // Keep current error toast
      }
    }
  },

  requestStart: async (skipBatteryPrompt = false) => {
    const { selectedMode, selectedDurationSeconds, settings, battery } = get();

    // Warn gently on long/unlimited sessions while unplugged (never blocks if user confirms).
    const isLongSession =
      selectedDurationSeconds === null || selectedDurationSeconds >= 3600;
    if (
      !skipBatteryPrompt &&
      settings.warnLongBatterySession &&
      battery?.hasBattery &&
      !battery.acConnected &&
      !battery.charging &&
      isLongSession
    ) {
      set({ batteryConfirmOpen: true });
      return;
    }

    set({ busy: true, batteryConfirmOpen: false, toast: null });
    try {
      const snap = await api.startSession({
        mode: selectedMode,
        durationSeconds: selectedDurationSeconds,
        preventSystemSleep: settings.preventSystemSleep,
        preventDisplaySleep: settings.preventDisplaySleep,
      });
      set({ snapshot: snap, busy: false });
    } catch (err) {
      set({
        busy: false,
        toast: { kind: "error", message: extractErrorMessage(err) },
      });
    }
  },

  pause: async () => {
    set({ busy: true });
    try {
      const snap = await api.pauseSession();
      set({ snapshot: snap, busy: false });
    } catch (err) {
      set({
        busy: false,
        toast: { kind: "error", message: extractErrorMessage(err) },
      });
    }
  },

  resume: async () => {
    set({ busy: true });
    try {
      const snap = await api.resumeSession();
      set({ snapshot: snap, busy: false });
    } catch (err) {
      set({
        busy: false,
        toast: { kind: "error", message: extractErrorMessage(err) },
      });
    }
  },

  stop: async () => {
    set({ busy: true });
    try {
      const snap = await api.stopSession();
      set({ snapshot: snap, busy: false });
    } catch (err) {
      set({
        busy: false,
        toast: { kind: "error", message: extractErrorMessage(err) },
      });
    }
  },

  restart: async () => {
    set({ busy: true, toast: null });
    try {
      const snap = await api.restartSession();
      set({ snapshot: snap, busy: false });
    } catch (err) {
      set({
        busy: false,
        toast: { kind: "error", message: extractErrorMessage(err) },
      });
    }
  },

  requestMousePermission: async () => {
    set({ busy: true, toast: null });
    try {
      const caps = await api.requestMousePermission();
      set({
        capabilities: caps,
        busy: false,
        toast: { kind: "info", message: "Pointer access granted for Stay Awake." },
      });
    } catch (err) {
      set({
        busy: false,
        toast: { kind: "error", message: extractErrorMessage(err) },
      });
      try {
        set({ capabilities: await api.getCapabilities() });
      } catch {
        // ignore
      }
    }
  },

  revokeMousePermission: async () => {
    set({ busy: true });
    try {
      const caps = await api.revokeMousePermission();
      set({
        capabilities: caps,
        busy: false,
        toast: { kind: "info", message: "Pointer permission revoked and session closed." },
      });
    } catch (err) {
      set({
        busy: false,
        toast: { kind: "error", message: extractErrorMessage(err) },
      });
    }
  },
}));
