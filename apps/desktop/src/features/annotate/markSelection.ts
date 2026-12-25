import type { MarkupStyle } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { selectionRects } from "./selectionRects";

/** Marks the text selected in a document and clears the selection. False when none is selected. */
export function markSelection(docId: number, style: MarkupStyle): boolean {
  const root = document.querySelector(`[data-document-view="${docId}"]`);
  const selection = window.getSelection();
  if (!root || !selection || selection.isCollapsed || selection.rangeCount === 0) return false;
  const pages = selectionRects(selection.getRangeAt(0), root);
  if (pages.length === 0) return false;
  selection.removeAllRanges();
  const { mark } = useAnnotateStore.getState();
  for (const { page, rects } of pages) void mark(docId, page, style, rects);
  return true;
}

/** Uses a tool from the toolbar or keyboard: marks selected text right away, or picks the tool up. */
export function chooseTool(docId: number, style: MarkupStyle): void {
  if (markSelection(docId, style)) return;
  const { tool, setTool } = useAnnotateStore.getState();
  setTool(tool === style ? null : style);
}
