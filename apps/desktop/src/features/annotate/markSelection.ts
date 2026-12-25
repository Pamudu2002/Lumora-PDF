import type { MarkupStyle } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { selectionRects } from "./selectionRects";
import { isMarkupTool, type Tool } from "./tools";

/** Marks the text selected in a document and clears the selection. False when none is selected. */
export function markSelection(docId: number, style: MarkupStyle): boolean {
  const root = document.querySelector(`[data-document-view="${docId}"]`);
  const selection = window.getSelection();
  if (!root || !selection || selection.isCollapsed || selection.rangeCount === 0) return false;
  const pages = selectionRects(selection.getRangeAt(0), root);
  if (pages.length === 0) return false;
  selection.removeAllRanges();
  void useAnnotateStore.getState().mark(docId, style, pages);
  return true;
}

/** Uses a tool from the toolbar or keyboard: marks selected text right away, or picks the tool up. */
export function chooseTool(docId: number, choice: Tool): void {
  if (isMarkupTool(choice) && markSelection(docId, choice)) return;
  const { tool, setTool } = useAnnotateStore.getState();
  setTool(tool === choice ? null : choice);
}
