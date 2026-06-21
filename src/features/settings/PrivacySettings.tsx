import { useAppStore } from "@/stores/useAppStore";
import { Section, SettingRow } from "./SettingRow";
import { Switch } from "@/components/ui/switch";
import { Select } from "@/components/ui/misc";
import type { Settings } from "@/types";

export function PrivacySettings({ settings }: { settings: Settings }) {
  const updateSetting = useAppStore((s) => s.updateSetting);

  return (
    <Section
      title="Privacy"
      description="Local-first by default. No account, no telemetry, no cloud."
    >
      <SettingRow
        title="Sensitive data detection"
        description="Flag things that look like keys, tokens, or card numbers."
      >
        <Switch
          checked={settings.sensitive_detection}
          onCheckedChange={(v) => void updateSetting("sensitive_detection", v)}
        />
      </SettingRow>

      <SettingRow
        title="When something looks sensitive"
        description="The app labels, it doesn't police. You choose what happens."
      >
        <Select
          value={settings.sensitive_behavior}
          disabled={!settings.sensitive_detection}
          onChange={(e) =>
            void updateSetting("sensitive_behavior", e.target.value)
          }
          className="w-48"
        >
          <option value="save_normal">Save normally</option>
          <option value="mark">Save but mark sensitive</option>
          <option value="mask">Save, hide preview (default)</option>
          <option value="ignore">Don't save</option>
        </Select>
      </SettingRow>

      <SettingRow
        title="Private / incognito windows"
        description="Placeholder — browser private-mode detection isn't implemented yet, so these are captured like any other window."
      >
        <Switch
          checked={settings.incognito_capture}
          onCheckedChange={(v) => void updateSetting("incognito_capture", v)}
        />
      </SettingRow>
    </Section>
  );
}
