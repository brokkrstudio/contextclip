import { api } from "@/lib/api";
import { useAppStore } from "@/stores/useAppStore";
import { toast } from "@/components/ui/toast";

/** Shared clip mutations with optimistic refresh + toasts. */
export function useClipActions() {
  const refreshClips = useAppStore((s) => s.refreshClips);

  return {
    copy: async (id: string) => {
      await api.copyClip(id);
      toast.success("Copied to clipboard");
    },
    paste: async (id: string) => {
      await api.pasteClip(id);
    },
    togglePin: async (id: string, pinned: boolean) => {
      await api.pinClip(id, pinned);
      await refreshClips();
    },
    toggleFavorite: async (id: string, favorite: boolean) => {
      await api.favoriteClip(id, favorite);
      await refreshClips();
    },
    remove: async (id: string) => {
      await api.deleteClip(id);
      await refreshClips();
      toast.info("Clip deleted");
    },
  };
}
