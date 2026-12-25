import { create } from "zustand";
import { pointsOf } from "@/features/annotate/geometry";
import { type StampChoice, type StyledTool, type Tool } from "@/features/annotate/tools";
import {
  DEFAULT_STYLE,
  styleChanges,
  withChanges,
  type AnnotationStyle,
} from "@/lib/annotationStyle";
import { editErrorMessage } from "@/lib/errors";
import {
  editAnnotations,
  type Annotation,
  type AnnotationChanges,
  type AnnotationEdit,
  type AnnotationKind,
  type MarkupStyle,
  type NewAnnotation,
  type Point,
  type Rect,
} from "@/lib/ipc";
import { MARK_COLOR_VALUES } from "@/lib/markColors";
import { useDocumentsStore } from "./documents";
import { inOrder } from "./editQueue";
import { useSettingsStore } from "./settings";

/** The toolbar groups that exist so far. */
export type ToolGroup = "view" | "annotate" | "organize" | "forms";

/** An annotation picked on a page. */
export interface SelectedAnnotation {
  docId: number;
  page: number;
  id: string;
}

/** A note or text box being written. */
export interface TextEditor {
  docId: number;
  page: number;
  kind: "note" | "freeText";
  /** The annotation being changed, or null for a new one. */
  id: string | null;
  rect: Rect;
  style: AnnotationStyle;
  text: string;
}

/** A new annotation shown until the page has been drawn with it. */
export interface PendingAnnotation {
  key: number;
  docId: number;
  page: number;
  annotation: NewAnnotation;
}

/** What to add; the rest of the annotation has defaults. */
export type Addition = Pick<NewAnnotation, "kind"> & Partial<NewAnnotation>;

interface AnnotateState {
  group: ToolGroup;
  /** The tool in use; null is the Select tool. */
  tool: Tool | null;
  /** The look each tool draws with. */
  styles: Record<StyledTool, AnnotationStyle>;
  /** What the Stamp tool places. */
  stamp: StampChoice;
  selected: SelectedAnnotation | null;
  /** Annotations of the pages on screen, by {@link pageKey}. */
  pages: Record<string, Annotation[]>;
  pending: PendingAnnotation[];
  /** How far the arrow keys have moved the selected annotation; saved shortly after. */
  nudged: Point | null;
  editor: TextEditor | null;
  /** What a drag is doing to the selected annotation; the buttons above it hide meanwhile. */
  dragging: "move" | "resize" | null;
  /** True to put the cursor into the comment field of the properties panel. */
  commentFocus: boolean;
  setGroup: (group: ToolGroup) => void;
  setTool: (tool: Tool | null) => void;
  setStyle: (tool: StyledTool, patch: Partial<AnnotationStyle>) => void;
  setStamp: (stamp: StampChoice) => void;
  select: (selected: SelectedAnnotation | null) => void;
  setPage: (docId: number, page: number, items: Annotation[]) => void;
  setEditor: (editor: TextEditor | null) => void;
  setDragging: (dragging: AnnotateState["dragging"]) => void;
  setCommentFocus: (wanted: boolean) => void;
  /** Makes changes as one step. Resolves to the annotations they were about, or null (and shows
   * why) when they didn't work. */
  edit: (docId: number, edits: AnnotationEdit[]) => Promise<string[] | null>;
  /** Marks areas of pages with a tool's style. */
  mark: (
    docId: number,
    style: MarkupStyle,
    areas: { page: number; rects: Rect[] }[],
  ) => Promise<void>;
  /** Adds an annotation; resolves to its id. */
  add: (
    docId: number,
    page: number,
    addition: Addition,
    imagePath?: string,
  ) => Promise<string | null>;
  /** Adds a freehand stroke; strokes drawn in quick succession become one drawing. */
  drawStroke: (docId: number, page: number, stroke: Point[]) => Promise<void>;
  update: (target: SelectedAnnotation, changes: AnnotationChanges) => Promise<void>;
  restyle: (target: SelectedAnnotation, patch: Partial<AnnotationStyle>) => Promise<void>;
  remove: (target: SelectedAnnotation) => Promise<void>;
  /** Removes strokes, given by their position in each drawing. */
  erase: (docId: number, page: number, strokes: Map<string, Set<number>>) => Promise<void>;
  /** Moves the selected annotation a little; several moves in a row become one step. */
  nudge: (by: Point) => void;
  /** Saves what {@link AnnotateState.nudge} moved. */
  finishNudge: () => Promise<void>;
}

export function pageKey(docId: number, page: number): string {
  return `${docId}:${page}`;
}

function itemsOf(s: AnnotateState, docId: number, page: number): Annotation[] {
  return s.pages[pageKey(docId, page)] ?? [];
}

/** The selected annotation's data, once its page has loaded. */
export function selectSelectedAnnotation(s: AnnotateState): Annotation | null {
  const { selected } = s;
  if (!selected) return null;
  return itemsOf(s, selected.docId, selected.page).find((a) => a.id === selected.id) ?? null;
}

