import { useEffect } from "react";
import { keptOnPage, resizeRect } from "@/features/annotate/geometry";
import { screenToPage } from "@/features/annotate/pagePoint";
import { isTypingTarget, isWidgetKeyTarget } from "@/features/viewer/focus";
import type { Point } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { useDocumentsStore } from "@/stores/documents";
import { selectedPlaces, useFormsStore } from "@/stores/forms";
import { DEFAULT_VIEW, useViewerStore } from "@/stores/viewer";
import { boundsOfPlaces, pickedPlaces } from "./designMoves";
import { addField, boxAt } from "./newField";

/** How far an arrow key moves or resizes fields, in points; with Shift it moves them further. */
const STEP = 1;
const LARGE_STEP = 10;

const ARROWS: Partial<Record<string, Point>> = {
  ArrowLeft: { x: -1, y: 0 },
  ArrowRight: { x: 1, y: 0 },
  ArrowUp: { x: 0, y: -1 },
  ArrowDown: { x: 0, y: 1 },
};

function sizeOf(docId: number, page: number) {
  const doc = useDocumentsStore.getState().docs.find((d) => d.id === docId);
  const size = doc?.pageSizes[page];
  return size ? { width: size.widthPt, height: size.heightPt } : null;
}

/** Moves the picked fields with an arrow key, or changes their size with Ctrl. */
function arrowKey(docId: number, arrow: Point, e: KeyboardEvent): boolean {
  const { nudge, moving, place } = useFormsStore.getState();
  const places = pickedPlaces(docId);
  const [first] = places;
  if (!first) return false;
  const { rotation } = useViewerStore.getState().views[docId] ?? DEFAULT_VIEW;
  const by = screenToPage(arrow, rotation);
  if (e.ctrlKey || e.metaKey) {
    const resized = places.map(({ id, rect }) => ({
      id,
      rect: resizeRect(rect, "se", by.x * STEP, by.y * STEP, false),
    }));
    void place(docId, resized);
    return true;
  }
  const step = e.shiftKey ? LARGE_STEP : STEP;
  const from = moving ?? { x: 0, y: 0 };
  let to = { x: from.x + by.x * step, y: from.y + by.y * step };
  for (const page of new Set(places.map((p) => p.page))) {
    const [bounds, size] = [boundsOfPlaces(docId, page), sizeOf(docId, page)];
    if (bounds && size) to = keptOnPage(to, bounds, size);
  }
  nudge({ x: to.x - from.x, y: to.y - from.y });
  return true;
}

function plainKey(docId: number, key: string, target: EventTarget | null): boolean {
  const { tool, setTool, select, remove, ...state } = useFormsStore.getState();
  const picked = selectedPlaces(state, docId);
  switch (key) {
    case "Escape":
      if (tool) setTool(null);
      else if (picked.length > 0) select(docId, []);
      else return false;
      return true;
    case "Delete":
    case "Backspace":
      if (picked.length === 0) return false;
      void remove(docId, [...picked]);
      return true;
    case "Enter": {
      // Places the tool in use in the middle of the page. Enter on a button presses that button.
      const onPages =
        target === document.body || (target as Element | null)?.matches("[data-document-view]");
      const page = (useViewerStore.getState().views[docId] ?? DEFAULT_VIEW).currentPage;
      const size = sizeOf(docId, page);
      if (!tool || !onPages || !size) return false;
      void addField(
        docId,
        page,
        tool,
        boxAt(tool, { x: size.width / 2, y: size.height / 2 }, size),
      );
      return true;
    }
    default:
      return false;
  }
}

/** Keys of the form designer: arrow keys move the picked fields (Shift: further, Ctrl: resize),
 * Delete removes them, Enter places the tool in use, Escape puts it down. */
export function useDesignKeys(docId: number): void {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.altKey) return;
      if (useAnnotateStore.getState().group !== "forms") return;
      if (!useFormsStore.getState().designing) return;
      const arrow = ARROWS[e.key];
      const handled = arrow
        ? !isWidgetKeyTarget(e.target) && arrowKey(docId, arrow, e)
        : !isTypingTarget(e.target) && !e.ctrlKey && !e.metaKey && plainKey(docId, e.key, e.target);
      if (handled) e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [docId]);
}
