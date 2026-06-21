import { useMemo } from "react";
import { Pause, Play, Circle } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { api } from "@/lib/api";
import { cn } from "@/lib/utils";

/** Shows whether capture is active / paused and lets the user toggle it. */
export function CaptureStatusPill() {
  const status = useAppStore((s) => s.captureStatus);
  const refresh = useAppStore((s) => s.refreshCaptureStatus);
  const refreshSettings = useAppStore((s) => s.refreshSettings);

  const state = useMemo(() => {
    if (!status) return "active";
    if (!status.enabled) return "off";
    if (status.paused_until > status.now) return "paused";
    return "active";
  }, [status]);

  const toggle = async () => {
    if (state === "active") {
      await api.setCaptureEnabled(false);
    } else {
      await api.setCaptureEnabled(true);
      await api.resumeCapture();
    }
    await refreshSettings();
    await refresh();
  };

  const label =
    state === "active"
      ? "Capturing"
      : state === "paused"
        ? "Paused"
        : "Capture off";

  return (
    <button
      onClick={() => void toggle()}
      title={state === "active" ? "Pause capture" : "Resume capture"}
      className={cn(
        "inline-flex items-center gap-1.5 rounded-full border px-2 py-1 text-xs font-medium transition-colors",
        state === "active"
          ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-600 dark:text-emerald-400"
          : "border-amber-500/30 bg-amber-500/10 text-amber-600 dark:text-amber-400",
      )}
    >
      {state === "active" ? (
        <Circle className="size-2 fill-current" />
      ) : state === "paused" ? (
        <Pause className="size-3" />
      ) : (
        <Play className="size-3" />
      )}
      {label}
    </button>
  );
}
