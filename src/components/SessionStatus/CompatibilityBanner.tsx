import { AlertTriangle, ShieldCheck } from "lucide-react";
import type { PlatformCapabilities, SessionMode, SessionSnapshot } from "../../types";

interface CompatibilityBannerProps {
  capabilities: PlatformCapabilities | null;
  selectedMode: SessionMode;
  snapshot: SessionSnapshot;
  busy: boolean;
  onGrantPermission: () => void;
  onSwitchToKeepAwake: () => void;
}

export function CompatibilityBanner({
  capabilities,
  selectedMode,
  snapshot,
  busy,
  onGrantPermission,
  onSwitchToKeepAwake,
}: CompatibilityBannerProps) {
  const usesMouse = selectedMode === "mouse_jiggler" || selectedMode === "combined";
  const isErrorState =
    snapshot.state === "error" ||
    snapshot.state === "permission_required" ||
    snapshot.state === "unsupported";

  if (isErrorState && snapshot.lastError) {
    return (
      <div className="rounded-xl border border-danger/30 bg-danger-soft/75 px-3 py-2.5 text-[12px]">
        <div className="flex items-start gap-2">
          <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-danger" />
          <div className="min-w-0 flex-1 space-y-2">
            <p className="leading-snug text-ink">{snapshot.lastError}</p>
            <div className="flex flex-wrap gap-1.5">
              {capabilities?.mouseStatus !== "unsupported" &&
                snapshot.state === "permission_required" && (
                  <button
                    type="button"
                    disabled={busy}
                    onClick={onGrantPermission}
                    className="cursor-pointer rounded-lg bg-accent px-2.5 py-1 text-[11px] font-semibold text-accent-ink transition hover:opacity-90 disabled:opacity-50"
                  >
                    Grant Pointer Access
                  </button>
                )}
              <button
                type="button"
                onClick={onSwitchToKeepAwake}
                className="cursor-pointer rounded-lg border border-line-strong bg-surface px-2.5 py-1 text-[11px] font-medium text-ink transition hover:bg-surface-elevated"
              >
                Use Keep Awake
              </button>
            </div>
          </div>
        </div>
      </div>
    );
  }

  if (!usesMouse || !capabilities) return null;

  if (capabilities.mouseStatus === "unsupported") {
    return (
      <div className="rounded-xl border border-danger/30 bg-danger-soft/65 px-3 py-2 text-[11.5px] leading-snug text-ink-secondary">
        <div className="flex items-start gap-2">
          <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-danger" />
          <div className="space-y-1.5">
            <p className="text-ink">{capabilities.mouseMessage}</p>
            <button
              type="button"
              onClick={onSwitchToKeepAwake}
              className="cursor-pointer font-medium text-accent hover:underline"
            >
              Switch to Keep Awake mode
            </button>
          </div>
        </div>
      </div>
    );
  }

  if (
    capabilities.mouseStatus === "permission_required" ||
    capabilities.mouseStatus === "permission_denied"
  ) {
    return (
      <div className="flex items-center justify-between gap-2.5 rounded-xl border border-amber/30 bg-amber-soft/70 px-3 py-2 text-[11.5px]">
        <div className="flex min-w-0 items-center gap-2">
          <ShieldCheck className="h-3.5 w-3.5 shrink-0 text-amber" />
          <span className="truncate text-ink">
            Wayland pointer consent required
          </span>
        </div>
        <button
          type="button"
          disabled={busy}
          onClick={onGrantPermission}
          className="shrink-0 cursor-pointer rounded-lg bg-accent px-2.5 py-1 text-[11px] font-semibold text-accent-ink transition hover:opacity-90 disabled:opacity-50"
        >
          Grant
        </button>
      </div>
    );
  }

  return null;
}
