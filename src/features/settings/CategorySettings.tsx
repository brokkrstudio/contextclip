import { useState } from "react";
import { Plus, Trash2 } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { api } from "@/lib/api";
import { Section } from "./SettingRow";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/misc";
import { Switch } from "@/components/ui/switch";
import { CUSTOM_ICONS, iconByName } from "@/lib/categories";
import { toast } from "@/components/ui/toast";

type MatchType = "regex" | "contains" | "app";

export function CategorySettings() {
  const custom = useAppStore((s) => s.customCategories);
  const refresh = useAppStore((s) => s.refreshCustomCategories);
  const refreshClips = useAppStore((s) => s.refreshClips);

  const [name, setName] = useState("");
  const [matchType, setMatchType] = useState<MatchType>("contains");
  const [pattern, setPattern] = useState("");
  const [icon, setIcon] = useState("Tag");

  const add = async () => {
    try {
      await api.addCustomCategory(name, icon, matchType, pattern);
      setName("");
      setPattern("");
      await refresh();
      await refreshClips();
      toast.success("Category added");
    } catch (e) {
      toast.error(String(e));
    }
  };

  const remove = async (id: string) => {
    await api.removeCustomCategory(id);
    await refresh();
    await refreshClips();
  };

  const toggle = async (id: string, enabled: boolean) => {
    await api.setCustomCategoryEnabled(id, enabled);
    await refresh();
  };

  const placeholder =
    matchType === "regex"
      ? "regular expression, e.g. ^TODO:"
      : matchType === "app"
        ? "app/process name, e.g. code.exe"
        : "text to match, e.g. JIRA-";

  return (
    <Section
      title="Custom categories"
      description="Define your own categories. New clips are filed under the first matching rule (highest priority first). Detected-sensitive clips are never reclassified."
    >
      <div className="space-y-4 p-4">
        <div className="grid grid-cols-[1fr_auto] gap-2">
          <Input
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="Category name, e.g. Snippets"
          />
          <Select
            value={icon}
            onChange={(e) => setIcon(e.target.value)}
            className="w-36"
          >
            {Object.keys(CUSTOM_ICONS).map((k) => (
              <option key={k} value={k}>
                {k}
              </option>
            ))}
          </Select>
        </div>
        <div className="flex gap-2">
          <Select
            value={matchType}
            onChange={(e) => setMatchType(e.target.value as MatchType)}
            className="w-36"
          >
            <option value="contains">Text contains</option>
            <option value="regex">Regex</option>
            <option value="app">Source app</option>
          </Select>
          <Input
            value={pattern}
            onChange={(e) => setPattern(e.target.value)}
            placeholder={placeholder}
            onKeyDown={(e) => e.key === "Enter" && void add()}
          />
          <Button onClick={() => void add()}>
            <Plus /> Add
          </Button>
        </div>

        {custom.length === 0 ? (
          <p className="text-xs text-muted-foreground">
            No custom categories yet.
          </p>
        ) : (
          <div className="divide-y divide-border rounded-md border border-border">
            {custom.map((c) => {
              const Icon = iconByName(c.icon);
              return (
                <div key={c.id} className="flex items-center gap-3 px-3 py-2">
                  <Icon className="size-4 shrink-0 text-muted-foreground" />
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-sm font-medium">{c.name}</p>
                    <p className="truncate text-xs text-muted-foreground">
                      {c.match_type}: <code>{c.pattern}</code>
                    </p>
                  </div>
                  <Switch
                    checked={c.enabled}
                    onCheckedChange={(v) => void toggle(c.id, v)}
                  />
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    title="Delete"
                    onClick={() => void remove(c.id)}
                  >
                    <Trash2 />
                  </Button>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </Section>
  );
}
