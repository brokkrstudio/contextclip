import { useEffect, useState } from "react";
import { Copy, RefreshCw } from "lucide-react";
import { api } from "@/lib/api";
import type { ExtensionInfo } from "@/types";
import { Section, SettingRow } from "./SettingRow";
import { Switch } from "@/components/ui/switch";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { toast } from "@/components/ui/toast";

export function ExtensionSettings() {
  const [info, setInfo] = useState<ExtensionInfo | null>(null);

  useEffect(() => {
    void api.getExtensionInfo().then(setInfo);
  }, []);

  const toggle = async (enabled: boolean) => {
    setInfo(await api.setExtensionEnabled(enabled));
  };
  const regenerate = async () => {
    setInfo(await api.regenerateExtensionToken());
    toast.info("New token generated — update it in the extension");
  };
  const copy = (text: string) => {
    void navigator.clipboard.writeText(text);
    toast.success("Copied");
  };

  return (
    <Section
      title="Browser extension"
      description="Optional. Lets the ContextClip browser extension tag copies from password and other fields — the only reliable way to know a copy came from a password input. Runs a loopback-only (127.0.0.1) receiver; off by default."
    >
      <SettingRow
        title="Enable bridge"
        description="Accept field context from the extension on this machine only."
      >
        <Switch
          checked={info?.enabled ?? false}
          onCheckedChange={(v) => void toggle(v)}
        />
      </SettingRow>

      {info?.enabled && (
        <>
          <SettingRow title="Port" description="Set the same port in the extension popup.">
            <span className="font-mono text-sm">{info.port}</span>
          </SettingRow>
          <SettingRow
            title="Pairing token"
            description="Paste this into the extension popup to authorize it."
          >
            <div className="flex items-center gap-1.5">
              <Input
                readOnly
                value={info.token}
                className="w-56 font-mono text-xs"
              />
              <Button
                variant="ghost"
                size="icon-sm"
                title="Copy token"
                onClick={() => copy(info.token)}
              >
                <Copy />
              </Button>
              <Button
                variant="ghost"
                size="icon-sm"
                title="Regenerate token"
                onClick={() => void regenerate()}
              >
                <RefreshCw />
              </Button>
            </div>
          </SettingRow>
          <div className="px-4 py-3 text-xs text-muted-foreground">
            <p className="font-medium text-foreground">Install the extension</p>
            <ol className="ml-4 mt-1 list-decimal space-y-0.5">
              <li>
                Chrome/Edge: open <code>chrome://extensions</code>, enable
                Developer mode, “Load unpacked”, pick{" "}
                <code>extension/chrome</code>.
              </li>
              <li>
                Firefox: open <code>about:debugging</code> → This Firefox → “Load
                Temporary Add-on”, pick <code>extension/firefox/manifest.json</code>.
              </li>
              <li>
                Open the extension popup, enter the port and token above, and turn
                it on.
              </li>
            </ol>
            <p className="mt-2">
              Note: a port change needs an app restart to take effect.
            </p>
          </div>
        </>
      )}
    </Section>
  );
}
