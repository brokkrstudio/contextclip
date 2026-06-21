import { useEffect, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  Copy,
  ClipboardPaste,
  Pin,
  Star,
  Trash2,
  Eye,
  EyeOff,
  ShieldAlert,
  Wand2,
  Loader2,
  ExternalLink,
} from "lucide-react";
import type { Clip } from "@/types";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { Separator } from "@/components/ui/misc";
import { CategoryBadge } from "@/components/CategoryBadge";
import { AiBadge } from "@/components/AiBadge";
import { ConfirmDialog } from "@/components/ui/dialog";
import { useClipActions } from "./useClipActions";
import { api } from "@/lib/api";
import { useAppStore } from "@/stores/useAppStore";
import { toast } from "@/components/ui/toast";
import { relativeTime } from "@/lib/time";
import { maskDots } from "@/lib/utils";

/** Dotted placeholder used for hidden image clips. */
function DotsBox({ lines }: { lines: number }) {
  return (
    <div className="space-y-2 rounded-md border border-border bg-muted/40 p-4 font-mono text-xs tracking-[0.2em] text-muted-foreground">
      {Array.from({ length: lines }).map((_, i) => (
        <div key={i} className="select-none">
          {maskDots(40 - i * 6, 40)}
        </div>
      ))}
    </div>
  );
}

function MetaRow({ label, value }: { label: string; value: React.ReactNode }) {
  if (!value || value === "unknown") return null;
  return (
    <div className="flex items-start justify-between gap-3 py-1 text-xs">
      <span className="shrink-0 text-muted-foreground">{label}</span>
      <span className="min-w-0 break-words text-right font-medium">{value}</span>
    </div>
  );
}

