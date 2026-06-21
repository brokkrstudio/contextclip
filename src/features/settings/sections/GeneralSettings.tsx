import { useAppStore } from "@/stores/useAppStore";
import { Section, SettingRow } from "../SettingRow";
import { Select } from "@/components/ui/misc";
import type { Settings } from "@/types";

export function GeneralSettings({ settings }: { settings: Settings }) {
  const updateSetting = useAppStore((s) => s.updateSetting);

  return (
    <Section title="General" description="Appearance and basics.">
      <SettingRow title="Theme" description="Light by default.">
        <Select
          value={settings.theme}
          onChange={(e) => void updateSetting("theme", e.target.value)}
          className="w-36"
        >
          <option value="light">Light</option>
          <option value="dark">Dark</option>
          <option value="system">System</option>
        </Select>
      </SettingRow>
    </Section>
  );
}
