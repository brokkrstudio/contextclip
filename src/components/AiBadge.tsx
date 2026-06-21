import { Wand2 } from "lucide-react";
import { cn } from "@/lib/utils";

/**
 * Small, understated marker that a value was set/added by the local model.
 * Deliberately plain text — no glow, no sparkle.
 */
export function AiBadge({
  className,
  label = "AI",
  title = "Added by AI",
}: {
  className?: string;
  label?: string;
  title?: string;
}) {
  return (
    <span
      title={title}
      className={cn(
        "inline-flex items-center gap-0.5 rounded border border-border px-1 py-px text-[9px] font-semibold uppercase tracking-wide text-muted-foreground",
        className,
      )}
    >
      <Wand2 className="size-2.5" />
      {label}
    </span>
  );
}
