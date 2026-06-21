import { useState } from "react";
import { Lock, Loader2 } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

export function LockScreen() {
  const unlock = useAppStore((s) => s.unlock);
  const [passphrase, setPassphrase] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const submit = async () => {
    if (!passphrase || busy) return;
    setBusy(true);
    setError("");
    try {
      const ok = await unlock(passphrase);
      if (!ok) setError("Wrong passphrase. Try again.");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
      setPassphrase("");
    }
  };

  return (
    <div className="flex h-full items-center justify-center bg-background p-6">
      <div className="w-full max-w-sm text-center">
        <div className="mx-auto mb-4 flex size-12 items-center justify-center rounded-xl bg-secondary">
          <Lock className="size-5" />
        </div>
        <h1 className="text-lg font-semibold tracking-tight">
          ContextClip is locked
        </h1>
        <p className="mt-1 text-sm text-muted-foreground">
          Enter your passphrase to decrypt your clipboard history.
        </p>

        <div className="mt-6 space-y-2 text-left">
          <Input
            type="password"
            autoFocus
            value={passphrase}
            placeholder="Passphrase"
            onChange={(e) => setPassphrase(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") void submit();
            }}
          />
          {error && <p className="text-xs text-destructive">{error}</p>}
          <Button className="w-full" disabled={busy} onClick={() => void submit()}>
            {busy && <Loader2 className="animate-spin" />}
            Unlock
          </Button>
        </div>

        <p className="mt-4 text-xs text-muted-foreground">
          There's no recovery if you forget this passphrase.
        </p>
      </div>
    </div>
  );
}
