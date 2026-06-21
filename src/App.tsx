import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { useAppStore } from "@/stores/useAppStore";
import { AppShell } from "@/components/AppShell";
import { Library } from "@/features/clips/Library";
import { SettingsPage } from "@/features/settings/SettingsPage";
import { OnboardingFlow } from "@/features/onboarding/OnboardingFlow";
import { LockScreen } from "@/features/security/LockScreen";
import { Toaster } from "@/components/ui/toast";

function applyTheme(theme: "light" | "dark" | "system") {
  const root = document.documentElement;
  const dark =
    theme === "dark" ||
    (theme === "system" &&
      window.matchMedia("(prefers-color-scheme: dark)").matches);
  root.classList.toggle("dark", dark);
}

export default function App() {
  const view = useAppStore((s) => s.view);
  const locked = useAppStore((s) => s.locked);
  const theme = useAppStore((s) => s.settings?.theme ?? "light");
  const init = useAppStore((s) => s.init);

  useEffect(() => {
    void init();
  }, [init]);

  useEffect(() => {
    applyTheme(theme);
  }, [theme]);

  useEffect(() => {
    const unlisteners = [
      listen("clip-added", () => {
        void useAppStore.getState().refreshClips();
      }),
      listen("capture-changed", () => {
        void useAppStore.getState().refreshCaptureStatus();
        void useAppStore.getState().refreshSettings();
      }),
    ];
    return () => {
      unlisteners.forEach((p) => void p.then((f) => f()));
    };
  }, []);

  if (locked) {
    return (
      <>
        <LockScreen />
        <Toaster />
      </>
    );
  }

  if (view === "onboarding") {
    return (
      <>
        <OnboardingFlow />
        <Toaster />
      </>
    );
  }

  return (
    <>
      <AppShell>{view === "settings" ? <SettingsPage /> : <Library />}</AppShell>
      <Toaster />
    </>
  );
}
