import { useAppStore } from "@/stores/useAppStore";
import { api } from "@/lib/api";
import { Section, SettingRow } from "../SettingRow";
import { Switch } from "@/components/ui/switch";
import { Button } from "@/components/ui/button";
import { Select } from "@/components/ui/misc";
import { toast } from "@/components/ui/toast";
import type { Settings } from "@/types";

export function CaptureSettings({ settings }: { settings: Settings }) {
  const updateSetting = useAppStore((s) => s.updateSetting);
  const refreshCaptureStatus = useAppStore((s) => s.refreshCaptureStatus);

  const pause = async (minutes: number) => {
    await api.pauseCapture(minutes);
    await refreshCaptureStatus();
    toast.info(`Capture paused for ${minutes} minutes`);
  };

  return (
    <Section
      title="Capture"
      description="Control what ContextClip records. You decide what gets saved."
    >
      <SettingRow
        title="Capture enabled"
        description="Master switch for clipboard monitoring."
      >
        <Switch
          checked={settings.capture_enabled}
          onCheckedChange={(v) => {
            void api.setCaptureEnabled(v).then(() => {
              void useAppStore.getState().refreshSettings();
              void refreshCaptureStatus();
            });
          }}
        />
      </SettingRow>

      <SettingRow
        title="Pause temporarily"
        description="Stop capturing for a while, then resume automatically."
      >
        <div className="flex gap-1.5">
          <Button variant="outline" size="sm" onClick={() => void pause(15)}>
            15m
          </Button>
          <Button variant="outline" size="sm" onClick={() => void pause(60)}>
            1h
          </Button>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => {
              void api.resumeCapture().then(() => void refreshCaptureStatus());
            }}
          >
            Resume
          </Button>
        </div>
      </SettingRow>

      <SettingRow
        title="Capture images"
        description="Save images copied to the clipboard."
      >
        <Switch
          checked={settings.capture_images}
          onCheckedChange={(v) => void updateSetting("capture_images", v)}
        />
      </SettingRow>

      <SettingRow
        title="Polling interval"
        description="How often the clipboard is checked."
      >
        <Select
          value={String(settings.poll_interval_ms)}
          onChange={(e) =>
            void updateSetting("poll_interval_ms", Number(e.target.value))
          }
          className="w-32"
        >
          <option value="300">Fast (0.3s)</option>
          <option value="500">Balanced (0.5s)</option>
          <option value="1000">Relaxed (1s)</option>
        </Select>
      </SettingRow>
    </Section>
  );
}
