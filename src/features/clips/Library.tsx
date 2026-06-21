import { useEffect, useMemo, useState } from "react";
import {
  Clipboard,
  MousePointerClick,
  Trash2,
  ScanSearch,
} from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { SearchInput } from "./SearchInput";
import { FilterChips, type ChipKey } from "./FilterChips";
import { ClipListItem } from "./ClipListItem";
import { ClipDetailPanel } from "./ClipDetailPanel";
import { EmptyState } from "@/components/EmptyState";
import { Button } from "@/components/ui/button";
import { Kbd } from "@/components/ui/misc";
import { ConfirmDialog } from "@/components/ui/dialog";
import { api } from "@/lib/api";
import { toast } from "@/components/ui/toast";
import type { Clip } from "@/types";
import { cn } from "@/lib/utils";
import { SnippetsSettings } from "@/features/settings/SnippetsSettings";

export function Library() {
  const clips = useAppStore((s) => s.clips);
  const loading = useAppStore((s) => s.loading);
  const selectedId = useAppStore((s) => s.selectedId);
  const select = useAppStore((s) => s.select);
  const query = useAppStore((s) => s.query);
  const category = useAppStore((s) => s.category);
  const refreshClips = useAppStore((s) => s.refreshClips);

  const [chip, setChip] = useState<ChipKey>("all");
  const [confirmClear, setConfirmClear] = useState(false);
  const [aiAvailable, setAiAvailable] = useState(false);
  const [semantic, setSemantic] = useState(false);
  const [semanticResults, setSemanticResults] = useState<Clip[] | null>(null);

  useEffect(() => {
    void api.aiStatus().then((s) => setAiAvailable(s.available));
  }, []);

  // Semantic search: when on, query is matched by meaning via embeddings.
  useEffect(() => {
    if (!semantic) {
      setSemanticResults(null);
      return;
    }
    if (!query.trim()) {
      setSemanticResults(null);
      return;
    }
    let cancelled = false;
    const t = setTimeout(() => {
      void api
        .aiSemanticSearch(query, 40)
        .then((res) => !cancelled && setSemanticResults(res))
        .catch(() => !cancelled && setSemanticResults([]));
    }, 200);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
  }, [semantic, query]);

  const source = semantic && semanticResults ? semanticResults : clips;

  const visible = useMemo(() => {
    switch (chip) {
      case "pinned":
        return source.filter((c) => c.is_pinned);
      case "favorite":
        return source.filter((c) => c.is_favorite);
      case "sensitive":
        return source.filter((c) => c.is_sensitive);
      default:
        return source;
    }
  }, [source, chip]);

  const selected =
    visible.find((c) => c.id === selectedId) ?? visible[0] ?? null;

  const clearAll = async () => {
    await api.clearClips();
    await refreshClips();
    toast.info("History cleared");
  };

  // The "Snippets" sidebar view reuses the snippet manager in the main area.
  if (category === "snippets") {
    return (
      <div className="h-full overflow-y-auto">
        <div className="mx-auto max-w-2xl px-6 py-6">
          <SnippetsSettings />
        </div>
      </div>
    );
  }

  return (
    <div className="flex h-full min-w-0">
      {/* List column */}
      <div className="flex min-w-0 flex-1 flex-col border-r border-border">
        <div className="flex flex-col gap-2 border-b border-border p-3">
          <div className="flex items-center gap-2">
            <SearchInput />
            {aiAvailable && (
              <Button
                variant="ghost"
                size="icon"
                title={
                  semantic ? "Semantic search on" : "Search by meaning (AI)"
                }
                className={cn(semantic && "bg-secondary text-secondary-foreground")}
                onClick={() => setSemantic((v) => !v)}
              >
                <ScanSearch />
              </Button>
            )}
            <Button
              variant="ghost"
              size="icon"
              title="Clear all history"
              onClick={() => setConfirmClear(true)}
            >
              <Trash2 />
            </Button>
          </div>
          <FilterChips active={chip} onChange={setChip} />
        </div>

        <div className="min-h-0 flex-1 overflow-y-auto">
          {visible.length === 0 ? (
            loading ? (
              <ListSkeleton />
            ) : query ? (
              <EmptyState
                icon={Clipboard}
                title="No matches"
                description="Try a different search, or clear the filters."
              />
            ) : (
              <EmptyState
                icon={Clipboard}
                title="Nothing here yet"
                description="Copy something and it'll show up automatically. Your clipboard, with context."
              />
            )
          ) : (
            visible.map((clip) => (
              <ClipListItem
                key={clip.id}
                clip={clip}
                active={selected?.id === clip.id}
                onSelect={() => select(clip.id)}
              />
            ))
          )}
        </div>
      </div>

      {/* Detail column */}
      <div className="hidden w-[420px] shrink-0 lg:block">
        {selected ? (
          <ClipDetailPanel clip={selected} />
        ) : (
          <EmptyState
            icon={MousePointerClick}
            title="Select a clip"
            description="Pick an item from the list to see its full content and where it came from."
          >
            <p className="text-xs text-muted-foreground">
              Tip: press <Kbd>Ctrl</Kbd> <Kbd>Shift</Kbd> <Kbd>V</Kbd> anywhere
              for smart paste.
            </p>
          </EmptyState>
        )}
      </div>

      <ConfirmDialog
        open={confirmClear}
        onOpenChange={setConfirmClear}
        title="Clear all history?"
        description="This permanently deletes every saved clip. Pinned items are removed too."
        confirmLabel="Clear everything"
        destructive
        onConfirm={() => void clearAll()}
      />
    </div>
  );
}

function ListSkeleton() {
  return (
    <div className="divide-y divide-border/60">
      {Array.from({ length: 8 }).map((_, i) => (
        <div key={i} className="flex items-start gap-3 px-3 py-3">
          <div className="size-7 shrink-0 animate-pulse rounded-md bg-muted" />
          <div className="flex-1 space-y-2">
            <div className="h-3 w-3/4 animate-pulse rounded bg-muted" />
            <div className="h-2.5 w-1/2 animate-pulse rounded bg-muted" />
          </div>
        </div>
      ))}
    </div>
  );
}
