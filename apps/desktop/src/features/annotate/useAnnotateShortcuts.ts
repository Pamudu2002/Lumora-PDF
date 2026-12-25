import { useEffect } from "react";
import { isTypingTarget } from "@/features/viewer/focus";
import { selectSelectedMarkup, useAnnotateStore } from "@/stores/annotate";
import { useDocumentsStore } from "@/stores/documents";
import { chooseTool } from "./markSelection";
import { MARKUP_TOOLS } from "./tools";

/**
 * Editing keys: Ctrl+S saves, Ctrl+Z undoes, Ctrl+Y or Ctrl+Shift+Z redoes, a tool's letter picks it
 * up (or marks the selected text), V or Esc goes back to Select, and Delete removes the annotation
 * picked on the page. Except for Ctrl+S, keys typed into fields and menus are left alone.
 */
export function useAnnotateShortcuts(docId: number) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.altKey) return;
      const key = e.key.toLowerCase();
      const documents = useDocumentsStore.getState();
      const annotate = useAnnotateStore.getState();

      if (e.ctrlKey || e.metaKey) {
        if (key === "s" && !e.shiftKey) {
          e.preventDefault();
          if (documents.dirty[docId]) void documents.save(docId);
          return;
        }
        if (isTypingTarget(e.target)) return;
        if (key === "z" || (key === "y" && !e.shiftKey)) {
          e.preventDefault();
          if (key === "z" && !e.shiftKey) void documents.undo(docId);
          else void documents.redo(docId);
        }
        return;
      }

      if (e.shiftKey || isTypingTarget(e.target)) return;
      const tool = MARKUP_TOOLS.find((item) => item.shortcut.toLowerCase() === key);
      if (tool) {
        e.preventDefault();
        chooseTool(docId, tool.style);
      } else if (key === "v") {
        e.preventDefault();
        annotate.setTool(null);
      } else if (key === "escape") {
        if (annotate.selected) annotate.select(null);
        else if (annotate.tool) annotate.setTool(null);
      } else if (key === "delete" || key === "backspace") {
        const { selected } = annotate;
        if (selected?.docId === docId && selectSelectedMarkup(annotate)?.editable) {
          e.preventDefault();
          void annotate.remove(selected);
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [docId]);
}
