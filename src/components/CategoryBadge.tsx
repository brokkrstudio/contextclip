import { useAppStore } from "@/stores/useAppStore";
import { resolveCategory } from "@/lib/categories";
import { cn } from "@/lib/utils";

export function CategoryBadge({
  category,
  className,
  showLabel = true,
}: {
  category: string;
  className?: string;
  showLabel?: boolean;
}) {
  const custom = useAppStore((s) => s.customCategories);
  const { label, icon: Icon, color, description } = resolveCategory(
    category,
    custom,
  );
  return (
    <span
      title={description}
      className={cn(
        "inline-flex items-center gap-1 text-xs text-muted-foreground",
        className,
      )}
    >
      <Icon className={cn("size-3.5", color)} />
      {showLabel && label}
    </span>
  );
}

export function CategoryIcon({
  category,
  className,
}: {
  category: string;
  className?: string;
}) {
  const custom = useAppStore((s) => s.customCategories);
  const { icon: Icon, color, description } = resolveCategory(category, custom);
  return <Icon className={cn("size-4", color, className)} aria-label={description} />;
}
