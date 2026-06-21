import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Kbd } from "@/components/ui/misc";

const MODS = new Set(["Control", "Shift", "Alt", "Meta"]);

function eventToAccelerator(e: KeyboardEvent): string | null {
  const parts: string[] = [];
  if (e.ctrlKey) parts.push("Control");
  if (e.shiftKey) parts.push("Shift");
  if (e.altKey) parts.push("Alt");
  if (e.metaKey) parts.push("Super");

  let key = e.key;
  if (MODS.has(key)) return null; // wait for a non-modifier key
  if (key === " ") key = "Space";
  else if (key.length === 1) key = key.toUpperCase();

  if (parts.length === 0) return null; // require at least one modifier
  parts.push(key);
  return parts.join("+");
}

/** Captures a key combination and returns a Tauri accelerator string. */
export function ShortcutRecorder({
  value,
  onChange,
}: {
  value: string;
  onChange: (accelerator: string) => void;
}) {
  const [recording, setRecording] = useState(false);

  useEffect(() => {
    if (!recording) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      if (e.key === "Escape") {
        setRecording(false);
        return;
      }
      const accel = eventToAccelerator(e);
      if (accel) {
        onChange(accel);
        setRecording(false);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [recording, onChange]);

  return (
    <div className="flex items-center gap-2">
      <div className="flex min-w-[140px] items-center justify-center gap-1 rounded-md border border-border px-3 py-1.5">
        {recording ? (
          <span className="text-xs text-muted-foreground">Press keys…</span>
        ) : (
          value.split("+").map((part, i) => <Kbd key={i}>{part}</Kbd>)
        )}
      </div>
      <Button
        variant="outline"
        size="sm"
        onClick={() => setRecording((r) => !r)}
      >
        {recording ? "Cancel" : "Change"}
      </Button>
    </div>
  );
}
