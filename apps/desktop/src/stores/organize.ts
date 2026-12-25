import { create } from "zustand";
import { persist } from "zustand/middleware";
import { NO_SELECTION, selectPages, type PageSelection } from "@/features/organize/selection";
import { editErrorMessage } from "@/lib/errors";
import { editPages, type PageEdit } from "@/lib/ipc";
import { useDocumentsStore } from "./documents";
import { inOrder } from "./editQueue";

/** Pages about to be inserted, once the user says where. */
export type Insertion =
  { kind: "blank" } | { kind: "pdf"; path: string } | { kind: "pictures"; paths: string[] };

interface OrganizeState {
  /** Selected pages by document. */
  selections: Record<number, PageSelection>;
  /** The step of the thumbnail size slider, from 0. */
  thumbnailStep: number;
  insertion: Insertion | null;
  select: (docId: number, selection: PageSelection) => void;
  setThumbnailStep: (step: number) => void;
  setInsertion: (insertion: Insertion | null) => void;
  /** Changes a document's pages and selects the ones it was about; cropping leaves the selection
   * as it was, because it is often for all pages. Resolves to false (and shows
   * why) when it didn't work. */
  edit: (docId: number, edit: PageEdit) => Promise<boolean>;
}

export const DEFAULT_THUMBNAIL_STEP = 2;

/** What is selected in the page grid, and changes to pages. */
export const useOrganizeStore = create<OrganizeState>()(
  persist(
    (set, get) => ({
      selections: {},
      thumbnailStep: DEFAULT_THUMBNAIL_STEP,
      insertion: null,

      select: (docId, selection) => {
        set((s) => ({ selections: { ...s.selections, [docId]: selection } }));
      },

      setThumbnailStep: (step) => {
        set({ thumbnailStep: step });
      },

      setInsertion: (insertion) => {
        set({ insertion });
      },

      edit: async (docId, edit) => {
        const { applyStatus, reportFailure } = useDocumentsStore.getState();
        const selected = get().selections[docId] ?? NO_SELECTION;
        try {
          const { pages, status } = await inOrder(docId, () => editPages(docId, edit));
          applyStatus(docId, status);
          get().select(docId, edit.type === "crop" ? selected : selectPages(pages));
          return true;
        } catch (error) {
          reportFailure(docId, editErrorMessage(error));
          return false;
        }
      },
    }),
    {
      name: "lumora.organize",
      version: 1,
      partialize: ({ thumbnailStep }) => ({ thumbnailStep }),
    },
  ),
);

/** The pages selected in a document's grid. */
export function useSelectedPages(docId: number): readonly number[] {
  return useOrganizeStore((s) => (s.selections[docId] ?? NO_SELECTION).pages);
}

// Undo, redo and other changes put different pages at the selected places.
useDocumentsStore.subscribe(({ docs }, previous) => {
  if (docs === previous.docs) return;
  const { selections } = useOrganizeStore.getState();
  const kept = Object.entries(selections).filter(([id]) => {
    const doc = docs.find((d) => d.id === Number(id));
    const before = previous.docs.find((d) => d.id === Number(id));
    return doc !== undefined && doc.pageSizes === before?.pageSizes;
  });
  if (kept.length < Object.keys(selections).length) {
    useOrganizeStore.setState({ selections: Object.fromEntries(kept) });
  }
});
