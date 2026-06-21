import { create } from "zustand";
import { api } from "@/lib/api";
import type {
  CaptureStatus,
  Clip,
  ClipFilter,
  CustomCategory,
  Settings,
} from "@/types";

type View = "library" | "settings" | "onboarding";

interface AppStore {
  settings: Settings | null;
  clips: Clip[];
  loading: boolean;
  selectedId: string | null;
  category: string; // sidebar key
  query: string;
  captureStatus: CaptureStatus | null;
  view: View;
  locked: boolean;
  customCategories: CustomCategory[];

  init: () => Promise<void>;
  unlock: (passphrase: string) => Promise<boolean>;
  lock: () => Promise<void>;
  refreshCustomCategories: () => Promise<void>;
  refreshClips: () => Promise<void>;
  refreshSettings: () => Promise<void>;
  refreshCaptureStatus: () => Promise<void>;
  updateSetting: (key: string, value: unknown) => Promise<void>;
  setCategory: (key: string) => void;
  setQuery: (q: string) => void;
  select: (id: string | null) => void;
  setView: (view: View) => void;
}

function buildFilter(category: string, query: string): ClipFilter {
  const filter: ClipFilter = { limit: 500 };
  if (query.trim()) filter.query = query.trim();
  switch (category) {
    case "all":
    case "recent":
      break;
    case "pinned":
      filter.only_pinned = true;
      break;
    default:
      filter.category = category;
  }
  return filter;
}

export const useAppStore = create<AppStore>((set, get) => ({
  settings: null,
  clips: [],
  loading: false,
  selectedId: null,
  category: "all",
  query: "",
  captureStatus: null,
  view: "library",
  locked: false,
  customCategories: [],

  init: async () => {
    await get().refreshSettings();

    // If the vault is enabled but not yet unlocked, gate everything behind the
    // lock screen and load nothing until the passphrase is entered.
    try {
      const enc = await api.encryptionStatus();
      if (enc.enabled && !enc.unlocked) {
        set({ locked: true });
        return;
      }
    } catch {
      /* treat as unlocked */
    }
    set({ locked: false });

    const settings = get().settings;
    if (settings && !settings.onboarding_complete) {
      set({ view: "onboarding" });
    }
    await get().refreshCustomCategories();
    await get().refreshClips();
    await get().refreshCaptureStatus();
  },

  refreshCustomCategories: async () => {
    try {
      set({ customCategories: await api.listCustomCategories() });
    } catch {
      /* ignore */
    }
  },

  unlock: async (passphrase) => {
    const ok = await api.unlockEncryption(passphrase);
    if (ok) {
      set({ locked: false });
      await get().init();
    }
    return ok;
  },

  lock: async () => {
    await api.lockEncryption();
    set({ locked: true, clips: [], selectedId: null });
  },

  refreshClips: async () => {
    const { category, query } = get();
    set({ loading: true });
    try {
      const clips = await api.listClips(buildFilter(category, query));
      const selectedId = get().selectedId;
      set({
        clips,
        loading: false,
        selectedId:
          selectedId && clips.some((c) => c.id === selectedId)
            ? selectedId
            : (clips[0]?.id ?? null),
      });
    } catch {
      set({ loading: false });
    }
  },

  refreshSettings: async () => {
    const settings = await api.getSettings();
    set({ settings });
  },

  refreshCaptureStatus: async () => {
    try {
      set({ captureStatus: await api.getCaptureStatus() });
    } catch {
      /* ignore */
    }
  },

  updateSetting: async (key, value) => {
    const settings = await api.updateSetting(key, value);
    set({ settings });
  },

  setCategory: (key) => {
    set({ category: key, selectedId: null });
    void get().refreshClips();
  },

  setQuery: (q) => {
    set({ query: q });
    void get().refreshClips();
  },

  select: (id) => set({ selectedId: id }),

  setView: (view) => set({ view }),
}));
