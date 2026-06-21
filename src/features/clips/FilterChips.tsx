import { Pin, Star, ShieldAlert } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { cn } from "@/lib/utils";

type ChipKey = "all" | "pinned" | "favorite" | "sensitive";

const CHIPS: { key: ChipKey; label: string; icon?: typeof Pin }[] = [
  { key: "all", label: "All" },
  { key: "pinned", label: "Pinned", icon: Pin },
  { key: "favorite", label: "Favorites", icon: Star },
  { key: "sensitive", label: "Sensitive", icon: ShieldAlert },
];

/**
 * Quick client-side refinement on top of the current category list. Kept simple:
 * filters the already-loaded clips rather than issuing new queries.
 */
export function FilterChips({
  active,
  onChange,
}: {
  active: ChipKey;
  onChange: (key: ChipKey) => void;
}) {
  const clips = useAppStore((s) => s.clips);

  const counts: Record<ChipKey, number> = {
    all: clips.length,
    pinned: clips.filter((c) => c.is_pinned).length,
    favorite: clips.filter((c) => c.is_favorite).length,
    sensitive: clips.filter((c) => c.is_sensitive).length,
  };

  return (
    <div className="flex items-center gap-1.5">
      {CHIPS.map((chip) => {
        const Icon = chip.icon;
        const isActive = active === chip.key;
        return (
          <button
            key={chip.key}
            onClick={() => onChange(chip.key)}
            className={cn(
              "inline-flex items-center gap-1 rounded-full border px-2.5 py-1 text-xs font-medium transition-colors",
              isActive
                ? "border-primary bg-primary text-primary-foreground"
                : "border-border text-muted-foreground hover:bg-accent",
            )}
          >
            {Icon && <Icon className="size-3" />}
            {chip.label}
            <span className="tabular-nums opacity-70">{counts[chip.key]}</span>
          </button>
        );
      })}
    </div>
  );
}

export type { ChipKey };
