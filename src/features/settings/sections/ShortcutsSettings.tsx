import { useAppStore } from "@/stores/useAppStore";
import { Section, SettingRow } from "../SettingRow";
import { ShortcutRecorder } from "../ShortcutRecorder";
import { Select } from "@/components/ui/misc";
import { toast } from "@/components/ui/toast";
import type { Settings } from "@/types";

export function ShortcutsSettings({ settings }: { settings: Settings }) {
  const updateSetting = useAppStore((s) => s.updateSetting);

  return (
    <Section
      title="Smart paste"
      description="Global shortcut and how many ranked results the overlay shows."
    >
      <SettingRow
        title="Shortcut"
        description="Opens the smart-paste overlay from anywhere."
      >
        <ShortcutRecorder
          value={settings.shortcut_smart_paste}
          onChange={(accel) => {
            void updateSetting("shortcut_smart_paste", accel).then(() =>
              toast.success(`Shortcut set to ${accel.replace(/\+/g, " + ")}`),
            );
          }}
        />
      </SettingRow>

      <SettingRow
        title="Results shown"
        description="How many ranked suggestions to show. 'All' loads more as you scroll."
      >
        <Select
          value={String(settings.smart_paste_count)}
          onChange={(e) =>
            void updateSetting("smart_paste_count", Number(e.target.value))
          }
          className="w-32"
        >
          <option value="3">3</option>
          <option value="5">5</option>
          <option value="10">10</option>
          <option value="25">25</option>
          <option value="0">All</option>
        </Select>
      </SettingRow>
    </Section>
  );
}
