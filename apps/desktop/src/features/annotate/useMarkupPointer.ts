import { useEffect } from "react";
import { useAnnotateStore } from "@/stores/annotate";
import { markSelection } from "./markSelection";

/** How long to wait after a double-click for a third click, which selects the paragraph instead. */
const MULTI_CLICK_MS = 350;

/** The annotation drawn at a point of the window. */
function annotationAt(root: ParentNode, x: number, y: number): { page: number; id: string } | null {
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
 * Pointer handling of the Annotate group: with a markup tool, text is marked when the selection is
 * finished; with the Select tool, a click picks the annotation under it.
 */
export function useMarkupPointer(docId: number, active: boolean) {
  useEffect(() => {
    if (!active) return undefined;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let started = false;
    const root = () => document.querySelector(`[data-document-view="${docId}"]`);

    const onDown = (e: MouseEvent) => {
      clearTimeout(timer);
      started = e.button === 0 && e.target instanceof Node && !!root()?.contains(e.target);
    };
    const onUp = (e: MouseEvent) => {
      const view = root();
      if (!started || e.button !== 0 || !view) return;
      started = false;
      const { tool, select } = useAnnotateStore.getState();
      if (tool) {
        const delay = e.detail === 2 ? MULTI_CLICK_MS : 0;
        timer = setTimeout(() => {
          markSelection(docId, tool);
        }, delay);
      } else if (window.getSelection()?.isCollapsed ?? true) {
        const hit = annotationAt(view, e.clientX, e.clientY);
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
