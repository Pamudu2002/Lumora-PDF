import { useEffect } from "react";
import { isTypingTarget, isWidgetKeyTarget } from "@/features/viewer/focus";
import type { Annotation, Point } from "@/lib/ipc";
import {
  isMovable,
  isResizable,
  selectSelectedAnnotation,
  useAnnotateStore,
} from "@/stores/annotate";
import { useDocumentsStore } from "@/stores/documents";
import { DEFAULT_VIEW, useViewerStore } from "@/stores/viewer";
import { frameOf, keptOnPage } from "./geometry";
import { chooseTool } from "./markSelection";
import { openEditor } from "./openEditor";
import { screenToPage } from "./pagePoint";
import { placeAt } from "./placeTool";
import { redirected, resized } from "./resizing";
import { saveChanges, saveChangesAs } from "./saveChanges";
import { TOOLS } from "./tools";

/** How far an arrow key moves an annotation, in points; with Shift it goes further. */
const STEP = 1;
const LARGE_STEP = 10;
/** How much Ctrl and an arrow key change the size. */
const RESIZE_STEP = 5;

const ARROWS: Partial<Record<string, Point>> = {
  ArrowLeft: { x: -1, y: 0 },
  ArrowRight: { x: 1, y: 0 },
  ArrowUp: { x: 0, y: -1 },
  ArrowDown: { x: 0, y: 1 },
};

const viewOf = (docId: number) => useViewerStore.getState().views[docId] ?? DEFAULT_VIEW;

function pageBounds(docId: number, page: number) {
  const doc = useDocumentsStore.getState().docs.find((d) => d.id === docId);
  const size = doc?.pageSizes[page];
  return size ? { width: size.widthPt, height: size.heightPt } : null;
}

/** Moves the annotation with an arrow key, or changes its size with Ctrl. */
function arrowKey(docId: number, annotation: Annotation, arrow: Point, e: KeyboardEvent): boolean {
  const { nudge, nudged, update } = useAnnotateStore.getState();
  const bounds = pageBounds(docId, annotation.page);
  if (!bounds || !isMovable(annotation)) return false;
  const by = screenToPage(arrow, viewOf(docId).rotation);
  if (e.ctrlKey || e.metaKey) {
    if (!isResizable(annotation)) return false;
    const drag = { by: { x: by.x * RESIZE_STEP, y: by.y * RESIZE_STEP }, shift: false };
    const changes =
      annotation.kind.type === "line"
        ? redirected(annotation, "end", drag)
        : resized(annotation, "se", drag);
    void update({ docId, page: annotation.page, id: annotation.id }, changes);
    return true;
  }
  const step = e.shiftKey ? LARGE_STEP : STEP;
  const from = nudged ?? { x: 0, y: 0 };
  const wanted = { x: from.x + by.x * step, y: from.y + by.y * step };
  const to = keptOnPage(wanted, frameOf(annotation), bounds);
  nudge({ x: to.x - from.x, y: to.y - from.y });
  return true;
}

/** Enter: writes in the selected annotation, or places the tool in use in the middle of the page. */
function enterKey(docId: number, target: EventTarget | null): boolean {
  const { tool } = useAnnotateStore.getState();
  const annotation = selectSelectedAnnotation(useAnnotateStore.getState());
  // Enter on a button presses that button.
  const onPages =
    target === document.body || (target as Element | null)?.matches("[data-document-view]");
  if (!onPages) return false;
  if (annotation) {
    openEditor(docId, annotation);
    return true;
  }
  const page = viewOf(docId).currentPage;
  const bounds = pageBounds(docId, page);
  if (!tool || !bounds) return false;
  return placeAt(docId, page, tool, { x: bounds.width / 2, y: bounds.height / 2 }, bounds);
}

/** Ctrl+S, Ctrl+Shift+S, Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z. */
function controlKey(docId: number, key: string, e: KeyboardEvent): boolean {
  if (key === "s") {
    void (e.shiftKey ? saveChangesAs(docId) : saveChanges(docId));
    return true;
  }
  // Text fields undo their own typing; a drop-down list has nothing to undo.
  if (isTypingTarget(e.target) && !(e.target instanceof HTMLSelectElement)) return false;
  if (key !== "z" && (key !== "y" || e.shiftKey)) return false;
  const { undo, redo } = useDocumentsStore.getState();
  void useAnnotateStore.getState().finishNudge();
  void (key === "z" && !e.shiftKey ? undo(docId) : redo(docId));
  return true;
}

/** Delete removes the selected annotation, Escape lets go of it or of the tool, letters pick tools. */
function plainKey(docId: number, key: string): boolean {
  const { selected, tool, select, setTool, remove } = useAnnotateStore.getState();
  if (key === "delete" || key === "backspace") {
    const annotation = selectSelectedAnnotation(useAnnotateStore.getState());
    if (selected?.docId !== docId || !annotation?.editable) return false;
    void remove(selected);
    return true;
  }
  if (key === "escape") {
    if (selected) select(null);
    else if (tool) setTool(null);
    return false;
  }
  if (key === "v") {
    setTool(null);
    return true;
  }
  const choice = TOOLS.find((item) => item.shortcut.toLowerCase() === key);
  if (choice) chooseTool(docId, choice.tool);
  return choice !== undefined;
}

/**
 * Editing keys: Ctrl+S saves (with Shift as a new file), Ctrl+Z undoes, Ctrl+Y or Ctrl+Shift+Z
 * redoes, a tool's letter picks it up (or marks the selected text) and V goes back to Select.
 * Enter places the tool in use or writes in the selected annotation, arrow keys move it (Ctrl:
 * resize it) and Delete removes it. Except for Ctrl+S, keys typed into fields are left alone.
 */
export function useAnnotateShortcuts(docId: number) {
  useEffect(() => {
    const handle = (e: KeyboardEvent): boolean => {
      const arrow = ARROWS[e.key];
      const { selected, group } = useAnnotateStore.getState();
      if (arrow) {
        if (selected?.docId !== docId || isWidgetKeyTarget(e.target)) return false;
        const annotation = selectSelectedAnnotation(useAnnotateStore.getState());
        return annotation !== null && arrowKey(docId, annotation, arrow, e);
      }
      const key = e.key.toLowerCase();
      if (e.ctrlKey || e.metaKey) return controlKey(docId, key, e);
      if (e.shiftKey || isTypingTarget(e.target)) return false;
      if (key === "enter") return group === "annotate" && enterKey(docId, e.target);
      // The page grid shows no annotations, and Delete is about pages there; in the Forms group
      // it is about fields.
      return group !== "organize" && group !== "forms" && plainKey(docId, key);
    };
    const onKey = (e: KeyboardEvent) => {
      if (!e.defaultPrevented && !e.altKey && handle(e)) e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [docId]);
}