const pen = (patch: Partial<AnnotationStyle> = {}): AnnotationStyle => ({
  ...DEFAULT_STYLE,
  ...patch,
});
const { yellow, penBlack } = MARK_COLOR_VALUES;

export const DEFAULT_STYLES: Record<StyledTool, AnnotationStyle> = {
  highlight: pen({ color: yellow }),
  underline: pen(),
  strikeOut: pen(),
  squiggly: pen(),
  note: pen({ color: yellow }),
  freeText: pen({ color: penBlack, width: 0 }),
  ink: pen(),
  square: pen(),
  circle: pen(),
  line: pen(),
  arrow: pen({ endEnding: "openArrow" }),
  polygon: pen(),
  polyLine: pen(),
  stamp: pen(),
};

/** How long a new annotation's preview stays after the document has it: the page is drawn again. */
const PREVIEW_MS = 300;
/** Strokes that follow each other within this time are one drawing. */
const SAME_DRAWING_MS = 1200;
/** How long after the last arrow key a move is saved. */
const NUDGE_MS = 400;

let nextKey = 0;
let nudgeTimer: ReturnType<typeof setTimeout> | undefined;
/** The drawing the next stroke may join. */
let drawing: {
  docId: number;
  page: number;
  style: AnnotationStyle;
  strokes: Point[][];
  id: Promise<string | null>;
  until: number;
} | null = null;

export const useAnnotateStore = create<AnnotateState>()((set, get) => {
  /** Shows a change before the document has it. Returns how to take it back. */
  const showNow = ({ docId, page, id }: SelectedAnnotation, changes: AnnotationChanges) => {
    const before = itemsOf(get(), docId, page).find((a) => a.id === id);
    const replace = (next: (a: Annotation) => Annotation) => {
      set((s) => ({
        pages: {
          ...s.pages,
          [pageKey(docId, page)]: itemsOf(s, docId, page).map((a) => (a.id === id ? next(a) : a)),
        },
      }));
    };
    replace((a) => withChanges(a, changes));
    return () => {
      if (before) replace(() => before);
    };
  };

  /** Shows a new annotation until the page is drawn with it. Returns what to call with whether
   * the document has it. */
  const preview = (docId: number, page: number, annotation: NewAnnotation) => {
    nextKey += 1;
    const key = nextKey;
    set((s) => ({ pending: [...s.pending, { key, docId, page, annotation }] }));
    const forget = () => {
      set((s) => ({ pending: s.pending.filter((p) => p.key !== key) }));
    };
    return (added: boolean) => {
      if (added) setTimeout(forget, PREVIEW_MS);
      else forget();
    };
  };

  return {
    group: "view",
    tool: null,
    styles: DEFAULT_STYLES,
    stamp: { type: "builtIn", name: "Approved" },
    selected: null,
    pages: {},
    pending: [],
    nudged: null,
    editor: null,
    dragging: null,
    commentFocus: false,

    setGroup: (group) => {
      // Leaving Annotate puts the tool down, so dragging over text selects it again.
      set(group === "annotate" ? { group } : { group, tool: null, selected: null });
    },

    setTool: (tool) => {
      void get().finishNudge();
      drawing = null;
      set({ group: "annotate", tool, selected: null });
    },

    setStyle: (tool, patch) => {
      set((s) => ({ styles: { ...s.styles, [tool]: { ...s.styles[tool], ...patch } } }));
    },

    setStamp: (stamp) => {
      set({ stamp });
    },

    select: (selected) => {
      if (selected?.id !== get().selected?.id) void get().finishNudge();
      set({ selected });
    },

    setPage: (docId, page, items) => {
      set((s) => ({ pages: { ...s.pages, [pageKey(docId, page)]: items } }));
    },

    setEditor: (editor) => {
      set({ editor });
    },

    setDragging: (dragging) => {
      set({ dragging });
    },

    setCommentFocus: (wanted) => {
      set({ commentFocus: wanted });
    },

    edit: async (docId, edits) => {
      if (edits.length === 0) return [];
      const { applyStatus, reportFailure } = useDocumentsStore.getState();
      try {
        const outcome = await inOrder(docId, () => editAnnotations(docId, edits));
        applyStatus(docId, outcome.status);
        return outcome.annotations;
      } catch (error) {
        reportFailure(docId, editErrorMessage(error));
        return null;
      }
    },

    mark: async (docId, style, areas) => {
      const { color, opacity } = get().styles[style];
      const edits = areas
        .filter(({ rects }) => rects.length > 0)
        .map(({ page, rects }): AnnotationEdit => {
          const annotation = complete({ kind: { type: "markup", style, rects }, color, opacity });
          return { type: "add", page, annotation };
        });
      await get().edit(docId, edits);
    },

    add: async (docId, page, addition, imagePath) => {
      const annotation = complete(addition);
      const finish = preview(docId, page, annotation);
      const ids = await get().edit(docId, [
        { type: "add", page, annotation, ...(imagePath === undefined ? {} : { imagePath }) },
      ]);
      finish(ids !== null);
      return ids?.[0] ?? null;
    },

    drawStroke: async (docId, page, stroke) => {
      const style = get().styles.ink;
      const { color, opacity, width } = style;
      const now = Date.now();
      const last = drawing;
      const joins =
        last?.docId === docId && last.page === page && last.style === style && now < last.until;
      if (last && joins) {
        last.strokes = [...last.strokes, stroke];
        last.until = now + SAME_DRAWING_MS;
        const kind: AnnotationKind = { type: "ink", strokes: last.strokes, width };
        const alone: AnnotationKind = { type: "ink", strokes: [stroke], width };
        const finish = preview(docId, page, complete({ kind: alone, color, opacity }));
        const id = await last.id;
        if (id !== null) await get().update({ docId, page, id }, { kind });
        finish(id !== null);
        return;
      }
      const kind: AnnotationKind = { type: "ink", strokes: [stroke], width };
      const id = get().add(docId, page, { kind, color, opacity });
      drawing = { docId, page, style, strokes: [stroke], id, until: now + SAME_DRAWING_MS };
      await id;
    },

    update: async (target, changes) => {
      const { docId, page, id } = target;
      const takeBack = showNow(target, changes);
      const done = await get().edit(docId, [{ type: "update", page, id, changes }]);
      if (!done) takeBack();
    },

    restyle: async (target, patch) => {
      const { docId, page, id } = target;
      const annotation = itemsOf(get(), docId, page).find((a) => a.id === id);
      if (annotation) await get().update(target, styleChanges(annotation, patch));
    },

    remove: async (target) => {
      const { docId, page, id } = target;
      drawing = null;
      set((s) => (s.selected?.id === id ? { selected: null, nudged: null } : {}));
      await get().edit(docId, [{ type: "delete", page, id }]);
    },

    erase: async (docId, page, strokes) => {
      drawing = null;
      const edits: AnnotationEdit[] = [];
      for (const annotation of itemsOf(get(), docId, page)) {
        const { id, kind } = annotation;
        const erased = strokes.get(id);
        if (!erased || kind.type !== "ink") continue;
        const left = kind.strokes.filter((_, i) => !erased.has(i));
        if (left.length === 0) edits.push({ type: "delete", page, id });
        else
          edits.push({ type: "update", page, id, changes: { kind: { ...kind, strokes: left } } });
      }
      await get().edit(docId, edits);
    },

    nudge: (by) => {
      if (!get().selected) return;
      set(({ nudged }) => ({ nudged: { x: (nudged?.x ?? 0) + by.x, y: (nudged?.y ?? 0) + by.y } }));
      clearTimeout(nudgeTimer);
      nudgeTimer = setTimeout(() => void get().finishNudge(), NUDGE_MS);
    },

    finishNudge: async () => {
      clearTimeout(nudgeTimer);
      const { selected, nudged } = get();
      if (!nudged) return;
      set({ nudged: null });
      if (selected && (nudged.x !== 0 || nudged.y !== 0)) {
        await get().update(selected, { offset: nudged });
      }
    },
  };
});

