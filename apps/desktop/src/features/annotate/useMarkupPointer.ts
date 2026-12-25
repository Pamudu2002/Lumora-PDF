import { useEffect } from "react";
import { useAnnotateStore } from "@/stores/annotate";
import { markSelection } from "./markSelection";
import { isMarkupTool } from "./tools";

/** How long to wait after a double-click for a third click, which selects the paragraph instead. */
const MULTI_CLICK_MS = 350;
/** What handles the pointer itself: shapes, handles, editors and the bar above an annotation. */
const OWN_POINTER = "[data-annotation-shape], [data-annotation-ui]";

/** The text markup drawn at a point of the window. */
function markupAt(root: ParentNode, x: number, y: number): { page: number; id: string } | null {
  // The one drawn last is on top.
  for (const area of [...root.querySelectorAll("[data-annotation-area]")].reverse()) {
    const box = area.getBoundingClientRect();
    if (x < box.left || x > box.right || y < box.top || y > box.bottom) continue;
    const owner = area.closest<HTMLElement>("[data-annotation]");
    const id = owner?.dataset.annotation;
    if (id) return { page: Number(owner.dataset.annotationPage), id };
  }
  return null;
}

/**
 * Pointer handling of text in the Annotate group: with a markup tool, text is marked when the
 * selection is finished; with the Select tool, a click picks the markup under it, or nothing.
 */
export function useMarkupPointer(docId: number, active: boolean) {
  useEffect(() => {
    if (!active) return undefined;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let started = false;
    const root = () => document.querySelector(`[data-document-view="${docId}"]`);

    const onDown = (e: MouseEvent) => {
      clearTimeout(timer);
      started =
        e.button === 0 &&
        e.target instanceof Element &&
        !!root()?.contains(e.target) &&
        e.target.closest(OWN_POINTER) === null;
    };
    const onUp = (e: MouseEvent) => {
      const view = root();
      if (!started || e.button !== 0 || !view) return;
      started = false;
      const { tool, select } = useAnnotateStore.getState();
      if (isMarkupTool(tool)) {
        const delay = e.detail === 2 ? MULTI_CLICK_MS : 0;
        timer = setTimeout(() => {
          markSelection(docId, tool);
        }, delay);
      } else if (!tool && (window.getSelection()?.isCollapsed ?? true)) {
        const hit = markupAt(view, e.clientX, e.clientY);
        select(hit && { docId, ...hit });
      }
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("mouseup", onUp);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("mouseup", onUp);
    };
  }, [docId, active]);
}
