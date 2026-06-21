import { useEffect, useState } from "react";
import { ShieldCheck, Lock } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { api } from "@/lib/api";
import type { EncryptionStatus, Settings } from "@/types";
import { Section, SettingRow } from "./SettingRow";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";
import {
  Dialog,
  DialogHeader,
  DialogTitle,
  DialogDescription,
  DialogFooter,
} from "@/components/ui/dialog";
import { Label } from "@/components/ui/misc";
import { toast } from "@/components/ui/toast";

export function EncryptionSettings({ settings }: { settings: Settings }) {
  const lock = useAppStore((s) => s.lock);
  const refreshSettings = useAppStore((s) => s.refreshSettings);
  const [status, setStatus] = useState<EncryptionStatus | null>(null);

  const [enableOpen, setEnableOpen] = useState(false);
  const [disableOpen, setDisableOpen] = useState(false);
  const [pass1, setPass1] = useState("");
  const [pass2, setPass2] = useState("");
  const [busy, setBusy] = useState(false);

  const refresh = () => void api.encryptionStatus().then(setStatus);
  useEffect(refresh, [settings.encryption_enabled]);

  const doEnable = async () => {
    if (pass1.length < 6) return toast.error("Passphrase must be at least 6 characters.");
    if (pass1 !== pass2) return toast.error("Passphrases don't match.");
    setBusy(true);
    try {
      await api.enableEncryption(pass1);
      await refreshSettings();
      refresh();
      toast.success("Encryption enabled");
      setEnableOpen(false);
    } catch (e) {
      toast.error(String(e));
    } finally {
      setBusy(false);
      setPass1("");
      setPass2("");
    }
  };

  const doDisable = async () => {
    setBusy(true);
    try {
      await api.disableEncryption(pass1);
      await refreshSettings();
      refresh();
      toast.success("Encryption disabled");
      setDisableOpen(false);
    } catch (e) {
      toast.error(String(e));
    } finally {
      setBusy(false);
      setPass1("");
    }
  };

  const enabled = status?.enabled ?? settings.encryption_enabled;

  return (
    <Section
      title="Encryption"
      description="Encrypt clip content with a passphrase you choose. Recommended. Uses XChaCha20-Poly1305 with an Argon2id-derived key — the key is never stored."
    >
      <SettingRow
        title="Status"
        description={
          enabled
            ? "Clip text, previews, window titles and URLs are encrypted at rest."
            : "Your database is currently stored unencrypted."
        }
      >
        <Badge variant={enabled ? "default" : "outline"}>
          {enabled ? (
            <>
              <ShieldCheck className="size-3" /> Encrypted
            </>
          ) : (
            "Off"
          )}
        </Badge>
      </SettingRow>

      {!enabled ? (
        <SettingRow
          title="Enable encryption"
          description="You'll set a passphrase and be asked for it each time the app starts."
        >
          <Button size="sm" onClick={() => setEnableOpen(true)}>
            Enable
          </Button>
        </SettingRow>
      ) : (
        <>
          <SettingRow
            title="Lock now"
            description="Forget the key until you re-enter your passphrase."
          >
            <Button size="sm" variant="outline" onClick={() => void lock()}>
              <Lock /> Lock
            </Button>
          </SettingRow>
          <SettingRow
            title="Disable encryption"
            description="Decrypts everything back to plaintext. Requires your passphrase."
          >
            <Button
              size="sm"
              variant="outline"
              onClick={() => setDisableOpen(true)}
            >
              Disable
            </Button>
          </SettingRow>
        </>
      )}

      {/* Enable dialog */}
      <Dialog open={enableOpen} onOpenChange={setEnableOpen}>
        <DialogHeader>
          <DialogTitle>Set an encryption passphrase</DialogTitle>
          <DialogDescription>
            There's no recovery if you forget it. Existing clips will be
            re-encrypted now.
          </DialogDescription>
        </DialogHeader>
        <div className="space-y-3">
          <div className="space-y-1.5">
            <Label>Passphrase</Label>
            <Input
              type="password"
              value={pass1}
              onChange={(e) => setPass1(e.target.value)}
            />
          </div>
          <div className="space-y-1.5">
            <Label>Confirm passphrase</Label>
            <Input
              type="password"
              value={pass2}
              onChange={(e) => setPass2(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && void doEnable()}
            />
          </div>
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={() => setEnableOpen(false)}>
            Cancel
          </Button>
          <Button disabled={busy} onClick={() => void doEnable()}>
            Enable encryption
          </Button>
        </DialogFooter>
      </Dialog>

      {/* Disable dialog */}
      <Dialog open={disableOpen} onOpenChange={setDisableOpen}>
        <DialogHeader>
          <DialogTitle>Disable encryption</DialogTitle>
          <DialogDescription>
            Enter your passphrase to decrypt your history back to plaintext.
          </DialogDescription>
        </DialogHeader>
        <Input
          type="password"
          autoFocus
          placeholder="Passphrase"
          value={pass1}
          onChange={(e) => setPass1(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && void doDisable()}
        />
        <DialogFooter>
          <Button variant="outline" onClick={() => setDisableOpen(false)}>
            Cancel
          </Button>
          <Button variant="destructive" disabled={busy} onClick={() => void doDisable()}>
            Disable
          </Button>
        </DialogFooter>
      </Dialog>
    </Section>
  );
}