/** A whole annotation from the parts that matter, signed with the name from the settings. */
export function complete(addition: Addition): NewAnnotation {
  return {
    rect: null,
    color: DEFAULT_STYLE.color,
    opacity: 1,
    contents: "",
    author: useSettingsStore.getState().author.trim() || null,
    replyTo: null,
    state: null,
    ...addition,
  };
}

/** Whether an annotation's look is only a mark on text, which moves with nothing. */
export function isMovable({ kind, editable }: Annotation): boolean {
  return editable && kind.type !== "markup" && kind.type !== "other";
}

/** Whether an annotation can be resized; notes have a fixed size. */
export function isResizable(annotation: Annotation): boolean {
  const { kind } = annotation;
  if (!isMovable(annotation) || kind.type === "note") return false;
  return (pointsOf(kind)?.length ?? 2) > 1;
}

/** The style shown for the tool in use, when it has one. */
export function styledTool(tool: Tool | null): StyledTool | null {
  return tool === null || tool === "eraser" ? null : tool;
}

// Forget the pages of documents that were closed or whose pages changed.
useDocumentsStore.subscribe(({ docs, history }, previous) => {
  // After an undo the last drawing may be gone, so the next stroke starts a new one.
  if (drawing && history[drawing.docId]?.canRedo) drawing = null;
  // Other pages have these numbers after pages were moved, added or removed.
  const reordered = docs.filter((doc) => {
    const before = previous.docs.find((d) => d.id === doc.id);
    return before !== undefined && before.pageSizes !== doc.pageSizes;
  });
  if (docs.length >= previous.docs.length && reordered.length === 0) return;
  const open = new Set(docs.filter((d) => !reordered.includes(d)).map((d) => String(d.id)));
  useAnnotateStore.setState((s) => ({
    selected: s.selected && open.has(String(s.selected.docId)) ? s.selected : null,
    editor: s.editor && open.has(String(s.editor.docId)) ? s.editor : null,
    pages: Object.fromEntries(
      Object.entries(s.pages).filter(([key]) => open.has(key.split(":")[0] ?? "")),
    ),
  }));
});
