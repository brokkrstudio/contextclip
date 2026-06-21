import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  Search,
  CornerDownLeft,
  Eye,
  EyeOff,
  MoreHorizontal,
} from "lucide-react";
import { api } from "@/lib/api";
import type { Clip, Suggestion } from "@/types";
import { SourceIcon } from "@/components/SourceIcon";
import { Kbd } from "@/components/ui/misc";
import { relativeTime } from "@/lib/time";
import { cn, maskDots } from "@/lib/utils";

const PAGE = 10;
const FORMATS: { key: string; label: string }[] = [
  { key: "txt", label: "TXT" },
  { key: "md", label: "MD" },
  { key: "html", label: "HTML" },
  { key: "json", label: "JSON" },
];

function revealedText(clip: Clip): string {
  const t = (clip.text_content ?? clip.preview ?? "").replace(/\s+/g, " ").trim();
  return t.length > 90 ? t.slice(0, 90) + "…" : t;
}

export function SmartPasteOverlay() {
  const [query, setQuery] = useState("");
  const [items, setItems] = useState<Suggestion[]>([]);
  const [index, setIndex] = useState(0);
  const [reveal, setReveal] = useState(false);
  const [hasMore, setHasMore] = useState(false);
  const [menuId, setMenuId] = useState<string | null>(null);
  const [formatting, setFormatting] = useState(false);

  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const maxRef = useRef<number>(Number.POSITIVE_INFINITY); // effective cap
  const limitRef = useRef<number>(PAGE);
  const loadingRef = useRef(false);

  // Apply persisted theme + read the configured result count.
  useEffect(() => {
    void api.getSettings().then((s) => {
      const dark =
        s.theme === "dark" ||
        (s.theme === "system" &&
          window.matchMedia("(prefers-color-scheme: dark)").matches);
      document.documentElement.classList.toggle("dark", dark);
      maxRef.current =
        s.smart_paste_count === 0
          ? Number.POSITIVE_INFINITY
          : s.smart_paste_count;
    });
  }, []);

  const fetchPage = useCallback(async (q: string, lim: number) => {
    if (loadingRef.current) return;
    loadingRef.current = true;
    try {
      const res = await api.getTopSuggestions({ query: q, limit: lim });
      setItems(res);
      limitRef.current = lim;
      setHasMore(res.length >= lim && lim < maxRef.current);
    } catch {
      setItems([]);
      setHasMore(false);
    } finally {
      loadingRef.current = false;
    }
  }, []);

  const reset = useCallback(
    (q: string) => {
      setIndex(0);
      setMenuId(null);
      if (listRef.current) listRef.current.scrollTop = 0;
      const start = Math.min(PAGE, maxRef.current);
      void fetchPage(q, start);
    },
    [fetchPage],
  );

  // Reload whenever the overlay is opened (re-read settings too).
  useEffect(() => {
    const un = listen("overlay-open", () => {
      setQuery("");
      setReveal(false);
      void api.getSettings().then((s) => {
        maxRef.current =
          s.smart_paste_count === 0
            ? Number.POSITIVE_INFINITY
            : s.smart_paste_count;
        reset("");
      });
      setTimeout(() => inputRef.current?.focus(), 30);
    });
    reset("");
    setTimeout(() => inputRef.current?.focus(), 30);
    return () => {
      void un.then((f) => f());
    };
  }, [reset]);

  // Debounced search.
  useEffect(() => {
    const t = setTimeout(() => reset(query), 140);
    return () => clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [query]);

  const loadMore = useCallback(() => {
    if (loadingRef.current || !hasMore) return;
    const next = Math.min(limitRef.current + PAGE, maxRef.current);
    if (next <= limitRef.current) return;
    void fetchPage(query, next);
  }, [hasMore, query, fetchPage]);

  const onScroll = () => {
    const el = listRef.current;
    if (!el) return;
    if (el.scrollHeight - el.scrollTop - el.clientHeight < 80) loadMore();
  };

  const paste = useCallback(async (s: Suggestion | undefined) => {
    if (!s) return;
    await api.pasteClip(s.clip.id);
  }, []);

  const pasteAs = async (clip: Clip, format: string) => {
    if (formatting) return;
    setFormatting(true);
    try {
      await api.pasteClipAs(clip.id, format);
    } finally {
      setFormatting(false);
    }
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      void api.hideOverlay();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      setIndex((i) => {
        const next = Math.min(i + 1, items.length - 1);
        if (next >= items.length - 2) loadMore();
        return next;
      });
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setIndex((i) => Math.max(i - 1, 0));
    } else if (e.key === "Enter") {
      e.preventDefault();
      void paste(items[index]);
    } else if (e.ctrlKey && e.key.toLowerCase() === "r") {
      e.preventDefault();
      setReveal((v) => !v);
    } else if (!query && /^[1-9]$/.test(e.key) && items[Number(e.key) - 1]) {
      e.preventDefault();
      void paste(items[Number(e.key) - 1]);
    }
  };

  return (
    <div
      className="flex h-screen w-screen flex-col overflow-hidden rounded-lg border border-border bg-popover text-popover-foreground shadow-2xl"
      onKeyDown={onKeyDown}
    >
      {/* Search */}
      <div className="flex items-center gap-2.5 border-b border-border px-4 py-3">
        <Search className="size-4 shrink-0 text-muted-foreground" />
        <input
          ref={inputRef}
          autoFocus
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="Search your clipboard…"
          className="flex-1 bg-transparent text-sm outline-none placeholder:text-muted-foreground"
        />
        <button
          onClick={() => setReveal((v) => !v)}
          title={reveal ? "Hide sensitive (Ctrl+R)" : "Show sensitive (Ctrl+R)"}
          className="text-muted-foreground hover:text-foreground"
        >
          {reveal ? <EyeOff className="size-4" /> : <Eye className="size-4" />}
        </button>
        <span className="text-xs text-muted-foreground">Smart Paste</span>
      </div>

      {/* Results */}
      <div
        ref={listRef}
        onScroll={onScroll}
        className="min-h-0 flex-1 overflow-y-auto p-1.5"
      >
        {items.length === 0 ? (
          <div className="flex h-full items-center justify-center px-6 text-center text-sm text-muted-foreground">
            {query
              ? "No matching clips."
              : "Nothing to suggest yet — copy something first."}
          </div>
        ) : (
          items.map((s, i) => (
            <div
              key={s.clip.id}
              role="button"
              tabIndex={-1}
              onMouseEnter={() => setIndex(i)}
              onClick={() => void paste(s)}
              className={cn(
                "flex w-full cursor-pointer items-center gap-3 rounded-md px-2.5 py-2 text-left",
                i === index ? "bg-accent" : "hover:bg-accent/60",
              )}
            >
              <div className="flex size-7 shrink-0 items-center justify-center rounded-md bg-muted text-muted-foreground">
                <SourceIcon clip={s.clip} />
              </div>
              <div className="min-w-0 flex-1">
                <p
                  className={cn(
                    "truncate text-sm",
                    s.clip.is_sensitive && "text-muted-foreground",
                  )}
                >
                  {s.clip.is_sensitive ? (
                    reveal ? (
                      revealedText(s.clip)
                    ) : (
                      <span className="select-none tracking-[0.15em]">
                        {maskDots(s.clip.char_length)}
                      </span>
                    )
                  ) : (
                    s.clip.preview || "(empty)"
                  )}
                </p>
                <p className="truncate text-xs text-muted-foreground">
                  {s.clip.source_app !== "unknown"
                    ? s.clip.source_app
                    : "Unknown source"}{" "}
                  · {relativeTime(s.clip.last_copied_at)}
                </p>
              </div>

              {menuId === s.clip.id ? (
                <div
                  className="flex shrink-0 items-center gap-1"
                  onClick={(e) => e.stopPropagation()}
                >
                  {formatting ? (
                    <span className="text-[10px] text-muted-foreground">
                      Formatting…
                    </span>
                  ) : (
                    FORMATS.map((f) => (
                      <button
                        key={f.key}
                        title={`Paste as ${f.label}`}
                        onClick={() => void pasteAs(s.clip, f.key)}
                        className="rounded border border-border px-1.5 py-0.5 text-[10px] font-medium text-muted-foreground hover:bg-accent hover:text-foreground"
                      >
                        {f.label}
                      </button>
                    ))
                  )}
                </div>
              ) : (
                <div className="flex shrink-0 items-center gap-1.5">
                  {i < 9 && !query && <Kbd>{i + 1}</Kbd>}
                  <button
                    title="Paste as…"
                    onClick={(e) => {
                      e.stopPropagation();
                      setMenuId(s.clip.id);
                    }}
                    className="text-muted-foreground hover:text-foreground"
                  >
                    <MoreHorizontal className="size-4" />
                  </button>
                  {i === index && (
                    <CornerDownLeft className="size-3.5 text-muted-foreground" />
                  )}
                </div>
              )}
            </div>
          ))
        )}
      </div>

      {/* Footer */}
      <div className="flex items-center justify-between border-t border-border px-4 py-2 text-xs text-muted-foreground">
        <div className="flex items-center gap-3">
          <span className="flex items-center gap-1">
            <Kbd>↑</Kbd>
            <Kbd>↓</Kbd> navigate
          </span>
          <span className="flex items-center gap-1">
            <Kbd>↵</Kbd> paste
          </span>
        </div>
        <span className="flex items-center gap-1">
          <Kbd>esc</Kbd> close
        </span>
      </div>
    </div>
  );
}
