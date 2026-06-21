import { useEffect } from "react";
import {
  Settings,
  Library as LibraryIcon,
  Moon,
  Sun,
  Pause,
  Lock,
} from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { Button } from "@/components/ui/button";
import { Sidebar } from "@/components/Sidebar";
import { CaptureStatusPill } from "@/components/CaptureStatusPill";
import { cn } from "@/lib/utils";

export function AppShell({ children }: { children: React.ReactNode }) {
  const view = useAppStore((s) => s.view);
  const setView = useAppStore((s) => s.setView);
  const theme = useAppStore((s) => s.settings?.theme ?? "light");
  const updateSetting = useAppStore((s) => s.updateSetting);
  const lock = useAppStore((s) => s.lock);
  const encryptionEnabled = useAppStore(
    (s) => s.settings?.encryption_enabled ?? false,
  );

  // Keep the capture status fresh while the window is open.
  const refreshCaptureStatus = useAppStore((s) => s.refreshCaptureStatus);
  useEffect(() => {
    const t = setInterval(() => void refreshCaptureStatus(), 5000);
    return () => clearInterval(t);
  }, [refreshCaptureStatus]);

  const nextTheme = theme === "dark" ? "light" : "dark";

  return (
    <div className="flex h-full flex-col">
      {/* Title bar */}
      <header
        data-tauri-drag-region
        className="drag flex h-11 shrink-0 items-center justify-between border-b border-border px-3"
      >
        <div className="flex items-center gap-2 pl-1">
          <div className="flex size-5 items-center justify-center rounded bg-primary">
            <div className="size-2.5 rounded-[2px] bg-primary-foreground" />
          </div>
          <span className="text-sm font-semibold tracking-tight">ContextClip</span>
          <span className="hidden text-xs text-muted-foreground sm:inline">
            · your clipboard, with context
          </span>
        </div>

        <div className="no-drag flex items-center gap-1.5">
          <CaptureStatusPill />
          {encryptionEnabled && (
            <Button
              variant="ghost"
              size="icon-sm"
              title="Lock now"
              onClick={() => void lock()}
            >
              <Lock />
            </Button>
          )}
          <Button
            variant="ghost"
            size="icon-sm"
            title={`Switch to ${nextTheme} mode`}
            onClick={() => void updateSetting("theme", nextTheme)}
          >
            {theme === "dark" ? <Sun /> : <Moon />}
          </Button>
          <Button
            variant={view === "library" ? "secondary" : "ghost"}
            size="icon-sm"
            title="Library"
            onClick={() => setView("library")}
          >
            <LibraryIcon />
          </Button>
          <Button
            variant={view === "settings" ? "secondary" : "ghost"}
            size="icon-sm"
            title="Settings"
            onClick={() => setView("settings")}
          >
            <Settings />
          </Button>
        </div>
      </header>

      <div className="flex min-h-0 flex-1">
        <Sidebar />
        <main className={cn("min-w-0 flex-1")}>{children}</main>
      </div>
    </div>
  );
}

/** Small inline pause indicator used by empty/loading states. */
export function PausedHint() {
  return (
    <span className="inline-flex items-center gap-1 text-xs text-muted-foreground">
      <Pause className="size-3" /> Capture is paused
    </span>
  );
}
