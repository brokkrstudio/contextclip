import { AppWindow } from "lucide-react";
import type { Clip } from "@/types";
import { relativeTime } from "@/lib/time";
import { cn } from "@/lib/utils";

/** "Saved from Chrome · pricing page · 4 minutes ago" */
export function SourceBadge({
  clip,
  className,
}: {
  clip: Clip;
  className?: string;
}) {
  const app =
    clip.source_app && clip.source_app !== "unknown" ? clip.source_app : null;
  const title =
    clip.source_window_title && clip.source_window_title !== "unknown"
      ? clip.source_window_title
      : null;

  return (
    <span
      className={cn(
        "inline-flex min-w-0 items-center gap-1 text-xs text-muted-foreground",
        className,
      )}
    >
      <AppWindow className="size-3 shrink-0" />
      <span className="truncate">
        {app ? <span className="capitalize">{app}</span> : "Unknown source"}
        {title && <span className="text-muted-foreground/70"> · {title}</span>}
        <span className="text-muted-foreground/70">
          {" "}
          · {relativeTime(clip.last_copied_at)}
        </span>
      </span>
    </span>
  );
}
