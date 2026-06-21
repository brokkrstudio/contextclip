import { Pin, Star, ShieldAlert, Copy } from "lucide-react";
import type { Clip } from "@/types";
import { SourceIcon } from "@/components/SourceIcon";
import { AiBadge } from "@/components/AiBadge";
import { SourceBadge } from "@/components/SourceBadge";
import { Button } from "@/components/ui/button";
import { useClipActions } from "./useClipActions";
import { cn, maskDots } from "@/lib/utils";

export function ClipListItem({
  clip,
  active,
  onSelect,
}: {
  clip: Clip;
  active: boolean;
  onSelect: () => void;
}) {
  const actions = useClipActions();
  const dragText = clip.text_content ?? clip.preview;
  const canDrag = clip.content_type !== "image" && dragText.length > 0;

  return (
    <button
      onClick={onSelect}
      draggable={canDrag}
      onDragStart={(e) => {
        e.dataTransfer.setData("text/plain", dragText);
        if (clip.category === "link") {
          e.dataTransfer.setData("text/uri-list", dragText);
        }
        e.dataTransfer.effectAllowed = "copy";
      }}
      className={cn(
        "group flex w-full items-start gap-3 border-b border-border/60 px-3 py-2.5 text-left transition-colors",
        active ? "bg-secondary" : "hover:bg-accent/60",
        canDrag && "cursor-grab active:cursor-grabbing",
      )}
    >
      <div className="mt-0.5 flex size-7 shrink-0 items-center justify-center rounded-md bg-muted text-muted-foreground">
        <SourceIcon clip={clip} />
      </div>

      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-1.5">
          <p
            className={cn(
              "min-w-0 flex-1 truncate text-sm",
              clip.is_sensitive && "text-muted-foreground",
            )}
          >
            {clip.is_sensitive ? (
              <span className="select-none tracking-[0.15em]">
                {maskDots(clip.char_length)}
              </span>
            ) : (
              clip.preview || "(empty)"
            )}
          </p>
          {clip.ai_enriched && <AiBadge className="shrink-0" label="" />}
          {clip.is_pinned && (
            <Pin className="size-3 shrink-0 text-muted-foreground" />
          )}
          {clip.is_favorite && (
            <Star className="size-3 shrink-0 fill-amber-400 text-amber-400" />
          )}
          {clip.is_sensitive && (
            <ShieldAlert className="size-3 shrink-0 text-amber-500" />
          )}
        </div>
        <div className="mt-1 flex items-center gap-2">
          <SourceBadge clip={clip} className="min-w-0 flex-1" />
          {clip.copy_count > 1 && (
            <span className="shrink-0 text-[11px] text-muted-foreground/70">
              copied {clip.copy_count}×
            </span>
          )}
        </div>
      </div>

      <div
        className="shrink-0 opacity-0 transition-opacity group-hover:opacity-100"
        onClick={(e) => e.stopPropagation()}
      >
        <Button
          variant="ghost"
          size="icon-sm"
          title="Copy"
          onClick={() => void actions.copy(clip.id)}
        >
          <Copy />
        </Button>
      </div>
    </button>
  );
}
