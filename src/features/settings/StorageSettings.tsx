import { useEffect, useState } from "react";
import { useAppStore } from "@/stores/useAppStore";
import { api } from "@/lib/api";
import type { Settings, StorageInfo } from "@/types";
import { Section, SettingRow } from "./SettingRow";
import { Select } from "@/components/ui/misc";
import { Input } from "@/components/ui/input";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/dialog";
import { formatBytes } from "@/lib/time";
import { toast } from "@/components/ui/toast";

export function StorageSettings({ settings }: { settings: Settings }) {
  const updateSetting = useAppStore((s) => s.updateSetting);
  const refreshClips = useAppStore((s) => s.refreshClips);
  const [info, setInfo] = useState<StorageInfo | null>(null);
  const [confirmClear, setConfirmClear] = useState(false);

  const load = () => void api.getStorageInfo().then(setInfo);
  useEffect(load, []);

  return (
    <Section
      title="Storage"
      description="Where your data lives and how long it's kept. Everything stays on this machine."
    >
      <SettingRow
        title="Retention"
        description="Automatically remove clips older than this (pinned items are kept)."
      >
        <Select
          value={String(settings.retention_days)}
          onChange={(e) =>
            void updateSetting("retention_days", Number(e.target.value))
          }
          className="w-40"
        >
          <option value="7">7 days</option>
          <option value="30">30 days</option>
          <option value="90">90 days</option>
          <option value="365">1 year</option>
          <option value="0">Keep forever</option>
        </Select>
      </SettingRow>

      <SettingRow
        title="Max items"
        description="Oldest unpinned clips are trimmed beyond this count."
      >
        <Input
          type="number"
          value={settings.max_items}
          min={100}
          onChange={(e) =>
            void updateSetting("max_items", Number(e.target.value))
          }
          className="w-28"
        />
      </SettingRow>

      <SettingRow
        title="Database location"
        description={info?.db_path ?? "…"}
      >
        <span className="text-xs text-muted-foreground">
          {info ? `${formatBytes(info.db_size_bytes)}` : ""}
        </span>
      </SettingRow>

      <SettingRow
        title="Stored items"
        description={
          info
            ? `${info.clip_count} clips · ${info.image_count} images`
            : "Loading…"
        }
      >
        <Button
          variant="destructive"
          size="sm"
          onClick={() => setConfirmClear(true)}
        >
          Clear all history
        </Button>
      </SettingRow>

      <ConfirmDialog
        open={confirmClear}
        onOpenChange={setConfirmClear}
        title="Clear all history?"
        description="This permanently deletes every saved clip and image."
        confirmLabel="Clear everything"
        destructive
        onConfirm={() => {
          void api.clearClips().then(() => {
            load();
            void refreshClips();
            toast.info("History cleared");
          });
        }}
      />
    </Section>
  );
}
