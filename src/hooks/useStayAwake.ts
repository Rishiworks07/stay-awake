import { useEffect } from "react";
import { api } from "../services/api";
import { useAppStore } from "../stores/useAppStore";

export function useStayAwake() {
  const hydrate = useAppStore((s) => s.hydrate);
  const applySnapshot = useAppStore((s) => s.applySnapshot);
  const applyCapabilities = useAppStore((s) => s.applyCapabilities);
  const applyBattery = useAppStore((s) => s.applyBattery);
  const showToast = useAppStore((s) => s.showToast);
  const theme = useAppStore((s) => s.settings.theme);

  useEffect(() => {
    void hydrate();

    const cleanups: Array<() => void> = [];
    let cancelled = false;

    void Promise.all([
      api.onSessionChanged(applySnapshot),
      api.onCapabilitiesChanged(applyCapabilities),
      api.onBatteryChanged(applyBattery),
      api.onAppError((err) => showToast("error", err.message)),
    ]).then((unlisteners) => {
      if (cancelled) {
        unlisteners.forEach((u) => u());
      } else {
        cleanups.push(...unlisteners);
      }
    });

    return () => {
      cancelled = true;
      cleanups.forEach((u) => u());
    };
  }, [hydrate, applySnapshot, applyCapabilities, applyBattery, showToast]);

  useEffect(() => {
    const root = document.documentElement;
    const apply = (mode: "dark" | "light") => {
      root.classList.toggle("dark", mode === "dark");
    };

    if (theme === "system") {
      const mq = window.matchMedia("(prefers-color-scheme: dark)");
      apply(mq.matches ? "dark" : "light");
      const listener = (e: MediaQueryListEvent) => apply(e.matches ? "dark" : "light");
      mq.addEventListener("change", listener);
      return () => mq.removeEventListener("change", listener);
    }
    apply(theme);
  }, [theme]);
}
