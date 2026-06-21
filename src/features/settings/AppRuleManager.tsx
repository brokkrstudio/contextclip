import { useEffect, useState } from "react";
import { Plus, X, Info } from "lucide-react";
import { api } from "@/lib/api";
import type { AppRule } from "@/types";
import { Section } from "./SettingRow";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/misc";
import { Badge } from "@/components/ui/badge";
import { toast } from "@/components/ui/toast";

// Suggested apps to exclude — suggestions only, the user is never forced.
const SUGGESTIONS = ["keepassxc.exe", "1password.exe", "bitwarden.exe"];

export function AppRuleManager() {
  const [rules, setRules] = useState<AppRule[]>([]);
  const [identifier, setIdentifier] = useState("");
  const [type, setType] = useState<"exclude" | "include">("exclude");

  const load = () => void api.listAppRules().then(setRules);
  useEffect(load, []);

  const add = async (id: string, t: "include" | "exclude") => {
    const trimmed = id.trim();
    if (!trimmed) return;
    await api.addAppRule(trimmed, t);
    setIdentifier("");
    load();
    toast.success(`${t === "exclude" ? "Excluded" : "Included"} ${trimmed}`);
  };

  const remove = async (id: string) => {
    await api.removeAppRule(id);
    load();
  };

  const excludes = rules.filter((r) => r.rule_type === "exclude");
  const includes = rules.filter((r) => r.rule_type === "include");

  return (
    <Section
      title="Exclusions & inclusions"
      description="Match by process name (e.g. chrome.exe). The app never forces these — they're yours to set."
    >
      <div className="space-y-4 p-4">
        <div className="flex gap-2">
          <Input
            value={identifier}
            onChange={(e) => setIdentifier(e.target.value)}
            placeholder="process name, e.g. keepassxc.exe"
            onKeyDown={(e) => {
              if (e.key === "Enter") void add(identifier, type);
            }}
          />
          <Select
            value={type}
            onChange={(e) => setType(e.target.value as "exclude" | "include")}
            className="w-32"
          >
            <option value="exclude">Exclude</option>
            <option value="include">Include</option>
          </Select>
          <Button onClick={() => void add(identifier, type)}>
            <Plus /> Add
          </Button>
        </div>

        <div className="flex items-start gap-2 rounded-md bg-muted/50 p-2.5 text-xs text-muted-foreground">
          <Info className="mt-0.5 size-3.5 shrink-0" />
          <p>
            Excluded apps are never captured. If you add any{" "}
            <strong>include</strong> rules, only those apps are captured. A
            common, optional choice is excluding password managers:
            <span className="ml-1">
              {SUGGESTIONS.map((s) => (
                <button
                  key={s}
                  onClick={() => void add(s, "exclude")}
                  className="mx-0.5 rounded border border-border px-1 py-0.5 hover:bg-accent"
                >
                  {s}
                </button>
              ))}
            </span>
          </p>
        </div>

        <RuleList title="Excluded" rules={excludes} onRemove={remove} />
        <RuleList title="Included only" rules={includes} onRemove={remove} />
      </div>
    </Section>
  );
}

function RuleList({
  title,
  rules,
  onRemove,
}: {
  title: string;
  rules: AppRule[];
  onRemove: (id: string) => void;
}) {
  if (rules.length === 0) return null;
  return (
    <div>
      <p className="mb-1.5 text-xs font-medium text-muted-foreground">{title}</p>
      <div className="flex flex-wrap gap-1.5">
        {rules.map((r) => (
          <Badge key={r.id} variant="outline" className="gap-1.5 py-1">
            {r.app_identifier}
            <button
              onClick={() => onRemove(r.id)}
              className="text-muted-foreground hover:text-foreground"
            >
              <X className="size-3" />
            </button>
          </Badge>
        ))}
      </div>
    </div>
  );
}
