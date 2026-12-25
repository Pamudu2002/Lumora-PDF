import { create } from "zustand";
import { editErrorMessage } from "@/lib/errors";
import {
  addMarkup,
  deleteAnnotation,
  updateAnnotation,
  type EditStatus,
  type MarkupAnnotation,
  type MarkupStyle,
  type Rect,
} from "@/lib/ipc";
import { MARK_COLOR_VALUES, colorsFor, type MarkColor } from "@/lib/markColors";
import { useDocumentsStore } from "./documents";

/** The toolbar groups that exist so far. */
export type ToolGroup = "view" | "annotate";

/** An annotation picked on a page. */
export interface SelectedAnnotation {
  docId: number;
  page: number;
  id: string;
}

interface AnnotateState {
  group: ToolGroup;
  /** The markup tool in use; null is the Select tool. */
  tool: MarkupStyle | null;
  /** The color each tool marks with. */
  colors: Record<MarkupStyle, MarkColor>;
  selected: SelectedAnnotation | null;
  /** Text markup of the pages on screen, by {@link pageKey}. */
  pages: Record<string, MarkupAnnotation[]>;
  setGroup: (group: ToolGroup) => void;
  setTool: (tool: MarkupStyle | null) => void;
  setColor: (style: MarkupStyle, color: MarkColor) => void;
  select: (selected: SelectedAnnotation | null) => void;
  setPage: (docId: number, page: number, items: MarkupAnnotation[]) => void;
  /** Marks areas of a page with a tool's color. */
  mark: (docId: number, page: number, style: MarkupStyle, rects: Rect[]) => Promise<void>;
  recolor: (target: SelectedAnnotation, color: MarkColor) => Promise<void>;
  remove: (target: SelectedAnnotation) => Promise<void>;
}

export function pageKey(docId: number, page: number): string {
  return `${docId}:${page}`;
}

/** The selected annotation's data, once its page has loaded. */
export function selectSelectedMarkup(s: AnnotateState): MarkupAnnotation | null {
  const { selected } = s;
  if (!selected) return null;
  const items = s.pages[pageKey(selected.docId, selected.page)];
  return items?.find((a) => a.id === selected.id) ?? null;
}

/** Runs a change and passes the new state on; a failure is shown, not thrown. */
async function change(docId: number, run: () => Promise<{ status: EditStatus }>): Promise<void> {
  const { applyStatus, reportFailure } = useDocumentsStore.getState();
  try {
    applyStatus(docId, (await run()).status);
  } catch (error) {
    reportFailure(docId, editErrorMessage(error));
  }
}

export const useAnnotateStore = create<AnnotateState>()((set, get) => ({
  group: "view",
  tool: null,
  colors: {
    highlight: colorsFor("highlight")[0] ?? "yellow",
    underline: "penRed",
    strikeOut: "penRed",
    squiggly: "penRed",
  },
  selected: null,
  pages: {},

  setGroup: (group) => {
    // Leaving Annotate puts the tool down, so dragging over text selects it again.
    set(group === "annotate" ? { group } : { group, tool: null, selected: null });
  },

  setTool: (tool) => {
    set({ group: "annotate", tool, selected: null });
  },

  setColor: (style, color) => {
    set((s) => ({ colors: { ...s.colors, [style]: color } }));
  },

  select: (selected) => {
    set({ selected });
  },

  setPage: (docId, page, items) => {
    set((s) => ({ pages: { ...s.pages, [pageKey(docId, page)]: items } }));
  },

  mark: async (docId, page, style, rects) => {
    if (rects.length === 0) return;
    const color = MARK_COLOR_VALUES[get().colors[style]];
    await change(docId, () => addMarkup(docId, page, { style, rects, color }));
  },

  recolor: async ({ docId, page, id }, color) => {
    await change(docId, () =>
      updateAnnotation(docId, page, id, { color: MARK_COLOR_VALUES[color] }),
    );
  },

  remove: async (target) => {
    const { docId, page, id } = target;
    set((s) => (s.selected?.id === id ? { selected: null } : {}));
    await change(docId, () => deleteAnnotation(docId, page, id));
  },
}));

// Forget the pages of documents that were closed.
useDocumentsStore.subscribe(({ docs }, previous) => {
  if (docs.length >= previous.docs.length) return;
  const open = new Set(docs.map((d) => String(d.id)));
  useAnnotateStore.setState((s) => ({
    selected: s.selected && open.has(String(s.selected.docId)) ? s.selected : null,
    pages: Object.fromEntries(
      Object.entries(s.pages).filter(([key]) => open.has(key.split(":")[0] ?? "")),
    ),
  }));
});
