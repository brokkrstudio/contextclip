import { useEffect, useState } from "react";
import { Search, X } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { Input } from "@/components/ui/input";

/** Debounced search bound to the store query. */
export function SearchInput() {
  const query = useAppStore((s) => s.query);
  const setQuery = useAppStore((s) => s.setQuery);
  const [value, setValue] = useState(query);

  useEffect(() => setValue(query), [query]);

  useEffect(() => {
    const t = setTimeout(() => {
      if (value !== query) setQuery(value);
    }, 180);
    return () => clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [value]);

  return (
    <div className="relative flex-1">
      <Search className="pointer-events-none absolute left-2.5 top-1/2 size-4 -translate-y-1/2 text-muted-foreground" />
      <Input
        value={value}
        onChange={(e) => setValue(e.target.value)}
        placeholder="Search content, app, window, tag…"
        className="pl-8 pr-8"
      />
      {value && (
        <button
          onClick={() => {
            setValue("");
            setQuery("");
          }}
          className="absolute right-2 top-1/2 -translate-y-1/2 text-muted-foreground hover:text-foreground"
          title="Clear"
        >
          <X className="size-4" />
        </button>
      )}
    </div>
  );
}
