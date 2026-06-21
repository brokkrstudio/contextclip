import { useEffect, useState } from "react";
import { api } from "@/lib/api";
import type { Clip } from "@/types";
import { CategoryIcon } from "@/components/CategoryBadge";
import { cn } from "@/lib/utils";

// Process-path → icon data URL (or null). Shared across rows so each app's icon
// is fetched at most once per session.
const cache = new Map<string, string | null>();

function useAppIcon(path?: string | null): string | null {
  const [icon, setIcon] = useState<string | null>(() =>
    path ? (cache.get(path) ?? null) : null,
  );

  useEffect(() => {
    if (!path) {
      setIcon(null);
      return;
    }
    if (cache.has(path)) {
      setIcon(cache.get(path) ?? null);
      return;
    }
    let cancelled = false;
    void api
      .getAppIcon(path)
      .then((d) => {
        cache.set(path, d ?? null);
        if (!cancelled) setIcon(d ?? null);
      })
      .catch(() => cache.set(path, null));
    return () => {
      cancelled = true;
    };
  }, [path]);

  return icon;
}

/** The source app's icon, falling back to the (colored) category icon. */
export function SourceIcon({
  clip,
  className,
}: {
  clip: Clip;
  className?: string;
}) {
  const icon = useAppIcon(clip.source_process_path);

  // Color clips show a swatch of the actual color.
  if (clip.category === "color") {
    const value = (clip.text_content ?? clip.preview).trim();
    return (
      <span
        title={value}
        style={{ background: value }}
        className={cn(
          "block size-4 rounded-[3px] border border-border/60",
          className,
        )}
      />
    );
  }

  if (icon) {
    return (
      <img
        src={icon}
        alt={clip.source_app}
        title={clip.source_app}
        className={cn("size-4 rounded-[3px] object-contain", className)}
      />
    );
  }
  return <CategoryIcon category={clip.category} className={className} />;
}
