import { useEffect, useState } from "react";
import { CheckCircle2, XCircle, Loader2 } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { api } from "@/lib/api";
import type { AiStatus, ProviderConfig, Settings } from "@/types";
import { Section, SettingRow } from "./SettingRow";
import { Switch } from "@/components/ui/switch";
import { Input } from "@/components/ui/input";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { Select } from "@/components/ui/misc";
import { toast } from "@/components/ui/toast";

export function ModelProviderSettings({ settings }: { settings: Settings }) {
  const updateSetting = useAppStore((s) => s.updateSetting);
  const providers = settings.providers;

  const patch = (next: Partial<ProviderConfig>) =>
    void updateSetting("providers", { ...providers, ...next });

  const [ollamaState, setOllamaState] = useState<
    "idle" | "testing" | "ok" | "fail"
  >("idle");
  const [ollamaMsg, setOllamaMsg] = useState("");

  const [aiStatus, setAiStatus] = useState<AiStatus | null>(null);
  const [indexing, setIndexing] = useState(false);

  const refreshAi = () => void api.aiStatus().then(setAiStatus);
  useEffect(refreshAi, [
    providers.ollama.enabled,
    providers.send_clipboard_consent,
    providers.ollama.base_url,
  ]);

  const testOllama = async () => {
    setOllamaState("testing");
    setOllamaMsg("");
    try {
      const res = await api.testOllama(providers.ollama.base_url);
      setOllamaState(res.ok ? "ok" : "fail");
      setOllamaMsg(res.message);
    } catch (e) {
      setOllamaState("fail");
      setOllamaMsg(String(e));
    }
    refreshAi();
  };

  const buildIndex = async () => {
    setIndexing(true);
    try {
      const n = await api.aiBuildIndex(300);
      toast.success(
        n > 0 ? `Indexed ${n} clip${n === 1 ? "" : "s"}` : "Index already up to date",
      );
    } catch (e) {
      toast.error(String(e));
    } finally {
      setIndexing(false);
    }
  };

  return (
    <>
      <Section
        title="Models"
        description="ContextClip works fully offline with local rules. External models are optional and off by default — nothing is ever sent without your explicit consent."
      >
        <SettingRow
          title="Local rules"
          description="Deterministic, on-device categorization and ranking. Always on."
        >
          <Badge>
            <CheckCircle2 className="size-3" /> Active
          </Badge>
        </SettingRow>

        <SettingRow
          title="Send clipboard content to external models"
          description="Required before any external provider can process your clips."
        >
          <Switch
            checked={providers.send_clipboard_consent}
            onCheckedChange={(v) => patch({ send_clipboard_consent: v })}
          />
        </SettingRow>
      </Section>

      <Section
        title="Ollama (local network)"
        description="Run models on your own machine. ContextClip never requires it."
      >
        <SettingRow title="Enable Ollama">
          <Switch
            checked={providers.ollama.enabled}
            onCheckedChange={(v) =>
              patch({ ollama: { ...providers.ollama, enabled: v } })
            }
          />
        </SettingRow>
        <SettingRow title="Base URL">
          <Input
            value={providers.ollama.base_url}
            onChange={(e) =>
              patch({ ollama: { ...providers.ollama, base_url: e.target.value } })
            }
            className="w-64"
            placeholder="http://localhost:11434"
          />
        </SettingRow>
        <SettingRow title="Chat model" description="Used for categorization, sensitivity, and summaries.">
          <Input
            value={providers.ollama.model}
            onChange={(e) =>
              patch({ ollama: { ...providers.ollama, model: e.target.value } })
            }
            className="w-64"
            placeholder="llama3.2"
          />
        </SettingRow>
        <SettingRow title="Embedding model" description="Used for semantic search.">
          <Input
            value={providers.ollama.embed_model}
            onChange={(e) =>
              patch({
                ollama: { ...providers.ollama, embed_model: e.target.value },
              })
            }
            className="w-64"
            placeholder="nomic-embed-text"
          />
        </SettingRow>
        <SettingRow
          title="Connection"
          description={ollamaMsg || "Not tested yet."}
        >
          <div className="flex items-center gap-2">
            {ollamaState === "ok" && (
              <CheckCircle2 className="size-4 text-emerald-500" />
            )}
            {ollamaState === "fail" && (
              <XCircle className="size-4 text-destructive" />
            )}
            <Button
              variant="outline"
              size="sm"
              onClick={() => void testOllama()}
              disabled={ollamaState === "testing"}
            >
              {ollamaState === "testing" && (
                <Loader2 className="animate-spin" />
              )}
              Test connection
            </Button>
          </div>
        </SettingRow>
      </Section>

      <Section
        title="AI features"
        description="What the model does once connected. Each runs only when AI is available."
      >
        <SettingRow
          title="Status"
          description={aiStatus?.reason ?? "Checking…"}
        >
          <Badge variant={aiStatus?.available ? "default" : "outline"}>
            {aiStatus?.available ? (
              <>
                <CheckCircle2 className="size-3" /> Available
              </>
            ) : (
              "Unavailable"
            )}
          </Badge>
        </SettingRow>
        <SettingRow
          title="Auto-enhance new clips"
          description="Run AI (category, sensitivity, summary, tags) automatically as clips are captured. You can also use “Enhance with AI” on any clip manually."
        >
          <Switch
            checked={settings.ai_auto_enrich}
            onCheckedChange={(v) => void updateSetting("ai_auto_enrich", v)}
          />
        </SettingRow>
        <SettingRow
          title="AI on sensitive items"
          description="Control whether sensitive clips may be sent to a model. Local-only keeps them on-device (Ollama); cloud providers aren't wired yet, so 'Always' currently behaves like local-only."
        >
          <Select
            value={settings.ai_sensitive_mode}
            onChange={(e) =>
              void updateSetting("ai_sensitive_mode", e.target.value)
            }
            className="w-44"
          >
            <option value="off">Never</option>
            <option value="local">Local models only</option>
            <option value="always">Always</option>
          </Select>
        </SettingRow>
        <SettingRow
          title="Semantic search"
          description="Build an embedding index so search matches by meaning."
        >
          <Button
            variant="outline"
            size="sm"
            disabled={!aiStatus?.available || indexing}
            onClick={() => void buildIndex()}
          >
            {indexing && <Loader2 className="animate-spin" />}
            Build search index
          </Button>
        </SettingRow>
        <SettingRow
          title="Rerank smart-paste suggestions"
          description="Blend semantic similarity into the smart-paste ranking when you type a query."
        >
          <Switch
            checked={settings.ai_rerank}
            onCheckedChange={(v) => void updateSetting("ai_rerank", v)}
          />
        </SettingRow>
      </Section>

      <Section
        title="Cloud providers"
        description="Configuration placeholders. These are not wired into the MVP — keys are stored locally but nothing is sent yet."
      >
        <SettingRow title="OpenAI API key" description="Not implemented yet.">
          <Input
            type="password"
            value={providers.openai.api_key}
            onChange={(e) =>
              patch({ openai: { ...providers.openai, api_key: e.target.value } })
            }
            className="w-64"
            placeholder="sk-…"
          />
        </SettingRow>
        <SettingRow title="Claude API key" description="Not implemented yet.">
          <Input
            type="password"
            value={providers.claude.api_key}
            onChange={(e) =>
              patch({ claude: { ...providers.claude, api_key: e.target.value } })
            }
            className="w-64"
            placeholder="sk-ant-…"
          />
        </SettingRow>
      </Section>
    </>
  );
}