export function ClipDetailPanel({ clip }: { clip: Clip }) {
  const actions = useClipActions();
  const refreshClips = useAppStore((s) => s.refreshClips);
  const [revealed, setRevealed] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [aiAvailable, setAiAvailable] = useState(false);
  const [enriching, setEnriching] = useState(false);
  const [enrichError, setEnrichError] = useState<string | null>(null);

  useEffect(() => setRevealed(false), [clip.id]);
  useEffect(() => setEnrichError(null), [clip.id]);
  useEffect(() => {
    void api.aiStatus().then((s) => setAiAvailable(s.available));
  }, []);

  const enrich = async () => {
    setEnriching(true);
    setEnrichError(null);
    try {
      await api.aiEnrichClip(clip.id);
      await refreshClips();
      toast.success("Analyzed with AI");
    } catch (e) {
      const msg = String(e);
      setEnrichError(msg);
      toast.error(msg);
    } finally {
      setEnriching(false);
    }
  };

  const notSensitive = async () => {
    try {
      await api.markNotSensitive(clip.id);
      await refreshClips();
      toast.success("Marked as not sensitive — won't flag this again");
    } catch (e) {
      toast.error(String(e));
    }
  };

  const hideContent = clip.is_sensitive && !revealed;

  return (
    <div className="flex h-full flex-col">
      {/* Actions */}
      <div className="flex items-center gap-1.5 border-b border-border px-3 py-2">
        <Button size="sm" onClick={() => void actions.paste(clip.id)}>
          <ClipboardPaste /> Paste
        </Button>
        <Button
          size="sm"
          variant="outline"
          onClick={() => void actions.copy(clip.id)}
        >
          <Copy /> Copy
        </Button>
        {aiAvailable && (
          <Button
            size="sm"
            variant="outline"
            disabled={enriching}
            title="Re-analyze with the local model"
            onClick={() => void enrich()}
          >
            {enriching ? <Loader2 className="animate-spin" /> : <Wand2 />}
            Enhance with AI
          </Button>
        )}
        <div className="ml-auto flex items-center gap-1">
          <Button
            variant="ghost"
            size="icon-sm"
            title={clip.is_pinned ? "Unpin" : "Pin"}
            onClick={() => void actions.togglePin(clip.id, !clip.is_pinned)}
          >
            <Pin
              className={clip.is_pinned ? "fill-current text-foreground" : ""}
            />
          </Button>
          <Button
            variant="ghost"
            size="icon-sm"
            title={clip.is_favorite ? "Unfavorite" : "Favorite"}
            onClick={() =>
              void actions.toggleFavorite(clip.id, !clip.is_favorite)
            }
          >
            <Star
              className={
                clip.is_favorite ? "fill-amber-400 text-amber-400" : ""
              }
            />
          </Button>
          <Button
            variant="ghost"
            size="icon-sm"
            title="Delete"
            onClick={() => setConfirmDelete(true)}
          >
            <Trash2 />
          </Button>
        </div>
      </div>

      {/* Content */}
      <div className="min-h-0 flex-1 overflow-y-auto p-4">
        <div className="mb-3 flex flex-wrap items-center gap-2">
          <CategoryBadge category={clip.category} />
          {clip.tags.map((t) => (
            <Badge key={t} variant="outline">
              {t}
            </Badge>
          ))}
          {clip.is_sensitive && (
            <Badge variant="warning">
              <ShieldAlert className="size-3" /> Sensitive
            </Badge>
          )}
          {clip.ai_enriched && <AiBadge title="Category, tags or summary added by AI" />}
        </div>

        {enrichError && (
          <div className="mb-3 flex items-start justify-between gap-2 rounded-md border border-destructive/40 bg-destructive/5 px-3 py-2 text-xs text-destructive">
            <span className="min-w-0 select-text break-words">
              AI error: {enrichError}
            </span>
            <button
              className="shrink-0 underline"
              onClick={() => void navigator.clipboard.writeText(enrichError)}
            >
              copy
            </button>
          </div>
        )}

        {clip.summary && (
          <p className="mb-3 flex items-center gap-1.5 text-sm text-muted-foreground">
            {clip.summary}
            <AiBadge label="" title="AI summary" />
          </p>
        )}

        {clip.is_sensitive && (
          <div className="mb-3 flex items-center justify-between gap-2 rounded-md border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-xs text-amber-700 dark:text-amber-300">
            <span className="min-w-0 truncate">
              {clip.sensitivity_reason ?? "This item looks sensitive"}
            </span>
            <Button
              variant="ghost"
              size="sm"
              className="h-6 shrink-0 px-2 text-amber-700 hover:bg-amber-500/20 dark:text-amber-300"
              title="This isn't sensitive — don't flag it again"
              onClick={() => void notSensitive()}
            >
              Not sensitive
            </Button>
          </div>
        )}

        <div className="relative">
          {clip.content_type === "image" && clip.image_path ? (
            hideContent ? (
              <DotsBox lines={3} />
            ) : (
              <img
                src={convertFileSrc(clip.image_path)}
                alt="Clipboard image"
                className="max-h-80 w-auto rounded-md border border-border object-contain"
              />
            )
          ) : (
            <pre
              draggable
              onDragStart={(e) => {
                e.dataTransfer.setData(
                  "text/plain",
                  clip.text_content ?? clip.preview,
                );
                e.dataTransfer.effectAllowed = "copy";
              }}
              title="Drag to paste into another app"
              className="max-h-96 cursor-grab select-text overflow-auto whitespace-pre-wrap break-words rounded-md border border-border bg-muted/40 p-3 pr-9 font-mono text-xs leading-relaxed tracking-[0.15em] active:cursor-grabbing"
            >
              {hideContent
                ? maskDots(clip.char_length, 40)
                : (clip.text_content ?? clip.preview)}
            </pre>
          )}

          {clip.is_sensitive && (
            <button
              onClick={() => setRevealed((v) => !v)}
              title={revealed ? "Hide" : "Reveal"}
              className="absolute right-2 top-2 rounded-md border border-border bg-card/90 p-1.5 text-muted-foreground shadow-sm transition-colors hover:text-foreground"
            >
              {revealed ? (
                <EyeOff className="size-3.5" />
              ) : (
                <Eye className="size-3.5" />
              )}
            </button>
          )}
        </div>

        {clip.source_url && (
          <div className="mt-2 flex items-start justify-between gap-2">
            <p className="min-w-0 break-all text-xs text-muted-foreground">
              {clip.source_url}
            </p>
            {/^https?:\/\//.test(clip.source_url) && (
              <Button
                variant="outline"
                size="sm"
                className="h-6 shrink-0 px-2"
                title="Open the source tab in your browser"
                onClick={() => void api.openUrl(clip.source_url!)}
              >
                <ExternalLink /> Open
              </Button>
            )}
          </div>
        )}

        <Separator className="my-4" />

        {/* Metadata */}
        <div className="space-y-0.5">
          <p className="mb-1 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
            Details
          </p>
          <MetaRow label="Source app" value={clip.source_app} />
          <MetaRow label="Process" value={clip.source_process} />
          <MetaRow label="Window" value={clip.source_window_title} />
          <MetaRow label="First copied" value={relativeTime(clip.copied_at)} />
          <MetaRow label="Last copied" value={relativeTime(clip.last_copied_at)} />
          <MetaRow label="Copied" value={`${clip.copy_count}×`} />
          <MetaRow label="Pasted" value={`${clip.paste_count}×`} />
          {clip.char_length > 0 && (
            <MetaRow label="Length" value={`${clip.char_length} chars`} />
          )}
        </div>
      </div>

      <ConfirmDialog
        open={confirmDelete}
        onOpenChange={setConfirmDelete}
        title="Delete this clip?"
        description="This permanently removes it from your history."
        confirmLabel="Delete"
        destructive
        onConfirm={() => void actions.remove(clip.id)}
      />
    </div>
  );
}
