import { create } from "zustand";
import { CheckCircle2, AlertCircle, Info, X, Copy } from "lucide-react";
import { cn } from "@/lib/utils";

type ToastKind = "success" | "error" | "info";
interface Toast {
  id: number;
  message: string;
  kind: ToastKind;
  sticky: boolean;
}

interface ToastStore {
  toasts: Toast[];
  push: (message: string, kind?: ToastKind, sticky?: boolean) => void;
  dismiss: (id: number) => void;
}

let counter = 0;

const useToastStore = create<ToastStore>((set) => ({
  toasts: [],
  push: (message, kind = "info", sticky) => {
    const id = ++counter;
    // Errors stay until dismissed so they can be read and copied.
    const isSticky = sticky ?? kind === "error";
    set((s) => ({ toasts: [...s.toasts, { id, message, kind, sticky: isSticky }] }));
    if (!isSticky) {
      setTimeout(() => {
        set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) }));
      }, 2600);
    }
  },
  dismiss: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
}));

/** Imperative helper usable outside React render. */
export const toast = {
  success: (m: string) => useToastStore.getState().push(m, "success"),
  error: (m: string) => useToastStore.getState().push(m, "error"),
  info: (m: string) => useToastStore.getState().push(m, "info"),
};

const ICONS = { success: CheckCircle2, error: AlertCircle, info: Info };

export function Toaster() {
  const toasts = useToastStore((s) => s.toasts);
  const dismiss = useToastStore((s) => s.dismiss);
  return (
    <div className="pointer-events-none fixed bottom-4 right-4 z-[60] flex max-w-[min(440px,90vw)] flex-col gap-2">
      {toasts.map((t) => {
        const Icon = ICONS[t.kind];
        return (
          <div
            key={t.id}
            className={cn(
              "pointer-events-auto flex items-start gap-2 rounded-md border border-border bg-card px-3 py-2 text-sm shadow-lg animate-scale-in",
              t.kind === "error" && "border-destructive/40",
            )}
          >
            <Icon
              className={cn(
                "mt-0.5 size-4 shrink-0",
                t.kind === "success" && "text-emerald-500",
                t.kind === "error" && "text-destructive",
                t.kind === "info" && "text-muted-foreground",
              )}
            />
            <span className="min-w-0 flex-1 select-text whitespace-pre-wrap break-words">
              {t.message}
            </span>
            {t.sticky && (
              <button
                title="Copy message"
                onClick={() => void navigator.clipboard.writeText(t.message)}
                className="mt-0.5 shrink-0 text-muted-foreground hover:text-foreground"
              >
                <Copy className="size-3.5" />
              </button>
            )}
            <button
              title="Dismiss"
              onClick={() => dismiss(t.id)}
              className="mt-0.5 shrink-0 text-muted-foreground hover:text-foreground"
            >
              <X className="size-3.5" />
            </button>
          </div>
        );
      })}
    </div>
  );
}
