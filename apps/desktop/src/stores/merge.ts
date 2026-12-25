import { create } from "zustand";
import { IpcError, inspectFile, type MergePart, type OpenDocument } from "@/lib/ipc";
import { baseName, fileNameOf } from "@/lib/paths";
import { samePath, useDocumentsStore } from "./documents";

/** A file in the merge dialog. */
export interface MergeItem {
  key: number;
  path: string;
  fileName: string;
  /** The tab it is open in, whose unsaved changes are included. */
  docId: number | null;
  state: "reading" | "ready" | "locked" | "wrongPassword" | "unreadable";
  password: string | null;
  pageCount: number;
  isPicture: boolean;
}

interface MergeState {
  items: MergeItem[];
  /** Starts over with these files. */
  reset: (paths: readonly string[], first?: OpenDocument) => void;
  add: (paths: readonly string[]) => void;
  remove: (key: number) => void;
  /** Moves a file to position `index`. */
  move: (key: number, index: number) => void;
  unlock: (key: number, password: string) => void;
}

const MERGEABLE = /\.(pdf|png|jpe?g)$/i;

/** Whether a file can be merged, going by its name. */
export function isMergeable(path: string): boolean {
  return MERGEABLE.test(path);
}

let nextKey = 0;

function openItem(doc: OpenDocument): MergeItem {
  nextKey += 1;
  return {
    key: nextKey,
    path: doc.path,
    fileName: doc.fileName,
    docId: doc.id,
    state: "ready",
    password: null,
    pageCount: doc.info.pageCount,
    isPicture: false,
  };
}

/** The files to merge, in order. */
export const useMergeStore = create<MergeState>()((set, get) => {
  const patch = (key: number, change: Partial<MergeItem>) => {
    set((s) => ({ items: s.items.map((i) => (i.key === key ? { ...i, ...change } : i)) }));
  };
  const read = async (key: number, path: string, password: string | null) => {
    try {
      const { pageCount, isPicture } = await inspectFile(path, password ?? undefined);
      patch(key, { state: "ready", pageCount, isPicture, password });
    } catch (error) {
      const kind = error instanceof IpcError ? error.kind : null;
      const state =
        kind === "passwordRequired"
          ? "locked"
          : kind === "wrongPassword"
            ? "wrongPassword"
            : "unreadable";
      patch(key, { state });
    }
  };

  return {
    items: [],

    reset: (paths, first) => {
      set({ items: first ? [openItem(first)] : [] });
      get().add(paths);
    },

    add: (paths) => {
      const { docs } = useDocumentsStore.getState();
      for (const path of paths.filter(isMergeable)) {
        const doc = docs.find((d) => samePath(d.path, path));
        if (doc) {
          set((s) => ({ items: [...s.items, openItem(doc)] }));
          continue;
        }
        nextKey += 1;
        const key = nextKey;
        const item: MergeItem = {
          key,
          path,
          fileName: fileNameOf(path),
          docId: null,
          state: "reading",
          password: null,
          pageCount: 0,
          isPicture: false,
        };
        set((s) => ({ items: [...s.items, item] }));
        void read(key, path, null);
      }
    },

    remove: (key) => {
      set((s) => ({ items: s.items.filter((i) => i.key !== key) }));
    },

    move: (key, index) => {
      const { items } = get();
      const item = items.find((i) => i.key === key);
      if (!item) return;
      const rest = items.filter((i) => i.key !== key);
      rest.splice(Math.max(0, Math.min(rest.length, index)), 0, item);
      set({ items: rest });
    },

    unlock: (key, password) => {
      const item = get().items.find((i) => i.key === key);
      if (!item) return;
      patch(key, { state: "reading" });
      void read(key, item.path, password);
    },
  };
});

/** The parts for the engine. */
export function mergeParts(items: readonly MergeItem[], bookmarks: boolean): MergePart[] {
  return items.map(({ docId, path, password, fileName }) => ({
    source: docId === null ? { type: "file", path, password } : { type: "open", docId },
    bookmark: bookmarks ? baseName(fileName) : null,
  }));
}
