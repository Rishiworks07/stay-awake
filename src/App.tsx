import { AlertCircle, Info, X } from "lucide-react";
import { ConfirmDialog } from "./components/ui/ConfirmDialog";
import { useStayAwake } from "./hooks/useStayAwake";
import { Dashboard } from "./pages/Dashboard";
import { Settings } from "./pages/Settings";
import { Statistics } from "./pages/Statistics";
import { useAppStore } from "./stores/useAppStore";

export default function App() {
  useStayAwake();

  const view = useAppStore((s) => s.view);
  const toast = useAppStore((s) => s.toast);
  const battery = useAppStore((s) => s.battery);
  const batteryConfirmOpen = useAppStore((s) => s.batteryConfirmOpen);
  const clearToast = useAppStore((s) => s.clearToast);
  const closeBatteryConfirm = useAppStore((s) => s.closeBatteryConfirm);
  const requestStart = useAppStore((s) => s.requestStart);

  return (
    <div className="relative flex h-full w-full items-center justify-center bg-canvas">
      <div className="flex h-full w-full max-w-[520px] flex-col">
        {view === "dashboard" && <Dashboard />}
        {view === "settings" && <Settings />}
        {view === "statistics" && <Statistics />}
      </div>

      {/* Transient non-blocking toast */}
      {toast && (
        <div className="fixed bottom-12 left-1/2 z-50 w-[calc(100%-32px)] max-w-[400px] -translate-x-1/2">
          <div
            className={`flex items-start gap-2 rounded-xl border px-3 py-2.5 text-[12px] shadow-xl backdrop-blur-md ${
              toast.kind === "error"
                ? "border-danger/35 bg-surface text-ink"
                : "border-accent/35 bg-surface text-ink"
            }`}
          >
            {toast.kind === "error" ? (
              <AlertCircle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-danger" />
            ) : (
              <Info className="mt-0.5 h-3.5 w-3.5 shrink-0 text-accent" />
            )}
            <p className="flex-1 leading-snug">{toast.message}</p>
            <button
              type="button"
              onClick={clearToast}
              className="cursor-pointer rounded p-0.5 text-ink-muted hover:text-ink"
              aria-label="Dismiss message"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      )}

      {/* Optional battery warning dialog before long unplugged sessions */}
      <ConfirmDialog
        open={batteryConfirmOpen}
        title="Running on battery power"
        description={`Your laptop is unplugged${
          battery?.percentage != null ? ` (${battery.percentage}% remaining)` : ""
        }. Keeping it awake for a long session may drain the battery faster.`}
        confirmLabel="Start Anyway"
        cancelLabel="Cancel"
        onCancel={closeBatteryConfirm}
        onConfirm={() => void requestStart(true)}
      />
    </div>
  );
}
