import type { LucideIcon } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { SIDEBAR_ITEMS, iconByName } from "@/lib/categories";
import { cn } from "@/lib/utils";

export function Sidebar() {
  const category = useAppStore((s) => s.category);
  const setCategory = useAppStore((s) => s.setCategory);
  const view = useAppStore((s) => s.view);
  const setView = useAppStore((s) => s.setView);
  const clips = useAppStore((s) => s.clips);
  const customCategories = useAppStore((s) => s.customCategories);

  const onSelect = (key: string) => {
    if (view !== "library") setView("library");
    setCategory(key);
  };

  const renderItem = (
    key: string,
    label: string,
    Icon: LucideIcon,
    color: string,
    title: string,
  ) => {
    const active = view === "library" && category === key;
    const showCount =
      active && key !== "recent" && key !== "snippets";
    return (
      <button
        key={key}
        title={title}
        onClick={() => onSelect(key)}
        className={cn(
          "group flex items-center gap-2.5 rounded-md px-2.5 py-1.5 text-sm transition-colors",
          active
            ? "bg-secondary font-medium text-secondary-foreground"
            : "text-muted-foreground hover:bg-accent hover:text-accent-foreground",
        )}
      >
        <Icon className={cn("size-4 shrink-0", color)} />
        <span className="truncate">{label}</span>
        {showCount && (
          <span className="ml-auto text-xs tabular-nums text-muted-foreground">
            {clips.length}
          </span>
        )}
      </button>
    );
  };

  return (
    <nav className="flex w-52 shrink-0 flex-col gap-0.5 overflow-y-auto border-r border-border p-2">
      {SIDEBAR_ITEMS.map((item) =>
        renderItem(item.key, item.label, item.icon, item.color, item.description),
      )}

      {customCategories.length > 0 && (
        <>
          <p className="mt-3 px-2.5 pb-1 text-[10px] font-semibold uppercase tracking-wide text-muted-foreground/70">
            Custom
          </p>
          {customCategories.map((c) =>
            renderItem(
              `custom:${c.id}`,
              c.name,
              iconByName(c.icon),
              "text-zinc-500",
              c.name,
            ),
          )}
        </>
      )}
    </nav>
  );
}
