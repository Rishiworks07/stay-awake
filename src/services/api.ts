import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppSettings,
  BatteryStatus,
  CommandError,
  PlatformCapabilities,
  SessionSnapshot,
  SessionStats,
  StartSessionRequest,
} from "../types";

export const api = {
  getSnapshot: () => invoke<SessionSnapshot>("get_snapshot"),
  getCapabilities: () => invoke<PlatformCapabilities>("get_capabilities"),
  getBattery: () => invoke<BatteryStatus>("get_battery"),
  getSettings: () => invoke<AppSettings>("get_settings"),
  updateSettings: (settings: AppSettings) =>
    invoke<AppSettings>("update_settings", { settings }),
  getStats: () => invoke<SessionStats>("get_stats"),
  clearStats: () => invoke<SessionStats>("clear_stats"),
  startSession: (request: StartSessionRequest) =>
    invoke<SessionSnapshot>("start_session", { request }),
  pauseSession: () => invoke<SessionSnapshot>("pause_session"),
  resumeSession: () => invoke<SessionSnapshot>("resume_session"),
  stopSession: () => invoke<SessionSnapshot>("stop_session"),
  restartSession: () => invoke<SessionSnapshot>("restart_session"),
  requestMousePermission: () =>
    invoke<PlatformCapabilities>("request_mouse_permission"),
  revokeMousePermission: () =>
    invoke<PlatformCapabilities>("revoke_mouse_permission"),
  applyGlobalShortcuts: () =>
    invoke<PlatformCapabilities>("apply_global_shortcuts"),

  onSessionChanged: (cb: (snap: SessionSnapshot) => void): Promise<UnlistenFn> =>
    listen<SessionSnapshot>("session-changed", (e) => cb(e.payload)),
  onCapabilitiesChanged: (
    cb: (caps: PlatformCapabilities) => void
  ): Promise<UnlistenFn> =>
    listen<PlatformCapabilities>("capabilities-changed", (e) => cb(e.payload)),
  onBatteryChanged: (cb: (bat: BatteryStatus) => void): Promise<UnlistenFn> =>
    listen<BatteryStatus>("battery-changed", (e) => cb(e.payload)),
  onAppError: (cb: (err: CommandError) => void): Promise<UnlistenFn> =>
    listen<CommandError>("app-error", (e) => cb(e.payload)),
};

export function extractErrorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err && typeof err === "object" && "message" in err) {
    const msg = (err as { message?: unknown }).message;
    if (typeof msg === "string" && msg.length > 0) return msg;
  }
  return "An unexpected error occurred.";
}
