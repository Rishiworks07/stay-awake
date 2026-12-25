import { useState } from "react";
import { ShieldCheck, X } from "lucide-react";
import type { PlatformCapabilities, SessionSnapshot } from "../../types";

interface TrayStatusPillProps {
  snapshot: SessionSnapshot;
  capabilities: PlatformCapabilities | null;
}

export function TrayStatusPill({ snapshot, capabilities }: TrayStatusPillProps) {
  const [open, setOpen] = useState(false);

  return (
    <div className="relative">
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        className="inline-flex cursor-pointer items-center gap-1 rounded-md px-1.5 py-0.5 text-[11px] text-ink-muted transition hover:bg-surface-elevated hover:text-ink-secondary"
        title="Inspect active OS backends"
      >
        <ShieldCheck className="h-3 w-3" />
        <span>Tray</span>
      </button>

      {open && (
        <div className="absolute bottom-7 left-1/2 z-40 w-[260px] -translate-x-1/2 rounded-xl border border-line-strong bg-surface p-3 shadow-2xl">
          <div className="flex items-center justify-between">
            <span className="text-[11.5px] font-semibold text-ink">
              System Integration
            </span>
            <button
              type="button"
              onClick={() => setOpen(false)}
              className="cursor-pointer rounded p-0.5 text-ink-muted hover:text-ink"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
          <div className="mt-2 space-y-1.5 text-[11px] text-ink-secondary">
            <div className="flex justify-between gap-2">
              <span className="text-ink-muted">Session</span>
              <span className="truncate font-medium text-ink capitalize">
                {capabilities?.displayServer ?? "—"} ·{" "}
                {capabilities?.desktopEnvironment ?? "—"}
              </span>
            </div>
            <div className="flex justify-between gap-2">
              <span className="text-ink-muted">Pointer</span>
              <span className="truncate font-medium text-ink">
                {capabilities?.mouseBackend ?? "—"}
              </span>
            </div>
            <div>
              <span className="text-ink-muted">Active locks</span>
              <p className="mt-0.5 text-ink">
                {snapshot.activePowerBackends.length > 0
                  ? snapshot.activePowerBackends.join(", ")
                  : "None (normal sleep active)"}
              </p>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
