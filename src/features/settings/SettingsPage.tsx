import { useState } from "react";
import { useAppStore } from "@/stores/useAppStore";
import { GeneralSettings } from "./sections/GeneralSettings";
import { CaptureSettings } from "./sections/CaptureSettings";
import { CategorySettings } from "./CategorySettings";
import { SnippetsSettings } from "./SnippetsSettings";
import { AppRuleManager } from "./AppRuleManager";
import { PrivacySettings } from "./PrivacySettings";
import { EncryptionSettings } from "./EncryptionSettings";
import { ExtensionSettings } from "./ExtensionSettings";
import { StorageSettings } from "./StorageSettings";
import { ShortcutsSettings } from "./sections/ShortcutsSettings";
import { ModelProviderSettings } from "./ModelProviderSettings";
import { AdvancedSettings } from "./sections/AdvancedSettings";
import { cn } from "@/lib/utils";

const TABS = [
  "General",
  "Snippets",
  "Capture",
  "Categories",
  "Exclusions",
  "Privacy",
  "Storage",
  "Shortcuts",
  "Models",
  "Advanced",
] as const;
type Tab = (typeof TABS)[number];

export function SettingsPage() {
  const settings = useAppStore((s) => s.settings);
  const [tab, setTab] = useState<Tab>("General");

  if (!settings) {
    return (
      <div className="flex h-full items-center justify-center text-sm text-muted-foreground">
        Loading settings…
      </div>
    );
  }

  return (
    <div className="flex h-full min-h-0">
      <nav className="flex w-44 shrink-0 flex-col gap-0.5 border-r border-border p-2">
        {TABS.map((t) => (
          <button
            key={t}
            onClick={() => setTab(t)}
            className={cn(
              "rounded-md px-2.5 py-1.5 text-left text-sm transition-colors",
              tab === t
                ? "bg-secondary font-medium"
                : "text-muted-foreground hover:bg-accent hover:text-accent-foreground",
            )}
          >
            {t}
          </button>
        ))}
      </nav>

      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto max-w-2xl px-6 py-6">
          {tab === "General" && <GeneralSettings settings={settings} />}
          {tab === "Snippets" && <SnippetsSettings />}
          {tab === "Capture" && <CaptureSettings settings={settings} />}
          {tab === "Categories" && <CategorySettings />}
          {tab === "Exclusions" && <AppRuleManager />}
          {tab === "Privacy" && (
            <>
              <EncryptionSettings settings={settings} />
              <PrivacySettings settings={settings} />
              <ExtensionSettings />
            </>
          )}
          {tab === "Storage" && <StorageSettings settings={settings} />}
          {tab === "Shortcuts" && <ShortcutsSettings settings={settings} />}
          {tab === "Models" && <ModelProviderSettings settings={settings} />}
          {tab === "Advanced" && <AdvancedSettings settings={settings} />}
        </div>
      </div>
    </div>
  );
}
