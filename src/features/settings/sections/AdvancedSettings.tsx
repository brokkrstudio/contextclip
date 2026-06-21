import { useAppStore } from "@/stores/useAppStore";
import { Section, SettingRow } from "../SettingRow";
import { Switch } from "@/components/ui/switch";
import type { Settings } from "@/types";

export function AdvancedSettings({ settings }: { settings: Settings }) {
  const updateSetting = useAppStore((s) => s.updateSetting);

  return (
    <Section title="Advanced" description="Diagnostics and developer options.">
      <SettingRow
        title="Debug ranking"
        description="Print smart-paste score breakdowns to the dev console (stderr). Not shown in the UI."
      >
        <Switch
          checked={settings.debug_ranking}
          onCheckedChange={(v) => void updateSetting("debug_ranking", v)}
        />
      </SettingRow>
      <SettingRow
        title="Min text length"
        description="Ignore copies shorter than this many characters."
      >
        <input
          type="number"
          min={1}
          value={settings.min_text_length}
          onChange={(e) =>
            void updateSetting("min_text_length", Number(e.target.value))
          }
          className="h-9 w-20 rounded-md border border-input bg-background px-3 text-sm"
        />
      </SettingRow>
    </Section>
  );
}
